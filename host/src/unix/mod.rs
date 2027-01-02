//! What the host needs from Linux.
pub mod bell;
mod both;
pub mod browser;
pub mod code;
pub mod fs;
pub mod gl;
pub mod link;
pub mod mem;
pub mod one;
pub mod page;
pub mod real;
#[cfg(target_os = "linux")]
pub mod screen;
pub mod sock;
#[cfg(target_os = "linux")]
mod sound;
pub mod sys;
#[cfg(target_os = "linux")]
mod window;
#[cfg(target_os = "linux")]
mod x11;
pub use both::*;
use std::os::fd::AsRawFd;

/// The program's own code and that of the C library: what starting up has mapped goes, what is used comes back.
pub fn init() {
    // apps have hundreds of files open, and many systems let a program have a thousand unless it asks for more
    unsafe { let mut l: libc::rlimit = std::mem::zeroed(); if libc::getrlimit(libc::RLIMIT_NOFILE, &mut l) == 0 && l.rlim_cur < 32768 { l.rlim_cur = l.rlim_max.min(32768); libc::setrlimit(libc::RLIMIT_NOFILE, &l); } }
    for l in std::fs::read_to_string("/proc/self/maps").unwrap_or_default().lines() { let w: Vec<&str> = l.split_whitespace().collect(); if w.len() > 5 && w[5].starts_with('/') && !w[1].contains('w') { if let Some((a, e)) = w[0].split_once('-') { if let (Ok(a), Ok(e)) = (usize::from_str_radix(a, 16), usize::from_str_radix(e, 16)) { exact(a, e - a); if w[1].contains('x') { mem::note(a, e - a); unsafe { libc::madvise(a as *mut _, e - a, libc::MADV_DONTNEED); } } } } } }
}
/// Linux maps sixteen pages of a file for every one that is touched, if it has them at hand. Most of
/// them are never looked at, but they count as ours, and dropping them does not help for long. What
/// userfaultfd watches is mapped page by page. So this asks for a kind of watching that does nothing
/// else (Linux 6.7; before that everything stays as it is).
pub fn exact(a: usize, n: usize) {
    use std::sync::atomic::*;
    static FD: AtomicI32 = AtomicI32::new(-1);
    if FD.load(Ordering::Relaxed) == -1 {
        // only for faults of this program itself: that needs no privileges
        let f = unsafe { libc::syscall(libc::SYS_userfaultfd, libc::O_CLOEXEC | 1) } as i32;
        let mut api = [0xaau64, 1 << 15, 0];
        FD.store(if f >= 0 && unsafe { libc::ioctl(f, 0xc018_aa3f, api.as_mut_ptr()) } == 0 { f } else { -2 }, Ordering::Relaxed);
    }
    let f = FD.load(Ordering::Relaxed);
    if f >= 0 { let mut r = [a as u64, ((n + 4095) & !4095) as u64, 2, 0]; unsafe { libc::ioctl(f, 0xc020_aa00, r.as_mut_ptr()); } }
}
/// Give the pages of mapped files back.
pub fn forget(d: &[u8]) { if !mem::is_file(d) { return; } let a = (d.as_ptr() as usize + 4095) & !4095; let e = (d.as_ptr() as usize + d.len()) & !4095; if e > a { unsafe { libc::madvise(a as *mut _, e - a, libc::MADV_DONTNEED); } } }
/// Memory for translated code, for the whole program: 8 MiB are enough for everything that apps run often, only games get all of it.
pub fn translate() -> Result<(), &'static str> { page::catch(); code::provide(64 << 20, std::env::var("TINYDROID_JIT").map_or(false, |v| v == "less"), page::guest().0) }
/// The same for code made from Java. Address space: how much of it may be used is up to the core.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub fn java_code() -> Result<tinydroid_core::dj::Space, &'static str> { page::catch(); code::java(64 << 20, 16 << 20) }
/// What the system says about the memory, for the log: nothing that is not known here
pub fn parts() -> String { String::new() }
/// Bytes of translated code
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
fn made() -> usize { tinydroid_core::a64::jit::held() + tinydroid_core::dj::held() }
/// KiB in memory, and what of it is pages of files
pub fn resident() -> (u64, u64) { let s = std::fs::read_to_string("/proc/self/statm").unwrap_or_default(); let mut w = s.split(' ').skip(1).map(|v| v.parse::<u64>().unwrap_or(0) * 4); let (r, f) = (w.next().unwrap_or(0), w.next().unwrap_or(0)); (r, f.saturating_sub(made() as u64 >> 10)) }
/// What the process has for itself, and pages of files; in KiB
pub fn shown() -> (u64, u64) { let (r, f) = resident(); (r.saturating_sub(f), f) }
/// What this computer is, for the statistics: its system, bytes of memory, how many threads its processors have, and whether they are ARM. A program for x86-64 that is translated there sees
/// another processor, but the kernel says what it was made for (Linux 6.1; before that nobody does)
pub fn kind() -> (String, u64, usize, bool) {
    let r = ["/etc/os-release", "/usr/lib/os-release"].iter().find_map(|f| std::fs::read_to_string(f).ok()).unwrap_or_default();
    let of = |k: &str| r.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").trim_matches(['"', '\'']);
    let has = |k| unsafe { libc::sysconf(k) }.max(0) as u64;
    let arm = cfg!(target_arch = "aarch64") || std::fs::read_to_string("/proc/sys/kernel/arch").is_ok_and(|a| a.trim() == "aarch64");
    (format!("{} {}", if of("ID=").is_empty() { "linux" } else { of("ID=") }, of("VERSION_ID=")), has(libc::_SC_PHYS_PAGES) * has(libc::_SC_PAGESIZE), has(libc::_SC_NPROCESSORS_ONLN) as usize, arm)
}
/// The most that was resident at any time, in KiB
pub fn most() -> u64 { std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find_map(|l| l.strip_prefix("VmHWM:")?.trim().split(' ').next()?.parse().ok())).unwrap_or(0) }
/// Resident, proportional, private and written, of files; in KiB
pub fn usage() -> (u64, u64, u64, u64) {
    let s = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    let g = |k: &str| s.lines().find(|l| l.starts_with(k)).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse().ok()).unwrap_or(0);
    (g("Rss:"), g("Pss:"), g("Private_Dirty:"), g("Pss_File:"))
}
/// Bytes that this process has made the kernel write to a disk, now or soon. It goes on counting over `again`.
pub fn written() -> u64 { let s = std::fs::read_to_string("/proc/self/io").unwrap_or_default(); let g = |k: &str| s.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim().parse::<u64>().ok()).unwrap_or(0); g("write_bytes:").saturating_sub(g("cancelled_write_bytes:")) }
/// The mappings that hold most resident memory.
pub fn maps() {
    let s = std::fs::read_to_string("/proc/self/smaps").unwrap_or_default();
    let mut v: std::collections::HashMap<String, [u64; 3]> = Default::default();
    let mut cur = String::new();
    for l in s.lines() {
        let w: Vec<&str> = l.split_whitespace().collect();
        if w.len() >= 5 && w[0].contains('-') && w[1].len() == 4 { cur = w.get(5).map_or("(anonymous)".into(), |x| x.rsplit('/').next().unwrap().to_string()); }
        else if w.len() >= 2 { let n = w[1].parse().unwrap_or(0); let e = v.entry(cur.clone()).or_default(); match w[0] { "Rss:" => e[0] += n, "Size:" => e[1] += n, "Private_Dirty:" => e[2] += n, _ => {} } }
    }
    let mut v: Vec<_> = v.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1[0]));
    for (n, r) in v.iter().take(18) { println!("    {:>7} KiB resident ({:>6} dirty) of {:>7}  {n}", r[0], r[2], r[1]); }
}
/// A whole file in memory, page by page as it is read.
pub fn map(p: &str) -> Result<&'static [u8], String> {
    let f = std::fs::File::open(p).map_err(|e| format!("{p}: {e}"))?;
    let n = f.metadata().map_err(|e| e.to_string())?.len() as usize;
    unsafe {
        let a = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0);
        if a == libc::MAP_FAILED { return Err(format!("{p}: mmap")); }
        libc::madvise(a, n, libc::MADV_RANDOM);
        exact(a as usize, n);
        mem::note(a as usize, n);
        #[cfg(feature = "lazy")]
        mem::hide(a as usize, n);
        Ok(std::slice::from_raw_parts(a as *const u8, n))
    }
}
/// Start this program again in the same process, with other arguments.
pub fn again(args: &[String]) -> ! { use std::os::unix::process::CommandExt; one::keep(); let e = std::process::Command::new("/proc/self/exe").args(args).exec(); panic!("exec: {e}") }
