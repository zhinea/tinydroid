//! The window on macOS: the device here and the AppKit window in TinyDroidWindow, joined by a socket.
//! Pictures lie in memory both have open (frame.rs); input and audio take the socket.
//! The window outlives the change to another app: the next process gets the descriptors (`keep`, `resume`).
use super::frame::{self, Frame};
use super::sock::{self, Sock};
use crate::serve::{self, Front};
use crate::ui::{self, Command};
use tinydroid_core::gfx::geom::IRect;
use tinydroid_core::machine::Machine;
use tinydroid_core::tr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const TEXT: u8 = 1;
const AUDIO: u8 = 2;
const FRAME: u8 = 3;
const MENU: u8 = 4;
/// What a window leaves for its title and edges when the device is chosen
const EDGE: i32 = 40;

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
        if n > (1 << 20) { self.open = false; self.inp.clear(); return None; }
        if self.inp.len() < 5 + n { return None; }
        let d = self.inp[5..5 + n].to_vec();
        self.inp.drain(..5 + n);
        Some((kind, d))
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

fn short(c: Command) -> (String, String) {
    match ui::shortcut(c, ui::Platform::Mac) {
        Some(s) => { let mut m = String::new(); if s.primary { m.push('p'); } if s.control { m.push('c'); } if s.shift { m.push('s'); } if s.alt { m.push('a'); } (s.key.into(), m) }
        None => (String::new(), String::new()),
    }
}
fn group(o: &mut String, id: &str, parent: &str, label: &str) { o.push_str(&format!("group\0{id}\0{parent}\0{label}\n")); }
fn item(o: &mut String, g: &str, id: &str, label: &str, key: &str, mods: &str, checked: bool) { o.push_str(&format!("item\0{g}\0{id}\0{label}\0{key}\0{mods}\0{}\n", checked as u8)); }
fn command(o: &mut String, g: &str, id: &str, c: Command, label: &str, checked: bool) { let (key, mods) = short(c); item(o, g, id, label, &key, &mods, checked); }

/// The menu as the window builds it: groups, and the words, keys and tick marks of everything in them. Labels are in the language of the device.
fn menu(st: &ui::State) -> String {
    let mut o = String::new();
    group(&mut o, "file", "", tr!("File"));
    command(&mut o, "file", "open", Command::OpenFile, &ui::label(Command::OpenFile, st), false);
    group(&mut o, "edit", "", tr!("Edit"));
    item(&mut o, "edit", "paste", tr!("Paste"), "v", "p", false);
    group(&mut o, "device", "", tr!("Device"));
    for c in [Command::Back, Command::Home, Command::Rotate, Command::FullScreen, Command::Meter, Command::Network] {
        let id = match c { Command::Back => "back", Command::Home => "home", Command::Rotate => "rotate", Command::FullScreen => "full", Command::Meter => "meter", _ => "network" };
        command(&mut o, "device", id, c, &ui::label(c, st), c == Command::Network && st.network);
    }
    group(&mut o, "options", "", tr!("Options"));
    group(&mut o, "fps", "options", tr!("Frames per second"));
    for r in ui::RATES { item(&mut o, "fps", &format!("fps:{r}"), &ui::rate_label(r), "", "", st.fps == r); }
    group(&mut o, "game", "options", tr!("Game mode"));
    for g in ui::GAMES { item(&mut o, "game", &format!("game:{g}"), &ui::game_label(g), "", "", st.game == g); }
    o
}

pub struct Screen {
    link: Link, frame: Frame, room: (i32, i32), dev: (i32, i32), data: String, state: ui::State,
    title: String, typing: bool, sound: bool, shown: bool, busy: u32, open: Option<String>, close: bool,
    gone: bool, restart: bool, first: bool,
}
/// Is there a display that a window can be on?
pub fn there() -> bool { true }
impl Screen {
    pub fn new() -> Result<Screen, String> {
        let (link, frame, room, sound) = start()?;
        Ok(Screen { link, frame, room, dev: (0, 0), data: String::new(), state: ui::State::default(), title: String::new(), typing: false, sound, shown: true, busy: 0, open: None, close: false, gone: false, restart: false, first: true })
    }
    /// The window was there before; the next process gets it over `--fds`.
    pub fn resume(s: &str) -> Option<Screen> {
        let v: Vec<&str> = s.split(',').collect();
        if v.first() != Some(&"mac") || v.len() < 12 { return None; }
        let num = |i: usize| -> Option<u32> { v.get(i)?.parse().ok() };
        let (fd, ff) = (v.get(1)?.parse::<i32>().ok()?, v.get(2)?.parse::<i32>().ok()?);
        let room = (v.get(3)?.parse().ok()?, v.get(4)?.parse().ok()?);
        cloexec(fd, true);
        cloexec(ff, true);
        let frame = Frame::from_fd(ff)?;
        let link = Link::new(fd);
        let state = ui::State { network: num(5)? != 0, fps: num(6)?, game: num(7)? as u8, full: num(8)? != 0 };
        Some(Screen { link, frame, room, dev: (0, 0), data: String::new(), state, title: String::new(), typing: num(9)? != 0, sound: num(10)? != 0, shown: true, busy: num(11)?, open: None, close: false, gone: false, restart: false, first: true })
    }
    /// Pixels and dots per inch of a device that fits on the screen as it is
    pub fn fit(&mut self) -> (i32, i32, i32) { let (w, h) = self.room; ui::fit(|dw, dh| dw <= w && dh + EDGE <= h) }
    /// The device behind the window has this size, and its files lie there.
    pub fn begin(&mut self, _new: bool, w: i32, h: i32, data: &str) { self.data = data.into(); self.dev = (w, h); self.send_menu(); }
    /// Whether apps may use the network now, for the menu
    pub fn net(&mut self, on: bool) { self.state.network = on; }
    fn send_menu(&mut self) { let m = menu(&self.state); self.link.send(MENU, m.as_bytes()); self.link.flush(); }
    fn ask_pick(&mut self) -> bool { if self.link.open { self.link.text("pick"); self.link.flush(); true } else { false } }
}
fn nums(s: &str) -> Vec<f32> { s.split_whitespace().filter_map(|x| x.parse().ok()).collect() }

impl Front for Screen {
    fn keep(&mut self) -> Option<String> {
        self.link.flush();
        let (fd, ff) = (self.link.fd, self.frame.fd());
        crate::os::inherit(fd);
        crate::os::inherit(ff);
        Some(format!("mac,{fd},{ff},{rw},{rh},{net},{fps},{game},{full},{typing},{sound},{busy}",
            rw = self.room.0, rh = self.room.1, net = self.state.network as u8, fps = self.state.fps, game = self.state.game,
            full = self.state.full as u8, typing = self.typing as u8, sound = self.sound as u8, busy = self.busy))
    }
    fn sleep(&self, ns: u64, more: Vec<(Sock, bool)>) {
        let mut l = more;
        l.push((self.link.fd, !self.link.out.is_empty()));
        sock::wait(&l, ns);
    }
    fn tell(&mut self, s: &str) {
        let (k, v) = s.split_once(' ').unwrap_or((s, ""));
        match k {
            "fps" => { if let Ok(n) = v.trim().parse() { self.state.fps = n; self.send_menu(); } }
            "typing" => self.typing = v == "1",
            "full" => {
                let on = v.ends_with('1');
                if self.state.full != on {
                    self.state.full = on;
                    self.send_menu();
                    self.link.text(&format!("fullscreen {}", on as i32));
                    self.link.flush();
                }
            }
            "language" => self.send_menu(),
            "url" if v.starts_with("http") => { let q = tr!("An app wants to open this page in the browser:"); self.link.text(&format!("askurl\0{q}\0{v}")); self.link.flush(); }
            "reveal" => { self.link.text(&format!("reveal {v}")); self.link.flush(); }
            _ => {}
        }
    }
    fn listening(&self) -> bool { self.sound }
    fn hear(&mut self, pcm: &[i16]) {
        if !self.sound || !self.link.open || self.link.out.len() > 400_000 { return; }
        let b = unsafe { std::slice::from_raw_parts(pcm.as_ptr().cast::<u8>(), pcm.len() * 2) };
        self.link.send(AUDIO, b);
        self.link.flush();
    }
    fn pump(&mut self, m: &mut Machine) {
        let ok = self.link.read();
        while let Some((kind, d)) = self.link.next() {
            if kind != TEXT { continue; }
            let s = String::from_utf8_lossy(&d);
            let (k, rest) = s.split_once(' ').unwrap_or((&s, ""));
            match k {
                "ok" => self.busy = self.busy.saturating_sub(1),
                "sound" => self.sound = true,
                "t" => { let v = nums(rest); if v.len() >= 3 { m.touch(v[0] as i32, v[1], v[2]); } }
                "w" => { let v = nums(rest); if v.len() >= 5 { m.wheel(v[0], v[1], v[2], v[3], v[4] != 0.); } }
                "k" => { let v = nums(rest); if v.len() >= 3 { m.key(v[0] as i32, v[1] as i32, v[2] as i32); } }
                "x" if !rest.is_empty() => m.text(rest),
                "c" => m.compose(rest),
                "turn" => m.turn(""),
                "meter" => m.tell("Ltinydroid/Prefs;", "meter(Ljava/lang/String;)V", ""),
                "cmd" => match rest {
                    "rotate" => m.turn(""),
                    "meter" => m.tell("Ltinydroid/Prefs;", "meter(Ljava/lang/String;)V", ""),
                    "back" => { m.key(0, 4, 0); m.key(1, 4, 0); }
                    "home" => { m.key(0, 3, 0); m.key(1, 3, 0); }
                    "open" => { self.ask_pick(); }
                    "network" => {
                        self.state.network = !self.state.network;
                        let _ = std::fs::create_dir_all(format!("{}/data/system", self.data));
                        let _ = std::fs::write(format!("{}/network", self.data), if self.state.network { "1" } else { "0" });
                        self.restart = true;
                        self.send_menu();
                    }
                    other => {
                        if let Some(n) = other.strip_prefix("fps:") {
                            if let Ok(n) = n.parse::<u32>() { self.state.fps = n; m.fps(n); self.send_menu(); }
                        } else if let Some(g) = other.strip_prefix("game:") {
                            if let Ok(g) = g.parse::<u8>() { self.state.game = g; m.game(match g { 1 => "on", 2 => "off", _ => "auto" }); self.send_menu(); }
                        }
                    }
                },
                "full" => {
                    let on = rest == "1";
                    if self.state.full != on {
                        self.state.full = on;
                        self.send_menu();
                        m.tell("Ltinydroid/Prefs;", "full(Ljava/lang/String;)V", if on { "1" } else { "0" });
                    }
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
        if self.first { self.first = false; let n = m.vm.ext.fw.pulse.rate; if n != self.state.fps { self.state.fps = n; self.send_menu(); } }
        if !ok || !self.link.open { self.gone = true; }
        self.link.flush();
    }
    fn opened(&mut self) -> Option<String> { self.open.take() }
    fn ready(&self) -> bool { self.shown && self.link.open && !self.gone && self.busy == 0 }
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
    fn title(&mut self, t: &str) {
        if self.title != t { self.title = t.into(); self.link.text(&format!("title {t}")); self.link.flush(); }
    }
    fn pick(&mut self) -> bool { self.ask_pick() }
    fn closing(&mut self) -> bool { std::mem::take(&mut self.close) }
    fn gone(&self) -> bool { self.gone || !self.link.open }
    fn restart(&mut self) -> bool { std::mem::take(&mut self.restart) }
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
        let mut s = Screen { link, frame, room: (1440, 900), dev: (2, 2), data: String::new(), state: ui::State::default(), title: String::new(), typing: false, sound: false, shown: true, busy: 0, open: None, close: false, gone: false, restart: false, first: true };
        let px = [1u8, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0, 10, 11, 12, 0];
        let all = IRect::new(0, 0, 2, 2);
        crate::serve::Front::show(&mut s, &all, &all, &px, 8, false);
        assert_eq!(s.busy, 1);
        assert!(!crate::serve::Front::ready(&s));
        // one message: the kind of a frame, its length, and where it changed
        let mut pf = libc::pollfd { fd: peer, events: libc::POLLIN, revents: 0 };
        assert_eq!(unsafe { libc::poll(&mut pf, 1, 1000) }, 1);
        let mut b = [0u8; 17];
        let mut n = 0;
        while n < b.len() { let r = unsafe { libc::read(peer, b[n..].as_mut_ptr().cast(), b.len() - n) }; assert!(r > 0); n += r as usize; }
        assert_eq!(&b[..5], &[FRAME, 12, 0, 0, 0]);
        assert_eq!(b[5..17].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>(), [2, 2, 0, 0, 2, 2]);
        unsafe { libc::close(peer); }
    }
    #[test]
    fn the_menu_carries_every_command() {
        let st = ui::State { full: true, network: false, fps: 60, game: 1 };
        let m = menu(&st);
        let rows: Vec<Vec<&str>> = m.lines().map(|l| l.split('\0').collect()).collect();
        for r in &rows { if r[0] == "item" { assert_eq!(r.len(), 7, "{r:?}"); } else { assert_eq!(r.len(), 4, "{r:?}"); assert_eq!(r[0], "group"); } }
        let find = |g: &str, id: &str| rows.iter().find(|r| r[0] == "item" && r[1] == g && r[2] == id).unwrap();
        let full = ui::label(Command::FullScreen, &st).into_owned();
        assert_eq!(find("device", "full")[3], full);
        assert_eq!(&find("device", "full")[4..], &["f", "pc", "0"]);
        assert_eq!(&find("device", "network")[4..], &["", "", "0"]);
        assert_eq!(&find("device", "rotate")[4..], &["r", "p", "0"]);
        assert_eq!(&find("device", "meter")[4..], &["F10", "", "0"]);
        assert_eq!(&find("edit", "paste")[4..], &["v", "p", "0"]);
        assert_eq!(&find("fps", "fps:60")[4..], &["", "", "1"]);
        assert_eq!(&find("fps", "fps:30")[4..], &["", "", "0"]);
        assert_eq!(&find("game", "game:1")[4..], &["", "", "1"]);
        for r in &rows {
            if r[0] == "group" && r[2].is_empty() { assert!(matches!(r[1], "file" | "edit" | "device" | "options")); }
            if r[0] == "group" && !r[2].is_empty() { assert_eq!(r[2], "options"); assert!(matches!(r[1], "fps" | "game")); }
        }
    }
}
