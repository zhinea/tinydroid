//! The bell on macOS: one descriptor that tells when something has happened to any socket of the apps (unix/bell.rs).
use super::sock::{door, Sock};
use std::sync::atomic::*;
static BELL: AtomicI32 = AtomicI32::new(-1);
pub fn bell() -> i32 { BELL.load(Ordering::Relaxed) }
fn event(q: i32, id: usize, filter: i16, flags: u16, fflags: u32) { let e = libc::kevent { ident: id, filter, flags, fflags, data: 0, udata: std::ptr::null_mut() }; unsafe { libc::kevent(q, &e, 1, std::ptr::null_mut(), 0, std::ptr::null()); } }
pub fn hang() { BELL.store(Alarm::new().0, Ordering::Relaxed); }
pub fn watch(s: Sock) {
    door();
    for f in [libc::EVFILT_READ, libc::EVFILT_WRITE] { event(bell(), s as usize, f, libc::EV_ADD | libc::EV_CLEAR, 0); }
}
/// Is there anything that could ring?
pub fn belled() -> bool { bell() >= 0 }
/// Has it rung since somebody asked last?
pub fn rang() -> bool { bell() >= 0 && Alarm(bell()).calm() }
/// From another thread
pub fn ring() { Alarm(bell()).ring(); }
/// One descriptor that can be read from as soon as somebody has rung
pub struct Alarm(pub i32);
impl Alarm {
    pub fn new() -> Alarm { let q = unsafe { libc::kqueue() }; unsafe { libc::fcntl(q, libc::F_SETFD, libc::FD_CLOEXEC); } event(q, 0, libc::EVFILT_USER, libc::EV_ADD | libc::EV_CLEAR, 0); Alarm(q) }
    pub fn ring(&self) { event(self.0, 0, libc::EVFILT_USER, 0, libc::NOTE_TRIGGER); }
    /// Everything that has happened is known now. Was there anything?
    pub fn calm(&self) -> bool {
        let now = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        let mut any = false;
        loop { let mut e: [libc::kevent; 64] = unsafe { std::mem::zeroed() }; let n = unsafe { libc::kevent(self.0, std::ptr::null(), 0, e.as_mut_ptr(), 64, &now) }; any |= n > 0; if n < 64 { return any; } }
    }
}
/// A socket for which nobody waits, and which ends with this process. No signal if the other side is gone
pub fn socket(kind: i32) -> i32 {
    unsafe {
        let s = libc::socket(libc::AF_INET, kind, 0);
        if s >= 0 { let on = 1i32; libc::fcntl(s, libc::F_SETFL, libc::O_NONBLOCK); libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC); libc::setsockopt(s, libc::SOL_SOCKET, libc::SO_NOSIGPIPE, &on as *const _ as *const _, 4); }
        s
    }
}
pub const QUIET: i32 = 0;
/// (poll knows only milliseconds, and select knows no numbers above 1023: a queue for this one time would cost more than waking up a little early and looking again)
pub fn sleep(p: &mut [libc::pollfd], ns: u64) {
    let ms = ns / 1_000_000;
    if ms == 0 && ns > 0 {
        if unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, 0) } != 0 { return; }
        std::thread::sleep(std::time::Duration::from_nanos(ns));
        unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, 0); }
        return;
    }
    unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, ms.min(i32::MAX as u64) as i32); }
}
