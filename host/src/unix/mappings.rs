//! Linux guest mappings and cold page accounting.
use std::collections::BTreeMap;

/// What is mapped where, so that memory can be given back without losing data.
#[derive(Clone, Copy)]
pub(super) struct M { pub end: usize, pub anon: bool, pub clean: bool, pub prot: i32, pub private: bool }
pub(super) static MAPS: std::sync::Mutex<BTreeMap<usize, M>> = std::sync::Mutex::new(BTreeMap::new());
/// Those of them that `reclaim` drops: where, up to where, and does it have to ask for each page whether somebody wrote to it? The table above has thousands
/// of entries all over the heap, most of them stacks, and nobody is to go through it several times a second. Made anew when a mapping of a file came, went or changed.
static FILES: std::sync::Mutex<Vec<(usize, usize, bool)>> = std::sync::Mutex::new(Vec::new());
static STALE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub(super) fn stale() { STALE.store(true, std::sync::atomic::Ordering::Relaxed); }
/// Cut [a, e) out of the table; the pieces that were inside are returned.
pub(super) fn carve(t: &mut BTreeMap<usize, M>, a: usize, e: usize) -> Vec<(usize, M)> {
    let mut o = vec![];
    let ks: Vec<usize> = t.range(..a).next_back().map(|x| *x.0).into_iter().chain(t.range(a..e).map(|x| *x.0)).collect();
    for k in ks {
        let m = t[&k];
        if m.end <= a { continue; }
        if !m.anon { stale(); }
        t.remove(&k);
        if k < a { t.insert(k, M { end: a, ..m }); }
        if m.end > e { t.insert(e, m); }
        o.push((k.max(a), M { end: m.end.min(e), ..m }));
    }
    o
}
pub(super) fn up(n: usize) -> usize { (n + 4095) & !4095 }

// ---- one place for all mappings of the guest, so that cold.rs can keep a table of their pages ----
const ARENA: usize = 1 << 30;
struct Arena { lo: usize, top: usize, free: BTreeMap<usize, usize> }
static PLACE: std::sync::Mutex<Arena> = std::sync::Mutex::new(Arena { lo: 0, top: 0, free: BTreeMap::new() });
static LO: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static TOP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Its address, and how many of its pages have been used
pub fn arena() -> (usize, usize) {
    use std::sync::atomic::Ordering::Relaxed;
    if LO.load(Relaxed) == 0 { let p = unsafe { libc::mmap(std::ptr::null_mut(), ARENA, 0, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE, -1, 0) }; if p != libc::MAP_FAILED { LO.store(p as usize, Relaxed); TOP.store(p as usize, Relaxed); let mut t = PLACE.lock().unwrap(); t.lo = p as usize; t.top = t.lo; } }
    (LO.load(Relaxed), (TOP.load(Relaxed) - LO.load(Relaxed)) / 4096)
}
pub(super) fn inside(a: usize) -> bool { let l = LO.load(std::sync::atomic::Ordering::Relaxed); l != 0 && a >= l && a - l < ARENA }
/// Whoever wants to write its pointers with 32 bits (Dart, and so everything made with Flutter, and V8) reserves some gigabytes at once, more than there is
/// room for in the arena, and maps its heap piece by piece in there, from the start on. Where the first such place is, and how far it has been used:
/// cold.rs looks after that, too. Its first gigabyte, but no phone has more for one app.
static CAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CAGED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn cage() -> (usize, usize) { use std::sync::atomic::Ordering::Relaxed; let l = CAGE.load(Relaxed); (l, CAGED.load(Relaxed).saturating_sub(l) / 4096) }
/// [a, e) is about to be used. Is it the first piece of such a place?
pub(super) fn enter(a: usize, e: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    if inside(a) { return; }
    if CAGE.load(Relaxed) == 0 {
        let t = MAPS.lock().unwrap();
        match t.range(..=a).next_back() { Some((k, m)) if m.end >= e && m.end - k >= ARENA && m.anon && m.private && m.prot == 0 => { CAGED.store(*k, Relaxed); CAGE.store(*k, Relaxed); } _ => return }
    }
    if caged(a) { CAGED.fetch_max(e.min(CAGE.load(Relaxed) + ARENA), Relaxed); }
}
pub(super) fn caged(a: usize) -> bool { let l = CAGE.load(std::sync::atomic::Ordering::Relaxed); l != 0 && a >= l && a - l < ARENA }
/// Does cold.rs look after this address?
pub(super) fn kept(a: usize) -> bool { inside(a) || caged(a) }
/// Address space for n bytes; None if there is no room for them, then the kernel chooses.
pub(super) fn find(n: usize) -> Option<usize> {
    arena();
    let mut t = PLACE.lock().unwrap();
    if t.lo == 0 { return None; }
    if let Some((a, l)) = t.free.iter().find(|x| *x.1 >= n).map(|x| (*x.0, *x.1)) { t.free.remove(&a); if l > n { t.free.insert(a + n, l - n); } return Some(a); }
    if t.top + n > t.lo + ARENA { return None; }
    t.top += n;
    TOP.store(t.top, std::sync::atomic::Ordering::Relaxed);
    Some(t.top - n)
}
/// Nothing is mapped at [a, a + n) any more; the place stays ours.
pub(super) fn leave(a: usize, n: usize) {
    unsafe { libc::mmap(a as *mut _, n, 0, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE | libc::MAP_FIXED, -1, 0); }
    let mut t = PLACE.lock().unwrap();
    let (mut a, mut n) = (a, n);
    if let Some(l) = t.free.remove(&(a + n)) { n += l; }
    if let Some((b, l)) = t.free.range(..a).next_back().map(|x| (*x.0, *x.1)) { if b + l == a { t.free.remove(&b); a = b; n += l; } }
    t.free.insert(a, n);
}
pub(super) fn put(a: usize, n: usize, m: Option<M>) { let mut t = MAPS.lock().unwrap(); let e = a + up(n); carve(&mut t, a, e); if let Some(m) = m { if !m.anon { stale(); } t.insert(a, M { end: e, ..m }); } }
/// Remember a read-only file mapping.
pub fn note(a: usize, n: usize) { put(a, n, Some(M { end: 0, anon: false, clean: true, prot: 1, private: true })); }
pub fn is_file(d: &[u8]) -> bool { let a = d.as_ptr() as usize; let t = MAPS.lock().unwrap(); let r = t.range(..=a).next_back().map_or(false, |x| x.1.clean && a + d.len() <= x.1.end); r }
#[cfg(feature = "lazy")]
pub static WATCH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Hide a mapping until somebody announces what he reads.
#[cfg(feature = "lazy")]
pub fn hide(a: usize, n: usize) {
    if a & 0xfff != 0 { return; }
    unsafe { libc::mprotect(a as *mut _, up(n), 0); }
    tinydroid_core::mem::add(a, n, a as u32, |_, o, p, n| { if WATCH.load(std::sync::atomic::Ordering::Relaxed) == p as usize - o as usize { eprintln!("FILL {o:x}\n{}", std::backtrace::Backtrace::force_capture()); } unsafe { libc::mprotect(p as *mut _, up(n), 1); } });
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| unsafe {
        extern "C" fn bad(_: i32, i: *mut libc::siginfo_t, _: *mut libc::c_void) { eprintln!("SIGSEGV at {:p}\n{}", unsafe { (*i).si_addr() }, std::backtrace::Backtrace::force_capture()); std::process::exit(139); }
        let mut s: libc::sigaction = std::mem::zeroed();
        s.sa_sigaction = bad as *const () as usize;
        s.sa_flags = libc::SA_SIGINFO;
        libc::sigaction(libc::SIGSEGV, &s, std::ptr::null_mut());
    });
}
/// Drop what can be read again from a file and, if `deep`, pages that hold only zeros and what is free in the program's heap.
/// The first is done in parts of about `most` ns: a hundred megabytes of them take longer than a picture may. The second goes through lists that lie all over the heap.
/// Returns (file bytes unmapped, zero bytes released), and whether that was all of it: if not the next call goes on.
pub fn reclaim(deep: bool, most: u64) -> (usize, usize, bool) {
    // Where the last call stopped
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let from = NEXT.swap(0, std::sync::atomic::Ordering::Relaxed);
    let began = std::time::Instant::now();
    let late = |p: usize| { let l = most != u64::MAX && began.elapsed().as_nanos() as u64 >= most; if l { NEXT.store(p, std::sync::atomic::Ordering::Relaxed); } l };
    // what somebody could write to between a look and the end of a page is only for quiet moments (hands.rs)
    let alone = tinydroid_core::hands::alone();
    let t = MAPS.lock().unwrap();
    let (mut f, mut z) = (0, 0);
    let mut inc = vec![0u8; 4096];
    let mut l = FILES.lock().unwrap();
    if STALE.swap(false, std::sync::atomic::Ordering::Relaxed) {
        l.clear();
        for (&a, m) in t.iter().filter(|x| !x.1.anon) {
            // what the app shares with its file is still there when our pages go
            let ask = !m.clean && m.private;
            match l.last_mut() { Some(x) if x.1 == a && x.2 == ask => x.1 = m.end, _ => l.push((a, m.end, ask)) }
        }
        l.shrink_to_fit();
    }
    for &(a, e, ask) in l.iter() {
        if e <= from { continue; }
        let mut p = a.max(from);
        if !ask {
            while p < e { let n = (e - p).min(2 << 20); unsafe { libc::madvise(p as *mut _, n, libc::MADV_DONTNEED); } f += n; p += n; if late(p) { return (f, 0, false); } }
            continue;
        }
        if !alone { continue; }
        // An app may map a file so that it could write to it, and only read it, fifteen megabytes of packed libraries for example.
        // What nobody has written to is still in the file.
        while p < e {
            let n = ((e - p) / 4096).min(512);
            if !super::page::whole(p, n, inc.as_mut_ptr()) { break; }
            let mut run = 0;
            for i in 0..=n { if i < n && inc[i] != 0 { run += 1; } else if run > 0 { unsafe { libc::madvise((p + (i - run) * 4096) as *mut _, run * 4096, libc::MADV_DONTNEED); } f += run * 4096; run = 0; } }
            p += n * 4096;
            if late(p) { return (f, 0, false); }
        }
    }
    drop(l);
    if deep { for (&a, m) in t.iter() {
        if !m.anon || m.prot & 3 != 3 || crate::cold::on() && kept(a) { continue; }
        let mut p = a;
        while p < m.end {
            let n = ((m.end - p) / 4096).min(4096);
            if unsafe { libc::mincore(p as *mut _, n * 4096, inc.as_mut_ptr()) } != 0 { break; }
            let mut run = 0;
            for i in 0..=n {
                let zero = i < n && inc[i] & 1 != 0 && unsafe { std::slice::from_raw_parts((p + i * 4096) as *const u128, 256) }.iter().all(|v| *v == 0);
                if zero { run += 1; } else if run > 0 { unsafe { libc::madvise((p + (i - run) * 4096) as *mut _, run * 4096, libc::MADV_DONTNEED); } z += run * 4096; run = 0; }
            }
            p += n * 4096;
        }
    } }
    drop(t);
    if deep { unsafe { libc::malloc_trim(0); } crate::cold::settle(None); }
    (f, z, true)
}

/// Is all of [a, e) memory that the guest has mapped itself? Nothing else may be changed by it.
pub(super) fn ours(a: usize, e: usize) -> bool { let t = MAPS.lock().unwrap(); let mut at = a; for (k, m) in t.range(..=a).next_back().into_iter().chain(t.range(a + 1..e.max(a + 1))) { if *k > at || m.end <= at { break; } at = m.end; if at >= e { break; } } at >= e }
