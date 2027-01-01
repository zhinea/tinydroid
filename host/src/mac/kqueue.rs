//! EV_CLEAR gives the guest an edge, not an endless stream of notifications for a writable socket.
use super::Sock;
use std::sync::OnceLock;
use std::ptr::{null, null_mut};
static QUEUE: OnceLock<Sock> = OnceLock::new();
fn event(s: Sock, filter: i16) -> libc::kevent {
    libc::kevent { ident: s as _, filter, flags: libc::EV_ADD | libc::EV_CLEAR, fflags: 0, data: 0, udata: null_mut() }
}
fn change(q: Sock, events: &[libc::kevent]) -> bool {
    unsafe { libc::kevent(q, events.as_ptr(), events.len() as _, null_mut(), 0, null()) == 0 }
}
fn queue() -> Sock {
    *QUEUE.get_or_init(|| unsafe {
        let q = libc::kqueue();
        if q >= 0 && (libc::fcntl(q, libc::F_SETFD, libc::FD_CLOEXEC) < 0 || !change(q, &[event(0, libc::EVFILT_USER)])) {
            libc::close(q);
            return -1;
        }
        q
    })
}
pub fn door() { queue(); }
pub fn belled() -> bool { QUEUE.get().is_some_and(|q| *q >= 0) }
pub(super) fn watch(s: Sock) -> Result<(), i32> {
    if change(queue(), &[event(s, libc::EVFILT_READ), event(s, libc::EVFILT_WRITE)]) { Ok(()) } else { Err(super::last()) }
}
// A browser pipe has only one direction. Registering the other one fails on Darwin.
pub fn pipe(s: Sock, write: bool) -> bool {
    change(queue(), &[event(s, if write { libc::EVFILT_WRITE } else { libc::EVFILT_READ })])
}
pub fn stir() {
    let mut e = event(0, libc::EVFILT_USER);
    e.flags = 0;
    e.fflags = libc::NOTE_TRIGGER;
    change(queue(), &[e]);
}
pub fn crowd() { door(); tinydroid_core::hands::bell(stir); }
pub fn rang() -> bool {
    if !belled() { return false; }
    let mut events = [event(0, 0); 64];
    let t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    let mut any = false;
    loop {
        let n = unsafe { libc::kevent(queue(), null(), 0, events.as_mut_ptr(), events.len() as _, &t) };
        if n <= 0 { break; }
        any = true;
        if (n as usize) < events.len() { break; }
    }
    any
}
pub fn rest(ns: u64) { wait(&[], ns); }
/// Leave the queue readable until rang() consumes the notifications. The other descriptors belong to the front end.
pub fn wait(l: &[(Sock, bool)], ns: u64) {
    let mut p: Vec<_> = l.iter().map(|&(fd, w)| libc::pollfd { fd, events: libc::POLLIN | if w { libc::POLLOUT } else { 0 }, revents: 0 }).collect();
    if belled() { p.push(libc::pollfd { fd: queue(), events: libc::POLLIN, revents: 0 }); }
    let ms = ns.div_ceil(1_000_000).min(i32::MAX as u64) as i32;
    tinydroid_core::hands::sleep(|| unsafe { libc::poll(p.as_mut_ptr(), p.len() as _, ms); });
}
