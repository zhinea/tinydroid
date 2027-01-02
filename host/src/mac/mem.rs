//! The memory calls of Linux on macOS. Apps have pages of 4 KiB, and those on Apple silicon have 16. So a page of the system, a sheet, can hold pages that the app has
//! mapped in different ways: one of a file, one of another file, one that nobody may write to. Such a sheet is memory of its own, with copies of what belongs there, and may
//! be used in every way that one of its pages may be. An app is allowed a little more than it asked for, never less.
//!
//! Where a mapping has sheets for itself, and a file lies the same way in memory as on the disk, macOS maps the file.
use std::collections::{BTreeMap, HashSet};
use std::ffi::c_int;
use std::sync::atomic::*;
use std::sync::{Arc, Mutex};
const PAGE: usize = 4096;
const SHEET: usize = if cfg!(target_arch = "x86_64") { PAGE } else { 16384 };
extern "C" {
    static mach_task_self_: u32;
    fn mach_vm_remap(to: u32, at: *mut u64, n: u64, mask: u64, flags: c_int, from: u32, src: u64, copy: c_int, cur: *mut c_int, max: *mut c_int, inherit: c_int) -> c_int;
    fn mach_vm_copy(t: u32, from: u64, n: u64, to: u64) -> c_int;
    fn mach_vm_read_overwrite(t: u32, from: u64, n: u64, to: u64, got: *mut u64) -> c_int;
    fn mach_vm_region(t: u32, at: *mut u64, n: *mut u64, flavor: c_int, info: *mut c_int, count: *mut u32, name: *mut u32) -> c_int;
    fn malloc_zone_pressure_relief(z: *mut u8, n: usize) -> usize;
}
fn last() -> i32 { super::sys::linux(std::io::Error::last_os_error().raw_os_error().unwrap_or(5)) }
fn up(n: usize) -> usize { n.next_multiple_of(PAGE) }
fn over(n: usize) -> usize { n.next_multiple_of(SHEET) }
fn down(n: usize) -> usize { n & !(SHEET - 1) }

/// A handle of our own on a file, for as long as something of it is mapped
struct File(i32);
impl Drop for File { fn drop(&mut self) { unsafe { libc::close(self.0); } } }
/// `file`: what is at the beginning of it. `clean`: nobody could write to it, so the file still has it
#[derive(Clone)]
struct M { end: usize, prot: i32, clean: bool, shared: bool, file: Option<(Arc<File>, u64)> }
#[derive(Default)]
struct Maps { m: BTreeMap<usize, M>, /* sheets that are memory of their own already, with pages of several mappings */ mixed: HashSet<usize>, /* the place of the guest: free parts, and up to where it has been used */ free: BTreeMap<usize, usize>, top: usize }
static MAPS: Mutex<Option<Maps>> = Mutex::new(None);
fn with<T>(f: impl FnOnce(&mut Maps) -> T) -> T { f(MAPS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(Maps::default)) }

// ---- the system ----
unsafe fn sys(a: usize, n: usize, prot: i32, flags: i32, fd: i32, off: u64) -> Result<usize, i32> { let p = libc::mmap(a as *mut _, n, prot, flags, fd, off as i64); if p == libc::MAP_FAILED { Err(last()) } else { Ok(p as usize) } }
const NEW: i32 = libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_NORESERVE;
/// Memory without contents takes this place, whatever is there.
fn blank(a: usize, n: usize, prot: i32) { if n > 0 && unsafe { sys(a, n, prot, NEW | libc::MAP_FIXED, -1, 0) }.is_err() { super::page::die("no memory for an app\n"); } }
/// Address space where nobody may do anything yet; 0: there is none
pub fn low(n: usize) -> usize { unsafe { sys(0, over(n), 0, NEW, -1, 0) }.unwrap_or(0) }
/// Exactly there, if nothing is there
fn exactly(a: usize, n: usize) -> bool { match unsafe { sys(a, n, 0, NEW, -1, 0) } { Ok(p) if p == a => true, Ok(p) => { unsafe { libc::munmap(p as *mut _, n); } false } Err(_) => false } }
/// What the file has there; where it has nothing (more) the memory stays as it is.
fn read(f: &File, mut off: u64, mut a: usize, e: usize) { while a < e { let k = unsafe { libc::pread(f.0, a as *mut _, e - a, off as i64) }; if k <= 0 { return; } a += k as usize; off += k as u64; } }

// ---- one place for all mappings of the guest ----
const ARENA: usize = 1 << 30;
static LO: AtomicUsize = AtomicUsize::new(0);
static TOP: AtomicUsize = AtomicUsize::new(0);
/// Its address, and how many of its pages have been used
pub fn arena() -> (usize, usize) { with(|t| { place(t); }); let l = LO.load(Ordering::Relaxed); (l, TOP.load(Ordering::Relaxed).saturating_sub(l) / PAGE) }
fn place(t: &mut Maps) -> usize { if t.top == 0 { t.top = low(ARENA); LO.store(t.top, Ordering::Relaxed); TOP.store(t.top, Ordering::Relaxed); } LO.load(Ordering::Relaxed) }
/// (nothing is packed here: cold.rs)
pub fn cage() -> (usize, usize) { (0, 0) }
fn inside(a: usize) -> bool { let l = LO.load(Ordering::Relaxed); l != 0 && a >= l && a - l < ARENA }

impl Maps {
    /// Address space for n bytes, whole sheets
    fn find(&mut self, n: usize) -> Option<usize> {
        let lo = place(self);
        if lo != 0 {
            if let Some((a, l)) = self.free.iter().find(|x| *x.1 >= n).map(|x| (*x.0, *x.1)) { self.free.remove(&a); if l > n { self.free.insert(a + n, l - n); } return Some(a); }
            if self.top + n <= lo + ARENA { self.top += n; TOP.store(self.top, Ordering::Relaxed); return Some(self.top - n); }
        }
        match low(n) { 0 => None, p => Some(p) }
    }
    /// Nobody has anything in these sheets any more.
    fn leave(&mut self, a: usize, n: usize) {
        self.pure(a, a + n);
        if !inside(a) { unsafe { libc::munmap(a as *mut _, n); } return; }
        blank(a, n, 0);
        let (mut a, mut n) = (a, n);
        if let Some(l) = self.free.remove(&(a + n)) { n += l; }
        if let Some((b, l)) = self.free.range(..a).next_back().map(|x| (*x.0, *x.1)) { if b + l == a { self.free.remove(&b); a = b; n += l; } }
        self.free.insert(a, n);
    }
    /// The sheets in [a, e) are not mixed any more.
    fn pure(&mut self, a: usize, e: usize) { if self.mixed.is_empty() { return; } if (e - a) / SHEET > self.mixed.len() { self.mixed.retain(|s| *s < a || *s >= e); } else { for s in (a..e).step_by(SHEET) { self.mixed.remove(&s); } } }
    /// What is mapped in [a, e), as it is in the table
    fn within(&self, a: usize, e: usize) -> impl Iterator<Item = (usize, &M)> { self.m.range(..=a).next_back().into_iter().chain(self.m.range(a + 1..e.max(a + 1))).filter(move |(k, m)| m.end > a && **k < e).map(|(k, m)| (*k, m)) }
    /// Cut [a, e) out of the table; the pieces that were inside are returned.
    fn carve(&mut self, a: usize, e: usize) -> Vec<(usize, M)> {
        let ks: Vec<usize> = self.within(a, e).map(|x| x.0).collect();
        let mut o = vec![];
        for k in ks {
            let m = self.m.remove(&k).unwrap();
            let at = |p: usize, end: usize| M { end, file: m.file.as_ref().map(|(f, o)| (f.clone(), o + (p - k) as u64)), ..m.clone() };
            if k < a { self.m.insert(k, at(k, a)); }
            if m.end > e { self.m.insert(e, at(e, m.end)); }
            o.push((k.max(a), at(k.max(a), m.end.min(e))));
        }
        o
    }
    fn covers(&self, a: usize, e: usize) -> bool { let mut at = a; for (k, m) in self.within(a, e) { if k > at { break; } at = m.end; if at >= e { break; } } at >= e }
    /// Does somebody have a page in the sheet at `s` that is not in [a, e)?
    fn others(&self, s: usize, a: usize, e: usize) -> bool { self.within(s, s + SHEET).any(|(k, m)| k.max(s) < a || m.end.min(s + SHEET) > e) }
    /// What may be done with the sheets of [a, e) is what may be done with any of their pages.
    fn allow(&self, a: usize, e: usize) {
        let (mut s, e) = (down(a), over(e));
        // runs that want the same go to the system in one piece
        let mut run = (s, s, -1);
        let mut put = |a: usize, e: usize, p: i32| { if run.2 == p && run.1 == a { run.1 = e; } else { if run.2 >= 0 && run.1 > run.0 { unsafe { libc::mprotect(run.0 as *mut _, run.1 - run.0, run.2); } } run = (a, e, p); } };
        while s < e {
            let first = self.within(s, s + 1).next().map(|(_, m)| (m.end, m.prot));
            if let Some((end, p)) = first { let q = down(end.min(e)); if q > s { put(s, q, p); s = q; continue; } }
            let mut l = self.within(s, s + SHEET).peekable();
            // (what belongs to nobody stays as it is)
            if l.peek().is_some() { let p = l.fold(0, |p, (_, m)| p | m.prot); put(s, s + SHEET, p); }
            s += SHEET;
        }
        put(0, 0, -2);
    }
    /// The sheet at `s` becomes memory of its own that can be written to, with the same contents.
    fn mix(&mut self, s: usize) {
        if !self.mixed.insert(s) { unsafe { libc::mprotect(s as *mut _, SHEET, 3); } return; }
        // others may look at their pages in the meantime: it is made elsewhere, and takes the place in one go
        unsafe {
            let Ok(t) = sys(0, SHEET, 3, NEW, -1, 0) else { super::page::die("no memory for an app\n") };
            libc::mprotect(s as *mut _, SHEET, 1);
            // (a file may end before the sheet does: the system says so, and nobody falls)
            for p in (0..SHEET).step_by(PAGE) { let mut n = 0; mach_vm_read_overwrite(mach_task_self_, (s + p) as u64, PAGE as u64, (t + p) as u64, &mut n); }
            let (mut a, mut c, mut m) = (s as u64, 0, 0);
            if mach_vm_remap(mach_task_self_, &mut a, SHEET as u64, 0, 0x4000, mach_task_self_, t as u64, 0, &mut c, &mut m, 1) != 0 { super::page::die("no memory for an app\n"); }
            libc::munmap(t as *mut _, SHEET);
            libc::mprotect(s as *mut _, SHEET, 3);
        }
    }
    /// [a, e), which is a part of one mapping, is as it was at the beginning: zeros, or the file.
    fn fresh(&mut self, a: usize, e: usize) -> Result<(), i32> {
        let m = { let (k, m) = self.within(a, a + 1).next().unwrap(); M { file: m.file.as_ref().map(|(f, o)| (f.clone(), o + (a - k) as u64)), ..m.clone() } };
        // the sheets that it has for itself
        let lo = if self.others(down(a), a, e) { over(a + 1) } else { down(a) };
        let hi = if self.others(down(e - 1), a, e) { down(e - 1) } else { over(e) };
        let same = m.file.as_ref().is_some_and(|(_, o)| *o as usize % SHEET == a % SHEET);
        // what is written has to come to the file
        if m.shared && !m.clean && m.file.is_some() && (!same || lo > a || hi < e) { return Err(19); }
        if lo < hi {
            match &m.file {
                Some((f, o)) if same => { unsafe { sys(lo, hi - lo, m.prot & 3, libc::MAP_FIXED | if m.shared { libc::MAP_SHARED } else { libc::MAP_PRIVATE }, f.0, *o + lo as u64 - a as u64)?; } if m.clean { unsafe { libc::madvise(lo as *mut _, hi - lo, libc::MADV_RANDOM); } } }
                _ => blank(lo, hi - lo, 3),
            }
            self.pure(lo, hi);
        }
        let ends = if lo < hi { [(a, lo.max(a)), (hi.min(e), e)] } else { [(a, e), (e, e)] };
        for (p, q) in ends {
            let mut p = p;
            while p < q {
                let n = (down(p) + SHEET).min(q);
                self.mix(down(p));
                unsafe { std::ptr::write_bytes(p as *mut u8, 0, n - p); }
                if let Some((f, o)) = &m.file { read(f, o + (p - a) as u64, p, n); }
                p = n;
            }
        }
        if let (Some((f, o)), true, false) = (&m.file, lo < hi, same) { let p = lo.max(a); read(f, o + (p - a) as u64, p, hi.min(e)); }
        Ok(())
    }
    /// Sheets of these pieces in which nobody has anything any more are free.
    fn sweep(&mut self, l: &[(usize, usize)]) {
        let (mut at, mut run) = (0, (0, 0));
        for &(a, e) in l {
            let mut s = down(a).max(at);
            let e = over(e);
            while s < e {
                let next = self.within(s, e).next().map(|(k, _)| down(k.max(s)));
                match next {
                    Some(k) if k == s => s += SHEET,
                    k => { let q = k.unwrap_or(e); if run.1 == s { run.1 = q; } else { if run.1 > run.0 { self.leave(run.0, run.1 - run.0); } run = (s, q); } s = q; }
                }
            }
            at = at.max(e);
        }
        if run.1 > run.0 { self.leave(run.0, run.1 - run.0); }
    }
}

// ---- the calls of the guest ----
pub fn mmap(a: u64, n: usize, prot: i32, flags: i32, fd: Option<i32>, off: u64) -> Result<u64, i32> {
    let (a, n, prot, fixed) = (a as usize, up(n), prot & 3, flags & 0x10_0010 != 0);
    if n == 0 || off as usize % PAGE != 0 || fixed && a % PAGE != 0 { return Err(22); }
    let file = match fd { Some(f) => Some((Arc::new(File(unsafe { libc::fcntl(f, libc::F_DUPFD_CLOEXEC, 0) })), off)), None => None };
    if file.as_ref().is_some_and(|f| f.0.0 < 0) { return Err(last()); }
    // (what is private does not see what others write to the file later, also if nobody can write to it here)
    let shared = flags & 3 == 1;
    let clean = fd.is_some_and(|f| prot & 2 == 0 && (!shared || unsafe { libc::fcntl(f, libc::F_GETFL) } & 3 == 0));
    let m = |end: usize| M { end, prot, clean, shared, file: file.clone() };
    with(|t| {
        if !fixed {
            // it lies as in the file
            let skip = off as usize % SHEET * file.is_some() as usize;
            let p = t.find(over(n + skip)).ok_or(12)?;
            t.m.insert(p + skip, m(p + skip + n));
            if let Err(e) = t.fresh(p + skip, p + skip + n) { t.m.remove(&(p + skip)); t.leave(p, over(n + skip)); return Err(e); }
            t.allow(p + skip, p + skip + n);
            return Ok((p + skip) as u64);
        }
        // a fixed address must lie in what the guest has, or in empty space
        if flags & 0x10 == 0 || !t.covers(a, a + n) {
            if t.within(a, a + n).next().is_some() { return Err(17); }
            // the ends may lie in sheets that are ours already
            let (mut lo, mut hi) = (down(a), over(a + n));
            if t.within(lo, lo + SHEET).next().is_some() { lo += SHEET; }
            if hi > lo && t.within(hi - SHEET, hi).next().is_some() { hi -= SHEET; }
            if lo < hi && !exactly(lo, hi - lo) { return Err(17); }
        }
        let old = t.carve(a, a + n);
        t.m.insert(a, m(a + n));
        if let Err(e) = t.fresh(a, a + n) {
            t.m.remove(&a);
            for (k, m) in old { t.m.insert(k, m); }
            t.allow(a, a + n);
            return Err(e);
        }
        t.allow(a, a + n);
        Ok(a as u64)
    })
}
pub fn munmap(a: u64, n: usize) {
    if n == 0 { return; }
    let (a, e) = (a as usize, a as usize + up(n));
    with(|t| { let l: Vec<_> = t.carve(a, e).into_iter().map(|(k, m)| (k, m.end)).collect(); t.sweep(&l); t.allow(a, e); })
}
/// Is all of [a, e) memory that the guest has mapped itself? Nothing else may be changed by it.
pub fn mprotect(a: u64, n: usize, p: i32) {
    let (a, e, p) = (a as usize, a as usize + up(n), p & 3);
    if a >= e { return; }
    with(|t| {
        if !t.covers(a, e) { eprintln!("mprotect of memory that is not the guest's: {a:x} {n:x}"); return; }
        for (k, m) in t.carve(a, e) { t.m.insert(k, M { prot: p, clean: m.clean && p & 2 == 0, ..m }); }
        t.allow(a, e);
    })
}
/// The contents of n bytes go to another place that can be written to.
fn carry(t: &Maps, a: usize, n: usize, to: usize) {
    for (k, m) in t.within(a, a + n) {
        if m.prot == 0 && m.clean { continue; }
        let (p, e) = (k.max(a), m.end.min(a + n));
        let q = to + (p - a);
        unsafe {
            if m.prot & 1 == 0 { libc::mprotect(down(p) as *mut _, over(e) - down(p), 3); }
            // whole sheets are not looked at: those without contents have none there, either
            let (lo, hi) = (over(p).min(e), down(e));
            if q % SHEET == p % SHEET && lo < hi && mach_vm_copy(mach_task_self_, lo as u64, (hi - lo) as u64, (q + lo - p) as u64) == 0 {
                std::ptr::copy_nonoverlapping(p as *const u8, q as *mut u8, lo - p);
                std::ptr::copy_nonoverlapping(hi as *const u8, (q + hi - p) as *mut u8, e - hi);
            } else { std::ptr::copy_nonoverlapping(p as *const u8, q as *mut u8, e - p); }
        }
    }
}
pub fn mremap(a: u64, o: usize, n: usize, f: i32) -> Result<u64, i32> {
    let (x, o, n) = (a as usize, up(o), up(n));
    if n == 0 { return Err(22); }
    if n <= o { munmap((x + n) as u64, o - n); return Ok(a); }
    if f & 1 == 0 { return Err(12); }
    moved(x, o, n, None)
}
pub fn move_to(a: u64, o: usize, n: usize, to: u64) -> Result<u64, i32> { moved(a as usize, up(o), up(n), Some(to)) }
fn moved(x: usize, o: usize, n: usize, to: Option<u64>) -> Result<u64, i32> {
    let (k, m) = with(|t| t.within(x, x + 1).next().map(|(k, m)| (k, m.clone()))).ok_or(14)?;
    let fixed = if to.is_some() { 0x10 } else { 0 };
    // what is shared with a file is there by itself, and so is what nobody could write to
    let whole = m.file.is_some() && (m.shared || m.clean);
    let p = match &m.file { Some((f, off)) if whole => mmap(to.unwrap_or(0), n, m.prot, fixed | if m.shared { 1 } else { 2 }, Some(f.0), off + (x - k) as u64)?, _ => mmap(to.unwrap_or(0), n, 3, fixed | 0x22, None, 0)? };
    if !whole { with(|t| carry(t, x, o.min(n), p as usize)); if m.prot != 3 { mprotect(p, n, m.prot); } }
    munmap(x as u64, o);
    Ok(p)
}
/// 4 and 8: the contents are not needed any more, and whoever looks finds zeros, or the file. The rest is a matter of speed.
pub fn madvise(a: u64, n: usize, k: i32) {
    let (a, e) = (a as usize, a as usize + up(n));
    if !matches!(k, 4 | 8) || a >= e { return; }
    with(|t| {
        if !t.covers(a, e) { return; }
        let l: Vec<_> = t.within(a, e).filter(|(_, m)| !m.clean && !(m.shared && m.file.is_some())).map(|(k, m)| (k.max(a), m.end.min(e))).collect();
        for (p, q) in l { let _ = t.fresh(p, q); t.allow(p, q); }
    })
}
/// Whole pages as zeros by dropping them; false if something else lives there.
pub fn zero(a: u64, n: usize) -> bool {
    let (p, e) = (a as usize, a as usize + n);
    if n == 0 || p % PAGE != 0 || n % PAGE != 0 || !with(|t| t.covers(p, e) && t.within(p, e).all(|(_, m)| m.file.is_none())) { return false; }
    madvise(a, n, 4);
    true
}
/// Has the guest said that it may read this memory, or write to it? Its pages that share one of ours can all be used like the freest of them, so nothing falls there.
/// Memory that is not from here is nobody's business.
pub fn may(a: u64, n: usize, into: bool) -> bool {
    let (a, e) = (a as usize, (a as usize).saturating_add(n));
    with(|t| t.within(a, e).all(|(_, m)| if into { m.prot & 2 != 0 } else { m.prot != 0 }) && (!inside(a) || t.covers(a, e)))
}
/// Is there memory of any kind?
pub fn mapped(a: u64, n: usize) -> bool {
    let (mut p, e) = (a, a + n.max(1) as u64);
    while p < e {
        let (mut at, mut l, mut i, mut c, mut o) = (p, 0u64, [0i32; 9], 9u32, 0u32);
        if unsafe { mach_vm_region(mach_task_self_, &mut at, &mut l, 9, i.as_mut_ptr(), &mut c, &mut o) } != 0 || at > p { return false; }
        p = at + l;
    }
    true
}
/// What macOS can read again from files it takes back by itself, and it does not count as ours. What is free in the program's heap goes back.
pub fn reclaim(deep: bool, _most: u64) -> (usize, usize, bool) { (0, if deep { unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) } } else { 0 }, true) }
/// (so nobody has to know which memory is a file)
pub fn note(_a: usize, _n: usize) {}
pub fn forgotten(_a: usize, _n: usize) {}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(name: &str, b: &[u8]) -> (std::path::PathBuf, std::fs::File) { let p = std::env::temp_dir().join(format!("tinydroid-{name}-{}", std::process::id())); std::fs::write(&p, b).unwrap(); let f = std::fs::OpenOptions::new().read(true).write(true).open(&p).unwrap(); (p, f) }
    fn at(a: u64) -> &'static mut u8 { unsafe { &mut *(a as *mut u8) } }
    fn page(k: usize) -> u64 { (k * PAGE) as u64 }
    /// One test at a time: what one of them has given back another one may get, while the first still tries what happens there.
    static ALONE: Mutex<()> = Mutex::new(());
    fn alone() -> std::sync::MutexGuard<'static, ()> { ALONE.lock().unwrap_or_else(|e| e.into_inner()) }
    /// As the linker of Android does it: a place for all of a library, then its parts from a file, which lie closer together than the pages of this computer.
    #[test]
    fn a_library() {
        let _one = alone();
        use std::os::fd::AsRawFd;
        let b: Vec<u8> = (0..12 * PAGE).map(|k| (k / PAGE + 1) as u8).collect();
        let (p, f) = file("library", &b);
        let fd = Some(f.as_raw_fd());
        let a = mmap(0, 16 * PAGE, 0, 0x22, None, 0).unwrap();
        assert_eq!(mmap(a, 5 * PAGE, 1, 0x12, fd, 0), Ok(a));
        // lies one page further in memory than in the file
        assert_eq!(mmap(a + page(6), 3 * PAGE, 3, 0x12, fd, page(5)), Ok(a + page(6)));
        assert_eq!(mmap(a + page(9), 2 * PAGE, 3, 0x32, None, 0), Ok(a + page(9)));
        for k in 0..5 { assert_eq!(*at(a + page(k)), k as u8 + 1); }
        for k in 6..9 { assert_eq!(*at(a + page(k)), k as u8); }
        for k in 9..11 { assert_eq!(*at(a + page(k)), 0); *at(a + page(k) + 9) = 77; }
        *at(a + page(6)) = 99;
        assert!(may(a + page(6), 3 * PAGE, true));
        mprotect(a + page(6), PAGE, 1);
        // the page behind it lies in the same one of ours
        assert!(!may(a + page(6) + 8, 16, true) && may(a + page(6), PAGE, false) && !may(a + page(7) - 8, 16, true) && may(a + page(7), 16, true) && !may(a + page(5), 1, false));
        assert_eq!((*at(a + page(6)), *at(a + page(4)), *at(a + page(9) + 9)), (99, 5, 77));
        // the file has not changed
        assert_eq!(std::fs::read(&p).unwrap(), b);
        munmap(a, 16 * PAGE);
        std::fs::remove_file(p).unwrap();
    }
    /// What is written to a shared mapping is in the file, also from a place that is no multiple of 16 KiB; and what comes to the file is there.
    #[test]
    fn a_shared_file() {
        let _one = alone();
        use std::os::fd::AsRawFd;
        use std::os::unix::fs::FileExt;
        let (p, f) = file("shared", &vec![1; 9 * PAGE]);
        let a = mmap(0, 4 * PAGE, 3, 1, Some(f.as_raw_fd()), page(3)).unwrap();
        *at(a + 5) = 42;
        f.write_all_at(&[43], page(4)).unwrap();
        assert_eq!((std::fs::read(&p).unwrap()[3 * PAGE + 5], *at(a + page(1))), (42, 43));
        // somebody else, who may only read it, sees that as well
        let r = std::fs::File::open(&p).unwrap();
        let c = mmap(0, 4 * PAGE, 1, 1, Some(r.as_raw_fd()), page(3)).unwrap();
        *at(a + 6) = 45;
        assert_eq!(*at(c + 6), 45);
        munmap(c, 4 * PAGE);
        let b = mremap(a, 4 * PAGE, 6 * PAGE, 1).unwrap();
        *at(b + page(5)) = 44;
        assert_eq!((*at(b + 5), std::fs::read(&p).unwrap()[8 * PAGE]), (42, 44));
        munmap(b, 6 * PAGE);
        std::fs::remove_file(p).unwrap();
    }
    /// Random calls, and a list that says what has to be in each page.
    #[test]
    fn pages_of_all_kinds() {
        let _one = alone();
        const N: usize = 40;
        let mut x = 88172645463325252u64;
        let mut r = |n: usize| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 20) as usize % n };
        let a = mmap(0, N * PAGE, 3, 0x22, None, 0).unwrap();
        // None: nothing is there. Contents, and may one write to it?
        let mut l = vec![Some((0u8, true)); N];
        for turn in 0..6000 {
            let k = r(N);
            let n = 1 + r((N - k).min(9));
            let p = a + page(k);
            match r(7) {
                0 => { munmap(p, n * PAGE); l[k..k + n].fill(None); }
                1 | 2 => { let there = l[k..k + n].iter().all(|x| x.is_some()); let w = r(2) == 0; if there { assert_eq!(mmap(p, n * PAGE, if w { 3 } else { 1 }, 0x32, None, 0), Ok(p)); l[k..k + n].fill(Some((0, w))); } }
                3 => if l[k..k + n].iter().all(|x| x.is_some()) { let w = r(2) == 0; mprotect(p, n * PAGE, if w { 3 } else { 1 }); for x in &mut l[k..k + n] { x.as_mut().unwrap().1 = w; } }
                4 => if l[k..k + n].iter().all(|x| x.is_some()) { madvise(p, n * PAGE, 4); for x in &mut l[k..k + n] { x.as_mut().unwrap().0 = 0; } }
                5 => if l[k..k + n].iter().all(|x| x.is_some()) && r(4) == 0 {
                    // there and back
                    let b = mremap(p, n * PAGE, (n + 3) * PAGE, 1).unwrap();
                    for i in 0..n { assert_eq!(*at(b + page(i) + 100), l[k + i].unwrap().0, "turn {turn}, page {i} after it moved"); }
                    munmap(b, (n + 3) * PAGE);
                    l[k..k + n].fill(None);
                }
                _ => for i in k..k + n { if let Some((v, true)) = &mut l[i] { *v = r(255) as u8; *at(a + page(i) + 100) = *v; } }
            }
            // somebody else may have taken what is free, but not what is ours
            for (i, x) in l.iter().enumerate() { if let Some((v, _)) = x { assert_eq!(*at(a + page(i) + 100), *v, "turn {turn}, page {i}"); } }
            if l.iter().all(|x| x.is_none()) { break; }
            if turn % 40 == 39 { for i in 0..N { if l[i].is_none() && mmap(a + page(i), PAGE, 3, 0x10_0022, None, 0) == Ok(a + page(i)) { l[i] = Some((0, true)); } } }
        }
        munmap(a, N * PAGE);
    }
}
