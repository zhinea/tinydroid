//! What the host needs from macOS. A part of it is what it needs from Linux.
pub mod bell;
#[path = "../unix/both.rs"]
mod both;
#[path = "../unix/browser.rs"]
pub mod browser;
pub mod code;
#[cfg(browser_video)]
pub mod encode;
#[path = "../unix/fs.rs"]
pub mod fs;
#[path = "../unix/gl.rs"]
pub mod gl;
pub mod link;
pub mod mem;
pub mod one;
pub mod page;
pub mod real;
#[path = "../unix/sock.rs"]
pub mod sock;
pub mod screen;
pub mod sys;
mod ui;
pub use both::*;
use std::os::fd::AsRawFd;

/// Apps have hundreds of files open, and macOS lets a program have 256 unless it asks for more.
pub fn init() { unsafe { let mut l: libc::rlimit = std::mem::zeroed(); if libc::getrlimit(libc::RLIMIT_NOFILE, &mut l) == 0 && l.rlim_cur < 32768 { for n in [32768, 10240] { l.rlim_cur = l.rlim_max.min(n); if libc::setrlimit(libc::RLIMIT_NOFILE, &l) == 0 { break; } } } } }
/// (macOS maps a file page by page by itself)
pub fn exact(_a: usize, _n: usize) {}
/// (pages of files do not count as ours here)
pub fn forget(_d: &[u8]) {}
/// Memory for translated code, for the whole program: 8 MiB are enough for everything that apps run often, only games get all of it.
pub fn translate() -> Result<(), &'static str> { page::catch(); code::provide(64 << 20, std::env::var("TINYDROID_JIT").map_or(false, |v| v == "less"), page::guest().0)?; Ok(()) }
/// The same for code made from Java. Address space: how much of it may be used is up to the core.
pub fn java_code() -> Result<tinydroid_core::dj::Space, &'static str> { page::catch(); code::java(64 << 20, 16 << 20) }
/// What the system says about the memory, for the log: nothing that is not known here
pub fn parts() -> String { String::new() }
/// KiB in memory, and what of it is pages of files
pub fn resident() -> (u64, u64) { let (r, own) = sys::memory(std::process::id()); (r, r.saturating_sub(own)) }
/// What the process has for itself, and pages of files; in KiB
pub fn shown() -> (u64, u64) { let (r, own) = sys::memory(std::process::id()); (own, r.saturating_sub(own)) }
/// What this computer is, for the statistics: its system, bytes of memory, how many threads its processors have, and whether they are ARM
pub fn kind() -> (String, u64, usize, bool) {
    let ask = |n: &std::ffi::CStr, b: &mut [u8]| { let mut l = b.len(); unsafe { libc::sysctlbyname(n.as_ptr(), b.as_mut_ptr() as *mut _, &mut l, std::ptr::null_mut(), 0) == 0 } };
    let (mut v, mut m) = ([0u8; 32], [0u8; 8]);
    ask(c"kern.osproductversion", &mut v);
    ask(c"hw.memsize", &mut m);
    let v = v.split(|c| *c == 0).next().unwrap_or(&[]);
    // (a program for Intel on Apple silicon: the system translates it)
    let mut t = [0u8; 4];
    let arm = cfg!(target_arch = "aarch64") || ask(c"sysctl.proc_translated", &mut t) && t[0] == 1;
    (format!("macOS {}", String::from_utf8_lossy(v)), u64::from_ne_bytes(m), unsafe { libc::sysconf(libc::_SC_NPROCESSORS_ONLN) }.max(1) as usize, arm)
}
/// The most that was resident at any time, in KiB
pub fn most() -> u64 { unsafe { let mut u: libc::rusage = std::mem::zeroed(); libc::getrusage(libc::RUSAGE_SELF, &mut u); u.ru_maxrss as u64 >> 10 } }
/// Resident, proportional, private and written, of files; in KiB. (macOS does not count what others use, too, in parts)
pub fn usage() -> (u64, u64, u64, u64) { let (r, own) = sys::memory(std::process::id()); (r, own, own, r.saturating_sub(own)) }
/// Bytes that this process has made the kernel write to a disk
pub fn written() -> u64 { sys::written() }
/// (`vmmap` says it better)
pub fn maps() {}
/// A whole file in memory, page by page as it is read.
pub fn map(p: &str) -> Result<&'static [u8], String> {
    let f = std::fs::File::open(p).map_err(|e| format!("{p}: {e}"))?;
    let n = f.metadata().map_err(|e| e.to_string())?.len() as usize;
    unsafe {
        let a = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0);
        if a == libc::MAP_FAILED { return Err(format!("{p}: mmap")); }
        libc::madvise(a, n, libc::MADV_RANDOM);
        Ok(std::slice::from_raw_parts(a as *const u8, n))
    }
}
/// Start this program again in the same process, with other arguments.
pub fn again(args: &[String]) -> ! { use std::os::unix::process::CommandExt; one::keep(); let e = std::process::Command::new(std::env::current_exe().unwrap_or_else(|_| std::env::args().next().unwrap_or_default().into())).args(args).exec(); panic!("exec: {e}") }

pub mod frame;
