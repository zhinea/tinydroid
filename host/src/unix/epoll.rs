//! Edge-triggered notifications for Linux sockets and interpreter threads.
use super::Sock;

// ---- the bell: one descriptor that tells when something has happened to any socket of the apps ----
static BELL: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
static DOOR: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
fn bell() -> i32 { BELL.load(std::sync::atomic::Ordering::Relaxed) }
fn hang() {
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
/// Now there is a bell, whether there are sockets or not.
pub fn door() { if bell() < 0 { hang(); } }
/// Ring it: something is there that nobody would notice otherwise. From any thread, once there is a door
pub fn stir() { ring(); }
/// From another thread
fn ring() { let v = 1u64; unsafe { libc::write(DOOR.load(std::sync::atomic::Ordering::Relaxed), &v as *const _ as *const _, 8); } }
/// Sleep so long, or until the bell rings.
pub fn rest(ns: u64) { if bell() < 0 && HANDS.load(std::sync::atomic::Ordering::Relaxed) < 0 { std::thread::sleep(std::time::Duration::from_nanos(ns)); } else { wait(&[], ns); } }
/// The bell of the other hands (tinydroid_core::hands), if there are any: it has nothing to do with sockets
static HANDS: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
pub fn crowd() {
    if HANDS.load(std::sync::atomic::Ordering::Relaxed) >= 0 { return; }
    HANDS.store(unsafe { libc::eventfd(0, libc::EFD_NONBLOCK | libc::EFD_CLOEXEC) }, std::sync::atomic::Ordering::Relaxed);
    tinydroid_core::hands::bell(|| { let v = 1u64; unsafe { libc::write(HANDS.load(std::sync::atomic::Ordering::Relaxed), &v as *const _ as *const _, 8); } });
}
/// Sleep until there is something on one of these, the bell rings or `ns` are over; true: writing matters, too.
pub fn wait(l: &[(Sock, bool)], ns: u64) {
    let mut p: Vec<_> = l.iter().map(|(s, w)| libc::pollfd { fd: *s, events: libc::POLLIN | if *w { libc::POLLOUT } else { 0 }, revents: 0 }).collect();
    if bell() >= 0 { p.push(libc::pollfd { fd: bell(), events: libc::POLLIN, revents: 0 }); }
    let h = HANDS.load(std::sync::atomic::Ordering::Relaxed);
    if h >= 0 { p.push(libc::pollfd { fd: h, events: libc::POLLIN, revents: 0 }); }
    let t = libc::timespec { tv_sec: (ns / 1_000_000_000) as _, tv_nsec: (ns % 1_000_000_000) as _ };
    tinydroid_core::hands::sleep(|| unsafe {
        libc::ppoll(p.as_mut_ptr(), p.len() as _, &t, std::ptr::null());
        if h >= 0 && p.last().is_some_and(|x| x.revents != 0) { let mut v = 0u64; libc::read(h, &mut v as *mut _ as *mut _, 8); }
    });
}
