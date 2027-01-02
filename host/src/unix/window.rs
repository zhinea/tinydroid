//! The window on Linux: a picture and a bar with three buttons (crate::bar), spoken to the X server (x11.rs). It takes a few hundred kilobytes here, because there is no toolkit in it, no driver of a graphics
//! card and no process of its own. The picture lies in memory that the server reads as well (MIT-SHM), and only while there is something to show: a second later its pages go back.
//!
//! The window outlives the change to another app: the next process gets the connection and the number of the window (`keep`, `resume`).
use super::x11::{self, two, u16_at, u32_at, Board, Link};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::time::{Duration, Instant};
use tinydroid_core::fw::view::Pane;
use tinydroid_core::gfx::geom::IRect;
use crate::bar::{self, DARK};

/// What somebody did in the window. Places are those of the device
#[derive(Debug, PartialEq)]
pub enum In { Touch(i32, f32, f32), Wheel(f32, f32, f32, f32), Key(i32, i32, i32), Text(String), Quick, Turn, Shot, Meter, Full(bool), File(String), Close, /* this part has to be drawn again */ Lost(IRect) }
/// Names that both sides know, in the order of `NAMES`
#[derive(Clone, Copy)]
enum N { Protocols, Delete, Ping, Pid, Name, Utf8, State, Full, Wide, High, Area, Clipboard, Theme, Icon, Aware, Position, Status, Drop, Finished, Selection, Copy, Uris, Got, Leave }
const NAMES: [&str; 24] = ["WM_PROTOCOLS", "WM_DELETE_WINDOW", "_NET_WM_PING", "_NET_WM_PID", "_NET_WM_NAME", "UTF8_STRING", "_NET_WM_STATE", "_NET_WM_STATE_FULLSCREEN", "_NET_WM_STATE_MAXIMIZED_HORZ", "_NET_WM_STATE_MAXIMIZED_VERT", "_NET_WORKAREA", "CLIPBOARD", "_GTK_THEME_VARIANT", "_NET_WM_ICON",
    "XdndAware", "XdndPosition", "XdndStatus", "XdndDrop", "XdndFinished", "XdndSelection", "XdndActionCopy", "text/uri-list", "TINYDROID_GOT", "XdndLeave"];
// numbers of what is ours in the server, behind `base`
const WND: u32 = 1; const GC: u32 = 2; const MAP: u32 = 3; const FROM: u32 = 4; const TO: u32 = 5; const SEG: u32 = 6; const COLOURS: u32 = 7; const OVER: u32 = 8; const OVER_GC: u32 = 9; const OVER_OF: u32 = 10;
const EVENTS: u32 = 1 | 2 | 4 | 8 | 0x20 | 0x40 | 0x8000 | 0x2_0000 | 0x20_0000;

/// Memory for the picture that the server can open
struct Frame { f: OwnedFd, at: *mut u8, len: usize, /* the server has it, too */ lent: bool, /* something is in it */ full: bool }
impl Frame {
    fn new(len: usize) -> Option<Frame> {
        unsafe {
            let f = libc::memfd_create(c"tinydroid".as_ptr(), libc::MFD_CLOEXEC);
            if f < 0 { return None; }
            let f = OwnedFd::from_raw_fd(f);
            if libc::ftruncate(f.as_raw_fd(), len as _) != 0 { return None; }
            let at = libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, f.as_raw_fd(), 0);
            (at != libc::MAP_FAILED).then(|| Frame { f, at: at as *mut u8, len, lent: false, full: false })
        }
    }
    fn row(&mut self, at: usize, n: usize) -> &mut [u8] { assert!(at + n <= self.len); self.full = true; unsafe { std::slice::from_raw_parts_mut(self.at.add(at), n) } }
    /// Nobody needs what is in it
    fn rest(&mut self) { if std::mem::take(&mut self.full) { unsafe { libc::fallocate(self.f.as_raw_fd(), libc::FALLOC_FL_PUNCH_HOLE | libc::FALLOC_FL_KEEP_SIZE, 0, self.len as _); } } }
}
impl Drop for Frame { fn drop(&mut self) { unsafe { libc::munmap(self.at as *mut _, self.len); } } }
/// A question that another program asks for us, since there is no toolkit here
enum Asked { File, Page(String) }

pub struct Window {
    pub l: Link, names: [u32; 24], xkb: Option<(u8, u8)>, shm: Option<(u8, u8)>, render: Option<(u8, u32)>, board: Option<Board>, frame: Option<Frame>,
    /// the inside of the window, the device, where its picture is (left, top, width, height), how high the bar is, and how much of a dot 96 are to an inch
    size: (i32, i32), dev: (i32, i32), at: IRect, bar: i32, dots: i32,
    mapped: bool, big: bool, up: bool, hover: i32, /* it has shown something */ shown: bool, wish: bool, zoom: f32,
    /// the server still reads the picture; since when; and when there was the last one
    busy: Option<Instant>, last: Instant, scaled: bool, /* what lies above the picture: its lower right corner on the device, and its size here. And how the server calls pixels with alpha */ pane: Option<(i32, i32, i32, i32)>, clear: Option<u32>,
    down: bool, held: Vec<(u32, i32)>, typing: bool, accent: u32, title: String,
    /// who drags something over it, and when it was dropped
    guest: u32, dropped: u32, asked: Option<(std::process::Child, Asked)>, pub inputs: Vec<In>, pub say: Option<String>, pub gone: bool,
}
impl Window {
    fn over(l: Link) -> Window {
        Window { l, names: [0; 24], xkb: None, shm: None, render: None, board: None, frame: None, size: (0, 0), dev: (0, 0), at: IRect::default(), bar: 44, dots: 96, mapped: false, big: false, up: false, hover: -1, shown: false, wish: false, zoom: 1., busy: None, last: Instant::now(), scaled: false, pane: None, clear: None,
            down: false, held: vec![], typing: false, accent: 0, title: String::new(), guest: 0, dropped: 0, asked: None, inputs: vec![], say: None, gone: false }
    }
    fn id(&self, n: u32) -> u32 { self.l.on.base + n }
    fn n(&self, n: N) -> u32 { self.names[n as usize] }
    /// Connect to the display and find out what it can do. `size` says how big the device may be.
    pub fn new(display: &str) -> Result<Window, String> { let mut w = Window::over(Link::open(display)?); w.learn(); Ok(w) }
    fn learn(&mut self) {
        for (i, n) in NAMES.iter().enumerate() { self.names[i] = self.l.atom(n); }
        // the desktop says how big letters are to be, for those who have small pixels
        let said = self.l.get(self.l.on.root, 23, false);
        let said = String::from_utf8_lossy(&said).lines().find_map(|l| l.strip_prefix("Xft.dpi:")?.trim().parse::<f32>().ok());
        self.dots = said.map_or(96, |d| (d as i32).clamp(72, 480));
        self.bar = 44 * self.dots / 96;
        self.xkb = self.l.extension("XKEYBOARD");
        if let Some((op, _)) = self.xkb {
            self.l.ask(op, 0, &[1]);
            self.l.answer();
            // a key that is held repeats without coming up in between; and we hear of another keyboard or language
            self.l.ask(op, 21, &[0x100, 1, 1, 0, 0, 0]);
            self.l.answer();
            self.l.ask(op, 1, &[0x100 | 3 << 16, 3 << 16, 3 | 3 << 16]);
        }
        self.shm = self.l.extension("MIT-SHM").filter(|(op, _)| { self.l.ask(*op, 0, &[]); self.l.answer().is_some_and(|r| (u16_at(&r, 8), u16_at(&r, 10)) >= (1, 2)) });
        self.render = self.l.extension("RENDER").and_then(|(op, _)| { self.l.ask(op, 0, &[0, 11]); self.l.answer()?; self.l.ask(op, 1, &[]); let r = self.l.answer()?; self.clear = clear(&r); Some((op, format(&r, self.l.on.visual)?)) });
    }
    /// Pixels and dots per inch of a device that fits on the monitor as it is, bar and frame included
    pub fn fit(&mut self) -> (i32, i32, i32) {
        let (w, h) = self.room();
        let (bar, edge) = (self.bar, 40 * self.dots / 96);
        [(720, 1280, 320), (600, 1066, 266), (540, 960, 240), (480, 854, 213), (432, 768, 192)].into_iter().find(|s| s.0 <= w && s.1 + bar + edge <= h).unwrap_or((360, 640, 160))
    }
    /// How much room there is on the first monitor, without the bars of the desktop
    fn room(&mut self) -> (i32, i32) {
        let s = self.l.on;
        let (mut w, mut h) = (s.w as i32, s.h as i32);
        if let Some((op, _)) = self.l.extension("RANDR") {
            self.l.ask(op, 0, &[1, 5]);
            if self.l.answer().is_some_and(|r| (u32_at(&r, 8), u32_at(&r, 12)) >= (1, 5)) {
                self.l.ask(op, 42, &[s.root, 1]);
                if let Some(r) = self.l.answer() {
                    let (mut at, mut v) = (32, vec![]);
                    while at + 24 <= r.len() { v.push((r[at + 4], u16_at(&r, at + 12) as i32, u16_at(&r, at + 14) as i32)); at += 24 + 4 * u16_at(&r, at + 6) as usize; }
                    if let Some(m) = v.iter().find(|m| m.0 != 0).or(v.first()) { (w, h) = (m.1, m.2); }
                }
            }
        }
        if let [_, _, x, y, ..] = self.l.get_words(s.root, self.n(N::Area))[..] { if x > 0 && y > 0 { (w, h) = (w.min(x as i32), h.min(y as i32)); } }
        (w.max(1), h.max(1))
    }
    /// Show it, for a device of this size
    pub fn open(&mut self, w: i32, h: i32) {
        self.dev = (w, h);
        let (rw, rh) = self.room();
        self.zoom = (rw as f32 / w as f32).min((rh - self.bar - 40 * self.dots / 96) as f32 / h as f32).clamp(0.1, 1.);
        let size = ((w as f32 * self.zoom) as i32, (h as f32 * self.zoom) as i32 + self.bar);
        let (s, id) = (self.l.on, self.id(WND));
        let colours = if s.colours != 0 { s.colours } else { self.l.ask(78, 0, &[self.id(COLOURS), s.root, s.visual]); self.id(COLOURS) };
        // border, what it does with its picture when it grows (nothing), what we want to hear of, colours
        self.l.ask(1, s.depth as u8, &[id, s.root, two((rw - size.0) / 2, (rh - size.1) / 2), two(size.0, size.1), two(0, 1), s.visual, 8 | 0x10 | 0x800 | 0x2000, 0, 0, EVENTS, colours]);
        self.l.ask(55, 0, &[self.id(GC), id, 1 << 16, 0]);
        self.l.put(id, 67, 31, 8, b"tinydroid\0Tinydroid\0");
        self.l.put(id, 36, 31, 8, x11::host().as_bytes());
        for (name, kind, v) in [(N::Protocols, 4, vec![self.n(N::Delete), self.n(N::Ping)]), (N::Pid, 6, vec![std::process::id()]), (N::Aware, 4, vec![5])] { self.l.put_words(id, self.n(name), kind, &v); }
        self.l.put(id, self.n(N::Theme), self.n(N::Utf8), 8, b"dark");
        self.l.put_words(id, self.n(N::Icon), 6, &icon());
        // no smaller than this
        let mut hint = [0u32; 18];
        (hint[0], hint[5], hint[6]) = (0x10, 200, 200);
        self.l.put_words(id, 40, 41, &hint);
        self.named("Tinydroid");
        self.l.ask(8, 0, &[id]);
        self.size = size;
        self.layout();
        self.l.flush(true);
    }
    /// For `resume`: the window stays, whoever comes next draws into it.
    pub fn keep(&mut self) -> String {
        self.free();
        self.lay(None);
        if self.scaled { self.unscale(); }
        let l = self.l.keep();
        format!("x11,{},{},{l}", self.zoom, self.bar)
    }
    pub fn resume(s: &str) -> Option<Window> {
        let mut v = s.strip_prefix("x11,")?.splitn(3, ',');
        let (zoom, bar) = (v.next()?.parse().ok()?, v.next()?.parse().ok()?);
        let mut w = Window::over(Link::resume(v.next()?)?);
        w.learn();
        (w.zoom, w.bar) = (zoom, bar);
        let id = w.id(WND);
        w.l.ask(14, 0, &[id]);
        let r = w.l.answer()?;
        w.size = (u16_at(&r, 16) as i32, u16_at(&r, 18) as i32);
        w.l.ask(3, 0, &[id]);
        w.mapped = w.l.answer()?[26] == 2;
        w.big = w.state().contains(&w.n(N::Full));
        Some(w)
    }
    /// The device behind a window that was there before
    pub fn become_(&mut self, w: i32, h: i32) { if self.dev != (0, 0) { return; } self.dev = (w, h); let s = self.at_size(); if s != self.size && !self.fixed() { self.shape(); } self.layout(); self.inputs.push(In::Lost(self.whole())); }
    fn at_size(&self) -> (i32, i32) { ((self.dev.0 as f32 * self.zoom) as i32, (self.dev.1 as f32 * self.zoom) as i32 + self.bar) }
    fn state(&mut self) -> Vec<u32> { self.l.get_words(self.id(WND), self.n(N::State)) }
    /// Its size is not ours to choose: it fills the screen
    fn fixed(&mut self) -> bool { let s = self.state(); [N::Full, N::Wide, N::High].iter().any(|n| s.contains(&self.n(*n))) }
    fn whole(&self) -> IRect { IRect::new(0, 0, self.dev.0, self.dev.1) }
    /// The size that suits the device, as far as there is room
    fn shape(&mut self) {
        let (rw, rh) = self.room();
        let k = self.zoom.min(rw as f32 / self.dev.0 as f32).min((rh - self.bar - 40 * self.dots / 96) as f32 / self.dev.1 as f32).max(0.1);
        let z = std::mem::replace(&mut self.zoom, k);
        let (w, h) = self.at_size();
        self.zoom = z;
        self.l.ask(12, 0, &[self.id(WND), 4 | 8, w.max(1) as u32, h.max(1) as u32]);
    }
    /// So many pixels are an inch in other windows (160: one for each of their points), and so many are as wide as one of the device. The quick settings are as big as the first says.
    pub fn inch(&self) -> (i32, f32) { (self.bar * 160 / 44, if self.scaled { self.at.w().max(1) as f32 / self.dev.0.max(1) as f32 } else { 1. }) }
    /// What lies above the picture, in pixels of the monitor: the server keeps it, and puts it there again with every part of the picture below it.
    pub fn lay(&mut self, p: Option<&Pane>) -> bool {
        let was = self.pane.take();
        if was.is_some() { let (op, _) = self.render.unwrap(); self.l.ask(op, 7, &[self.id(OVER_OF)]); self.l.ask(60, 0, &[self.id(OVER_GC)]); self.l.ask(54, 0, &[self.id(OVER)]); }
        let old = was.map(|o| self.over_at(o));
        let there = if let (Some(p), true, Some((op, _)), Some(form)) = (p, self.scaled, self.render, self.clear) {
            let (map, gc, of, wnd) = (self.id(OVER), self.id(OVER_GC), self.id(OVER_OF), self.id(WND));
            self.l.ask(53, 32, &[map, wnd, two(p.w, p.h)]);
            self.l.ask(55, 0, &[gc, map, 0]);
            self.l.ask(op, 4, &[of, map, form, 0]);
            let many = (128 << 10) / (p.w * 4).max(1);
            for (i, l) in p.px.chunks((p.w * many.max(1)) as usize).enumerate() {
                // red and blue change places
                let d: Vec<u8> = l.iter().flat_map(|v| (v.swap_bytes() >> 8 | v & 0xff00_0000).to_le_bytes()).collect();
                self.l.ask_with(72, 2, &[map, gc, two(p.w, l.len() as i32 / p.w), two(0, i as i32 * many.max(1)), 32 << 8], &d);
                self.l.flush(true);
            }
            self.pane = Some((p.r, p.b, p.w, p.h));
            true
        } else { false };
        for r in old.into_iter().chain(self.pane.map(|o| self.over_at(o))) { if self.scaled { self.compose(r.sect(&IRect::new(0, 0, self.at.w(), self.at.h()))); } }
        if self.big && self.up { self.draw_bar(); }
        self.l.flush(false);
        there
    }
    /// Where that is in the picture
    fn over_at(&self, (r, b, w, h): (i32, i32, i32, i32)) -> IRect {
        let (r, b) = ((r as f32 * self.at.w() as f32 / self.dev.0.max(1) as f32).round() as i32, (b as f32 * self.at.h() as f32 / self.dev.1.max(1) as f32).round() as i32);
        IRect::new(r - w, b - h, r, b)
    }
    fn bar_top(&self) -> i32 { self.size.1 - if self.big && !self.up { 0 } else { self.bar } }
    /// Where the picture is, as big as it fits
    fn layout(&mut self) {
        let (w, h) = (self.size.0, if self.big { self.size.1 } else { self.size.1 - self.bar }.max(1));
        let (dw, dh) = (self.dev.0.max(1), self.dev.1.max(1));
        let k = (w as f32 / dw as f32).min(h as f32 / dh as f32);
        // a pixel more or less is no reason to blur all of them
        let (pw, ph) = if (k - 1.).abs() * (dw.max(dh) as f32) < 2. && dw <= w && dh <= h { (dw, dh) } else { (((dw as f32 * k).round() as i32).clamp(1, w.max(1)), ((dh as f32 * k).round() as i32).clamp(1, h)) };
        let (l, t) = ((w - pw) / 2, (h - ph) / 2);
        self.at = IRect::new(l, t, l + pw, t + ph);
        let scaled = (pw, ph) != (dw, dh) && self.render.is_some();
        if self.scaled { self.unscale(); }
        if scaled { self.scale(); }
    }
    /// The picture has another size than the device: the server keeps it once as it is and scales it by itself.
    fn scale(&mut self) {
        let Some((op, form)) = self.render else { return };
        let (w, h) = self.dev;
        let (map, from, to, wnd, depth) = (self.id(MAP), self.id(FROM), self.id(TO), self.id(WND), self.l.on.depth as u8);
        self.l.ask(53, depth, &[map, wnd, two(w, h)]);
        self.fill_in(map, IRect::new(0, 0, w, h), 0);
        // (what lies beyond the edge is as the edge)
        self.l.ask(op, 4, &[from, map, form, 1, 2]);
        self.l.ask(op, 4, &[to, wnd, form, 0]);
        let k = |a: i32, b: i32| (a as f64 * 65536. / b as f64) as u32;
        self.l.ask(op, 28, &[from, k(w, self.at.w()), 0, 0, 0, k(h, self.at.h()), 0, 0, 0, 65536]);
        self.l.ask_with(op, 30, &[from, 8], b"bilinear");
        self.scaled = true;
    }
    fn unscale(&mut self) { if let Some((op, _)) = self.render { self.l.ask(op, 7, &[self.id(FROM)]); self.l.ask(op, 7, &[self.id(TO)]); self.l.ask(54, 0, &[self.id(MAP)]); } self.scaled = false; }
    fn colour(&mut self, c: u32) { self.l.ask(56, 0, &[self.id(GC), 4, 0xff00_0000 | c]); }
    fn fill_in(&mut self, on: u32, r: IRect, c: u32) { if !r.empty() { self.colour(c); self.l.ask(70, 0, &[on, self.id(GC), two(r.l, r.t), two(r.w(), r.h())]); } }
    /// What is around the picture, and the bar
    fn around(&mut self) {
        let (w, top, a, c) = (self.size.0, if self.big { self.size.1 } else { self.bar_top() }, self.at, if self.big { 0 } else { DARK });
        for r in [IRect::new(0, 0, w, a.t), IRect::new(0, a.b, w, top), IRect::new(0, a.t, a.l, a.b), IRect::new(a.r, a.t, w, a.b)] { self.fill_in(self.id(WND), r, c); }
        self.draw_bar();
    }
    fn draw_bar(&mut self) {
        if self.big && !self.up { return; }
        let (w, h) = (self.size.0, self.bar);
        let free = IRect::new(bar::place(bar::HOME, w, h).1, self.bar_top(), bar::place(bar::MORE, w, h).0, self.size.1);
        self.fill_in(self.id(WND), free, DARK);
        for i in 0..bar::BUTTONS { self.button(i); }
    }
    /// One of them (crate::bar). It goes over the connection, in pieces that are not too long for the server
    fn button(&mut self, i: i32) {
        let (wnd, gc, top, h) = (self.id(WND), self.id(GC), self.bar_top(), self.bar);
        let (l, r) = bar::place(i, self.size.0, h);
        let n = r - l;
        let px = bar::draw(i, n, h, self.hover == i);
        let many = (128 << 10) / (n * 4);
        for (k, d) in px.chunks((many * n) as usize).enumerate() {
            let d: Vec<u8> = d.iter().flat_map(|c| (0xff00_0000 | c).to_le_bytes()).collect();
            self.l.ask_with(72, 2, &[wnd, gc, two(n, d.len() as i32 / 4 / n), two(l, top + k as i32 * many), self.l.on.depth << 8], &d);
        }
    }
    fn point(&self, x: i32, y: i32) -> (f32, f32) { let a = self.at; ((x - a.l) as f32 * self.dev.0 as f32 / a.w().max(1) as f32, (y - a.t) as f32 * self.dev.1 as f32 / a.h().max(1) as f32) }

    // ---- the picture ----
    /// One picture at a time: while the server reads the last one the device waits. Who has put the window away gets none.
    pub fn ready(&self) -> bool { self.mapped && self.busy.is_none() && !self.l.waits() }
    pub fn turned(&mut self, w: i32, h: i32) {
        if self.dev == (w, h) { return; }
        self.dev = (w, h);
        self.inputs.push(In::Lost(self.whole()));
        if self.big || self.fixed() { self.layout(); self.around(); } else { self.shape(); self.layout(); }
    }
    fn frame(&mut self) -> bool {
        let n = (self.dev.0 * self.dev.1) as usize * 4;
        if self.frame.as_ref().is_some_and(|f| f.len >= n) { return true; }
        self.free();
        let Some(mut f) = Frame::new(n) else { return false };
        if let Some((op, _)) = self.shm { self.l.ask_file(op, 6, [self.id(SEG), 1], &f.f); f.lent = self.l.went_well(); if !f.lent { self.shm = None; } }
        self.frame = Some(f);
        true
    }
    fn free(&mut self) { if let (Some(f), Some((op, _))) = (self.frame.take(), self.shm) { if f.lent { self.l.ask(op, 2, &[self.id(SEG)]); } } }
    /// Lines of the picture: `part` of `all`, which comes from top to bottom. `more`: there are other parts of the same picture.
    pub fn show(&mut self, all: &IRect, part: &IRect, px: &[u8], stride: usize, more: bool) {
        let (w, h) = self.dev;
        if part.empty() || part.l < 0 || part.t < 0 || part.r > w || part.b > h || !self.frame() { return; }
        let n = part.w() as usize;
        let f = self.frame.as_mut().unwrap();
        for (y, l) in px.chunks_exact(stride).take(part.h() as usize).enumerate() {
            let to = f.row(((part.t as usize + y) * w as usize + part.l as usize) * 4, n * 4);
            // red and blue change places
            if stride >= n * 4 { for (t, p) in to.chunks_exact_mut(4).zip(l.chunks_exact(4)) { let v = u32::from_le_bytes([p[0], p[1], p[2], p[3]]); t.copy_from_slice(&(v.swap_bytes() >> 8 | 0xff00_0000).to_le_bytes()); } }
            else { for (t, p) in to.chunks_exact_mut(4).zip(l.chunks_exact(2)) { let v = tinydroid_core::gfx::paint::from565(p[0] as u32 | (p[1] as u32) << 8); t.copy_from_slice(&(v.swap_bytes() >> 8 | 0xff00_0000).to_le_bytes()); } }
        }
        if part.b < all.b { return; }
        self.last = Instant::now();
        self.send(all, !more);
        if !std::mem::replace(&mut self.shown, true) && self.wish != self.big { self.fill(self.wish); }
        self.l.flush(false);
    }
    fn send(&mut self, r: &IRect, last: bool) {
        let (on, x, y) = if self.scaled { (self.id(MAP), 0, 0) } else { (self.id(WND), self.at.l, self.at.t) };
        let (gc, depth, w) = (self.id(GC), self.l.on.depth, self.dev.0);
        let Some(f) = &self.frame else { return };
        if let (true, Some((op, _))) = (f.lent, self.shm) {
            self.l.ask(op, 3, &[on, gc, two(w, (f.len / 4 / w as usize) as i32), two(r.l, r.t), two(r.w(), r.h()), two(x + r.l, y + r.t), depth | 2 << 8 | (last as u32) << 16, self.id(SEG), 0]);
            if last { self.busy = Some(Instant::now()); }
        } else {
            // the server does not see our memory: over the connection, a piece at a time
            let n = r.w() as usize * 4;
            let many = (128 << 10) / n.max(1);
            for t in (r.t..r.b).step_by(many.max(1)) {
                let b = (t + many.max(1) as i32).min(r.b);
                let mut d = Vec::with_capacity(n * (b - t) as usize);
                for q in t..b { let a = (q as usize * w as usize + r.l as usize) * 4; d.extend_from_slice(unsafe { std::slice::from_raw_parts(f.at.add(a), n) }); }
                self.l.ask_with(72, 2, &[on, gc, two(r.w(), b - t), two(x + r.l, y + t), depth << 8], &d);
                self.l.flush(true);
            }
        }
        if self.scaled { let q = self.seen(r); self.compose(q); }
        if self.big && self.up { self.draw_bar(); }
    }
    /// Where a part of the device is in the window, with the pixels around it that it changes as well
    fn seen(&self, r: &IRect) -> IRect {
        let (kx, ky, a) = (self.at.w() as f32 / self.dev.0 as f32, self.at.h() as f32 / self.dev.1 as f32, self.at);
        let e = (kx.max(ky).ceil() as i32) + 1;
        IRect::new((r.l as f32 * kx) as i32 - e, (r.t as f32 * ky) as i32 - e, (r.r as f32 * kx).ceil() as i32 + e, (r.b as f32 * ky).ceil() as i32 + e).sect(&IRect::new(0, 0, a.w(), a.h()))
    }
    /// `r` in the picture as it is in the window
    fn compose(&mut self, r: IRect) {
        let Some((op, _)) = self.render else { return };
        if !r.empty() { self.l.ask(op, 8, &[1, self.id(FROM), 0, self.id(TO), two(r.l, r.t), 0, two(self.at.l + r.l, self.at.t + r.t), two(r.w(), r.h())]); }
        let Some(o) = self.pane.map(|o| self.over_at(o)) else { return };
        let q = o.sect(&r);
        if !q.empty() { self.l.ask(op, 8, &[3, self.id(OVER_OF), 0, self.id(TO), two(q.l - o.l, q.t - o.t), 0, two(self.at.l + q.l, self.at.t + q.t), two(q.w(), q.h())]); }
    }
    /// A part of the window has to be drawn again
    fn exposed(&mut self, r: IRect) {
        let p = r.sect(&self.at);
        if !p.empty() {
            let q = IRect::new(p.l - self.at.l, p.t - self.at.t, p.r - self.at.l, p.b - self.at.t);
            if self.scaled { self.compose(q); } else { self.inputs.push(In::Lost(q)); }
        }
        self.around();
    }
    /// It has been still for a while: memory for a picture is there again with the next one.
    fn calm(&mut self) { if self.busy.is_none() && self.last.elapsed() > Duration::from_secs(1) { if let Some(f) = &mut self.frame { f.rest(); } } }

    // ---- what comes from the server ----
    pub fn pump(&mut self) {
        self.l.pump();
        // a server that never says it is done must not stop the device
        if self.busy.is_some_and(|b| b.elapsed() > Duration::from_secs(2)) { self.busy = None; }
        while let Some(e) = self.l.events.pop_front() { self.event(&e); }
        self.answered();
        self.calm();
        self.l.flush(false);
        if self.l.dead { self.gone = true; }
    }
    /// How long nothing has to be done here, in ns. (What came together with an answer is here already, and the socket says nothing of it.)
    pub fn rest(&self) -> u64 { if !self.l.events.is_empty() || !self.inputs.is_empty() { 0 } else if self.frame.as_ref().is_some_and(|f| f.full) || self.asked.is_some() { 300_000_000 } else { u64::MAX } }
    fn event(&mut self, e: &[u8]) {
        let kind = e[0] & 0x7f;
        let (x, y, state) = (u16_at(e, 24) as i16 as i32, u16_at(e, 26) as i16 as i32, u16_at(e, 28) as u32);
        match kind {
            2 => self.key(e[1] as u32, state, u32_at(e, 4)),
            3 => { let k = e[1] as u32; if let Some(i) = self.held.iter().position(|h| h.0 == k) { let c = self.held.remove(i).1; self.inputs.push(In::Key(1, c, meta(state))); } }
            4 => self.press(e[1], x, y),
            5 => if e[1] == 1 && std::mem::take(&mut self.down) { let p = self.point(x, y); self.inputs.push(In::Touch(1, p.0, p.1)); },
            6 => self.moved(x, y),
            // the mouse has left the window
            8 => if !self.down { self.point_at(-1); if self.big { self.raise(false); } },
            10 => self.release(),
            12 => { let (l, t) = (u16_at(e, 8) as i32, u16_at(e, 10) as i32); self.exposed(IRect::new(l, t, l + u16_at(e, 12) as i32, t + u16_at(e, 14) as i32)); }
            18 => { self.mapped = false; self.release(); }
            19 => { self.mapped = true; self.inputs.push(In::Lost(self.whole())); }
            22 => { let s = (u16_at(e, 20) as i32, u16_at(e, 22) as i32); if s != self.size { self.sized(s); } }
            17 => self.gone = true,
            31 => self.handed(u32_at(e, 12), u32_at(e, 20)),
            33 => self.message(e),
            // another keyboard, another language
            34 => self.board = None,
            k if self.xkb.is_some_and(|x| x.1 == k) => { if e[1] < 2 { self.board = None; } }
            k if self.shm.is_some_and(|x| x.1 == k) => self.busy = None,
            _ => {}
        }
    }
    fn sized(&mut self, s: (i32, i32)) {
        self.size = s;
        let big = self.state().contains(&self.n(N::Full));
        let changed = std::mem::replace(&mut self.big, big) != big;
        if changed { self.up = false; self.inputs.push(In::Full(big)); }
        self.layout();
        // somebody has pulled at its edge: another device in it gets the same scale
        if !changed && !self.big && !self.fixed() { self.zoom = (self.at.w() as f32 / self.dev.0.max(1) as f32).clamp(0.1, 1.5); }
        self.around();
        self.inputs.push(In::Lost(self.whole()));
    }
    fn press(&mut self, b: u8, x: i32, y: i32) {
        if self.down && b != 1 { return; }
        let (p, far) = (self.point(x, y), self.dev.0.min(self.dev.1) as f32 * 0.2);
        let inside = p.0 >= 0. && p.1 >= 0. && p.0 < self.dev.0 as f32 && p.1 < self.dev.1 as f32;
        match b {
            1 if y >= self.bar_top() => match bar::at(x, self.size.0, self.bar) { bar::BACK => self.stroke(4), bar::HOME => self.stroke(3), bar::MORE => self.inputs.push(In::Quick), _ => {} },
            1 if inside => { self.down = true; self.inputs.push(In::Touch(0, p.0, p.1)); }
            3 | 8 => self.stroke(4),
            4..=7 if inside => {
                let (dx, dy) = [(0., far), (0., -far), (far, 0.), (-far, 0.)][b as usize - 4];
                if let Some(In::Wheel(_, _, u, v)) = self.inputs.last_mut() { *u += dx; *v += dy; } else { self.inputs.push(In::Wheel(p.0, p.1, dx, dy)); }
            }
            _ => {}
        }
    }
    fn moved(&mut self, x: i32, y: i32) {
        if self.down { let p = self.point(x, y); if let Some(In::Touch(2, a, b)) = self.inputs.last_mut() { (*a, *b) = p; } else { self.inputs.push(In::Touch(2, p.0, p.1)); } return; }
        if self.big { if y >= self.size.1 - 3 { self.raise(true); } else if y < self.size.1 - self.bar { self.raise(false); } }
        self.point_at(if y >= self.bar_top() { bar::at(x, self.size.0, self.bar) } else { -1 });
    }
    fn point_at(&mut self, i: i32) { let old = std::mem::replace(&mut self.hover, i); if old != i && (!self.big || self.up) { for k in [old, i] { if k >= 0 { self.button(k); } } } }
    /// The bar above a picture that fills the screen
    fn raise(&mut self, up: bool) { if std::mem::replace(&mut self.up, up) != up { self.hover = -1; let (w, h) = self.size; if up { self.draw_bar(); } else { self.exposed(IRect::new(0, h - self.bar, w, h)); } } }
    /// Full screen or not. The desktop decides, and we hear of it by the new size.
    fn fill(&mut self, on: bool) { let (root, wnd) = (self.l.on.root, self.id(WND)); self.l.send(root, 0x18_0000, wnd, self.n(N::State), [on as u32, self.n(N::Full), 0, 1, 0]); }
    pub fn toggle(&mut self) { self.fill(!self.big); }
    pub fn full(&mut self, on: bool) { self.wish = on; if self.shown && self.big != on { self.fill(on); } }
    fn stroke(&mut self, c: i32) { for a in [0, 1] { self.inputs.push(In::Key(a, c, 0)); } }
    /// Somebody else gets the keys: nobody says any more that one comes up.
    fn release(&mut self) {
        for (_, c) in std::mem::take(&mut self.held) { self.inputs.push(In::Key(1, c, 0)); }
        if std::mem::take(&mut self.down) { self.inputs.push(In::Touch(3, 0., 0.)); }
        self.accent = 0;
    }
    pub fn typing(&mut self, on: bool) { self.typing = on; self.accent = 0; if on { for (_, c) in std::mem::take(&mut self.held) { self.inputs.push(In::Key(1, c, 0)); } } }
    fn key(&mut self, k: u32, state: u32, time: u32) {
        let (shift, ctrl, alt, desk) = (state & 1 != 0, state & 4 != 0, state & 8 != 0, state & 0x40 != 0);
        if self.board.is_none() { self.board = self.xkb.map(|x| Board::of(&mut self.l, x.0)); }
        let Some(b) = self.board.as_ref().filter(|b| b.known()) else { return };
        // what stands on it, without any modifier but the language, and what it writes now
        let (on, now) = (b.sign(k, state & 0x6000 | state & 0x10), b.sign(k, state));
        let again = self.held.iter().find(|h| h.0 == k).map(|h| h.1);
        let l = letter_of(on, k);
        if ctrl && !alt && l == Some('v') { let (wnd, c, u, g) = (self.id(WND), self.n(N::Clipboard), self.n(N::Utf8), self.n(N::Got)); self.l.ask(24, 0, &[wnd, c, u, g, time]); return; }
        if ctrl && !alt && l == Some('r') { self.inputs.push(In::Turn); return; }
        if ctrl && shift && !alt && l == Some('s') { self.inputs.push(In::Shot); return; }
        match on { 0xffc8 => { self.fill(!self.big); return; } 0xff0d if alt => { self.fill(!self.big); return; } 0xffc7 => { self.inputs.push(In::Meter); return; } _ => {} }
        let c = again.unwrap_or_else(|| code(on, l, self.typing && !(on == 0xffc6 && ctrl && shift)));
        if c != 0 && !alt && !desk { self.accent = 0; if again.is_none() { self.held.push((k, c)); } self.inputs.push(In::Key(0, c, meta(state))); return; }
        if ctrl || alt || desk { return; }
        if x11::dead(now) { self.accent = now; return; }
        let Some(c) = x11::letter(now).filter(|c| !c.is_control()) else { return };
        let s = x11::joined(std::mem::take(&mut self.accent), c);
        if let Some(In::Text(t)) = self.inputs.last_mut() { t.push_str(&s); } else { self.inputs.push(In::Text(s)); }
    }
    fn message(&mut self, e: &[u8]) {
        let (kind, d) = (u32_at(e, 8), [12, 16, 20, 24, 28].map(|i| u32_at(e, i)));
        let is = |n: N| kind == self.names[n as usize];
        if is(N::Protocols) && d[0] == self.n(N::Delete) { self.inputs.push(In::Close); }
        // "are you still there?"
        else if is(N::Protocols) && d[0] == self.n(N::Ping) { let root = self.l.on.root; self.l.send(root, 0x18_0000, root, kind, d); }
        else if is(N::Position) { self.guest = d[0]; let (to, me, k, a) = (d[0], self.id(WND), self.n(N::Status), self.n(N::Copy)); self.l.send(to, 0, to, k, [me, 1, 0, 0, a]); }
        else if is(N::Drop) { self.guest = d[0]; self.dropped = d[2].max(1); let (wnd, s, u, g) = (self.id(WND), self.n(N::Selection), self.n(N::Uris), self.n(N::Got)); self.l.ask(24, 0, &[wnd, s, u, g, d[2]]); }
        else if is(N::Leave) { self.guest = 0; }
    }
    /// What we have asked another program for has come: a text, or names of files
    fn handed(&mut self, what: u32, prop: u32) {
        let v = if prop == 0 { vec![] } else { self.l.get(self.id(WND), prop, true) };
        let t = String::from_utf8_lossy(&v).into_owned();
        if what == self.n(N::Clipboard) { if !t.is_empty() { self.inputs.push(In::Text(t)); } return; }
        if what != self.n(N::Selection) || std::mem::take(&mut self.dropped) == 0 { return; }
        let l = paths(&t);
        let (to, me, k, a) = (std::mem::take(&mut self.guest), self.id(WND), self.n(N::Finished), self.n(N::Copy));
        self.l.send(to, 0, to, k, [me, !l.is_empty() as u32, a, 0, 0]);
        self.inputs.extend(l.into_iter().map(In::File));
    }

    // ---- the rest ----
    pub fn named(&mut self, t: &str) { if self.title != t { self.title = t.into(); let (w, n, u) = (self.id(WND), self.n(N::Name), self.n(N::Utf8)); self.l.put(w, 39, 31, 8, t.as_bytes()); self.l.put(w, n, u, 8, t.as_bytes()); } }
    /// A window with a question, by a program that desktops have for that. False: there is none
    fn ask(&mut self, q: Asked, zenity: &[&str], kde: &[&str]) -> bool {
        use std::process::*;
        if self.asked.is_some() { return true; }
        let run = |p: &str, a: &[&str]| Command::new(p).args(a).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok();
        let kde_first = std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.contains("KDE"));
        let c = if kde_first { run("kdialog", kde).or_else(|| run("zenity", zenity)) } else { run("zenity", zenity).or_else(|| run("kdialog", kde)) };
        self.asked = c.map(|c| (c, q));
        self.asked.is_some()
    }
    pub fn pick(&mut self) -> bool { self.ask(Asked::File, &["--file-selection", "--title=Tinydroid"], &["--title", "Tinydroid", "--getopenfilename"]) }
    /// An app wants to show a page in the browser of this computer: only if somebody here wants that, too
    pub fn page(&mut self, u: &str) { let q = format!("{}\n\n{}", tinydroid_core::tr!("An app wants to open this page in the browser:"), u.chars().take(300).collect::<String>()); if !self.ask(Asked::Page(u.into()), &["--question", "--no-markup", "--title=Tinydroid", &format!("--text={q}")], &["--title", "Tinydroid", "--yesno", &q]) { self.say = Some(q); } }
    fn answered(&mut self) {
        let Some((c, _)) = &mut self.asked else { return };
        let ok = match c.try_wait() { Ok(None) => return, Ok(Some(s)) => s.success(), Err(_) => false };
        let Some((mut c, q)) = self.asked.take() else { return };
        if !ok { return; }
        match q {
            Asked::File => { let mut s = String::new(); if let Some(o) = &mut c.stdout { let _ = std::io::Read::read_to_string(o, &mut s); } let s = s.trim_end_matches('\n'); if !s.is_empty() { self.inputs.push(In::File(s.into())); } }
            Asked::Page(u) => show_outside(&u),
        }
    }
}
/// Open a page or a folder with whatever this desktop has for it
pub fn show_outside(u: &str) { use std::process::*; if let Ok(mut c) = Command::new("xdg-open").arg(u).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() { std::thread::spawn(move || { let _ = c.wait(); }); } }
/// How pixels with alpha are called there: eight bits for each, alpha first, then red
fn clear(r: &[u8]) -> Option<u32> { (0..u32_at(r, 8) as usize).filter_map(|i| r.get(32 + 28 * i..60 + 28 * i)).find(|f| (f[4], f[5]) == (1, 32) && [8, 10, 12, 14, 16, 18, 20, 22].map(|k| u16_at(f, k)) == [16, 255, 8, 255, 0, 255, 24, 255]).map(|f| u32_at(f, 0)) }
/// How the pixels of this visual are called there (RENDER)
fn format(r: &[u8], visual: u32) -> Option<u32> {
    let (mut at, screens) = (32 + 28 * u32_at(r, 8) as usize, u32_at(r, 12));
    for _ in 0..screens { let n = u32_at(r, at); at += 8; for _ in 0..n { let k = u16_at(r, at + 2) as usize; at += 8; for v in r.get(at..at + 8 * k)?.chunks_exact(8) { if u32_at(v, 0) == visual { return Some(u32_at(v, 4)); } } at += 8 * k; } }
    None
}
/// The files in a list of addresses
fn paths(t: &str) -> Vec<String> {
    t.lines().filter_map(|l| { let p = l.trim().strip_prefix("file://")?; let b = p[p.find('/')?..].as_bytes(); let (mut o, mut i) = (vec![], 0); while i < b.len() { let x = (b[i] == b'%').then(|| std::str::from_utf8(b.get(i + 1..i + 3)?).ok().and_then(|h| u8::from_str_radix(h, 16).ok())).flatten(); if let Some(x) = x { o.push(x); i += 3; } else { o.push(b[i]); i += 1; } } String::from_utf8(o).ok() }).take(100).collect()
}
fn meta(state: u32) -> i32 { (if state & 1 != 0 { 0x41 } else { 0 }) | (if state & 4 != 0 { 0x3000 } else { 0 }) | if state & 2 != 0 { 0x10_0000 } else { 0 } }
/// The Latin letter of a key: what stands on it, or, where other letters stand there, the one that has this place on most keyboards
fn letter_of(on: u32, k: u32) -> Option<char> {
    if matches!(on, 0x41..=0x5a | 0x61..=0x7a) { return char::from_u32(on | 0x20); }
    if !(0x100..0xfe00).contains(&on) && on < 0x100_0000 { return None; }
    [(24, "qwertyuiop"), (38, "asdfghjkl"), (52, "zxcvbnm")].iter().find_map(|(a, l)| l.chars().nth(k.checked_sub(*a)? as usize))
}
/// The number that a key has in Android. Those with characters on them are keys only when nobody writes text.
fn code(on: u32, letter: Option<char>, typing: bool) -> i32 {
    let k = match on { 0xff08 => 67, 0xff09 | 0xfe20 => 61, 0xff0d | 0xff8d => 66, 0xff1b => 4, 0xff50 | 0xff95 => 122, 0xff51 | 0xff96 => 21, 0xff52 | 0xff97 => 19, 0xff53 | 0xff98 => 22, 0xff54 | 0xff99 => 20, 0xff55 | 0xff9a => 92, 0xff56 | 0xff9b => 93, 0xff57 | 0xff9c => 123, 0xffff | 0xff9f => 112, 0xff67 => 82, _ => 0 };
    if k != 0 || typing { return k; }
    if let Some(c) = letter { return c as i32 - 'a' as i32 + 29; }
    match on {
        0x20 => 62, 0x30..=0x39 => on as i32 - 0x30 + 7, 0xffb0..=0xffb9 => on as i32 - 0xffb0 + 144, 0xffe1 => 59, 0xffe2 => 60, 0xffe3 => 113, 0xffe4 => 114, 0xffbe..=0xffc6 => on as i32 - 0xffbe + 131, 0xffc9 => 142,
        0x2c => 55, 0x2e => 56, 0x2d => 69, 0x3d => 70, 0x3b => 74, 0x27 => 75, 0x5b => 71, 0x5d => 72, 0x5c => 73, 0x2f => 76, 0x60 => 68, 0xffaa => 155, 0xffab => 157, 0xffad => 156, 0xffae | 0xffac => 158, 0xffaf => 154, _ => 0,
    }
}
/// A phone, for the list of windows: 48x48 pixels, drawn here because a picture in a file would need a decoder
fn icon() -> Vec<u32> {
    let mut v = vec![48, 48];
    let inside = |x: i32, y: i32, l: i32, t: i32, r: i32, b: i32, c: i32| { let (dx, dy) = ((l + c - x).max(x - (r - 1 - c)).max(0), (t + c - y).max(y - (b - 1 - c)).max(0)); x >= l && x < r && y >= t && y < b && dx * dx + dy * dy <= c * c };
    for y in 0..48 { for x in 0..48 { v.push(if !inside(x, y, 10, 1, 38, 47, 6) { 0 } else if !inside(x, y, 13, 4, 35, 44, 3) { 0xff0a_0f1c } else if inside(x, y, 20, 40, 28, 42, 0) { 0xffff_ffff } else { 0xff2f_6bff }); } }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dropped_files() {
        assert_eq!(paths("# a note\r\nfile:///home/a%20b/x.apk\r\nhttp://x/y\r\nfile://host/z%C3%A9%\r\nfile://\r\n"), ["/home/a b/x.apk", "/zé%"]);
    }
    #[test]
    fn keys() {
        // Q in English and at the same place in Russian; a digit, Shift; none of them while somebody writes
        for (on, k, c) in [(0x71, 24, 45), (0x6ca, 24, 45), (0x31, 10, 8), (0xffe1, 50, 59), (0xffb5, 84, 149), (0xffbe, 67, 131)] { let l = letter_of(on, k); assert_eq!((code(on, l, false), code(on, l, true)), (c, 0), "{on:x}"); }
        for (on, c) in [(0xff0d, 66), (0xff08, 67), (0xff1b, 4), (0xff51, 21)] { assert_eq!(code(on, None, true), c); }
        assert_eq!(letter_of(0xe9, 11), None);
    }
    #[test]
    fn frames_give_their_memory_back() {
        let mut f = Frame::new(1 << 20).unwrap();
        f.row(0, 4096).fill(7);
        f.rest();
        assert!(!f.full && f.row(0, 4096).iter().all(|b| *b == 0));
    }
    #[test]
    fn the_icon() { let i = icon(); assert!(i.len() == 2 + 48 * 48 && i[2] == 0 && i[2 + 24 * 48 + 24] == 0xff2f_6bff); }
}
