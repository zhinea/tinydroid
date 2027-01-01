//! Real directories behind the guest's paths. /system and /apex are read-only.
use crate::ahead;
use crate::disk;
use tinydroid_core::vfs::*;
use std::sync::atomic::Ordering::Relaxed;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::CString;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};

#[cfg(target_os = "linux")]
pub use super::mappings::*;

/// A path in the shared folder of the computer. What leads out of it by a link does not exist.
fn within(pc: &str, r: &str) -> (String, bool) {
    let p = format!("{pc}{r}");
    let mut q = std::path::Path::new(&p);
    let real = loop { match std::fs::canonicalize(q) { Ok(x) => break x, Err(_) if std::fs::symlink_metadata(q).map_or(false, |m| m.file_type().is_symlink()) => break "/".into(), Err(_) => match q.parent() { Some(x) => q = x, None => break "/".into() } } };
    // the folder itself stays where it is, whatever the guest does
    if real.starts_with(pc) { (p, !r.is_empty()) } else { (format!("{pc}/.outside/."), false) }
}
/// Where the guest sees that folder
const PC: &str = "/storage/emulated/0/Computer";
/// An open file: its name for the guest, whether it is only in memory, and whether somebody writes to it without calling
struct F { fd: i32, name: String, ram: bool, mapped: bool }
/// How long the disk may be without what somebody asked to be written, in ns
const LATER: u64 = 10_000_000_000;
pub struct HostFs { pub sys: String, pub data: String, extra: HashMap<String, String>, lent: bool, pc: Option<String>, fds: Vec<Option<F>>,
    /// the folder in memory (empty: there is none), how much may be in it, what was written to it since somebody looked
    #[cfg(target_os = "macos")]
    pages: Option<std::rc::Rc<tinydroid_core::a64::pages::Pages>>,
    ram: String, most: u64, grown: u64, seen: RefCell<HashSet<String>>,
    /// files that are to be written soon, and when: a second handle on each, by number of the file
    later: BTreeMap<u64, (i32, u64)> }
impl HostFs {
    /// Let the guest see a folder of this computer.
    pub fn share(&mut self, host: &str) -> Result<(), String> { let p = std::fs::canonicalize(host).map_err(|e| format!("{host}: {e}"))?; if !p.is_dir() { return Err(format!("{host} is not a folder")); } self.pc = Some(p.to_string_lossy().trim_end_matches('/').to_string()); Ok(()) }
    pub fn new(sys: &str, data: &str) -> HostFs {
        for d in ["data/data", "data/app", "data/local/tmp", "data/misc", "data/user/0", "data/user_de/0", "data/system", "sdcard", "storage/emulated/0/Android/obb", "storage/emulated/0/Android/data", "mnt"] { let _ = std::fs::create_dir_all(format!("{data}/{d}")); }
        crate::folders(data);
        #[cfg(target_os = "linux")]
        let (ram, most) = memory(data).unwrap_or_default();
        #[cfg(target_os = "macos")]
        let (ram, most) = (String::new(), 0);
        // look at what is there from before as soon as there is more
        HostFs { #[cfg(target_os = "macos")] pages: None, sys: sys.into(), data: data.into(), extra: HashMap::new(), lent: false, pc: None, fds: vec![], ram, most, grown: most, seen: Default::default(), later: BTreeMap::new() }
    }
    fn there(&self, p: &str) -> bool { std::fs::metadata(self.real(p).0).is_ok() }
    /// Somebody looks for a font that the image does not have, or at all of them.
    fn letters(&mut self, path: &str, all: bool) {
        if self.lent || !path.starts_with("/system/fonts") || !all && self.there(path) { return; }
        self.lent = true;
        for (n, h) in crate::fonts::lent() { if !self.there(&n) { self.bind(&n, &h); } }
    }
    pub fn bind(&mut self, guest: &str, host: &str) { self.extra.insert(guest.into(), host.into()); }
    fn real(&self, p: &str) -> (String, bool) {
        let p = norm(p);
        if crate::vault::ours(&p) { return (format!("{}/.none/.", self.data), false); }
        if let Some(h) = lent(&self.extra, &p) { return (h, false); }
        if p == "/system" || p.starts_with("/system/") || p == "/apex" || p.starts_with("/apex/") || p.starts_with("/vendor") || p.starts_with("/product") {
            // links inside the image point at guest paths
            let mut p = p;
            for _ in 0..4 { match std::fs::read_link(format!("{}{}", self.sys, p)) { Ok(t) if t.is_absolute() => p = t.to_string_lossy().into_owned(), Ok(t) => { let d = p.rsplit_once('/').map_or("", |x| x.0).to_string(); p = norm(&format!("{d}/{}", t.to_string_lossy())); } Err(_) => break } }
            return (format!("{}{}", self.sys, p), false);
        }
        let p = if let Some(r) = p.strip_prefix("/sdcard") { format!("/storage/emulated/0{r}") } else { p };
        if let (Some(pc), Some(r)) = (&self.pc, p.strip_prefix(PC)) { if r.is_empty() || r.starts_with('/') { return within(pc, r); } }
        if !self.ram.is_empty() {
            if disk::cache(&p).map_or(false, |n| self.mount(&p[..n])) { return (format!("{}{p}", self.ram), true); }
            if disk::shared(&p) { return (format!("{}{}", self.ram, &p["/data/local/tmp".len()..]), true); }
        }
        (format!("{}{}", self.data, p), true)
    }
    /// The folder of a cache on the disk says that there is one. What is in it is in memory, but for what had to move to the disk (lay). False: there is none.
    fn mount(&self, m: &str) -> bool {
        if self.seen.borrow().contains(m) { return true; }
        let (r, d) = (format!("{}{m}", self.ram), format!("{}{m}", self.data));
        let Ok(old) = names(&d) else { return false };
        if std::fs::create_dir_all(&r).is_err() { return false; }
        if !old.is_empty() { if names(&r).map_or(true, |v| v.is_empty()) { self.adopt(&d, &r); let _ = std::fs::create_dir_all(&d); } else { sweep(&d, &r); } }
        self.seen.borrow_mut().insert(m.into())
    }
    /// A cache that is on the disk already, because nothing was kept in memory then: all of its folders and what was written last come along, the rest goes.
    fn adopt(&self, d: &str, r: &str) {
        let (mut v, mut room, mut dirs) = (vec![], self.most / 2, vec![d.to_string()]);
        while let Some(x) = dirs.pop() {
            let _ = std::fs::create_dir_all(format!("{r}{}", &x[d.len()..]));
            for n in names(&x).unwrap_or_default() { let p = format!("{x}/{n}"); match std::fs::symlink_metadata(&p) { Ok(m) if m.is_dir() => dirs.push(p), Ok(m) if m.is_file() => v.push((m.modified().ok(), m.len(), p)), _ => {} } }
        }
        v.sort();
        for (t, n, p) in v.into_iter().rev() {
            if n > room { break; }
            room -= n;
            let to = format!("{r}{}", &p[d.len()..]);
            if std::fs::copy(&p, &to).is_ok() { if let (Ok(f), Some(t)) = (std::fs::File::open(&to), t) { let _ = f.set_modified(t); } }
        }
        let _ = std::fs::remove_dir_all(d);
    }
    fn inside(&self, p: &str) -> bool { !self.ram.is_empty() && p.starts_with(&self.ram) }
    /// Where a file lies that had to move from memory to the disk
    fn link(&self, p: &str) -> Option<std::path::PathBuf> { if self.inside(p) { std::fs::read_link(p).ok() } else { None } }
    /// All handles on this file are handles on another one from now on.
    fn swap(&mut self, ino: (u64, u64), to: &str, ram: bool) {
        // whoever writes a program often lets nobody write to it before the first byte
        let shut = std::fs::metadata(to).ok().map(|m| m.permissions()).filter(|p| p.readonly());
        if shut.is_some() { let _ = std::fs::set_permissions(to, std::fs::Permissions::from_mode(0o600)); }
        for f in self.fds.iter_mut().flatten() {
            let mut s: libc::stat = unsafe { std::mem::zeroed() };
            if unsafe { libc::fstat(f.fd, &mut s) } != 0 || (s.st_dev as u64, s.st_ino as u64) != ino { continue; }
            unsafe {
                let n = libc::open(CString::new(to).unwrap_or_default().as_ptr(), libc::fcntl(f.fd, libc::F_GETFL) & 3 | libc::O_CLOEXEC);
                if n >= 0 {
                    #[cfg(target_os = "linux")]
                    { libc::dup3(n, f.fd, libc::O_CLOEXEC); libc::close(n); }
                    #[cfg(target_os = "macos")]
                    { libc::close(f.fd); f.fd = n; }
                    f.ram = ram;
                }
            }
        }
        if let Some(p) = shut { let _ = std::fs::set_permissions(to, p); }
    }
    /// A file in memory goes to the disk after all; a link in its place says where it is.
    fn spill(&mut self, h: u32) -> Result<(), i32> {
        let g = match self.fds.get(h as usize) { Some(Some(f)) if f.ram => f.name.clone(), _ => return Ok(()) };
        self.lay(&g)
    }
    fn lay(&mut self, g: &str) -> Result<(), i32> {
        let (from, to) = (format!("{}{g}", self.ram), format!("{}{g}", self.data));
        let m = std::fs::symlink_metadata(&from).map_err(e)?;
        if !m.is_file() { return Ok(()); }
        if let Some((d, _)) = to.rsplit_once('/') { let _ = std::fs::create_dir_all(d); }
        let n = std::fs::copy(&from, &to).map_err(e)?;
        disk::wrote(g, n as usize, false);
        self.swap((m.dev(), m.ino()), &to, false);
        std::fs::remove_file(&from).map_err(e)?;
        std::os::unix::fs::symlink(std::fs::canonicalize(&to).map_err(e)?, &from).map_err(e)
    }
    /// Too much in memory: the oldest go. What is open and does not fit goes to the disk.
    fn tidy(&mut self) {
        self.grown = 0;
        let mut v = vec![];
        let mut all = 0;
        walk(&self.ram, &mut |p, m| { all += m.len(); v.push((m.modified().ok().max(m.accessed().ok()), m.len(), m.ino(), p)); });
        if all <= self.most { return; }
        let open: Vec<(u32, u64, u64)> = self.fds.iter().enumerate().filter_map(|(i, f)| { let f = f.as_ref().filter(|f| f.ram)?; let mut s: libc::stat = unsafe { std::mem::zeroed() }; if unsafe { libc::fstat(f.fd, &mut s) } != 0 { return None; } Some((i as u32, s.st_ino as u64, if f.mapped { 0 } else { s.st_size as u64 })) }).collect();
        v.sort();
        for (t, n, ino, p) in v {
            if all <= self.most / 4 * 3 { return; }
            if open.iter().any(|o| o.1 == ino) { continue; }
            // somebody will come back for it
            if !disk::fleeting(&p[self.ram.len()..]) && t.and_then(|t| t.elapsed().ok()).map_or(true, |t| t.as_secs() < disk::YOUNG) { let g = p[self.ram.len()..].to_string(); if self.lay(&g).is_ok() { all -= n; } continue; }
            if std::fs::remove_file(&p).is_ok() { all -= n; }
        }
        let mut open = open;
        open.sort_by_key(|o| std::cmp::Reverse(o.2));
        for (h, _, n) in open { if all <= self.most || n == 0 { return; } if self.spill(h).is_ok() { all -= n.min(all); } }
    }
    /// Between memory and the disk there is no renaming: copy, and whoever has the file open goes on with the copy.
    fn carry(&mut self, a: &str, b: &str) -> Result<(), i32> {
        let m = std::fs::symlink_metadata(a).map_err(e)?;
        if m.is_dir() {
            std::fs::create_dir(b).or_else(|x| if std::path::Path::new(b).is_dir() { Ok(()) } else { Err(x) }).map_err(e)?;
            for n in names(a)? { self.shift(&format!("{a}/{n}"), &format!("{b}/{n}"))?; }
            return std::fs::remove_dir(a).map_err(e);
        }
        if let Some(t) = self.link(a) { if !self.inside(b) { std::fs::rename(t, b).map_err(e)?; return std::fs::remove_file(a).map_err(e); } }
        let t = format!("{b}.moving");
        let n = std::fs::copy(a, &t).map_err(|x| { let _ = std::fs::remove_file(&t); e(x) })?;
        let ram = self.inside(b);
        disk::wrote(b.strip_prefix(if ram { &self.ram } else { &self.data }).unwrap_or(b), n as usize, ram);
        if let (Ok(f), Ok(t)) = (std::fs::File::open(&t), m.modified()) { let _ = f.set_modified(t); }
        std::fs::rename(&t, b).map_err(|x| { let _ = std::fs::remove_file(&t); e(x) })?;
        self.swap((m.dev(), m.ino()), b, ram);
        std::fs::remove_file(a).map_err(e)
    }
    fn shift(&mut self, a: &str, b: &str) -> Result<(), i32> {
        if a == b { return std::fs::symlink_metadata(a).map(|_| ()).map_err(e); }
        if std::path::Path::new(a).is_dir() { ahead::forget(); } else { for p in [a, b] { ahead::note(ahead::key(p.as_bytes()), true); } }
        // what had the new name may lie elsewhere
        let gone = self.link(b);
        match std::fs::rename(a, b) { Err(x) if x.raw_os_error() == Some(18) => self.carry(a, b)?, r => r.map_err(e)? }
        if let Some(g) = gone { let _ = std::fs::remove_file(g); }
        for f in self.fds.iter_mut().flatten() { if let Some(r) = f.name.strip_prefix(a.strip_prefix(if f.ram { &self.ram } else { &self.data }).unwrap_or("/.")) { if r.is_empty() || r.starts_with('/') { f.name = format!("{}{r}", b.strip_prefix(&self.ram).filter(|_| !self.ram.is_empty()).or_else(|| b.strip_prefix(&self.data)).unwrap_or(b)); } } }
        Ok(())
    }
    fn st(m: &std::fs::Metadata) -> Stat { Stat { mode: m.permissions().mode(), size: m.len(), mtime: m.mtime() * 1000 + m.mtime_nsec() / 1_000_000, ino: number(m.dev(), m.ino()), nlink: m.nlink() as u32 } }
    #[cfg(target_os = "macos")]
    fn resized(&mut self, h: u32) {
        if self.pages.as_ref().is_some_and(|p| p.has_views()) {
            if let Ok(stat) = self.fstat(h) { self.pages.as_ref().unwrap().resized(&stat); }
        }
    }
    fn fd(&self, h: u32) -> Result<i32, i32> { self.fds.get(h as usize).and_then(|f| f.as_ref()).map(|f| f.fd).ok_or(EBADF) }
}
/// What an app makes in its own folder is for itself only, as on a phone: ssh and tmux refuse to work with anything else.
fn most(p: &str) -> u32 { if p.starts_with("/data/user") { 0o700 } else { 0o777 } }
/// What was bound to this path, or to a folder above it
fn lent(m: &HashMap<String, String>, p: &str) -> Option<String> {
    if m.is_empty() { return None; }
    let q = p.strip_prefix("/sdcard").map(|r| format!("/storage/emulated/0{r}"));
    let p = q.as_deref().unwrap_or(p);
    m.get(p).cloned().or_else(|| m.iter().find_map(|(k, h)| p.strip_prefix(k.as_str()).filter(|r| r.starts_with('/')).map(|r| format!("{h}{r}"))))
}
/// The number of a file. For the guest there is one disk only, so those in memory get numbers that the others do not have.
fn number(dev: u64, ino: u64) -> u64 { if dev == RAM.load(std::sync::atomic::Ordering::Relaxed) { ino | 1 << 52 } else { ino } }
static RAM: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(u64::MAX);
/// A folder that is only in memory, for the caches of the device in `data`, and how many bytes may be in it.
/// None if there is hardly any memory, or nothing but disks.
#[cfg(target_os = "linux")]
fn memory(data: &str) -> Option<(String, u64)> {
    let me = unsafe { libc::getuid() };
    let data = std::fs::canonicalize(data).ok()?;
    // a storage folder that was deleted and made again, or copied, is another device: a number in it tells them apart
    let t = data.join(".ram");
    if !t.exists() { let mut b = [0u8; 8]; super::random(&mut b); let _ = std::fs::write(&t, format!("{:016x}", u64::from_le_bytes(b))); }
    let name = |d: &std::path::Path| format!("tinydroid-{me}-{:016x}", d.to_string_lossy().bytes().chain(std::fs::read(d.join(".ram")).unwrap_or_default()).fold(0xcbf2_9ce4_8422_2325u64, |h, c| (h ^ c as u64).wrapping_mul(0x100_0000_01b3)));
    let mine = name(&data);
    let free = std::fs::read_to_string("/proc/meminfo").ok()?.lines().find_map(|l| l.strip_prefix("MemAvailable:")?.trim().split(' ').next()?.parse::<u64>().ok())? << 10;
    for base in ["/dev/shm".to_string(), std::env::var("XDG_RUNTIME_DIR").unwrap_or_default()] {
        let mut s: libc::statfs = unsafe { std::mem::zeroed() };
        if base.is_empty() || unsafe { libc::statfs(CString::new(base.as_str()).ok()?.as_ptr(), &mut s) } != 0 || s.f_type as u64 != 0x0102_1994 { continue; }
        let d = format!("{base}/{mine}");
        let had = std::fs::symlink_metadata(&d).is_ok();
        let most = disk::most(free.min(s.f_bavail as u64 * s.f_bsize as u64));
        if disk::safe() || most < if had { 8 << 20 } else { 32 << 20 } && std::env::var_os("TINYDROID_RAM").is_none() || most == 0 {
            if had { let _ = std::fs::remove_dir_all(&d); }
            continue;
        }
        // everybody can write there: only a folder that is ours alone will do
        let _ = std::fs::DirBuilder::new().mode(0o700).create(&d);
        if !std::fs::symlink_metadata(&d).map_or(false, |m| m.is_dir() && m.uid() == me && m.mode() & 0o77 == 0) { continue; }
        // what belongs to a device that somebody has deleted goes
        let _ = std::os::unix::fs::symlink(&data, format!("{d}/.data"));
        for n in names(&base).unwrap_or_default() { let o = format!("{base}/{n}"); if n.starts_with(&format!("tinydroid-{me}-")) && std::fs::symlink_metadata(&o).map_or(false, |m| m.uid() == me) && std::fs::read_link(format!("{o}/.data")).map_or(false, |t| !t.exists() || name(&t) != n) { let _ = std::fs::remove_dir_all(o); } }
        RAM.store(std::fs::metadata(&d).map_or(u64::MAX, |m| m.dev()), std::sync::atomic::Ordering::Relaxed);
        return Some((d, most));
    }
    None
}
/// What no link in memory leads to goes from the disk, and so do folders with nothing in them.
fn sweep(d: &str, r: &str) {
    for n in names(d).unwrap_or_default() {
        let (p, q) = (format!("{d}/{n}"), format!("{r}/{n}"));
        if std::fs::symlink_metadata(&p).map_or(false, |m| m.is_dir()) { sweep(&p, &q); let _ = std::fs::remove_dir(&p); } else if std::fs::read_link(&q).is_err() { let _ = std::fs::remove_file(&p); }
    }
}
fn walk(d: &str, f: &mut dyn FnMut(String, std::fs::Metadata)) { for n in names(d).unwrap_or_default() { let p = format!("{d}/{n}"); match std::fs::symlink_metadata(&p) { Ok(m) if m.is_dir() => walk(&p, f), Ok(m) if m.is_file() => f(p, m), _ => {} } } }
/// For ahead.rs: flags and mode
fn plain(p: *const u8, w: [u32; 3]) -> ahead::Got { let fd = unsafe { libc::open(p as *const libc::c_char, w[0] as i32, w[1] as libc::c_uint) }; if fd < 0 { Err(last() as u32) } else { Ok(fd as isize) } }
pub fn shut(h: isize) { unsafe { libc::close(h as i32); } }
fn e(x: std::io::Error) -> i32 { super::errno(x.raw_os_error().unwrap_or(5)) }
fn last() -> i32 { e(std::io::Error::last_os_error()) }
#[cfg(target_os = "macos")]
pub fn names(p: &str) -> Result<Vec<String>, i32> {
    std::fs::read_dir(p).map_err(e)?.map(|r| r.map(|f| f.file_name().to_string_lossy().into_owned()).map_err(e)).collect()
}
fn flush(fd: i32, now: bool) {
    #[cfg(target_os = "linux")]
    unsafe { if now { libc::fdatasync(fd); } else { libc::sync_file_range(fd, 0, 0, 2); } }
    #[cfg(target_os = "macos")]
    unsafe { if now { if libc::fcntl(fd, libc::F_FULLFSYNC) < 0 { libc::fsync(fd); } } }
}
#[cfg(target_os = "linux")]
/// What is in a directory. The C library would let the kernel write into its heap, which may be locked (see cold.rs).
pub fn names(p: &str) -> Result<Vec<String>, i32> {
    let fd = unsafe { libc::open(CString::new(p).map_err(|_| EINVAL)?.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC) };
    if fd < 0 { return Err(last()); }
    let mut v = vec![];
    let mut b = [0u64; 512];
    loop {
        let n = unsafe { libc::syscall(libc::SYS_getdents64, fd, b.as_mut_ptr(), 4096) };
        if n <= 0 { break; }
        let d = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, n as usize) };
        let mut i = 0;
        while i + 19 < d.len() {
            let l = u16::from_le_bytes([d[i + 16], d[i + 17]]) as usize;
            let name = d[i + 19..i + l].split(|c| *c == 0).next().unwrap_or(&[]);
            if name != b"." && name != b".." { v.push(String::from_utf8_lossy(name).into_owned()); }
            i += l;
        }
    }
    unsafe { libc::close(fd); }
    Ok(v)
}
impl Fs for HostFs {
    fn open(&mut self, path: &str, flags: i32, mode: u32) -> Result<u32, i32> {
        self.letters(path, false);
        let (p, w) = self.real(path);
        if !w && flags & 3 != 0 { return Err(30); }
        let there = std::fs::metadata(&p);
        if there.as_ref().is_ok_and(|m| m.is_dir()) { return Err(EISDIR); }
        // root could write to it all the same, but no app is root
        if flags & 3 != 0 && there.as_ref().is_ok_and(|m| m.permissions().readonly()) { return Err(EACCES); }
        let mut f = (flags & 3) | libc::O_CLOEXEC;
        for (guest, host) in [(O_CREAT, libc::O_CREAT), (O_EXCL, libc::O_EXCL), (O_TRUNC, libc::O_TRUNC)] { if flags & guest != 0 { f |= host; } }
        let (q, k) = (CString::new(p.clone()).map_err(|_| EINVAL)?, ahead::key(p.as_bytes()));
        let result = ahead::open(k, q.as_bytes_with_nul(), [f as u32, (mode | 0o600) & most(path), 0], there.is_err() && flags & O_CREAT == 0, plain);
        if result == Err(ahead::LATER) { return Err(SOON); }
        if std::env::var("TINYDROID_FILES").is_ok() { println!("file {} {path} {}", if result.is_err() { "none" } else { "open" }, std::fs::metadata(&p).map_or(0, |m| m.len())); }
        let fd = result.map_err(|e| e as i32)? as i32;
        ahead::note(k, flags & (3 | O_CREAT) != 0);
        let i = self.fds.iter().position(|x| x.is_none()).unwrap_or_else(|| { self.fds.push(None); self.fds.len() - 1 });
        let ram = self.inside(&p) && std::fs::symlink_metadata(&p).map_or(false, |m| m.is_file());
        let name = norm(path);
        let name = if let Some(r) = name.strip_prefix("/sdcard") { format!("/storage/emulated/0{r}") } else { name };
        self.fds[i] = Some(F { fd, name, ram, mapped: false });
        #[cfg(target_os = "macos")]
        if flags & O_TRUNC != 0 { self.resized(i as u32); }
        Ok(i as u32)
    }
    fn close(&mut self, h: u32) { if let Ok(fd) = self.fd(h) { unsafe { libc::close(fd); } self.fds[h as usize] = None; } }
    fn read(&mut self, h: u32, off: u64, b: &mut [u8]) -> Result<usize, i32> { let n = unsafe { libc::pread(self.fd(h)?, b.as_mut_ptr() as _, b.len(), off as i64) }; if n < 0 { Err(last()) } else { Ok(n as usize) } }
    fn write(&mut self, h: u32, off: u64, b: &[u8]) -> Result<usize, i32> {
        let mut n = unsafe { libc::pwrite(self.fd(h)?, b.as_ptr() as _, b.len(), off as i64) };
        // no room in memory, but maybe on the disk
        if n < 0 && last() == 28 && self.fds[h as usize].as_ref().map_or(false, |f| f.ram) { self.spill(h)?; n = unsafe { libc::pwrite(self.fd(h)?, b.as_ptr() as _, b.len(), off as i64) }; }
        if n < 0 { return Err(last()); }
        let f = self.fds[h as usize].as_ref().unwrap();
        disk::wrote(&f.name, n as usize, f.ram);
        if f.ram { self.grown += n as u64; if off + n as u64 > disk::BIG { let _ = self.spill(h); } else if self.grown > self.most / 4 { self.tidy(); } }
        #[cfg(target_os = "macos")]
        self.resized(h);
        Ok(n as usize)
    }
    fn fsync(&mut self, h: u32) {
        let Some(Some(f)) = self.fds.get(h as usize) else { return };
        if f.ram { return; }
        if disk::safe() { flush(f.fd, true); return; }
        // what follows in the next seconds goes along
        let mut s: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(f.fd, &mut s) } != 0 { return; }
        if let std::collections::btree_map::Entry::Vacant(v) = self.later.entry(s.st_ino as u64) { let d = unsafe { libc::fcntl(f.fd, libc::F_DUPFD_CLOEXEC, 0) }; if d >= 0 { v.insert((d, 0)); } }
        if self.later.len() > 64 { self.sync(); }
    }
    fn patience(&mut self, who: u32) { ahead::WHO.store(who, Relaxed); }
    fn gone(&mut self, who: u32) { ahead::gone(who); }
    fn hasty(&mut self) { ahead::WHO.store(ahead::NOBODY, Relaxed); }
    fn errand(&mut self) -> Option<Box<dyn FnOnce() + Send>> { ahead::errand() }
    fn soon(&self) -> u64 { if ahead::waits() { ahead::LOOK } else { u64::MAX } }
    fn turn(&mut self, now: u64) {
        ahead::sweep();
        if self.later.is_empty() { return; }
        self.later.retain(|_, x| {
            if x.1 == 0 { x.1 = now + LATER; }
            if now < x.1 { return true; }
            // the disk is told to begin; nobody waits for it
            unsafe { flush(x.0, false); libc::close(x.0); }
            false
        });
    }
    fn fstat(&mut self, h: u32) -> Result<Stat, i32> {
        let mut s: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(self.fd(h)?, &mut s) } < 0 { return Err(last()); }
        Ok(Stat { mode: s.st_mode as u32, size: s.st_size as u64, mtime: s.st_mtime * 1000 + s.st_mtime_nsec / 1_000_000, ino: number(s.st_dev as u64, s.st_ino as u64), nlink: s.st_nlink as u32 })
    }
    fn stat(&mut self, path: &str, follow: bool) -> Result<Stat, i32> { self.letters(path, false); let p = self.real(path).0; (if follow || self.inside(&p) { std::fs::metadata(p) } else { std::fs::symlink_metadata(p) }).map(|m| Self::st(&m)).map_err(e) }
    fn truncate(&mut self, h: u32, len: u64) -> Result<(), i32> {
        if unsafe { libc::ftruncate(self.fd(h)?, len as i64) } < 0 { return Err(last()); }
        #[cfg(target_os = "macos")]
        self.resized(h);
        Ok(())
    }
    fn sync(&mut self) { for (_, (d, _)) in std::mem::take(&mut self.later) { unsafe { flush(d, cfg!(target_os = "macos")); libc::close(d); } } }
    fn list(&mut self, path: &str) -> Result<Vec<String>, i32> { self.letters(path, true); let mut v = names(&self.real(path).0)?; if crate::vault::above(path) { v.retain(|n| !crate::vault::ours(&format!("{}/{n}", norm(path)))); } let pre = format!("{}/", norm(path)); v.extend(self.extra.keys().filter_map(|k| k.strip_prefix(&pre)).filter(|k| !k.contains('/')).map(|k| k.to_string())); if self.pc.is_some() && matches!(pre.as_str(), "/sdcard/" | "/storage/emulated/0/") { v.push("Computer".into()); } v.sort(); v.dedup(); Ok(v) }
    fn mkdir(&mut self, path: &str) -> Result<(), i32> { let (p, w) = self.real(path); if !w { return Err(30); } std::fs::DirBuilder::new().mode(most(path)).create(p).map_err(e) }
    fn remove(&mut self, path: &str, dir: Option<bool>) -> Result<(), i32> {
        let (p, w) = self.real(path);
        if !w { return Err(30); }
        let m = std::fs::symlink_metadata(&p).map_err(e)?;
        let is = m.is_dir();
        ahead::note(ahead::key(p.as_bytes()), true);
        // nobody will miss it on the disk: a database that is busy makes a journal and deletes it a hundred times a second
        if !is && m.nlink() == 1 { if let Some((d, _)) = self.later.remove(&m.ino()) { unsafe { libc::close(d); } } }
        if let Some(t) = self.link(&p) { if dir != Some(true) { let _ = std::fs::remove_file(t); } }
        // the folder of a cache has a place on the disk as well
        if is && self.inside(&p) && dir != Some(false) { let r = std::fs::remove_dir(&p).map_err(e); if r.is_ok() { let g = &p[self.ram.len()..]; if self.seen.borrow_mut().remove(g) { let _ = std::fs::remove_dir(format!("{}{g}", self.data)); } } return r; }
        if is { if dir == Some(false) { return Err(EISDIR); } std::fs::remove_dir(p).map_err(e) } else { if dir == Some(true) { return Err(ENOTDIR); } std::fs::remove_file(p).map_err(e) }
    }
    fn rename(&mut self, a: &str, b: &str) -> Result<(), i32> { if crate::vault::above(a) { return Err(16); } let (a, w) = self.real(a); let (b, x) = self.real(b); if !w || !x { return Err(30); } self.shift(&a, &b) }
    fn set_mtime(&mut self, p: &str, ms: i64) -> Result<(), i32> { let f = std::fs::File::open(self.real(p).0).map_err(e)?; f.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_millis(ms.max(0) as u64)).map_err(e) }
    fn set_mode(&mut self, p: &str, mode: u32) -> Result<(), i32> {
        let (p, w) = self.real(p);
        if !w { return Err(30); }
        let m = std::fs::metadata(&p).map_err(e)?;
        // nobody else on this computer may write there because an app says so, and what is in a folder has to go when the app goes
        let mode = mode & 0o755 | if m.is_dir() { 0o700 } else { 0 };
        if m.mode() & 0o777 == mode { Ok(()) } else { std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).map_err(e) }
    }
    fn readlink(&mut self, p: &str) -> Result<String, i32> { let p = self.real(p).0; if self.inside(&p) { return Err(EINVAL); } std::fs::read_link(p).map(|p| p.to_string_lossy().into_owned()).map_err(e) }
    fn map(&mut self, h: u32, off: u64, len: usize, write: bool, shared: bool) -> Result<*mut u8, i32> {
        // This is a host file view, independent of the Android page size.
        let pg = off & (super::PAGE - 1) as u64;
        let size = len.checked_add(pg as usize).filter(|&n| n <= isize::MAX as usize).ok_or(EINVAL)?;
        if write && shared { if let Some(Some(f)) = self.fds.get_mut(h as usize) { f.mapped = true; } }
        let p = unsafe { libc::mmap(std::ptr::null_mut(), size, libc::PROT_READ | if write { libc::PROT_WRITE } else { 0 }, /* only reading looks the same either way, and `exact` wants it private */ if shared && write { libc::MAP_SHARED } else { libc::MAP_PRIVATE }, self.fd(h)?, (off - pg) as i64) };
        if p == libc::MAP_FAILED { return Err(last()); }
        // Random access: no read-ahead, so untouched pages never become resident
        unsafe { libc::madvise(p, size, libc::MADV_RANDOM); }
        #[cfg(target_os = "linux")]
        if !write { note(p as usize, size); super::exact(p as usize, size); }
        #[cfg(all(target_os = "linux", feature = "lazy"))]
        if !write && len > 65536 { hide(p as usize, len); }
        unsafe { Ok((p as *mut u8).add(pg as usize)) }
    }
    fn unmap(&mut self, p: *mut u8, len: usize) {
        let a = p as usize & !(super::PAGE - 1);
        let size = len + (p as usize - a);
        #[cfg(target_os = "linux")]
        put(a, size, None);
        unsafe { libc::munmap(a as *mut _, size); }
    }
    #[cfg(target_os = "macos")]
    fn pages(&mut self) -> Result<std::rc::Rc<tinydroid_core::a64::pages::Pages>, i32> {
        if self.pages.is_none() { self.pages = Some(super::pages::reserve(1 << 30)?); }
        self.pages.clone().ok_or(12)
    }
    #[cfg(target_os = "macos")]
    fn mapped(&mut self, a: u64, n: usize) -> bool { self.pages.as_ref().is_some_and(|p| p.check(a, n, 0).is_ok()) }
    #[cfg(target_os = "macos")]
    fn mmap(&mut self, a: u64, n: usize, prot: i32, flags: i32, h: Option<u32>, off: u64) -> Result<u64, i32> {
        // The kernel can choose a host-aligned address for ordinary files. Leave
        // fixed ELF segments and bounded ZIP members in the private reservation.
        let shared = flags & 3 == 1;
        if let Some(h) = h.filter(|_| flags & 0x100030 == 0 && (shared || n >= 65536 && prot != 0 && flags & 3 == 2)) {
            if off % 4096 != 0 || n == 0 || prot & !7 != 0 { return Err(EINVAL); }
            if n > 1 << 30 { return Err(12); }
            let n = n.next_multiple_of(4096);
            if off > i64::MAX as u64 - n as u64 { return Err(75); }
            let fd = self.fd(h)?;
            let mode = unsafe { libc::fcntl(fd, libc::F_GETFL) };
            if mode < 0 { return Err(last()); }
            // A read-only shared view might be a sealed guest memfd even when
            // the host descriptor behind it is writable.
            let writable = !shared || prot & 2 != 0 && mode & 3 == libc::O_RDWR;
            if mode & 3 == libc::O_WRONLY || !writable && prot & 2 != 0 { return Err(EACCES); }
            let f = self.fds[h as usize].as_ref().unwrap();
            if f.name != PC && !f.name.starts_with(&format!("{PC}/")) {
                let file = self.fstat(h)?;
                let pages = self.pages()?;
                let pg = off as usize % super::PAGE;
                let access = libc::PROT_READ | if writable { libc::PROT_WRITE } else { 0 };
                let kind = if shared { libc::MAP_SHARED } else { libc::MAP_PRIVATE };
                let p = unsafe { libc::mmap(std::ptr::null_mut(), n + pg, access, kind, fd, (off - pg as u64) as i64) };
                if p == libc::MAP_FAILED { return Err(last()); }
                unsafe { libc::madvise(p, n + pg, libc::MADV_RANDOM); }
                unsafe fn release(p: *mut u8, n: usize) {
                    let pg = p as usize % super::PAGE;
                    libc::munmap(p.sub(pg).cast(), n + pg);
                }
                if shared && writable { self.fds[h as usize].as_mut().unwrap().mapped = true; }
                let p = unsafe { p.cast::<u8>().add(pg) };
                return unsafe { pages.view(p, n, prot as u8, writable, &file, off, release).inspect_err(|_| release(p, n)) };
            }
        }
        if shared { return Err(95); }
        // Large anonymous PROT_NONE reservations (Go, Dart/Flutter, V8) or allocations that do not fit
        // in the primary 1 GiB slab get a dedicated sparse Darwin mapping without committing physical pages.
        if h.is_none() && flags & 0x100010 == 0 && flags & 0x20 != 0 && flags & 3 == 2 && prot & !7 == 0 && n > 0 {
            let pages = self.pages()?;
            let large_reserve = prot == 0 && n >= 16 << 20;
            if large_reserve || pages.location(a, n, flags).is_err() {
                if n > 16 << 30 { return Err(12); }
                let aligned = n.checked_next_multiple_of(super::PAGE).ok_or(12)?;
                let p = unsafe { libc::mmap(std::ptr::null_mut(), aligned, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) };
                if p == libc::MAP_FAILED { return Err(last()); }
                unsafe fn release_arena(p: *mut u8, n: usize) {
                    libc::munmap(p.cast(), n.next_multiple_of(super::PAGE));
                }
                let guest_n = n.next_multiple_of(4096);
                return unsafe { pages.arena(p.cast(), guest_n, prot as u8, release_arena).inspect_err(|_| { libc::munmap(p, aligned); }) };
            }
        }
        tinydroid_core::a64::pages::mmap(self, a, n, prot, flags, h, off)
    }
    #[cfg(target_os = "macos")]
    fn munmap(&mut self, a: u64, n: usize) { if let Some(p) = &self.pages { let _ = p.unmap(a, n); } }
    #[cfg(target_os = "macos")]
    fn msync(&mut self, a: u64, n: usize) {
        if n == 0 || !self.pages.as_ref().is_some_and(|p| p.check(a, n, 0).is_ok()) { return; }
        let pg = a as usize % super::PAGE;
        let Some(len) = n.checked_add(pg) else { return };
        unsafe { libc::msync((a as usize - pg) as *mut _, len, libc::MS_SYNC); }
    }
    #[cfg(target_os = "macos")]
    fn mprotect(&mut self, a: u64, n: usize, prot: i32) { if let Some(p) = &self.pages { let _ = p.protect(a, n, prot as u8); } }
    #[cfg(target_os = "macos")]
    fn mremap(&mut self, a: u64, o: usize, n: usize, f: i32) -> Result<u64, i32> { self.pages.as_ref().ok_or(14)?.remap(a, o, n, f, 0) }
    #[cfg(target_os = "macos")]
    fn move_to(&mut self, a: u64, o: usize, n: usize, to: u64) -> Result<u64, i32> { self.pages.as_ref().ok_or(14)?.remap(a, o, n, 3, to) }
    #[cfg(target_os = "macos")]
    fn zero(&mut self, a: u64, n: usize) -> bool { self.pages.as_ref().is_some_and(|p| n % 4096 == 0 && p.check(a, n, 2).is_ok() && p.discard(a, n).is_ok()) }
    #[cfg(target_os = "linux")]
    fn mmap(&mut self, a: u64, n: usize, prot: i32, flags: i32, h: Option<u32>, off: u64) -> Result<u64, i32> {
        let fd = match h { Some(h) => self.fd(h)?, None => -1 };
        // code of the guest is only read, and a file in memory may lie where nothing can be run
        let prot = prot & 3;
        if let (3, 1, Some(h)) = (prot, flags & 3, h) { if let Some(Some(f)) = self.fds.get_mut(h as usize) { f.mapped = true; } }
        // a fixed address must lie in what the guest has, or in empty space
        // sharing what nobody can write to is the same as having it private
        let flags = if h.is_some() && flags & 3 == 1 && prot & 2 == 0 && unsafe { libc::fcntl(fd, libc::F_GETFL) } & 3 == 0 { flags & !1 | 2 } else { flags };
        let fixed = flags & 0x10_0010 != 0;
        let flags = flags & !0x10_0000 | if flags & 0x10 != 0 && !ours(a as usize, a as usize + up(n)) { 0x10_0000 } else { 0 };
        let place = if fixed || n == 0 { None } else { find(up(n)) };
        if fixed { if prot != 0 && h.is_none() { enter(a as usize, a as usize + up(n)); } if kept(a as usize) { crate::cold::gone(a as usize, up(n)); } }
        let (a, flags) = match place { Some(p) => (p as u64, flags | 0x10), None => (a, flags) };
        let p = unsafe { libc::mmap(a as *mut _, n, prot, flags & 0x10_007f | if h.is_none() { libc::MAP_ANONYMOUS } else { 0 } | libc::MAP_NORESERVE, fd, off as i64) };
        if p == libc::MAP_FAILED { let e = last(); if let Some(p) = place { leave(p, up(n)); } return Err(e); }
        // private pages that somebody writes to, now or later (see mprotect)
        if kept(p as usize) { crate::cold::guest(p as usize, up(n), prot, h.is_some(), flags & 1 == 0 && (h.is_none() || prot & 2 != 0)); }
        put(p as usize, n, Some(M { end: 0, anon: h.is_none() && flags & 2 != 0, clean: h.is_some() && prot & 2 == 0, prot, private: flags & 1 == 0 }));
        if h.is_some() && prot & 2 == 0 { unsafe { libc::madvise(p, n, libc::MADV_RANDOM); } super::exact(p as usize, n); }
        Ok(p as u64)
    }
    #[cfg(target_os = "linux")]
    fn munmap(&mut self, a: u64, n: usize) {
        let l = carve(&mut MAPS.lock().unwrap(), a as usize, a as usize + up(n));
        for (k, m) in l { if inside(k) { crate::cold::gone(k, m.end - k); leave(k, m.end - k); } else { if caged(k) { crate::cold::gone(k, m.end - k); } unsafe { libc::munmap(k as *mut _, m.end - k); } } }
    }
    #[cfg(target_os = "linux")]
    fn mprotect(&mut self, a: u64, n: usize, p: i32) {
        let p = p & 3;
        if !ours(a as usize, a as usize + up(n)) { eprintln!("mprotect of memory that is not the guest's: {a:x} {n:x}"); return; }
        if p != 0 { enter(a as usize, a as usize + up(n)); }
        crate::cold::whole(a as usize, up(n));
        let l = { let mut t = MAPS.lock().unwrap(); let l = carve(&mut t, a as usize, a as usize + up(n)); for (k, m) in &l { t.insert(*k, M { clean: m.clean && p & 2 == 0, prot: p, ..*m }); } l };
        unsafe { libc::mprotect(a as *mut _, n, p); }
        for (k, m) in l { if kept(k) { crate::cold::guest(k, m.end - k, p, !m.anon, m.anon || m.private && !(m.clean && p & 2 == 0)); } }
    }
    #[cfg(target_os = "linux")]
    fn mremap(&mut self, a: u64, o: usize, n: usize, f: i32) -> Result<u64, i32> {
        let (x, o, n) = (a as usize, up(o), up(n));
        let mine = inside(x);
        crate::cold::whole(x, o);
        // in our own place there is never room behind a mapping: it moves to where there is
        let to = if mine && n > o && f & 1 != 0 { find(n) } else { None };
        let p = match to { Some(t) => unsafe { libc::mremap(a as *mut _, o, n, 3, t) }, None => unsafe { libc::mremap(a as *mut _, o, n, f & 1) } };
        if p == libc::MAP_FAILED { let e = last(); if let Some(t) = to { leave(t, n); } return Err(e); }
        let old = { let mut t = MAPS.lock().unwrap(); carve(&mut t, x, x + o) };
        let m = old.first().map(|x| x.1);
        put(p as usize, n, m);
        if mine { if p as usize != x { crate::cold::gone(x, o); leave(x, o); } else if n < o { crate::cold::gone(x + n, o - n); leave(x + n, o - n); } }
        else if caged(x) { if p as usize != x { crate::cold::gone(x, o); } else if n < o { crate::cold::gone(x + n, o - n); } }
        if let (true, Some(m)) = (kept(p as usize), m) { crate::cold::guest(p as usize, n, m.prot, !m.anon, m.anon || m.private && !m.clean); }
        Ok(p as u64)
    }
    #[cfg(target_os = "linux")]
    fn move_to(&mut self, a: u64, o: usize, n: usize, to: u64) -> Result<u64, i32> {
        let (x, o, n, t) = (a as usize, up(o), up(n), to as usize);
        crate::cold::whole(x, o);
        // what the packer has in its hands of the place where it goes would be dropped there after the move
        crate::cold::whole(t, n);
        if unsafe { libc::mremap(x as *mut _, o, n, 3, t) } == libc::MAP_FAILED { return Err(last()); }
        crate::cold::gone(t, n);
        let m = { let mut k = MAPS.lock().unwrap(); carve(&mut k, x, x + o) }.first().map(|x| x.1);
        put(t, n, m);
        if kept(x) { crate::cold::gone(x, o); if inside(x) { leave(x, o); } }
        if let (true, Some(m)) = (kept(t), m) { crate::cold::guest(t, n, m.prot, !m.anon, m.anon || m.private && !m.clean); }
        Ok(to)
    }
    #[cfg(target_os = "linux")]
    fn madvise(&mut self, a: u64, n: usize, k: i32) {
        // "free whenever you need it" is now: until then the pages would count as ours
        let k = if k == 8 { 4 } else { k };
        if matches!(k, 0..=4 | 8 | 9) && ours(a as usize, a as usize + up(n)) { unsafe { libc::madvise(a as *mut _, n, k); } }
    }
    #[cfg(target_os = "linux")]
    fn zero(&mut self, a: u64, n: usize) -> bool {
        let (a, e) = (a as usize, a as usize + n);
        let ok = { let t = MAPS.lock().unwrap(); let mut at = a; for (_, m) in t.range(..=a).next_back().into_iter().chain(t.range(a + 1..e)) { if m.end <= at || !m.anon { break; } at = m.end; if at >= e { break; } } at >= e };
        ok && unsafe { libc::madvise(a as *mut _, n, libc::MADV_DONTNEED) == 0 }
    }
    #[cfg(target_os = "linux")]
    fn forget(&mut self, d: &'static [u8]) { super::forget(d) }
    #[cfg(target_os = "linux")]
    fn reclaim(&mut self, deep: bool, most: u64) -> (usize, usize, bool) { reclaim(deep, most) }
    #[cfg(target_os = "linux")]
    fn scan(&mut self, on: bool) { crate::cold::scan(on) }
    #[cfg(target_os = "linux")]
    fn look(&mut self, on: bool) { crate::cold::peek(on) }
    #[cfg(target_os = "linux")]
    fn back(&mut self, most: u64) -> bool { crate::cold::back(most) }
    #[cfg(target_os = "linux")]
    fn wake(&mut self, now: u64) { crate::cold::wake(now) }
    #[cfg(target_os = "linux")]
    fn go_on(&mut self, now: u64) { crate::cold::go_on(now) }
    #[cfg(target_os = "linux")]
    fn squeeze(&mut self, most: u64) -> u64 { crate::cold::squeeze(most) }
    #[cfg(target_os = "linux")]
    fn cool(&mut self, now: u64, round: u64, java: usize, rest: bool, most: u64) { if round == 0 { crate::cold::relax() } else if round == u64::MAX { crate::cold::frames() } else { crate::cold::step(now, round, java, rest, most) } }
    #[cfg(target_os = "linux")]
    fn mapped(&mut self, a: u64, n: usize) -> bool { let s = a & !4095; let e = (a + n as u64 + 4095) & !4095; let mut v = vec![0u8; ((e - s) / 4096) as usize]; unsafe { libc::mincore(s as *mut _, (e - s) as usize, v.as_mut_ptr()) == 0 } }
    fn space(&self) -> (u64, u64) {
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        if CString::new(self.data.as_str()).map_or(true, |p| unsafe { libc::statvfs(p.as_ptr(), &mut s) } != 0) { return (6 << 30, 16 << 30); }
        ((s.f_bavail as u64 * s.f_frsize as u64).min(64 << 30), (s.f_blocks as u64 * s.f_frsize as u64).min(128 << 30))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// What had to move from memory to the disk is there after the next start, too; what nothing leads to is not.
    #[test]
    fn a_cache_that_is_half_on_the_disk() {
        let _alone = crate::ahead::tests::ALONE.lock();
        let t = std::env::temp_dir().join(format!("tinydroid-cache-{}", std::process::id()));
        let at = |n: &str| t.join(n).to_str().unwrap().to_string();
        let (c, stray) = ("/data/user/0/a.b/cache", at("disk/data/user/0/a.b/cache/apk/stray"));
        for d in [at("ram"), at("disk/data/user/0/a.b/cache")] { std::fs::create_dir_all(d).unwrap(); }
        // (the folder that it finds for itself is not needed)
        let start = || { let mut f = HostFs::new("/", &at("disk")); f.most = 4000; let own = std::mem::replace(&mut f.ram, at("ram")); if !own.is_empty() { let _ = std::fs::remove_dir_all(own); } f };
        let mut f = start();
        f.mkdir(&format!("{c}/apk")).unwrap();
        for i in 0..9u8 { let h = f.open(&format!("{c}/apk/{i}"), O_CREAT | 1, 0o600).unwrap(); f.write(h, 0, &[i; 1000]).unwrap(); f.close(h); }
        let moved = |t: &str| (0..9).filter(|i| std::fs::read_link(format!("{t}{c}/apk/{i}")).is_ok()).count();
        assert!(moved(&at("ram")) > 3, "{}", moved(&at("ram")));
        for _ in 0..2 {
            std::fs::write(&stray, "x").unwrap();
            let mut f = start();
            for i in 0..9u8 { let h = f.open(&format!("{c}/apk/{i}"), 0, 0).unwrap(); let mut b = [99; 2000]; assert_eq!(f.read(h, 0, &mut b), Ok(1000)); assert!(b[..1000].iter().all(|x| *x == i)); f.close(h); }
            assert!(!std::path::Path::new(&stray).exists());
        }
        std::fs::remove_dir_all(&t).unwrap();
    }
}
