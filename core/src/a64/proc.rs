//! The native half of the process: a small kernel for arm64 programs.
//!
//! Android's own linker and libc run unmodified on top of it. Threads made by
//! native code are threads of the virtual machine's scheduler, so a futex, a
//! Java monitor and a looper all wait in the same place.
use super::cpu::*;
use super::elfw;
use super::hle;
use crate::realm::Asked;
use crate::heap::*;
use crate::vfs::*;
use crate::vm::*;
use std::collections::HashMap;

/// What a guest function returns to.
pub type After = fn(&mut Vm, u64, &[u64]) -> NRes;
pub enum FrameKind {
    /// A Java native method; the character is its return type.
    Jni(u8, u32),
    /// Called by the runtime; `After` sees x0.
    Host(After, Vec<u64>),
}
/// `saved`: registers of the native code that was interrupted. What it had called may have to begin again (a
/// class had to be initialised first), and that needs its arguments and the way back. `mask`, `held`: what `Ctx` had there when it began.
pub struct Frame { pub kind: FrameKind, pub vmfp: u32, pub sp: u64, pub lr: u64, pub locals: usize, pub saved: Option<Box<([u64; 31], [[u64; 2]; 8])>>, pub mask: u64, pub held: usize }
impl Frame {
    /// Back to where native code was interrupted
    fn resume(&self, c: &mut Cpu) { if self.vmfp == u32::MAX { return; } c.sp = self.sp; c.pc = self.lr; if let Some(s) = &self.saved { c.x[..31].copy_from_slice(&s.0); c.v[..8].copy_from_slice(&s.1); } }
}
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pend { None, Futex(bool), Until(u64) }
/// A thread's processor state and JNI bookkeeping.
pub struct Ctx { pub cpu: Cpu, pub frames: Vec<Frame>, pub pend: Pend, pub locals: Vec<Ref>, pub exc: Ref, pub tid: u32, pub clear_tid: u64, pub sigmask: u64, pub altstack: (u64, u64), pub started: bool, pub name: String, pub joinable: bool, pub insns: u64, pub egl: u64, pub tail: u64, pub marks: Vec<u32>, pub again: bool, pub sigpend: u64, pub sigs: super::signal::Again, pub oldmask: Option<u64>, pub held: Vec<(u64, Pend)>, pub deputy: u32, pub of: u32, pub late: Vec<super::jni::Late>, /* its JNIEnv, from the first time that somebody asks for it (jni::env) */ pub env: u64,
    // ---- for several hands (crate::hands) ----
    /// what it came home with: where it stopped, or what a function has answered; it draws, so it belongs to the first hand; it has been out before
    pub due: Option<Stop>, pub trap: Option<Trap>, pub tied: bool, pub hot: bool, /* when it last computed for a short while and then waited for another native thread, or woke one (hands.rs) */ pub burst: u64 }
/// Android's runtime blocks these in all of its threads: SIGQUIT, SIGUSR1 and SIGPIPE.
pub const QUIET: u64 = 1 << 2 | 1 << 9 | 1 << 12;
impl Ctx {
    pub fn new(cpu: Cpu, tid: u32) -> Ctx { Ctx { cpu, frames: vec![], pend: Pend::None, locals: vec![0], exc: 0, tid, clear_tid: 0, sigmask: QUIET, altstack: (0, 0), started: false, name: String::new(), joinable: false, insns: 0, egl: 0, tail: 0, marks: vec![], again: false, sigpend: 0, sigs: Default::default(), oldmask: None, held: vec![], deputy: 0, of: 0, late: vec![], env: 0, due: None, trap: None, tied: false, hot: false, burst: 0 } }
}
/// What is mapped from files: from, to, file, offset, protection, who has asked for it (realm.rs)
pub type Map = (u64, u64, String, u64, i32, u16);
#[derive(Default)]
pub struct Proc {
    /// Path.mNativePath, once native code has asked for that field: what it points to is made when somebody reads it
    pub path: u64,
    /// Executable.artMethod, once native code has asked for that field: what it points to is a readable method record
    pub art_method: u64,
    pub ctx: HashMap<u32, Box<Ctx>>, // by VM thread
    pub ready: bool,
    pub scs: bool, /* where a thread's shadow stack got less room than it asked for */ short: std::collections::HashSet<u64>, pub tls: (u8, u32), /* the JNIEnv of the main thread, the table of functions that all begin with, and those of threads that are over */ pub env: u64, pub table: u64, pub envs: Vec<u64>, pub jvm: u64, pub ret: u64, pub park: u64,
    pub sigs: HashMap<u32, [u64; 4]>, pub sigret: u64, pub linker: (u64, u64),
    pub brk: u64,
    pub libs: Vec<(String, u64, u16)>, // opened libraries, where they are, and whose (realm.rs)
    pub near: Vec<(u64, u16)>, // those that came with them
    pub fns: HashMap<String, u64>, // guest addresses looked up by name
    /// variables of the process, if somebody has changed them before there was native code
    vars: Option<Vec<String>>,
    pub weak: Vec<u32>,
    /// addresses of the native methods of apps; the lowest bit says that one gets neither environment nor class (@CriticalNative)
    pub natives: HashMap<u32, u64>,
    pub mids: HashMap<u32, u64>,
    pub stubs: u64,
    pub names: Vec<String>,
    pub patch: Vec<(u64, bool, u64)>,
    pub ff: Vec<super::ff::Lib>,
    pub want: Vec<(String, u64)>,
    pub libc_base: u64,
    pub libc_path: String,
    pub allocs: u64,
    pub bridge: HashMap<u32, u64>,
    /// the thread that makes others, see `born`
    maker: u32,
    pub maps: Vec<Map>,
    pub stack: (u64, u64), // of the main thread
    pub cwd: String, /* what is less important than this the app does not want in the log; 0: nobody has said */ pub least: i32,
    /// how long whoever reads a socket waits, in ns, if somebody has said so (SO_RCVTIMEO), by number
    pub waits: HashMap<i32, u64>,
    /// the program that this process is, if it is not an app; who of it is here, what that has mapped, and the others (child.rs)
    pub exe: String, /* with what it was started */ line: Vec<String>, pub who: super::child::Who, /* who has started the program */ pub from: u32, pub areas: super::child::Areas, pub aside: Vec<Box<super::child::Task>>, /* how the program itself has ended, by which signal if it was one, and whether nobody is left */ pub code: Option<i32>, pub fell: i32, pub empty: bool, /* the open files of its jobs (adb/exec.rs) */ pub spare: Vec<Option<crate::vfs::Fd>>, /* which of its descriptors end with execve */ pub ends: std::collections::BTreeSet<i32>,
    pub count: u64,
    pub hle_calls: u64,
    /// how often each of our functions was called the long way, by number
    pub tally: Vec<u64>,
    /// and the system calls
    pub svcs: Vec<u64>,
    pub gl: super::gl::Gl,
    pub sound: super::sound::Sound,
    pub timers: super::timer::Timers,
    /// by looper: its timer for the beat, and who waits for it (when, function, argument)
    pub beats: HashMap<u32, (i32, std::collections::VecDeque<(u64, u64, u64)>)>,
}
pub type MethodIdx = u32;

const ENOSYS: i64 = -38;
fn e(r: Result<u64, i32>) -> i64 { match r { Ok(v) => v as i64, Err(e) => -(e as i64) } }
pub unsafe fn cstr(p: u64) -> String { if p == 0 { return String::new(); } std::ffi::CStr::from_ptr(p as usize as *const std::ffi::c_char).to_string_lossy().into_owned() }
pub(super) fn r64(p: u64) -> u64 { unsafe { (p as usize as *const u64).read_unaligned() } }
pub(super) fn w64(p: u64, v: u64) { unsafe { (p as usize as *mut u64).write_unaligned(v) } }
pub(super) fn r32(p: u64) -> u32 { unsafe { (p as usize as *const u32).read_unaligned() } }
pub(super) fn w32(p: u64, v: u32) { unsafe { (p as usize as *mut u32).write_unaligned(v) } }
pub(super) fn sl<'a>(p: u64, n: u64) -> &'a mut [u8] { if n == 0 { &mut [] } else { unsafe { std::slice::from_raw_parts_mut(p as usize as *mut u8, n as usize) } } }

impl Vm {
    pub fn proc(&mut self) -> &'static mut Proc { let p: *mut Proc = &mut *self.ext.native; unsafe { &mut *p } }
    pub fn ctx(&mut self) -> Option<&'static mut Ctx> { let t = self.t().id; self.proc().ctx.get_mut(&t).map(|c| unsafe { &mut *(&mut **c as *mut Ctx) }) }
}

/// Map a program the way a kernel does. Returns (base, entry, phdr, phnum, interpreter).
fn load_elf(vm: &mut Vm, path: &str) -> Result<(u64, u64, u64, u64, String), String> {
    let fd = vm.ext.files.open(path, 0, 0).map_err(|e| format!("{path}: errno {e}"))?;
    let mut reservation = None;
    let result = load_segments(vm, fd, path, &mut reservation);
    let _ = vm.ext.files.close(fd);
    if result.is_err() { if let Some((a, n)) = reservation { super::child::unmap(vm, a, n); } }
    result
}
fn load_segments(vm: &mut Vm, fd: i32, path: &str, reservation: &mut Option<(u64, u64)>) -> Result<(u64, u64, u64, u64, String), String> {
    let mut h = [0u8; 1024];
    let read = vm.ext.files.read(fd, &mut h, Some(0), &mut |_| {}).ok().flatten().unwrap_or(0);
    if read < 64 || h[4..6] != [2, 1] { return Err(format!("{path}: not a 64-bit little-endian ELF")); }
    if &h[..4] != b"\x7fELF" { return Err(format!("{path}: not ELF")); }
    let g16 = |o: usize| u16::from_le_bytes([h[o], h[o + 1]]) as u64;
    let g32 = |o: usize| u32::from_le_bytes(h[o..o + 4].try_into().unwrap());
    let g64 = |o: usize| u64::from_le_bytes(h[o..o + 8].try_into().unwrap());
    let (entry, phoff, phn) = (g64(24), g64(32) as usize, g16(56));
    if !matches!(g16(16), 2 | 3) || g16(18) != 183 || g16(54) != 56 { return Err(format!("{path}: invalid ARM64 ELF")); }
    if phoff.saturating_add(phn as usize * 56) > read { return Err(format!("{path}: its head is too long")); }
    let seg: Vec<(u32, u64, u64, u64, u64, u32)> = (0..phn as usize).map(|i| { let o = phoff + i * 56; (g32(o), g64(o + 8), g64(o + 16), g64(o + 32), g64(o + 40), g32(o + 4)) }).collect();
    let size = vm.ext.files.fstat(fd).map_err(|e| format!("{path}: stat: {e}"))?.size;
    for s in seg.iter().filter(|s| s.0 == 1 || s.0 == 3) {
        if s.3 != 0 && s.1.checked_add(s.3).is_none_or(|n| n > size) || s.0 == 1 && (s.3 > s.4 || s.2.checked_add(s.4).is_none_or(|n| n >= 1 << 47) || s.3 != 0 && (s.1 ^ s.2) & 4095 != 0) {
            return Err(format!("{path}: invalid ELF segment"));
        }
    }
    let end = seg.iter().filter(|s| s.0 == 1).map(|s| s.2 + s.4).max().unwrap_or(0) + 4095 & !4095;
    // a program that says where it lies: static ones may
    let from = if g16(16) == 2 { seg.iter().filter(|s| s.0 == 1).map(|s| s.2 & !4095).min().unwrap_or(0) } else { 0 };
    if end <= from || entry < from || entry >= end { return Err(format!("{path}: invalid ELF entry")); }
    let flags = if g16(16) != 2 || from == 0 && !cfg!(all(target_os = "macos", target_arch = "aarch64")) { 0x22 } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) { 0x100022 } else { 0x32 };
    let at = mmap(vm, from, end - from, 0, flags, -1, 0).map_err(|e| format!("reserve: {e}"))?;
    *reservation = Some((at, end - from));
    let base = at - from;
    let mut interp = String::new();
    for s in &seg {
        if s.0 == 3 {
            let mut b = [0u8; 256];
            let n = s.3 as usize;
            if !(2..=b.len()).contains(&n) || vm.ext.files.read(fd, &mut b[..n], Some(s.1), &mut |_| {}) != Ok(Some(n)) || b[n - 1] != 0 { return Err(format!("{path}: invalid ELF interpreter")); }
            interp = String::from_utf8_lossy(&b[..n - 1]).into_owned();
        }
        if s.0 != 1 || s.4 == 0 { continue; }
        let pg = s.2 & 4095;
        let va = base + s.2 - pg;
        let rights = if cfg!(all(target_os = "macos", target_arch = "aarch64")) { ((s.5 & 4) >> 2 | s.5 & 2 | (s.5 & 1) << 2) as i32 } else { 3 };
        if s.3 != 0 { mmap(vm, va, s.3 + pg, rights, 0x12, fd, s.1 - pg).map_err(|e| format!("segment: {e}"))?; }
        // what the program does not write to is the same for its children
        if !cfg!(all(target_os = "macos", target_arch = "aarch64")) && s.5 & 2 == 0 && s.3 != 0 { super::child::mapped(vm, va, s.3 + pg, 1, false, true); }
        let fe = base + s.2 + s.3;
        let pe = if s.3 == 0 { va } else { fe + 4095 & !4095 };
        let me = base + s.2 + s.4;
        if s.4 > s.3 { if pe > fe { sl(fe, pe.min(me) - fe).fill(0); } if me > pe { mmap(vm, pe, me - pe, rights, 0x32, -1, 0).map_err(|e| format!("bss: {e}"))?; } }
    }
    // where that list lies in memory; Go begins its programs above 0
    let list = seg.iter().find(|s| s.0 == 1 && s.1 <= phoff as u64 && (phoff as u64) < s.1 + s.3).map_or(phoff as u64, |s| s.2 + (phoff as u64 - s.1));
    Ok((base, base + entry, base + list, phn, interp))
}
const GUARD: u64 = 16 << 20;
/// Room for the stack of the main thread, as on a phone; what nobody touches costs nothing
const STACK: u64 = 8 << 20;
/// Host mappings never need execution rights. The software page table needs them for fetches.
fn protection(prot: i32) -> i32 { if !cfg!(all(target_os = "macos", target_arch = "aarch64")) && prot & 4 != 0 { prot & !4 | 1 } else { prot } }
/// Anonymous, file and fixed mappings.
pub fn mmap(vm: &mut Vm, addr: u64, len: u64, prot: i32, flags: i32, fd: i32, off: u64) -> Result<u64, i32> {
    let f = &mut vm.ext.files;
    let (exec, want) = (prot & 4 != 0, prot);
    // code stays as it is in the file, so that its pages can be dropped at any time
    let prot = protection(prot);
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        if off & 4095 != 0 || prot & !7 != 0 || len == 0 || flags & 3 == 0 { return Err(EINVAL); }
        if flags & 3 != 2 && flags & 0x23 != 1 { return Err(95); }
        if flags & 0x20 == 0 && fd < 0 { return Err(EBADF); }
    }
    let (mut path, mut file) = (String::new(), false);
    let r = if flags & 0x20 != 0 || fd < 0 { f.fs.mmap(addr, len as usize, prot, flags, None, 0)? } else {
        let h = f.get(fd)?;
        let h = h.borrow();
        path = h.path.clone();
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        if flags & 1 != 0 && !matches!(h.kind, FKind::File(_) | FKind::Mem(_)) { return Err(95); }
        match &h.kind {
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            FKind::Bytes(b) => {
                let pages = f.fs.pages()?;
                let a = pages.location(addr, len as usize, flags)?;
                let n = (len as usize).next_multiple_of(4096);
                let start = (off as usize).min(b.len());
                pages.file(a, n, prot as u8, &b[start..(start + n).min(b.len())])?
            }
            #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
            FKind::Bytes(b) => { let p = f.fs.mmap(addr, len as usize, 3, flags & 0x10 | 0x22, None, 0)?; let s = (off as usize).min(b.len()); let n = (b.len() - s).min(len as usize); sl(p, n as u64).copy_from_slice(&b[s..s + n]); p }
            FKind::Zero => f.fs.mmap(addr, len as usize, prot, flags | 0x20, None, 0)?,
            k => { let x = h.place(&mut *f.fs, want, flags & 1 != 0, len)?; if let FKind::Mem(m) = k { path = m.called(); } file = true; f.fs.mmap(addr, len as usize, prot, flags, Some(x), off)? }
        }
    };
    super::child::mapped(vm, r, len, prot, flags & 1 != 0, file);
    let (p, realm) = (vm.proc(), vm.realm());
    if flags & 0x10 != 0 || !path.is_empty() { cut(&mut p.maps, r, len); }
    if path.is_empty() { return Ok(r); }
    let lc = path.ends_with("/libc.so");
    if prot & 2 != 0 && flags & 1 == 0 && path.starts_with("/system/lib64/") { apart(vm, fd, r, off, len); }
    let ff = if exec && (path.contains("ffmpeg") || path.contains("avcodec")) { path.clone() } else { String::new() };
    p.maps.push((r, r + len, path, off, if exec { prot | 4 } else { prot }, realm));
    if lc { hle::mapped(vm, r, off, len, exec); }
    if !ff.is_empty() { super::ff::mapped(vm, r, off, &ff); }
    Ok(r)
}

/// This part of the memory is not from a file any more. What lies before and behind it stays.
pub fn cut(l: &mut Vec<Map>, a: u64, n: u64) {
    let e = a + (n + 4095 & !4095);
    if l.iter().any(|m| m.0 < e && a < m.1) { *l = l.drain(..).flat_map(|m| { let b = m.0.max(e); [(b, m.1, m.2.clone(), m.3 + (b - m.0), m.4, m.5), (m.0, m.1.min(a), m.2, m.3, m.4, m.5)] }).filter(|m| m.0 < m.1).collect(); }
}
/// mremap: `n` bytes are at `to` now that were `o` bytes at `a`. Databases that grow do that.
fn moved(l: &mut Vec<Map>, a: u64, o: u64, to: u64, n: u64) {
    let m = l.iter().find(|m| m.0 <= a && a < m.1).map(|m| (to, to + n, m.2.clone(), m.3 + (a - m.0), m.4, m.5));
    cut(l, a, o);
    cut(l, to, n);
    l.extend(m);
}
/// A thread of a realm has got memory: whose is it, if the realm ends? `by`: whoever has called mmap
fn asked(vm: &mut Vm, at: u64, n: u64, flags: u64, by: u64) {
    let n = n + 4095 & !4095;
    let realm = vm.t().realm;
    let own = vm.proc().maps.iter().any(|m| m.0 <= by && by < m.1 && m.5 == realm);
    // (a part of what is there already may be put there anew, and the linker does that for variables that are not in the file; libc asks for a stack that need not be there yet)
    let k = match (flags & 0x10 != 0, own) { (false, true) => Asked::Whole, _ if flags & 0x20 == 0 => return, (true, _) => Asked::Within, _ if flags & 0x4000 != 0 => Asked::Stack, _ => return };
    let l = &mut vm.realms.all[realm as usize].asked;
    if k == Asked::Within && l.iter().any(|x| x.0 <= at && at + n <= x.1) { return; }
    l.push((at, at + n, k));
}
/// And it has given some of that back.
fn given(vm: &mut Vm, at: u64, n: u64) {
    let (e, realm) = (at + (n + 4095 & !4095), vm.t().realm);
    let l = &mut vm.realms.all[realm as usize].asked;
    if l.iter().any(|x| x.0 < e && at < x.1) { *l = l.drain(..).flat_map(|(f, t, k)| [(f, t.min(at), k), (f.max(e), t, k)]).filter(|x| x.0 < x.1).collect(); }
}
/// One of its threads is not there any more, and nobody looks into its stack. What libc knows about the thread lies behind that, and stays.
pub fn stack_left(vm: &mut Vm, realm: u16, tls: u64) {
    if tls == 0 { return; }
    let Some(end) = super::trap::catch(|| tls.min(r64(tls - 8)).min(r64(tls + 8)) & !4095) else { return };
    if let Some(x) = vm.realms.all[realm as usize].asked.iter_mut().find(|x| x.2 == Asked::Stack && x.0 < end && end < x.1) { (x.1, x.2) = (end, Asked::Within); }
}
/// A realm is over, and nobody runs its code any more. What its libraries have asked for goes, and where they were loaded it is as in their files again: they stay there themselves,
/// for the linker still knows them. What libc has stays, too: it is the same for all.
pub fn left(vm: &mut Vm, realm: u16) {
    for (a, e, k) in std::mem::take(&mut vm.realms.all[realm as usize].asked) {
        if k == Asked::Whole { super::jit::invalidate(a, e - a); super::child::unmap(vm, a, e - a); }
        if k == Asked::Within { vm.ext.files.fs.madvise(a, (e - a) as usize, 4); }
    }
    let l: Vec<_> = vm.proc().maps.iter().filter(|m| m.5 == realm).map(|m| (m.0, m.1, m.4)).collect();
    for (a, e, prot) in l { super::jit::invalidate(a, e - a); if prot & 2 != 0 { vm.ext.files.fs.madvise(a, (e - a) as usize, 4); } }
}

/// Libraries of the system are linked before any app is there. Here they are linked together with the library that wants them,
/// so libz could end up with parts of another zlib that an app has brought along. DF_SYMBOLIC makes them look at themselves first.
fn apart(vm: &mut Vm, fd: i32, at: u64, off: u64, len: u64) {
    let mut h = [0u8; 1024];
    let _ = vm.ext.files.read(fd, &mut h, Some(0), &mut |_| {});
    let g = |o: usize| h.get(o..o + 8).map_or(0, |b| u64::from_le_bytes(b.try_into().unwrap()));
    for i in 0..g(56) as usize & 0xffff {
        let p = 64 + i * 56;
        if g(p) as u32 != 2 || g(p + 8) < off || g(p + 8) + g(p + 32) > off + len { continue; }
        for k in 0..g(p + 32) / 16 { let d = at + g(p + 8) - off + k * 16; match r64(d) { 0 => break, 30 => w64(d + 8, r64(d + 8) | 2), _ => {} } }
    }
}
/// What an app finds among its variables
const ENV: [&str; 9] = ["PATH=/system/bin:/system/xbin", "BOOTCLASSPATH=/system/framework/framework.jar", "ANDROID_ROOT=/system", "ANDROID_DATA=/data", "ANDROID_STORAGE=/storage", "EXTERNAL_STORAGE=/sdcard", "ANDROID_ART_ROOT=/apex/com.android.art", "ANDROID_I18N_ROOT=/apex/com.android.i18n", "ANDROID_TZDATA_ROOT=/apex/com.android.tzdata"];
/// The variables of the process, as "name=value". Native code has them in its own memory and may change them there, so once there is some they are read from there
pub fn environ(vm: &mut Vm) -> Vec<String> {
    match variables(vm) { Some(at) => super::child::texts(r64(at)), None => vm.proc().vars.clone().unwrap_or_else(|| ENV.map(String::from).to_vec()) }
}
/// Where their list is once there is native code: that of libc, or that of a realm (own.rs)
pub fn variables(vm: &mut Vm) -> Option<u64> { match vm.realms.all.get(vm.realm() as usize).map_or(0, |r| r.vars) { 0 => vm.proc().fns.get("environ").copied(), at => Some(at) } }
/// setenv, and without a value unsetenv
pub fn set_environ(vm: &mut Vm, name: &str, value: Option<&str>) {
    let mine = |s: &str| s.strip_prefix(name).is_some_and(|r| r.starts_with('='));
    let new = value.map(|v| format!("{name}={v}"));
    let Some(at) = variables(vm) else { let mut l = environ(vm); l.retain(|s| !mine(s)); l.extend(new); vm.proc().vars = Some(l); return };
    // a new list, as somebody may be reading the old one. What was there before stays, as with the function of the C library
    let put = |b: &[u8]| { let a = hle::g_alloc(b.len() as u64, 16); sl(a, b.len() as u64).copy_from_slice(b); a };
    let (mut l, mut e) = (vec![], r64(at));
    while e != 0 && r64(e) != 0 { if !mine(&unsafe { cstr(r64(e)) }) { l.push(r64(e)); } e += 8; }
    l.extend(new.map(|s| put(&[s.as_bytes(), &[0]].concat())));
    l.push(0);
    w64(at, put(&l.iter().flat_map(|x: &u64| x.to_le_bytes()).collect::<Vec<u8>>()));
}
/// Map a program and the linker, with arguments, environment and auxiliary vector on a fresh stack: the registers with which it starts, and where the program
/// itself begins, 0 if it does so at once. `at`: where the linker goes instead when it is done
pub fn image(vm: &mut Vm, path: &str, args: &[String], envs: &[String], at: Option<u64>) -> Result<(Cpu, u64), String> {
    let words = args.len() + envs.len() + 48;
    let strings = args.iter().chain(envs).try_fold(path.len() + 64, |n, s| n.checked_add(s.len() + 1));
    if strings.and_then(|n| n.checked_add(words * 8)).is_none_or(|n| n > STACK as usize - 4096) { return Err("program arguments exceed stack".into()); }
    let (_, entry, ph, phn, interp) = load_elf(vm, path)?;
    // a static program needs no linker
    let alone = interp.is_empty();
    let (ib, ie, ..) = if alone { (0, entry, 0, 0, interp) } else { load_elf(vm, &interp)? };
    let end = vm.proc().maps.iter().filter(|m| m.2.ends_with("/linker64")).map(|m| m.1).max().unwrap_or(ib);
    vm.proc().linker = (ib, end);
    let size = STACK;
    let st = mmap(vm, 0, size, 3, 0x22, -1, 0).map_err(|e| format!("stack: {e}"))?;
    vm.proc().stack = (st, st + size);
    let mut top = st + size - 4096;
    let mut puts = |s: &str| { top -= s.len() as u64 + 1; sl(top, s.len() as u64).copy_from_slice(s.as_bytes()); sl(top + s.len() as u64, 1)[0] = 0; top };
    let exe = puts(path);
    let args: Vec<u64> = args.iter().map(|s| puts(s)).collect();
    let envs: Vec<u64> = envs.iter().map(|s| puts(s)).collect();
    let plat = puts("aarch64");
    top = (top & !15) - 16;
    vm.host.random(sl(top, 16));
    let rnd = top;
    let mut v: Vec<u64> = vec![args.len() as u64];
    v.extend(&args);
    v.push(0);
    v.extend(&envs);
    v.push(0);
    // AT_HWCAP: floating point, SIMD, and the optional parts every phone has: AES, PMULL, SHA, CRC32
    for (k, x) in [(3u64, ph), (4, 56), (5, phn), (6, 4096), (7, ib), (8, 0), (9, at.filter(|_| !alone).unwrap_or(entry)), (11, 10085), (12, 10085), (13, 10085), (14, 10085), (15, plat), (16, 0xfb), (17, 100), (23, 0), (25, rnd), (26, 0), (31, exe), (0, 0)] { v.push(k); v.push(x); }
    let sp = (top - v.len() as u64 * 8) & !15;
    for (i, x) in v.iter().enumerate() { w64(sp + i as u64 * 8, *x); }
    let mut cpu = Cpu::default();
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        let pages = vm.ext.files.fs.pages().map_err(|e| format!("guest page table: {e}"))?;
        *pages.buffers.borrow_mut() = std::rc::Rc::downgrade(&vm.heap.buffers);
        *pages.externs.borrow_mut() = std::rc::Rc::downgrade(&vm.heap.externs);
        cpu.memory = Some(pages);
    }
    cpu.pc = ie;
    cpu.sp = sp;
    Ok((cpu, if alone { 0 } else { entry }))
}
/// This process is a program that an app has started. It runs with the rest of the device from now on: no Java but for what every thread needs.
pub fn program(vm: &mut Vm, p: &crate::vm::Program) -> Result<(), String> {
    vm.proc().ready = true;
    vm.proc().cwd = if p.cwd.is_empty() { "/".into() } else { p.cwd.clone() };
    super::child::begin(vm, p.me[0] as u32, p.me[1] as u32);
    for s in (1..=64).filter(|s| p.me[3] >> (s - 1) & 1 != 0) { vm.proc().sigs.insert(s, [1, 0, 0, 0]); }
    (vm.proc().exe, vm.proc().line) = (p.path.clone(), p.args.clone());
    hle::install(vm)?;
    let ret = vm.proc().ret;
    let (cpu, entry) = image(vm, &p.path, &p.args, &p.env, Some(ret))?;
    let tid = vm.main_tid;
    let mut c = Box::new(Ctx::new(cpu, tid));
    c.started = true;
    c.sigmask = p.me[2];
    // when everything is linked, and before the program begins
    let linked: After = |vm, _, st| {
        hle::patch_libc(vm);
        let c = vm.ctx().unwrap();
        c.cpu.pc = st[0];
        c.frames.push(Frame { kind: FrameKind::Host(|_, _, _| Ok(0), vec![]), vmfp: u32::MAX, sp: 0, lr: 0, locals: 1, saved: None, mask: c.sigmask, held: 0 });
        Err(Trap::Yield)
    };
    c.frames.push(Frame { kind: if entry == 0 { FrameKind::Host(|_, _, _| Ok(0), vec![]) } else { FrameKind::Host(linked, vec![entry]) }, vmfp: u32::MAX, sp: 0, lr: 0, locals: 1, saved: None, mask: c.sigmask, held: 0 });
    vm.proc().ctx.insert(tid, c);
    let k = vm.boot("Ltinydroid/Sys;");
    let m = vm.method(k, "nativeThread", "()V");
    let t = vm.thread(tid);
    (t.host, t.dead, t.wait) = (false, false, Wait::None);
    crate::interp::push_call(vm, t, m, &[], FK_BASE);
    Ok(())
}
/// Is the program still there? It may have fallen without a word.
pub fn lives(vm: &mut Vm) -> bool { let t = vm.main_tid; vm.threads.get(t as usize).is_some_and(|x| x.as_ref().is_some_and(|x| !x.dead)) && vm.proc().ctx.contains_key(&t) }
/// Start the native process: main program, linker, libc.
pub fn start(vm: &mut Vm) -> Result<(), String> {
    if vm.proc().ready { return Ok(()); }
    vm.proc().cwd = "/".into();
    hle::install(vm)?;
    let ld = format!("LD_LIBRARY_PATH={}:/apex/com.android.conscrypt/lib64", places(vm));
    let envs: Vec<String> = std::iter::once(ld).chain(environ(vm)).collect();
    let (cpu, _) = image(vm, hle::APP, &[hle::APP.into()], &envs, None)?;
    vm.proc().ready = true;
    let tid = vm.main_tid;
    let mut c = Box::new(Ctx::new(cpu, tid));
    c.tied = true;
    c.frames.push(Frame { kind: FrameKind::Host(|_, _, _| Ok(0), vec![]), vmfp: u32::MAX, sp: 0, lr: 0, locals: 1, saved: None, mask: c.sigmask, held: 0 });
    vm.proc().ctx.insert(tid, c);
    // nothing can block this early: run it to the end
    let save = vm.cur;
    vm.cur = vm.thread(tid);
    let r = loop {
        match pump(vm, 1 << 20) { Err(Trap::Yield) => continue, Ok(_) => break Ok(()), Err(t) => break Err(format!("native start: {}", why(&t))) }
    };
    vm.cur = save;
    if let Some(c) = vm.proc().ctx.get_mut(&tid) { c.tied = false; }
    if r.is_ok() {
        hle::patch_libc(vm);
        // the linker has read it. Programs that native code starts would find these libraries before their own
        set_environ(vm, "LD_LIBRARY_PATH", None);
        super::jni::setup(vm);
        let k = vm.new_thread("maker");
        vm.thread(k).held = true;
        match born(vm, tid, k) { Ok(c) => { c.sigmask = !0; vm.proc().maker = k; } Err(t) => vm.log(5, "native", &format!("no thread that makes others: {}", why(&t))) }
    }
    if let Some(w) = super::jit::why() { vm.log(5, "native", &format!("native code is only interpreted, which is slow: {w}")); }
    r
}
fn why(t: &Trap) -> String { match t { Trap::New(c, m) => format!("{c} {m}"), Trap::Block(w) => format!("blocked {w:?}"), Trap::Exit(c) => format!("exit {c}"), _ => "trap".into() } }

/// The guest code of the current thread, here and now until its top frame returns. No other hand gets it meanwhile, and if it waits for a lock those who
/// may have it go on.
fn here(vm: &mut Vm) -> NRes {
    let c = vm.ctx().unwrap();
    let was = std::mem::replace(&mut c.tied, true);
    let (begun, mut said) = (vm.host.now(), false);
    // rare otherwise: tests see what comes of it
    if crate::hands::eager() { crate::hands::others(vm); }
    let r = loop {
        match pump(vm, 1 << 20) {
            Err(Trap::Yield) => {}
            // it asks again
            Err(Trap::Block(Wait::Futex(f))) if vm.host.now() < begun + 3_000_000_000 => {
                c.pend = Pend::None;
                if !said && vm.host.now() > begun + 200_000_000 { said = true; stuck(vm, c, f); }
                crate::hands::others(vm);
            }
            r => break r,
        }
    };
    c.tied = was;
    r
}
/// Nobody gives this lock back. That is not supposed to happen: who does what?
#[cold]
fn stuck(vm: &mut Vm, c: &Ctx, lock: u64) {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if SAID.swap(true, std::sync::atomic::Ordering::Relaxed) { return; }
    let s = format!("nobody gives back the lock at {lock:x} ({:x}): {}\n{}", r32(lock), report(vm, c, &Stop::Budget), stacks(vm));
    for l in s.lines().take(150) { vm.log(5, "native", l); }
}
/// Where the libraries of the app are
pub fn places(vm: &Vm) -> String {
    let own = format!("/data/app/{}-1/", vm.ext.fw.pkg);
    let mut l = format!("{own}lib/arm64:/data/app-lib/{}", vm.ext.fw.pkg);
    for d in vm.ext.fw.inside.iter().filter(|d| d.starts_with(&own)) { l += ":"; l += d; }
    l
}
/// Give the current thread a native context.
pub fn attach(vm: &mut Vm) -> Result<&'static mut Ctx, Trap> {
    if let Some(c) = vm.ctx() { return Ok(c); }
    let (id, by) = (vm.t().id, match vm.proc().maker { 0 => vm.main_tid, k => k });
    born(vm, by, id)
}
/// Let thread `by` call libc's own pthread_create for thread `id`, which gets its registers, its stack and all that belongs to a thread of the C library.
/// Nobody who works lends his registers for that: he may have been stopped in the middle of something, with a lock that is needed here. So the first
/// thing that the main thread does is to make one that only makes others.
fn born(vm: &mut Vm, by: u32, id: u32) -> Result<&'static mut Ctx, Trap> {
    let (pc, park) = (sym(vm, "pthread_create")?, vm.proc().park);
    let p = vm.proc();
    let mc = p.ctx.get_mut(&by).unwrap();
    let mc: &'static mut Ctx = unsafe { &mut *(&mut **mc as *mut Ctx) };
    let (save, mask) = (mc.cpu.clone(), mc.sigmask);
    // a signal handler may be running below
    let low = p.ctx.get(&mc.deputy).map_or(save.sp, |d| if (save.sp.saturating_sub(8 << 20)..save.sp).contains(&d.cpu.sp) { d.cpu.sp } else { save.sp });
    let sp = (low - 512) & !15;
    mc.cpu.sp = sp;
    mc.cpu.x[0] = sp + 256;
    mc.cpu.x[1] = 0;
    mc.cpu.x[2] = park;
    mc.cpu.x[3] = 0;
    mc.cpu.x[30] = p.ret;
    mc.cpu.pc = pc;
    // the new one inherits this
    if by == p.maker { mc.sigmask = QUIET; }
    let deep = mc.frames.len();
    mc.frames.push(Frame { kind: FrameKind::Host(|_, x, _| Ok(x), vec![]), vmfp: u32::MAX, sp: 0, lr: 0, locals: mc.locals.len(), saved: None, mask: mc.sigmask, held: mc.held.len() });
    let cur = vm.cur;
    vm.cur = vm.thread(by);
    p.bridge.insert(by, id as u64); // the next clone of this thread is for `id`; others, which may go on while it waits for a lock, make their own
    let mut r = here(vm);
    p.bridge.remove(&by);
    mc.cpu = save;
    mc.sigmask = mask;
    mc.frames.truncate(deep);
    if let Ok(x) = r { r = if x == 0 { Ok(0) } else { Err(Trap::New("Ljava/lang/OutOfMemoryError;", format!("pthread_create failed: {x}"))) }; }
    // let the new thread reach its parking place
    vm.cur = vm.thread(id);
    if r.is_ok() {
        r = match vm.ctx() {
            None => Err(Trap::New("Ljava/lang/InternalError;", "no native thread".into())),
            Some(c) => { c.frames.push(Frame { kind: FrameKind::Host(|_, x, _| Ok(x), vec![]), vmfp: u32::MAX, sp: 0, lr: 0, locals: c.locals.len(), saved: None, mask: c.sigmask, held: c.held.len() }); here(vm) }
        };
    }
    let c = vm.ctx();
    // (libc keeps the number of the process with each thread, and gives it to those that this one makes)
    if let (true, Some(c)) = (vm.t().realm != 0, &c) { let p = r64(c.cpu.tpidr + 8) + 20; w32(p, r32(p) & 1 << 31 | vm.pid()); }
    vm.cur = cur;
    r.map(|_| c.unwrap())
}
/// Address of an exported guest function, looked up once.
pub fn sym(vm: &mut Vm, n: &str) -> Result<u64, Trap> {
    if let Some(a) = vm.proc().fns.get(n) { return Ok(*a); }
    Err(Trap::New("Ljava/lang/UnsatisfiedLinkError;", format!("no native symbol {n}")))
}
/// Begin a guest call on the current thread. The caller then returns `pump`.
pub fn begin(vm: &mut Vm, c: &mut Ctx, pc: u64, x: &[u64], d: &[u64], stack: &[u64], kind: FrameKind) {
    let ret = vm.proc().ret;
    let saved = if c.frames.is_empty() { None } else { Some(Box::new((c.cpu.x[..31].try_into().unwrap(), c.cpu.v[..8].try_into().unwrap()))) };
    c.frames.push(Frame { kind, vmfp: vm.t().fp, sp: c.cpu.sp, lr: c.cpu.pc, locals: c.locals.len(), saved, mask: c.sigmask, held: c.held.len() });
    let sp = (c.cpu.sp - 256 - stack.len() as u64 * 8) & !15;
    for (i, v) in stack.iter().enumerate() { w64(sp + i as u64 * 8, *v); }
    c.cpu.sp = sp;
    for (i, v) in x.iter().enumerate() { c.cpu.x[i] = *v; }
    for (i, v) in d.iter().enumerate() { c.cpu.v[i] = [*v, 0]; }
    c.cpu.x[30] = ret;
    c.cpu.pc = pc;
}
/// Call a guest function from inside a native method and hand x0 to `after`.
pub fn call(vm: &mut Vm, pc: u64, x: &[u64], after: After, st: &[u64]) -> NRes {
    let c = attach(vm)?;
    let fp = vm.t().fp;
    if c.frames.last().map_or(true, |f| f.vmfp != fp || c.frames.len() == 0) { begin(vm, c, pc, x, &[], &[], FrameKind::Host(after, st.to_vec())); }
    pump(vm, SLICE)
}
/// A small function of the guest's, asked in the middle of a native method that goes on with the answer: it does not come back before there is one. What
/// would be asked again from the start could not tell which of its questions had been under way.
pub fn ask(vm: &mut Vm, pc: u64, x: &[u64]) -> NRes {
    let c = attach(vm)?;
    let deep = c.frames.len();
    begin(vm, c, pc, x, &[], &[], FrameKind::Host(|_, x, _| Ok(x), vec![]));
    match here(vm) {
        Err(Trap::Block(_) | Trap::Yield) => {
            while c.frames.len() > deep { let f = c.frames.pop().unwrap(); f.resume(&mut c.cpu); c.locals.truncate(f.locals.max(1)); }
            c.pend = Pend::None;
            Err(Trap::New("Ljava/lang/InternalError;", "native code waits for something that does not come".into()))
        }
        r => r,
    }
}
/// Is a call of native code for the frame on top under way?
pub fn going(vm: &mut Vm) -> bool { let fp = vm.t().fp; vm.ctx().is_some_and(|c| c.frames.last().is_some_and(|f| f.vmfp == fp)) }
/// Where the processor was before this call.
pub const SLICE: u32 = 150_000;

/// Run the current thread's guest code until its top frame returns or
/// something has to happen outside of it.
pub fn pump(vm: &mut Vm, budget: u32) -> NRes { go(vm, budget, false) }
/// Let the current thread go on in native code for a turn because somebody else needs that (`hands::others`). The end of the call that is under way
/// belongs to whoever has made it, and so does what has to be done in Java: they find it when their own turn comes.
pub fn nudge(vm: &mut Vm) {
    match go(vm, SLICE, true) {
        Err(Trap::Block(w)) => vm.t().wait = w,
        Err(Trap::Yield) => {}
        Err(t) => vm.ctx().unwrap().trap = Some(t),
        Ok(_) => unreachable!("a call that nobody waits for has ended"),
    }
}
fn go(vm: &mut Vm, budget: u32, nudged: bool) -> NRes {
    let c = vm.ctx().unwrap();
    let p = vm.proc();
    // with translated code nobody knows how long so many instructions take: there the clock says when a slice is over
    let begun = if super::jit::on() && vm.slice == 0 { vm.host.now() } else { u64::MAX };
    let end = begun.saturating_add(budget as u64 * 10);
    // tests let everybody run only so far at a time: whoever calls native code finds it under way then
    let mut left = if end != u64::MAX { u32::MAX } else if vm.slice != 0 { vm.slice as u32 } else { budget };
    let mut turns = 0u32;
    c.cpu.excl = 0;
    let told = &mut unsafe { &mut *(&mut vm.ext.fw as *mut crate::fw::Fw) }.ledger;
    use crate::fw::ledger::{self, ticks};
    if let Some(t) = c.trap.take() { return Err(t); }
    loop {
        if c.sigpend & !c.sigmask != 0 {
            // It came home with something that is not done yet, a call or its return to Java. That is asked again after the handler, which has registers of its own
            if let Some(Stop::Svc | Stop::Hle(_)) = c.due.take() { c.cpu.pc -= 4; }
            super::signal::pending(vm, c);
        }
        let from = if told.on { ticks() } else { 0 };
        let (s, used) = if let Some(s) = c.due.take() { (s, 0) } else if crate::hands::many() {
            // somebody who calls us all the time never gets to the end of what he may compute
            if left == 0 { return Err(Trap::Yield); }
            // a short turn: somebody may want something that only the first hand can do, and what computes goes out
            let n = if c.tied { 40_000 } else if c.hot { 4_000 } else { 30_000 };
            crate::hands::run(vm, || c.cpu.run(n))
        } else if vm.trace & T_STEP == 0 { c.cpu.run(left.min(if cfg!(feature = "trace") && unsafe { hle::holders::on() } { 5_000 } else { 200_000 })) } else {
            // single steps, for breakpoints: TINYDROID_BP="libc.so+0x1234,..."
            let w = locate(vm, c.cpu.pc);
            if std::env::var("TINYDROID_BP").map_or(false, |b| b.split(',').any(|b| b == w)) { let r = report(vm, c, &Stop::Budget); vm.log(3, "bp", &r); for i in 0..31 { let a = c.cpu.x[i]; if let Some(b) = peek(a) { vm.log(3, "bp", &format!("  x{i}={a:x} -> {:02x?} {:?}", b, String::from_utf8_lossy(&b))); } else { vm.log(3, "bp", &format!("  x{i}={a:x}")); } } }
            c.cpu.run(1)
        };
        if told.on { told.arm(vm.t().id, from); }
        c.insns += used as u64;
        p.count += used as u64;
        left = left.saturating_sub(used);
        turns += 1;
        if end != u64::MAX && (turns & 15 == 0 || matches!(s, Stop::Budget)) && vm.host.now() >= end || vm.late() { left = 0; }
        #[cfg(feature = "trace")]
        if let Stop::Budget = s { let t = vm.t().id; hle::holders::sample(t, c.cpu.pc); }
        match s {
            Stop::Budget => {
                if left == 0 { if end != u64::MAX && !crate::hands::many() { let ns = vm.host.now() - begun; crate::hands::full(vm, c, ns); } return Err(Trap::Yield); }
                if crate::hands::many() && (crate::hands::send(vm, c) || crate::hands::called()) { return Err(Trap::Yield); }
            }
            Stop::Svc => {
                let nr = c.cpu.x[8];
                #[cfg(feature = "trace")]
                { let n = nr.min(511) as usize; if p.svcs.is_empty() { p.svcs.resize(512, 0); } p.svcs[n] += 1; }
                let a = [c.cpu.x[0], c.cpu.x[1], c.cpu.x[2], c.cpu.x[3], c.cpu.x[4], c.cpu.x[5]];
                // the kernel believes nothing: an address where nothing is gives an error and no signal. Whoever looks for the way
                // through the stack of a thread that fell asks for many of them
                let from = if told.on { ticks() } else { 0 };
                let r = kernel(vm, c, nr, a);
                if told.on { told.add(ledger::KERNEL, from); }
                match r {
                    Ok(v) => { if vm.trace & T_SVC != 0 { let n = c.tid; vm.log(3, "svc", &format!("[{n}] {nr}({:x}, {:x}, {:x}, {:x}) = {:x}", a[0], a[1], a[2], a[3], v)); } if nr != 139 { c.pend = Pend::None; } if !p.exe.is_empty() { super::child::note(p, nr, &a, v); } c.cpu.w(0, v); if vm.next != 0 { if end != u64::MAX && nr == 98 { crate::hands::short(vm, c, begun); } return Err(Trap::Yield); } }
                    // a signal that came before it began to wait ends that, too
                    Err(t) => { if let Trap::Block(_) | Trap::Yield = t { c.cpu.pc -= 4; if c.sigpend & !c.sigmask != 0 && c.pend != Pend::Futex(true) { continue; } } if end != u64::MAX && nr == 98 { crate::hands::short(vm, c, begun); } return Err(t); }
                }
            }
            Stop::Hle(0) if nudged => { c.due = Some(s); return Err(Trap::Yield); }
            Stop::Hle(0) => {
                // the top frame returned
                let f = c.frames.pop().unwrap();
                let x0 = c.cpu.x[0];
                let d0 = c.cpu.v[0][0];
                f.resume(&mut c.cpu);
                if !c.late.is_empty() { super::jni::settle(vm, c); }
                match f.kind {
                    FrameKind::Host(g, st) => { c.locals.truncate(f.locals); return g(vm, x0, &st); }
                    FrameKind::Jni(rt, _) => {
                        let v = match rt { b'V' => 0, b'Z' => (x0 as u8 != 0) as u64, b'B' => x0 as i8 as i32 as u32 as u64, b'C' => x0 as u16 as u64, b'S' => x0 as i16 as i32 as u32 as u64, b'I' => x0 as u32 as u64, b'J' => x0, b'F' => d0 as u32 as u64, b'D' => d0, _ => super::jni::deref(vm, c, x0) as u64 };
                        c.locals.truncate(f.locals);
                        if c.exc != 0 { let e = std::mem::take(&mut c.exc); return Err(Trap::Throw(e)); }
                        return Ok(v);
                    }
                }
            }
            Stop::Hle(n) => {
                p.hle_calls += 1;
                #[cfg(feature = "trace")]
                { let n = n as usize; if p.tally.len() <= n { p.tally.resize(n + 1, 0); } p.tally[n] += 1; }
                let f = hle::get(n);
                #[cfg(feature = "trace")]
                hle::holders::call(c);
                // these believe what the app says about addresses
                let from = if told.on { ticks() } else { 0 };
                let r = super::trap::catch(|| f(vm, c));
                if told.on { told.add(if n >= super::gl::FIRST { ledger::GL } else { ledger::OWN }, from); }
                let r = match r { Some(r) => r, None => {
                    c.cpu.pc -= 4;
                    let (said, at) = super::trap::said();
                    if !said.is_empty() { let why = format!("{said}, in {}, called from {}", hle::name(n), locate(vm, c.cpu.x[30])); let t = die(vm, c, &why, &Stop::Hle(n)); crate::fall::ours(vm, at); return Err(t); }
                    let s = Stop::Fault(super::trap::address());
                    if let Some(again) = super::signal::fault(vm, c, &s) { if again { return Err(Trap::Yield); } continue; }
                    let why = format!("in {}, called from {}", hle::name(n), locate(vm, c.cpu.x[30]));
                    if fell(vm, c, &s) { return Err(Trap::Yield); }
                    return Err(die(vm, c, &why, &s));
                } };
                match r {
                    Ok(v) => { c.pend = Pend::None; c.cpu.w(0, v); c.cpu.pc = c.cpu.x[30]; if c.tail != 0 { c.cpu.x[30] = c.tail; c.tail = 0; } }
                    Err(t @ (Trap::Block(_) | Trap::Init(..) | Trap::Yield)) => { c.cpu.pc -= 4; if matches!(t, Trap::Block(_)) && c.sigpend & !c.sigmask != 0 && c.pend != Pend::Futex(true) { continue; } return Err(t); }
                    Err(t @ Trap::Call(_)) => { if c.again { c.again = false; c.cpu.pc -= 4; } else { c.cpu.pc = c.cpu.x[30]; } return Err(t); }
                    Err(Trap::Throw(e)) => { c.again = false; c.exc = e; c.cpu.w(0, 0); c.cpu.pc = c.cpu.x[30]; }
                    Err(Trap::New("Ljava/lang/InternalError;", m)) => return Err(die(vm, c, &m, &s)),
                    Err(Trap::New(k, m)) => { c.again = false; c.cpu.pc = c.cpu.x[30]; return Err(pending(vm, k, &m)); }
                    Err(t) => return Err(t),
                }
            }
            s => {
                if let Some(again) = super::signal::fault(vm, c, &s) { if again { return Err(Trap::Yield); } continue; }
                if fell(vm, c, &s) { return Err(Trap::Yield); }
                return Err(die(vm, c, "", &s));
            }
        }
    }
}
/// One call of the kernel
pub(crate) fn kernel(vm: &mut Vm, c: &mut Ctx, nr: u64, a: [u64; 6]) -> NRes {
    let r = if reach(c, nr, &a) { super::trap::catch(|| syscall(vm, c, nr, a)).unwrap_or_else(|| { let s = super::trap::said().0; if !s.is_empty() { vm.log(6, "native", &format!("syscall {nr}: {s}")); } Ok(-14i64 as u64) }) } else { Ok(-14i64 as u64) };
    // whoever writes to a pipe that nobody reads hears that, and a program that has not said what is to be done then ends. (An app gets the error alone: it holds this signal back)
    if matches!(r, Ok(x) if x as i64 == -32) && !vm.proc().exe.is_empty() && match nr { 64 | 66 | 71 | 76 => true, 206 => a[3] & 0x4000 == 0, 211 => a[2] & 0x4000 == 0, _ => false } { super::signal::send(vm, c.tid, c.tid, 13); }
    r
}
/// Is there anything where a call that reads or writes a file wants to put it or have it from? To find out before somebody has the
/// file in his hands is better than to fall with it.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
fn reach(c: &Ctx, nr: u64, a: &[u64; 6]) -> bool {
    use super::pages::{READ, WRITE};
    let Some(pages) = &c.cpu.memory else { return false; };
    let valid = |p, n: u64, r| pages.check(p, n as usize, r).is_ok();
    let optional = |p, n, r| p == 0 || valid(p, n, r);
    let string = |p| pages.string(p).is_ok();
    match nr {
        63 | 67 | 207 => valid(a[1], a[2], WRITE),
        64 | 68 | 206 => valid(a[1], a[2], READ),
        65 | 66 | 69 | 70 => a[2] <= 1024 && valid(a[1], a[2] * 16, READ),
        17 => valid(a[0], a[1], WRITE),
        27 | 33..=35 | 48 | 53 | 56 => string(a[1]),
        36 => string(a[0]) && string(a[2]),
        38 | 276 => string(a[1]) && string(a[3]),
        43 | 44 => valid(a[1], 120, WRITE),
        45 | 49 | 279 => string(a[0]),
        59 => valid(a[0], 8, WRITE),
        61 => valid(a[1], a[2], WRITE),
        78 => string(a[1]) && valid(a[2], a[3], WRITE),
        79 => string(a[1]) && valid(a[2], 128, WRITE),
        80 => valid(a[1], 128, WRITE),
        88 => (a[1] == 0 || string(a[1])) && optional(a[2], 32, READ),
        90 => optional(a[1], 24, WRITE),
        98 => match a[1] & 127 {
            0 | 9 => valid(a[0], 4, READ) && optional(a[3], 16, READ),
            5 => valid(a[4], 4, READ | WRITE),
            _ => true,
        },
        101 => valid(a[0], 16, READ),
        113 | 114 => a[1] == 0 && nr == 114 || valid(a[1], 16, WRITE),
        115 => valid(a[2], 16, READ),
        121 => valid(a[1], 4, WRITE),
        123 => valid(a[2], a[1].clamp(1, 8), WRITE),
        132 => optional(a[0], 24, READ) && optional(a[1], 24, WRITE),
        133 => valid(a[0], 8, READ),
        134 => optional(a[1], 32, READ) && optional(a[2], 32, WRITE),
        135 => optional(a[1], 8, READ) && optional(a[2], 8, WRITE),
        136 => valid(a[0], 8, WRITE),
        137 => valid(a[0], 8, READ) && optional(a[1], 128, WRITE) && optional(a[2], 16, READ),
        148 | 150 => a[..3].iter().all(|&p| valid(p, 4, WRITE)),
        153 => valid(a[0], 32, WRITE),
        160 => valid(a[0], 390, WRITE),
        163 => valid(a[1], 16, WRITE),
        165 => valid(a[1], 144, WRITE),
        167 if a[0] == 15 => string(a[1]),
        167 if a[0] == 16 => valid(a[1], 16, WRITE),
        168 => optional(a[0], 4, WRITE) && optional(a[1], 4, WRITE),
        169 => optional(a[0], 16, WRITE),
        179 => valid(a[0], 112, WRITE),
        199 => valid(a[3], 8, WRITE),
        232 => valid(a[2], a[1].div_ceil(4096), WRITE),
        261 => optional(a[3], 16, WRITE),
        278 => valid(a[0], a[1], WRITE),
        _ => true,
    }
}
#[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
fn reach(_c: &Ctx, nr: u64, a: &[u64; 6]) -> bool {
    if !matches!(nr, 63 | 64 | 67 | 68 | 206 | 207) || a[2] == 0 { return true; }
    let (p, e) = (a[1], a[1].wrapping_add(a[2].min(1 << 30) - 1));
    if p < 4096 || e < p || e >> 47 != 0 { return false; }
    // what comes from a pipe is put there by ourselves: memory that may only be read shows itself before that
    #[cfg(target_arch = "x86_64")]
    let into = matches!(nr, 63 | 67 | 207);
    super::trap::catch(|| { #[cfg(target_arch = "x86_64")] if into { unsafe { std::arch::asm!("lock or byte ptr [{}], 0", in(reg) p as usize); } } let mut q = p; loop { unsafe { (q as usize as *const u8).read_volatile(); } if q >> 12 == e >> 12 { break; } q = (q | 4095) + 1; } }).is_some()
}
/// Memory that may not be there, for reports.
fn peek(a: u64) -> Option<[u8; 24]> { use std::io::{Read, Seek}; let mut b = [0; 24]; let mut f = std::fs::File::open("/proc/self/mem").ok()?; f.seek(std::io::SeekFrom::Start(a)).ok()?; f.read_exact(&mut b).ok()?; Some(b) }
/// Native code cannot go on: report it and unwind to the Java caller.
/// A child of a program has fallen, or one that has children: another one goes on. False: it is alone.
fn fell(vm: &mut Vm, c: &mut Ctx, s: &Stop) -> bool {
    if vm.proc().aside.is_empty() { return false; }
    let r = super::trap::catch(|| report(vm, c, s)).unwrap_or_else(|| format!("{s:?}, pc 0x{:x}", c.cpu.pc));
    vm.log(5, "native", &format!("a child fell: {r}"));
    // (it says so itself, as one that a signal ends does)
    (c.cpu.x[8], c.cpu.pc, c.pend) = (super::signal::FALL + signal_of(s), vm.proc().sigret + 4, Pend::None);
    true
}
fn signal_of(s: &Stop) -> u64 { match s { Stop::Fault(_) => 11, Stop::Undef(_) => 4, Stop::Brk(_) => 5, _ => 6 } }
fn die(vm: &mut Vm, c: &mut Ctx, why: &str, s: &Stop) -> Trap {
    // it follows what the registers say, and they come from code that has gone wrong
    let mut r = super::trap::catch(|| report(vm, c, s)).unwrap_or_else(|| format!("{s:?}, pc 0x{:x}, lr 0x{:x}", c.cpu.pc, c.cpu.x[30]));
    if !why.is_empty() { r = format!("{why}\n    {r}"); }
    vm.log(6, "native", &r);
    if vm.t().realm != 0 { return Trap::Exit(128 + signal_of(s) as i32); }
    vm.proc().fell = signal_of(s) as i32;
    let at = upper(vm, c);
    let low = c.cpu.sp;
    if let Some(f) = c.frames.pop() {
        f.resume(&mut c.cpu);
        c.locals.truncate(f.locals.max(1));
        super::jni::settle(vm, c);
        // it may have been a handler that fell, or `abort`, which shuts out nearly all signals first
        (c.sigmask, c.oldmask) = (f.mask, None);
        c.held.truncate(f.held);
        left_behind(&c.cpu, low);
        super::jni::env_plain(vm, c);
    }
    c.pend = Pend::None;
    let words = format!("native code stopped: {}", r.lines().next().unwrap_or(""));
    // (one of our functions may have seen the fault before it happened: `null` in hle.rs)
    crate::fall::told(vm, &words, if why.starts_with("SIGSEGV") { "SIGSEGV" } else { match signal_of(s) { 11 => "SIGSEGV", 4 => "SIGILL", 5 => "SIGTRAP", _ => "SIGABRT" } }, at);
    Trap::New("Ljava/lang/InternalError;", words)
}
/// Native code was stopped, and what it had on its stack from `low` on is gone without having been cleaned up. If the thread's own data
/// (pthread_setspecific) still has pointers to that, the next native method follows them into whatever is there by then. That is how fbjni, which comes
/// with React Native, keeps the JNIEnv of a thread.
fn left_behind(c: &Cpu, low: u64) {
    let (top, tls) = (c.sp, c.tpidr);
    if tls == 0 || low >= top || top - low > 16 << 20 { return; }
    // bionic_tls stands before the thread pointer, and begins with a number and the value for each of 130 keys
    super::trap::catch(|| { let t = r64(tls - 8); if t != 0 { for k in 0..130 { let p = t + k * 16 + 8; if (low..top).contains(&r64(p)) { w64(p, 0); } } } });
}
/// Make an exception and leave it pending for the native caller.
fn pending(vm: &mut Vm, k: &'static str, m: &str) -> Trap {
    let k = match vm.load_class(k.as_bytes(), 0) { Ok(k) => k, Err(t) => return t };
    let o = vm.heap.new_obj(k);
    let s = vm.str_new(m);
    let i = vm.method(k, "<init>", "(Ljava/lang/String;)V");
    Trap::call(i, &[o, s]).then(|vm, st, r| { let c = vm.ctx().unwrap(); c.exc = match r { Ok(_) => st[0], Err(e) => e }; c.cpu.w(0, 0); Ok(0) }, &[o], 1).catching().retry()
}
/// Name of the library and offset behind an address.
pub fn locate(vm: &mut Vm, a: u64) -> String {
    let p = vm.proc();
    // the segments of a library follow the one with its header; one file, an APK, can have many libraries
    if let Some(m) = p.maps.iter().find(|m| a >= m.0 && a < m.1) {
        let b = p.maps.iter().filter(|x| x.2 == m.2 && x.0 <= m.0 && x.4 & 1 != 0 && r32(x.0) == 0x464c_457f).map(|x| x.0).max().unwrap_or(m.0);
        let n = p.libs.iter().find(|l| l.1 == b).map_or(&m.2, |l| &l.0);
        return format!("{}+0x{:x}", n.rsplit('/').next().unwrap_or(""), a - b);
    }
    format!("0x{a:x}")
}
/// Where native code stands: the place itself, where it goes back to, and along its frames whoever has called that
fn trail(c: &Ctx) -> Vec<u64> {
    let (mut v, mut fp) = (vec![c.cpu.pc, c.cpu.x[30]], c.cpu.x[29]);
    let (alt, mut sp) = (c.altstack.0..c.altstack.0 + c.altstack.1, c.cpu.sp);
    for _ in 0..24 {
        // (a handler with a stack of its own: behind it goes on what the signal has interrupted)
        if alt.contains(&sp) && !alt.contains(&fp) { sp = fp; }
        if fp < 4096 || fp & 7 != 0 || fp < sp || fp > sp + (1 << 20) { break; }
        let Some((ra, next)) = super::trap::catch(|| (r64(fp + 8), r64(fp))) else { break };
        if ra == 0 { break; }
        v.push(ra);
        fp = next;
    }
    v
}
/// The same for somebody who has nothing but the app: the upper places that lie in a library, without that of C, which most faults come by
fn upper(vm: &mut Vm, c: &Ctx) -> String {
    let mut l: Vec<String> = super::trap::catch(|| trail(c).into_iter().map(|a| locate(vm, a)).collect()).unwrap_or_default();
    l.retain(|p| p.split_once('+').is_some_and(|(n, _)| n.ends_with(".so") && n != "libc.so"));
    l.dedup();
    l.truncate(crate::fall::UPPER);
    l.join(" ")
}
pub fn report(vm: &mut Vm, c: &Ctx, s: &Stop) -> String {
    let mut o = match s { Stop::Fault(a) => format!("SIGSEGV at 0x{a:x}"), Stop::Brk(n) => format!("SIGTRAP (brk {n})"), Stop::Undef(i) => format!("SIGILL (instruction {i:08x})"), s => format!("{s:?}") };
    for (i, a) in trail(c).into_iter().enumerate() { o.push_str(&format!("{} {}", [", pc", "\n    lr", "\n    at"][i.min(2)], locate(vm, a))); }
    for r in 0..8 { if r % 4 == 0 { o.push_str("\n    "); } let w = locate(vm, c.cpu.x[r]); o.push_str(&format!("x{r}={:x}{} ", c.cpu.x[r], if w.starts_with("0x") { String::new() } else { format!(" ({w})") })); }
    o
}

/// Which of our functions native code calls most, apart from those that it can use without coming here.
pub fn tally(vm: &mut Vm) -> String {
    let p = vm.proc();
    let mut v: Vec<(u64, usize)> = p.tally.iter().copied().enumerate().filter(|x| x.1 != 0).map(|x| (x.1, x.0)).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    format!("  {} calls of our functions: {}", p.hle_calls, v.iter().take(16).map(|(n, k)| format!("{} {n}", if *k >= hle::NAMED as usize { "?" } else { hle::name(*k as u16) })).collect::<Vec<_>>().join(", ")) + &{
        let mut v: Vec<(u64, usize)> = p.svcs.iter().copied().enumerate().filter(|x| x.1 != 0).map(|x| (x.1, x.0)).collect();
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        format!("\n  system calls by number: {}", v.iter().take(12).map(|(n, k)| format!("{k} {n}")).collect::<Vec<_>>().join(", "))
    }
}
/// The stacks of native code: whose, where it stands, whether the thread is not in native code now, and whether its Java thread is over
#[cfg(feature = "trace")]
pub fn stands(vm: &mut Vm) -> Vec<(String, u64, bool, bool)> {
    let l: Vec<(u32, u64, bool)> = vm.proc().ctx.iter().map(|(i, c)| (*i, c.cpu.sp, c.frames.is_empty())).collect();
    l.into_iter().map(|(i, sp, rests)| match vm.threads.get(i as usize).and_then(|t| t.as_ref()) { Some(t) => (t.name.clone(), sp, rests, false), None => (format!("({i})"), sp, rests, true) }).collect()
}
/// Where every thread stands in native code.
pub fn stacks(vm: &mut Vm) -> String {
    let ids: Vec<u32> = vm.proc().ctx.keys().copied().collect();
    let mut o = String::new();
    for id in ids {
        let c: &'static Ctx = unsafe { &*(&**vm.proc().ctx.get(&id).unwrap() as *const Ctx) };
        if c.frames.is_empty() { continue; }
        let n = vm.thread(id).name.clone();
        o.push_str(&format!("native \"{n}\" {id} {}\n", report(vm, c, &Stop::Budget)));
    }
    o
}

/// Change a few words of code.
pub(super) fn patch(vm: &mut Vm, at: u64, w: &[u32]) {
    let (a, e) = (at & !4095, at + w.len() as u64 * 4 + 4095 & !4095);
    super::jit::invalidate(at, w.len() as u64 * 4);
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    if !vm.ext.files.fs.mapped(a, (e - a) as usize) { return; }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    vm.ext.files.fs.mprotect(a, (e - a) as usize, 3);
    for (k, w) in w.iter().enumerate() { w32(at + k as u64 * 4, *w); }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    vm.ext.files.fs.mprotect(a, (e - a) as usize, 1);
}
/// Close a descriptor, and the connection behind it with the last one.
pub fn close(vm: &mut Vm, fd: i32) -> Result<(), i32> {
    if !vm.proc().waits.is_empty() { vm.proc().waits.remove(&fd); }
    if let Ok(f) = vm.ext.files.get(fd) { if std::rc::Rc::strong_count(&f) == 2 { if let FKind::Net(h) = f.borrow().kind { vm.host.net_close(h); } } }
    let r = vm.ext.files.close(fd);
    crate::natives::io::wake_io(vm);
    r
}
// ---- servers within the device (`Files::tcp_…`) ----
/// Give a socket a name. The network does not hear of it: nobody there can reach this device anyway.
pub fn bind(vm: &mut Vm, fd: i32, ip: &[u8], port: u16) -> Result<(), i32> {
    let h = match vm.ext.files.get(fd)?.borrow().kind { FKind::Net(h) => h, _ => return Err(22) };
    if vm.host.net_udp(h) { return vm.host.net_bind(h, ip, port); }
    vm.ext.files.tcp_bind(fd, (crate::vfs::v4(ip).unwrap_or_default(), port))
}
pub fn listen(vm: &mut Vm, fd: i32) -> Result<(), i32> { if let Some(h) = vm.ext.files.tcp_listen(fd)? { vm.host.net_close(h); } Ok(()) }
/// Connect it to somebody within the device, if that is who listens there.
pub fn inside(vm: &mut Vm, fd: i32, ip: &[u8], port: u16) -> bool {
    // (datagrams have ports of their own, with the same numbers)
    if vm.ext.files.get(fd).is_ok_and(|f| match f.borrow().kind { FKind::Net(h) => vm.host.net_udp(h), _ => false }) { return false; }
    match vm.ext.files.tcp_connect(fd, ip, port) { Some(h) => { vm.host.net_close(h); crate::natives::io::wake_io(vm); true } None => false }
}
/// The address of a socket, or that of the other side
pub fn end_of(vm: &mut Vm, fd: i32, peer: bool) -> Result<(Vec<u8>, u16), i32> {
    let ours = vm.ext.files.tcp_end(fd, peer);
    let h = match vm.ext.files.get(fd)?.borrow().kind { FKind::Net(h) => h, _ => return ours.ok_or(if peer { 107 } else { 88 }) };
    match vm.host.net_name(h, peer) { Some((_, 0)) if ours.is_some() => Ok(ours.unwrap()), Some(x) => Ok(x), None => ours.ok_or(107) }
}
/// From now on this number means `f`; what it meant before is closed.
pub fn put(vm: &mut Vm, f: crate::vfs::Fd, n: usize) {
    if vm.ext.files.get(n as i32).is_ok() { let _ = close(vm, n as i32); }
    while vm.ext.files.fds.len() <= n { vm.ext.files.fds.push(None); }
    vm.ext.files.set(n, f);
}
// ---- futexes ----
fn futex(vm: &mut Vm, c: &mut Ctx, a: &[u64; 6]) -> NRes {
    let (addr, op, val) = (a[0], a[1] as u32 & 0x7f, a[2] as u32);
    match op {
        0 | 9 => {
            match c.pend {
                Pend::Futex(true) => return Ok(0),
                Pend::Futex(false) => { if vm.t().wake_at == u64::MAX && vm.t().signaled { return Ok(0); } return Ok(-110i64 as u64); }
                _ => {}
            }
            if r32(addr) != val { return Ok(-11i64 as u64); }
            let t = vm.t();
            t.signaled = false;
            t.wake_at = if a[3] == 0 { u64::MAX } else {
                let ns = span(a[3]);
                if op == 0 { vm.host.now().saturating_add(ns) } else if a[1] & 256 != 0 { vm.host.now() + ns.saturating_sub(vm.host.wall_ms() as u64 * 1_000_000) } else { ns }
            };
            c.pend = Pend::Futex(false);
            Err(Trap::Block(Wait::Futex(addr)))
        }
        // who waits for some bits only is not told apart from the others: everybody looks again
        10 if a[5] as u32 != u32::MAX => Ok(wake_futex(vm, addr, u32::MAX)),
        1 | 10 => Ok(wake_futex(vm, addr, val)),
        5 => {
            // a second word is changed on the way, and who waits for that one is woken if it was as it is said here: the semaphores of Qt
            let (to, how) = (a[4], a[5] as u32);
            if to & 3 != 0 { return Ok(-22i64 as u64); }
            if to == 0 { return Ok(-14i64 as u64); }
            let (x, y) = ((how << 8) as i32 >> 20, (how << 20) as i32 >> 20);
            let x = if how >> 31 != 0 { 1i32.wrapping_shl(x as u32) } else { x };
            let new = |v: i32| Some(match how >> 28 & 7 { 0 => x, 1 => v.wrapping_add(x), 2 => v | x, 3 => v & !x, 4 => v ^ x, _ => return None });
            let (w, all) = (unsafe { &*(to as usize as *const std::sync::atomic::AtomicI32) }, std::sync::atomic::Ordering::SeqCst);
            let Ok(was) = w.fetch_update(all, all, new) else { return Ok(ENOSYS as u64) };
            let more = match how >> 24 & 15 { 0 => was == y, 1 => was != y, 2 => was < y, 3 => was <= y, 4 => was > y, 5 => was >= y, _ => return Ok(ENOSYS as u64) };
            let n = wake_futex(vm, addr, val);
            Ok(n + if more { wake_futex(vm, to, a[3] as u32) } else { 0 })
        }
        3 | 4 => {
            if op == 4 && r32(addr) != a[5] as u32 { return Ok(-11i64 as u64); }
            let n = wake_futex(vm, addr, val);
            let mut k = 0;
            for t in vm.threads.iter_mut().flatten() { if t.wait == Wait::Futex(addr) && k < a[3] as u32 { t.wait = Wait::Futex(a[4]); k += 1; } }
            Ok(n + if op == 4 { k as u64 } else { 0 })
        }
        6 | 7 | 8 | 13 => {
            // Locks with priority inheritance. In the word is who has it, and a bit if somebody waits: without that, it is given back without a call. Code on
            // another hand may take one that is free, or give one back, at any moment.
            const WAITS: u32 = 1 << 31;
            if addr & 3 != 0 { return Ok(-22i64 as u64); }
            let (w, all) = (unsafe { &*(addr as usize as *const std::sync::atomic::AtomicU32) }, std::sync::atomic::Ordering::SeqCst);
            if op == 7 { w.store(0, all); wake_futex(vm, addr, 1); return Ok(0); }
            loop {
                let v = w.load(all);
                let who = v & 0x3fff_ffff;
                if who == 0 {
                    // only one was woken: others may still wait
                    let more = vm.threads.iter().flatten().any(|t| t.wait == Wait::Futex(addr));
                    if w.compare_exchange(v, c.tid | if more { WAITS } else { 0 }, all, all).is_ok() { return Ok(0); }
                } else if op == 8 { return Ok(-11i64 as u64); } else if who == c.tid { return Ok(-35i64 as u64); } else if w.compare_exchange(v, v | WAITS, all, all).is_ok() { break; }
            }
            let now = vm.host.now();
            // (6 means the time of day, but what Android's libc hands over is what the other clock will say then)
            let end = if a[3] == 0 { u64::MAX } else { let (ns, day) = (span(a[3]), vm.host.wall_ms() as u64 * 1_000_000); if op == 13 && a[1] & 256 == 0 || ns < day / 2 { ns } else { now + ns.saturating_sub(day) } };
            if now >= end { return Ok(-110i64 as u64); }
            vm.t().wake_at = end;
            Err(Trap::Block(Wait::Futex(addr)))
        }
        _ => Ok(ENOSYS as u64),
    }
}
pub fn wake_futex(vm: &mut Vm, addr: u64, n: u32) -> u64 {
    let mut k = 0;
    let mut ids = vec![];
    let (mut out, mut in_) = (0, 0);
    for t in vm.threads.iter_mut().flatten() { if k < n && t.wait == Wait::Futex(addr) { t.wait = Wait::None; t.wake_at = u64::MAX; t.signaled = true; k += 1; ids.push(t.id); if t.out { out += 1; } else if in_ == 0 { in_ = t.id; } } }
    // who is woken goes next, on the hand it belongs to
    if in_ != 0 { vm.handed(in_); if ids.contains(&vm.main_tid) { vm.woke(vm.main_tid); } }
    crate::hands::woken(vm, out, in_ != 0);
    let p = vm.proc();
    for i in ids { if let Some(c) = p.ctx.get_mut(&i) { if c.pend != Pend::None { c.pend = Pend::Futex(true); } } }
    (k + super::child::wake(vm, addr, n - k)) as u64
}
/// Runs a thread that native code created: the body of tinydroid.Sys.nativeThread.
pub fn native_thread(vm: &mut Vm, _a: A) -> NRes {
    let id = vm.t().id;
    let c = vm.ctx().unwrap();
    if !c.started { c.started = true; c.frames.push(Frame { kind: FrameKind::Host(|_, _, _| Ok(0), vec![]), vmfp: vm.t().fp, sp: 0, lr: 0, locals: 1, saved: None, mask: c.sigmask, held: 0 }); }
    let r = pump(vm, SLICE);
    if r.is_ok() {
        let of = c.of;
        if of != 0 { super::signal::relieve(vm, of, id); }
        if let Some(c) = vm.proc().ctx.remove(&id) { super::jni::env_back(vm, &c); }
        // for Java it ends like any other thread, whether it said goodbye (DetachCurrentThread) or not
        let peer = vm.t().peer;
        if of == 0 && peer != 0 && vm.heap.r64(peer, vm.k.th_peer) == id as u64 { return crate::natives::lang::thread_exit(vm, &[peer, 1], Ok(0)); }
    }
    r
}
/// A thread of the VM for native code
pub(super) fn new_native(vm: &mut Vm) -> u32 {
    let k = vm.new_thread("native");
    let c = vm.boot("Ltinydroid/Sys;");
    let m = vm.method(c, "nativeThread", "()V");
    let t = vm.thread(k);
    t.realm = vm.realm();
    crate::interp::push_call(vm, t, m, &[], 0);
    k
}
fn clone_thread(vm: &mut Vm, c: &mut Ctx, a: &[u64; 6]) -> NRes {
    let (flags, stack, ptid, tls, ctid) = (a[0], a[1], a[2], a[3], a[4]);
    if flags & 0x10000 == 0 { return if flags & 0x100 == 0 && super::child::lone(vm) { super::child::split(vm, c, a) } else { super::child::fork(vm, c, a) }; }
    let me = vm.t().id;
    let owner = vm.proc().bridge.remove(&me);
    let id = match owner { Some(t) => t as u32, None => new_native(vm) };
    let mut cpu = c.cpu.clone();
    cpu.sp = stack;
    cpu.x[0] = 0;
    if flags & 0x80000 != 0 { cpu.tpidr = tls; }
    let mut n = Box::new(Ctx::new(cpu, id));
    if flags & 0x20_0000 != 0 { n.clear_tid = ctid; }
    n.started = owner.is_some();
    if !vm.proc().exe.is_empty() { n.sigmask = c.sigmask; }
    if flags & 0x10_0000 != 0 { w32(ptid, id); }
    if flags & 0x100_0000 != 0 { w32(ctid, id); }
    if let Some(c) = vm.proc().ctx.insert(id, n) { super::jni::env_back(vm, &c); }
    vm.called(id);
    Ok(id as u64)
}
fn stat_out(p: u64, s: &Stat, uid: u32) {
    let b = sl(p, 128);
    b.fill(0);
    let (sec, ns) = ((s.mtime / 1000) as u64, (s.mtime % 1000) as u64 * 1_000_000);
    w64(p, 1); w64(p + 8, s.ino); w32(p + 16, s.mode); w32(p + 20, s.nlink); w32(p + 24, uid); w32(p + 28, uid); w64(p + 32, s.dev()); w64(p + 48, s.size); w32(p + 56, 4096); w64(p + 64, (s.size + 511) / 512);
    for k in 0..3 { w64(p + 72 + k * 16, sec); w64(p + 80 + k * 16, ns); }
}
fn path_at(vm: &mut Vm, dir: i32, p: u64) -> String {
    let s = unsafe { cstr(p) };
    let r = if s.starts_with('/') { s } else if dir == -100 { format!("{}/{s}", vm.proc().cwd) } else { let d = vm.ext.files.get(dir).map(|f| f.borrow().path.clone()).unwrap_or_default(); if s.is_empty() { d } else { format!("{d}/{s}") } };
    own(vm, &norm(&r))
}
/// Is this path one of those that no storage has?
fn made(p: &str) -> bool { ["/proc", "/sys", "/dev"].iter().any(|d| p.strip_prefix(d).is_some_and(|r| r.is_empty() || r.starts_with('/'))) }
/// What is there. A folder is one because something lies in it; the processors after the first one look like it.
const MADE: &[&str] = &["/dev/ashmem", "/dev/fd", "/dev/null", "/dev/ptmx", "/dev/random", "/dev/stderr", "/dev/stdin", "/dev/stdout", "/dev/tty", "/dev/urandom", "/dev/zero", "/proc/cpuinfo", "/proc/filesystems", "/proc/loadavg", "/proc/meminfo", "/proc/mounts", "/proc/net/arp",
    "/proc/net/route", "/proc/net/tcp", "/proc/net/tcp6", "/proc/net/unix", "/proc/stat", "/proc/sys/kernel/pid_max", "/proc/sys/kernel/random/boot_id", "/proc/sys/kernel/random/uuid", "/proc/sys/vm/overcommit_memory", "/proc/uptime", "/proc/version",
    "/proc/self/cgroup", "/proc/self/cmdline", "/proc/self/comm", "/proc/self/exe", "/proc/self/fd", "/proc/self/io", "/proc/self/limits", "/proc/self/maps", "/proc/self/mountinfo", "/proc/self/mounts", "/proc/self/oom_score_adj", "/proc/self/smaps", "/proc/self/stat", "/proc/self/statm", "/proc/self/status", "/proc/self/task",
    "/sys/devices/system/cpu/online", "/sys/devices/system/cpu/possible", "/sys/devices/system/cpu/present", "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_max_freq", "/sys/devices/system/cpu/cpu0/cpufreq/cpuinfo_min_freq",
    "/sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq", "/sys/devices/system/cpu/cpu0/cpufreq/scaling_max_freq", "/sys/devices/system/cpu/cpu0/cpufreq/scaling_min_freq"];
const CPUS: &str = "/sys/devices/system/cpu";
fn folder(vm: &mut Vm, p: &str) -> Option<Vec<String>> {
    match p {
        "/proc/self/task" => return Some(vm.threads.iter().flatten().filter(|t| !t.held).map(|t| t.id.to_string()).collect()),
        "/proc/self/fd" => return Some(vm.ext.files.fds.iter().enumerate().filter(|f| f.1.is_some()).map(|f| f.0.to_string()).collect()),
        "/dev/pts" => return Some(vm.ext.files.terminals()),
        _ => {}
    }
    let part = p.strip_prefix("/proc/self/task/").map(|t| t.parse().is_ok_and(|t: usize| vm.threads.get(t).is_some_and(|t| t.is_some())));
    let q = if part == Some(true) { "/proc/self".into() } else { first(vm, p) };
    let mut v: Vec<String> = vec![];
    for n in MADE.iter().filter_map(|m| m.strip_prefix(&*q)?.strip_prefix('/')?.split('/').next()) { if !v.iter().any(|x| x == n) { v.push(n.into()); } }
    if v.is_empty() { return None; }
    match p {
        "/dev" => v.extend(["pts".into(), ASHMEM[5..].into()]),
        "/proc" => v.push(super::child::me(vm).to_string()),
        CPUS => v.extend((1..crate::fw::os::cores(vm)).map(|i| format!("cpu{i}"))),
        // (a thread has no threads)
        _ if part.is_some() => v.retain(|n| n != "task"),
        _ => {}
    }
    Some(v)
}
/// The same place of the first processor
fn first(vm: &Vm, p: &str) -> String {
    let c = p.strip_prefix(CPUS).and_then(|r| r.strip_prefix("/cpu")).map(|r| r.split_once('/').unwrap_or((r, "")));
    match c { Some((n, r)) if n.parse().is_ok_and(|n: u32| n < crate::fw::os::cores(vm)) => format!("{CPUS}/cpu0{}{r}", if r.is_empty() { "" } else { "/" }), _ => p.into() }
}
/// What lies in a folder, also in one that no storage has
pub fn list(vm: &mut Vm, p: &str) -> Result<Vec<String>, i32> {
    let q = own(vm, &norm(p));
    if made(&q) { return match folder(vm, &q) { Some(v) => Ok(v), None => stat_path(vm, &q, true).and(Err(20)) }; }
    let mut v = vm.ext.files.list(p)?;
    if q == "/system/bin" { for n in crate::adb::cmds::tools() { if !v.iter().any(|x| x == n) { v.push(n.into()); } } }
    Ok(v)
}
/// The programs of the system are words of the shell. There is a file for whoever looks at one before he starts it: on a phone, too, it is the same for nearly all of them.
const TOOLS: &str = "/system/bin/toybox";
fn tool(vm: &mut Vm, p: &str) -> bool {
    if !p.strip_prefix("/system/bin/").is_some_and(|n| crate::adb::cmds::tools().any(|x| x == n)) { return false; }
    vm.ext.files.synth.entry(TOOLS.into()).or_insert_with(|| std::rc::Rc::new(exe(&[])));
    true
}
/// The names that need no name server. Whoever has a libc of his own finds them there, and does not wait for an answer
fn hosts(vm: &mut Vm, p: &str) { if p == "/system/etc/hosts" { vm.ext.files.synth.entry(p.into()).or_insert_with(|| std::rc::Rc::new(b"127.0.0.1       localhost\n::1             ip6-localhost\n".to_vec())); } }
/// The process looks at itself through several names.
fn own(vm: &mut Vm, r: &str) -> String {
    match r { "/dev/stdin" => return "/proc/self/fd/0".into(), "/dev/stdout" => return "/proc/self/fd/1".into(), "/dev/stderr" => return "/proc/self/fd/2".into(), _ => {} }
    if let Some(x) = r.strip_prefix("/dev/fd") { return format!("/proc/self/fd{x}"); }
    if !r.starts_with("/proc/") { return r.to_string(); }
    if let Some(x) = r.strip_prefix("/proc/self/net/") { return format!("/proc/net/{x}"); }
    let me = r[6..].split('/').next().unwrap();
    if me.parse().is_ok_and(|p| p == super::child::me(vm) || vm.realms.of(p).is_some()) { return own(vm, &format!("/proc/self{}", &r[6 + me.len()..])); }
    if let Some(x) = r.strip_prefix("/proc/self/task/") { if let Some((_, t)) = x.split_once('/') { return format!("/proc/self/{t}"); } }
    r.to_string()
}
/// Where a link of /proc leads to.
pub fn proc_link(vm: &mut Vm, p: &str) -> Option<String> {
    if !made(p) { return None; }
    let p = own(vm, &norm(p));
    if p == "/proc/self/exe" { let e = &vm.ext.native.exe; return Some(if e.is_empty() { hle::APP.into() } else { e.clone() }); }
    if let Some(l) = vm.ext.files.behind(&p) { return Some(l); }
    // what has no path is called by its kind and its number
    let s = vm.ext.files.fstat(numbered(&p)?).ok()?;
    Some(match s.mode & 0o170000 { 0o010000 => format!("pipe:[{}]", s.ino), 0o140000 => format!("socket:[{}]", s.ino), _ => "anon_inode:[eventpoll]".into() })
}
/// The file of the program that runs here. The one of apps is there once somebody asks for it, also without native code
fn running(vm: &mut Vm) -> String { let e = proc_link(vm, "/proc/self/exe").unwrap(); if e == hle::APP { vm.ext.files.synth.entry(e.clone()).or_insert_with(|| std::rc::Rc::new(exe(&[]))); } e }
/// `stat` that also knows the generated files.
pub fn stat_path(vm: &mut Vm, path: &str, follow: bool) -> Result<Stat, i32> {
    if made(path) {
        let p = own(vm, &norm(path));
        // who asks about the link itself reads it only when it is one, and goes on without checking when it is not (Dart)
        if let Some(l) = proc_link(vm, &p) {
            if !follow { return Ok(Stat { mode: S_LNK | 0o777, size: l.len() as u64, mtime: 0, ino: 1 << 48 | 2, nlink: 1 }); }
            // the same file as the one that it leads to: realpath compares them (.NET)
            if p == "/proc/self/exe" { let e = running(vm); return vm.ext.files.stat(&e, true); }
        }
        if vm.ext.files.behind(&p).is_some() { return vm.ext.files.stat(&p, follow); }
        if let Some(f) = numbered(&p) { return vm.ext.files.fstat(f).map_err(|_| 2); }
        // numbers no real file can have: the linker tells libraries apart by them
        let ino = p.bytes().fold(1u64 << 48, |h, c| h.wrapping_mul(31).wrapping_add(c as u64) & 0xffff_ffff | 1 << 48);
        if folder(vm, &p).is_some() { return Ok(Stat { mode: S_DIR | 0o555, size: 0, mtime: 0, ino, nlink: 2 }); }
        if p.starts_with("/dev/") { return vm.ext.files.stat(&p, follow); }
        return proc_file(vm, &p).map(|_| Stat { mode: S_REG | 0o444, size: 0, mtime: 0, ino, nlink: 1 }).ok_or(2);
    }
    hosts(vm, path);
    if tool(vm, path) { return vm.ext.files.stat(TOOLS, follow).map(|s| Stat { mode: S_REG | 0o755, ..s }); }
    vm.ext.files.stat(path, follow)
}
/// `access`: may an app read (4) or write (2) there? It owns its files. Everything can be run (1): nobody here looks at that right.
pub fn may(vm: &mut Vm, p: &str, how: i32) -> Result<(), i32> {
    let s = stat_path(vm, p, true)?;
    if how & 2 != 0 && (p.starts_with("/system") || p.starts_with("/apex")) { return Err(30); }
    if how & 4 != 0 && s.mode & 0o400 == 0 || how & 2 != 0 && s.mode & 0o200 == 0 { Err(EACCES) } else { Ok(()) }
}
pub fn chmod(vm: &mut Vm, p: &str, mode: u32) -> Result<(), i32> {
    stat_path(vm, p, true)?;
    let q = vm.ext.files.behind(p);
    // (what is made on demand or lies in an archive is no file of the storage)
    match vm.ext.files.fs.set_mode(q.as_deref().unwrap_or(p), mode) { Err(ENOENT) => Ok(()), r => r }
}
/// The same for a file that is open, unless its name is gone or belongs to another one by now.
pub fn fchmod(vm: &mut Vm, fd: i32, mode: u32) -> Result<(), i32> {
    let f = vm.ext.files.get(fd)?;
    let p = match &*f.borrow() { f if matches!(f.kind, FKind::File(_) | FKind::Dir) => f.path.clone(), _ => return Ok(()) };
    let ino = vm.ext.files.fstat(fd)?.ino;
    if stat_path(vm, &p, true).is_ok_and(|s| s.ino == ino) { chmod(vm, &p, mode) } else { Ok(()) }
}
const MOUNTS: [(&str, &str, &str, &str); 6] = [("/dev/block/dm-0", "/", "ext4", "ro,seclabel,relatime"), ("tmpfs", "/dev", "tmpfs", "rw,seclabel,nosuid,relatime,mode=755"), ("proc", "/proc", "proc", "rw,relatime,gid=3009,hidepid=2"),
    ("sysfs", "/sys", "sysfs", "rw,seclabel,relatime"), ("/dev/block/dm-1", "/data", "f2fs", "rw,seclabel,nosuid,nodev,noatime"), ("/dev/fuse", "/storage/emulated", "fuse", "rw,nosuid,nodev,noexec,noatime,user_id=0,group_id=0,allow_other")];
/// Files under /proc that are made on demand.
fn proc_file(vm: &mut Vm, p: &str) -> Option<Vec<u8>> {
    if !p.starts_with("/proc") && !p.starts_with("/sys") { return None; }
    // (an app is called after its first thread)
    let (me, of, group, comm) = { let p = vm.proc(); (p.who.pid, p.who.of, p.who.group, if p.exe.is_empty() { "main".to_string() } else { p.exe.rsplit('/').next().unwrap().chars().take(15).collect() }) };
    let rss = if p.ends_with("/status") || p.ends_with("/statm") { match vm.host.resident().0 { 0 => vm.host.rss_kb().0, r => r } } else { 0 };
    Some(match p {
        "/proc/self/maps" | "/proc/self/smaps" => {
            let mut m = vm.proc().maps.clone();
            let st = vm.proc().stack;
            if st.1 != 0 { m.push((st.0, st.1, "[stack]".into(), 0, 3, 0)); }
            m.sort();
            let mut s = String::new();
            for (a, b, n, off, q, _) in m {
                let b = b + 4095 & !4095;
                let file = n.starts_with('/');
                s.push_str(&format!("{a:x}-{b:x} {}{}{}p {off:08x} {} {:<27} {n}\n", if q & 1 != 0 { 'r' } else { '-' }, if q & 2 != 0 { 'w' } else { '-' }, if q & 4 != 0 { 'x' } else { '-' }, if file { "fd:00" } else { "00:00" }, if file { n.bytes().fold(7u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32)) % 99999 } else { 0 }));
                if p.ends_with("smaps") { s.push_str(&format!("Size:           {:8} kB\nKernelPageSize:        4 kB\nMMUPageSize:           4 kB\nRss:                   0 kB\nPss:                   0 kB\nShared_Clean:          0 kB\nShared_Dirty:          0 kB\nPrivate_Clean:         0 kB\nPrivate_Dirty:         0 kB\nReferenced:            0 kB\nAnonymous:             0 kB\nSwap:                  0 kB\nSwapPss:               0 kB\nLocked:                0 kB\nVmFlags:{}{}{} mr mw me\n", (b - a) >> 10, if q & 1 != 0 { " rd" } else { "" }, if q & 2 != 0 { " wr" } else { "" }, if q & 4 != 0 { " ex" } else { "" })); }
            }
            s.into_bytes()
        }
        "/proc/self/status" => format!("Name:\t{comm}\nState:\tR (running)\nTgid:\t{me}\nPid:\t{me}\nPPid:\t{of}\nTracerPid:\t0\nUid:\t10085\t10085\t10085\t10085\nGid:\t10085\t10085\t10085\t10085\nFDSize:\t256\nVmPeak:\t{0} kB\nVmSize:\t{0} kB\nVmHWM:\t{1} kB\nVmRSS:\t{1} kB\nThreads:\t{2}\n", rss * 4, rss, vm.threads.iter().flatten().count()).into_bytes(),
        "/proc/self/cmdline" => { let l = &vm.proc().line; if l.is_empty() { format!("{}\0", vm.realms.all.get(vm.realm() as usize).map_or(&vm.ext.fw.pkg, |r| &r.name)).into_bytes() } else { l.iter().map(|a| format!("{a}\0")).collect::<String>().into_bytes() } }
        "/proc/self/comm" => format!("{comm}\n").into_bytes(),
        "/proc/self/stat" => { let t = vm.host.now() / 10_000_000; format!("{me} ({comm}) R {of} {group} {group} {} -1 1077952832 100 0 0 0 {t} {t} 0 0 10 -10 {} 0 100 1000000 1000 18446744073709551615 0 0 {} 0 0 0 0 0 0 0 0 0 17 0 0 0 0 0 0 0 0 0 0 0 0 0 0\n", if vm.proc().exe.is_empty() || vm.ext.files.terminals().is_empty() { 0 } else { 136 << 8 }, vm.threads.iter().flatten().count(), vm.proc().stack.1.saturating_sub(64)).into_bytes() }
        "/proc/self/statm" => format!("{} {} 1000 100 0 1000 0\n", rss, rss / 4).into_bytes(),
        "/proc/self/oom_score_adj" => b"0\n".to_vec(),
        // the last line is ours: what was written to files that are only in memory
        "/proc/self/io" => { let (d, r) = vm.host.written(); format!("rchar: 0\nwchar: {}\nsyscr: 0\nsyscw: 0\nread_bytes: 0\nwrite_bytes: {d}\ncancelled_write_bytes: 0\nram_bytes: {r}\n", d + r).into_bytes() }
        "/proc/self/limits" => b"Limit                     Soft Limit           Hard Limit           Units     \nMax open files            1024                 4096                 files     \n".to_vec(),
        "/proc/cpuinfo" => (0..crate::fw::os::cores(vm)).map(|i| format!("processor\t: {i}\nBogoMIPS\t: 38.40\nFeatures\t: fp asimd aes pmull sha1 sha2 crc32\nCPU implementer\t: 0x41\nCPU architecture: 8\nCPU variant\t: 0x0\nCPU part\t: 0xd03\nCPU revision\t: 4\n\n")).collect::<String>().into_bytes(),
        "/proc/meminfo" => { let k = vm.ext.fw.ram_mb as u64 * 1024; format!("MemTotal:       {k} kB\nMemFree:        {} kB\nMemAvailable:   {} kB\nBuffers:        1024 kB\nCached:         65536 kB\nSwapTotal:      0 kB\nSwapFree:       0 kB\n", k / 3, k / 2).into_bytes() }
        "/proc/version" => b"Linux version 5.4.0-tinydroid (tinydroid@tinydroid) #1 SMP PREEMPT\n".to_vec(),
        "/proc/stat" => b"cpu  100 0 100 1000 0 0 0 0 0 0\ncpu0 100 0 100 1000 0 0 0 0 0 0\nintr 0\nctxt 0\nbtime 0\nprocesses 100\nprocs_running 1\nprocs_blocked 0\n".to_vec(),
        "/proc/loadavg" => b"0.10 0.10 0.10 1/100 4321\n".to_vec(),
        "/proc/uptime" => format!("{} {}\n", vm.host.now() / 1_000_000_000, vm.host.now() / 1_000_000_000).into_bytes(),
        "/proc/net/tcp" | "/proc/net/tcp6" | "/proc/net/unix" | "/proc/net/arp" | "/proc/net/route" => b"\n".to_vec(),
        // where storage is: file pickers look for more of it here
        "/proc/mounts" | "/proc/self/mounts" => MOUNTS.iter().map(|(d, p, t, o)| format!("{d} {p} {t} {o} 0 0\n")).collect::<String>().into_bytes(),
        "/proc/self/mountinfo" => MOUNTS.iter().enumerate().map(|(i, (d, p, t, o))| format!("{} {} 0:{} / {p} {} - {t} {d} {}\n", 20 + i, if i == 0 { 1 } else { 20 }, 10 + i, o, &o[..2])).collect::<String>().into_bytes(),
        "/proc/filesystems" => b"nodev\tsysfs\nnodev\ttmpfs\nnodev\tproc\n\text4\n\tf2fs\nnodev\tfuse\n\tvfat\n".to_vec(),
        "/proc/self/cgroup" => b"3:cpuset:/top-app\n2:cpu:/top-app\n1:cpuacct:/uid_10085/pid_4321\n0::/\n".to_vec(),
        "/proc/sys/vm/overcommit_memory" => b"1\n".to_vec(),
        // apps take a number for themselves from it
        "/proc/sys/kernel/random/uuid" => { let mut b = [0u8; 16]; vm.host.random(&mut b); b[6] = b[6] & 15 | 0x40; b[8] = b[8] & 63 | 0x80; let h: String = b.iter().map(|x| format!("{x:02x}")).collect(); format!("{}-{}-{}-{}-{}\n", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..]).into_bytes() }
        "/proc/sys/kernel/random/boot_id" => format!("{}\n", &ASHMEM["/dev/ashmem".len()..]).into_bytes(),
        "/proc/sys/kernel/pid_max" => b"4194304\n".to_vec(),
        "/sys/devices/system/cpu/possible" | "/sys/devices/system/cpu/present" | "/sys/devices/system/cpu/online" => format!("0-{}\n", crate::fw::os::cores(vm) - 1).into_bytes(),
        p if p.starts_with(CPUS) && MADE.contains(&&*first(vm, p)) => if p.ends_with("min_freq") { b"300000\n".to_vec() } else { b"1800000\n".to_vec() },
        _ => return None,
    })
}
/// fcntl(2), but for the question whose lock it is. A command that no kernel has is an error: there are libraries that find out with one what is open there.
pub fn fcntl(vm: &mut Vm, fd: i32, cmd: i32, arg: u64) -> Result<u64, i32> {
    let f = vm.ext.files.get(fd)?;
    match cmd {
        0 | 1030 => if arg as u32 >= 1 << 15 { Err(22) } else { Ok(vm.ext.files.add_from(f, arg as u32 as usize) as u64) },
        1 => { let p = vm.proc(); Ok((p.exe.is_empty() || p.ends.contains(&fd)) as u64) }
        3 => Ok(f.borrow().flags as u64),
        4 => { let mut g = f.borrow_mut(); g.flags = g.flags & !0xc00 | arg as i32 & 0xc00; Ok(0) }
        // how much fits into a pipe
        1031 | 1032 => match &f.borrow().kind { FKind::Chan(None, _) | FKind::Chan(_, None) => Ok(if cmd == 1031 { (arg as u32).clamp(4096, 1 << 20).next_power_of_two() as u64 } else { 1 << 16 }), _ => Err(9) },
        1033 => vm.ext.files.seals(fd, Some(arg as u32)).map(|_| 0),
        1034 => vm.ext.files.seals(fd, None).map(u64::from),
        // locks, who hears by a signal that something has come, what is said about it for later: there is nobody whom it would matter to
        2 | 6..=11 | 15 | 16 | 37 | 38 | 1024..=1026 | 1035..=1038 => Ok(0),
        _ => Err(22),
    }
}
/// Does this ask a call that makes something for flags that no kernel has? Some libraries find out that way whether there is such a call, and take it that something is open if they hear no error.
fn odd(nr: u64, a: &[u64; 6]) -> bool {
    let (x, known) = match nr { 19 => (a[1], 0x80801), 20 => (a[0], 0x80000), 24 => (a[2], 0x80000), 26 => (a[0], 0x80800), 59 => (a[1], 0x90800), 85 => (a[1], 0x80800), 198 | 199 => (a[1], 0x8080f), 242 => (a[3], 0x80800), _ => (a[2], 3) };
    x as u32 & !known != 0
}
/// What /dev/ashmem does (linux/ashmem.h)
fn ashmem(vm: &mut Vm, m: &crate::vfs::Mem, cmd: u64, a: u64) -> Result<u64, i32> {
    let fs = &mut vm.ext.files.fs;
    Ok(match cmd as u32 {
        // its name and its size, until somebody has mapped it
        0x4100_7701 | 0x4008_7703 if m.mapped.get() => return Err(22),
        0x4100_7701 => { m.rename(&unsafe { cstr(a) }); 0 }
        0x4008_7703 => { fs.truncate(m.h, a)?; 0 }
        0x8100_7702 => { let n = m.name.borrow(); let n = if n.is_empty() { "dev/ashmem" } else { &n }; let b = sl(a, n.len() as u64 + 1); b[..n.len()].copy_from_slice(n.as_bytes()); b[n.len()] = 0; 0 }
        0x7704 => fs.fstat(m.h)?.size,
        0x4008_7705 => { m.protect(a as i32)?; 0 }
        0x7706 => m.prot.get() as u64,
        // a part that may be thrown away, or not any more, and whether that has happened: nothing is thrown away here
        0x4008_7707 | 0x4008_7708 | 0x7709 => if m.mapped.get() { (cmd == 0x7709) as u64 } else { return Err(22) },
        0x770a => return Err(1),
        _ => return Err(25),
    })
}
pub fn open_path(vm: &mut Vm, path: &str, flags: i32, mode: u32) -> Result<i32, i32> {
    let r = open_at(vm, path, flags, mode);
    // not everything that can be opened is a file of the host
    vm.ext.files.patient = None;
    r
}
fn open_at(vm: &mut Vm, path: &str, flags: i32, mode: u32) -> Result<i32, i32> {
    if made(path) {
        let path = &own(vm, &norm(path));
        if vm.ext.files.behind(path).is_some() { return vm.ext.files.open(path, flags, mode); }
        // a pipe has no path: the same one once more, which is how a shell hands over what another program says (`<(…)`)
        if let Some(f) = numbered(path) { let f = vm.ext.files.get(f).map_err(|_| 2)?; return Ok(vm.ext.files.add_fd(f)); }
        if path == "/proc/self/exe" { let e = running(vm); return vm.ext.files.open(&e, flags, mode); }
        if folder(vm, path).is_some() { return if flags & 3 != 0 { Err(21) } else { Ok(vm.ext.files.add(OpenFile { kind: FKind::Dir, pos: 0, flags, path: path.into() })) }; }
        // (since Android 10: those who ask the library do not notice)
        if path == "/dev/ashmem" && vm.ext.fw.target > 28 { return Err(13); }
        if path.starts_with("/dev/") { return vm.ext.files.open(path, flags, mode); }
        return match proc_file(vm, path) { Some(b) => Ok(vm.ext.files.add(OpenFile { kind: FKind::Bytes(std::rc::Rc::new(b)), pos: 0, flags, path: path.into() })), None => Err(2) };
    }
    if path == crate::fw::text::XML && flags & 3 == 0 { if let Some(b) = crate::fw::text::xml(vm) { return Ok(vm.ext.files.add(OpenFile { kind: FKind::Bytes(std::rc::Rc::new(b)), pos: 0, flags, path: path.into() })); } }
    if let Some(n) = path.strip_prefix("/system/lib64/") {
        // sockets go to the host, there is no netd to ask
        if n == "libnetd_client.so" { return Err(2); }
        if !vm.ext.files.synth.contains_key(path) { if let Some(b) = hle::lazy(vm, path) { vm.ext.files.synth.insert(path.into(), std::rc::Rc::new(b)); } }
    }
    hosts(vm, path);
    let path = if tool(vm, path) { if flags & 3 != 0 { return Err(30); } TOOLS } else { path };
    vm.ext.files.open(path, flags, mode)
}
/// Wait until one of these descriptors may be ready.
/// Who reads from a socket has to wait: for as long as was said, then it is EAGAIN.
fn block_read(vm: &mut Vm, c: &mut Ctx, fd: i32) -> NRes {
    let Some(ns) = vm.proc().waits.get(&fd).copied() else { return block_fd(vm, c, u64::MAX, &[fd]) };
    let now = vm.host.now();
    let until = if let Pend::Until(u) = c.pend { u } else { now.saturating_add(ns) };
    if now >= until { return Ok(-11i64 as u64); }
    block_fd(vm, c, until, &[fd])
}
fn block_fd(vm: &mut Vm, c: &mut Ctx, until: u64, fds: &[i32]) -> NRes {
    if !matches!(c.pend, Pend::Until(_)) { c.pend = Pend::Until(until); }
    let on = fds.iter().filter_map(|fd| vm.ext.files.get(*fd).ok()).fold((false, u64::MAX), |x, f| crate::natives::io::watch(&f, x));
    Err(crate::natives::io::nap(vm, on, until))
}
pub fn ready(vm: &mut Vm, fd: i32, ev: u32) -> u32 { match vm.ext.files.get(fd) { Ok(f) => ready_file(vm, &f, ev), Err(_) => 0x20 } }
fn ready_file(vm: &mut Vm, f: &crate::vfs::Fd, ev: u32) -> u32 {
    let f = f.borrow();
    match &f.kind {
        FKind::Net(h) => { let r = vm.host.net_poll(*h) as u32; r & (ev | 0x18) }
        FKind::Chan(Some(q), o) => { let e = std::rc::Rc::strong_count(q) == 1; let r = !q.borrow().is_empty() || e; if !r && ev & 1 != 0 { vm.ext.files.dry(q); } (if r { ev & 1 } else { 0 }) | if o.is_some() && f.room() { ev & 4 } else { 0 } | if e { 0x10 } else { 0 } }
        // the end for writing; an error if nobody reads any more
        FKind::Chan(None, Some(q)) => (if f.room() { ev & 4 } else { 0 }) | if std::rc::Rc::strong_count(q) == 1 { 8 } else { 0 },
        FKind::Event(v) => (if *v > 0 { ev & 1 } else { 0 }) | ev & 4,
        FKind::Timer(at, _) => { let at = *at; if at != 0 && vm.host.now() >= at { ev & 1 } else { 0 } }
        FKind::Epoll(v) => if v.iter().any(|w| w.of.upgrade().map_or(false, |f| ready_file(vm, &f, w.ev) & w.ev != 0)) { ev & 1 } else { 0 },
        FKind::Unix(d) => if d.waiting() { ev & 1 } else { 0 },
        FKind::Ear(e) => if e.borrow().news.is_empty() { 0 } else { ev & 1 },
        FKind::Tun => ev & 4,
        FKind::Pty(e) => (if e.readable() { ev & 1 } else { 0 }) | (if e.room() { ev & 4 } else { 0 }) | if e.over() { 0x10 } else { 0 },
        _ => ev & 5,
    }
}
const EPOLLET: u32 = 1 << 31;
const EPOLLONESHOT: u32 = 1 << 30;
pub fn epoll_ctl(vm: &mut Vm, ep: i32, op: u64, fd: i32, ev: u32, data: u64) -> Result<(), i32> {
    let (e, f) = (vm.ext.files.get(ep)?, vm.ext.files.get(fd)?);
    if std::rc::Rc::ptr_eq(&e, &f) { return Err(22); }
    // two that watch each other would ask each other without an end
    fn leads(f: &crate::vfs::Fd, to: &crate::vfs::Fd, depth: u32) -> bool { std::rc::Rc::ptr_eq(f, to) || depth > 5 || match &f.borrow().kind { FKind::Epoll(l) => l.iter().any(|w| w.of.upgrade().is_some_and(|f| leads(&f, to, depth + 1))), _ => false } }
    if op == 1 && leads(&f, &e, 0) { return Err(40); }
    if matches!(f.borrow().kind, FKind::File(_) | FKind::Dir | FKind::Bytes(_) | FKind::Mem(_)) { return Err(1); }
    let of = std::rc::Rc::downgrade(&f);
    let mut e = e.borrow_mut();
    let l = if let FKind::Epoll(l) = &mut e.kind { l } else { return Err(22) };
    let at = l.iter().position(|w| w.fd == fd && w.of.ptr_eq(&of));
    let w = crate::vfs::Polled { fd, of, ev: ev | 0x18, data, seen: 0, used: 0 };
    match (op, at) { (1, None) => l.push(w), (1, _) => return Err(17), (_, None) => return Err(2), (2, Some(i)) => { l.remove(i); } (_, Some(i)) => l[i] = w }
    Ok(())
}
pub fn epoll_ready(vm: &mut Vm, fd: i32, max: usize) -> Result<Vec<(u32, u64)>, i32> {
    let e = vm.ext.files.get(fd)?;
    let mut l = match &mut e.borrow_mut().kind { FKind::Epoll(l) => std::mem::take(l), _ => return Err(22) };
    // what nobody has open any more is not watched any more
    l.retain(|w| w.of.strong_count() > 0);
    let (mut o, mut end) = (vec![], 0);
    for (i, w) in l.iter_mut().enumerate() {
        let f = match w.of.upgrade() { Some(f) if w.ev & 0x3fff_ffff != 0 => f, _ => continue };
        let r = ready_file(vm, &f, w.ev) & w.ev;
        let used = f.borrow().pos;
        // each write to an eventfd is news, though nobody has read the one before: that is how the runtimes of Rust wake the thread that waits for the network
        let more = if matches!(f.borrow().kind, FKind::Event(_)) { 0x1d } else { 0x1c };
        let was = w.seen & !(if used as u32 != w.used as u32 { 0x2011 } else { 0 } | if used >> 32 != w.used >> 32 { more } else { 0 });
        w.seen = r;
        w.used = used;
        if r == 0 || w.ev & EPOLLET != 0 && r & !was == 0 { continue; }
        if w.ev & EPOLLONESHOT != 0 { w.ev &= !0x3fff_ffff; }
        o.push((r, w.data));
        if o.len() >= max { end = i + 1; break; }
    }
    // the others come first the next time
    l.rotate_left(end);
    if let FKind::Epoll(x) = &mut e.borrow_mut().kind { l.append(x); *x = l; }
    Ok(o)
}
fn deadline(vm: &Vm, c: &Ctx, ms: i64) -> u64 { if let Pend::Until(t) = c.pend { return t; } if ms < 0 { u64::MAX } else { vm.host.now().saturating_add((ms as u64).saturating_mul(1_000_000)) } }
/// A struct timespec in ns; one that is too long is for ever
pub fn span(p: u64) -> u64 { r64(p).saturating_mul(1_000_000_000).saturating_add(r64(p + 8)) }

fn syscall(vm: &mut Vm, c: &mut Ctx, nr: u64, mut a: [u64; 6]) -> NRes {
    let uid = vm.ext.uid();
    if vm.trace & T_SVC != 0 && nr == 222 && a[1] >= 1 << 19 && a[2] != 0 { let r = report(vm, c, &Stop::Svc); let j = vm.stack(); vm.log(3, "mmap", &format!("{} KiB {r}{j}", a[1] >> 10)); }
    macro_rules! ok { ($v:expr) => { return Ok($v as i64 as u64) } }
    macro_rules! rr { ($v:expr) => { return Ok(e($v.map(|x| x as u64)) as u64) } }
    // a file that a virus scanner holds: this thread asks again in a moment, and the others go on meanwhile. Not in the middle of something that nobody can put off
    macro_rules! soon { ($v:expr) => { { if !c.tied { let t = vm.t().id; if nr == 56 { vm.ext.files.patient = Some(t); } else { vm.ext.files.fs.patience(t); } } let r = $v; /* it may not have come to a question */ vm.ext.files.fs.hasty(); if let Err(crate::vfs::SOON) = r { return Err(crate::natives::io::soon(vm)); } r } } }
    let fd = a[0] as i32;
    let r: i64 = match nr {
        98 => return futex(vm, c, &a),
        220 => return clone_thread(vm, c, &a),
        63 | 67 => {
            // a timer looks at the clock of the files
            vm.ext.files.now = vm.host.now();
            let v = vm as *mut Vm;
            let r = unsafe { (*v).ext.files.read(fd, sl(a[1], a[2]), if nr == 67 { Some(a[3]) } else { None }, &mut |b| (*v).host.random(b)) };
            match r {
                Ok(Some(n)) => n as i64,
                Ok(None) => { let nb = vm.ext.files.get(fd).map_or(true, |f| f.borrow().flags & O_NONBLOCK != 0); if nb { -11 } else { return block_read(vm, c, fd); } }
                Err(crate::vfs::MADE) => match crate::fw::proxy::read(vm, fd, &[(a[1] as usize as *mut u8, a[2] as usize)], if nr == 67 { Some(a[3]) } else { None }, c.pend == Pend::None) { Ok(Some(n)) => n as i64, Ok(None) => return block_fd(vm, c, u64::MAX, &[fd]), Err(x) => -(x as i64) },
                Err(_) if vm.ext.files.get(fd).map_or(false, |f| matches!(f.borrow().kind, FKind::Net(_))) => return recv(vm, c, fd, a[1], a[2], (0, 0), 0),
                Err(x) => -(x as i64),
            }
        }
        64 | 68 => {
            let f = match vm.ext.files.get(fd) { Ok(f) => f, Err(x) => ok!(-x) };
            let k = { let f = f.borrow(); match &f.kind { FKind::Log(p) => Some(Err(*p)), FKind::Net(h) => Some(Ok(*h)), _ => None } };
            match k {
                Some(Err(p)) => { let s = String::from_utf8_lossy(sl(a[1], a[2])).trim_end().to_string(); if !s.is_empty() { vm.log(p, "native", &s); } a[2] as i64 }
                Some(Ok(h)) => match { f.borrow_mut().pos += 1 << 32; vm.host.net_send(h, sl(a[1], a[2]), None) } { Ok(n) => n as i64, Err(11) if f.borrow().flags & O_NONBLOCK == 0 => return block_fd(vm, c, u64::MAX, &[fd]), Err(x) => -(x as i64) },
                None => {
                    let r = vm.ext.files.write(fd, sl(a[1], a[2]), if nr == 68 { Some(a[3]) } else { None });
                    // the pipe is full
                    if r == Err(11) && f.borrow().patient() { return block_fd(vm, c, u64::MAX, &[fd]); }
                    let r = if r == Err(crate::vfs::MADE) { match crate::fw::proxy::write(vm, fd, &[(a[1] as usize as *mut u8, a[2] as usize)], if nr == 68 { Some(a[3]) } else { None }, c.pend == Pend::None) { Ok(Some(n)) => Ok(n), Ok(None) => return block_fd(vm, c, u64::MAX, &[fd]), Err(x) => Err(x) } } else { r };
                    crate::natives::io::wake_io(vm);
                    e(r.map(|n| n as u64))
                }
            }
        }
        65 | 66 if crate::fw::proxy::is(vm, fd) => {
            let l: Vec<_> = (0..a[2]).map(|k| (r64(a[1] + k * 16), r64(a[1] + k * 16 + 8))).filter(|p| p.1 != 0).collect();
            if l.iter().any(|(p, n)| !reach(c, nr - 2, &[a[0], *p, *n, 0, 0, 0])) { ok!(-14); }
            let l: Vec<_> = l.iter().map(|(p, n)| (*p as usize as *mut u8, *n as usize)).collect();
            let new = c.pend == Pend::None;
            match if nr == 65 { crate::fw::proxy::read(vm, fd, &l, None, new) } else { crate::fw::proxy::write(vm, fd, &l, None, new) } { Ok(Some(n)) => n as i64, Ok(None) => return block_fd(vm, c, u64::MAX, &[fd]), Err(x) => -(x as i64) }
        }
        65 | 66 | 69 | 70 => {
            let mut n = 0i64;
            for k in 0..a[2] {
                let (p, l) = (r64(a[1] + k * 16), r64(a[1] + k * 16 + 8));
                if l == 0 { continue; }
                // (the last two have a place in the file)
                let one = [a[0], p, l, a[3].wrapping_add(n as u64), 0, 0];
                if !reach(c, nr - 2, &one) { if n == 0 { n = -14; } break; }
                match syscall(vm, c, nr - 2, one) { Ok(v) => { if (v as i64) < 0 { if n == 0 { n = v as i64; } break; } n += v as i64; if (v as u64) < l { break; } } Err(t) => if n == 0 { return Err(t); } else { break; } }
            }
            n
        }
        56 => { let p = path_at(vm, fd, a[1]); let r = soon!(open_path(vm, &p, a[2] as i32, a[3] as u32)); if vm.trace & T_SVC != 0 { vm.log(3, "open", &format!("{p} = {r:?}")); } rr!(r) }
        57 => { let r = close(vm, fd); rr!(r.map(|_| 0)) }
        62 => e(vm.ext.files.seek(fd, a[1] as i64, a[2] as i32)),
        80 => match vm.ext.files.fstat(fd) { Ok(s) => { if vm.trace & T_SVC != 0 { vm.log(3, "stat", &format!("{s:?}")); } stat_out(a[1], &s, uid); 0 } Err(x) => -(x as i64) },
        // (AT_EMPTY_PATH: what is open itself, which may have no name any more)
        79 if a[3] & 0x1000 != 0 && a[1] != 0 && unsafe { *(a[1] as usize as *const u8) } == 0 && fd >= 0 => return syscall(vm, c, 80, [a[0], a[2], 0, 0, 0, 0]),
        79 => { let p = path_at(vm, fd, a[1]); match stat_path(vm, &p, a[3] & 0x100 == 0) { Ok(s) => { stat_out(a[2], &s, uid); 0 } Err(x) => -(x as i64) } }
        48 => { let p = path_at(vm, fd, a[1]); e(may(vm, &p, a[2] as i32).map(|_| 0)) }
        // only files and pipes: devices are for root
        33 => { let p = path_at(vm, fd, a[1]); match a[2] as u32 & 0o170000 { 0o010000 => e(soon!(vm.ext.files.mkfifo(&p, a[2] as u32 & 0o777)).map(|_| 0)), 0 | S_REG => match soon!(open_path(vm, &p, 0o301, a[2] as u32 & 0o777)) { Ok(f) => { let _ = close(vm, f); 0 } Err(x) => -(x as i64) }, _ => -1 } }
        34 => { let p = path_at(vm, fd, a[1]); e(soon!(vm.ext.files.fs.mkdir(&p)).map(|_| 0)) }
        52 => e(fchmod(vm, fd, a[1] as u32).map(|_| 0)),
        53 => { let p = path_at(vm, fd, a[1]); e(chmod(vm, &p, a[2] as u32).map(|_| 0)) }
        // (umask: see `most` in host/src/unix/fs.rs)
        166 => 0o77,
        36 => { let (to, p) = (unsafe { cstr(a[0]) }, path_at(vm, a[1] as i32, a[2])); e(vm.ext.files.fs.symlink(&to, &p).map(|_| 0)) }
        35 => { let p = path_at(vm, fd, a[1]); e(soon!(vm.ext.files.fs.remove(&p, Some(a[2] & 0x200 != 0))).map(|_| 0)) }
        // (RENAME_NOREPLACE; what else there is, no file system has to know)
        276 if a[4] & !1 != 0 => -22,
        276 if a[4] & 1 != 0 && { let q = path_at(vm, a[2] as i32, a[3]); stat_path(vm, &q, false).is_ok() } => -17,
        38 | 276 => { let (p, q) = (path_at(vm, fd, a[1]), path_at(vm, a[2] as i32, a[3])); e(soon!(vm.ext.files.fs.rename(&p, &q)).map(|_| 0)) }
        46 => e(vm.ext.files.truncate(fd, a[1]).map(|_| 0)),
        // to make a hole in it or to take a part out: whoever asks writes zeros himself then
        47 if a[1] & !1 != 0 => -95,
        // with room behind the end of the file, which keeps its length
        47 if a[1] == 1 => if vm.ext.files.get(fd).is_ok() { 0 } else { -9 },
        47 => e(vm.ext.files.reserve(fd, a[2] as i64, a[3] as i64).map(|_| 0)),
        78 => { let p = path_at(vm, fd, a[1]); let r = if let Some(l) = proc_link(vm, &p) { Ok(l) } else if p.starts_with("/proc/self/fd/") { Err(2) } else { vm.ext.files.fs.readlink(&p) }; match r { Ok(s) => { let n = s.len().min(a[3] as usize); sl(a[2], n as u64).copy_from_slice(&s.as_bytes()[..n]); n as i64 } Err(x) => -(x as i64) } }
        17 => { let s = vm.proc().cwd.clone(); let n = s.len() + 1; if n as u64 > a[1] { ok!(-34); } sl(a[0], n as u64)[..n - 1].copy_from_slice(s.as_bytes()); sl(a[0], n as u64)[n - 1] = 0; n as i64 }
        49 | 50 => {
            let p = if nr == 49 { path_at(vm, -100, a[0]) } else { match vm.ext.files.get(fd) { Ok(f) => f.borrow().path.clone(), Err(x) => ok!(-x) } };
            match if p.is_empty() { Err(20) } else { stat_path(vm, &p, true) } { Ok(s) if s.mode & 0o170000 == S_DIR => { vm.proc().cwd = p; 0 } Ok(_) => -20, Err(x) => -(x as i64) }
        }
        61 => {
            let f = match vm.ext.files.get(fd) { Ok(f) => f, Err(x) => ok!(-x) };
            let (p, pos) = { let f = f.borrow(); (f.path.clone(), f.pos as usize) };
            let mut l = vec![".".to_string(), "..".to_string()];
            match list(vm, &p) { Ok(v) => l.extend(v), Err(x) => ok!(-x) }
            let mut o = 0u64;
            let mut k = pos;
            while k < l.len() {
                let n = &l[k];
                let sz = (19 + n.len() as u64 + 1 + 7) & !7;
                if o + sz > a[2] { break; }
                let q = a[1] + o;
                let kind = if n == "." || n == ".." { S_DIR } else { stat_path(vm, &format!("{}/{n}", p.trim_end_matches('/')), true).map_or(S_REG, |s| s.mode & 0o170000) };
                w64(q, k as u64 + 10); w64(q + 8, k as u64 + 1);
                let b = sl(q + 16, sz - 16);
                b.fill(0);
                b[..2].copy_from_slice(&(sz as u16).to_le_bytes());
                b[2] = (kind >> 12) as u8;
                b[3..3 + n.len()].copy_from_slice(n.as_bytes());
                o += sz;
                k += 1;
            }
            f.borrow_mut().pos = k as u64;
            o as i64
        }
        43 | 44 => { let b = sl(a[1], 120); b.fill(0); let (fr, to) = vm.ext.files.fs.space(); w64(a[1], 0xef53); w64(a[1] + 8, 4096); w64(a[1] + 16, to / 4096); w64(a[1] + 24, fr / 4096); w64(a[1] + 32, fr / 4096); w64(a[1] + 40, 1 << 20); w64(a[1] + 48, 1 << 19); w64(a[1] + 64, 255); w64(a[1] + 72, 4096); 0 }
        23 => { let f = vm.ext.files.get(fd); rr!(f.map(|f| vm.ext.files.add_fd(f))) }
        19 | 20 | 24 | 26 | 59 | 85 | 198 | 199 | 242 | 278 if odd(nr, &a) => -22,
        24 => { let f = match vm.ext.files.get(fd) { Ok(f) => f, Err(x) => ok!(-x) }; let n = a[1] as u32 as usize; if n >= 32768 { ok!(-9) } if a[1] as i32 == fd { ok!(-22) } put(vm, f, n); n as i64 }
        // who is in the way of this lock? there is no other process
        25 if matches!(a[1], 5 | 36) && vm.ext.files.get(fd).is_ok() => { unsafe { *(a[2] as usize as *mut u16) = 2; } 0 }
        25 => e(fcntl(vm, fd, a[1] as i32, a[2])),
        29 if a[1] >> 8 & 255 == 0x77 && vm.ext.files.ashmem(fd).is_some() => { let m = vm.ext.files.ashmem(fd).unwrap(); e(ashmem(vm, &m, a[1], a[2])) }
        29 if crate::vfs::pty_of(&vm.ext.files, fd).is_some_and(|_| a[1] != 0x5421) => crate::vfs::pty_of(&vm.ext.files, fd).unwrap().borrow().tty().map_or(-25, |t| t.ioctl(a[1], a[2])),
        29 => match a[1] { 0x5421 => { let on = r32(a[2]) != 0; if let Ok(f) = vm.ext.files.get(fd) { let mut g = f.borrow_mut(); if on { g.flags |= O_NONBLOCK } else { g.flags &= !O_NONBLOCK } } 0 } 0x541b => match crate::natives::io::avail(vm, fd) { Ok(n) => { w32(a[2], n); 0 } Err(e) => -(e as i64) }, _ => -25 },
        59 => { let q = std::rc::Rc::new(std::cell::RefCell::new(std::collections::VecDeque::new())); let fl = a[1] as i32; let r = vm.ext.files.add(OpenFile { kind: FKind::Chan(Some(q.clone()), None), pos: 0, flags: fl, path: String::new() }); let w = vm.ext.files.add(OpenFile { kind: FKind::Chan(None, Some(q)), pos: 0, flags: fl | 1, path: String::new() }); w32(a[0], r as u32); w32(a[0] + 4, w as u32); 0 }
        199 => { let mk = || std::rc::Rc::new(std::cell::RefCell::new(std::collections::VecDeque::new())); let (p, q) = (mk(), mk()); let fl = a[1] as i32 & O_NONBLOCK | 2; let x = vm.ext.files.add(OpenFile { kind: FKind::Chan(Some(p.clone()), Some(q.clone())), pos: 0, flags: fl, path: String::new() }); let y = vm.ext.files.add(OpenFile { kind: FKind::Chan(Some(q), Some(p)), pos: 0, flags: fl, path: String::new() }); w32(a[3], x as u32); w32(a[3] + 4, y as u32); 0 }
        // (a semaphore has the lowest bit)
        19 => vm.ext.files.add(OpenFile { kind: FKind::Event(a[0] as u32 as u64), pos: 0, flags: a[1] as i32 | 2, path: String::new() }) as i64,
        20 => vm.ext.files.add(OpenFile { kind: FKind::Epoll(vec![]), pos: 0, flags: 0, path: String::new() }) as i64,
        21 => { let (ev, d) = if a[1] == 2 { (0, 0) } else { (r32(a[3]), r64(a[3] + 8)) }; if vm.trace & T_SVC != 0 { vm.log(3, "epoll", &format!("{} {fd}: {} for {ev:x}", ["", "add", "del", "mod"][a[1] as usize & 3], a[2] as i32)); } rr!(epoll_ctl(vm, fd, a[1], a[2] as i32, ev, d).map(|_| 0)) }
        22 => {
            let v = match epoll_ready(vm, fd, a[2] as usize) { Ok(v) => v, Err(x) => ok!(-x) };
            if !v.is_empty() { if vm.trace & T_SVC != 0 { vm.log(3, "epoll", &format!("{fd}: {v:x?}")); } for (i, (ev, d)) in v.iter().enumerate() { w32(a[1] + i as u64 * 16, *ev); w64(a[1] + i as u64 * 16 + 8, *d); } ok!(v.len()) }
            let d = deadline(vm, c, a[3] as i32 as i64);
            if vm.host.now() >= d { ok!(0) }
            c.pend = Pend::Until(d);
            return block_fd(vm, c, d, &[fd]);
        }
        73 => {
            // ppoll
            let mut n = 0;
            for i in 0..a[1] { let q = a[0] + i * 8; let ev = r32(q + 4) & 0xffff; let f = r32(q) as i32; let r = if f < 0 { 0 } else { ready(vm, f, ev) }; unsafe { *((q + 6) as usize as *mut u16) = r as u16; } if r != 0 { n += 1; } }
            if n > 0 { ok!(n) }
            let d = if a[2] == 0 { deadline(vm, c, -1) } else { deadline(vm, c, (r64(a[2]) * 1000 + r64(a[2] + 8) / 1_000_000) as i64) };
            if vm.host.now() >= d { ok!(0) }
            let l: Vec<i32> = (0..a[1]).map(|i| r32(a[0] + i * 8) as i32).collect();
            return block_fd(vm, c, d, &l);
        }
        72 => {
            // pselect6
            let nf = a[0] as usize;
            let get = |p: u64, i: usize| p != 0 && r64(p + (i / 64 * 8) as u64) >> (i % 64) & 1 != 0;
            let mut hit = vec![];
            for i in 0..nf { let ev = if get(a[1], i) { 1 } else { 0 } | if get(a[2], i) { 4 } else { 0 }; if ev != 0 { let r = ready(vm, i as i32, ev); if r != 0 { hit.push((i, r)); } } }
            let d = if a[4] == 0 { deadline(vm, c, -1) } else { deadline(vm, c, (r64(a[4]) * 1000 + r64(a[4] + 8) / 1_000_000) as i64) };
            if hit.is_empty() && vm.host.now() < d { let l: Vec<i32> = (0..nf).filter(|i| get(a[1], *i) || get(a[2], *i)).map(|i| i as i32).collect(); return block_fd(vm, c, d, &l); }
            for p in [a[1], a[2], a[3]] { if p != 0 { for k in 0..(nf + 63) / 64 { w64(p + k as u64 * 8, 0); } } }
            let mut n = 0;
            for (i, r) in hit { for (p, m) in [(a[1], 0x11u32), (a[2], 0xc)] { if p != 0 && r & m != 0 { let q = p + (i / 64 * 8) as u64; w64(q, r64(q) | 1 << (i % 64)); n += 1; } } }
            n
        }
        85 => vm.ext.files.add(OpenFile { kind: FKind::Timer(0, 0), pos: 0, flags: a[1] as i32, path: String::new() }) as i64,
        86 => { let f = match vm.ext.files.get(fd) { Ok(f) => f, Err(x) => ok!(-x) }; let now = vm.host.now(); let (iv, v) = (span(a[2]), span(a[2] + 16)); if let FKind::Timer(at, i) = &mut f.borrow_mut().kind { *at = if v == 0 { 0 } else if a[1] & 1 != 0 { v } else { now.saturating_add(v) }; *i = iv; } crate::natives::io::wake_io(vm); 0 }
        222 => {
            // bionic hides each thread's shadow call stack at a random place in 16 MiB of nothing; with the random number taken out only its first
            // pages are needed. Whoever else reserves that much means it: apps do, and the linker, whose own libc cannot be patched
            let short = a[1] == GUARD && a[2] == 0 && a[3] & 0x20 != 0 && { let lr = c.cpu.x[30]; vm.proc().maps.iter().any(|m| lr >= m.0 && lr < m.1 && m.2.ends_with("/libc.so") && m.2.starts_with("/system/")) };
            if short { vm.proc().scs = true; a[1] = 32 << 10; }
            if a[3] & 0x10 != 0 { super::jit::invalidate(a[0], a[1]); }
            // a file that an app makes: that part of it is fetched first
            if a[3] & 0x20 == 0 && crate::fw::proxy::is(vm, a[4] as i32) {
                if a[2] & 2 != 0 && a[3] & 1 != 0 { ok!(-19); }
                let f = match crate::fw::proxy::real(vm, a[4] as i32, a[5], a[1]) { Ok(Some(f)) => f, Ok(None) => ok!(-9), Err(Ok(_)) => return block_fd(vm, c, u64::MAX, &[a[4] as i32]), Err(Err(x)) => ok!(-x) };
                let r = mmap(vm, a[0], a[1], a[2] as i32, a[3] as i32, f, 0);
                let _ = vm.ext.files.close(f);
                ok!(e(r));
            }
            match mmap(vm, a[0], a[1], a[2] as i32, a[3] as i32, a[4] as i32, a[5]) { Ok(p) => { if short { vm.proc().short.insert(p); } if vm.t().realm != 0 { asked(vm, p, a[1], a[3], c.cpu.x[30]); } p as i64 } Err(x) => -(x as i64) }
        }
        215 => {
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            if a[0] & 4095 != 0 || a[1] == 0 { ok!(-22); }
            if a[1] == GUARD && vm.proc().short.remove(&a[0]) { a[1] = 32 << 10; } if vm.t().realm != 0 { given(vm, a[0], a[1]); } super::jit::invalidate(a[0], a[1]); super::child::unmap(vm, a[0], a[1]); 0 }
        226 => { super::jit::invalidate(a[0], a[1]); e(super::child::protect(vm, a[0], a[1], protection(a[2] as i32)).map(|_| 0)) }
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        216 => match super::child::remap(vm, a[0], a[1], a[2], a[3] as i32, a[4]) {
            Ok(p) => { moved(&mut vm.proc().maps, a[0], a[1], p, a[2]); p as i64 }
            Err(x) => -(x as i64),
        },
        #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
        233 | 227 => {
            let Some(pages) = c.cpu.memory.as_ref() else { ok!(-12); };
            if a[0] & 4095 != 0 { ok!(-22); }
            if a[1] == 0 { ok!(0); }
            if pages.validate(a[0], a[1] as usize).is_err() || pages.check(a[0], a[1] as usize, 0).is_err() { ok!(-12); }
            if nr == 227 { vm.ext.files.fs.msync(a[0], a[1] as usize); 0 } else if a[2] == 4 { e(pages.discard(a[0], a[1] as usize).map(|_| 0)) } else { 0 }
        }
        // a program notes what it has where: a new piece with what was in the old one
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        216 if !vm.proc().exe.is_empty() => {
            super::jit::invalidate(a[0], a[1]);
            let n = (a[2] + 4095) & !4095;
            if a[3] & 2 == 0 && a[2] <= a[1] { if n < a[1] { super::child::unmap(vm, a[0] + n, a[1] - n); } ok!(a[0] as i64); }
            if a[3] & 3 == 0 { ok!(-12); }
            match mmap(vm, a[4], a[2], 3, if a[3] & 2 != 0 { 0x32 } else { 0x22 }, -1, 0) { Ok(p) => { sl(p, a[1].min(a[2])).copy_from_slice(sl(a[0], a[1].min(a[2]))); super::child::unmap(vm, a[0], a[1]); p as i64 } Err(x) => -(x as i64) }
        }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        216 if a[3] & 2 != 0 => match { super::jit::invalidate(a[0], a[1]); super::jit::invalidate(a[4], a[2]); vm.ext.files.fs.move_to(a[0], a[1] as usize, a[2] as usize, a[4]) } {
            Ok(p) => { moved(&mut vm.proc().maps, a[0], a[1], p, a[2]); p as i64 }
            Err(38) => match mmap(vm, a[4], a[2], 3, 0x32, -1, 0) { Ok(p) => { let n = a[1].min(a[2]); unsafe { std::ptr::copy_nonoverlapping(a[0] as usize as *const u8, p as usize as *mut u8, n as usize); } super::child::unmap(vm, a[0], a[1]); p as i64 } Err(x) => -(x as i64) },
            Err(x) => -(x as i64),
        },
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        216 => match { super::jit::invalidate(a[0], a[1]); vm.ext.files.fs.mremap(a[0], a[1] as usize, a[2] as usize, a[3] as i32) } { Ok(p) => { moved(&mut vm.proc().maps, a[0], a[1], p, a[2]); p as i64 } Err(x) => -(x as i64) },
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        233 => { if a[2] == 4 { super::jit::invalidate(a[0], a[1]); } vm.ext.files.fs.madvise(a[0], a[1] as usize, a[2] as i32); 0 }
        #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
        227 => { vm.ext.files.fs.msync(a[0], a[1] as usize); 0 }
        82 | 83 => match crate::fw::proxy::sync(vm, fd, c.pend == Pend::None) { Ok(Some(_)) => 0, Ok(None) => return block_fd(vm, c, u64::MAX, &[fd]), Err(x) => -(x as i64) },
        228 | 229 | 230 | 231 | 223 | 81 | 54 | 55 | 99 | 118 | 119 | 122 | 164 | 283 | 91 | 143..=147 | 149 | 159 | 213 | 267 => 0,
        148 | 150 => { for p in &a[..3] { w32(*p, uid); } 0 }
        88 => {
            // (no name: the file is open)
            let p = if a[1] == 0 { match vm.ext.files.get(fd) { Ok(f) => f.borrow().path.clone(), Err(x) => ok!(-x) } } else { path_at(vm, fd, a[1]) };
            // the second one is when it was changed. Now, if nobody says when; or as it was
            let ms = if a[2] == 0 { vm.host.wall_ms() } else { match r64(a[2] + 24) { 0x3fff_ffff => vm.host.wall_ms(), 0x3fff_fffe => ok!(0), n => r64(a[2] + 16) as i64 * 1000 + (n / 1_000_000) as i64 } };
            if let Err(x) = stat_path(vm, &p, true) { ok!(-x) }
            e(vm.ext.files.fs.set_mtime(&p, ms as _).map(|_| 0))
        }
        32 => match vm.ext.files.flock(fd, a[1] as i32) { Ok(()) => 0, Err(11) if a[1] & 4 == 0 => return block_fd(vm, c, u64::MAX, &[fd]), Err(x) => -(x as i64) },
        232 => {
            #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
            {
                if a[0] & 4095 != 0 { ok!(-22); }
                if !vm.ext.files.fs.mapped(a[0], a[1] as usize) { ok!(-12); }
            }
            sl(a[2], a[1].div_ceil(4096)).fill(1);
            0
        }
        113 => { let ns = match a[0] { 0 | 5 => vm.host.wall_ms() as u64 * 1_000_000 + vm.host.now() % 1_000_000, n @ (2 | 3) => { let all: u64 = if n == 2 { vm.threads.iter().flatten().map(|t| t.ns).sum() } else { vm.t().ns }; all + vm.host.now().saturating_sub(vm.since) } _ => vm.host.now() }; w64(a[1], ns / 1_000_000_000); w64(a[1] + 8, ns % 1_000_000_000); 0 }
        114 => { if a[1] != 0 { w64(a[1], 0); w64(a[1] + 8, 1); } 0 }
        169 => { if a[0] == 0 { ok!(0); } let ms = vm.host.wall_ms() as u64; w64(a[0], ms / 1000); w64(a[0] + 8, ms % 1000 * 1000); 0 }
        101 | 115 => {
            let p = if nr == 101 { a[0] } else { a[2] };
            let ns = span(p);
            let d = if let Pend::Until(t) = c.pend { t } else if nr == 115 && a[1] & 1 != 0 { if a[0] == 0 { vm.host.now() + ns.saturating_sub(vm.host.wall_ms() as u64 * 1_000_000) } else { ns } } else { vm.host.now().saturating_add(ns) };
            if vm.host.now() >= d { ok!(0) }
            c.pend = Pend::Until(d);
            vm.t().wake_at = d;
            return Err(Trap::Block(Wait::Sleep));
        }
        124 => { if c.pend == Pend::None { c.pend = Pend::Until(0); vm.t().wake_at = 0; return Err(Trap::Block(Wait::Sleep)); } 0 }
        123 => { let n = crate::fw::os::cores(vm); sl(a[2], a[1].min(8)).fill(0); sl(a[2], 1)[0] = (1u8 << n) - 1; 8 }
        120 => 0, 121 => { w32(a[1], 0); 0 } 125 | 126 => 0,
        // the numbers of setpriority and getpriority: how nice a thread is to others
        140 => { if a[0] == 0 { if let Some(t) = vm.by_tid(a[1] as i32) { t.nice = (a[2] as i32).clamp(-20, 19); } } 0 }
        141 => 20 - if a[0] == 0 { vm.by_tid(a[1] as i32).map_or(0, |t| t.nice) as i64 } else { 0 },
        168 => { if a[0] != 0 { w32(a[0], 0); } if a[1] != 0 { w32(a[1], 0); } 0 }
        172 if vm.t().realm != 0 => vm.pid() as i64, 172 => super::child::me(vm) as i64, 157 if !vm.proc().exe.is_empty() => { let p = vm.proc(); p.who.group = p.who.pid; p.who.pid as i64 } 173 => { let p = vm.proc(); if p.who.pid == super::child::first() { p.from.max(1) as i64 } else { p.who.of as i64 } } 154 => { super::child::regroup(vm, a[0] as u32, a[1] as u32); 0 } 155 | 156 => super::child::group(vm, if nr == 155 { a[0] as u32 } else { 0 }) as i64, 174..=177 => uid as i64, 178 => if c.tid == vm.main_tid { super::child::me(vm) as i64 } else { c.tid as i64 },
        96 => { c.clear_tid = a[0]; if c.tid == vm.main_tid { super::child::me(vm) as i64 } else { c.tid as i64 } }
        93 | 94 => {
            if super::child::lone(vm) || nr == 94 && super::child::others(vm) { return super::child::exit(vm, c, Some(a[0] as i32 & 255)); }
            // (the first thread of a program has ended with pthread_exit: the program goes on until the last one has)
            if nr == 93 && c.tid == vm.main_tid && !vm.proc().exe.is_empty() { vm.t().wake_at = vm.host.now() + 20_000_000; return Err(Trap::Block(Wait::Sleep)); }
            if nr == 94 { vm.log(6, "native", &format!("exit_group({}) from {}", a[0], "native code")); let r = report(vm, c, &Stop::Svc); vm.log(6, "native", &r); if a[0] as i32 != 0 && vm.t().realm == 0 { let at = upper(vm, c); crate::fall::closed(vm, a[0] as i32, at); vm.ext.fw.cmds.push(format!("crash it closed itself, code {}", a[0] as i32)); } return Err(Trap::Exit(a[0] as i32)); }
            // (whoever waits for its end looks at once at what it has written)
            if !c.late.is_empty() { super::jni::settle(vm, c); }
            if c.clear_tid != 0 { let p = c.clear_tid; w32(p, 0); wake_futex(vm, p, 1); }
            // leave through the frame that started the thread
            c.cpu.pc = vm.proc().ret;
            c.cpu.x[0] = 0;
            return Ok(0);
        }
        129 | 130 | 131 | 240 => {
            if nr == 129 { if crate::realm::kill(vm, a[0] as u32, a[1] as i32) { ok!(0) } if let Some(r) = super::child::kill(vm, a[0] as i32, a[1] as i32) { ok!(r) } }
            let sig = if nr == 131 || nr == 240 { a[2] } else { a[1] };
            if sig == 0 { ok!(0) }
            let k = super::signal::key(vm, sig as u32);
            let h = vm.proc().sigs.get(&k).copied();
            let who = if nr == 131 || nr == 240 { a[1] } else { a[0] };
            if super::timer::tell(vm, who as u32, sig as u32) { ok!(0) }
            // (whoever sends it to the whole group often wants to stay himself: timeout)
            if h.is_some_and(|h| h[0] == 1) && sig != 9 && sig != 19 { ok!(0) }
            // a collector that stops the world sends them all the time
            static SAID: [std::sync::atomic::AtomicU8; 65] = [const { std::sync::atomic::AtomicU8::new(0) }; 65];
            let much = SAID.get(sig as usize).map_or(false, |s| s.fetch_update(std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed, |v| (v < 3).then_some(v + 1)).is_err());
            vm.log(if much { 3 } else { 5 }, "native", &format!("signal {sig} to {who}, handler {:x?}", h.map(|h| h[0])));
            let to = if nr == 129 { super::signal::any(vm, c.tid, sig as u32) } else if who == super::child::me(vm) as u64 { vm.main_tid } else { who as u32 };
            if sig < 65 && super::signal::send(vm, c.tid, to, sig as u32) { ok!(0) }
            // (abort of a program that is alone says more, below)
            if super::child::lone(vm) && sig == 9 || super::child::others(vm) && matches!(sig, 6 | 9) { return super::child::exit(vm, c, Some(-(sig as i32))); }
            if sig == 9 || sig == 15 { vm.proc().fell = sig as i32; return Err(Trap::Exit(128 + sig as i32)); }
            if sig == 6 { return Err(die(vm, c, "native code called abort()", &Stop::Svc)); }
            0
        }
        132 => { if a[1] != 0 { w64(a[1], c.altstack.0); w32(a[1] + 8, if c.altstack.1 == 0 { 2 } else { 0 }); w64(a[1] + 16, c.altstack.1); } if a[0] != 0 { c.altstack = (r64(a[0]), r64(a[0] + 16)); } 0 }
        134 => { let (k, p) = (super::signal::key(vm, a[0] as u32), vm.proc()); let old = p.sigs.get(&k).copied().unwrap_or([0; 4]); // the linker sets up a handler that hands crashes to a daemon, which is not here
            if a[1] != 0 && !(p.linker.0..p.linker.1).contains(&c.cpu.pc) { let h = r64(a[1]); p.sigs.insert(k, [h, r64(a[1] + 8), r64(a[1] + 16), r64(a[1] + 24)]); if h == 1 || h == 0 && matches!(a[0], 17 | 18 | 23 | 28) { super::signal::forget(vm, a[0] as u32); } } if a[2] != 0 { for k in 0..4 { w64(a[2] + k as u64 * 8, old[k]); } } 0 }
        135 => { if a[2] != 0 { w64(a[2], c.sigmask); } if a[1] != 0 { let m = r64(a[1]); c.sigmask = match a[0] { 0 => c.sigmask | m, 1 => c.sigmask & !m, _ => m }; } 0 }
        136 => { w64(a[0], c.sigpend & c.sigmask); 0 }
        137 if a[0] != 0 && c.sigpend & r64(a[0]) != 0 => return super::signal::wait(vm, c, a[0], a[1], 0),
        102 => return super::timer::alarm(vm, a[0], 0, a[1]), 103 => return super::timer::alarm(vm, a[0], a[1], a[2]),
        107..=111 | 137 if super::timer::known(nr, a[0]) => return super::timer::syscall(vm, c, nr, &a),
        133 => return super::signal::suspend(vm, c, r64(a[0])),
        137 => { let d = if a[2] != 0 { deadline(vm, c, (r64(a[2]) * 1000 + r64(a[2] + 8) / 1_000_000) as i64) } else { u64::MAX }; return super::signal::wait(vm, c, a[0], a[1], d); }
        160 => { let b = sl(a[0], 65 * 6); b.fill(0); for (i, s) in ["Linux", "localhost", "5.4.0-tinydroid", "#1 SMP PREEMPT", "aarch64", "localdomain"].iter().enumerate() { b[i * 65..i * 65 + s.len()].copy_from_slice(s.as_bytes()); } 0 }
        163 => { rlimit(a[0], a[1]); 0 } 261 => { if a[3] != 0 { rlimit(a[1], a[3]); } 0 }
        165 => { sl(a[1], 144).fill(0); 0 }
        153 => { sl(a[0], 32).fill(0); (vm.host.now() / 10_000_000) as i64 }
        167 => match a[0] { 15 => { let n = unsafe { cstr(a[1]) }; vm.t().name = n.clone(); c.name = n; 0 } 16 => { let n = c.name.clone(); let b = sl(a[1], 16); b.fill(0); let k = n.len().min(15); b[..k].copy_from_slice(&n.as_bytes()[..k]); 0 } 3 => 1, 21 => 0, /* marks in the top byte of an address: all of it counts here */ 55 | 56 => -22, _ => 0 },
        179 => { sl(a[0], 112).fill(0); w64(a[0], vm.host.now() / 1_000_000_000); let t = vm.ext.fw.ram_mb as u64 * (1 << 20); w64(a[0] + 32, t); w64(a[0] + 40, t / 2); unsafe { *((a[0] + 80) as usize as *mut u16) = 100; } w32(a[0] + 104, 1); 0 }
        214 => 0,
        278 => { vm.host.random(sl(a[0], a[1])); a[1] as i64 }
        279 => { let r = vm.ext.files.memfd(&unsafe { cstr(a[0]) }, a[1] as u32); rr!(r) }
        270 => { let mut n = 0u64; let (mut li, mut ri) = (0, 0); let (mut lo, mut ro) = (0u64, 0u64); while li < a[2] && ri < a[4] { let (lp, ll) = (r64(a[1] + li * 16), r64(a[1] + li * 16 + 8)); let (rp, rl) = (r64(a[3] + ri * 16), r64(a[3] + ri * 16 + 8)); let k = (ll - lo).min(rl - ro); if k > 0 { if !vm.ext.files.fs.mapped(rp + ro, k as usize) { if n == 0 { ok!(-14) } break; } unsafe { std::ptr::copy(rp.wrapping_add(ro) as usize as *const u8, (lp + lo) as usize as *mut u8, k as usize); } } lo += k; ro += k; n += k; if lo == ll { li += 1; lo = 0; } if ro == rl { ri += 1; ro = 0; } } n as i64 }
        90 => { if a[1] != 0 { sl(a[1], 24).fill(0); } 0 }
        117 => 0,
        198 if a[0] == 1 => vm.ext.files.unix(a[1] as i32 & O_NONBLOCK | 2) as i64,
        200 if un(vm, a[1], a[2]).is_some() => { let n = un(vm, a[1], a[2]).unwrap(); e(vm.ext.files.unix_bind(fd, &n).map(|_| 0)) }
        198 => match vm.host.net_socket(a[0] as i32, a[1] as i32 & 15) { Ok(h) => vm.ext.files.add(OpenFile { kind: FKind::Net(h), pos: 0, flags: a[1] as i32 & O_NONBLOCK | 2, path: String::new() }) as i64, Err(x) => -(x as i64) },
        200 | 201 if net_of(vm, fd).is_none() => 0,
        200 => match get_addr(a[1], a[2]) { Some((ip, p)) => e(bind(vm, fd, &ip, p).map(|_| 0)), None => -22 },
        201 => e(listen(vm, fd).map(|_| 0)),
        208 if a[1] == 1 && matches!(a[2], 2 | 15) => { if let (Some(h), true) = (net_of(vm, fd), a[3] != 0 && a[4] >= 4 && r32(a[3]) != 0) { vm.host.net_share(h); } 0 }
        208 if a[1] == 1 && a[2] == 20 && a[3] != 0 && a[4] >= 16 => {
            if vm.ext.files.get(fd).is_err() { ok!(-9) }
            let ns = r64(a[3]).saturating_mul(1_000_000_000).saturating_add(r64(a[3] + 8).saturating_mul(1000));
            if ns == 0 { vm.proc().waits.remove(&fd); } else { vm.proc().waits.insert(fd, ns); }
            0
        }
        208 => if opt(a[1], a[2]) { 0 } else { -92 },
        210 => match (vm.ext.files.get(fd), net_of(vm, fd)) { (Err(x), _) => -(x as i64), (_, Some(h)) => { vm.host.net_shut(h, a[1] as i32); 0 } (Ok(f), _) => { let r = f.borrow_mut().shut(a[1] as i32); crate::natives::io::wake_io(vm); r } },
        203 => return connect(vm, c, fd, a[1], a[2]),
        204 | 205 if vm.ext.files.unix_end(fd, nr == 205).is_some() => {
            let n = vm.ext.files.unix_end(fd, nr == 205).unwrap();
            let mut b = vec![1, 0];
            b.extend(&n);
            if n.first().is_some_and(|c| *c != 0) { b.push(0); }
            if a[1] != 0 && a[2] != 0 { let k = b.len().min(r32(a[2]) as usize); sl(a[1], k as u64).copy_from_slice(&b[..k]); w32(a[2], b.len() as u32); }
            0
        }
        204 | 205 => match end_of(vm, fd, nr == 205) { Ok(n) => { put_addr(a[1], a[2], &n); 0 } Err(_) if nr == 205 => -107, Err(_) => { put_addr(a[1], a[2], &(vec![0; 4], 0)); 0 } },
        206 => {
            let to = get_addr(a[4], a[5]);
            match (net_of(vm, fd), &to) { (Some(h), Some((ip, p))) => match vm.host.net_send(h, sl(a[1], a[2]), Some((ip, *p))) { Ok(n) => n as i64, Err(x) => -(x as i64) }, _ => return syscall(vm, c, 64, [a[0], a[1], a[2], 0, 0, 0]) }
        }
        207 => return recv(vm, c, fd, a[1], a[2], (a[4], a[5]), a[3]),
        209 if !opt(a[1], a[2]) => -92,
        209 => {
            let v = match (a[1], a[2]) {
                (1, 4) => net_of(vm, fd).map_or(0, |h| vm.host.net_error(h) as u32),
                (1, k) if about(vm, fd, k as i32).is_some() => about(vm, fd, k as i32).unwrap(),
                (1, 7 | 8) => 212992,
                _ => 0,
            };
            if a[4] != 0 { w32(a[4], 4); }
            if a[3] != 0 { w32(a[3], v); }
            0
        }
        211 => return send_msg(vm, c, fd, a[1]),
        212 => return recv_msg(vm, c, fd, a[1], a[2]),
        // several at once: an array of { msghdr, how many bytes }; only the first one is waited for
        243 | 269 => {
            let mut k = 0;
            while k < a[2] && (k == 0 || net_of(vm, fd).is_some()) {
                let m = a[1] + k * 64;
                let r = if nr == 269 { send_msg(vm, c, fd, m)? } else { recv_msg(vm, c, fd, m, a[3] | if k > 0 { 0x40 } else { 0 })? };
                if (r as i64) < 0 { if k == 0 { return Ok(r); } break; }
                w32(m + 56, r as u32);
                k += 1;
            }
            k as i64
        }
        202 | 242 => match vm.ext.files.unix_accept(fd, if nr == 242 { a[3] as i32 & O_NONBLOCK } else { 0 }) {
            Ok(Some(n)) => { if a[1] != 0 && a[2] != 0 { match vm.ext.files.tcp_end(n, true) { Some(who) => put_addr(a[1], a[2], &who), None => { unsafe { *(a[1] as usize as *mut u16) = 1; } w32(a[2], 2); } } } n as i64 }
            Ok(None) if vm.ext.files.get(fd).map_or(false, |f| f.borrow().flags & O_NONBLOCK == 0) => return block_fd(vm, c, u64::MAX, &[fd]),
            _ => -11,
        },
        139 => return Ok(super::signal::finish(c)),
        // inotify
        26 => vm.ext.files.ear(a[0] as i32 & O_NONBLOCK) as i64,
        27 => { let p = path_at(vm, -100, a[1]); e(vm.ext.files.hear(fd, &p, a[2] as u32).map(|w| w as u64)) }
        28 => e(vm.ext.files.unhear(fd, a[1] as i32).map(|_| 0)),
        71 if !vm.ext.files.room(fd) => { if vm.ext.files.get(fd).is_ok_and(|f| f.borrow().patient()) { return block_fd(vm, c, u64::MAX, &[fd]); } -11 }
        71 if crate::fw::proxy::is(vm, a[1] as i32) => {
            let mut b = vec![0u8; a[3].min(128 << 10) as usize];
            let off = if a[2] != 0 { Some(r64(a[2])) } else { None };
            match crate::fw::proxy::read(vm, a[1] as i32, &[(b.as_mut_ptr(), b.len())], off, c.pend == Pend::None) { Ok(Some(k)) => { if let Some(o) = off { w64(a[2], o + k as u64); } let r = e(vm.ext.files.write_whole(fd, &b[..k]).map(|n| n as u64)); crate::natives::io::wake_io(vm); r } Ok(None) => return block_fd(vm, c, u64::MAX, &[a[1] as i32]), Err(x) => -(x as i64) }
        }
        71 => { let n = a[3].min(1 << 20); let mut b = vec![0u8; n as usize]; let off = if a[2] != 0 { Some(r64(a[2])) } else { None }; match vm.ext.files.read(a[1] as i32, &mut b, off, &mut |_| {}) { Ok(Some(k)) => { if let Some(o) = off { w64(a[2], o + k as u64); } e(vm.ext.files.write_whole(fd, &b[..k]).map(|n| n as u64)) } Ok(None) => -11, Err(x) => -(x as i64) } }
        // attributes of files: nobody can give a file one, so it has only its name for SELinux, which comes with its end
        8..=10 => {
            let p = if nr == 10 { vm.ext.files.get(fd).map_or(String::new(), |f| f.borrow().path.clone()) } else { path_at(vm, -100, a[0]) };
            if p.is_empty() { ok!(-61) }
            match crate::natives::io::attribute(vm, &p, &unsafe { cstr(a[1]) }, nr != 9) { Ok(v) => { let n = v.len() as u64 + 1; if a[3] != 0 { if a[3] < n { ok!(-34) } let to = sl(a[2], n); to[..v.len()].copy_from_slice(v.as_bytes()); to[v.len()] = 0; } n as i64 } Err(x) => -(x as i64) }
        }
        5..=7 => -95, 14..=16 => -61, 11..=13 => 0,
        super::signal::FALL..=1064 => { let sig = (nr - super::signal::FALL) as i32; if super::child::lone(vm) || super::child::others(vm) { return super::child::exit(vm, c, Some(-sig)); } vm.proc().fell = sig; return Err(Trap::Exit(128 + sig)); }
        221 if !vm.proc().exe.is_empty() => return super::child::turn(vm, c, &a),
        260 => return super::child::wait4(vm, c, &a), 95 => return super::child::waitid(vm, c, &a), 37 => -1, 291 => ENOSYS, 281 | 221 => -13,
        45 => { let p = path_at(vm, -100, a[0]); match soon!(open_path(vm, &p, 1, 0)) { Ok(f) => { let r = syscall(vm, c, 46, [f as u64, a[1], 0, 0, 0, 0]); let _ = close(vm, f); return r; } Err(x) => -(x as i64) } } 157 => 4321, 241 => ENOSYS, 277 => -22, 434..=450 => ENOSYS,
        _ => { vm.log(5, "native", &format!("syscall {nr} is not implemented")); ENOSYS }
    };
    Ok(r as u64)
}
fn rlimit(k: u64, p: u64) { let v = match k { 3 => STACK, 7 => 32768, _ => u64::MAX }; w64(p, v); w64(p + 8, v); }
fn net_of(vm: &Vm, fd: i32) -> Option<i32> { vm.ext.files.get(fd).ok().and_then(|f| if let FKind::Net(h) = f.borrow().kind { Some(h) } else { None }) }
/// struct sockaddr_in or sockaddr_in6
fn get_addr(p: u64, n: u64) -> Option<(Vec<u8>, u16)> {
    if p == 0 || n < 16 { return None; }
    let port = u16::from_be_bytes([sl(p + 2, 1)[0], sl(p + 3, 1)[0]]);
    match unsafe { *(p as usize as *const u16) } { 2 => Some((sl(p + 4, 4).to_vec(), port)), 10 => Some((sl(p + 8, 16).to_vec(), port)), _ => None }
}
fn put_addr(p: u64, len: u64, a: &(Vec<u8>, u16)) {
    if p == 0 { return; }
    let mut b = [0u8; 28];
    let (kind, at, all) = if a.0.len() == 16 { (10, 8, 28) } else { (2, 4, 16) };
    b[0] = kind;
    b[2..4].copy_from_slice(&a.1.to_be_bytes());
    b[at..at + a.0.len()].copy_from_slice(&a.0);
    let n = if len == 0 { all } else { unsafe { *(len as usize as *const u32) }.min(all) };
    sl(p, n as u64).copy_from_slice(&b[..n as usize]);
    if len != 0 { w32(len, all); }
}
/// Options of sockets that promise something which never comes here: large datagrams that the kernel cuts up or puts together
/// (level 17), word about when a packet has left or its memory is free again. An older kernel does not know them either.
/// What kind of socket this is (SO_TYPE, SO_PROTOCOL). Android asks for that, too: only with datagrams may an app connect on its main thread, because nobody waits for them.
pub fn about(vm: &mut Vm, fd: i32, name: i32) -> Option<u32> {
    let udp = net_of(vm, fd).map(|h| vm.host.net_udp(h));
    match name { 3 => Some(if udp == Some(true) { 2 } else { 1 }), 38 => Some(udp.map_or(0, |u| if u { 17 } else { 6 })), _ => None }
}
fn opt(level: u64, name: u64) -> bool { level != 17 && !(level == 1 && matches!(name, 37 | 60 | 61)) }
/// struct msghdr { name, namelen, iov, iovlen, control, controllen, flags }. A datagram is one piece, in however many parts it comes.
fn send_msg(vm: &mut Vm, c: &mut Ctx, fd: i32, m: u64) -> NRes {
    let (iov, n) = (r64(m + 16), r64(m + 24));
    // open files for the other side of a local connection (SCM_RIGHTS)
    let (mut at, end) = (r64(m + 32), r64(m + 32).saturating_add(if r64(m + 32) == 0 { 0 } else { r64(m + 40) }));
    let mut fds = vec![];
    while at + 16 <= end { let l = r64(at); if l < 16 || at + l > end { break; } if (r32(at + 8), r32(at + 12)) == (1, 1) { for k in 0..(l - 16) / 4 { match vm.ext.files.get(r32(at + 16 + k * 4) as i32) { Ok(f) => fds.push(f), Err(x) => return Ok(-(x as i64) as u64) } } } at += (l + 7) & !7; }
    if !fds.is_empty() && vm.ext.files.get(fd).is_ok_and(|f| matches!(f.borrow().kind, FKind::Chan(..))) {
        let b: Vec<u8> = (0..n).flat_map(|i| sl(r64(iov + i * 16), r64(iov + i * 16 + 8)).iter().copied()).collect();
        let r = vm.ext.files.send(fd, &b, fds);
        if r == Err(11) && vm.ext.files.get(fd).is_ok_and(|f| f.borrow().patient()) { return block_fd(vm, c, u64::MAX, &[fd]); }
        crate::natives::io::wake_io(vm);
        return Ok(e(r.map(|n| n as u64)) as u64);
    }
    let h = match net_of(vm, fd) { Some(h) if vm.host.net_udp(h) => h, _ => return syscall(vm, c, 66, [fd as u64, iov, n, 0, 0, 0]) };
    let to = get_addr(r64(m), r32(m + 8) as u64);
    let to = to.as_ref().map(|(ip, p)| (&ip[..], *p));
    let r = if n == 1 { vm.host.net_send(h, sl(r64(iov), r64(iov + 8)), to) } else { let b: Vec<u8> = (0..n).flat_map(|i| sl(r64(iov + i * 16), r64(iov + i * 16 + 8)).iter().copied()).collect(); vm.host.net_send(h, &b, to) };
    Ok(match r { Ok(n) => n as u64, Err(x) => -(x as i64) as u64 })
}
fn recv_msg(vm: &mut Vm, c: &mut Ctx, fd: i32, m: u64, flags: u64) -> NRes {
    let (iov, n) = (r64(m + 16), r64(m + 24));
    let room = if r64(m + 32) == 0 { 0 } else { r64(m + 40) };
    if !vm.ext.files.gifts.is_empty() && vm.ext.files.get(fd).is_ok_and(|f| matches!(f.borrow().kind, FKind::Chan(Some(_), _))) {
        let mut b = vec![0u8; (0..n).map(|i| r64(iov + i * 16 + 8)).sum::<u64>().min(1 << 20) as usize];
        // (who has to wait does so below)
        if let Ok(Some((k, l))) = vm.ext.files.recv(fd, &mut b) {
            let mut b = &b[..k];
            for i in 0..n { let (x, y) = b.split_at(b.len().min(r64(iov + i * 16 + 8) as usize)); sl(r64(iov + i * 16), x.len() as u64).copy_from_slice(x); b = y; }
            let fits = l.len().min(room.saturating_sub(16) as usize / 4);
            // 8: there were more than there is room for
            w32(m + 48, if fits < l.len() { 8 } else { 0 });
            let size = if fits > 0 { 16 + fits as u64 * 4 } else { 0 };
            w64(m + 40, ((size + 7) & !7).min(room));
            if fits > 0 { let p = r64(m + 32); w64(p, size); w32(p + 8, 1); w32(p + 12, 1); let mut l = l.into_iter(); for i in 0..fits as u64 { if let Some(f) = l.next() { w32(p + 16 + i * 4, vm.ext.files.add_fd(f) as u32); } } for f in l { vm.ext.files.end(f, true); } } else { for f in l { vm.ext.files.end(f, true); } }
            crate::natives::io::wake_io(vm);
            return Ok(k as u64);
        }
    }
    w64(m + 40, 0);
    w32(m + 48, 0);
    let h = match net_of(vm, fd) { Some(h) if n > 0 => h, _ => return syscall(vm, c, 65, [fd as u64, iov, n, 0, 0, 0]) };
    let from = (r64(m), if r64(m) == 0 { 0 } else { m + 8 });
    if n == 1 || !vm.host.net_udp(h) { return recv(vm, c, fd, r64(iov), r64(iov + 8), from, flags); }
    let mut b = vec![0u8; (0..n).map(|i| r64(iov + i * 16 + 8)).sum::<u64>().min(65536) as usize];
    let r = recv(vm, c, fd, b.as_mut_ptr() as u64, b.len() as u64, from, flags)?;
    let mut b = &b[..(r as i64).max(0) as usize];
    for i in 0..n { let (x, y) = b.split_at(b.len().min(r64(iov + i * 16 + 8) as usize)); sl(r64(iov + i * 16), x.len() as u64).copy_from_slice(x); b = y; }
    Ok(r)
}
fn recv(vm: &mut Vm, c: &mut Ctx, fd: i32, p: u64, n: u64, from: (u64, u64), flags: u64) -> NRes {
    // there is never anything in the queue of errors
    if flags & 0x2000 != 0 { return Ok(-11i64 as u64); }
    let f = match vm.ext.files.get(fd) { Ok(f) => f, Err(x) => return Ok(-(x as i64) as u64) };
    let (h, nb) = { let f = f.borrow(); (if let FKind::Net(h) = f.kind { h } else { return drop(f).then_read(vm, c, fd, p, n); }, f.flags & O_NONBLOCK != 0) };
    let nb = nb || flags & 0x40 != 0;
    if flags & 2 == 0 { f.borrow_mut().pos += 1; }
    match vm.host.net_recv(h, sl(p, n), flags & 2 != 0) { Ok((k, a)) => { if let Some(a) = a { put_addr(from.0, from.1, &a); } Ok(k as u64) } Err(11) if !nb => block_read(vm, c, fd), Err(x) => Ok(-(x as i64) as u64) }
}
trait ThenRead { fn then_read(self, vm: &mut Vm, c: &mut Ctx, fd: i32, p: u64, n: u64) -> NRes; }
impl ThenRead for () { fn then_read(self, vm: &mut Vm, c: &mut Ctx, fd: i32, p: u64, n: u64) -> NRes { match vm.ext.files.read(fd, sl(p, n), None, &mut |_| {}) { Ok(Some(k)) => Ok(k as u64), Ok(None) => { if vm.ext.files.get(fd).map_or(true, |f| f.borrow().flags & O_NONBLOCK != 0) { Ok(-11i64 as u64) } else { block_read(vm, c, fd) } } Err(x) => Ok(-(x as i64) as u64) } } }
/// The name in a struct sockaddr_un; one that starts with 0 has no file.
fn un(vm: &mut Vm, p: u64, n: u64) -> Option<Vec<u8>> {
    if p == 0 || n < 3 || unsafe { *(p as usize as *const u16) } != 1 { return None; }
    let b = sl(p + 2, n - 2);
    if b[0] == 0 { return Some(b.to_vec()); }
    let b = &b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())];
    Some(if b[0] == b'/' { b.to_vec() } else { [vm.proc().cwd.as_bytes(), b"/", b].concat() })
}
fn connect(vm: &mut Vm, c: &mut Ctx, fd: i32, p: u64, _n: u64) -> NRes {
    if let Some(n) = un(vm, p, _n) { let r = vm.ext.files.unix_connect(fd, &n); crate::natives::io::wake_io(vm); return Ok(match r { Ok(()) => 0, Err(x) => -(x as i64) } as u64); }
    let f = match vm.ext.files.get(fd) { Ok(f) => f, Err(x) => return Ok(-(x as i64) as u64) };
    let (h, nb) = { let f = f.borrow(); (match f.kind { FKind::Net(h) => h, FKind::Chan(..) if f.path.starts_with("tcp ") => return Ok(-106i64 as u64), _ => return Ok(-111i64 as u64) }, f.flags & O_NONBLOCK != 0) };
    let (ip, port) = match get_addr(p, _n) { Some(a) => a, None => return Ok(-111i64 as u64) };
    vm.ext.files.trail.add(format!("connect {ip:?} port {port}"));
    if inside(vm, fd, &ip, port) { return Ok(0); }
    match vm.host.net_connect(h, &ip, port) { Ok(()) => Ok(0), Err(115) | Err(114) | Err(11) if !nb => block_fd(vm, c, u64::MAX, &[fd]), Err(106) => Ok(0), Err(x) => Ok(-(x as i64) as u64) }
}
/// Name -> bytes for the files that the native side needs under /system.
pub fn stub_files(vm: &mut Vm, libs: Vec<(String, Vec<u8>)>) { for (n, b) in libs { vm.ext.files.synth.insert(n, std::rc::Rc::new(b)); } }
pub fn exe(ready: &[u8]) -> Vec<u8> { elfw::build(None, &["libc.so", "libdl.so", "libm.so", "liblog.so", "libstdc++.so"], &[], ready, &[], Some("/system/bin/linker64")) }
