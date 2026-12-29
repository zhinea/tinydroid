//! Faults that are nobody's. Native code of an app may touch memory that is not there or jump to
//! where nothing is; that has to stop the code, not this process. Whoever runs such code does it
//! inside of `guard`. The host's fault handler first asks everybody who may bring the page
//! (ghost.rs, cold.rs), then `fault`, which changes the registers so that the handler returns to
//! the place where `guard` was called.
//!
//! Only frames of the interpreter and of simple functions lie in between, which own nothing.
use crate::vm::{NRes, NativeFn, Trap, Vm, A};
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Registers at the place of a fault, those for numbers in the order that the processor gives them.
#[cfg(target_arch = "x86_64")]
pub struct Regs { pub gp: [u64; 16], pub ip: u64, pub flags: u64, pub xmm: *const [u64; 2] }
#[cfg(target_arch = "x86_64")]
impl Regs {
    pub(super) fn sp(&self) -> u64 { self.gp[4] }
    pub(super) fn vector(&self, k: usize) -> *const [u64; 2] { self.xmm.wrapping_add(k) }
    /// Go on in `tinydroid_land` with this stack
    fn land(&mut self, sp: u64) { self.gp[4] = sp; self.gp[0] = FELL; self.ip = tinydroid_land as usize as u64; self.flags &= !0x400; }
}
#[cfg(target_arch = "aarch64")]
pub struct Regs { pub gp: [u64; 31], pub sp: u64, pub ip: u64, pub flags: u64, pub v: *mut [u64; 2] }
#[cfg(target_arch = "aarch64")]
impl Regs {
    pub(super) fn sp(&self) -> u64 { self.sp }
    pub(super) fn vector(&self, k: usize) -> *const [u64; 2] { self.v.wrapping_add(k) }
    /// (the two bits say that a jump has just been made, which only certain instructions may follow)
    fn land(&mut self, sp: u64) { self.sp = sp; self.gp[0] = FELL; self.ip = tinydroid_land as usize as u64; self.flags &= !0xc00; }
}
/// What `guard` calls has the convention of Linux on x86-64 everywhere, and elsewhere the only one there is.
#[cfg(target_arch = "x86_64")]
macro_rules! plain { ($($f:tt)*) => { extern "sysv64" $($f)* } }
#[cfg(target_arch = "aarch64")]
macro_rules! plain { ($($f:tt)*) => { extern "C" $($f)* } }
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) use plain;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
use super::jit::{me, HANDS};
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
const HANDS: usize = 1;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn me() -> usize { 0 }
/// A place of its own for each thread that runs native code: its number as a hand. Tests run side by side, each one with a first hand of its own.
#[cfg(not(test))]
pub(super) const PLACES: usize = HANDS;
#[cfg(not(test))]
#[inline(always)]
pub(super) fn mine() -> usize { me() }
#[cfg(test)]
pub(super) const PLACES: usize = 512;
#[cfg(test)]
pub(super) fn mine() -> usize { static NEXT: AtomicU64 = AtomicU64::new(0); thread_local! { static ME: usize = NEXT.fetch_add(1, Relaxed) as usize % PLACES; } ME.with(|m| *m) }
/// The address of the last fault that somebody took, for each thread that runs native code
static AT: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
/// Where the stack of the innermost `guard` is; 0 without one
#[allow(dead_code)]
static LAND: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
pub fn address() -> u64 { AT[mine()].load(Relaxed) }

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
const FELL: u64 = 0x6661_6c6c_656e_2121;
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
plain! { { fn tinydroid_guard(f: plain!(fn(u64, u64) -> u64), a: u64, b: u64, save: *const AtomicU64) -> u64; fn tinydroid_guard1(f: extern "C" fn(u64) -> u64, a: u64, b: u64, save: *const AtomicU64) -> u64; fn tinydroid_land(); } }
// Windows asks the frames on a stack one after the other, the innermost first. Whoever runs inside of a guard, the driver of a graphics card, say, has had his chance
// to help himself when it comes to this one (`tinydroid_fell` in the host's win/code.rs). For that it has to know what lies on the stack here.
#[cfg(all(target_arch = "x86_64", windows))]
core::arch::global_asm!(
    ".globl tinydroid_guard", ".def tinydroid_guard", ".scl 2", ".type 32", ".endef", ".seh_proc tinydroid_guard", "tinydroid_guard:",
    "push rbp", ".seh_pushreg rbp", "push rbx", ".seh_pushreg rbx", "push r12", ".seh_pushreg r12", "push r13", ".seh_pushreg r13",
    "push r14", ".seh_pushreg r14", "push r15", ".seh_pushreg r15", "push rcx", ".seh_stackalloc 8",
    ".seh_handler tinydroid_fell, @except", ".seh_endprologue",
    // (the nop: a way back that lies at `tinydroid_land` would count as part of the end)
    "mov [rcx], rsp", "mov rax, rdi", "mov rdi, rsi", "mov rsi, rdx", "call rax", "nop",
    ".globl tinydroid_land", "tinydroid_land:",
    "pop rcx", "pop r15", "pop r14", "pop r13", "pop r12", "pop rbx", "pop rbp", "ret",
    ".seh_endproc",
);
#[cfg(all(target_arch = "x86_64", not(windows)))]
core::arch::global_asm!(
    ".globl tinydroid_guard", "tinydroid_guard:",
    "push rbp", "push rbx", "push r12", "push r13", "push r14", "push r15", "push rcx",
    "mov [rcx], rsp", "mov rax, rdi", "mov rdi, rsi", "mov rsi, rdx", "call rax",
    ".globl tinydroid_land", "tinydroid_land:",
    "pop rcx", "pop r15", "pop r14", "pop r13", "pop r12", "pop rbx", "pop rbp", "ret",
);
// The same for a function of the system's own kind with one argument: where the kinds differ, nobody has to save ten registers for numbers once more
#[cfg(all(target_arch = "x86_64", not(windows)))]
core::arch::global_asm!(".globl tinydroid_guard1", "tinydroid_guard1:", "jmp tinydroid_guard");
#[cfg(all(target_arch = "x86_64", windows))]
core::arch::global_asm!(
    ".globl tinydroid_guard1", ".def tinydroid_guard1", ".scl 2", ".type 32", ".endef", ".seh_proc tinydroid_guard1", "tinydroid_guard1:",
    "push rbp", ".seh_pushreg rbp", "push rbx", ".seh_pushreg rbx", "push r12", ".seh_pushreg r12", "push r13", ".seh_pushreg r13",
    "push r14", ".seh_pushreg r14", "push r15", ".seh_pushreg r15", "push rcx", ".seh_stackalloc 8", "mov [rcx], rsp", "sub rsp, 32", ".seh_stackalloc 32",
    ".seh_handler tinydroid_fell, @except", ".seh_endprologue",
    // (whoever falls comes back at `tinydroid_land`, where the 32 bytes are not on the stack any more)
    "mov rcx, rsi", "call rdi", "nop",
    "add rsp, 32", "pop rcx", "pop r15", "pop r14", "pop r13", "pop r12", "pop rbx", "pop rbp", "ret",
    ".seh_endproc",
);
// (macOS begins the names of functions with a line. Its linker may move everything that has a name, but not `tinydroid_land`: one gets there from above, too)
#[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
core::arch::global_asm!(
    ".globl _tinydroid_guard", ".set _tinydroid_guard, tinydroid_guard", ".globl _tinydroid_guard1", ".set _tinydroid_guard1, tinydroid_guard1",
    ".globl _tinydroid_land", ".alt_entry _tinydroid_land", ".set _tinydroid_land, tinydroid_land", ".alt_entry tinydroid_land",
);
// What a function has to keep: x19 to x30, and the lower halves of v8 to v15
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    ".globl tinydroid_guard", ".globl tinydroid_guard1", ".p2align 2", "tinydroid_guard:", "tinydroid_guard1:",
    "stp x29, x30, [sp, #-176]!", "mov x29, sp", "stp x19, x20, [sp, #16]", "stp x21, x22, [sp, #32]", "stp x23, x24, [sp, #48]", "stp x25, x26, [sp, #64]", "stp x27, x28, [sp, #80]",
    "stp d8, d9, [sp, #96]", "stp d10, d11, [sp, #112]", "stp d12, d13, [sp, #128]", "stp d14, d15, [sp, #144]",
    "str x29, [x3]", "mov x8, x0", "mov x0, x1", "mov x1, x2", "blr x8",
    ".globl tinydroid_land", "tinydroid_land:",
    "ldp x19, x20, [sp, #16]", "ldp x21, x22, [sp, #32]", "ldp x23, x24, [sp, #48]", "ldp x25, x26, [sp, #64]", "ldp x27, x28, [sp, #80]",
    "ldp d8, d9, [sp, #96]", "ldp d10, d11, [sp, #112]", "ldp d12, d13, [sp, #128]", "ldp d14, d15, [sp, #144]", "ldp x29, x30, [sp], #176", "ret",
);
/// f(a, b), or None if that touched memory that is not there: then `address` says which.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub fn guard(f: plain!(fn(u64, u64) -> u64), a: u64, b: u64) -> Option<u64> {
    let land = &LAND[mine()];
    let old = land.load(Relaxed);
    let r = unsafe { tinydroid_guard(f, a, b, land) };
    land.store(old, Relaxed);
    if r == FELL { None } else { Some(r) }
}

// ---- panics ----
// A place in a list that does not exist, a number that does not fit: `catch` and `method` stop that, too, where the program was built to unwind. It
// happens inside of the function that they call, because nothing unwinds through code that has no tables for it.
/// What the panic said that was stopped last, and where it was
static SAID: std::sync::Mutex<(String, String)> = std::sync::Mutex::new((String::new(), String::new()));
/// The next one is only passed on by another thread: it was there
static FROM: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// How many wait for a panic, for each thread that runs native code
static HELD: [AtomicU64; PLACES] = [const { AtomicU64::new(0) }; PLACES];
/// The first question of whoever is told about a panic: does somebody wait for one of this thread? If not it has to end the program: a thread that ends
/// alone leaves a device that stands still.
pub fn heard(i: &std::panic::PanicHookInfo) -> bool {
    if !cfg!(panic = "unwind") || HELD[mine()].load(Relaxed) == 0 && !TRIED.with(|t| t.get()) { return false; }
    let at = place(i);
    *SAID.lock().unwrap_or_else(|e| e.into_inner()) = (i.to_string().replace("panicked at", "panic at").replace('\n', " "), at);
    true
}
/// What a panic said that made `catch` or `method` answer None, and its place; empty: it was a fault
pub fn said() -> (String, String) { std::mem::take(&mut SAID.lock().unwrap_or_else(|e| e.into_inner())) }
pub fn from(at: String) { *FROM.lock().unwrap_or_else(|e| e.into_inner()) = at; }
/// File and line of a panic in our source. Other source lies in a folder of whoever has built this: of that only the file
pub fn place(i: &std::panic::PanicHookInfo) -> String {
    let from = std::mem::take(&mut *FROM.lock().unwrap_or_else(|e| e.into_inner()));
    let Some(l) = i.location().filter(|_| from.is_empty()) else { return from };
    let f = l.file().replace('\\', "/");
    let f = if f.starts_with('/') || f.contains(':') { f.rsplit('/').next().unwrap_or("") } else { &f };
    format!("{}:{}", f.replace('/', "."), l.line())
}
thread_local! { static TRIED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
/// The same for a thread that helps, whichever it is: it runs no native code and has no number in the lists above, or shares one with the first thread. None: a panic
pub fn tried<T>(f: impl FnOnce() -> T) -> Option<T> {
    let old = TRIED.with(|t| t.replace(true));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
    TRIED.with(|t| t.set(old));
    r.ok()
}
#[inline(always)]
fn held<T>(_k: usize, f: impl FnOnce() -> T) -> Option<T> {
    #[cfg(not(panic = "unwind"))]
    return Some(f());
    #[cfg(panic = "unwind")]
    {
        let h = &HELD[_k];
        let old = h.load(Relaxed);
        h.store(old + 1, Relaxed);
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(f));
        h.store(old, Relaxed);
        r.ok()
    }
}

/// Any function in a guard. What it owns when it falls is lost.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub fn catch<T>(f: impl FnOnce() -> T) -> Option<T> {
    #[repr(C)]
    struct D<F, T>(Option<F>, Option<T>, usize);
    // a function of this kind that calls nothing may use memory below its stack, which Windows overwrites with every fault that somebody helps with
    #[inline(never)]
    fn call<T, F: FnOnce() -> T>(f: F, k: usize) -> Option<T> { held(k, f) }
    plain! { fn go<T, F: FnOnce() -> T>(d: u64, _: u64) -> u64 { let d = unsafe { &mut *(d as *mut D<F, T>) }; let f = d.0.take().unwrap(); d.1 = call(f, d.2); 0 } }
    let k = mine();
    let mut d = D(Some(f), None, k);
    fn of<T, F: FnOnce() -> T>(_: &D<F, T>) -> plain!(fn(u64, u64) -> u64) { go::<T, F> }
    let old = HELD[k].load(Relaxed);
    let r = guard(of(&d), &mut d as *mut _ as u64, 0);
    // a fault goes past those who count
    HELD[k].store(old, Relaxed);
    r?;
    d.1
}
/// The same for a method that Java calls, thousands of times for each picture. None: it fell.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
#[inline(always)]
pub fn method(f: NativeFn, vm: &mut Vm, a: A) -> Option<NRes> {
    struct D(NativeFn, *mut Vm, A, usize, u64, Option<Trap>);
    extern "C" fn go(d: u64) -> u64 { let d = unsafe { &mut *(d as *mut D) }; match held(d.3, || (d.0)(unsafe { &mut *d.1 }, d.2)) { Some(Ok(v)) => { d.4 = v; 0 } Some(Err(e)) => { d.5 = Some(e); 1 } None => FELL } }
    let k = mine();
    let mut d = D(f, vm, a, k, 0, None);
    let (land, h) = (&LAND[k], &HELD[k]);
    let (old, n) = (land.load(Relaxed), h.load(Relaxed));
    let r = unsafe { tinydroid_guard1(go, &mut d as *mut D as u64, 0, land) };
    land.store(old, Relaxed);
    match r { 0 => Some(Ok(d.4)), 1 => Some(Err(d.5.take().unwrap())), _ => { h.store(n, Relaxed); None } }
}
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
#[inline(always)]
pub fn method(f: NativeFn, vm: &mut Vm, a: A) -> Option<NRes> { Some(f(vm, a)) }
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
pub fn catch<T>(f: impl FnOnce() -> T) -> Option<T> { Some(f()) }

/// Nobody could help with a fault at `a`. True if the registers now lead to where somebody waits for it.
#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub fn fault(r: &mut Regs, a: u64) -> bool {
    let me = mine();
    if super::jit::fault(r) { AT[me].store(a, Relaxed); return true; }
    let l = LAND[me].load(Relaxed);
    // another thread has another stack
    if l == 0 || l.wrapping_sub(r.sp()) > 64 << 20 { return false; }
    AT[me].store(a, Relaxed);
    r.land(l);
    true
}

/// Can these four bytes be read?
pub fn word(p: u64) -> Option<u32> {
    if p & 3 != 0 || p.wrapping_sub(0x1000) >= (1 << super::cpu::SPACE) - 0x1000 { return None; }
    catch(|| unsafe { (p as usize as *const u32).read_volatile() })
}

#[cfg(all(test, target_os = "linux", target_arch = "aarch64"))]
#[path = "../../../host/src/unix/code.rs"]
mod code;
#[cfg(all(test, target_vendor = "apple"))]
#[path = "../../../host/src/mac/code.rs"]
mod code;
#[cfg(all(test, any(target_os = "linux", target_vendor = "apple"), target_arch = "aarch64"))]
mod tests {
    use super::*;
    use crate::a64::cpu::{Cpu, Stop};
    /// Nothing is ever mapped here: it is inside of the first page that a program may touch at all.
    const NOWHERE: u64 = 0x1230;
    fn cpu(code: &[u32]) -> Cpu { code::catch(11); let mut c = Cpu::default(); c.pc = code.as_ptr() as usize as u64; c }
    /// The memory of this program may lie higher than that of any app on a phone.
    #[test]
    fn addresses_of_this_computer() {
        let (on_stack, on_heap) = ([1u64, 2], Box::new([3u64, 4]));
        for p in [on_stack.as_ptr(), on_heap.as_ptr()] {
            let mut c = cpu(&[]);
            assert_eq!(c.ld::<u64>(p as usize as u64 + 8), unsafe { *p.add(1) });
            assert!(c.stop.is_none(), "{p:p}");
            assert!(word(p as usize as u64).is_some());
        }
    }
    #[test]
    fn a_wild_load_is_a_fault() {
        // nop; ldr x0, [x1]
        let l = [0xd503_201f, 0xf940_0020];
        let mut c = cpu(&l);
        (c.x[0], c.x[1]) = (7, NOWHERE);
        assert_eq!(c.run(10).0, Stop::Fault(NOWHERE));
        assert_eq!((c.x[0], c.pc), (7, l.as_ptr() as usize as u64 + 4));
    }
    #[test]
    fn a_jump_to_nowhere_is_a_fault() {
        // br x1
        let mut c = cpu(&[0xd61f_0020]);
        c.x[1] = NOWHERE;
        assert_eq!(c.run(10).0, Stop::Fault(NOWHERE));
        assert_eq!(c.pc, NOWHERE);
    }
    #[test]
    fn guards_nest() {
        code::catch(11);
        let bad = || unsafe { (NOWHERE as usize as *const u32).read_volatile() };
        // what a function has to keep is still there behind a fall
        let (a, b) = (std::hint::black_box(1.5f64), std::hint::black_box(77u64));
        let r = catch(|| { let i = catch(bad); assert_eq!(address(), NOWHERE); (i, 5) });
        assert_eq!(r, Some((None, 5)));
        assert_eq!(catch(bad), None);
        assert_eq!((a, b), (1.5, 77));
        assert_eq!(word(NOWHERE), None);
    }
    #[test]
    fn a_panic_is_caught() {
        assert_eq!(catch(|| -> u32 { let v: Vec<u32> = vec![]; v[std::hint::black_box(3)] }), None);
        assert_eq!(catch(|| 4), Some(4));
    }
}
