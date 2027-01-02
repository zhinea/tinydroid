//! The window on macOS: the device here and the AppKit window in TinyDroidWindow, joined by a socket.
//! Pictures lie in memory both have open (frame.rs); input and audio take the socket.
//! The window outlives the change to another app: the next process gets the descriptors (`keep`, `resume`).
use super::frame::{self, Frame};
use super::sock::{self, Sock};
use crate::serve::{self, Front};
use super::ui;
use tinydroid_core::fw::view::Pane;
use tinydroid_core::gfx::geom::IRect;
use tinydroid_core::machine::Machine;
use tinydroid_core::tr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const TEXT: u8 = 1;
const AUDIO: u8 = 2;
const FRAME: u8 = 3;
const MENU: u8 = 4;
const PANE: u8 = 5;
/// So long can a message be: this is for texts that somebody pastes, all others are short
const MOST: usize = 16 << 20;

fn cloexec(fd: i32, on: bool) { unsafe { libc::fcntl(fd, libc::F_SETFD, if on { libc::FD_CLOEXEC } else { 0 }); } }
fn last() -> i32 { super::sys::linux(std::io::Error::last_os_error().raw_os_error().unwrap_or(5)) }

struct Link { fd: i32, inp: Vec<u8>, out: Vec<u8>, open: bool }
impl Link {
    fn new(fd: i32) -> Link {
        cloexec(fd, true);
        unsafe {
            let on = 1i32;
            libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_NOSIGPIPE, &on as *const _ as *const _, 4);
            let fl = libc::fcntl(fd, libc::F_GETFL, 0);
            libc::fcntl(fd, libc::F_SETFL, fl | libc::O_NONBLOCK);
        }
        Link { fd, inp: vec![], out: vec![], open: true }
    }
    fn send(&mut self, kind: u8, d: &[u8]) { self.out.push(kind); self.out.extend((d.len() as u32).to_le_bytes()); self.out.extend_from_slice(d); }
    fn text(&mut self, s: &str) { self.send(TEXT, s.as_bytes()); }
    fn flush(&mut self) -> bool {
        while !self.out.is_empty() {
            let r = unsafe { libc::send(self.fd, self.out.as_ptr().cast(), self.out.len(), 0) };
            match r {
                0 => { self.open = false; break; }
                n if n > 0 => { self.out.drain(..n as usize); }
                _ => match last() { 11 => break, 4 => continue, _ => { self.open = false; break; } }
            }
        }
        if self.out.is_empty() && self.out.capacity() > 64 << 10 { self.out = vec![]; }
        self.open
    }
    fn read(&mut self) -> bool {
        let mut b = [0u8; 16384];
        loop {
            let r = unsafe { libc::recv(self.fd, b.as_mut_ptr().cast(), b.len(), 0) };
            match r {
                0 => { self.open = false; break; }
                n if n > 0 => self.inp.extend_from_slice(&b[..n as usize]),
                _ => match last() { 11 => break, 4 => continue, _ => { self.open = false; break; } }
            }
        }
        if self.inp.is_empty() && self.inp.capacity() > 64 << 10 { self.inp = vec![]; }
        self.open
    }
    fn next(&mut self) -> Option<(u8, Vec<u8>)> {
        if self.inp.len() < 5 { return None; }
        let kind = self.inp[0];
        let n = u32::from_le_bytes(self.inp[1..5].try_into().unwrap()) as usize;
        if n > MOST { self.open = false; self.inp.clear(); return None; }
        if self.inp.len() < 5 + n { return None; }
        let d = self.inp[5..5 + n].to_vec();
        self.inp.drain(..5 + n);
        Some((kind, d))
    }
    /// Another process goes on with this link, at the beginning of a message in both directions. What has begun to go out goes out, and what has come of a message so far goes along;
    /// one that is not for a command line is read to its end and left out. Nobody waits longer than a second for a window that does nothing.
    fn settle(&mut self) -> Vec<u8> {
        let end = Instant::now() + Duration::from_secs(1);
        while self.flush() && !self.out.is_empty() && Instant::now() < end { sock::wait(&[(self.fd, true)], 20_000_000); }
        while self.open && self.inp.len() > 4096 && Instant::now() < end {
            let n = 5 + u32::from_le_bytes(self.inp[1..5].try_into().unwrap()) as usize;
            if n <= self.inp.len() { self.inp.drain(..n); continue; }
            let mut b = vec![0; (n - self.inp.len()).min(65536)];
            match unsafe { libc::recv(self.fd, b.as_mut_ptr().cast(), b.len(), 0) } {
                n if n > 0 => self.inp.extend_from_slice(&b[..n as usize]),
                n if n < 0 && matches!(last(), 4 | 11) => sock::wait(&[(self.fd, false)], 20_000_000),
                _ => self.open = false,
            }
        }
        std::mem::take(&mut self.inp)
    }
}
impl Drop for Link { fn drop(&mut self) { if self.fd >= 0 { unsafe { libc::close(self.fd); } } } }

fn helper() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("TINYDROID_WINDOW") { let p = PathBuf::from(p); if p.is_file() { return Some(p); } }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    [dir.join("TinyDroidWindow"), dir.join("../release/TinyDroidWindow"), dir.join("../debug/TinyDroidWindow")].into_iter().find(|p| p.is_file())
}

fn share() -> Result<Frame, String> {
    let p = format!("{}/tinydroid.XXXXXX", std::env::temp_dir().to_string_lossy());
    let mut b = p.into_bytes();
    b.push(0);
    let fd = unsafe { libc::mkstemp(b.as_mut_ptr() as *mut libc::c_char) };
    if fd < 0 { return Err("no temporary file for the picture".into()); }
    unsafe { libc::unlink(b.as_ptr() as *const libc::c_char); }
    if unsafe { libc::ftruncate(fd, frame::LEN as libc::off_t) } != 0 { unsafe { libc::close(fd); } return Err("the picture file can't be sized".into()); }
    cloexec(fd, true);
    match Frame::from_fd(fd) { Some(f) => Ok(f), None => { unsafe { libc::close(fd); } Err("the picture can't be mapped".into()) } }
}

fn start() -> Result<(Link, Frame, (i32, i32), bool), String> {
    let frame = share()?;
    let cfd = unsafe { libc::dup(frame.fd()) };
    if cfd < 0 { return Err("the picture can't be handed to the window".into()); }
    cloexec(cfd, false);
    let mut sv = [0i32; 2];
    if unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, sv.as_mut_ptr()) } != 0 { unsafe { libc::close(cfd); } return Err("no socket for the window".into()); }
    cloexec(sv[1], false);
    // the window must not keep our end, or it never hears that we are gone
    cloexec(sv[0], true);
    let on = 1i32;
    for fd in sv { unsafe { libc::setsockopt(fd, libc::SOL_SOCKET, libc::SO_NOSIGPIPE, &on as *const _ as *const _, 4); } }
    let p = helper().ok_or_else(|| "TinyDroidWindow is not beside the program: xcrun swiftc -O tools/TinyDroidWindow.swift -o target/release/TinyDroidWindow".to_string())?;
    let spawned = std::process::Command::new(&p).stdin(std::process::Stdio::null()).env("TINYDROID_WINDOW_FD", sv[1].to_string()).env("TINYDROID_FRAME_FD", cfd.to_string()).spawn();
    unsafe { libc::close(cfd); libc::close(sv[1]); }
    let child = spawned.map_err(|e| format!("{}: {e}", p.display()))?;
    drop(child);
    let mut link = Link::new(sv[0]);
    let (mut room, mut sound, mut saw) = ((1440, 900), false, false);
    let deadline = Instant::now() + Duration::from_secs(5);
    while !saw {
        if !link.read() { return Err("the window ended before it showed itself".into()); }
        while let Some((kind, d)) = link.next() {
            if kind == TEXT {
                let s = String::from_utf8_lossy(&d);
                let mut w = s.split_whitespace();
                match w.next() {
                    Some("screen") => if let (Some(a), Some(b)) = (w.next().and_then(|v| v.parse().ok()), w.next().and_then(|v| v.parse().ok())) { room = (a, b); saw = true; },
                    Some("sound") => sound = true,
                    _ => {}
                }
            }
        }
        if !saw {
            if Instant::now() > deadline { return Err("the window did not answer".into()); }
            sock::wait(&[(link.fd, false)], 50_000_000);
        }
    }
    Ok((link, frame, room, sound))
}

/// The menu as the window builds it: groups, and the words and keys of everything in them, in the language of the device
fn menu(full: bool) -> String {
    let (groups, items) = ui::menu(full);
    let mut o = String::new();
    for (id, label) in groups { o += &format!("group\0{id}\0{label}\n"); }
    for i in items { o += &format!("item\0{}\0{}\0{}\0{}\0{}\n", i.group, i.id, i.label, i.key, i.mods); }
    o
}

/// `busy`: so many pictures are on their way to the window; `full`: it fills the screen; `open`: an app that was dropped on it; `look`: so many pixels of the monitor are an inch in
/// other windows, and so many are as wide as one of the device (Machine::quick); `pad`: the window listens to a gamepad
pub struct Screen {
    link: Link, frame: Frame, room: (i32, i32), dev: (i32, i32), data: String, full: bool,
    title: String, sound: bool, busy: u32, open: Option<String>, close: bool, look: (i32, f32), pad: bool,
}
/// Is there a display that a window can be on?
pub fn there() -> bool { true }
impl Screen {
    pub fn new() -> Result<Screen, String> {
        let (link, frame, room, sound) = start()?;
        Ok(Screen { link, frame, room, dev: (0, 0), data: String::new(), full: false, title: String::new(), sound, busy: 0, open: None, close: false, look: (0, 1.), pad: false })
    }
    /// The window was there before; the next process gets it over `--fds`.
    pub fn resume(s: &str) -> Option<Screen> {
        let v: Vec<&str> = s.strip_prefix("mac,")?.split(',').collect();
        let num = |i: usize| -> Option<i32> { v.get(i)?.parse().ok() };
        let (fd, ff) = (num(0)?, num(1)?);
        cloexec(ff, true);
        let (mut link, frame) = (Link::new(fd), Frame::from_fd(ff)?);
        link.inp = v.get(7)?.as_bytes().chunks(2).map(|h| u8::from_str_radix(std::str::from_utf8(h).ok()?, 16).ok()).collect::<Option<_>>()?;
        Some(Screen { link, frame, room: (num(2)?, num(3)?), dev: (0, 0), data: String::new(), full: num(4)? != 0, title: String::new(), sound: num(5)? != 0, busy: num(6)? as u32, open: None, close: false, look: (0, 1.), pad: false })
    }
    /// Pixels and dots per inch of a device that fits on the screen as it is
    pub fn fit(&mut self) -> (i32, i32, i32) { let (w, h) = self.room; ui::fit(|dw, dh| dw <= w && dh <= h) }
    /// The device behind the window has this size, and its files lie there.
    pub fn begin(&mut self, _new: bool, w: i32, h: i32, data: &str) {
        if w as i64 * h as i64 > (frame::LEN / 4) as i64 { eprintln!("The window shows at most 4 million pixels, and {w}x{h} are more: a smaller --size is needed"); }
        self.data = data.into();
        self.dev = (w, h);
        self.send_menu();
    }
    fn send_menu(&mut self) { let m = menu(self.full); self.link.send(MENU, m.as_bytes()); self.link.flush(); }
    fn say(&mut self, s: &str) { self.link.text(s); self.link.flush(); }
}
fn nums(s: &str) -> Vec<f32> { s.split_whitespace().filter_map(|x| x.parse().ok()).collect() }

impl Front for Screen {
    fn keep(&mut self) -> Option<String> {
        // (in the next app nobody writes yet, no panel is open, and it says for itself whether it wants a gamepad)
        self.link.text("typing 0");
        self.link.text("pad 0");
        self.link.send(PANE, &[]);
        let rest: String = self.link.settle().iter().map(|b| format!("{b:02x}")).collect();
        let (fd, ff) = (self.link.fd, self.frame.fd());
        crate::os::inherit(fd);
        crate::os::inherit(ff);
        Some(format!("mac,{fd},{ff},{},{},{},{},{},{rest}", self.room.0, self.room.1, self.full as i32, self.sound as i32, self.busy))
    }
    fn sleep(&self, ns: u64, more: Vec<(Sock, bool)>) {
        let mut l = more;
        l.push((self.link.fd, !self.link.out.is_empty()));
        sock::wait(&l, ns);
    }
    fn tell(&mut self, s: &str) {
        match s.split_once(' ') {
            Some(("typing" | "caret", _)) => self.say(s),
            Some(("full", v)) => self.say(&format!("fullscreen {v}")),
            Some(("window", "full")) => self.say("toggle"),
            Some(("language", _)) => self.send_menu(),
            // (an app says what stands there, and nobody reads an address that is longer)
            Some(("url", u)) if u.starts_with("http") && u.len() < 65536 => { let q = format!("askurl\0{}\0{u}\0{}\0{}", tr!("An app wants to open this page in the browser:"), tr!("Open"), tr!("Cancel")); self.say(&q) }
            Some(("reveal", p)) => self.say(&format!("reveal {p}")),
            _ => {}
        }
    }
    fn listening(&self) -> bool { self.sound }
    fn hear(&mut self, pcm: &[i16]) {
        if !self.sound || !self.link.open || self.link.out.len() > 400_000 { return; }
        let b = unsafe { std::slice::from_raw_parts(pcm.as_ptr().cast::<u8>(), pcm.len() * 2) };
        // (a second at most in one piece)
        for b in b.chunks(192_000) { self.link.send(AUDIO, b); }
        self.link.flush();
    }
    fn pump(&mut self, m: &mut Machine) {
        self.link.read();
        let pad = m.vm.ext.fw.keymap.wants_pad();
        if pad != self.pad { self.pad = pad; self.say(if pad { "pad 1" } else { "pad 0" }); }
        while let Some((kind, d)) = self.link.next() {
            if kind != TEXT { continue; }
            let s = String::from_utf8_lossy(&d);
            let (k, rest) = s.split_once(' ').unwrap_or((&s, ""));
            match k {
                "ok" => self.busy = self.busy.saturating_sub(1),
                "sound" => self.sound = true,
                "t" => { let v = nums(rest); if v.len() >= 3 { let who = if v.len() > 3 { v[3] as i32 } else { 0 }; m.finger(v[0] as i32, who, v[1], v[2]); } }
                "w" => { let v = nums(rest); if v.len() >= 5 { m.wheel(v[0], v[1], v[2], v[3], v[4] != 0.); } }
                "k" => { let v = nums(rest); if v.len() >= 3 { m.key(v[0] as i32, v[1] as i32, v[2] as i32); } }
                "x" if !rest.is_empty() => m.text(rest),
                "c" => m.compose(rest),
                "open" => { self.pick(); }
                "look" => { let v = nums(rest); if v.len() == 2 && (40. ..=1600.).contains(&v[0]) && (0.05..=20.).contains(&v[1]) { self.look = (v[0] as i32, v[1]); m.spread(v[0] as i32, v[1]); } }
                "quick" => m.quick(self.look.0, self.look.1),
                "turn" => m.turn(""),
                "meter" => m.tell("Ltinydroid/Prefs;", "meter(Ljava/lang/String;)V", ""),
                "full" => {
                    self.full = rest == "1";
                    self.send_menu();
                    m.tell("Ltinydroid/Prefs;", "full(Ljava/lang/String;)V", rest);
                }
                "close" => self.close = true,
                "file" if !rest.is_empty() => {
                    match serve::take(&self.data, rest) {
                        Some((n, true)) => self.open = Some(format!("/data/app/{n}")),
                        r => tinydroid_core::fw::sysui::toast(&mut m.vm, &r.map_or(tr!("The file can't be copied").into(), |x| tr!("Copied to Downloads: {0}", x.0)), 5000),
                    }
                }
                _ => {}
            }
        }
        self.link.flush();
    }
    fn opened(&mut self) -> Option<String> { self.open.take() }
    fn ready(&self) -> bool { self.link.open && self.busy == 0 }
    fn turned(&mut self, w: i32, h: i32) { self.dev = (w, h); }
    fn show(&mut self, all: &IRect, part: &IRect, px: &[u8], stride: usize, _more: bool) {
        let (w, h) = self.dev;
        if part.empty() || part.l < 0 || part.t < 0 || part.r > w || part.b > h { return; }
        if !self.frame.write((w, h), part, px, stride) || part.b < all.b { return; }
        let mut hd = [0u8; 12];
        for (c, v) in hd.chunks_exact_mut(2).zip([w, h, all.l, all.t, all.w(), all.h()]) { c.copy_from_slice(&(v as u16).to_le_bytes()); }
        self.link.send(FRAME, &hd);
        self.busy += 1;
        self.link.flush();
    }
    /// Where its lower right corner is on the device, and how big it is; nothing: it is gone. What it looks like is in the memory of the picture.
    fn over(&mut self, p: Option<&Pane>) -> bool {
        let mut b = vec![];
        if let Some(p) = p { if self.frame.beside(self.dev, p.w, p.h, p.px) { for v in [p.r, p.b, p.w, p.h] { b.extend((v.clamp(0, 65535) as u16).to_le_bytes()); } } }
        self.link.send(PANE, &b);
        self.link.flush();
        !b.is_empty()
    }
    fn title(&mut self, t: &str) {
        if self.title != t { self.title = t.into(); self.say(&format!("title {t}")); }
    }
    fn pick(&mut self) -> bool { self.say(&format!("pick\0{}", tr!("Choose an APK to install. Other files go to Downloads."))); self.link.open }
    fn closing(&mut self) -> bool { std::mem::take(&mut self.close) }
    fn gone(&self) -> bool { !self.link.open }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn link() -> Link { Link { fd: -1, inp: vec![], out: vec![], open: true } }
    #[test]
    fn messages_are_framed() {
        let mut l = link();
        l.text("hi");
        l.send(AUDIO, &[1, 2, 3, 4]);
        assert_eq!(l.out, [TEXT, 2, 0, 0, 0, b'h', b'i', AUDIO, 4, 0, 0, 0, 1, 2, 3, 4]);
        let bytes = [TEXT, 5, 0, 0, 0, b'h', b'e', b'l', b'l', b'o'];
        for (i, b) in bytes.iter().enumerate() { l.inp.push(*b); if i < bytes.len() - 1 { assert!(l.next().is_none()); } }
        assert_eq!(l.next(), Some((TEXT, b"hello".to_vec())));
        assert!(l.next().is_none());
        l.inp = [TEXT, 0xff, 0xff, 0xff, 0xff].to_vec();
        assert!(l.next().is_none());
        assert!(!l.open);
    }
    #[test]
    fn a_picture_reaches_the_window_and_waits_for_it() {
        use std::os::unix::fs::OpenOptionsExt;
        use std::os::unix::io::IntoRawFd;
        let p = std::env::temp_dir().join(format!("tinydroid-screen-frame-{}", std::process::id()));
        let f = std::fs::OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&p).unwrap();
        f.set_len(frame::LEN as u64).unwrap();
        let _ = std::fs::remove_file(&p);
        let frame = Frame::from_fd(f.into_raw_fd()).unwrap();
        let mut sv = [0i32; 2];
        assert_eq!(unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, sv.as_mut_ptr()) }, 0);
        let link = Link::new(sv[0]);
        let peer = sv[1];
        let mut s = Screen { link, frame, room: (1440, 900), dev: (2, 2), data: String::new(), full: false, title: String::new(), sound: false, busy: 0, open: None, close: false, look: (0, 1.), pad: false };
        let px = [1u8, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0, 10, 11, 12, 0];
        let all = IRect::new(0, 0, 2, 2);
        crate::serve::Front::show(&mut s, &all, &all, &px, 8, false);
        assert_eq!(s.busy, 1);
        assert!(!crate::serve::Front::ready(&s));
        // one message: the kind of a frame, its length, and where it changed
        let mut pf = libc::pollfd { fd: peer, events: libc::POLLIN, revents: 0 };
        assert_eq!(unsafe { libc::poll(&mut pf, 1, 1000) }, 1);
        let hear = |n: usize| {
            let (mut b, mut at) = (vec![0u8; n], 0);
            while at < n { let r = unsafe { libc::read(peer, b[at..].as_mut_ptr().cast(), n - at) }; assert!(r > 0); at += r as usize; }
            b
        };
        let b = hear(17);
        assert_eq!(&b[..5], &[FRAME, 12, 0, 0, 0]);
        assert_eq!(b[5..17].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>(), [2, 2, 0, 0, 2, 2]);
        // An input method has to know whether somebody writes, and where.
        for t in ["typing 1", "caret 30 358 34 429"] { crate::serve::Front::tell(&mut s, t); assert_eq!(hear(5 + t.len())[5..], *t.as_bytes()); }
        // The next process goes on in the middle of a message, and knows that the window still has a picture to show.
        let put = |b: &[u8]| assert_eq!(unsafe { libc::write(peer, b.as_ptr().cast(), b.len()) }, b.len() as isize);
        put(&[TEXT, 4, 0, 0, 0, b't', b'u']);
        s.link.read();
        assert!(s.link.next().is_none());
        let k = crate::serve::Front::keep(&mut s).unwrap();
        let mut n = Screen::resume(&k).unwrap();
        std::mem::forget(s);
        assert_eq!((n.busy, n.room, n.link.inp.len()), (1, (1440, 900), 7));
        put(b"rn");
        n.link.read();
        assert_eq!(n.link.next(), Some((TEXT, b"turn".to_vec())));
        unsafe { libc::close(peer); }
        assert!(!n.link.read() && crate::serve::Front::gone(&n));
    }
    /// The window itself, which TINYDROID_WINDOW names: it opens, shows a picture, and goes on with the next process. TINYDROID_SHOT: a file for a picture of the whole screen
    #[test]
    #[ignore = "it needs TinyDroidWindow and a screen"]
    fn a_window_opens() {
        fn shown(s: &mut Screen, colour: [u8; 4]) {
            let (w, h) = s.dev;
            let all = IRect::new(0, 0, w, h);
            crate::serve::Front::show(s, &all, &all, &colour.repeat((w * h) as usize), w as usize * 4, false);
            let end = Instant::now() + Duration::from_secs(20);
            while s.busy != 0 {
                assert!(s.link.read() && Instant::now() < end, "no answer to a picture");
                while let Some((_, d)) = s.link.next() { if d == b"ok" { s.busy -= 1; } }
                sock::wait(&[(s.link.fd, false)], 20_000_000);
            }
        }
        let mut s = Screen::new().unwrap();
        let (w, h, _) = s.fit();
        s.begin(true, w, h, "");
        crate::serve::Front::title(&mut s, "Tinydroid, 23 MB RAM");
        shown(&mut s, [200, 60, 40, 0]);
        let k = crate::serve::Front::keep(&mut s).unwrap();
        std::mem::forget(s);
        let mut s = Screen::resume(&k).unwrap();
        // (turned, and back)
        for (w, h, c) in [(h, w, [40, 60, 200, 0]), (w, h, [40, 160, 90, 0])] { s.begin(false, w, h, ""); shown(&mut s, c); }
        // a panel above the picture, half of it see-through, in pixels of the monitor; the window has said how big those are
        let end = Instant::now() + Duration::from_secs(10);
        let mut look = vec![];
        s.send_menu();
        while look.is_empty() {
            assert!(s.link.read() && Instant::now() < end, "the window does not say how big its pixels are");
            while let Some((_, d)) = s.link.next() { if let Some(r) = std::str::from_utf8(&d).ok().and_then(|t| t.strip_prefix("look ")) { look = nums(r); } }
            sock::wait(&[(s.link.fd, false)], 20_000_000);
        }
        assert!(look.len() == 2 && look[0] >= 160. && look[1] > 0.1, "{look:?}");
        let px: Vec<u32> = (0..200 * 150).map(|i| if i % 200 < 100 { 0xff20_20e0 } else if (i / 200 + i) % 2 == 0 { 0xffff_ffff } else { 0x8000_0000 }).collect();
        assert!(crate::serve::Front::over(&mut s, Some(&Pane { r: w - 10, b: h - 10, w: 200, h: 150, px: &px })));
        // to the full screen and back, and the second order comes while the window is still on its way
        crate::serve::Front::tell(&mut s, "window full");
        std::thread::sleep(Duration::from_millis(200));
        crate::serve::Front::tell(&mut s, "window full");
        let (mut said, end) = (vec![], Instant::now() + Duration::from_secs(20));
        while said.len() < 2 {
            assert!(s.link.read() && Instant::now() < end, "full screen: {said:?}");
            while let Some((_, d)) = s.link.next() { if d.starts_with(b"full ") { said.push(d[5]); } }
            sock::wait(&[(s.link.fd, false)], 20_000_000);
        }
        assert_eq!(said, b"10");
        std::thread::sleep(Duration::from_secs(1));
        if let Some(f) = std::env::var_os("TINYDROID_SHOT") { assert!(std::process::Command::new("screencapture").arg("-x").arg(f).status().unwrap().success()); }
    }
    #[test]
    fn the_menu_is_lines_with_all_their_parts() {
        let m = menu(true);
        for l in m.lines() { let r: Vec<&str> = l.split('\0').collect(); assert_eq!(r.len(), if r[0] == "group" { 3 } else { 6 }, "{r:?}"); }
        assert!(m.contains("\0paste\0") && m.contains("\0f\0PC\n"));
    }
}
