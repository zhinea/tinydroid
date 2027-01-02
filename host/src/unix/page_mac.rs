//! Memory on macOS for the host. The Linux page packer (cold.rs) needs `/proc` and
//! `userfaultfd`; on macOS packing is off (`prepare` returns `None`) and the rest of
//! this file offers what the core needs with `mmap`, `mprotect` and `madvise`.

use tinydroid_core::pack::PAGE;

pub fn me() -> i32 {
    let mut id: u64 = 0;
    unsafe { libc::pthread_threadid_np(0, &mut id); }
    id as i32
}
pub fn die(s: &str) -> ! { let _ = std::io::Write::write_all(&mut std::io::stderr(), s.as_bytes()); unsafe { libc::abort() } }
/// Address space that costs nothing until it is written.
pub fn grab(n: usize) -> usize { let p = unsafe { libc::mmap(std::ptr::null_mut(), n, 3, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_NORESERVE, -1, 0) }; if p == libc::MAP_FAILED { 0 } else { p as usize } }
pub fn reserve(n: usize) -> usize { grab(n) }
#[inline(always)]
pub fn commit(_a: usize, _n: usize) -> bool { true }
/// 0 nobody may use it, 1 read, 3 read and write
pub fn protect(a: usize, n: usize, p: i32) -> bool { unsafe { libc::mprotect(a as *mut _, n, p) == 0 } }
/// Which of n pages take memory? Bit 0 of a byte for each.
pub fn there(a: usize, n: usize, out: *mut u8) -> bool { unsafe { libc::mincore(a as *mut _, n * PAGE, out as *mut _) == 0 } }
/// Which of n pages have contents of their own, and not those of a file? Needs `/proc/self/pagemap` on Linux.
pub fn written(_a: usize, _n: usize, _out: *mut u8) -> bool { false }
/// Which of n pages in a private mapping still are those of the file? Needs `/proc/self/pagemap` on Linux.
pub fn whole(_a: usize, _n: usize, _out: *mut u8) -> bool { false }
/// Where the guest's mappings are, and how many pages of that place are in use
pub fn guest() -> (usize, usize) { super::fs::arena() }
/// The same for the heap that the guest has reserved a place for itself
pub fn cage() -> (usize, usize) { super::fs::cage() }
/// Drop the contents of anonymous pages and leave zeros behind. Darwin's
/// MADV_DONTNEED leaves dirty pages as they are, so remap the range in place.
/// macOS: address must be 16K-aligned for the host; 4K edges are zeroed in place.
fn remap_zero(a: usize, n: usize) -> bool {
    if n == 0 { return true; }
    let e = a + n;
    let (w, z) = ((a + 16383) & !16383, e & !16383);
    if z > w {
        let p = unsafe { libc::mmap(w as *mut _, z - w, 3, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS | libc::MAP_FIXED, -1, 0) };
        if p != w as *mut _ { return false; }
        if a < w { unsafe { std::ptr::write_bytes(a as *mut u8, 0, w - a); } }
        if z < e { unsafe { std::ptr::write_bytes(z as *mut u8, 0, e - z); } }
        true
    } else {
        unsafe { std::ptr::write_bytes(a as *mut u8, 0, n); }
        true
    }
}
/// The contents are not needed any more. Who may use the pages does not change.
pub fn drop(a: usize, n: usize) { let _ = remap_zero(a, n); }
pub fn blank(a: usize, n: usize) { let _ = remap_zero(a, n); }
/// Open pages become zeros.
pub fn zero(a: usize, n: usize) -> bool { remap_zero(a, n) }
/// Open pages are going to be written to, all of them.
#[inline(always)]
pub fn ask(_a: usize, _n: usize) -> bool { true }
/// Pages that were locked and dropped may be used again: zeros.
pub fn renew_all(a: usize, n: usize) -> bool { protect(a, n, 3) }
/// Contents of a locked page (only used by the packer, which is off here)
pub fn peek(_a: usize, _b: *mut u8) -> bool { false }
pub fn copy(_a: usize, _b: *mut u8) -> bool { false }
#[inline(always)]
pub fn show(_a: usize) {}
#[inline(always)]
pub fn hide(_a: usize) {}
/// This program ends when we do.
pub fn ours(_: &std::process::Child) {}
/// `f(x)` on a thread of its own that is not known to anybody else
pub fn lone<T: Send + 'static>(f: fn(T), x: T) -> bool { std::thread::Builder::new().stack_size(128 << 10).spawn(move || f(x)).is_ok() }
/// `n` bytes, zeros, that are not in the program's heap; null: there are none
pub fn own(n: usize) -> *mut u8 { let p = unsafe { libc::mmap(std::ptr::null_mut(), n, 3, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) }; if p == libc::MAP_FAILED { std::ptr::null_mut() } else { p as *mut u8 } }
pub fn give(p: *mut u8, n: usize) { unsafe { libc::munmap(p as *mut _, n); } }
/// Somebody who does `f` for ever, on a thread of his own that takes hardly any memory
pub fn thread(f: fn()) -> bool { std::thread::Builder::new().stack_size(256 << 10).spawn(f).is_ok() }
/// Open a locked page with these contents.
pub fn bring(a: usize, b: *const u8, p: i32, _alone: bool) -> bool {
    if !protect(a, PAGE, 3) { return false; }
    unsafe { std::ptr::copy_nonoverlapping(b, a as *mut u8, PAGE); }
    protect(a, PAGE, p)
}
/// The contents of n locked pages, which stay locked
pub fn fill(a: usize, b: *const u8, n: usize, _alone: bool) -> bool {
    if !protect(a, n * PAGE, 3) { return false; }
    unsafe { std::ptr::copy_nonoverlapping(b, a as *mut u8, n * PAGE); }
    true
}
/// Open a locked page that was dropped: zeros.
pub fn renew(a: usize, p: i32) -> bool { protect(a, PAGE, p) }
/// Pages come by themselves when they are touched.
pub const LAZY: bool = false;
/// Are these open pages not there because they have to be asked for? Never here.
#[inline(always)]
pub fn missing(_a: usize, _n: usize) -> bool { false }
pub fn heap_end() -> usize { unsafe { libc::sbrk(0) as usize } }
/// Cold page packing needs Linux; macOS starts without it.
pub fn prepare() -> Option<usize> { None }
/// Address space for memory without contents (ghost.rs in the core): not offered yet.
pub fn space() {}
pub fn ghosts() -> (usize, usize) { (0, 0) }
pub fn block_pages() -> (usize, usize) { (0, 0) }
/// Hear about faults from now on. Nothing is watched on macOS yet.
pub fn catch() {}
