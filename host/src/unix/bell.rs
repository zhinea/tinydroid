//! The bell on Linux: one descriptor that tells when something has happened to any socket of the apps.
use super::sock::{door, Sock};
static BELL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static DOOR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
pub fn bell() -> i32 { BELL.load(std::sync::atomic::Ordering::Relaxed) }
pub fn hang() {
    BELL.store(unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) }, std::sync::atomic::Ordering::Relaxed); let d = unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) }; DOOR.store(d, std::sync::atomic::Ordering::Relaxed); if d >= 0 { watch(d); }
}
pub fn watch(s: Sock) {
    door();
    let mut e = libc::epoll_event { events: (libc::EPOLLIN | libc::EPOLLOUT | libc::EPOLLRDHUP | libc::EPOLLET) as u32, u64: 0 };
    unsafe { libc::epoll_ctl(bell(), libc::EPOLL_CTL_ADD, s, &mut e); }
}
/// Is there anything that could ring?
pub fn belled() -> bool { bell() >= 0 }
/// Has it rung since somebody asked last?
pub fn rang() -> bool {
    if bell() < 0 { return false; }
    let mut e = [libc::epoll_event { events: 0, u64: 0 }; 64];
    let mut any = false;
    loop { let n = unsafe { libc::epoll_wait(bell(), e.as_mut_ptr(), 64, 0) }; any |= n > 0; if n < 64 { return any; } }
}
/// From another thread
pub fn ring() { Alarm(DOOR.load(std::sync::atomic::Ordering::Relaxed)).ring(); }
/// One descriptor that can be read from as soon as somebody has rung
pub struct Alarm(pub i32);
impl Alarm {
    pub fn new() -> Alarm { Alarm(unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) }) }
    pub fn ring(&self) { let v = 1u64; unsafe { libc::write(self.0, &v as *const _ as *const _, 8); } }
    pub fn calm(&self) { let mut v = 0u64; unsafe { libc::read(self.0, &mut v as *mut _ as *mut _, 8); } }
}
/// A socket for which nobody waits, and which ends with this process
pub fn socket(kind: i32) -> i32 { unsafe { libc::socket(libc::AF_INET, kind | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC, 0) } }
/// No signal if the other side is gone
pub const QUIET: i32 = libc::MSG_NOSIGNAL;
pub fn sleep(p: &mut [libc::pollfd], ns: u64) { let t = libc::timespec { tv_sec: (ns / 1_000_000_000) as _, tv_nsec: (ns % 1_000_000_000) as _ }; unsafe { libc::ppoll(p.as_mut_ptr(), p.len() as _, &t, std::ptr::null()); } }
