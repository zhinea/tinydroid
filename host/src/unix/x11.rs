//! The X11 protocol, as much of it as one window needs, straight over the socket of the display. A library for windows would take more memory than the home screen: libX11 a megabyte, and a
//! toolkit or the driver of a graphics card tens of them. Desktops with Wayland have a server for X11 as well (Xwayland).
//!
//! The connection belongs to whoever holds the socket. So it goes on when this process replaces itself with the next app (`keep`), and the window stays where it is.
use crate::os::sock;
use std::collections::VecDeque;
use std::io::Read;
use std::os::fd::{AsRawFd, IntoRawFd};
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixStream};

/// Two numbers of 16 bits, as most requests have them
pub fn two(a: i32, b: i32) -> u32 { a as u16 as u32 | (b as u16 as u32) << 16 }
pub fn u16_at(b: &[u8], i: usize) -> u16 { b.get(i..i + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]])) }
pub fn u32_at(b: &[u8], i: usize) -> u32 { b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes(x.try_into().unwrap())) }
fn pad(n: usize) -> usize { (n + 3) & !3 }

/// `base`: numbers from here on are ours; `depth`, `visual`, `colours`: how the pixels of the window lie; `keys`: the first key of the keyboard and the last one
#[derive(Clone, Copy, Default)]
pub struct Screen { pub base: u32, pub root: u32, pub visual: u32, pub colours: u32, pub depth: u32, pub w: u32, pub h: u32, pub keys: (u32, u32) }
pub struct Link { pub fd: i32, seq: u16, /* the last one that went wrong */ bad: u16, out: Vec<u8>, inp: Vec<u8>, pub events: VecDeque<Vec<u8>>, pub dead: bool, pub on: Screen }

/// The cookies that this user has for a display: those of this computer first
fn cookies(number: &str) -> Vec<Vec<u8>> {
    let f = std::env::var("XAUTHORITY").ok().filter(|f| !f.is_empty()).or_else(|| std::env::var("HOME").ok().map(|h| format!("{h}/.Xauthority")));
    let b = f.and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname").unwrap_or_default();
    listed(&b, number, host.trim())
}
fn listed(b: &[u8], number: &str, host: &str) -> Vec<Vec<u8>> {
    let mut at = 0;
    let mut some = |n: usize| { let r = b.get(at..at + n); at += n; r };
    let mut v = vec![];
    // a line: kind of address, address, number of the display, name, cookie; each of them with its length before it
    while let Some(k) = some(2) {
        let mut f: [&[u8]; 4] = [&[]; 4];
        for x in &mut f { let Some(n) = some(2) else { return v.into_iter().map(|x: (bool, Vec<u8>)| x.1).collect() }; let Some(d) = some(u16::from_be_bytes([n[0], n[1]]) as usize) else { break }; *x = d; }
        if f[2] != b"MIT-MAGIC-COOKIE-1" || !f[1].is_empty() && f[1] != number.as_bytes() { continue; }
        v.push((k == [0xff, 0xff] || f[0] == host.as_bytes(), f[3].to_vec()));
    }
    v.sort_by_key(|x| !x.0);
    v.into_iter().map(|x| x.1).collect()
}
fn dial(number: &str) -> Option<i32> {
    let p = format!("/tmp/.X11-unix/X{number}");
    let s = UnixStream::connect(&p).ok().or_else(|| UnixStream::connect_addr(&SocketAddr::from_abstract_name(&p).ok()?).ok())?;
    let _ = s.set_nonblocking(true);
    Some(s.into_raw_fd())
}
/// Which display DISPLAY names, and which screen of it: ":0", ":1.0", "unix:0". Not one on another computer: every picture would go through the network.
fn named(d: &str) -> Option<(String, usize)> {
    let (host, n) = d.rsplit_once(':')?;
    if !matches!(host, "" | "unix") { return None; }
    let (n, s) = n.split_once('.').unwrap_or((n, "0"));
    n.parse::<u32>().ok()?;
    Some((n.into(), s.parse().unwrap_or(0)))
}
impl Link {
    fn over(fd: i32) -> Link { Link { fd, seq: 0, bad: 0, out: vec![], inp: vec![], events: VecDeque::new(), dead: false, on: Screen::default() } }
    pub fn open(display: &str) -> Result<Link, String> {
        let (number, screen) = named(display).ok_or_else(|| format!("DISPLAY={display} is not a display of this computer"))?;
        let mut why = format!("nobody answers at the display {display}");
        for c in cookies(&number).into_iter().chain([vec![]]) {
            let Some(fd) = dial(&number) else { break };
            let mut l = Link::over(fd);
            match l.greet(&c, screen) { Ok(()) => return Ok(l), Err(e) => { sock::close(fd); why = format!("the display {display} refuses: {e}"); } }
        }
        Err(why)
    }
    fn greet(&mut self, cookie: &[u8], screen: usize) -> Result<(), String> {
        let name: &[u8] = if cookie.is_empty() { b"" } else { b"MIT-MAGIC-COOKIE-1" };
        self.out.extend([b'l', 0, 11, 0, 0, 0, name.len() as u8, 0, cookie.len() as u8, 0, 0, 0]);
        self.bytes(name);
        self.bytes(cookie);
        while self.inp.len() < 8 || self.inp.len() < 8 + 4 * u16_at(&self.inp, 6) as usize { if !self.fetch() { return Err("no answer".into()); } }
        let b = std::mem::take(&mut self.inp);
        if b[0] != 1 { return Err(String::from_utf8_lossy(b.get(8..8 + b[1] as usize).unwrap_or(&[])).trim().to_string()); }
        self.on = chosen(&b, screen).ok_or("it has no picture with 24 bits for a pixel")?;
        Ok(())
    }
    /// What `resume` needs to go on with this connection. All that was asked for has gone out by then.
    pub fn keep(&mut self) -> String {
        self.flush(true);
        // (half of a message would be nonsense for the next one)
        while !self.inp.is_empty() && !self.dead { self.take(); if !self.inp.is_empty() { self.fetch(); } }
        crate::os::inherit(self.fd);
        let s = self.on;
        [self.fd as u32, self.seq as u32, s.base, s.root, s.visual, s.colours, s.depth, s.w, s.h, s.keys.0, s.keys.1].map(|v| v.to_string()).join(",")
    }
    pub fn resume(s: &str) -> Option<Link> {
        let v: Vec<u32> = s.split(',').map_while(|x| x.parse().ok()).collect();
        let [fd, seq, base, root, visual, colours, depth, w, h, a, z] = v[..] else { return None };
        sock::alone(fd as i32);
        let mut l = Link::over(fd as i32);
        l.seq = seq as u16;
        l.on = Screen { base, root, visual, colours, depth, w, h, keys: (a, z) };
        Some(l)
    }
    fn bytes(&mut self, d: &[u8]) { self.out.extend_from_slice(d); self.out.resize(self.out.len() + pad(d.len()) - d.len(), 0); }
    /// A request: its number, the byte behind it, and the rest in words
    pub fn ask(&mut self, op: u8, b: u8, w: &[u32]) { self.ask_with(op, b, w, &[]) }
    pub fn ask_with(&mut self, op: u8, b: u8, w: &[u32], d: &[u8]) {
        let n = 1 + w.len() + pad(d.len()) / 4;
        self.out.extend([op, b, n as u8, (n >> 8) as u8]);
        for v in w { self.out.extend(v.to_le_bytes()); }
        self.bytes(d);
        self.seq = self.seq.wrapping_add(1);
    }
    /// The same with a file that the server is to open
    pub fn ask_file(&mut self, op: u8, b: u8, w: [u32; 2], f: &impl AsRawFd) {
        self.flush(true);
        let mut d = [0u8; 12];
        d[..4].copy_from_slice(&[op, b, 3, 0]);
        for (i, v) in w.iter().enumerate() { d[4 + 4 * i..8 + 4 * i].copy_from_slice(&v.to_le_bytes()); }
        unsafe {
            let mut v = libc::iovec { iov_base: d.as_mut_ptr() as *mut _, iov_len: 12 };
            let mut c = [0u64; 8];
            let mut m: libc::msghdr = std::mem::zeroed();
            (m.msg_iov, m.msg_iovlen, m.msg_control, m.msg_controllen) = (&mut v, 1, c.as_mut_ptr() as *mut _, libc::CMSG_SPACE(4) as _);
            let h = libc::CMSG_FIRSTHDR(&m);
            ((*h).cmsg_level, (*h).cmsg_type, (*h).cmsg_len) = (libc::SOL_SOCKET, libc::SCM_RIGHTS, libc::CMSG_LEN(4) as _);
            (libc::CMSG_DATA(h) as *mut i32).write_unaligned(f.as_raw_fd());
            if libc::sendmsg(self.fd, &m, libc::MSG_NOSIGNAL) != 12 { self.dead = true; }
        }
        self.seq = self.seq.wrapping_add(1);
    }
    /// Is something still to go out?
    pub fn waits(&self) -> bool { !self.out.is_empty() }
    pub fn flush(&mut self, all: bool) {
        let mut at = 0;
        while at < self.out.len() && !self.dead {
            match sock::send(self.fd, &self.out[at..]) {
                Ok(n) if n > 0 => at += n,
                Err(4) => {}
                // whoever has much to say to us does not listen before we have heard it
                Err(11) if all => { self.read(); self.pause(true); }
                Err(11) => break,
                _ => self.dead = true,
            }
        }
        self.out.drain(..at);
        if self.out.is_empty() && self.out.capacity() > 16 << 10 { self.out = vec![]; }
    }
    fn pause(&mut self, write: bool) {
        let mut p = libc::pollfd { fd: self.fd, events: libc::POLLIN | if write { libc::POLLOUT } else { 0 }, revents: 0 };
        // a server that says nothing for so long has gone or hangs
        if unsafe { libc::poll(&mut p, 1, 10_000) } == 0 { self.dead = true; }
    }
    /// What is there already
    fn read(&mut self) {
        let mut b = [0u8; 8192];
        loop { match sock::recv(self.fd, &mut b, false) { Ok((0, _)) => { self.dead = true; return; } Ok((n, _)) => self.inp.extend_from_slice(&b[..n]), Err(11) => return, Err(4) => {} Err(_) => { self.dead = true; return; } } }
    }
    /// Wait for more. False: the connection is over
    fn fetch(&mut self) -> bool { self.flush(true); let n = self.inp.len(); while self.inp.len() == n && !self.dead { self.pause(false); self.read(); } !self.dead }
    /// Take whole messages apart. An answer comes back, or an error for the last request (None in it).
    fn take(&mut self) -> Option<Option<Vec<u8>>> {
        let (mut at, mut r) = (0, None);
        while r.is_none() && self.inp.len() >= at + 32 {
            let b = &self.inp[at..];
            let n = 32 + if matches!(b[0] & 0x7f, 1 | 35) { 4 * u32_at(b, 4) as usize } else { 0 };
            if b.len() < n { break; }
            let last = u16_at(b, 2) == self.seq;
            match b[0] {
                0 => { self.bad = u16_at(b, 2); if cfg!(feature = "trace") { eprintln!("display: error {} for request {}.{}", b[1], b[10], u16_at(b, 8)); } if last { r = Some(None); } }
                1 => if last { r = Some(Some(b[..n].to_vec())); },
                _ => self.events.push_back(b[..n].to_vec()),
            }
            at += n;
        }
        self.inp.drain(..at);
        if self.inp.is_empty() && self.inp.capacity() > 16 << 10 { self.inp = vec![]; }
        r
    }
    /// The answer to the last request
    pub fn answer(&mut self) -> Option<Vec<u8>> { loop { if let Some(r) = self.take() { return r; } if !self.fetch() { return None; } } }
    /// Whether everything up to here went well
    pub fn went_well(&mut self) -> bool { let s = self.seq; self.bad = s.wrapping_sub(1); self.ask(43, 0, &[]); self.answer().is_some() && self.bad != s }
    /// Everything that has come
    pub fn pump(&mut self) { self.flush(false); self.read(); self.take(); }
    // ---- what several requests are made of ----
    pub fn atom(&mut self, n: &str) -> u32 { self.ask_with(16, 0, &[n.len() as u32], n.as_bytes()); self.answer().map_or(0, |r| u32_at(&r, 8)) }
    /// The number of an extension and of its first event
    pub fn extension(&mut self, n: &str) -> Option<(u8, u8)> { self.ask_with(98, 0, &[n.len() as u32], n.as_bytes()); self.answer().filter(|r| r[8] != 0).map(|r| (r[9], r[10])) }
    /// `size`: bits of each number in `d`
    pub fn put(&mut self, w: u32, name: u32, kind: u32, size: u32, d: &[u8]) { self.ask_with(18, 0, &[w, name, kind, size, d.len() as u32 / (size / 8)], d); }
    pub fn put_words(&mut self, w: u32, name: u32, kind: u32, d: &[u32]) { let b: Vec<u8> = d.iter().flat_map(|v| v.to_le_bytes()).collect(); self.put(w, name, kind, 32, &b); }
    /// The contents of a property, a quarter of a megabyte at most. `gone`: it is not needed any more
    pub fn get(&mut self, w: u32, name: u32, gone: bool) -> Vec<u8> { self.ask(20, gone as u8, &[w, name, 0, 0, 64 << 10]); self.answer().map_or(vec![], |r| { let n = u32_at(&r, 16) as usize * r[1] as usize / 8; r.get(32..32 + n).map_or(vec![], |x| x.to_vec()) }) }
    pub fn get_words(&mut self, w: u32, name: u32) -> Vec<u32> { self.get(w, name, false).chunks_exact(4).map(|x| u32_at(x, 0)).collect() }
    /// A message of 32 bits a number, `to` another window (`mask`: who may hear it)
    pub fn send(&mut self, to: u32, mask: u32, w: u32, kind: u32, d: [u32; 5]) { let mut e = vec![33 | 32 << 8, w, kind]; e.extend(d); self.ask(25, 0, &[&[to, mask][..], &e].concat()); }
}
/// The screen and a kind of pixels for the window, out of the first answer
fn chosen(b: &[u8], screen: usize) -> Option<Screen> {
    let four: Vec<u8> = b.get(40 + pad(u16_at(b, 24) as usize)..)?.chunks(8).take(b[29] as usize).filter(|f| f.len() == 8 && f[1] == 32).map(|f| f[0]).collect();
    let mut at = 40 + pad(u16_at(b, 24) as usize) + 8 * b[29] as usize;
    for n in 0..b[28] as usize {
        let s = b.get(at..at + 40)?;
        at += 40;
        let (own, mut best) = (u32_at(s, 32), None);
        for _ in 0..s[39] {
            let (depth, k) = (*b.get(at)?, u16_at(b, at + 2) as usize);
            at += 8;
            for v in b.get(at..at + 24 * k)?.chunks_exact(24) {
                // true colours, eight bits each, blue first
                if v[4] == 4 && u32_at(v, 8) == 0xff0000 && u32_at(v, 12) == 0xff00 && u32_at(v, 16) == 0xff && four.contains(&depth) {
                    let (id, rank) = (u32_at(v, 0), if u32_at(v, 0) == own { 2 } else { (depth == 24) as i32 });
                    if best.is_none_or(|x: (i32, u32, u8)| rank > x.0) { best = Some((rank, id, depth)); }
                }
            }
            at += 24 * k;
        }
        if n != screen { continue; }
        let (rank, visual, depth) = best?;
        return Some(Screen { base: u32_at(b, 12), root: u32_at(s, 0), visual, colours: if rank == 2 { u32_at(s, 4) } else { 0 }, depth: depth as u32, w: u16_at(s, 20) as u32, h: u16_at(s, 22) as u32, keys: (b[34] as u32, b[35] as u32) });
    }
    None
}

/// What the keys of the keyboard stand for (the extension XKEYBOARD): the kinds of keys, and for each key its kinds and signs
#[derive(Default)]
pub struct Board { first: u32, kinds: Vec<Kind>, keys: Vec<([u8; 4], u8, u8, Vec<u32>)> }
/// Which modifiers matter for it, and which of them together lead to which level
struct Kind { mask: u8, ways: Vec<(u8, u8)> }
impl Board {
    pub fn of(l: &mut Link, op: u8) -> Board { l.ask(op, 8, &[0x100 | 3 << 16, 0, 0, 0, 0, 0]); l.answer().and_then(|r| Board::read(&r)).unwrap_or_default() }
    fn read(r: &[u8]) -> Option<Board> {
        let (mut at, mut kinds, mut keys) = (40, vec![], vec![]);
        for _ in 0..*r.get(15)? {
            let k = r.get(at..at + 8)?;
            let n = k[5] as usize;
            kinds.push(Kind { mask: k[0], ways: r.get(at + 8..at + 8 + 8 * n)?.chunks_exact(8).filter(|w| w[0] != 0).map(|w| (w[1], w[2])).collect() });
            at += 8 + 8 * n + if k[6] != 0 { 4 * n } else { 0 };
        }
        for _ in 0..*r.get(20)? {
            let k = r.get(at..at + 8)?;
            let n = u16_at(k, 6) as usize;
            keys.push((k[..4].try_into().unwrap(), k[4], k[5], r.get(at + 8..at + 8 + 4 * n)?.chunks_exact(4).map(|x| u32_at(x, 0)).collect()));
            at += 8 + 4 * n;
        }
        Some(Board { first: r[17] as u32, kinds, keys })
    }
    pub fn known(&self) -> bool { !self.keys.is_empty() }
    /// The sign (keysym) of a key while these modifiers are on; `state` is that of an event
    pub fn sign(&self, key: u32, state: u32) -> u32 {
        let Some((kinds, info, width, signs)) = key.checked_sub(self.first).and_then(|k| self.keys.get(k as usize)) else { return 0 };
        let (n, mut g) = (*info as u32 & 15, state >> 13 & 3);
        if n == 0 { return 0; }
        // a keyboard with several languages has keys that have fewer
        if g >= n { g = match info & 0xc0 { 0x40 => n - 1, 0x80 => { let x = *info as u32 >> 4 & 3; if x < n { x } else { 0 } } _ => g % n }; }
        let Some(k) = self.kinds.get(kinds[g as usize] as usize) else { return 0 };
        let level = k.ways.iter().find(|w| w.0 as u32 == state & k.mask as u32).map_or(0, |w| w.1);
        let s = signs.get(g as usize * *width as usize + level as usize).copied().unwrap_or(0);
        // Caps Lock, where the key does not know of it
        if state & 2 != 0 && k.mask & 2 == 0 { if let Some(c) = plain(s).filter(|c| c.is_lowercase()) { let mut u = c.to_uppercase(); if let (Some(x), None) = (u.next(), u.next()) { return if (x as u32) < 0x100 { x as u32 } else { 0x100_0000 | x as u32 }; } } }
        s
    }
}
/// The letter of a sign that says it by itself
fn plain(s: u32) -> Option<char> { match s { 0x20..=0x7e | 0xa0..=0xff => char::from_u32(s), 0x100_0100..=0x110_ffff => char::from_u32(s & 0xff_ffff), 0xffaa..=0xffb9 => char::from_u32(s - 0xff80), 0xffbd => Some('='), _ => None } }
/// The letter that a sign writes. Greek, Cyrillic and others have numbers from a time before Unicode: libxkbcommon knows them, and every desktop has it. It is loaded with the first of them.
pub fn letter(s: u32) -> Option<char> {
    if s == 0 || s >= 0xfe00 && s < 0x100_0000 { return plain(s); }
    plain(s).or_else(|| {
        static KNOWS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        let f = *KNOWS.get_or_init(|| unsafe { let l = libc::dlopen(c"libxkbcommon.so.0".as_ptr(), libc::RTLD_NOW); if l.is_null() { 0 } else { libc::dlsym(l, c"xkb_keysym_to_utf32".as_ptr()) as usize } });
        if f == 0 { return None; }
        let f: unsafe extern "C" fn(u32) -> u32 = unsafe { std::mem::transmute(f) };
        char::from_u32(unsafe { f(s) }).filter(|c| !c.is_control())
    })
}
/// The accents of dead keys (0xfe50 ...), and what becomes of the letters below them
const ACCENTS: [(u32, char, &str); 12] = [
    (0xfe50, '`', "aàeèiìoòuùnǹAÀEÈIÌOÒUÙNǸ"), (0xfe51, '´', "aáeéiíoóuúyýcćnńsśzźlĺrŕgǵAÁEÉIÍOÓUÚYÝCĆNŃSŚZŹLĹRŔ"), (0xfe52, '^', "aâeêiîoôuûcĉgĝhĥjĵsŝwŵyŷAÂEÊIÎOÔUÛCĈGĜHĤJĴSŜWŴYŶ"),
    (0xfe53, '~', "aãnñoõiĩuũeẽAÃNÑOÕIĨUŨEẼ"), (0xfe54, '¯', "aāeēiīoōuūAĀEĒIĪOŌUŪ"), (0xfe55, '˘', "aăeĕgğiĭoŏuŭAĂEĔGĞIĬOŎUŬ"), (0xfe56, '˙', "cċeėgġzżCĊEĖGĠIİZŻ"),
    (0xfe57, '¨', "aäeëiïoöuüyÿAÄEËIÏOÖUÜYŸ"), (0xfe58, '˚', "aåuůAÅUŮ"), (0xfe59, '˝', "oőuűOŐUŰ"), (0xfe5a, 'ˇ', "cčdďeěnňrřsštťzžlľCČDĎEĚNŇRŘSŠTŤZŽLĽ"), (0xfe5b, '¸', "cçsşgģkķlļnņrŗtţCÇSŞGĢKĶLĻNŅRŖTŢ"),
];
pub fn dead(s: u32) -> bool { ACCENTS.iter().any(|a| a.0 == s) }
/// A letter behind a dead key
pub fn joined(accent: u32, c: char) -> String {
    let Some(a) = ACCENTS.iter().find(|a| a.0 == accent) else { return c.into() };
    if c == ' ' { return a.1.into(); }
    let v: Vec<char> = a.2.chars().collect();
    v.chunks_exact(2).find(|p| p[0] == c).map_or_else(|| format!("{}{c}", a.1), |p| p[1].into())
}

/// A name that the kernel has for this computer: window managers want to know on which one a window lives
pub fn host() -> String { let mut s = String::new(); let _ = std::fs::File::open("/proc/sys/kernel/hostname").and_then(|mut f| f.read_to_string(&mut s)); s.trim().into() }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn displays() {
        assert_eq!(named(":0"), Some(("0".into(), 0)));
        assert_eq!(named("unix:12.1"), Some(("12".into(), 1)));
        for d in ["", "0", "elsewhere:0", "localhost:10.0", ":x", ":../0"] { assert_eq!(named(d), None, "{d}"); }
    }
    #[test]
    fn cookie_files() {
        let line = |k: u16, f: [&[u8]; 4]| { let mut o = k.to_be_bytes().to_vec(); for x in f { o.extend((x.len() as u16).to_be_bytes()); o.extend(x); } o };
        let m: &[u8] = b"MIT-MAGIC-COOKIE-1";
        let b = [line(256, [b"other", b"0", m, b"a"]), line(256, [b"here", b"1", m, b"b"]), line(256, [b"here", b"0", b"SOMETHING", b"c"]), line(256, [b"here", b"0", m, b"d"]), line(0xffff, [b"", b"", m, b"e"])].concat();
        assert_eq!(listed(&b, "0", "here"), [b"d", b"e", b"a"]);
        // one that breaks off
        for n in 0..b.len() { listed(&b[..n], "0", "here"); }
    }
    #[test]
    fn signs() {
        // letters with four levels, and a key with two languages of which the second one is Greek
        let b = Board { first: 8, kinds: vec![Kind { mask: 0, ways: vec![] }, Kind { mask: 0x83, ways: vec![(1, 1), (2, 1), (0x80, 2), (0x81, 3)] }, Kind { mask: 1, ways: vec![(1, 1)] }], keys: vec![([1, 1, 0, 0], 2, 4, vec![0x71, 0x51, 0x40, 0x7d1, 0x100_03b1, 0x100_0391, 0, 0]), ([2, 0, 0, 0], 1, 2, vec![0xe4, 0xc4]), ([0; 4], 0, 0, vec![])] };
        for (key, state, s) in [(8, 0, 0x71), (8, 1, 0x51), (8, 2, 0x51), (8, 3, 0x71), (8, 0x80, 0x40), (8, 0x2000, 0x100_03b1), (8, 0x2001, 0x100_0391), (9, 0x2000, 0xe4), (9, 1, 0xc4), (9, 2, 0xc4), (10, 0, 0), (200, 0, 0), (3, 0, 0)] { assert_eq!(b.sign(key, state), s, "key {key}, state {state:x}"); }
    }
    #[test]
    fn letters() {
        for (s, c) in [(0x41, Some('A')), (0xe9, Some('é')), (0x100_20ac, Some('€')), (0xffb5, Some('5')), (0xff0d, None), (0xfe51, None), (0, None)] { assert_eq!(letter(s), c, "{s:x}"); }
        assert_eq!((joined(0xfe51, 'e'), joined(0xfe57, ' '), joined(0xfe51, 'q')), ("é".into(), "¨".into(), "´q".to_string()));
        for a in ACCENTS { assert_eq!(a.2.chars().count() % 2, 0, "{}", a.1); }
    }
    #[test]
    fn broken_answers() { for n in 0..200 { let mut b = vec![0xffu8; n]; let _ = Board::read(&b); if n > 40 { b[24] = 0; b[25] = 0; let _ = chosen(&b, 0); } } }
}
