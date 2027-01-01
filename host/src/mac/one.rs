//! Two adjacent bytes of a devfs node shared by all users. Nothing is read or written.
//! The open file description keeps the first lock across exec and unrelated closes. The second
//! belongs to the process, so another process with a copy of the descriptor cannot be our heir.
use crate::one::Claim;
use std::io;
use std::os::fd::{AsRawFd, IntoRawFd};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::sync::Mutex;

const NODE: &str = "/dev/zero";
const FILE: i64 = 0x5449_4e59_4452_4f49;
const PID: i64 = FILE + 1;
static HELD: Mutex<Option<i32>> = Mutex::new(None);

fn common(fd: i32) -> bool {
    let mut st: libc::stat = unsafe { std::mem::zeroed() };
    let mut fs: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstat(fd, &mut st) } != 0 || st.st_mode & libc::S_IFMT != libc::S_IFCHR || st.st_rdev != libc::makedev(3, 3) || st.st_uid != 0 { return false; }
    if unsafe { libc::fstatfs(fd, &mut fs) } != 0 || !fs.f_fstypename.starts_with(&b"devfs\0".map(|b| b as i8)) || !fs.f_mntonname.starts_with(&b"/dev\0".map(|b| b as i8)) { return false; }
    std::fs::symlink_metadata(NODE).is_ok_and(|m| (m.dev(), m.ino()) == (st.st_dev as _, st.st_ino))
}
fn open() -> io::Result<std::fs::File> {
    let f = std::fs::OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOFOLLOW).open(NODE)?;
    if !common(f.as_raw_fd()) { return Err(io::Error::other("not the system devfs node")); }
    Ok(f)
}
fn record(fd: i32, op: i32, byte: i64) -> io::Result<libc::flock> {
    let mut l = libc::flock { l_start: byte, l_len: 1, l_pid: 0, l_type: libc::F_WRLCK as _, l_whence: libc::SEEK_SET as _ };
    if unsafe { libc::fcntl(fd, op, &raw mut l) } < 0 { Err(io::Error::last_os_error()) } else { Ok(l) }
}
fn owner(fd: i32) -> Option<i32> {
    let l = record(fd, libc::F_OFD_GETLK, PID).ok()?;
    (l.l_type == libc::F_WRLCK as i16 && l.l_pid > 0).then_some(l.l_pid)
}
/// F_GETLK sees the file lock as anonymous. F_OFD_GETLK ignores it only on this same open file.
fn mine(fd: i32) -> bool {
    common(fd) && record(fd, libc::F_GETLK, FILE).is_ok_and(|l| l.l_type == libc::F_WRLCK as i16 && l.l_pid == -1)
        && record(fd, libc::F_OFD_GETLK, FILE).is_ok_and(|l| l.l_type == libc::F_UNLCK as i16)
}
fn inherit(fd: i32, yes: bool) -> io::Result<()> {
    if unsafe { libc::fcntl(fd, libc::F_SETFD, if yes { 0 } else { libc::FD_CLOEXEC }) } < 0 { Err(io::Error::last_os_error()) } else { Ok(()) }
}
fn acquire(held: &mut Option<i32>) -> io::Result<Claim> {
    for entry in std::fs::read_dir("/dev/fd")? {
        let Ok(fd) = entry?.file_name().to_string_lossy().parse::<i32>() else { continue };
        if mine(fd) && owner(fd) == Some(std::process::id() as i32) {
            inherit(fd, false)?;
            *held = Some(fd);
            return Ok(Claim::Heir);
        }
    }
    let f = open()?;
    let fd = f.as_raw_fd();
    for (op, byte) in [(libc::F_OFD_SETLK, FILE), (libc::F_SETLK, PID)] {
        if let Err(e) = record(fd, op, byte) {
            return if matches!(e.raw_os_error(), Some(libc::EAGAIN | libc::EACCES)) { Ok(Claim::Taken) } else { Err(e) };
        }
    }
    if !mine(fd) || owner(fd) != Some(std::process::id() as i32) { return Err(io::Error::other("cannot verify both locks")); }
    *held = Some(f.into_raw_fd());
    Ok(Claim::New)
}
pub fn claim() -> Claim {
    acquire(&mut HELD.lock().unwrap()).unwrap_or_else(|e| Claim::Unknown(format!("{NODE}: {e}")))
}
/// Closing any other descriptor for this node drops the process lock. Only the file lock's holder can renew it.
fn check(fd: i32) -> bool {
    mine(fd) && record(fd, libc::F_SETLK, PID).is_ok() && owner(fd) == Some(std::process::id() as i32)
}
pub fn look() -> bool { HELD.lock().unwrap().is_some_and(check) }
/// Called just before replacing this process. A failed exec must end the process.
pub fn keep() -> io::Result<()> {
    let fd = HELD.lock().unwrap().filter(|&s| check(s)).ok_or_else(|| io::Error::other("lost claim"))?;
    inherit(fd, true)
}
pub fn whose() -> Option<i32> {
    let held = HELD.lock().unwrap();
    if let Some(fd) = *held { return owner(fd); }
    let f = open().ok()?;
    let l = record(f.as_raw_fd(), libc::F_GETLK, FILE).ok()?;
    if l.l_type != libc::F_WRLCK as i16 || l.l_pid != -1 { return None; }
    owner(f.as_raw_fd())
}
/// App programs and their parents all run the same executable, up to the process that holds the claim.
pub fn child() -> bool {
    fn file(pid: i32) -> Option<(u64, u64)> {
        use std::os::unix::ffi::OsStrExt;
        let mut buf = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        let n = unsafe { libc::proc_pidpath(pid, buf.as_mut_ptr().cast(), buf.len() as _) };
        if n <= 0 { return None; }
        let m = std::fs::metadata(std::ffi::OsStr::from_bytes(buf.get(..n as usize)?)).ok()?;
        Some((m.dev(), m.ino()))
    }
    let (Some(me), Some(holder)) = (file(std::process::id() as i32), whose()) else { return false };
    let mut pid = unsafe { libc::getppid() };
    while pid > 1 && file(pid) == Some(me) {
        if pid == holder { return true; }
        let mut info: libc::proc_bsdinfo = unsafe { std::mem::zeroed() };
        let n = std::mem::size_of_val(&info) as i32;
        if unsafe { libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut info).cast(), n) } != n { return false; }
        pid = info.pbi_ppid as i32;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn descriptor() {
        assert!(!common(-1) && !common(std::fs::File::open("/dev/null").unwrap().as_raw_fd()));
        assert!(matches!(claim(), Claim::New));
        let fd = HELD.lock().unwrap().unwrap();
        let private = || unsafe { libc::fcntl(fd, libc::F_GETFD) } == libc::FD_CLOEXEC;
        assert!(private());
        keep().unwrap();
        assert!(!private());
        assert!(matches!(claim(), Claim::Heir));
        assert!(private());
        // An unrelated descriptor for the right node must not be mistaken for the locked one.
        let other = open().unwrap();
        assert!(!mine(other.as_raw_fd()));
        assert_eq!(unsafe { libc::close(fd) }, 0);
        assert!(!look() && keep().is_err());
        *HELD.lock().unwrap() = None;
    }
}
