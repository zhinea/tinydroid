//! POSIX services shared by the Linux and macOS hosts.
use super::sock;
use std::os::fd::AsRawFd;

pub fn random(b: &mut [u8]) { use std::io::Read; std::fs::File::open("/dev/urandom").unwrap().read_exact(b).unwrap(); }
/// There is nothing here that seals something for a user: his files are his.
pub fn seal(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) }
pub fn unseal(b: &[u8]) -> Option<Vec<u8>> { Some(b.to_vec()) }
/// A file that nobody else can read
pub fn private(p: &str, b: &[u8]) -> std::io::Result<()> { use std::io::Write; use std::os::unix::fs::OpenOptionsExt; let _ = std::fs::remove_file(p); std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(p)?.write_all(b) }
/// What this computer calls its time zone, a line for each name, and minutes east of Greenwich in the last one (core/src/zone.rs)
pub fn zone() -> String {
    let link = std::fs::read_link("/etc/localtime").ok().and_then(|p| Some(p.to_str()?.split_once("zoneinfo/")?.1.to_string()));
    let v = [std::env::var("TZ").ok().map(|t| t.trim_start_matches(':').rsplit("zoneinfo/").next().unwrap_or("").to_string()), link, std::fs::read_to_string("/etc/timezone").ok().map(|s| s.trim().to_string()), east().map(|m| format!("{m:+}"))];
    v.into_iter().flatten().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("\n")
}
fn east() -> Option<i32> { unsafe { let t = libc::time(std::ptr::null_mut()); let mut m: libc::tm = std::mem::zeroed(); if libc::localtime_r(&t, &mut m).is_null() { None } else { Some((m.tm_gmtoff / 60) as i32) } } }
/// The languages of this computer, the best one first
pub fn languages() -> String {
    let of = |v: &[&str]| v.iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default().split('.').next().unwrap().replace('_', "-");
    let main = of(&["LC_ALL", "LC_MESSAGES", "LANG"]);
    let mut v = vec![main.clone()];
    if main != "C" && !main.is_empty() { v.splice(0..0, std::env::var("LANGUAGE").unwrap_or_default().split(':').map(|l| l.replace('_', "-"))); }
    #[cfg(target_os = "macos")]
    if main.is_empty() {
        let pref = super::preferred_languages();
        if !pref.is_empty() { v = pref; }
    }
    tinydroid_core::machine::languages(&v, &of(&["LC_ALL", "LC_TIME", "LANG"]))
}
/// Has its clock 24 hours? None: as the language has it
pub fn hours() -> Option<bool> { None }
/// Seconds of work so far
pub fn cpu() -> f64 { unsafe { let mut u: libc::rusage = std::mem::zeroed(); libc::getrusage(libc::RUSAGE_SELF, &mut u); (u.ru_utime.tv_sec + u.ru_stime.tv_sec) as f64 + (u.ru_utime.tv_usec + u.ru_stime.tv_usec) as f64 / 1e6 } }
/// The same in ns, as exact as there is
pub fn spent() -> u64 { unsafe { let mut t: libc::timespec = std::mem::zeroed(); libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t); t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64 } }
/// The same for this thread alone
#[cfg(target_os = "linux")]
pub fn alone() -> u64 { unsafe { let mut t: libc::timespec = std::mem::zeroed(); libc::clock_gettime(libc::CLOCK_THREAD_CPUTIME_ID, &mut t); t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64 } }
/// A whole file in memory, page by page as it is read.
pub fn map(p: &str) -> Result<&'static [u8], String> {
    let f = std::fs::File::open(p).map_err(|e| format!("{p}: {e}"))?;
    let n = f.metadata().map_err(|e| e.to_string())?.len() as usize;
    unsafe {
        let a = libc::mmap(std::ptr::null_mut(), n, libc::PROT_READ, libc::MAP_PRIVATE, f.as_raw_fd(), 0);
        if a == libc::MAP_FAILED { return Err(format!("{p}: mmap")); }
        libc::madvise(a, n, libc::MADV_RANDOM);
        #[cfg(target_os = "linux")]
        { super::exact(a as usize, n); super::fs::note(a as usize, n); }
        #[cfg(all(target_os = "linux", feature = "lazy"))]
        super::fs::hide(a as usize, n);
        Ok(std::slice::from_raw_parts(a as *const u8, n))
    }
}
/// A game runs: this process may take more of the computer than others. Not without asking somebody here.
pub fn game(_on: bool) {}
pub fn crowd() { sock::crowd(); }
/// Keep a socket open over `again`.
pub fn inherit(s: sock::Sock) { unsafe { libc::fcntl(s, libc::F_SETFD, 0); } }
pub fn limits() {
    // apps have hundreds of files open, and many systems let a program have a thousand unless it asks for more
    unsafe {
        let mut l: libc::rlimit = std::mem::zeroed();
        if libc::getrlimit(libc::RLIMIT_NOFILE, &mut l) == 0 && l.rlim_cur < 32768 {
            l.rlim_cur = l.rlim_max.min(32768);
            if libc::setrlimit(libc::RLIMIT_NOFILE, &l) != 0 {
                #[cfg(target_os = "macos")]
                { l.rlim_cur = l.rlim_max.min(10240); libc::setrlimit(libc::RLIMIT_NOFILE, &l); }
            }
        }
    }
}
