//! The window as the device sees it: what somebody did there goes in, pictures, sound and messages come out (crate::serve::Front).
use super::{sound::Speaker, window::{self, In, Window}};
use crate::os::sock::Sock;
use crate::serve::{self, Front};
use tinydroid_core::fw::view::Pane;
use tinydroid_core::gfx::geom::IRect;
use tinydroid_core::machine::*;
use tinydroid_core::tr;

pub struct Screen { w: Window, s: Speaker, data: String, open: Option<String>, close: bool, shot_until: Option<std::time::Instant> }
/// Is there a display that a window can be on?
pub fn there() -> bool { std::env::var("DISPLAY").is_ok_and(|d| !d.is_empty()) }
impl Screen {
    pub fn new() -> Result<Screen, String> { Window::new(&std::env::var("DISPLAY").unwrap_or_default()).map(Screen::of) }
    pub fn resume(s: &str) -> Option<Screen> { Window::resume(s).map(Screen::of) }
    fn of(w: Window) -> Screen { Screen { w, s: Speaker::default(), data: String::new(), open: None, close: false, shot_until: None } }
    pub fn fit(&mut self) -> (i32, i32, i32) { self.w.fit() }
    /// The device behind it has this size, and its files lie there.
    pub fn begin(&mut self, new: bool, w: i32, h: i32, data: &str) { self.data = data.into(); if new { self.w.open(w, h); } else { self.w.become_(w, h); } }
}
impl Front for Screen {
    fn keep(&mut self) -> Option<String> { self.s.close(); Some(self.w.keep()) }
    fn sleep(&self, ns: u64, more: Vec<(Sock, bool)>) {
        let mut l = more;
        l.push((self.w.l.fd, self.w.l.waits()));
        crate::os::sock::wait(&l, ns.min(self.w.rest()).min(if self.s.waits() { 20_000_000 } else { u64::MAX }));
    }
    fn tell(&mut self, s: &str) {
        match s.split_once(' ') {
            Some(("typing", v)) => self.w.typing(v == "1"),
            Some(("full", v)) => self.w.full(v == "1"),
            Some(("window", "full")) => self.w.toggle(),
            Some(("url", u)) if u.starts_with("http") => self.w.page(u),
            Some(("reveal", p)) => window::show_outside(p),
            _ => {}
        }
    }
    fn listening(&self) -> bool { true }
    fn hear(&mut self, pcm: &[i16]) { self.s.play(pcm); }
    fn pump(&mut self, m: &mut Machine) {
        self.s.go_on();
        self.w.pump();
        { let (i, z) = self.w.inch(); m.spread(i, z); }
        for i in std::mem::take(&mut self.w.inputs) {
            match i {
                In::Touch(a, x, y) => m.touch(a, x, y),
                In::Wheel(x, y, dx, dy) => m.wheel(x, y, dx, dy, true),
                In::Key(a, k, s) => m.key(a, k, s),
                In::Text(t) => m.text(&t),
                In::Quick => { let (i, z) = self.w.inch(); m.quick(i, z) }
                In::Turn => m.turn(""),
                In::Shot => self.shot_until = crate::ask_shot(),
                In::Meter => m.tell("Ltinydroid/Prefs;", "meter(Ljava/lang/String;)V", ""),
                In::Full(on) => m.tell("Ltinydroid/Prefs;", "full(Ljava/lang/String;)V", if on { "1" } else { "0" }),
                In::Lost(r) => m.expose(r),
                In::Close => self.close = true,
                In::File(p) => match serve::take(&self.data, &p) {
                    Some((n, true)) => self.open = Some(format!("/data/app/{n}")),
                    r => tinydroid_core::fw::sysui::toast(&mut m.vm, &r.map_or(tr!("The file can't be copied").into(), |x| tr!("Copied to Downloads: {0}", x.0)), 5000),
                },
            }
        }
        crate::shot(m, &mut self.shot_until);
        if let Some(t) = self.w.say.take() { tinydroid_core::fw::sysui::toast(&mut m.vm, &t, 8000); }
    }
    fn opened(&mut self) -> Option<String> { self.open.take() }
    fn ready(&self) -> bool { self.w.ready() }
    fn turned(&mut self, w: i32, h: i32) { self.w.turned(w, h) }
    fn over(&mut self, p: Option<&Pane>) -> bool { self.w.lay(p) }
    fn show(&mut self, all: &IRect, part: &IRect, px: &[u8], stride: usize, more: bool) { self.w.show(all, part, px, stride, more) }
    fn title(&mut self, t: &str) { self.w.named(t) }
    fn pick(&mut self) -> bool { self.w.pick() }
    fn closing(&mut self) -> bool { std::mem::take(&mut self.close) }
    fn gone(&self) -> bool { self.w.gone }
}
