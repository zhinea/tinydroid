//! Memory for translated code on macOS (jit in the core), and what faults have to do with it.
//! It needs nothing but the C library, so that tests of the core can use this file, too.
//!
//! Nothing may be written and executed at the same place, but the same memory may lie at two places, one for each. Code in a file is only executed if somebody has
//! signed it, so what is kept in files (dj/kept.rs in the core) is copied.
use std::ffi::{c_int, c_void};
use tinydroid_core::a64::{jit, trap};
/// Pages of these computers
const PAGE: usize = if cfg!(target_arch = "x86_64") { 4096 } else { 16384 };
extern "C" {
    static mach_task_self_: u32;
    fn mach_vm_remap(to: u32, at: *mut u64, n: u64, mask: u64, flags: c_int, from: u32, src: u64, copy: c_int, cur: *mut c_int, max: *mut c_int, inherit: c_int) -> c_int;
    fn mmap(a: *mut c_void, n: usize, p: c_int, f: c_int, fd: c_int, o: i64) -> *mut c_void;
    fn munmap(a: *mut c_void, n: usize) -> c_int;
    fn mprotect(a: *mut c_void, n: usize, p: c_int) -> c_int;
    fn madvise(a: *mut c_void, n: usize, k: c_int) -> c_int;
    fn sigaction(sig: c_int, new: *const Act, old: *mut Act) -> c_int;
}
#[repr(C)]
struct Act { f: usize, mask: u32, flags: c_int }
const NONE: Act = Act { f: 0, mask: 0, flags: 0 };

/// Hear about a signal, by its number on Linux: 4 for instructions that this processor does not have, 7 for memory that a file does not have, 8 for arithmetic, 11 for tests.
/// Memory that nobody may touch and memory that is not there are two signals here.
pub fn catch(sig: c_int) { for s in match sig { 7 => vec![10], 11 => vec![10, 11], s => vec![s] } { unsafe { let a = Act { f: signal as *const () as usize, mask: 0, flags: 0x40 | 0x10 }; sigaction(s, &a, std::ptr::null_mut()); } } }
extern "C" fn signal(sig: c_int, info: *const u8, ctx: *mut c_void) {
    unsafe {
        let a = *(info.add(24) as *const usize);
        if resume(ctx, if sig == 8 { 0 } else { a }) { return; }
        // nobody waits for it: the usual end
        sigaction(sig, &NONE, std::ptr::null_mut());
    }
}
#[cfg(target_arch = "x86_64")]
pub unsafe fn resume(ctx: *mut c_void, a: usize) -> bool {
    let m = &mut *(*(ctx as *mut libc::ucontext_t)).uc_mcontext;
    let g = &mut m.__ss;
    // Register order used by the x86 translator.
    let gp = [&mut g.__rax, &mut g.__rcx, &mut g.__rdx, &mut g.__rbx, &mut g.__rsp, &mut g.__rbp, &mut g.__rsi, &mut g.__rdi,
              &mut g.__r8, &mut g.__r9, &mut g.__r10, &mut g.__r11, &mut g.__r12, &mut g.__r13, &mut g.__r14, &mut g.__r15];
    let mut r = trap::Regs { gp: std::array::from_fn(|i| *gp[i]), ip: g.__rip, flags: g.__rflags, xmm: std::ptr::addr_of!(m.__fs.__fpu_xmm0).cast() };
    if !trap::fault(&mut r, a as u64) { return false; }
    for (dst, value) in gp.into_iter().zip(r.gp) { *dst = value; }
    g.__rip = r.ip;
    g.__rflags = r.flags;
    true
}

#[cfg(target_arch = "aarch64")]
/// A fault that is nobody's. True if execution goes on where somebody waits for it. A ucontext says where the registers are: behind sixteen bytes about the fault x0 to x30, sp,
/// pc and the flags, and then those for numbers.
pub unsafe fn resume(ctx: *mut c_void, a: usize) -> bool {
    let m = *((ctx as usize + 48) as *const usize);
    let g = (m + 16) as *mut u64;
    let mut r = trap::Regs { gp: std::array::from_fn(|k| *g.add(k)), sp: *g.add(31), ip: *g.add(32), flags: *g.add(33) as u32 as u64, v: (m + 288) as *mut [u64; 2] };
    if !trap::fault(&mut r, a as u64) { return false; }
    for (k, v) in r.gp.iter().enumerate() { *g.add(k) = *v; }
    *g.add(31) = r.sp;
    *g.add(32) = r.ip;
    *(g.add(33) as *mut u32) = r.flags as u32;
    true
}

unsafe fn room(n: usize, p: c_int) -> usize { let a = mmap(std::ptr::null_mut(), n, p, 0x1002, -1, 0) as usize; if a as isize == -1 { 0 } else { a } }
/// The memory at `rw` lies at another place as well, where it can be executed: at `to`, or anywhere if that is 0.
unsafe fn twin(rw: usize, n: usize, to: usize) -> usize {
    let (mut a, mut c, mut m) = (to as u64, 0, 0);
    // there, in the place of what is there (0x4000), or anywhere (1); not for processes that come from this one (2)
    if mach_vm_remap(mach_task_self_, &mut a, n as u64, 0, if to == 0 { 1 } else { 0x4000 }, mach_task_self_, rw as u64, 0, &mut c, &mut m, 2) != 0 { return 0; }
    if mprotect(a as *mut c_void, n, 5) != 0 { return 0; }
    a as usize
}
static mut RW: usize = 0;
static mut DRW: usize = 0;
/// Nobody needs the contents of [a, a + n) any more. (What is only not written any more stays: there are no pages that count twice)
fn give(rw: usize, a: usize, n: usize, all: bool) {
    let (a, e) = (a.next_multiple_of(PAGE), (a + n) & !(PAGE - 1));
    if all && a < e { unsafe { madvise((rw + a) as *mut c_void, e - a, 7); } }
}
fn drop_(a: usize, n: usize, all: bool) { give(unsafe { RW }, a, n, all) }
fn ddrop(a: usize, n: usize, all: bool) { give(unsafe { DRW }, a, n, all) }
/// Address space for `len` bytes of code. Says why if the system does not want that. (`near` the libraries of the app it is by itself: they all lie low)
pub fn provide(len: usize, less: bool, _near: usize) -> Result<(), &'static str> {
    unsafe {
        let rw = room(len, 3);
        if rw == 0 { return Err("no memory for code"); }
        let rx = twin(rw, len, 0);
        if rx == 0 { return Err("the system does not allow translated code"); }
        RW = rw;
        for s in [8, 7, 4] { catch(s); }
        jit::provide(jit::Space { rw, rx, len, drop: drop_, traps: true }, less);
    }
    Ok(())
}
/// The same for code made from Java (dj in the core), in a place of its own. `more`: so much address space stays free behind the code that can run, for files (`shelf`)
pub fn java(len: usize, more: usize) -> Result<tinydroid_core::dj::Space, &'static str> {
    unsafe {
        let (rw, all) = (room(len, 3), room(len + more, 0));
        if rw == 0 || all == 0 { return Err("no memory for code"); }
        if twin(rw, len, all) != all { return Err("the system does not allow translated code"); }
        DRW = rw;
        Ok(tinydroid_core::dj::Space { rw, rx: all, len, more, drop: ddrop })
    }
}
/// A file with code comes to this address, where there is `room`: how long it is. Nobody writes to it there.
pub fn shelf(p: &str, at: usize, most: usize) -> Option<usize> {
    let b = std::fs::read(p).ok()?;
    let n = b.len().next_multiple_of(PAGE);
    if b.is_empty() || n > most || at % PAGE != 0 { return None; }
    unsafe {
        let rw = room(n, 3);
        if rw == 0 { return None; }
        std::ptr::copy_nonoverlapping(b.as_ptr(), rw as *mut u8, b.len());
        let there = twin(rw, n, at) == at;
        #[cfg(target_arch = "aarch64")]
        if there { jit::written(rw, at, b.len()); }
        munmap(rw as *mut c_void, n);
        if !there { unshelf(at, n); return None; }
    }
    Some(b.len())
}
/// Nothing is there any more, and nobody may touch it.
pub fn unshelf(at: usize, n: usize) { unsafe { mmap(at as *mut c_void, n.next_multiple_of(PAGE), 0, 0x1012, -1, 0); } }
/// Its pages need not be in memory. (They are copies here, and whoever drops one does not get it again)
pub fn rest(_at: usize, _n: usize) {}
