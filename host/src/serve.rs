//! The screen in a browser window on this computer. One listener, one viewer,
//! nothing blocks, and both descriptors survive the switch to another app.
use tinydroid_core::fw::view::Pane;
use tinydroid_core::gfx::geom::IRect;
use tinydroid_core::machine::*;
use tinydroid_core::{lang, tr};
use std::io::Write;
use std::net::*;
#[cfg(unix)]
use std::os::fd::*;
#[cfg(windows)]
use std::os::windows::io::*;
use crate::os::sock::{self, Sock};
#[cfg(unix)]
pub fn raw(s: &impl AsRawFd) -> Sock { s.as_raw_fd() }
#[cfg(windows)]
pub fn raw(s: &impl AsRawSocket) -> Sock { s.as_raw_socket() as Sock }
/// A socket that came from the process before
#[cfg(unix)]
pub unsafe fn back<T: FromRawFd>(s: &str) -> Option<T> { Some(T::from_raw_fd(s.parse().ok()?)) }
#[cfg(windows)]
pub unsafe fn back<T: FromRawSocket>(s: &str) -> Option<T> { Some(T::from_raw_socket(crate::os::sock::adopt(s.parse().ok()?) as _)) }

/// Where the screen of the device is and somebody who uses it: a page in a browser (here), or a window (unix/screen.rs)
pub trait Front {
    /// What the next process needs to go on with it
    fn keep(&mut self) -> Option<String>;
    /// Sleep until something happens there or on a socket, at most `ns`.
    fn sleep(&self, ns: u64, more: Vec<(Sock, bool)>);
    fn tell(&mut self, s: &str);
    /// Does somebody want to hear it?
    fn listening(&self) -> bool;
    /// 48 kHz stereo
    fn hear(&mut self, pcm: &[i16]);
    /// Input in, pixels out.
    fn pump(&mut self, m: &mut Machine);
    /// An app that somebody has brought
    fn opened(&mut self) -> Option<String>;
    fn ready(&self) -> bool;
    fn turned(&mut self, w: i32, h: i32);
    /// Lines of the part `all` of the picture; `more`: another part follows
    fn show(&mut self, all: &IRect, part: &IRect, px: &[u8], stride: usize, more: bool);
    #[cfg(browser_video)]
    fn kept(&mut self, _w: i32, _h: i32) -> Option<tinydroid_core::vm::Sheets> { None }
    #[cfg(browser_video)]
    fn there(&mut self) {}
    /// This lies above it, in pixels of the monitor. False: there is no way to show that
    fn over(&mut self, _p: Option<&Pane>) -> bool { false }
    fn title(&mut self, _t: &str) {}
    /// Ask somebody for a file. False: there is no way to
    fn pick(&mut self) -> bool { false }
    /// Has somebody closed it?
    fn closing(&mut self) -> bool { false }
    /// It is not there any more, and will not come back.
    fn gone(&self) -> bool { false }
}
/// `guests`: who has come and is not the screen. `data`: the storage folder, for files that are dropped on the page. `open`: an app that came that way.
pub struct Serve { l: TcpListener, c: Option<Client>, guests: Vec<Client>, pub data: String, pub open: Option<String>, pub size: (i32, i32), /* what lies above the picture, for a page that comes later */ pub pane: Vec<u8> }
/// A file on its way in: what is there so far, where it goes, and how many bytes are missing
struct Gift { f: std::fs::File, part: String, dir: String, name: String, left: u64 }
/// `busy`: so many parts of the picture are on their way to the window; `new`: it has not got any yet; `held`: the keys that are down there;
/// `long`: what has come of a message that is in pieces
struct Client {
    #[cfg(browser_video)] video: Option<Box<crate::os::encode::Video>>,
    literal: bool, long: (u8, Vec<u8>), gift: Option<Gift>, s: TcpStream, up: bool, sound: bool, inp: Vec<u8>, out: Vec<u8>, busy: u32, new: bool, held: Vec<i32> }
/// So long can a message from the page be. Files come in pieces of 32 KiB, so this is for texts.
const MOST: usize = 16 << 20;
/// A line as runs of equal pixels and of others
fn runs(row: &[u32], o: &mut Vec<u8>) {
    let run = |i: usize| row[i..].iter().take_while(|v| **v == row[i]).count();
    let mut i = 0;
    while i < row.len() {
        let k = run(i);
        if k >= 3 { o.extend((k as u32).to_le_bytes()); o.extend(row[i].to_le_bytes()); i += k; continue; }
        let a = i;
        while i < row.len() && i - a < 0xffff { let k = run(i); if k >= 3 { break; } i += k; }
        o.extend((0x8000_0000 | (i - a) as u32).to_le_bytes());
        for v in &row[a..i] { o.extend(v.to_le_bytes()); }
    }
}
fn sha1(d: &[u8]) -> Vec<u8> { let mut h = tinydroid_core::crypto::Hash::new(tinydroid_core::crypto::SHA1); h.update(d); h.finish() }
fn b64(d: &[u8]) -> String { let a = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"; d.chunks(3).map(|c| { let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32; (0..4).map(|i| if i <= c.len() { a[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }).collect::<String>() }).collect() }
impl Client {
    fn video(&self) -> bool {
        #[cfg(browser_video)]
        if self.video.is_some() { return true; }
        false
    }
    #[cfg(browser_video)]
    fn pictures(&mut self, m: &mut Machine) {
        while self.out.is_empty() {
            let Some((id, key, packet)) = self.video.as_mut().and_then(|v| v.packet()) else { break; };
            // Width 0 is audio. Reserve 65535 for one complete Annex B access unit.
            self.piece(2, &[255, 255, key as u8, 0], false);
            self.piece(0, &id.to_le_bytes(), false);
            self.piece(0, &packet, true);
            if !self.flow() { break; }
        }
        if self.video.as_ref().is_some_and(|v| v.failed) {
            self.video = None;
            self.send(1, b"pixels");
            m.expose(IRect::new(0, 0, i32::MAX >> 1, i32::MAX >> 1));
        }
    }
    fn new(s: TcpStream, up: bool) -> Client { let _ = s.set_nonblocking(true); let _ = s.set_nodelay(true); Client {
        #[cfg(browser_video)] video: None,
        literal: std::env::var_os("TINYDROID_LITERAL_ROWS").is_some(), long: (0, vec![]), gift: None, s, up, sound: false, inp: vec![], out: vec![], busy: 0, new: true, held: vec![] } }
    fn send(&mut self, op: u8, d: &[u8]) { self.piece(op, d, true) }
    /// A message can come in pieces: the first one says what it is, the others are 0.
    fn piece(&mut self, op: u8, d: &[u8], last: bool) {
        self.out.push(if last { 0x80 } else { 0 } | op);
        match d.len() { n if n < 126 => self.out.push(n as u8), n if n < 65536 => { self.out.push(126); self.out.extend((n as u16).to_be_bytes()); } n => { self.out.push(127); self.out.extend((n as u64).to_be_bytes()); } }
        self.out.extend_from_slice(d);
    }
    /// False when the connection is over.
    fn flow(&mut self) -> bool {
        let mut b = [0u8; 16384];
        // not through `std`: what waits in `out` may be locked by cold.rs, and the system does not open it
        let h = raw(&self.s);
        loop { match sock::recv(h, &mut b, false) { Ok((0, _)) => return false, Ok((n, _)) => self.inp.extend_from_slice(&b[..n]), Err(11) => break, Err(4) => {} Err(_) => return false } }
        while !self.out.is_empty() { match sock::send(h, &self.out) { Ok(0) => return false, Ok(n) => { self.out.drain(..n); } Err(11) => break, Err(4) => {} Err(_) => return false } }
        true
    }
    /// Answers plain requests and turns one into a web socket.
    fn hello(&mut self) -> bool {
        let e = match self.inp.windows(4).position(|w| w == b"\r\n\r\n") { Some(e) => e, None => return self.inp.len() < 16384 };
        let q = String::from_utf8_lossy(&self.inp[..e]).into_owned();
        self.inp.drain(..e + 4);
        let get = |k: &str| q.lines().find_map(|l| { let (n, v) = l.split_once(':')?; if n.eq_ignore_ascii_case(k) { Some(v.trim().to_string()) } else { None } }).unwrap_or_default();
        let host = get("Host");
        // only pages of this very server may look at the screen
        let local = matches!(host.rsplit_once(':').map_or(host.as_str(), |x| x.0), "localhost" | "127.0.0.1" | "[::1]");
        if local && q.starts_with("GET /ws ") && get("Origin") == format!("http://{host}") {
            let k = b64(&sha1(format!("{}258EAFA5-E914-47DA-95CA-C5AB0DC85B11", get("Sec-WebSocket-Key")).as_bytes()));
            let protocol = "";
            #[cfg(browser_video)]
            let protocol = match get("Sec-WebSocket-Protocol").as_str() {
                p @ ("td-h264" | "td-h265") => {
                    self.video = Some(Box::new(crate::os::encode::Video::new(p == "td-h265")));
                    if p == "td-h265" { "Sec-WebSocket-Protocol: td-h265\r\n" } else { "Sec-WebSocket-Protocol: td-h264\r\n" }
                }
                _ => protocol,
            };
            self.out.extend(format!("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {k}\r\n{protocol}\r\n").bytes());
            self.up = true;
        } else {
            let (st, b) = if local && q.starts_with("GET / ") { ("200 OK", lang::page(include_str!("serve.html")).replace("/* gamepad */", include_str!("../../web/www/gamepad.js"))) } else { ("404 Not Found", String::new()) };
            #[cfg(browser_video)]
            let b = b.replace("/* video */", include_str!("serve/video.js"));
            self.out.extend(format!("HTTP/1.1 {st}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{b}", b.len()).bytes());
        }
        true
    }
    /// The next message that is there as a whole. A browser may send a long one in pieces: the first says what it is, the others say 0, and the last one has the bit 0x80.
    fn next(&mut self) -> Option<(u8, Vec<u8>)> {
        loop {
            let b = &self.inp;
            if b.len() < 6 { return None; }
            let (n, h) = match b[1] & 127 { 126 => (u16::from_be_bytes([b[2], b[3]]) as u64, 4), 127 if b.len() < 14 => return None, 127 => (u64::from_be_bytes(b[2..10].try_into().unwrap()), 10), n => (n as u64, 2) };
            // nobody writes that much: rather the connection ends than the memory
            if n > (MOST - self.long.1.len()) as u64 { return Some((8, vec![])); }
            let n = n as usize;
            if b[1] & 128 == 0 { return Some((8, vec![])); } // a frame without a mask can never be read; end it as a close does, so held keys are released
            if b.len() < h + 4 + n { return None; }
            let k: [u8; 4] = b[h..h + 4].try_into().unwrap();
            let (op, last) = (b[0] & 15, b[0] & 128 != 0);
            let d: Vec<u8> = b[h + 4..h + 4 + n].iter().enumerate().map(|(i, x)| x ^ k[i % 4]).collect();
            self.inp.drain(..h + 4 + n);
            // a long text is rare, its room is not kept
            if self.inp.is_empty() && self.inp.capacity() > 64 << 10 { self.inp = vec![]; }
            // such as the end of the connection: that may come between two pieces
            if op >= 8 { return Some((op, d)); }
            if op != 0 { self.long = (op, d); } else { self.long.1.extend(d); }
            if last { return Some(std::mem::take(&mut self.long)); }
        }
    }
}
impl Gift {
    fn new(data: &str, size: u64, name: &str) -> Option<Gift> {
        let n: String = name.chars().map(|c| if c < ' ' || "/\\:*?\"<>|".contains(c) { '_' } else { c }).collect();
        let n = n.trim().trim_start_matches('.').to_string();
        if n.is_empty() { return None; }
        let dir = format!("{data}/{}", if [".apk", ".xapk", ".apks", ".apkm", ".apk+"].iter().any(|x| n.to_lowercase().ends_with(x)) { "data/app" } else { "storage/emulated/0/Download" });
        let _ = std::fs::create_dir_all(&dir);
        let part = format!("{dir}/.{n}.part");
        Some(Gift { f: std::fs::File::create(&part).ok()?, part, dir, name: n, left: size })
    }
    /// All of it is there: give it its name. Returns that, and whether it is an app.
    fn done(self) -> Option<(String, bool)> {
        let Gift { f, part, dir, name, left } = self;
        drop(f);
        let app = dir.ends_with("/app");
        if left != 0 { let _ = std::fs::remove_file(part); return None; }
        let (a, z) = name.rsplit_once('.').map_or((name.clone(), String::new()), |x| (x.0.into(), format!(".{}", x.1)));
        let (mut n, mut k) = (name.clone(), 1);
        while !app && std::path::Path::new(&format!("{dir}/{n}")).exists() { n = format!("{a} ({k}){z}"); k += 1; }
        std::fs::rename(part, format!("{dir}/{n}")).ok()?;
        Some((n, app))
    }
}
/// Copy a file of this computer into the device: its name there, and whether it is an app
#[cfg(unix)]
pub fn take(data: &str, path: &str) -> Option<(String, bool)> {
    let mut f = std::fs::File::open(path).ok().filter(|f| f.metadata().is_ok_and(|m| m.is_file()))?;
    let mut g = Gift::new(data, 0, std::path::Path::new(path).file_name()?.to_str()?)?;
    if std::io::copy(&mut f, &mut g.f).is_err() { g.left = 1; }
    g.done()
}
impl Serve {
    pub fn new(port: u16) -> Result<Serve, String> { let l = TcpListener::bind((Ipv4Addr::LOCALHOST, port)).map_err(|e| format!("port {port}: {e}"))?; let _ = l.set_nonblocking(true); crate::net::listens(&l); Ok(Serve { l, c: None, guests: vec![], data: String::new(), open: None, size: (0, 0), pane: vec![] }) }
    pub fn resume(s: &str) -> Option<Serve> { let v: Vec<&str> = s.split(',').collect(); unsafe { let l: TcpListener = back(v.first()?)?; let _ = l.set_nonblocking(true); crate::net::listens(&l); crate::os::sock::alone(raw(&l)); Some(Serve { guests: vec![], data: String::new(), open: None, size: (0, 0), pane: vec![], l, c: v.get(1).and_then(|f| back(f)).map(|f| { crate::os::sock::alone(raw(&f)); let mut c = Client::new(f, true); c.sound = v.get(2) == Some(&"1"); c }) }) } }
    /// Answers whoever comes, and waits for nobody: browsers open connections ahead and say nothing on them. Back comes a page that wants the screen.
    fn meet(&mut self) -> Option<Client> {
        while crate::os::sock::knock(raw(&self.l)) { match self.l.accept() { Ok(x) => self.guests.push(Client::new(x.0, false)), Err(_) => break } }
        // no browser needs that many, and each one takes a descriptor
        self.guests.drain(..self.guests.len().saturating_sub(16));
        self.guests.retain_mut(|g| g.flow() && (g.up || g.hello()));
        self.guests.iter().position(|g| g.up).map(|i| self.guests.remove(i))
    }
    /// The page that had the screen until now hears that another one has it. It does not ask for it again then, or the two would take it from each other for ever.
    fn taken(&mut self) { if let Some(c) = &mut self.c { c.send(1, b"taken"); c.flow(); } }
    /// The page is gone, or another one takes its place: nobody says any more that a key comes up there.
    fn part(&mut self, m: &mut Machine) {
        if let Some(c) = self.c.take() {
            for k in c.held { m.key(1, k, 0); }
            m.key(1, tinydroid_core::keymap::PAD.end, 0); // a swipe can outlast the button
        }
    }
}
impl Front for Serve {
    /// Descriptors for `resume`, which keep the window connected over the change to another app.
    fn keep(&mut self) -> Option<String> { let f = |s: Sock| { crate::os::inherit(s); s.to_string() }; let mut s = f(raw(&self.l)); if let Some(c) = &self.c { if c.up && c.out.is_empty() && !c.video() { s += &format!(",{},{}", f(raw(&c.s)), c.sound as i32); } } Some(s) }
    fn opened(&mut self) -> Option<String> { self.open.take() }
    fn turned(&mut self, w: i32, h: i32) { self.size = (w, h); }
    /// Sleep until something happens on a socket, at most `ns`.
    fn sleep(&self, ns: u64, more: Vec<(crate::os::sock::Sock, bool)>) {
        let mut l = more;
        l.push((raw(&self.l), false));
        for c in self.c.iter().chain(&self.guests) { l.push((raw(&c.s), !c.out.is_empty())); }
        #[cfg(browser_video)]
        let ns = if let Some((fd, time)) = self.c.as_ref().filter(|c| c.out.is_empty()).and_then(|c| c.video.as_ref()?.alarm()) {
            l.push((fd, false));
            ns.min(time)
        } else { ns };
        crate::os::sock::wait(&l, ns);
    }
    fn tell(&mut self, s: &str) { if let Some(c) = &mut self.c { if c.up { c.send(1, s.as_bytes()); } } }
    /// Does somebody want to hear it? Browsers make no sound before the first click.
    fn listening(&self) -> bool { self.c.as_ref().map_or(false, |c| c.up && c.sound) }
    /// 48 kHz stereo. Pictures start with their width, sound starts with 0.
    fn hear(&mut self, pcm: &[i16]) {
        if let Some(c) = &mut self.c { if c.out.len() < 400_000 { let mut o = vec![0u8; 4]; o.extend(pcm.iter().flat_map(|v| v.to_le_bytes())); c.send(2, &o); c.flow(); } }
    }
    /// Input in, pixels out.
    fn pump(&mut self, m: &mut Machine) {
        if let Some(n) = self.meet() { self.taken(); self.part(m); self.c = Some(n); }
        let c = match &mut self.c { Some(c) => c, None => return };
        // (it may know from an app that was there before that somebody writes)
        if std::mem::take(&mut c.new) { c.send(1, format!("fps {}", m.vm.ext.fw.pulse.rate).as_bytes()); c.send(1, format!("typing {}", m.vm.ext.fw.keymap.typing as i32).as_bytes()); c.send(2, if self.pane.is_empty() { &[0, 0, 1, 0] } else { &self.pane }); m.expose(IRect::new(0, 0, i32::MAX >> 1, i32::MAX >> 1)); }
        #[cfg(browser_video)]
        if c.video() { c.pictures(m); }
        let mut ok = c.flow();
        while let Some((op, d)) = c.next() {
            if op == 8 { ok = false; break; }
            if op == 9 { c.send(10, &d); continue; }
            if op == 2 {
                // a piece of a file; the page sends the next one when this one is written
                if let Some(g) = &mut c.gift { if d.len() as u64 <= g.left && g.f.write_all(&d).is_ok() { g.left -= d.len() as u64; } }
                c.send(1, b"more");
                continue;
            }
            let s = String::from_utf8_lossy(&d).into_owned();
            #[cfg(browser_video)]
            if let Some(v) = &mut c.video {
                if s == "pixels" { v.failed = true; continue; }
                if let Some(id) = s.strip_prefix("paint ").and_then(|v| v.parse().ok()) { v.painted(id); continue; }
            }
            let w: Vec<&str> = s.splitn(2, ' ').collect();
            let v: Vec<f32> = w.get(1).map_or(vec![], |x| x.split(' ').filter_map(|n| n.parse().ok()).collect());
            match (w[0], v.len()) {
                ("file", _) => { let (n, name) = w.get(1).and_then(|x| x.split_once(' ')).unwrap_or(("", "")); c.gift = n.parse().ok().and_then(|n| Gift::new(&self.data, n, name)); }
                ("done", _) => { let r = c.gift.take().and_then(|g| g.done()); match r { Some((n, true)) => self.open = Some(format!("/data/app/{n}")), r => { tinydroid_core::fw::sysui::toast(&mut m.vm, &r.map_or(tr!("The file can't be copied").into(), |x| tr!("Copied to Downloads: {0}", x.0)), 5000); } } }
                ("ok", _) => c.busy = c.busy.saturating_sub(1), ("sound", _) => c.sound = true, ("turn", _) => m.turn(""), ("quick", 2) => m.quick(v[0] as i32, v[1]), ("spread", 2) => m.spread(v[0] as i32, v[1]), ("meter", _) => m.tell("Ltinydroid/Prefs;", "meter(Ljava/lang/String;)V", ""), ("fps", 1) => m.fps(v[0] as u32), ("t", 3) => m.touch(v[0] as i32, v[1], v[2]), ("w", 5) => m.wheel(v[0], v[1], v[2], v[3], v[4] != 0.), ("k", 3) => { let k = v[1] as i32; if !tinydroid_core::keymap::PAD.contains(&k) { c.held.retain(|h| *h != k); if v[0] == 0. { c.held.push(k); } } m.key(v[0] as i32, k, v[2] as i32); } ("x", _) => m.text(w.get(1).unwrap_or(&"")), ("c", _) => m.compose(w.get(1).unwrap_or(&"")), _ => {} }
        }
        #[cfg(browser_video)]
        if ok && c.video.as_ref().is_some_and(|v| v.failed) { c.pictures(m); }
        if !ok { self.part(m); }
    }
    /// One picture on its way at a time: a slow window skips, it does not lag. Nobody there: nothing is drawn.
    fn ready(&self) -> bool {
        let Some(c) = &self.c else { return false; };
        if !c.up || c.new || !c.out.is_empty() { return false; }
        #[cfg(browser_video)]
        if let Some(v) = &c.video { return v.ready(); }
        c.busy == 0
    }
    #[cfg(browser_video)]
    fn kept(&mut self, w: i32, h: i32) -> Option<tinydroid_core::vm::Sheets> {
        self.c.as_mut()?.video.as_mut()?.kept(w, h)
    }
    #[cfg(browser_video)]
    fn there(&mut self) { if let Some(v) = self.c.as_mut().and_then(|c| c.video.as_mut()) { v.submit(); } }
    /// A message that begins with 0 and 1 (0 and 0 is sound), then where its lower right corner is on the device and how big it is; nothing more: it is gone
    fn over(&mut self, p: Option<&Pane>) -> bool {
        let mut o: Vec<u8> = [0u16, 1].iter().flat_map(|v| v.to_le_bytes()).collect();
        if let Some(p) = p {
            for v in [p.r, p.b, p.w, p.h] { o.extend((v as u16).to_le_bytes()); }
            for l in p.px.chunks_exact(p.w.max(1) as usize) { runs(l, &mut o); }
        }
        if let Some(c) = &mut self.c { if c.up { c.send(2, &o); c.flow(); } }
        self.pane = if p.is_some() { o } else { vec![] };
        true
    }
    /// New lines, as runs of equal pixels and of others
    fn show(&mut self, all: &IRect, part: &IRect, px: &[u8], stride: usize, _more: bool) {
        let screen = self.size;
        let c = match &mut self.c { Some(c) => c, None => return };
        // The encoder needs complete RGBA pictures. On a 16-bit screen
        // ask for a full lossless refresh through the usual path instead.
        #[cfg(browser_video)]
        if let Some(v) = &mut c.video { v.failed = true; return; }
        let w = part.w() as usize;
        let short = stride < w * 4;
        let mut o: Vec<u8> = Vec::with_capacity(64 << 10);
        if part.t == all.t { for v in [screen.0, screen.1, all.l, all.t, all.w(), all.h()] { o.extend((v as u16).to_le_bytes()); } }
        // Local windows can use one literal run per row without scanning for repeated colours.
        if c.literal && !short && w <= 0xffff {
            o.reserve((w * 4 + 4) * (px.len() / stride));
            for l in px.chunks_exact(stride) {
                o.extend_from_slice(&(0x8000_0000 | w as u32).to_le_bytes());
                let start = o.len();
                o.extend_from_slice(&l[..w * 4]);
                for pixel in o[start..].chunks_exact_mut(4) { pixel[3] = 255; }
            }
        } else {
            let mut row = vec![0u32; w];
            for l in px.chunks_exact(stride) {
                for (x, v) in row.iter_mut().enumerate() { *v = if short { tinydroid_core::gfx::paint::from565(l[x * 2] as u32 | (l[x * 2 + 1] as u32) << 8) } else { u32::from_le_bytes(l[x * 4..x * 4 + 4].try_into().unwrap()) | 0xff00_0000 }; }
                runs(&row, &mut o);
            }
        }
        c.piece(if part.t == all.t { 2 } else { 0 }, &o, part.b == all.b);
        if part.b == all.b { c.busy += 1; }
        // what the system does not take at once would have to stay here: rather wait a moment
        for _ in 0..50 { if !c.flow() || c.out.len() < 128 << 10 { break; } crate::os::sock::wait(&[(raw(&c.s), true)], 4_000_000); }
        if c.out.is_empty() { c.out = vec![]; }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    #[test]
    fn a_page_hears_that_another_one_has_the_screen() {
        let mut s = Serve::new(0).unwrap();
        s.taken(); // nobody was there
        let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        s.c = Some(Client::new(TcpStream::connect(l.local_addr().unwrap()).unwrap(), true));
        let mut page = l.accept().unwrap().0;
        s.taken();
        let mut b = [0; 7];
        page.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        page.read_exact(&mut b).unwrap();
        assert_eq!(&b, b"\x81\x05taken");
    }
    fn client() -> Client { let l = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap(); Client::new(TcpStream::connect(l.local_addr().unwrap()).unwrap(), true) }
    /// A piece of a message as a browser sends it
    fn piece(op: u8, last: bool, d: &[u8]) -> Vec<u8> {
        let mut o = vec![if last { 0x80 } else { 0 } | op];
        match d.len() { n if n < 126 => o.push(0x80 | n as u8), n if n < 65536 => { o.push(0xfe); o.extend((n as u16).to_be_bytes()); } n => { o.push(0xff); o.extend((n as u64).to_be_bytes()); } }
        let k = [7u8, 1, 200, 90];
        o.extend(k);
        o.extend(d.iter().enumerate().map(|(i, x)| x ^ k[i % 4]));
        o
    }
    #[cfg(browser_video)]
    #[test]
    fn only_an_opted_in_local_page_gets_video() {
        for (origin, protocol, expected) in [
            ("http://localhost", "", false),
            ("http://localhost", "td-h265", true),
            ("http://localhost", "td-h264", true),
            ("http://localhost", "unknown", false),
            ("http://other", "td-h264", false),
        ] {
            let mut c = client();
            c.up = false;
            c.inp = format!("GET /ws HTTP/1.1\r\nHost: localhost\r\nOrigin: {origin}\r\nSec-WebSocket-Protocol: {protocol}\r\n\r\n").into_bytes();
            c.hello();
            assert_eq!(c.up, origin == "http://localhost");
            assert_eq!(c.video(), expected);
            assert_eq!(String::from_utf8_lossy(&c.out).contains("Sec-WebSocket-Protocol:"), expected);
        }
    }
    #[test]
    fn long_messages() {
        let mut c = client();
        for n in [0, 125, 126, 65535, 65536, 300_000] {
            let d: Vec<u8> = (0..n).map(|i| (i % 251) as u8).collect();
            let m = piece(1, true, &d);
            // nothing before all of it is there, and what comes behind it is read as well
            for e in [1, 5, 9, 13, m.len() - 1] { if e < m.len() { c.inp = m[..e].to_vec(); assert!(c.next().is_none(), "{n} {e}"); } }
            c.inp = [m, piece(1, true, b"ok")].concat();
            assert!(c.next() == Some((1, d)), "{n}");
            assert_eq!(c.next(), Some((1, b"ok".to_vec())));
            assert_eq!(c.next(), None);
        }
        assert!(c.inp.capacity() <= 64 << 10);
    }
    #[test]
    fn messages_in_pieces() {
        let mut c = client();
        c.inp = [piece(1, false, b"x one "), piece(0, false, b"two "), piece(9, true, b"?"), piece(0, true, b"three"), piece(2, true, b"z")].concat();
        assert_eq!(c.next(), Some((9, b"?".to_vec())));
        assert_eq!(c.next(), Some((1, b"x one two three".to_vec())));
        assert_eq!(c.next(), Some((2, b"z".to_vec())));
        assert_eq!(c.next(), None);
    }
    #[test]
    fn ping_and_pong() {
        let mut c = client();
        c.inp = piece(9, true, b"abc");
        let (op, d) = c.next().unwrap();
        assert_eq!((op, d.as_slice()), (9, b"abc".as_slice()));
        c.send(10, &d);
        assert_eq!(c.out, [0x8a, 3, b'a', b'b', b'c']);
    }
    #[test]
    fn frame_without_mask() {
        let mut c = client();
        // complete, and not all of it there yet: both end the connection
        c.inp = vec![0x81, 3, b'a', b'b', b'c', 0];
        assert_eq!(c.next(), Some((8, vec![])));
        c.inp = vec![0x81, 10, b'a', b'b', b'c', b'd'];
        assert_eq!(c.next(), Some((8, vec![])));
    }
    #[test]
    fn too_long() {
        // in one, and with what came before
        for before in [0, MOST] {
            let mut c = client();
            c.long = (1, vec![0; before]);
            c.inp = [&[0x80, 0xff][..], &(if before == 0 { u64::MAX } else { 1 }).to_be_bytes(), &[0; 4]].concat();
            assert_eq!(c.next(), Some((8, vec![])));
        }
    }
    #[test]
    fn connections_that_say_nothing() {
        // browsers open some ahead, and the device must not stand still for them
        let mut s = Serve::new(0).unwrap();
        let at = s.l.local_addr().unwrap();
        let mut quiet: Vec<_> = (0..10).map(|_| TcpStream::connect(at).unwrap()).collect();
        let t = std::time::Instant::now();
        assert!(s.meet().is_none());
        assert!(t.elapsed().as_millis() < 1000, "the device stood still for {} ms", t.elapsed().as_millis());
        // one of them asks for the page later
        quiet[3].write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n").unwrap();
        // The request may still be on its way. Wait for sockets as the
        // window does, with a deadline also when no reply ever comes.
        let limit = std::time::Instant::now() + std::time::Duration::from_secs(2);
        let poll = |s: &mut Serve| {
            assert!(std::time::Instant::now() < limit, "no reply from the page");
            s.sleep(10_000_000, vec![]);
            s.meet()
        };
        while !sock::knock(raw(&quiet[3])) { assert!(poll(&mut s).is_none()); }
        quiet[3].set_read_timeout(Some(std::time::Duration::from_secs(1))).unwrap();
        let mut b = [0; 15];
        quiet[3].read_exact(&mut b).unwrap();
        assert_eq!(&b, b"HTTP/1.1 200 OK");
        // and another one for the screen
        quiet[7].write_all(b"GET /ws HTTP/1.1\r\nHost: localhost\r\nOrigin: http://localhost\r\n\r\n").unwrap();
        let viewer = loop { if let Some(c) = poll(&mut s) { break c; } };
        assert!(viewer.up);
    }
}
