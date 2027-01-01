//! Programs for ARM64 that an app starts (ProcessBuilder, a shell script): each is a process of its own, as in Android. It is this same program once more, without
//! a window and without an app (`--program`). What it is told comes on its input: first what to run, then pieces of what the program reads, each with its length.
//! A piece without anything is the end of that; the end of the pipe itself means that whoever started it is gone, and then it goes, too.
use crate::os::{page, sock};
use tinydroid_core::vm::{Prog, Program};
use std::collections::VecDeque;
use std::io::{Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{fence, AtomicU32, Ordering};
use std::sync::{Condvar, Mutex, OnceLock};

/// With what this device was started, as far as another process has to know
pub static WITH: OnceLock<Vec<String>> = OnceLock::new();
/// Files of this computer that the device has for this run only: their name there and here. A program of an app sees them, too.
static LENT: Mutex<Vec<String>> = Mutex::new(vec![]);
pub fn lend(name: &str, file: &str) { LENT.lock().unwrap().extend([name.into(), file.into()]); }
/// As much as a pipe of Linux holds
const FULL: usize = 64 << 10;
/// As much is copied at once
const PART: usize = 16 << 10;

/// Bytes on their way between the app and a thread that only copies. On Windows such a thread may not look into the program's heap, where pages can be away or half
/// filled (win/heap.rs): so this lies elsewhere, and nobody who copies needs memory.
struct Pipe { s: Mutex<Ring>, c: Condvar, held: AtomicU32 }
/// `end`: nothing more comes, or nobody wants more; `gone`: whoever had the program has left it; `side`: pieces for one at a terminal, which go first
struct Ring { at: usize, n: usize, end: bool, gone: bool, b: [u8; FULL], side: [u8; PART], m: usize }
const _: () = assert!(tinydroid_core::adb::kin::PIECE + 9 <= PART);
impl Ring {
    /// As much as there is room for
    fn put(&mut self, b: &[u8]) -> usize {
        let n = b.len().min(FULL - self.n);
        let to = (self.at + self.n) % FULL;
        let k = n.min(FULL - to);
        self.b[to..to + k].copy_from_slice(&b[..k]);
        self.b[..n - k].copy_from_slice(&b[k..n]);
        self.n += n;
        n
    }
    fn get(&mut self, b: &mut [u8]) -> usize {
        let n = b.len().min(self.n);
        let k = n.min(FULL - self.at);
        b[..k].copy_from_slice(&self.b[self.at..self.at + k]);
        b[k..n].copy_from_slice(&self.b[..n - k]);
        (self.at, self.n) = ((self.at + n) % FULL, self.n - n);
        n
    }
    fn all(&mut self) -> Vec<u8> { let mut v = vec![0; self.n]; self.get(&mut v); v }
}
impl Pipe { fn end(&self) { self.s.lock().unwrap().end = true; self.c.notify_all(); } }
/// One of those who have it
struct End(*mut Pipe);
unsafe impl Send for End {}
impl End {
    fn new() -> Result<End, i32> {
        let p = page::own(std::mem::size_of::<Pipe>()) as *mut Pipe;
        if p.is_null() { return Err(12); }
        // (the bytes are zeros already)
        unsafe { (&raw mut (*p).c).write(Condvar::new()); (&raw mut (*p).held).write(AtomicU32::new(1)); }
        Ok(End(p))
    }
}
impl Clone for End { fn clone(&self) -> End { self.held.fetch_add(1, Ordering::Relaxed); End(self.0) } }
impl std::ops::Deref for End { type Target = Pipe; fn deref(&self) -> &Pipe { unsafe { &*self.0 } } }
impl Drop for End { fn drop(&mut self) { if self.held.fetch_sub(1, Ordering::Release) == 1 { fence(Ordering::Acquire); page::give(self.0 as *mut u8, std::mem::size_of::<Pipe>()); } } }

struct Running { child: Child, to: End, from: [End; 2] }
fn text(b: &mut Vec<u8>, l: &[String]) { b.extend((l.len() as u32).to_le_bytes()); for s in l { b.extend((s.len() as u32).to_le_bytes()); b.extend(s.as_bytes()); } }
/// What the app writes goes to the program, in pieces
fn feed((to, mut i): (End, ChildStdin)) {
    let (mut b, mut over) = ([0u8; 4 + PART], false);
    // the pipe stays open for as long as somebody has this program
    loop {
        let (n, side, end) = {
            let mut s = to.s.lock().unwrap();
            while s.n == 0 && s.m == 0 && !s.gone && (over || !s.end) { s = to.c.wait(s).unwrap(); }
            if s.gone { return; }
            let m = std::mem::take(&mut s.m);
            if m > 0 { b[..m].copy_from_slice(&s.side[..m]); }
            let n = if m > 0 { m } else { s.get(&mut b[4..]) };
            (n, m > 0, s.end && s.n == 0 && !over)
        };
        sock::stir();
        let n = if side { n } else { b[..4].copy_from_slice(&(n as u32).to_le_bytes()); if n > 0 { 4 + n } else { 0 } };
        if n > 0 && i.write_all(&b[..n]).and_then(|_| i.flush()).is_err() { to.end(); return; }
        if end && !side { over = true; let _ = i.write_all(&[0; 4]).and_then(|_| i.flush()); }
    }
}
/// What the program writes comes back.
fn fetch<R: Read>((p, mut f): (End, R)) {
    let mut b = [0u8; PART];
    'all: loop {
        let n = match f.read(&mut b) { Ok(0) => break, Ok(n) => n, Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue, Err(_) => break };
        let mut at = 0;
        while at < n {
            let mut s = p.s.lock().unwrap();
            while s.n == FULL && !s.end { s = p.c.wait(s).unwrap(); }
            if s.end { break 'all; }
            at += s.put(&b[at..n]);
            drop(s);
            sock::stir();
        }
    }
    p.end();
    sock::stir();
}

pub fn start(p: &Program) -> Result<Box<dyn Prog>, i32> {
    let me = std::env::current_exe().map_err(|_| 2)?;
    sock::door();
    let mut b = vec![0; 4];
    for l in [&vec![p.path.clone(), p.cwd.clone(), p.who.clone(), p.tty.clone(), p.me.map(|x| x.to_string()).join(" "), p.open.clone()], &p.more, &p.args, &p.env, &p.names, &p.libs, &LENT.lock().unwrap()] { text(&mut b, l); }
    let n = b.len() as u32 - 4;
    b[..4].copy_from_slice(&n.to_le_bytes());
    let (to, from) = (End::new()?, [End::new()?, End::new()?]);
    let mut c = Command::new(me);
    c.arg("--program").args(WITH.get().into_iter().flatten()).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    // with these it would write into the files of this process, or among what the program says
    for n in ["TINYDROID_PID", "TINYDROID_CPU", "TINYDROID_HEAP", "TINYDROID_WROTE", "TINYDROID_TRAFFIC"] { c.env_remove(n); }
    // (in tests: it looks at its memory, too, but does not say so among what the app reads)
    if std::env::var_os("TINYDROID_STRICT_HEAP").is_some() { c.env("TINYDROID_STRICT_HEAP", "still"); }
    let child = c.spawn().map_err(|_| 11)?;
    page::ours(&child);
    let mut r = Running { child, to, from };
    let (mut i, o, e) = (r.child.stdin.take().unwrap(), r.child.stdout.take().unwrap(), r.child.stderr.take().unwrap());
    // (that is little, and a pipe has room for it)
    i.write_all(&b).and_then(|_| i.flush()).map_err(|_| 11)?;
    if !page::lone(feed, (r.to.clone(), i)) || !page::lone(fetch, (r.from[0].clone(), o)) || !page::lone(fetch, (r.from[1].clone(), e)) { return Err(11); }
    Ok(Box::new(r))
}
impl Prog for Running {
    fn put(&mut self, b: &[u8]) -> Option<usize> { let mut s = self.to.s.lock().unwrap(); if s.end { return None; } let n = s.put(b); self.to.c.notify_all(); Some(n) }
    fn shut(&mut self) { self.to.end(); }
    fn tell(&mut self, kind: u8, b: &[u8]) -> bool {
        let mut s = self.to.s.lock().unwrap();
        let (at, n) = (s.m, 4 + b.len());
        if at + n > s.side.len() { return false; }
        s.side[at..at + 4].copy_from_slice(&((kind as u32) << 24 | b.len() as u32).to_le_bytes());
        s.side[at + 4..at + n].copy_from_slice(b);
        s.m += n;
        self.to.c.notify_all();
        true
    }
    fn get(&mut self, k: usize) -> Option<Vec<u8>> { let p = &self.from[k]; let mut s = p.s.lock().unwrap(); if s.n == 0 && s.end { return None; } let v = s.all(); p.c.notify_all(); Some(v) }
    fn leave(&mut self, k: usize) { self.from[k].end(); }
    fn code(&mut self) -> Option<i32> {
        let s = self.child.try_wait().ok().flatten()?;
        #[cfg(unix)]
        if let Some(k) = std::os::unix::process::ExitStatusExt::signal(&s) { return Some(128 + k); }
        Some(s.code().unwrap_or(255))
    }
}
impl Drop for Running { fn drop(&mut self) { let _ = self.child.kill(); let _ = self.child.wait(); for p in [&self.to, &self.from[0], &self.from[1]] { let mut s = p.s.lock().unwrap(); (s.end, s.gone) = (true, true); drop(s); p.c.notify_all(); } } }

// ---- the other side ----
fn number(r: &mut impl Read) -> Option<usize> { let mut b = [0u8; 4]; r.read_exact(&mut b).ok()?; Some(u32::from_le_bytes(b) as usize) }
fn piece(r: &mut impl Read, n: usize) -> Option<Vec<u8>> { let mut v = vec![]; (r.take(n as u64).read_to_end(&mut v).ok()? == n).then_some(v) }
fn told(r: &mut impl Read) -> Option<(Program, Vec<String>)> {
    let n = number(r)?;
    let b = piece(r, n)?;
    let mut b = &b[..];
    let mut list = || -> Option<Vec<String>> { (0..number(&mut b)?).map(|_| { let n = number(&mut b)?; piece(&mut b, n).map(|v| String::from_utf8_lossy(&v).into_owned()) }).collect() };
    let mut first = list()?.into_iter();
    Some((Program { path: first.next()?, cwd: first.next()?, who: first.next()?, tty: first.next()?, me: first.next()?.split(' ').map(|x| x.parse().ok()).collect::<Option<Vec<u64>>>()?.try_into().ok()?, open: first.next()?, more: list()?, args: list()?, env: list()?, names: list()?, libs: list()? }, list()?))
}
/// Be the program: does not come back.
pub fn be(m: impl FnOnce(&[String]) -> Result<tinydroid_core::machine::Machine, String>) -> Result<(), String> {
    use tinydroid_core::{a64::child, vfs::{FKind, Far, OpenFile}};
    use std::{cell::RefCell, rc::Rc};
    let mut r = std::io::stdin();
    let (p, lent) = told(&mut r).ok_or("nobody says what to run")?;
    let mut m = m(&lent)?;
    *LENT.lock().unwrap() = lent;
    sock::door();
    // as on Linux: whoever writes more than that waits for a reader, and hears if there is none
    tinydroid_core::vfs::FULL.store(FULL, Ordering::Relaxed);
    let input = End::new().map_err(|_| "no memory")?;
    // (nothing is packed in this process, so this one may use the heap)
    static TOLD: Mutex<VecDeque<(u8, Vec<u8>)>> = Mutex::new(VecDeque::new());
    fn hear(i: End) {
        let mut r = std::io::stdin();
        loop {
            let Some(n) = number(&mut r) else { std::process::exit(137) };
            match if n == 0 { Some(vec![]) } else { piece(&mut r, n & 0xff_ffff) } {
                None => std::process::exit(137),
                Some(b) if n >> 24 != 0 => { TOLD.lock().unwrap().push_back(((n >> 24) as u8, b)); sock::stir(); }
                Some(b) if b.is_empty() => { i.end(); sock::stir(); }
                Some(b) => { let mut b = &b[..]; while !b.is_empty() { let mut s = i.s.lock().unwrap(); while s.n == FULL { s = i.c.wait(s).unwrap(); } b = &b[s.put(b)..]; drop(s); sock::stir(); } }
            }
        }
    }
    #[cfg(unix)]
    let parent = std::os::unix::process::parent_id();
    if !page::lone(hear, input.clone()) { return Err("no thread".into()); }
    let q: [Rc<RefCell<VecDeque<u8>>>; 3] = Default::default();
    for (k, q) in q.iter().enumerate() { let q = Some(q.clone()); m.vm.ext.files.fds[k] = Some(Rc::new(RefCell::new(OpenFile { kind: if k == 0 { FKind::Chan(q, None) } else { FKind::Chan(None, q) }, pos: 0, flags: (k > 0) as i32, path: String::new() }))); }
    let tty = tinydroid_core::pty::Pty::over_there(&p.tty);
    if let Some((on, t)) = &tty {
        m.vm.ext.files.terminal(t);
        for k in 0..3 { if on >> k & 1 != 0 { m.vm.ext.files.fds[k] = Some(Rc::new(RefCell::new(OpenFile { kind: FKind::Pty(tinydroid_core::pty::End::new(t, false)), pos: 0, flags: 2, path: "/dev/pts/0".into() }))); } }
    }
    let far = |kind: u8, q: &Rc<RefCell<VecDeque<u8>>>| Far { kind, q: q.clone(), want: Default::default(), asked: false };
    m.vm.ext.files.far.push(far(4, &q[0]));
    // what it has open beyond the first three, to write
    let mut more: Vec<(u8, Rc<RefCell<VecDeque<u8>>>)> = vec![];
    for (i, s) in p.more.iter().enumerate() {
        let Some((n, k)) = s.split_once(' ').and_then(|(n, k)| Some((n.parse::<usize>().ok()?, k))) else { continue };
        let q: Rc<RefCell<VecDeque<u8>>> = Default::default();
        let l = &mut m.vm.ext.files;
        let new = |kind, flags| Some(Rc::new(RefCell::new(OpenFile { kind, pos: 0, flags, path: String::new() })));
        let f = match (k, &tty) {
            ("t", Some((_, t))) => new(FKind::Pty(tinydroid_core::pty::End::new(t, false)), 2),
            ("r", _) => { l.far.push(far(48 + i as u8, &q)); new(FKind::Chan(Some(q), None), 0) }
            ("w", _) => { more.push((i as u8, q.clone())); new(FKind::Chan(None, Some(q)), 1) }
            // both ways
            ("b", _) => { let w: Rc<RefCell<VecDeque<u8>>> = Default::default(); l.far.push(far(48 + i as u8, &q)); more.push((i as u8, w.clone())); new(FKind::Chan(Some(q), Some(w)), 2) }
            _ => k.parse::<usize>().ok().and_then(|k| l.fds.get(k).cloned().flatten()),
        };
        if l.fds.len() <= n { l.fds.resize_with(n + 1, || None); }
        l.fds[n] = f;
    }
    // everything has pieces, see `Prog::get`
    let say = |kind: u8, b: &[u8]| { let mut w = std::io::stdout().lock(); w.write_all(&((kind as u32) << 24 | b.len() as u32).to_le_bytes()).and_then(|_| w.write_all(b)).and_then(|_| w.flush()) };
    let (mut asked, mut left) = (false, false);
    // (its input belongs to the program alone, or nobody could see its end)
    let [i, o, e] = q;
    drop(i);
    let mut out = [Some(o), Some(e)];
    for n in p.names.chunks(2) { m.vm.ext.files.fs.name(&n[0], &n[1]); }
    for l in p.libs.chunks(2) { tinydroid_core::fw::os::show(&mut m.vm, &l[0], &l[1]); }
    // it sees what a program of that user sees
    if !p.who.is_empty() { let w = &m.vm.ext.files.watch; w.shell.set(true); if p.who == "shell" { m.vm.ext.app_uid = tinydroid_core::adb::SHELL as _; } else { *w.user.borrow_mut() = Some(p.who.clone()); } }
    // servers of the device are there for all of its processes. (Who takes any free port gets another one here than in the app)
    let mut kin = tinydroid_core::adb::kin::Kin::default();
    m.vm.ext.files.port = (p.me[0] % 28_000) as u16;
    kin.hear(&mut m.vm.ext.files, p.open.as_bytes());
    tinydroid_core::a64::proc::program(&mut m.vm, &p)?;
    loop {
        let d = m.step(20_000_000);
        // `hear` does not see the end of the pipe as long as there is something in front of it that the program does not read
        #[cfg(unix)]
        if std::os::unix::process::parent_id() != parent { std::process::exit(137); }
        m.events();
        let mut moved = false;
        let mut told = std::mem::take(&mut *TOLD.lock().unwrap());
        // (5: nobody reads what it says)
        told.retain(|(kind, b)| match kind { 4 => { b.iter().for_each(|s| child::heard(&mut m.vm, *s as u32)); false } 5 => { (out[0], moved) = (None, true); false } 7 => { kin.hear(&mut m.vm.ext.files, b); moved = true; false } _ => true });
        // (this goes first: what it says next may be that it listens)
        while let Some(b) = kin.say(&mut m.vm.ext.files, false) { moved = true; let _ = say(7, &b); }
        let l = &mut m.vm.ext.files.far;
        // (nothing: that was all)
        let mut got = |l: &mut Vec<Far>, kind: u8, b: &[u8]| { moved = true; if let Some(i) = l.iter().position(|x| x.kind == kind) { if b.is_empty() { l.remove(i); } else { l[i].q.borrow_mut().extend(b); (l[i].want, l[i].asked) = (Default::default(), false); } } };
        told.retain(|(kind, b)| if *kind < 16 { true } else { got(l, *kind + 32, b); false });
        { let mut s = input.s.lock().unwrap(); if s.n > 0 { got(l, 4, &s.all()); input.c.notify_all(); } if s.end && s.n == 0 && l.iter().any(|x| x.kind == 4) { got(l, 4, &[]); } }
        // (what the program itself has closed nobody fetches any more)
        l.retain_mut(|x| { if x.want.get() && !x.asked { x.asked = true; let _ = say(x.kind, &[]); } Rc::strong_count(&x.q) > 1 });
        more.retain_mut(|(i, q)| {
            let open = Rc::strong_count(q) > 1;
            let b: Vec<u8> = q.borrow_mut().drain(..).collect();
            if !b.is_empty() { moved = true; let _ = b.chunks(1 << 20).try_for_each(|b| say(16 + *i, b)); }
            if !open { let _ = say(16 + *i, &[]); }
            open
        });
        if let Some((_, t)) = &tty {
            for (kind, b) in told {
                moved = true;
                match (kind, &b[..]) {
                    (1, b) => { asked = false; t.feed(b); }
                    (2, b) if b.len() == 8 => { t.size.set([0, 2, 4, 6].map(|k| u16::from_le_bytes([b[k], b[k + 1]]))); child::strike(&mut m.vm, t, 28); }
                    (3, [s, ..]) => { tinydroid_core::adb::exec::strike(&mut m.vm, t, *s); child::strike(&mut m.vm, t, *s); }
                    _ => {}
                }
            }
            let b: Vec<u8> = t.out.q.borrow_mut().drain(..).collect();
            if !b.is_empty() { moved = true; let _ = b.chunks(1 << 20).try_for_each(|b| say(0, b)); }
            if t.changed.take() { let _ = say(3, &t.settings()); }
            if t.want.take() && !asked && t.inp.q.borrow().is_empty() { asked = true; let _ = say(2, &[]); }
        }
        for (k, o) in out.iter_mut().enumerate() {
            let b: Vec<u8> = match o { Some(q) if !q.borrow().is_empty() => q.borrow_mut().drain(..).collect(), _ => continue };
            moved = true;
            let ok = if k == 0 { b.chunks(1 << 20).try_for_each(|b| say(1, b)) } else { std::io::stderr().lock().write_all(&b) }.is_ok();
            if !ok { *o = None; }
        }
        if moved { m.vm.ext.files.stirred = true; if m.vm.exit_code.is_none() { continue; } }
        // (by a signal: that is more than its code says)
        let mut end = |m: &mut tinydroid_core::machine::Machine, fell: i32, c: i32| { while let Some(b) = kin.say(&mut m.vm.ext.files, true) { let _ = say(7, &b); } if fell != 0 { let _ = say(6, &[fell as u8]); } let _ = std::io::stdout().flush(); std::process::exit(c & 255) };
        let fell = m.vm.proc().fell;
        if let Some(c) = m.vm.exit_code { end(&mut m, fell, c); }
        if !tinydroid_core::a64::proc::lives(&mut m.vm) { let f = match m.vm.proc().fell { 0 => 6, f => f }; end(&mut m, f, 128 + f); }
        // the program itself is over, and children of it go on
        if let Some(c) = m.vm.proc().code.filter(|_| !left) { left = true; let _ = say(5, &c.to_le_bytes()); }
        if let Some(c) = child::over(&mut m.vm) { let f = m.vm.proc().fell; end(&mut m, f, c); }
        if child::shift(&mut m.vm) { continue; }
        if d > 0 { sock::rest(d.min(child::next(&mut m.vm)).min(1_000_000_000)); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Whatever is put in and taken out in pieces of any length comes out as it went in, also around the end of the ring
    #[test]
    fn ring() {
        let e = End::new().unwrap();
        let mut s = e.s.lock().unwrap();
        let (mut last, mut seed, mut want) = (0u8, 7u32, VecDeque::new());
        for _ in 0..4000 {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            let n = (seed >> 16) as usize % 40000;
            if seed & 1 << 20 != 0 {
                let b: Vec<u8> = (1..=n).map(|k| last.wrapping_add(k as u8)).collect();
                let m = s.put(&b);
                assert_eq!(m, n.min(FULL - want.len()));
                want.extend(&b[..m]);
                last = want.back().copied().unwrap_or(last);
            } else {
                let mut b = vec![0; n];
                let m = s.get(&mut b);
                assert_eq!(m, n.min(want.len()));
                assert!(b[..m].iter().copied().eq(want.drain(..m)));
            }
            assert_eq!(s.n, want.len());
        }
        assert!(s.all().into_iter().eq(want));
    }
}
