//! The claim of the device on macOS: a lock file in the temporary folder. A POSIX lock
//! belongs to the process and survives `exec`, so a process that replaces itself keeps it.
use crate::one::Claim;
use std::os::unix::fs::MetadataExt;
use std::sync::Mutex;

static HELD: Mutex<Vec<i32>> = Mutex::new(Vec::new());
fn last() -> i32 { std::io::Error::last_os_error().raw_os_error().unwrap_or(5) }
fn path() -> String { format!("/tmp/tinydroid-{}.lock", unsafe { libc::getuid() }) }
fn open() -> i32 {
    let p = std::ffi::CString::new(path()).unwrap_or_default();
    unsafe { libc::open(p.as_ptr(), libc::O_RDWR | libc::O_CREAT | libc::O_CLOEXEC, 0o600) }
}
fn lock(s: i32) -> i32 {
    if unsafe { libc::flock(s, libc::LOCK_EX | libc::LOCK_NB) == 0 } { 0 } else { last() }
}
fn same(s: i32) -> bool {
    let m = match std::fs::metadata(path()) { Ok(m) => m, Err(_) => return false };
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    unsafe { libc::fstat(s, &mut st) == 0 && st.st_dev as u64 == m.dev() && st.st_ino as u64 == m.ino() }
}
pub fn claim() -> Claim {
    let mut held = HELD.lock().unwrap();
    // `again` replaces this process and keeps the locked descriptor open; adopt it
    // instead of opening a second one, which would block on our own lock.
    if held.is_empty() {
        if let Some(s) = std::env::var("TINYDROID_LOCK_FD").ok().and_then(|v| v.parse::<i32>().ok()) {
            if unsafe { libc::fcntl(s, libc::F_GETFD) } >= 0 && same(s) && lock(s) == 0 {
                std::env::remove_var("TINYDROID_LOCK_FD");
                unsafe { libc::fcntl(s, libc::F_SETFD, libc::FD_CLOEXEC); }
                held.push(s);
                return Claim::Heir;
            }
        }
    }
    for s in held.iter() { if lock(*s) == libc::EAGAIN { return Claim::Taken; } }
    if held.is_empty() {
        let s = open();
        if s < 0 { return Claim::Unknown(format!("{}: {}", path(), std::io::Error::from_raw_os_error(last()))); }
        let e = lock(s);
        if e != 0 {
            super::sock::close(s);
            return if e == libc::EAGAIN { Claim::Taken } else { Claim::Unknown(format!("{}: {}", path(), std::io::Error::from_raw_os_error(e))) };
        }
        let pid = format!("{}", std::process::id());
        unsafe { libc::ftruncate(s, 0); libc::write(s, pid.as_ptr() as *const _, pid.len()); }
        held.push(s);
    }
    Claim::New
}
/// This process is about to replace itself, and keeps them.
pub fn keep() {
    for s in HELD.lock().unwrap().iter() {
        super::inherit(*s);
        std::env::set_var("TINYDROID_LOCK_FD", s.to_string());
    }
}
pub fn look() -> bool {
    let held = HELD.lock().unwrap();
    !held.is_empty() && held.iter().all(|s| lock(*s) != libc::EAGAIN)
}
pub fn whose() -> Option<i32> {
    let p = std::fs::read_to_string(path()).ok()?;
    let pid = p.trim().parse::<i32>().ok()?;
    (pid != std::process::id() as i32 && pid > 0).then_some(pid)
}
pub fn child() -> bool { true }
