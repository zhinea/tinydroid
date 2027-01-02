//! Work that can be left in the middle and taken up again: it has a stack of its own, on the same thread of the operating system. SQLite needs it,
//! which has no other way to let somebody else go on while it looks through a large table.
//! Where there is no such stack (browser, other processors) the work is done in one go.
use std::ffi::c_void;

/// How far a stack may grow. Only what has been used takes memory; a statement that is compiled again may be deep.
const ROOM: usize = 8 << 20;
pub type Work = unsafe extern "C" fn(*mut c_void);

#[cfg(all(unix, any(target_arch = "x86_64", target_arch = "aarch64")))]
mod way {
    use super::*;
    #[cfg(target_arch = "x86_64")]
    // (saves where this stack is, goes on with the other one; what a function has to keep is on the stack that is left)
    std::arch::global_asm!(
        ".globl tinydroid_swap", "tinydroid_swap:",
        "push rbp", "push rbx", "push r12", "push r13", "push r14", "push r15", "sub rsp, 8", "stmxcsr [rsp]", "fnstcw [rsp + 4]",
        "mov [rdi], rsp", "mov rsp, rsi",
        "ldmxcsr [rsp]", "fldcw [rsp + 4]", "add rsp, 8", "pop r15", "pop r14", "pop r13", "pop r12", "pop rbx", "pop rbp", "ret");
    // (macOS begins the names of functions with a line)
    #[cfg(target_vendor = "apple")]
    std::arch::global_asm!(".globl _tinydroid_swap", ".set _tinydroid_swap, tinydroid_swap");
    #[cfg(target_arch = "aarch64")]
    std::arch::global_asm!(
        ".globl tinydroid_swap", ".p2align 2", "tinydroid_swap:", "sub sp, sp, #176",
        "stp x19, x20, [sp]", "stp x21, x22, [sp, #16]", "stp x23, x24, [sp, #32]", "stp x25, x26, [sp, #48]", "stp x27, x28, [sp, #64]", "stp x29, x30, [sp, #80]",
        "stp d8, d9, [sp, #96]", "stp d10, d11, [sp, #112]", "stp d12, d13, [sp, #128]", "stp d14, d15, [sp, #144]", "mrs x9, fpcr", "str x9, [sp, #160]",
        "mov x9, sp", "str x9, [x0]", "mov sp, x1",
        "ldr x9, [sp, #160]", "msr fpcr, x9", "ldp d14, d15, [sp, #144]", "ldp d12, d13, [sp, #128]", "ldp d10, d11, [sp, #112]", "ldp d8, d9, [sp, #96]",
        "ldp x29, x30, [sp, #80]", "ldp x27, x28, [sp, #64]", "ldp x25, x26, [sp, #48]", "ldp x23, x24, [sp, #32]", "ldp x21, x22, [sp, #16]", "ldp x19, x20, [sp]",
        "add sp, sp, #176", "ret");
    extern "C" {
        fn tinydroid_swap(from: *mut usize, to: usize);
        fn mmap(at: *mut c_void, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut c_void;
        fn munmap(at: *mut c_void, n: usize) -> i32;
        fn mprotect(at: *mut c_void, n: usize, prot: i32) -> i32;
    }
    pub struct Stack { at: *mut c_void, own: usize, back: usize }
    /// Nobody may write below the end of it: a page, and those of macOS are bigger
    const GUARD: usize = if cfg!(target_vendor = "apple") { 16384 } else { 4096 };
    impl Stack {
        /// Something runs on it as soon as `enter` is called.
        pub fn new() -> Option<Box<Stack>> {
            // private, of nobody, and not counted before it is used
            let flags = 2 | if cfg!(target_os = "linux") { 0x20 | 0x4000 } else if cfg!(target_os = "macos") { 0x1000 | 0x40 } else { 0x1000 };
            let at = unsafe { mmap(std::ptr::null_mut(), ROOM, 3, flags, -1, 0) };
            if at as isize == -1 { return None; }
            unsafe { mprotect(at, GUARD, 0); }
            let mut s = Box::new(Stack { at, own: 0, back: 0 });
            unsafe {
                // as `tinydroid_swap` leaves one: control words, six registers, where to go on, and nobody above (a function begins eight bytes off a multiple of 16)
                #[cfg(target_arch = "x86_64")]
                let p = { let p = (at as *mut u8).add(ROOM - 88) as *mut usize; std::ptr::write_bytes(p, 0, 11); *p = 0x1f80 | 0x037f << 32; *p.add(7) = begin as *const () as usize; p };
                // on ARM64: twelve registers, the last one says where to go on, eight for numbers, and the control word
                #[cfg(target_arch = "aarch64")]
                let p = { let p = (at as *mut u8).add(ROOM - 176) as *mut usize; std::ptr::write_bytes(p, 0, 22); *p.add(11) = begin as *const () as usize; p };
                s.own = p as usize;
            }
            Some(s)
        }
        pub fn enter(&mut self) { unsafe { tinydroid_swap(&mut self.back, self.own); } }
        pub fn leave(&mut self) { unsafe { tinydroid_swap(&mut self.own, self.back); } }
    }
    impl Drop for Stack { fn drop(&mut self) { unsafe { munmap(self.at, ROOM); } } }
    extern "C" fn begin() -> ! { super::begin() }
}
#[cfg(windows)]
mod way {
    use super::*;
    extern "system" {
        fn ConvertThreadToFiber(p: *mut c_void) -> *mut c_void;
        fn IsThreadAFiber() -> i32;
        fn CreateFiberEx(commit: usize, reserve: usize, flags: u32, f: unsafe extern "system" fn(*mut c_void), p: *mut c_void) -> *mut c_void;
        fn SwitchToFiber(f: *mut c_void);
        fn DeleteFiber(f: *mut c_void);
    }
    /// The thread itself, as one of them
    static mut HOME: *mut c_void = std::ptr::null_mut();
    pub struct Stack { own: *mut c_void }
    impl Stack {
        pub fn new() -> Option<Box<Stack>> {
            unsafe {
                if HOME.is_null() { if IsThreadAFiber() != 0 { return None; } HOME = ConvertThreadToFiber(std::ptr::null_mut()); if HOME.is_null() { return None; } }
                let own = CreateFiberEx(16 << 10, ROOM, 0, begin, std::ptr::null_mut());
                if own.is_null() { None } else { Some(Box::new(Stack { own })) }
            }
        }
        pub fn enter(&mut self) { unsafe { SwitchToFiber(self.own); } }
        pub fn leave(&mut self) { unsafe { SwitchToFiber(HOME); } }
    }
    impl Drop for Stack { fn drop(&mut self) { unsafe { DeleteFiber(self.own); } } }
    unsafe extern "system" fn begin(_: *mut c_void) { super::begin() }
}
#[cfg(not(any(windows, all(unix, any(target_arch = "x86_64", target_arch = "aarch64")))))]
mod way {
    pub struct Stack;
    impl Stack { pub fn new() -> Option<Box<Stack>> { None } pub fn enter(&mut self) {} pub fn leave(&mut self) {} }
}
use way::Stack;

/// Whose stack this is; null on the usual one
static mut NOW: *mut Fiber = std::ptr::null_mut();
/// One stack that nobody uses is kept for the next.
static mut IDLE: Option<Fiber> = None;
pub struct Fiber { s: Box<Stack>, work: Option<(Work, *mut c_void)> }
fn begin() -> ! {
    loop {
        let f = unsafe { &mut *NOW };
        if let Some((w, p)) = f.work { unsafe { w(p); } }
        // (whoever goes on with it may have moved it in the meantime)
        let f = unsafe { &mut *NOW };
        f.work = None;
        f.s.leave();
    }
}
impl Fiber {
    /// Goes on with it until it ends (true) or steps aside.
    fn on(&mut self) -> bool { unsafe { NOW = self; self.s.enter(); NOW = std::ptr::null_mut(); } self.work.is_none() }
}
/// Does the work; what is left of it if it has stepped aside. `p` has to stay where it is until then.
#[allow(static_mut_refs)]
pub fn run(w: Work, p: *mut c_void) -> Option<Fiber> {
    let f = unsafe { IDLE.take() }.or_else(|| Stack::new().map(|s| Fiber { s, work: None }));
    let Some(mut f) = f else { unsafe { w(p); } return None };
    f.work = Some((w, p));
    more(f)
}
#[allow(static_mut_refs)]
pub fn more(mut f: Fiber) -> Option<Fiber> { if f.on() { unsafe { IDLE = Some(f); } None } else { Some(f) } }
/// Can what runs here step aside?
pub fn inside() -> bool { unsafe { !NOW.is_null() } }
/// Whoever called `run` or `more` goes on; this one does when it is called again.
pub fn aside() { unsafe { if let Some(f) = NOW.as_mut() { f.s.leave(); } } }

#[cfg(all(test, any(windows, all(unix, any(target_arch = "x86_64", target_arch = "aarch64")))))]
mod tests {
    use super::*;
    unsafe extern "C" fn count(p: *mut c_void) { let n = p as *mut f64; for _ in 0..3 { *n = (*n + 1.5) * 2.; aside(); } }
    #[test]
    fn several_take_turns() {
        let mut v = [0f64, 10., 20.];
        let mut l: Vec<Option<Fiber>> = v.iter_mut().map(|x| run(count, x as *mut f64 as *mut c_void)).collect();
        assert!(!inside());
        for _ in 0..2 { l = l.into_iter().map(|f| more(f.unwrap())).collect(); }
        assert!(l.iter().all(|f| f.is_some()));
        assert!(l.into_iter().all(|f| more(f.unwrap()).is_none()));
        assert_eq!(v, [21., 101., 181.]);
    }
}
