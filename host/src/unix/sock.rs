//! Unix sockets. Nothing blocks; errors are Linux error numbers.
#[cfg_attr(target_os = "linux", path = "epoll.rs")]
#[cfg_attr(target_os = "macos", path = "../mac/kqueue.rs")]
mod events;
pub use events::*;
use std::os::fd::RawFd;
pub type Sock = RawFd;
type Addr = ([u8; 4], u16);
fn last() -> i32 { super::errno(std::io::Error::last_os_error().raw_os_error().unwrap_or(5)) }
fn sys(r: isize) -> Result<usize, i32> { if r < 0 { Err(last()) } else { Ok(r as usize) } }
fn addr(a: Addr) -> libc::sockaddr_in { let mut s: libc::sockaddr_in = unsafe { std::mem::zeroed() }; #[cfg(target_os = "macos")] { s.sin_len = std::mem::size_of_val(&s) as u8; } s.sin_family = libc::AF_INET as _; s.sin_port = a.1.to_be(); s.sin_addr.s_addr = u32::from_ne_bytes(a.0); s }
fn back(a: &libc::sockaddr_in) -> Addr { (a.sin_addr.s_addr.to_ne_bytes(), u16::from_be(a.sin_port)) }
pub fn open(udp: bool) -> Result<Sock, i32> {
    #[cfg(target_os = "linux")]
    let s = sys(unsafe { libc::socket(libc::AF_INET, if udp { libc::SOCK_DGRAM } else { libc::SOCK_STREAM } | libc::SOCK_NONBLOCK | libc::SOCK_CLOEXEC, 0) } as isize)? as Sock;
    #[cfg(target_os = "macos")]
    let s = unsafe {
        let s = sys(libc::socket(libc::AF_INET, if udp { libc::SOCK_DGRAM } else { libc::SOCK_STREAM }, 0) as isize)? as Sock;
        if libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC) < 0 || libc::fcntl(s, libc::F_SETFL, libc::O_NONBLOCK) < 0 {
            let e = last(); close(s); return Err(e);
        }
        s
    };
    // whoever asks something in two pieces would wait for the answer to the first one before the second goes out
    if !udp { let on = 1i32; unsafe { libc::setsockopt(s, libc::IPPROTO_TCP, libc::TCP_NODELAY, &on as *const _ as *const _, 4); } }
    // Java's datagrams may always go to everybody in the network: that is how apps look for a server
    if udp { let on = 1i32; unsafe { libc::setsockopt(s, libc::SOL_SOCKET, libc::SO_BROADCAST, &on as *const _ as *const _, 4); } }
    #[cfg(target_os = "linux")]
    watch(s);
    #[cfg(target_os = "macos")]
    if let Err(e) = watch(s) { close(s); return Err(e); }
    Ok(s)
}
pub fn connect(s: Sock, to: Addr) -> Result<(), i32> { let a = addr(to); sys(unsafe { libc::connect(s, &a as *const _ as *const _, std::mem::size_of_val(&a) as u32) } as isize).map(|_| ()) }
/// Datagrams may come from anybody again.
pub fn part(s: Sock) -> Result<(), i32> { let mut a = addr(([0; 4], 0)); a.sin_family = libc::AF_UNSPEC as _; sys(unsafe { libc::connect(s, &a as *const _ as *const _, std::mem::size_of_val(&a) as u32) } as isize).map(|_| ()) }
pub fn send(s: Sock, b: &[u8]) -> Result<usize, i32> { sys(unsafe { libc::send(s, b.as_ptr() as *const _, b.len(), libc::MSG_NOSIGNAL) }) }
pub fn send_to(s: Sock, b: &[u8], to: Addr) -> Result<usize, i32> { let a = addr(to); sys(unsafe { libc::sendto(s, b.as_ptr() as *const _, b.len(), libc::MSG_NOSIGNAL, &a as *const _ as *const _, std::mem::size_of_val(&a) as u32) }) }
pub fn recv(s: Sock, b: &mut [u8], peek: bool) -> Result<(usize, Addr), i32> {
    let mut a = addr(([0; 4], 0));
    let mut l = std::mem::size_of_val(&a) as u32;
    let n = sys(unsafe { libc::recvfrom(s, b.as_mut_ptr() as *mut _, b.len(), if peek { libc::MSG_PEEK } else { 0 }, &mut a as *mut _ as *mut _, &mut l) })?;
    Ok((n, back(&a)))
}
/// What poll says about reading and writing
/// (0x2000 is POLLRDHUP: the other side has finished)
pub fn ready(s: Sock) -> u16 { let mut p = libc::pollfd { fd: s, events: libc::POLLIN | libc::POLLOUT | if cfg!(target_os = "linux") { 0x2000 } else { 0 }, revents: 0 }; unsafe { libc::poll(&mut p, 1, 0); } p.revents as u16 }
/// How much there is to read; of datagrams the first one
pub fn avail(s: Sock) -> usize { let mut n = 0i32; unsafe { libc::ioctl(s, libc::FIONREAD, &mut n); } n.max(0) as usize }
/// Does somebody want to connect?
pub fn knock(s: Sock) -> bool { ready(s) & 1 != 0 }
/// How a connection that was started ended: an error number, 0 if it is there, None while it is on its way.
pub fn connected(s: Sock) -> Option<i32> {
    let mut p = libc::pollfd { fd: s, events: libc::POLLOUT, revents: 0 };
    if unsafe { libc::poll(&mut p, 1, 0) } <= 0 { return None; }
    let (mut e, mut l) = (0i32, 4u32);
    if unsafe { libc::getsockopt(s, libc::SOL_SOCKET, libc::SO_ERROR, &mut e as *mut _ as *mut _, &mut l) } < 0 { return Some(last()); }
    Some(super::errno(e))
}
pub fn name(s: Sock) -> Addr { let mut a = addr(([0; 4], 0)); let mut l = std::mem::size_of_val(&a) as u32; unsafe { libc::getsockname(s, &mut a as *mut _ as *mut _, &mut l); } back(&a) }
pub fn shut(s: Sock, how: i32) { unsafe { libc::shutdown(s, how); } }
pub fn close(s: Sock) { unsafe { libc::close(s); } }
/// This socket ends with this process. One that came from the process before would go on to the next one, and nobody there would know of it.
pub fn alone(s: Sock) { unsafe { libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC); } }
/// Look a name up without waiting: `done` gets the addresses on another thread.
pub fn lookup(h: &str, done: impl FnOnce(Vec<Vec<u8>>) + Send + 'static) {
    #[cfg(target_os = "macos")]
    door();
    let h = h.to_string();
    #[cfg(target_os = "linux")]
    let a = crate::cold::blind();
    std::thread::spawn(move || {
        let r = resolve(&h);
        #[cfg(target_os = "linux")]
        drop(a);
        done(r);
        stir();
    });
}
/// Hand out answers that have come in; here the other thread does that.
pub fn answers() {}
/// The servers that this computer asks for names
pub fn resolvers() -> Vec<[u8; 4]> {
    let s = std::fs::read_to_string("/etc/resolv.conf").unwrap_or_default();
    s.lines().filter_map(|l| l.trim().strip_prefix("nameserver")).filter_map(|a| a.trim().parse::<std::net::Ipv4Addr>().ok()).map(|a| a.octets()).take(3).collect()
}
/// The addresses of a name, or the name of an address
pub fn resolve(h: &str) -> Vec<Vec<u8>> {
    use std::net::ToSocketAddrs;
    if let Some(ip) = crate::net::back(h) {
        let (a, mut b) = (addr((ip, 0)), [0u8; 256]);
        if unsafe { libc::getnameinfo(&a as *const _ as *const _, std::mem::size_of_val(&a) as u32, b.as_mut_ptr() as *mut _, 256, std::ptr::null_mut(), 0, libc::NI_NAMEREQD) } != 0 { return vec![]; }
        return b.split(|c| *c == 0).take(1).map(|n| n.to_vec()).collect();
    }
    (h, 0).to_socket_addrs().map_or(vec![], |i| i.filter_map(|a| if let std::net::IpAddr::V4(i) = a.ip() { Some(i.octets().to_vec()) } else { None }).collect())
}
