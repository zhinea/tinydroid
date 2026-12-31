//! The few calls that Linux has under other names, and what is another number there (unix/sys.rs).
use std::ffi::c_int;

/// Files are mapped from a multiple of this on.
pub const GRAIN: u64 = 16384;
/// The number of an error as Linux has it: up to 34 nearly all are the same.
pub fn linux(e: i32) -> i32 {
    // from 35 on, one after the other
    const L: [u8; 58] = [11, 115, 114, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106, 107, 108, 109, 110, 111, 40, 36, 112, 113, 39, 11, 87, 122, 116, 66, 5, 5, 5, 5, 5, 37, 38, 5, 13, 13, 5, 5, 75, 8, 8, 8, 8, 125, 43, 42, 84];
    match e { 11 => 35, 35..=92 => L[e as usize - 35] as i32, 93 => 61, 94 => 74, 96 => 61, 102 => 95, 0..=34 => e, _ => 5 }
}
fn end(f: i32) { unsafe { libc::fcntl(f, libc::F_SETFD, libc::FD_CLOEXEC); } }
/// `to` is another handle on what `f` is a handle on, from now on.
pub fn instead(f: i32, to: i32) { unsafe { libc::dup2(f, to); } end(to); }
/// Both ends end with this process.
pub fn pipe(f: &mut [i32; 2]) -> bool { let ok = unsafe { libc::pipe(f.as_mut_ptr()) == 0 }; if ok { end(f[0]); end(f[1]); } ok }
/// Wait until what was written is on the disk.
pub fn flush(f: i32) { unsafe { if libc::fcntl(f, libc::F_BARRIERFSYNC) != 0 { libc::fsync(f); } } }
/// The disk is told to begin; nobody waits for it. (macOS does that by itself)
pub fn begin(_f: i32) {}
/// What is in a directory
pub fn names(p: &str) -> Result<Vec<String>, i32> { let e = |x: std::io::Error| linux(x.raw_os_error().unwrap_or(5)); std::fs::read_dir(p).map_err(e)?.map(|x| x.map(|x| x.file_name().to_string_lossy().into_owned()).map_err(e)).collect() }

#[repr(C)]
#[derive(Default)]
struct Usage { id: [u8; 16], user: u64, system: u64, idle: u64, wakes: u64, pageins: u64, wired: u64, resident: u64, footprint: u64, start: u64, end: u64, child: [u64; 6], read: u64, written: u64, more: [u64; 32] }
extern "C" { fn proc_pid_rusage(pid: c_int, flavor: c_int, u: *mut Usage) -> c_int; fn proc_listchildpids(pid: c_int, b: *mut c_int, n: c_int) -> c_int; }
fn usage(pid: u32) -> Usage { let mut u = Usage::default(); unsafe { proc_pid_rusage(pid as c_int, 2, &mut u); } u }
/// In KiB: what is in memory, and what of it this process has for itself, as the Activity Monitor says it
pub fn memory(pid: u32) -> (u64, u64) { let u = usage(pid); (u.resident >> 10, u.footprint >> 10) }
/// Bytes that went to a disk because of this process
pub fn written() -> u64 { usage(std::process::id()).written }
/// Memory of this process and its children that nobody else uses, in KiB
pub fn kb(pid: u32) -> u64 {
    let mut l = [0; 512];
    let n = unsafe { proc_listchildpids(pid as c_int, l.as_mut_ptr(), std::mem::size_of_val(&l) as c_int) };
    memory(pid).1 + l[..n.clamp(0, 512) as usize].iter().filter(|p| **p > 0).map(|p| kb(*p as u32)).sum::<u64>()
}

#[cfg(test)]
mod tests {
    /// The errors that apps ask for by number
    #[test]
    fn errors() {
        for (a, b) in [(libc::EAGAIN, 11), (libc::EINPROGRESS, 115), (libc::EALREADY, 114), (libc::ENOTSOCK, 88), (libc::EOPNOTSUPP, 95), (libc::EADDRINUSE, 98), (libc::EADDRNOTAVAIL, 99), (libc::ENETUNREACH, 101), (libc::ECONNRESET, 104), (libc::EISCONN, 106), (libc::ENOTCONN, 107),
            (libc::ETIMEDOUT, 110), (libc::ECONNREFUSED, 111), (libc::ELOOP, 40), (libc::ENAMETOOLONG, 36), (libc::EHOSTUNREACH, 113), (libc::ENOTEMPTY, 39), (libc::ENOLCK, 37), (libc::ENOSYS, 38), (libc::EOVERFLOW, 75), (libc::ECANCELED, 125), (libc::EILSEQ, 84), (libc::EDEADLK, 35),
            (libc::ENOENT, 2), (libc::EXDEV, 18), (libc::ENOSPC, 28), (libc::EPIPE, 32), (libc::EDQUOT, 122), (libc::ESTALE, 116)] { assert_eq!(super::linux(a), b, "{a}"); }
    }
    /// This process has memory, and its own counts as well when somebody asks for all of a family.
    #[test]
    fn memory() { let me = std::process::id(); let (r, own) = super::memory(me); assert!(r > 1000 && own > 500, "{r} {own}"); assert!(super::kb(me) >= own / 2); }
}
