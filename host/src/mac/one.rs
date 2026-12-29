//! The claim of the device (crate::one) on macOS: two locks, on /dev/null and /dev/zero. The system has one of these for all users, nobody else has a use for a lock on them, nothing is
//! ever written there, and the locks go when the process ends, however it ends. The first one (flock) belongs to the open file, and could be passed on to others. The second one (fcntl)
//! belongs to the process: nobody can pass it on, and a process that replaces itself with the next app (`again`) keeps it. But it goes when the process closes that node anywhere else, and then
//! the first one lasts until `look` has got it back. (macOS lets nobody have both kinds on one file.)
use super::sock;
use crate::one::Claim;
use std::ffi::CStr;
use std::sync::atomic::*;

/// The same for ever: a version that looks elsewhere would run beside this one
const FILE: &CStr = c"/dev/null";
const PROCESS: &CStr = c"/dev/zero";
/// They stay open for as long as this process is the device.
static HELD: [AtomicI32; 2] = [AtomicI32::new(-1), AtomicI32::new(-1)];
fn held(k: usize) -> i32 { HELD[k].load(Ordering::Relaxed) }
fn last() -> i32 { std::io::Error::last_os_error().raw_os_error().unwrap_or(5) }
fn which(m: std::io::Result<std::fs::Metadata>) -> Option<(u64, u64)> { use std::os::unix::fs::{FileTypeExt, MetadataExt}; m.ok().filter(|m| m.file_type().is_char_device()).map(|m| (m.dev(), m.rdev())) }
/// Is this open file that node?
fn is(s: i32, n: &CStr) -> bool { let here = which(std::fs::metadata(n.to_str().unwrap_or(""))); s >= 0 && here.is_some() && which(std::fs::metadata(format!("/dev/fd/{s}"))) == here }
fn whole() -> libc::flock { libc::flock { l_type: libc::F_WRLCK as _, l_whence: libc::SEEK_SET as _, l_start: 0, l_len: 0, l_pid: 0 } }
/// 0, or why not; EAGAIN: somebody else has it. Whoever has a lock already gets it again.
fn file(s: i32) -> i32 { if unsafe { libc::flock(s, libc::LOCK_EX | libc::LOCK_NB) } == 0 { 0 } else { last() } }
fn process(s: i32) -> i32 { if unsafe { libc::fcntl(s, libc::F_SETLK, &whole()) } == 0 { 0 } else { last() } }
fn open(n: &CStr) -> i32 { unsafe { libc::open(n.as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) } }
pub fn claim() -> Claim {
    let no = |n: &CStr, e: i32| if e == libc::EAGAIN || e == libc::EACCES { Claim::Taken } else { Claim::Unknown(format!("{}: {}", n.to_string_lossy(), std::io::Error::from_raw_os_error(e))) };
    // the one that nobody can pass on comes first. It stays open whatever happens: to close it would take the lock from this process, if it has it
    if !is(held(1), PROCESS) {
        let s = (3..256).find(|s| is(*s, PROCESS)).unwrap_or_else(|| open(PROCESS));
        if s < 0 { return no(PROCESS, last()); }
        sock::alone(s);
        HELD[1].store(s, Ordering::Relaxed);
    }
    match process(held(1)) { 0 => {} e => return no(PROCESS, e) }
    if is(held(0), FILE) && file(held(0)) == 0 { return Claim::New; }
    let s = open(FILE);
    let e = if s < 0 { last() } else { file(s) };
    if e == 0 { HELD[0].store(s, Ordering::Relaxed); return Claim::New; }
    if s >= 0 { sock::close(s); }
    // somebody has it: this process itself, if it has replaced itself. Then the lock comes with one of the files that were open all the time
    if e == libc::EAGAIN { if let Some(s) = (3..256).find(|s| is(*s, FILE) && file(*s) == 0) { sock::alone(s); HELD[0].store(s, Ordering::Relaxed); return Claim::Heir; } }
    unsafe { let mut l = whole(); l.l_type = libc::F_UNLCK as _; libc::fcntl(held(1), libc::F_SETLK, &l); }
    no(FILE, e)
}
/// This process is about to replace itself, and keeps them.
pub fn keep() { for (k, n) in [FILE, PROCESS].iter().enumerate() { if is(held(k), n) { super::inherit(held(k)); } } }
/// Is it still there, or here again? It can go away by mistake once, not twice.
pub fn look() -> bool {
    static LOST: AtomicBool = AtomicBool::new(false);
    is(held(0), FILE) && file(held(0)) == 0 && is(held(1), PROCESS) && process(held(1)) == 0 || !LOST.swap(true, Ordering::Relaxed) && matches!(claim(), Claim::New | Claim::Heir)
}
/// The process that has it. (Not for the device itself: it would lose a lock by closing the node)
pub fn whose() -> Option<i32> {
    let (s, mut l) = (open(PROCESS), whole());
    if s < 0 { return None; }
    let r = unsafe { libc::fcntl(s, libc::F_GETLK, &mut l) };
    sock::close(s);
    (r == 0 && l.l_type != libc::F_UNLCK as i16 && l.l_pid > 0).then_some(l.l_pid)
}
/// Has the device started this process, with this same program? Or has a program of an app that it has started: those may start others, too, and all of them up to the device are this
/// same program.
pub fn child() -> bool {
    let path = |p: i32| { let mut b = [0u8; 4096]; let n = unsafe { libc::proc_pidpath(p, b.as_mut_ptr() as *mut _, 4096) }; (n > 0).then(|| b[..n as usize].to_vec()) };
    let parent = |p: i32| { let mut i: libc::proc_bsdinfo = unsafe { std::mem::zeroed() }; let n = std::mem::size_of_val(&i) as i32; (unsafe { libc::proc_pidinfo(p, libc::PROC_PIDTBSDINFO, 0, &mut i as *mut _ as *mut _, n) } == n).then_some(i.pbi_ppid as i32) };
    let Some(me) = path(std::process::id() as i32) else { return false };
    let up: Vec<i32> = std::iter::successors(Some(std::os::unix::process::parent_id() as i32), |p| parent(*p)).take_while(|p| *p > 1 && path(*p).as_ref() == Some(&me)).collect();
    !up.is_empty() && whose().is_some_and(|p| up.contains(&p))
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Two open files on the node: only one of them gets the lock, and the other one gets it afterwards.
    #[test]
    fn one_at_a_time() {
        let (a, b) = (open(FILE), open(FILE));
        // (a device may run on this computer while the tests do)
        if file(a) != 0 { return; }
        assert_eq!((file(b), file(a), is(a, FILE), is(a, PROCESS)), (libc::EAGAIN, 0, true, false));
        sock::close(a);
        assert_eq!(file(b), 0);
        sock::close(b);
    }
}
