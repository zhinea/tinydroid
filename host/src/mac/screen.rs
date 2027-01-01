//! AppKit runs on the interpreter thread. Window callbacks only queue input;
//! the machine can call back into its display while consuming it.
use super::{sock, sound::Speaker};
use crate::serve::{self, Front};
use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr, CString};
use tinydroid_core::{gfx::{geom::IRect, paint::from565}, machine::Machine, tr};

type Window = *mut c_void;
type SendInput = extern "C" fn(*const c_void, i32, i32, i32, f32, f32, f32, f32, *const c_char);
extern "C" {
    fn td_open(queue: *const c_void, send: SendInput, w: i32, h: i32, frame: *const f64, labels: *const *const c_char) -> Window;
    fn td_close(window: Window);
    fn td_frame(window: Window, frame: *mut f64) -> bool;
    fn td_title(window: Window, title: *const c_char);
    fn td_languages(buf: *mut c_char, cap: usize) -> usize;
    fn td_full(window: Window, on: bool);
    fn td_url(window: Window, url: *const c_char, allowed: *const c_char) -> bool;
    fn td_reveal(path: *const c_char);
    #[cfg(test)]
    fn td_is_login(url: *const c_char, allowed: *const c_char) -> bool;
    fn td_events();
    fn td_sleep(ns: u64);
    fn td_pixels(window: Window, w: i32, h: i32) -> *mut u8;
    fn td_present(window: Window);
    fn td_typing(window: Window, on: bool);
    fn td_caret(window: Window, l: i32, t: i32, r: i32, b: i32);
    fn td_pick(window: Window);
}

enum Input {
    Touch(i32, f32, f32), Wheel(f32, f32, f32, f32, bool), Key(i32, i32, i32), Text(String), Compose(String), File(String), Turn, Close, Answer(String), Full(bool), Meter,
}
type Queue = RefCell<Vec<Input>>;

extern "C" fn receive(queue: *const c_void, kind: i32, a: i32, b: i32, x: f32, y: f32, dx: f32, dy: f32, text: *const c_char) {
    // The view borrows this stable allocation until td_close disconnects it.
    if queue.is_null() { return; }
    let mut q = unsafe { &*queue.cast::<Queue>() }.borrow_mut();
    let string = || unsafe { CStr::from_ptr(text).to_string_lossy().into_owned() };
    let event = match kind {
        1 => {
            if a == 2 { if let Some(Input::Touch(2, u, v)) = q.last_mut() { (*u, *v) = (x, y); return; } }
            Input::Touch(a, x, y)
        }
        2 => Input::Wheel(x, y, dx, dy, a != 0),
        3 => Input::Key(a, b, x as i32),
        4 if !text.is_null() => Input::Text(string()),
        5 if !text.is_null() => Input::File(string()),
        6 => Input::Turn,
        7 => Input::Close,
        8 if !text.is_null() => Input::Compose(string()),
        9 if !text.is_null() => Input::Answer(string()),
        10 => Input::Full(a != 0),
        11 => Input::Meter,
        _ => return,
    };
    q.push(event);
}

// The platform session handles a single callback while the requesting app is alive.
struct Login { apk: String, names: Vec<String> }
impl Login {
    fn parse(s: &str) -> Option<Self> {
        let (schemes, apk) = s.split_once(" /")?;
        let names: Vec<_> = schemes.split_whitespace().map(str::to_ascii_lowercase).filter(|s| crate::scheme::fit(s)).take(8).collect();
        if names.is_empty() || apk.is_empty() { return None; }
        Some(Self { apk: format!("/{apk}"), names })
    }
    fn answer(self, url: &str) -> Option<String> {
        self.names.contains(&crate::scheme::name(url)?).then(|| format!("{} {url}", self.apk))
    }
}

pub fn preferred_languages() -> Vec<String> {
    let mut buf = [0u8; 512];
    let n = unsafe { td_languages(buf.as_mut_ptr().cast(), buf.len()) };
    std::str::from_utf8(&buf[..n]).unwrap_or("").lines().filter(|s| !s.is_empty()).map(String::from).collect()
}

pub struct Screen {
    next: Option<Login>, login: Option<Login>,
    speaker: Speaker, window: Window, inputs: Box<Queue>, size: (i32, i32), short: bool, data: String, open: Option<String>, close: bool,
}
impl Drop for Screen {
    fn drop(&mut self) { self.speaker.close(); unsafe { td_close(self.window); } }
}

fn frame(s: &str) -> Option<[f64; 4]> {
    let s = s.strip_prefix("mac,")?;
    let mut it = s.strip_prefix("full,").unwrap_or(s).split(',');
    let mut f = [0.; 4];
    for v in &mut f { *v = it.next()?.parse::<f64>().ok()?; if !v.is_finite() { return None; } }
    (it.next().is_none() && f[2] > 0. && f[3] > 0.).then_some(f)
}
fn bytes(w: i32, h: i32) -> Option<usize> {
    if w <= 0 || h <= 0 { return None; }
    (w as usize).checked_mul(h as usize)?.checked_mul(4).filter(|&n| n <= isize::MAX as usize)
}
impl Screen {
    pub fn new(w: i32, h: i32, short: bool, data: &str, keep: Option<&str>) -> Result<Self, String> {
        bytes(w, h).ok_or("invalid screen size")?;
        let inputs = Box::<Queue>::default();
        let f = keep.and_then(frame).unwrap_or_default();
        let names = [tr!("Back"), tr!("Home"), tr!("Rotate"), tr!("Open APK"), tr!("Full screen"), tr!("Close"), tr!("Quit Tinydroid"), tr!("Window")].map(|s| CString::new(s).unwrap());
        let labels = names.each_ref().map(|s| s.as_ptr());
        let window = unsafe { td_open(std::ptr::from_ref(&*inputs).cast(), receive, w, h, f.as_ptr(), labels.as_ptr()) };
        if window.is_null() { return Err("cannot open an AppKit window; use --script for a headless run".into()); }
        if keep.is_some_and(|s| s.starts_with("mac,full,") && frame(s).is_some()) { unsafe { td_full(window, true); } }
        Ok(Self { next: None, login: None, speaker: Speaker::default(), window, inputs, size: (w, h), short, data: data.into(), open: None, close: false })
    }
}

// The compositor sends bands of a dirty rectangle. A one-pixel RGB565 row
// has the same padded stride as RGBA, so the format must come from Config.
fn paint(dst: &mut [u8], size: (i32, i32), part: &IRect, px: &[u8], stride: usize, short: bool) -> bool {
    let (w, h) = size;
    if part.empty() || part.l < 0 || part.t < 0 || part.r > w || part.b > h || bytes(w, h) != Some(dst.len()) { return false; }
    let n = part.w() as usize;
    if stride < n * if short { 2 } else { 4 } || px.len() / stride < part.h() as usize { return false; }
    for (y, row) in px.chunks_exact(stride).take(part.h() as usize).enumerate() {
        let start = ((part.t as usize + y) * w as usize + part.l as usize) * 4;
        let out = &mut dst[start..start + n * 4];
        if short {
            for (p, v) in out.chunks_exact_mut(4).zip(row.chunks_exact(2)) { p.copy_from_slice(&from565(u16::from_le_bytes([v[0], v[1]]) as u32).to_le_bytes()); }
        } else { out.copy_from_slice(&row[..n * 4]); }
    }
    true
}
impl Front for Screen {
    fn keep(&mut self) -> Option<String> {
        self.speaker.close();
        let mut f = [0.; 4];
        let full = if unsafe { td_frame(self.window, f.as_mut_ptr()) } { "full," } else { "" };
        Some(format!("mac,{full}{},{},{},{}", f[0], f[1], f[2], f[3]))
    }
    fn sleep(&self, ns: u64, more: Vec<(sock::Sock, bool)>) {
        if !self.inputs.borrow().is_empty() { return; }
        // AppKit wakes immediately on input. Keep a bound on socket latency when the guest is idle.
        let ns = if !more.is_empty() || sock::belled() { ns.min(16_000_000) } else { ns };
        tinydroid_core::hands::sleep(|| unsafe { td_sleep(ns); });
    }
    fn tell(&mut self, s: &str) {
        if let Some(s) = s.strip_prefix("return ") { self.next = Login::parse(s); return; }
        if let Some(url) = s.strip_prefix("url ") {
            let login = self.next.take();
            let names = login.as_ref().map(|l| l.names.join(" ")).unwrap_or_default();
            if let (Ok(url), Ok(names)) = (CString::new(url), CString::new(names)) {
                if unsafe { td_url(self.window, url.as_ptr(), names.as_ptr()) } { self.login = login; }
            }
        }
        if let Some(path) = s.strip_prefix("reveal ") {
            if let Ok(p) = CString::new(path) { unsafe { td_reveal(p.as_ptr()); } }
        }
        if let Some(on) = s.strip_prefix("full ") { unsafe { td_full(self.window, on == "1"); } }
        if let Some(v) = s.strip_prefix("typing ") { unsafe { td_typing(self.window, v == "1"); } }
        if let Some(v) = s.strip_prefix("caret ") {
            let mut it = v.split_whitespace().map(str::parse::<i32>);
            if let [Some(Ok(l)), Some(Ok(t)), Some(Ok(r)), Some(Ok(b))] = std::array::from_fn(|_| it.next()) {
                unsafe { td_caret(self.window, l, t, r, b); }
            }
        }
    }
    fn listening(&self) -> bool { true }
    fn hear(&mut self, pcm: &[i16]) { self.speaker.play(pcm); }
    fn pump(&mut self, m: &mut Machine) {
        self.speaker.tick();
        unsafe { td_events(); }
        let pending = self.inputs.take();
        for e in pending {
            match e {
                Input::Touch(a, x, y) => m.touch(a, x, y),
                Input::Wheel(x, y, dx, dy, notch) => m.wheel(x, y, dx, dy, notch),
                Input::Key(a, k, meta) => m.key(a, k, meta),
                Input::Text(s) => m.text(&s),
                Input::Compose(s) => m.compose(&s),
                Input::Turn => m.turn(""),
                Input::Full(on) => m.tell("Ltinydroid/Prefs;", "full(Ljava/lang/String;)V", if on { "1" } else { "0" }),
                Input::Meter => m.tell("Ltinydroid/Prefs;", "meter(Ljava/lang/String;)V", ""),
                Input::Answer(url) => if let Some(s) = self.login.take().and_then(|l| l.answer(&url)) {
                    m.tell("Ltinydroid/Atm;", "back(Ljava/lang/String;)V", &s);
                },
                Input::Close => self.close = true,
                Input::File(path) => match serve::take(&self.data, &path) {
                    Some((n, true)) => self.open = Some(format!("/data/app/{n}")),
                    r => tinydroid_core::fw::sysui::toast(&mut m.vm, &r.map_or(tr!("The file can't be copied").into(), |x| tr!("Copied to Downloads: {0}", x.0)), 5000),
                },
            }
        }
    }
    fn opened(&mut self) -> Option<String> { self.open.take() }
    fn ready(&self) -> bool { true }
    fn turned(&mut self, w: i32, h: i32) { self.size = (w, h); }
    fn show(&mut self, all: &IRect, part: &IRect, px: &[u8], stride: usize, more: bool) {
        let (w, h) = self.size;
        let Some(n) = bytes(w, h) else { return; };
        unsafe {
            // The bitmap owns exactly w*h RGBA pixels until the next resize. No AppKit calls during the copy.
            let p = td_pixels(self.window, w, h);
            if p.is_null() || !paint(std::slice::from_raw_parts_mut(p, n), self.size, part, px, stride, self.short) { return; }
            if part.b == all.b && !more { td_present(self.window); }
        }
    }
    fn pick(&mut self) -> bool { unsafe { td_pick(self.window); } true }
    fn title(&mut self, s: &str) { if let Ok(c) = CString::new(s) { unsafe { td_title(self.window, c.as_ptr()); } } }
    fn closing(&mut self) -> bool { std::mem::take(&mut self.close) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dirty_bands_and_padded_565() {
        let mut dst = [7; 24];
        let r = IRect::new(1, 0, 2, 2);
        assert!(paint(&mut dst, (3, 2), &r, &[0, 248, 0, 0, 31, 0, 0, 0], 4, true));
        assert_eq!(&dst[4..8], &[255, 0, 0, 255]);
        assert_eq!(&dst[16..20], &[0, 0, 255, 255]);
        assert_eq!(&dst[8..16], &[7; 8]);
        assert!(paint(&mut dst, (3, 2), &IRect::new(1, 1, 3, 2), &[3; 8], 8, false));
        assert_eq!(&dst[16..24], &[3; 8]);
        let before = dst;
        assert!(!paint(&mut dst, (3, 2), &r, &[0; 4], 4, false));
        assert!(!paint(&mut dst, (3, 2), &IRect::new(-1, 0, 1, 1), &[0; 8], 4, false));
        assert_eq!(dst, before);
    }
    #[test]
    fn callbacks_copy_text_and_coalesce_only_adjacent_moves() {
        let q = Queue::default();
        let p = std::ptr::from_ref(&q).cast();
        let touch = |action, x| receive(p, 1, action, 0, x, 5., 0., 0., std::ptr::null());
        touch(0, 1.);
        touch(2, 2.);
        touch(2, 3.);
        let text = CString::new("输入").unwrap();
        receive(p, 4, 0, 0, 0., 0., 0., 0., text.as_ptr());
        drop(text);
        touch(2, 4.);
        touch(1, 5.);
        assert!(matches!(q.take().as_slice(), [Input::Touch(0, 1., _), Input::Touch(2, 3., _), Input::Text(s), Input::Touch(2, 4., _), Input::Touch(1, 5., _)] if s == "输入"));
    }
    #[test]
    fn callback_belongs_to_the_requesting_app() {
        let login = || Login::parse("https file app.test /data/app/demo (1).apk").unwrap();
        assert_eq!(login().names, ["app.test"]);
        assert_eq!(login().answer("app.test:/done?x=1").as_deref(), Some("/data/app/demo (1).apk app.test:/done?x=1"));
        for u in ["", "http://localhost/", "app.test:/a b", "other:/done"] { assert!(login().answer(u).is_none()); }
        let is_login = |url: &str| unsafe { td_is_login(CString::new(url).unwrap().as_ptr(), c"app.test".as_ptr()) };
        assert!(is_login("https://example.org/login?redirect_uri=app.test%3A%2Fdone"));
        for u in ["https://example.org", "https://example.org/?redirect_uri=other:/done", "file:///tmp/?redirect_uri=app.test:/done"] {
            assert!(!is_login(u));
        }
    }
    #[test]
    fn geometry_survives_exec() {
        assert_eq!(frame("mac,full,-15,16,400,700"), Some([-15., 16., 400., 700.]));
        assert_eq!(frame("mac,-15,16,400,700"), Some([-15., 16., 400., 700.]));
        for s in ["mac,nan,1,2,3", "mac,0,0,0,120", "mac,1,2,3", "mac,1,2,3,4,5", "2,1"] { assert_eq!(frame(s), None); }
    }
}
