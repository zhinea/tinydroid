//! The socket under the Android Debug Bridge (tinydroid_core::adb speaks it). It listens on this
//! computer only. Nothing blocks and there is no thread: the loop of the program calls `pump`.
use crate::os::sock::{self, Sock};
use crate::serve::{back, raw};
use tinydroid_core::adb::{Conn, Side};
use tinydroid_core::machine::Machine;
use std::net::*;

pub struct Adb { l: TcpListener, c: Vec<(TcpStream, Conn)>, buf: Vec<u8> }
fn quick(s: &TcpStream) { let _ = s.set_nonblocking(true); let _ = s.set_nodelay(true); sock::alone(raw(s)); }
impl Adb {
    pub fn new(port: u16, m: &mut Machine) -> Result<Adb, String> {
        let bind = |p| TcpListener::bind((Ipv4Addr::LOCALHOST, p));
        // Bind directly so concurrent launches can't pick the same port. Prefer ports adb discovers on its own.
        let l = if cfg!(windows) && port == 0 { (5555..=5585).step_by(2).find_map(|p| bind(p).ok()).map_or_else(|| bind(0), Ok) } else { bind(port) }
            .map_err(|e| format!("adb: port {port}: {e}"))?;
        let _ = l.set_nonblocking(true);
        on(m);
        Ok(Adb { l, c: vec![], buf: vec![] })
    }
    pub fn port(&self) -> u16 { self.l.local_addr().map_or(0, |at| at.port()) }
    /// An adb server looks for emulators when it starts; one that runs already wants to be told.
    pub fn hello(port: u16) {
        let to = std::env::var("ANDROID_ADB_SERVER_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(5037u16);
        if !(5555..=5585).contains(&port) || port % 2 == 0 { return; }
        if let Ok(mut s) = TcpStream::connect_timeout(&SocketAddr::from((Ipv4Addr::LOCALHOST, to)), std::time::Duration::from_millis(50)) { use std::io::Write; let m = format!("host:emulator:{port}"); let _ = s.write_all(format!("{:04x}{m}", m.len()).as_bytes()); }
    }
    pub fn busy(&self) -> bool { !self.c.is_empty() }
    /// What the loop has to wait for besides the device
    pub fn socks(&self) -> Vec<(Sock, bool)> { std::iter::once((raw(&self.l), false)).chain(self.c.iter().map(|c| (raw(&c.0), !c.1.out.is_empty()))).collect() }
    pub fn sleep(&self, ns: u64) { sock::wait(&self.socks(), ns); }
    /// Bytes in, bytes out, work. Returns how long the loop may sleep, in ns.
    pub fn pump(&mut self, m: &mut Machine) -> u64 {
        while sock::knock(raw(&self.l)) { match self.l.accept() { Ok((s, _)) => if self.c.len() < 4 { quick(&s); self.c.push((s, Conn::new())); }, Err(_) => break } }
        if self.c.is_empty() { if !self.buf.is_empty() { self.buf = vec![]; } return u64::MAX; }
        if self.buf.is_empty() { self.buf = vec![0; 64 << 10]; }
        let start = std::time::Instant::now();
        let mut any = false;
        loop {
            let (mut next, mut moved) = (u64::MAX, false);
            for (s, c) in &mut self.c {
                let h = raw(s);
                while c.hungry() && !c.dead {
                    match sock::recv(h, &mut self.buf, false) { Ok((0, _)) => c.dead = true, Ok((n, _)) => { moved = true; c.feed(m, &self.buf[..n]); if n < self.buf.len() { break; } } Err(11) => break, Err(_) => c.dead = true }
                    if c.out.len() > 64 << 10 { break; }
                }
                let (t, on) = c.run(m);
                next = next.min(t);
                moved |= on;
                moved |= send(h, c);
            }
            self.c.retain_mut(|c| { if c.1.dead { c.1.end(m); } !c.1.dead });
            any |= moved;
            // a big file is many small steps: go on as long as there are any, but the device has its turns, too. It has one after everything that was done here, or a command that
            // gives it something to do would wait for its answer until something else wakes it
            if !moved || start.elapsed().as_millis() >= 8 || !m.vm.ext.fw.cmds.is_empty() { return if any { 0 } else { next }; }
        }
    }
    /// Before the process is replaced: let commands that are done say so, end the others.
    pub fn finish(&mut self, m: &mut Machine) {
        let t = std::time::Instant::now();
        for c in &mut self.c { c.1.leave(); }
        while self.c.iter().any(|c| !c.1.idle()) && t.elapsed().as_millis() < 400 {
            let d = self.pump(m);
            if d > 0 { self.sleep(d.min(10_000_000)); }
        }
        for (s, c) in &mut self.c { c.cut(); let e = std::time::Instant::now(); while !c.out.is_empty() && !c.dead && e.elapsed().as_millis() < 200 { if !send(raw(s), c) { sock::wait(&[(raw(s), true)], 5_000_000); } } }
    }
    /// Descriptors for `resume`, which go through the change to another app. Who cannot go along hears so now: this process
    /// may live on for a while (Windows).
    pub fn keep(&self) -> String { let f = |s: Sock| { crate::os::inherit(s); s.to_string() }; std::iter::once(f(raw(&self.l))).chain(self.c.iter().filter_map(|(s, c)| { let x = c.state(); if x.is_none() { sock::shut(raw(s), 2); } x.map(|x| format!("{}:{x}", f(raw(s)))) })).collect::<Vec<_>>().join(",") }
    pub fn resume(k: &str, m: &mut Machine) -> Option<Adb> {
        let mut v = k.split(',');
        let l: TcpListener = unsafe { back(v.next()?)? };
        let _ = l.set_nonblocking(true);
        sock::alone(raw(&l));
        on(m);
        Some(Adb { l, c: v.filter_map(|x| { let (f, s) = x.split_once(':')?; let f = unsafe { back(f)? }; quick(&f); let mut c = Conn::resume(s)?; c.listen(m); Some((f, c)) }).collect(), buf: vec![] })
    }
}
/// False if nothing could be sent.
fn send(h: Sock, c: &mut Conn) -> bool {
    let mut n = 0;
    while n < c.out.len() { match sock::send(h, &c.out[n..]) { Ok(k) if k > 0 => n += k, Err(11) => break, _ => { c.dead = true; break; } } }
    if n == c.out.len() { if c.out.capacity() > 32 << 10 { c.out = vec![]; } else { c.out.clear(); } } else { c.out.drain(..n); }
    n > 0
}
pub fn on(m: &mut Machine) { m.vm.ext.adb = Some(Box::new(Side::default())); }
