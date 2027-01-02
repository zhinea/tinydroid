//! What an app has mapped, on Linux.
use std::collections::BTreeMap;
fn last() -> i32 { std::io::Error::last_os_error().raw_os_error().unwrap_or(5) }

/// What is mapped where, so that memory can be given back without losing data.
#[derive(Clone, Copy)]
struct M { end: usize, anon: bool, clean: bool, prot: i32, private: bool }
static MAPS: std::sync::Mutex<BTreeMap<usize, M>> = std::sync::Mutex::new(BTreeMap::new());
/// Those of them that `reclaim` drops: where, up to where, and does it have to ask for each page whether somebody wrote to it? The table above has thousands
/// of entries all over the heap, most of them stacks, and nobody is to go through it several times a second. Made anew when a mapping of a file came, went or changed.
static FILES: std::sync::Mutex<Vec<(usize, usize, bool)>> = std::sync::Mutex::new(Vec::new());
static STALE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn stale() { STALE.store(true, std::sync::atomic::Ordering::Relaxed); }
/// Cut [a, e) out of the table; the pieces that were inside are returned.
fn carve(t: &mut BTreeMap<usize, M>, a: usize, e: usize) -> Vec<(usize, M)> {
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
fn up(n: usize) -> usize { (n + 4095) & !4095 }

// ---- one place for all mappings of the guest, so that cold.rs can keep a table of their pages ----
const ARENA: usize = 1 << 30;
struct Arena { lo: usize, top: usize, free: BTreeMap<usize, usize> }
static PLACE: std::sync::Mutex<Arena> = std::sync::Mutex::new(Arena { lo: 0, top: 0, free: BTreeMap::new() });
static LO: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static TOP: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// Its address, and how many of its pages have been used
pub fn arena() -> (usize, usize) {
    use std::sync::atomic::Ordering::Relaxed;
    if LO.load(Relaxed) == 0 { let p = super::page::low(ARENA); if p != 0 { LO.store(p, Relaxed); TOP.store(p, Relaxed); let mut t = PLACE.lock().unwrap(); t.lo = p; t.top = t.lo; } }
    (LO.load(Relaxed), (TOP.load(Relaxed) - LO.load(Relaxed)) / 4096)
}
fn inside(a: usize) -> bool { let l = LO.load(std::sync::atomic::Ordering::Relaxed); l != 0 && a >= l && a - l < ARENA }
/// Whoever wants to write its pointers with 32 bits (Dart, and so everything made with Flutter, and V8) reserves some gigabytes at once, more than there is
/// room for in the arena, and maps its heap piece by piece in there, from the start on. Where the first such place is, and how far it has been used:
/// cold.rs looks after that, too. Its first gigabyte, but no phone has more for one app.
static CAGE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static CAGED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn cage() -> (usize, usize) { use std::sync::atomic::Ordering::Relaxed; let l = CAGE.load(Relaxed); (l, CAGED.load(Relaxed).saturating_sub(l) / 4096) }
/// [a, e) is about to be used. Is it the first piece of such a place?
fn enter(a: usize, e: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    if inside(a) { return; }
    if CAGE.load(Relaxed) == 0 {
        let t = MAPS.lock().unwrap();
        match t.range(..=a).next_back() { Some((k, m)) if m.end >= e && m.end - k >= ARENA && m.anon && m.private && m.prot == 0 => { CAGED.store(*k, Relaxed); CAGE.store(*k, Relaxed); } _ => return }
    }
    if caged(a) { CAGED.fetch_max(e.min(CAGE.load(Relaxed) + ARENA), Relaxed); }
}
fn caged(a: usize) -> bool { let l = CAGE.load(std::sync::atomic::Ordering::Relaxed); l != 0 && a >= l && a - l < ARENA }
/// Does cold.rs look after this address?
fn kept(a: usize) -> bool { inside(a) || caged(a) }
/// Address space for n bytes; None if there is no room for them, then the kernel chooses.
fn find(n: usize) -> Option<usize> {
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
fn leave(a: usize, n: usize) {
    unsafe { libc::mmap(a as *mut _, n, 0, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE | libc::MAP_FIXED, -1, 0); }
    let mut t = PLACE.lock().unwrap();
    let (mut a, mut n) = (a, n);
    if let Some(l) = t.free.remove(&(a + n)) { n += l; }
    if let Some((b, l)) = t.free.range(..a).next_back().map(|x| (*x.0, *x.1)) { if b + l == a { t.free.remove(&b); a = b; n += l; } }
    t.free.insert(a, n);
}
/// Something of ours is not mapped there any more.
pub fn forgotten(a: usize, n: usize) { put(a, n, None); }
fn put(a: usize, n: usize, m: Option<M>) { let mut t = MAPS.lock().unwrap(); let e = a + up(n); carve(&mut t, a, e); if let Some(m) = m { if !m.anon { stale(); } t.insert(a, M { end: e, ..m }); } }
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
fn ours(a: usize, e: usize) -> bool { let t = MAPS.lock().unwrap(); let mut at = a; for (k, m) in t.range(..=a).next_back().into_iter().chain(t.range(a + 1..e.max(a + 1))) { if *k > at || m.end <= at { break; } at = m.end; if at >= e { break; } } at >= e }

// ---- the calls of the guest ----
pub fn mmap(a: u64, n: usize, prot: i32, flags: i32, h: Option<i32>, off: u64) -> Result<u64, i32> {
    let (fd, prot) = (h.unwrap_or(-1), prot & 3);
    // a fixed address must lie in what the guest has, or in empty space
    // sharing what nobody can write to is the same as having it private
    let flags = if h.is_some() && flags & 3 == 1 && prot & 2 == 0 && unsafe { libc::fcntl(fd, libc::F_GETFL) } & 3 == 0 { flags & !1 | 2 } else { flags };
    let fixed = flags & 0x10_0010 != 0;
    let flags = flags & !0x10_0000 | if flags & 0x10 != 0 && !ours(a as usize, a as usize + up(n)) { 0x10_0000 } else { 0 };
    let place = if fixed || n == 0 { None } else { find(up(n)) };
    if fixed { if prot != 0 && h.is_none() { enter(a as usize, a as usize + up(n)); } if kept(a as usize) { crate::cold::gone(a as usize, up(n)); } }
    // what has no room there comes to lie low as well, where the system would not do that by itself
    let far = if cfg!(target_arch = "aarch64") && !fixed && place.is_none() && a == 0 && n != 0 { super::page::low(up(n)) } else { 0 };
    let (a, flags) = match place { Some(p) => (p as u64, flags | 0x10), None if far != 0 => (far as u64, flags | 0x10), None => (a, flags) };
    let p = unsafe { libc::mmap(a as *mut _, n, prot, flags & 0x10_007f | if h.is_none() { libc::MAP_ANONYMOUS } else { 0 } | libc::MAP_NORESERVE, fd, off as i64) };
    if p == libc::MAP_FAILED { let e = last(); if let Some(p) = place { leave(p, up(n)); } else if far != 0 { unsafe { libc::munmap(far as *mut _, up(n)); } } return Err(e); }
    // private pages that somebody writes to, now or later (see mprotect)
    if kept(p as usize) { crate::cold::guest(p as usize, up(n), prot, h.is_some(), flags & 1 == 0 && (h.is_none() || prot & 2 != 0)); }
    put(p as usize, n, Some(M { end: 0, anon: h.is_none() && flags & 2 != 0, clean: h.is_some() && prot & 2 == 0, prot, private: flags & 1 == 0 }));
    if h.is_some() && prot & 2 == 0 { unsafe { libc::madvise(p, n, libc::MADV_RANDOM); } super::exact(p as usize, n); }
    Ok(p as u64)
}
pub fn munmap(a: u64, n: usize) {
    let l = carve(&mut MAPS.lock().unwrap(), a as usize, a as usize + up(n));
    for (k, m) in l { if inside(k) { crate::cold::gone(k, m.end - k); leave(k, m.end - k); } else { if caged(k) { crate::cold::gone(k, m.end - k); } unsafe { libc::munmap(k as *mut _, m.end - k); } } }
}
pub fn mprotect(a: u64, n: usize, p: i32) {
    let p = p & 3;
    if !ours(a as usize, a as usize + up(n)) { eprintln!("mprotect of memory that is not the guest's: {a:x} {n:x}"); return; }
    if p != 0 { enter(a as usize, a as usize + up(n)); }
    crate::cold::whole(a as usize, up(n));
    let l = { let mut t = MAPS.lock().unwrap(); let l = carve(&mut t, a as usize, a as usize + up(n)); for (k, m) in &l { t.insert(*k, M { clean: m.clean && p & 2 == 0, prot: p, ..*m }); } l };
    unsafe { libc::mprotect(a as *mut _, n, p); }
    for (k, m) in l { if kept(k) { crate::cold::guest(k, m.end - k, p, !m.anon, m.anon || m.private && !(m.clean && p & 2 == 0)); } }
}
pub fn mremap(a: u64, o: usize, n: usize, f: i32) -> Result<u64, i32> {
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
pub fn move_to(a: u64, o: usize, n: usize, to: u64) -> Result<u64, i32> {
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
pub fn madvise(a: u64, n: usize, k: i32) {
    // "free whenever you need it" is now: until then the pages would count as ours
    let k = if k == 8 { 4 } else { k };
    if matches!(k, 0..=4 | 8 | 9) && ours(a as usize, a as usize + up(n)) { unsafe { libc::madvise(a as *mut _, n, k); } }
}
pub fn zero(a: u64, n: usize) -> bool {
    let (a, e) = (a as usize, a as usize + n);
    let ok = { let t = MAPS.lock().unwrap(); let mut at = a; for (_, m) in t.range(..=a).next_back().into_iter().chain(t.range(a + 1..e)) { if m.end <= at || !m.anon { break; } at = m.end; if at >= e { break; } } at >= e };
    ok && unsafe { libc::madvise(a as *mut _, n, libc::MADV_DONTNEED) == 0 }
}
pub fn mapped(a: u64, n: usize) -> bool { let s = a & !4095; let e = (a + n as u64 + 4095) & !4095; let mut v = vec![0u8; ((e - s) / 4096) as usize]; unsafe { libc::mincore(s as *mut _, (e - s) as usize, v.as_mut_ptr()) == 0 } }
