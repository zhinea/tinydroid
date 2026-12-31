//! Pages of memory on macOS, for cold.rs. Nothing is packed here: that works with pages of 4 KiB, and macOS, whose pages are bigger, packs what nobody uses by itself.
//! So most of this is never called.
use std::ffi::c_void;
use std::sync::atomic::*;

/// This thread
pub fn me() -> i32 { std::thread_local! { static ME: i32 = { let mut t = 0u64; unsafe { libc::pthread_threadid_np(0, &mut t); } t as i32 }; } ME.with(|m| *m) }
pub fn die(s: &str) -> ! { unsafe { libc::write(2, s.as_ptr() as *const _, s.len()); libc::abort() } }
/// Address space that costs nothing until it is written.
pub fn grab(n: usize) -> usize { own(n) as usize }
/// The same, but `commit` is called before a part of it is used.
pub fn reserve(n: usize) -> usize { grab(n) }
#[inline(always)]
pub fn commit(_a: usize, _n: usize) -> bool { true }
pub fn protect(a: usize, n: usize, p: i32) -> bool { unsafe { libc::mprotect(a as *mut _, n, p) == 0 } }
pub fn there(_a: usize, _n: usize, _out: *mut u8) -> bool { false }
pub fn written(_a: usize, _n: usize, _out: *mut u8) -> bool { false }
/// Where the guest's mappings are, and how many pages of that place are in use
pub fn guest() -> (usize, usize) { super::mem::arena() }
pub fn cage() -> (usize, usize) { super::mem::cage() }
pub fn drop(_a: usize, _n: usize) {}
pub fn blank(_a: usize, _n: usize) {}
pub fn zero(a: usize, n: usize) -> bool { unsafe { std::ptr::write_bytes(a as *mut u8, 0, n); } true }
#[inline(always)]
pub fn ask(_a: usize, _n: usize) -> bool { true }
pub fn renew_all(a: usize, n: usize) -> bool { protect(a, n, 3) }
pub fn peek(_a: usize, _b: *mut u8) -> bool { false }
pub fn copy(_a: usize, _b: *mut u8) -> bool { false }
#[inline(always)]
pub fn show(_a: usize) {}
#[inline(always)]
pub fn hide(_a: usize) {}
/// This program ends when we do. (Here it finds out by itself: its pipes end)
pub fn ours(_: &std::process::Child) {}
/// `f(x)` on a thread of its own that is not known to anybody else
pub fn lone<T: Send + 'static>(f: fn(T), x: T) -> bool { std::thread::Builder::new().stack_size(128 << 10).spawn(move || f(x)).is_ok() }
/// `n` bytes, zeros, that are not in the program's heap; null: there are none
pub fn own(n: usize) -> *mut u8 { let p = unsafe { libc::mmap(std::ptr::null_mut(), n, 3, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) }; if p == libc::MAP_FAILED { std::ptr::null_mut() } else { p as *mut u8 } }
pub fn give(p: *mut u8, n: usize) { unsafe { libc::munmap(p as *mut _, n); } }
pub fn thread(f: fn()) -> bool { std::thread::Builder::new().stack_size(256 << 10).spawn(f).is_ok() }
pub fn bring(_a: usize, _b: *const u8, _p: i32, _alone: bool) -> bool { false }
pub fn fill(_a: usize, _b: *const u8, _n: usize, _alone: bool) -> bool { false }
pub fn renew(_a: usize, _p: i32) -> bool { false }
pub const LAZY: bool = false;
#[inline(always)]
pub fn missing(_a: usize, _n: usize) -> bool { false }
pub fn heap_end() -> usize { 0 }
/// Where the program's heap starts, if everything that cold.rs needs is there: it is not.
pub fn prepare() -> Option<usize> { None }
/// Address space for memory without contents (ghost.rs in the core) and for the blocks of the app (a64/blocks.rs): both give and take single pages of 4 KiB. The core does without.
pub fn space() { catch(); }
pub fn ghosts() -> (usize, usize) { (0, 0) }
pub fn block_pages() -> (usize, usize) { (0, 0) }

static mut OLD: [std::mem::MaybeUninit<libc::sigaction>; 2] = [const { std::mem::MaybeUninit::uninit() }; 2];
/// Memory that is not there is one signal here, and memory that nobody may touch the other one.
const FAULTS: [i32; 2] = [libc::SIGSEGV, libc::SIGBUS];
/// Hear about faults from now on.
pub fn catch() {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if ONCE.swap(true, Ordering::Relaxed) { return; }
    unsafe {
        let mut s: libc::sigaction = std::mem::zeroed();
        s.sa_sigaction = segv as *const () as usize;
        s.sa_flags = libc::SA_SIGINFO | libc::SA_NODEFER;
        #[allow(static_mut_refs)]
        for (k, f) in FAULTS.iter().enumerate() { libc::sigaction(*f, &s, OLD[k].as_mut_ptr()); }
    }
}
/// The last words: the address nobody could help with, the place in the program, and who called whom. Without asking for memory.
#[cold]
unsafe fn fell(a: usize, ctx: *mut c_void) {
    static ONCE: AtomicBool = AtomicBool::new(false);
    if ONCE.swap(true, Ordering::Relaxed) { return; }
    #[cfg(target_arch = "x86_64")]
    let ip = (*(*(ctx as *const libc::ucontext_t)).uc_mcontext).__ss.__rip as usize;
    #[cfg(target_arch = "aarch64")]
    let ip = (*(*(ctx as *const libc::ucontext_t)).uc_mcontext).__ss.__pc as usize;
    let mut l = [0u8; 80];
    let mut n = 0;
    let mut hex = |s: &str, v: usize| { for c in s.bytes() { l[n] = c; n += 1; } for k in (0..12).rev() { l[n] = b"0123456789abcdef"[v >> (k * 4) & 15]; n += 1; } };
    hex("tinydroid: no memory at ", a);
    hex(", code at ", ip);
    hex(", thread ", me() as usize);
    l[n] = b'\n';
    libc::write(2, l.as_ptr() as *const _, n + 1);
    let mut b = [std::ptr::null_mut(); 40];
    let n = libc::backtrace(b.as_mut_ptr(), 40);
    libc::backtrace_symbols_fd(b.as_ptr(), n, 2);
}
extern "C" fn segv(s: i32, i: *mut libc::siginfo_t, ctx: *mut c_void) {
    unsafe {
        let a = (*i).si_addr() as usize;
        // code of an app that touched what is not there
        if tinydroid_core::ghost::fault(a) || super::code::resume(ctx, a) { return; }
        fell(a, ctx);
        #[allow(static_mut_refs)]
        libc::sigaction(s, OLD[(s == libc::SIGBUS) as usize].as_ptr(), std::ptr::null_mut());
    }
}
