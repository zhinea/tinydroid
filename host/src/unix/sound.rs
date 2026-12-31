//! The speaker for the window: ALSA, which every Linux has and which PipeWire and PulseAudio answer as well. It is loaded with the first sound and goes when it has been quiet for some seconds.
use std::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
use std::time::{Duration, Instant};
type P = *mut c_void;
type Hush = unsafe extern "C" fn(*const c_char, c_int, *const c_char, c_int, *const c_char, ...);
struct Alsa { open: unsafe extern "C" fn(*mut P, *const c_char, c_int, c_int) -> c_int, set: unsafe extern "C" fn(P, c_int, c_int, c_uint, c_uint, c_int, c_uint) -> c_int, write: unsafe extern "C" fn(P, *const i16, c_ulong) -> c_long, mend: unsafe extern "C" fn(P, c_int, c_int) -> c_int, close: unsafe extern "C" fn(P) -> c_int }
/// So much may wait, 0.4 s: more would be heard too late
const MOST: usize = 48_000 * 2 * 4 / 10;
#[derive(Default)]
pub struct Speaker { a: Option<Option<Alsa>>, p: usize, left: Vec<i16>, last: Option<Instant>, again: Option<Instant> }
unsafe extern "C" fn hush(_: *const c_char, _: c_int, _: *const c_char, _: c_int, _: *const c_char) {}
fn load() -> Option<Alsa> {
    unsafe {
        let l = libc::dlopen(c"libasound.so.2".as_ptr(), libc::RTLD_NOW);
        if l.is_null() { return None; }
        let f = |n: &std::ffi::CStr| Some(libc::dlsym(l, n.as_ptr())).filter(|p| !p.is_null());
        // it writes its complaints to the terminal otherwise
        if let Some(h) = f(c"snd_lib_error_set_handler") { let h: unsafe extern "C" fn(Option<Hush>) -> c_int = std::mem::transmute(h); h(Some(std::mem::transmute::<*const (), Hush>(hush as *const ()))); }
        Some(Alsa { open: std::mem::transmute(f(c"snd_pcm_open")?), set: std::mem::transmute(f(c"snd_pcm_set_params")?), write: std::mem::transmute(f(c"snd_pcm_writei")?), mend: std::mem::transmute(f(c"snd_pcm_recover")?), close: std::mem::transmute(f(c"snd_pcm_close")?) })
    }
}
impl Speaker {
    /// 48 kHz, left and right in turn. Without a speaker it is thrown away.
    pub fn play(&mut self, pcm: &[i16]) {
        let now = Instant::now();
        if self.p == 0 {
            // (nobody opens one for silence)
            if pcm.iter().all(|v| *v == 0) || self.again.is_some_and(|a| now < a) { return; }
            let Some(a) = self.a.get_or_insert_with(load) else { return };
            unsafe {
                let mut p: P = std::ptr::null_mut();
                // for playing, without waiting; 16 bits, one after the other; other rates by the library; 80 ms
                if (a.open)(&mut p, c"default".as_ptr(), 0, 1) < 0 { self.again = Some(now + Duration::from_secs(5)); return; }
                if (a.set)(p, 2, 3, 2, 48_000, 1, 80_000) < 0 { (a.close)(p); self.again = Some(now + Duration::from_secs(5)); return; }
                self.p = p as usize;
            }
        }
        if pcm.iter().any(|v| *v != 0) { self.last = Some(now); }
        if self.left.len() < MOST { self.left.extend_from_slice(pcm); }
        self.go_on();
    }
    /// Hand on what has not found room so far.
    pub fn go_on(&mut self) {
        let Some(Some(a)) = &self.a else { return };
        if self.p == 0 { return; }
        for _ in 0..4 {
            let n = self.left.len() / 2;
            if n == 0 { break; }
            let r = unsafe { (a.write)(self.p as P, self.left.as_ptr(), n as c_ulong) };
            if r > 0 { self.left.drain(..r as usize * 2); } else if r == -11 || r == 0 { break; }
            else if unsafe { (a.mend)(self.p as P, r as c_int, 1) } < 0 { return self.close(); }
        }
        if self.last.is_some_and(|l| l.elapsed() > Duration::from_secs(5)) { self.close(); }
    }
    pub fn waits(&self) -> bool { self.p != 0 }
    pub fn close(&mut self) { if let Some(Some(a)) = &self.a { if self.p != 0 { unsafe { (a.close)(self.p as P); } } } self.p = 0; self.left = vec![]; }
}
