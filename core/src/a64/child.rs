//! fork, execve and wait. There is one process, so a child cannot live beside its parent. But nearly every child does the same: it closes and copies a few descriptors and
//! becomes another program. So the thread that forks does what the child does, with descriptors of its own, until there is a program or an end; then its registers and its
//! stack are what they were, and it goes on as the parent. The program is a job like any other that an app starts (adb/exec.rs). A child that wants more than that is
//! taken back, and fork has failed: that is what it always did before a program came of it. A program that has a process of its own may do more, see `split`.
use super::cpu::Stop;
use super::proc::*;
use crate::adb::exec;
use crate::vfs::Fd;
use crate::vm::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};

const EAGAIN: u64 = -11i64 as u64;
/// ns that a child may have, and all others wait
const LONG: u64 = 1_000_000_000;
/// So much of the stack above the child is put back
const STACK: u64 = 256 << 10;
/// Where bionic keeps the numbers of a thread: the child writes its own there
const SELF: u64 = 64;

/// What a child may do on the way to its program. None of these waits for somebody.
fn harmless(nr: u64) -> bool {
    matches!(nr, 17 | 23..=25 | 29 | 33..=38 | 43..=46 | 48..=50 | 52..=56 | 57 | 61..=64 | 66..=68 | 78..=80 | 88 | 98 | 99 | 113 | 132 | 134 | 135 | 140 | 141 | 144..=149 | 154..=156 | 159 | 160 | 163..=166 | 173 | 174..=177 | 214..=216 | 222 | 226 | 233 | 261 | 276 | 278 | 293 | 436)
}
fn copy(p: u64, n: u64) -> Vec<u8> { let mut v = vec![0u8; n as usize]; if super::trap::catch(|| unsafe { std::ptr::copy_nonoverlapping(p as usize as *const u8, v.as_mut_ptr(), n as usize) }).is_none() { v.clear(); } v }
fn back(p: u64, v: &[u8]) { unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), p as usize as *mut u8, v.len()); } }
/// The variables of the library that this address is in: where they are, and what is in them
fn variables(vm: &mut Vm, pc: u64) -> Vec<(u64, Vec<u8>)> {
    let l = &vm.proc().maps;
    let Some(name) = l.iter().find(|m| m.0 <= pc && pc < m.1).map(|m| m.2.clone()) else { return vec![] };
    // (what lies in an archive has its name and another offset)
    let Some(base) = l.iter().filter(|m| m.2 == name && m.0 <= pc && copy(m.0, 4) == b"\x7fELF").map(|m| m.0).max() else { return vec![] };
    let head = copy(base, 4096);
    let g = |o: usize, n: usize| head.get(o..o + n).map_or(0, |b| b.iter().rev().fold(0u64, |v, c| v << 8 | *c as u64));
    let base = if g(16, 2) == 2 { 0 } else { base };
    let mut v = vec![];
    for i in 0..g(56, 2) as usize {
        let p = g(32, 8) as usize + i * 56;
        // (what is only read once the library is there is none of them, and most of it is large)
        if g(p, 4) == 1 && g(p + 4, 4) & 2 != 0 { let (at, n) = (base + g(p + 16, 8), g(p + 40, 8)); if n < 32 << 20 { let b = copy(at, n); if !b.is_empty() { v.push((at, b)); } } }
    }
    v
}
/// A list of texts that ends with 0
pub(super) fn texts(mut p: u64) -> Vec<String> { let mut v = vec![]; if p == 0 { return v; } loop { let s = r64(p); if s == 0 { return v; } v.push(unsafe { cstr(s) }); p += 8; } }

/// What another program finds open: everything that was not marked to end then. An app passes on no more than the first three: which of its files Java has opened, and marks all of them, nobody has written down
fn open(vm: &mut Vm) -> exec::Has {
    let (ends, app) = (vm.proc().ends.clone(), vm.proc().exe.is_empty());
    let more = (3..if app { 3 } else { vm.ext.files.fds.len() as i32 }).filter(|i| !ends.contains(i)).filter_map(|i| Some((i, vm.ext.files.get(i).ok()?))).collect();
    let held = vm.ctx().map_or(0, |c| c.sigmask);
    exec::Has { f: [0, 1, 2].map(|i| vm.ext.files.get(i).ok()), more, deaf: super::signal::deaf(vm), held }
}

pub enum End { Program(Vec<String>, Vec<String>, String, exec::Has), Over(i32) }
pub fn fork(vm: &mut Vm, c: &mut Ctx, a: &[u64; 6]) -> NRes {
    // a program without a linker has a libc of its own, which keeps them elsewhere: with its variables, or on the stack
    let bionic = vm.proc().linker.0 != 0;
    let (mut own, mut numbers) = (0, vec![]);
    if bionic {
        let at = copy(c.cpu.tpidr.wrapping_add(8), 8);
        if at.is_empty() { return Ok(EAGAIN); }
        own = u64::from_ne_bytes(at.try_into().unwrap());
        numbers = copy(own, SELF);
        if numbers.is_empty() { return Ok(EAGAIN); }
    }
    // up to where the stack of this thread ends
    let (lo, hi) = if c.tid == vm.main_tid { vm.proc().stack } else if bionic { let (b, n) = (r64(own + 32), r64(own + 40)); (b, b.wrapping_add(n)) } else { (0, 0) };
    let sp = c.cpu.sp;
    let stack = copy(sp, if sp >= lo && sp < hi { (hi - sp).min(STACK) } else { 4096 });
    if stack.is_empty() { return Ok(EAGAIN); }
    // What the child writes into its variables is not for the parent: Rust gives each child an environment that way. While others compute on other processors
    // only those of libc are safe to be put back, so they stand still if they can
    let still = crate::hands::still();
    // (a child of vfork has the memory of its parent, and what it does there stays: what it took from the heap and left there must fit what the C library knows of the heap)
    let apart = a[0] & 0x100 == 0;
    let mut vars = if apart { variables(vm, c.cpu.pc) } else { vec![] };
    let mut fp = c.cpu.x[29];
    for _ in 0..if still && apart { 4 } else { 0 } {
        if fp < sp || fp + 16 > sp + stack.len() as u64 { break; }
        let l = variables(vm, r64(fp + 8));
        // (fork calls clone, so the first ones are libc as well)
        if l.first().is_some_and(|x| vars.first().is_none_or(|y| x.0 != y.0)) { vars.extend(l); break; }
        fp = r64(fp);
    }
    let (cpu, mask, late, alt) = (c.cpu.clone(), c.sigmask, c.sigpend, c.altstack);
    let (cwd, sigs, ends, fds) = (vm.proc().cwd.clone(), vm.proc().sigs.clone(), vm.proc().ends.clone(), vm.ext.files.fds.clone());
    let pid = exec::number(vm);
    let word = if a[0] & 0x100_0000 != 0 && a[4] != 0 { let w = r32(a[4]); w32(a[4], pid); Some(w) } else { None };
    if a[1] != 0 { c.cpu.sp = a[1]; }
    c.cpu.w(0, 0);
    let mut over = None;
    let end = child(vm, c, pid, &mut over).or(over.map(End::Over));
    // whatever it had open and nobody else has ends with it
    for f in std::mem::replace(&mut vm.ext.files.fds, fds).into_iter().flatten() { vm.ext.files.end(f, false); }
    vm.ext.files.stirred = true;
    (vm.proc().cwd, vm.proc().sigs, vm.proc().ends) = (cwd, sigs, ends);
    (c.cpu, c.sigmask, c.sigpend, c.altstack, c.pend) = (cpu, mask, late, alt, Pend::None);
    if let Some(w) = word { w32(a[4], w); }
    for (at, was) in vars { let now = copy(at, was.len() as u64); for (i, (a, b)) in was.chunks(8).zip(now.chunks(8)).enumerate() { if a != b { back(at + i as u64 * 8, a); } } }
    if apart { back(own, &numbers); back(sp, &stack); }
    let r = match end { None => return Ok(EAGAIN), Some(End::Program(argv, env, dir, f)) => { let me = vm.proc().who; exec::launch(vm, Who { pid, of: me.pid, ..me }, argv, env, dir, f) } Some(End::Over(k)) => { let of = me(vm); exec::over(vm, pid, of, k); Ok(()) } };
    if a[0] & 0x10_0000 != 0 && a[2] != 0 { w32(a[2], pid); }
    Ok(r.map_or(EAGAIN, |_| pid as u64))
}
/// Goes on until there is a program, or the child ends. None: it does something that only a process of its own could do.
/// `over`: it has called exit with this.
fn child(vm: &mut Vm, c: &mut Ctx, pid: u32, over: &mut Option<i32>) -> Option<End> {
    let t0 = vm.host.now();
    let [exit, flush] = ["exit", "fflush"].map(|n| vm.proc().fns.get(n).copied());
    loop {
        // exit would do what the app has left for its own end, to things that the app still needs. Only what was printed comes out
        if over.is_none() && exit == Some(c.cpu.pc) {
            *over = Some(c.cpu.x[0] as i32 & 255);
            (c.cpu.x[0], c.cpu.x[30], c.cpu.pc) = (0, vm.proc().ret, flush?);
        }
        c.pend = Pend::None;
        // (one block after the other, to see that)
        let (s, _) = c.cpu.walk(100_000);
        if vm.host.now() - t0 > LONG { return None; }
        match s {
            Stop::Budget => {}
            Stop::Svc => {
                let a = [c.cpu.x[0], c.cpu.x[1], c.cpu.x[2], c.cpu.x[3], c.cpu.x[4], c.cpu.x[5]];
                let v = match c.cpu.x[8] {
                    93 | 94 => return Some(End::Over(a[0] as i32 & 255)),
                    96 | 172 | 178 | 157 => pid as u64,
                    // it ends itself, as abort does
                    nr @ (129..=131 | 240) if a[0] as u32 == pid => { let k = a[if nr < 131 { 1 } else { 2 }] as i32; if matches!(k, 6 | 9 | 15) { return Some(End::Over(-k)); } return None; }
                    // the names of threads and the like belong to the parent, and so do its timers
                    103 | 167 => 0,
                    221 => {
                        let (path, mut argv, env, dir) = super::trap::catch(|| (unsafe { cstr(a[0]) }, texts(a[1]), texts(a[2]), vm.proc().cwd.clone()))?;
                        match exec::able(vm, &path, &dir) {
                            Err(e) => { vm.log(3, "exec", &format!("{path}: error {e}")); -(e as i64) as u64 }
                            Ok(()) => { let path = if path.contains('/') { path } else { format!("./{path}") }; if argv.is_empty() { argv.push(path); } else { argv[0] = path; } return Some(End::Program(argv, env, dir, open(vm))); }
                        }
                    }
                    nr if harmless(nr) => { let v = kernel(vm, c, nr, a).ok()?; note(vm.proc(), nr, &a, v); v }
                    nr => { vm.log(4, "native", &format!("a child without a program wants system call {nr}: there is no process for it")); return None; }
                };
                c.cpu.w(0, v);
            }
            Stop::Hle(0) => return None,
            Stop::Hle(n) => {
                let f = super::hle::get(n);
                let v = super::trap::catch(|| f(vm, c))?.ok()?;
                c.cpu.w(0, v);
                c.cpu.pc = c.cpu.x[30];
                if c.tail != 0 { c.cpu.x[30] = c.tail; c.tail = 0; }
            }
            s => { let r = report(vm, c, &s); vm.log(5, "native", &format!("a child fell before it had a program: {r}")); return Some(End::Over(-11)); }
        }
    }
}

// ---- a program with a process of its own ----
// Nobody else is there, so what fork makes of it are several tasks that take turns at the same addresses: one of them is here, and what the others have in their memory
// lies aside. Whoever waits, or computes for long, gives its place to one that can go on. A child that becomes another program gets a process of its own and leaves its
// place, so most of them are short: a shell makes one for each program that it starts and for each pair of brackets. A child may have threads of its own: they stand
// still while it is not here.

/// What a program has mapped: up to where, its rights, and what kind it is
pub type Areas = BTreeMap<u64, (u64, i32, u8)>;
/// Others see what is written there; behind it is a file
const SHARED: u8 = 1;
const FILE: u8 = 2;
const PAGE: u64 = 4096;
/// The number of the program itself, before it had children
static FIRST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(4321);
pub fn first() -> u32 { FIRST.load(std::sync::atomic::Ordering::Relaxed) }
/// A program begins, in a process of its own: it has the number that whoever has started it knows
pub fn begin(vm: &mut Vm, pid: u32, of: u32) { FIRST.store(pid, std::sync::atomic::Ordering::Relaxed); let p = vm.proc(); (p.who, p.from) = (Who::default(), of); }
/// So long somebody may compute while others could go on, in ns
const TURN: u64 = 50_000_000;
/// It can go on at once
const NOW: u64 = u64::MAX;

#[derive(Clone, Copy)]
pub struct Who { pub pid: u32, /* whose child, and in which group */ pub of: u32, pub group: u32, /* the program that it has become: it waits for its end */ pub turned: u32, /* since when it is here */ since: u64 }
impl Default for Who { fn default() -> Who { Who { pid: first(), of: 1, group: first(), turned: 0, since: 0 } } }
/// One that is not here
pub struct Task {
    who: Who, cpu: super::cpu::Cpu, pend: Pend, held: Vec<(u64, Pend)>, mask: u64, old: Option<u64>, late: u64, alt: (u64, u64), /* what for and until when it waits */ wait: (Wait, u64),
    /// Its other threads: number, state, and the same of each
    more: Vec<(u32, Box<Ctx>, (Wait, u64))>,
    /// When it goes on by itself, how much had happened when it began to wait (or NOW), and whether what happens to files is no news for it
    wake: u64, seen: u64, waits: bool,
    cwd: String, sigs: HashMap<u32, [u64; 4]>, fds: Vec<Option<Fd>>, ends: BTreeSet<i32>, areas: Areas,
    /// Its memory: from where to where, with which rights, and the pages that have something in them
    live: Vec<(u64, u64, i32)>, at: Vec<u64>, was: Vec<u8>,
}
fn up(n: u64) -> u64 { n.saturating_add(PAGE - 1) & !(PAGE - 1) }
/// What the list has between `a` and `b`, the last one first
fn parts(l: &Areas, a: u64, b: u64) -> Vec<(u64, u64, i32, u8)> { l.range(..b).rev().take_while(|x| x.1.0 > a).map(|(f, x)| ((*f).max(a), x.0.min(b), x.1, x.2)).collect() }
/// Takes that out of it
fn cut(l: &mut Areas, a: u64, b: u64) -> Vec<(u64, u64, i32, u8)> {
    let v = parts(l, a, b);
    let whole: Vec<u64> = l.range(..b).rev().take_while(|x| x.1.0 > a).map(|x| *x.0).collect();
    for f in whole { let (t, p, k) = l.remove(&f).unwrap(); if f < a { l.insert(f, (a, p, k)); } if t > b { l.insert(b, (t, p, k)); } }
    v
}
/// What the list does not have of these
fn rest(l: &Areas, v: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    let mut r = vec![];
    for (mut a, b) in v { for (f, t, ..) in parts(l, a, b).into_iter().rev() { if f > a { r.push((a, f)); } a = t; } if a < b { r.push((a, b)); } }
    r
}
fn empty(p: u64) -> bool { unsafe { &*(p as usize as *const [u64; PAGE as usize / 8]) }.iter().fold(0, |a, x| a | x) == 0 }
/// Somebody has mapped this
pub fn mapped(vm: &mut Vm, a: u64, n: u64, prot: i32, shared: bool, file: bool) {
    let p = vm.proc();
    if p.exe.is_empty() { return; }
    cut(&mut p.areas, a, a + up(n));
    p.areas.insert(a, (a + up(n), prot, if shared { SHARED } else { 0 } | if file { FILE } else { 0 }));
}
/// munmap. What another one still has there stays
pub fn unmap(vm: &mut Vm, a: u64, n: u64) {
    let p = vm.proc();
    super::proc::cut(&mut p.maps, a, n);
    let mut v = vec![(a, a + up(n))];
    if !p.exe.is_empty() { cut(&mut p.areas, a, a + up(n)); for q in &p.aside { v = rest(&q.areas, v); } }
    for (f, t) in v { vm.ext.files.fs.munmap(f, (t - f) as usize); }
}
pub fn protect(vm: &mut Vm, a: u64, n: u64, prot: i32) -> Result<(), i32> {
    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    {
        if prot & !7 != 0 || a & 4095 != 0 { return Err(22); }
        if n == 0 { return Ok(()); }
        vm.ext.files.fs.pages()?.protect(a, n as usize, prot as u8)?;
    }
    #[cfg(not(all(target_os = "macos", target_arch = "aarch64")))]
    vm.ext.files.fs.mprotect(a, n as usize, prot);
    let p = vm.proc();
    if !p.exe.is_empty() { for (f, t, _, k) in cut(&mut p.areas, a, a + up(n)) { p.areas.insert(f, (t, prot, k)); } }
    Ok(())
}
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub fn remap(vm: &mut Vm, a: u64, old: u64, n: u64, flags: i32, to: u64) -> Result<u64, i32> {
    let p = vm.proc();
    if !p.aside.is_empty() { return Err(95); }
    let dest = vm.ext.files.fs.pages()?.remap(a, old as usize, n as usize, flags, to)?;
    if !p.exe.is_empty() {
        let entries = cut(&mut p.areas, a, a + up(old));
        cut(&mut p.areas, dest, dest + up(n));
        if let Some(&(_, _, prot, k)) = entries.first() { p.areas.insert(dest, (dest + up(n), prot, k)); }
    }
    Ok(dest)
}
/// Which descriptors end when it becomes another program. `v`: what the system call has answered
pub fn note(p: &mut Proc, nr: u64, a: &[u64; 6], v: u64) {
    if v as i64 >= 0 && matches!(nr, 19 | 20 | 23..=25 | 56 | 57 | 59 | 85 | 198 | 199 | 242 | 279) {
        let on = |f: u64| f & 0o2000000 != 0;
        let mut set = |n: u64, e: bool| if e { p.ends.insert(n as i32); } else { p.ends.remove(&(n as i32)); };
        match nr {
            19 | 85 | 198 => set(v, on(a[1])), 20 => set(v, on(a[0])), 23 => set(v, false), 24 | 56 => set(v, on(a[2])), 242 => set(v, on(a[3])), 279 => set(v, a[1] & 1 != 0), 57 => set(a[0], false),
            59 => for k in [0, 4] { set(r32(a[0] + k) as u64, on(a[1])); },
            199 => for k in [0, 4] { set(r32(a[3] + k) as u64, on(a[1])); },
            _ => match a[1] { 0 => set(v, false), 1030 => set(v, true), 2 => set(a[0], a[2] & 1 != 0), _ => {} },
        }
    }
}
/// Is this a program that can have children here?
pub fn lone(vm: &mut Vm) -> bool { let p = vm.proc(); !p.exe.is_empty() && p.ctx.len() == 1 }
/// The number of whoever is here
pub fn me(vm: &mut Vm) -> u32 { vm.proc().who.pid }
/// The group of somebody, 0: of whoever is here
pub fn group(vm: &mut Vm, pid: u32) -> u32 {
    let p = vm.proc();
    if pid == 0 || pid == p.who.pid { p.who.group } else if let Some(q) = p.aside.iter().find(|q| q.who.pid == pid) { q.who.group } else { exec::group(vm, pid, 0).unwrap_or(p.who.group) }
}
/// setpgid
pub fn regroup(vm: &mut Vm, pid: u32, group: u32) {
    let p = vm.proc();
    let pid = if pid == 0 { p.who.pid } else { pid };
    let group = if group == 0 { pid } else { group };
    if pid == p.who.pid { p.who.group = group; } else if let Some(q) = p.aside.iter_mut().find(|q| q.who.pid == pid) { q.who.group = group; } else { exec::group(vm, pid, group); }
}
/// A signal for one that is not here. False: there is none with this number
pub fn tell(vm: &mut Vm, pid: u32, sig: u32) -> bool { vm.proc().aside.iter_mut().find(|q| q.who.pid == pid).map(|q| q.hears(sig)).is_some() }
impl Task {
    /// (the first of its threads that lets it through)
    fn hears(&mut self, sig: u32) {
        let bit = 1 << (sig - 1);
        match self.more.iter_mut().find(|x| self.mask & bit != 0 && x.1.sigmask & bit == 0) { Some(x) => x.1.sigpend |= bit, None => self.late |= bit }
        self.seen = NOW;
    }
}
/// One from outside for the program itself, whoever is here and whatever it has become
pub fn heard(vm: &mut Vm, sig: u32) {
    let me = vm.proc().who;
    match std::iter::once(me).chain(vm.proc().aside.iter().map(|q| q.who)).find(|w| w.pid == first()) {
        Some(w) if w.turned != 0 => { exec::kill(vm, w.turned as i32, sig as i32); }
        Some(_) if me.pid == first() => { let t = super::signal::any(vm, vm.main_tid, sig); super::signal::send(vm, 0, t, sig); }
        _ => { tell(vm, first(), sig); }
    }
}
/// A signal from the terminal for those in front
pub fn strike(vm: &mut Vm, t: &crate::pty::Pty, sig: u8) {
    let p = vm.proc();
    for q in &mut p.aside { if q.who.turned == 0 && exec::front(t, q.who.group) { q.hears(sig as u32); } }
    if p.who.turned == 0 && exec::front(t, p.who.group) { let t = vm.main_tid; super::signal::send(vm, 0, t, sig as u32); }
}
/// kill(2) for others: children here, and programs that somebody has started. None: whoever is here is meant, too
pub fn kill(vm: &mut Vm, who: i32, sig: i32) -> Option<i64> {
    let (me, app) = (vm.proc().who, vm.proc().exe.is_empty());
    let hit = |h: &Who| match who { 0 => h.group == me.group, -1 => true, 1.. => h.pid == who as u32, _ => h.group == who.unsigned_abs() };
    let v: Vec<u32> = vm.proc().aside.iter().filter(|q| hit(&q.who)).map(|q| q.who.pid).collect();
    if (1..65).contains(&sig) { for p in &v { tell(vm, *p, sig as u32); } }
    let r = exec::kill(vm, who, sig);
    // (the number of a thread stands for its process, too)
    let own = app && who > 0 && vm.threads.get(who as usize).and_then(|t| t.as_ref()).is_some_and(|t| t.realm == vm.realm());
    if hit(&me) && who != -1 || own { None } else if v.is_empty() { r.or(Some(-3)) } else { Some(0) }
}

/// Is what it waits for something else than a file?
fn deaf(c: &Ctx) -> bool { matches!(c.pend, Pend::Futex(_)) || c.pend != Pend::None && matches!(c.cpu.x[8], 95 | 221 | 260) }
/// Everything that belongs to whoever is here, to put it aside
fn keep(vm: &mut Vm, c: &Ctx) -> Option<Box<Task>> {
    let (sp, stack) = (c.cpu.sp, vm.proc().stack);
    let own = sp >= stack.0 && sp < stack.1;
    // what lies below its end on the stack nobody needs
    let live: Vec<(u64, u64, i32)> = vm.proc().areas.iter().filter(|(_, x)| x.2 & SHARED == 0 && (x.1 & 2 != 0 || x.1 != 0 && x.2 & FILE == 0)).map(|(f, x)| (if own && (*f..x.0).contains(&sp) { sp & !(PAGE - 1) } else { *f }, x.0, x.1)).collect();
    let (mut at, mut was) = (vec![], vec![]);
    super::trap::catch(|| for (f, t, _) in &live { for p in (*f..*t).step_by(PAGE as usize) { if !empty(p) { at.push(p); was.extend_from_slice(sl(p, PAGE)); } } })?;
    let (main, p) = (vm.main_tid, vm.proc());
    let ids: Vec<u32> = p.ctx.keys().copied().filter(|i| *i != main).collect();
    let mut still = |i: u32| { let t = vm.thread(i); (t.wait, t.wake_at) };
    let wait = still(main);
    let more: Vec<_> = ids.into_iter().filter_map(|i| Some((i, p.ctx.remove(&i)?, still(i)))).collect();
    for (i, ..) in &more { let t = vm.thread(*i); (t.held, t.wait, t.wake_at) = (true, Wait::Never, u64::MAX); }
    let (seen, fds) = (vm.ext.files.news, vm.ext.files.fds.clone());
    let (wake, waits) = (more.iter().fold(wait.1, |w, x| w.min(x.2.1)), deaf(c) && more.iter().all(|x| deaf(&x.1)));
    Some(Box::new(Task { who: p.who, cpu: c.cpu.clone(), pend: c.pend, held: c.held.clone(), mask: c.sigmask, old: c.oldmask, late: c.sigpend, alt: c.altstack, wait, more, wake, seen, waits, cwd: p.cwd.clone(), sigs: p.sigs.clone(), fds, ends: p.ends.clone(), areas: p.areas.clone(), live, at, was }))
}
/// This one is here again. What the one before had mapped
fn resume(vm: &mut Vm, c: &mut Ctx, q: Task) -> Areas {
    vm.ext.files.fds = q.fds;
    let p = vm.proc();
    let before = std::mem::replace(&mut p.areas, q.areas);
    for (&a, &(b, prot, kind)) in &p.areas {
        for (f, t, was, k) in parts(&before, a, b) {
            // somebody has put a file there, or what others see: that makes room, and what was in it comes back below
            if k != 0 && k != kind && kind & SHARED == 0 { super::jit::invalidate(f, t - f); let _ = vm.ext.files.fs.mmap(f, (t - f) as usize, prot, 0x4032, None, 0); } else if was != prot { vm.ext.files.fs.mprotect(f, (t - f) as usize, prot); }
        }
        // (what the one before had let go is still there, with some rights or other)
        for (f, t) in rest(&before, vec![(a, b)]) { vm.ext.files.fs.mprotect(f, (t - f) as usize, prot); }
    }
    let (mut k, mut new): (usize, Vec<(u64, u64)>) = (0, vec![]);
    for (f, t, prot) in q.live {
        let mut open = prot & 2 != 0;
        for at in (f..t).step_by(PAGE as usize) {
            let old = if q.at.get(k) == Some(&at) { k += 1; Some(&q.was[(k - 1) * PAGE as usize..k * PAGE as usize]) } else { None };
            if old.map_or_else(|| empty(at), |b| *sl(at, PAGE) == *b) { continue; }
            if !open { open = true; vm.ext.files.fs.mprotect(f, (t - f) as usize, 3); }
            match old { Some(b) => sl(at, PAGE).copy_from_slice(b), None => sl(at, PAGE).fill(0) }
            match new.last_mut() { Some(x) if x.1 == at => x.1 += PAGE, _ => new.push((at, at + PAGE)) }
        }
        if open && prot & 2 == 0 { vm.ext.files.fs.mprotect(f, (t - f) as usize, prot); }
    }
    for (f, t) in new { super::jit::invalidate(f, t - f); }
    (p.who, p.cwd, p.sigs, p.ends) = (Who { since: vm.host.now(), ..q.who }, q.cwd, q.sigs, q.ends);
    (c.cpu, c.pend, c.held, c.sigmask, c.oldmask, c.sigpend, c.altstack) = (q.cpu, q.pend, q.held, q.mask, q.old, q.late, q.alt);
    // whoever waits for a word in memory goes on with that, and everybody else asks once more for what he wants
    let mut wakes = |i: u32, c: &Ctx, was: (Wait, u64)| { let (t, hit) = (vm.thread(i), c.sigpend & !c.sigmask != 0); t.held = false; t.signaled |= hit; (t.wait, t.wake_at) = if c.pend == Pend::Futex(false) && !hit { was } else { (Wait::None, u64::MAX) }; };
    wakes(c.tid, c, q.wait);
    for (i, x, was) in q.more { wakes(i, &x, was); p.ctx.insert(i, x); }
    before
}
/// One of them wakes others that wait for a word which all of them see: how many of those that are not here
pub fn wake(vm: &mut Vm, addr: u64, n: u32) -> u32 {
    let p = vm.proc();
    let mut k = 0;
    if p.aside.is_empty() || !parts(&p.areas, addr, addr + 4).iter().any(|x| x.3 & SHARED != 0) { return 0; }
    for q in &mut p.aside {
        for (pend, wait) in std::iter::once((&mut q.pend, &mut q.wait)).chain(q.more.iter_mut().map(|x| (&mut x.1.pend, &mut x.2))) { if k < n && wait.0 == Wait::Futex(addr) { (*pend, *wait, q.seen) = (Pend::Futex(true), (Wait::None, u64::MAX), NOW); k += 1; } }
    }
    k
}
/// fork: the parent goes aside, its child goes on
pub fn split(vm: &mut Vm, c: &mut Ctx, a: &[u64; 6]) -> NRes {
    let pid = exec::number(vm);
    if a[0] & 0x10_0000 != 0 && a[2] != 0 { w32(a[2], pid); }
    let Some(mut q) = keep(vm, c) else { return Ok(EAGAIN) };
    q.cpu.w(0, pid as u64);
    (q.seen, q.wake) = (NOW, u64::MAX);
    let p = vm.proc();
    p.aside.push(q);
    p.who = Who { pid, of: p.who.pid, group: p.who.group, turned: 0, since: vm.host.now() };
    if a[1] != 0 { c.cpu.sp = a[1]; }
    if a[0] & 0x100_0000 != 0 && a[4] != 0 { w32(a[4], pid); }
    c.sigpend = 0;
    Ok(0)
}
/// Whoever is here waits, or has computed for long: another one goes on. False: none of them can
pub fn shift(vm: &mut Vm) -> bool {
    if vm.proc().aside.is_empty() { return false; }
    let (now, news, ids) = (vm.host.now(), vm.ext.files.news, vm.proc().ctx.keys().copied().collect::<Vec<_>>());
    let busy = ids.into_iter().any(|i| vm.thread(i).wait == Wait::None);
    if busy && now < vm.proc().who.since + TURN { return false; }
    let Some(i) = vm.proc().aside.iter().position(|q| q.seen == NOW || q.wake <= now || !q.waits && q.seen != news) else { return false };
    let Some(c) = vm.proc().ctx.get_mut(&vm.main_tid) else { return false };
    let Some(mut t) = keep(vm, c) else { return false };
    if busy { t.seen = NOW; }
    let p = vm.proc();
    let q = p.aside.remove(i);
    p.aside.push(t);
    resume(vm, c, *q);
    true
}
/// When the first of those who are not here goes on by itself, in ns from now
pub fn next(vm: &mut Vm) -> u64 { let now = vm.host.now(); vm.proc().aside.iter().map(|q| q.wake.saturating_sub(now)).min().unwrap_or(u64::MAX) }
/// Whoever is here is at its end, with this code or by this signal (less than 0), or it is a program with a process of its own now. False: nobody else is left
pub fn gone(vm: &mut Vm, c: &mut Ctx, code: Option<i32>) -> bool {
    for f in std::mem::take(&mut vm.ext.files.fds).into_iter().flatten() { vm.ext.files.end(f, false); }
    vm.ext.files.stirred = true;
    let me = vm.proc().who;
    exec::leave(vm, me.pid);
    vm.proc().timers.leave(me.pid, code.is_none());
    for q in &mut vm.proc().aside { if q.who.of == me.pid { q.who.of = 1; } }
    if let Some(k) = code { if me.pid == first() { (vm.proc().code, vm.proc().fell) = (Some(if k < 0 { 128 - k } else { k }), (-k).max(0)); } else if me.of != 1 { exec::over(vm, me.pid, me.of, k); } }
    let p = vm.proc();
    if p.aside.is_empty() { return false; }
    // (its parent has probably been waiting for this)
    let i = p.aside.iter().position(|q| q.who.pid == me.of).unwrap_or(0);
    let q = p.aside.remove(i);
    let before = resume(vm, c, *q);
    let mut v: Vec<(u64, u64)> = before.iter().map(|(f, x)| (*f, x.0)).collect();
    for l in std::iter::once(&p.areas).chain(p.aside.iter().map(|q| &q.areas)) { v = rest(l, v); }
    for (f, t) in v { super::jit::invalidate(f, t - f); vm.ext.files.fs.munmap(f, (t - f) as usize); }
    true
}
/// Does somebody else go on when whoever is here ends?
pub fn others(vm: &mut Vm) -> bool { !vm.proc().exe.is_empty() && (!vm.proc().aside.is_empty() || exec::working(vm)) }
/// Only its first thread is left, and the system call that this one makes that one makes again. False: this is another one, and at its end now
fn single(vm: &mut Vm, c: &mut Ctx) -> Result<bool, Trap> {
    let (main, me, now, p) = (vm.main_tid, vm.t().id, vm.host.now(), vm.proc());
    let mut away = false;
    // (whoever is on another processor at this moment is called home)
    for (i, x) in p.ctx.iter_mut() { if vm.thread(*i).on != 0 { (x.tied, away) = (true, true); } }
    if away { vm.t().wake_at = now + 100_000; return Err(Trap::Block(Wait::Sleep)); }
    for i in p.ctx.keys().copied().filter(|i| *i != main && *i != me).collect::<Vec<_>>() { if let Some(x) = p.ctx.remove(&i) { super::jni::env_back(vm, &x); } vm.free_thread(i); }
    if me == main { return Ok(true); }
    if let Some(m) = p.ctx.get_mut(&main) {
        (m.cpu, m.pend, m.held, m.sigmask, m.oldmask) = (c.cpu.clone(), Pend::None, vec![], c.sigmask, None);
        m.cpu.pc -= 4;
        let t = vm.thread(main);
        (t.wait, t.wake_at) = (Wait::None, u64::MAX);
    }
    (c.cpu.pc, c.cpu.x[0], c.sigmask) = (p.ret, 0, !0);
    Ok(false)
}
/// The same as the answer to a system call: another one goes on where it was. If nobody is left the process ends, but not before the programs that it has started
pub fn exit(vm: &mut Vm, c: &mut Ctx, code: Option<i32>) -> NRes {
    if !single(vm, c)? { return Ok(0); }
    if gone(vm, c, code) { c.cpu.pc += 4; return Err(Trap::Yield); }
    if !exec::working(vm) { return Err(Trap::Exit(vm.proc().code.unwrap_or(0))); }
    (c.sigmask, vm.proc().empty, vm.t().wake_at) = (!0, true, u64::MAX);
    Err(Trap::Block(Wait::Never))
}
/// Is there nobody left, and nothing that they have started? The code of the program itself
pub fn over(vm: &mut Vm) -> Option<i32> { if vm.proc().empty && !exec::working(vm) { Some(vm.proc().code.unwrap_or(0)) } else { None } }
/// execve. A child leaves its place. The program itself waits for the other one, which has everything that it had open, and ends as that does.
pub fn turn(vm: &mut Vm, c: &mut Ctx, a: &[u64; 6]) -> NRes {
    if vm.proc().who.turned == 0 {
        let Some((path, mut argv, env)) = super::trap::catch(|| (unsafe { cstr(a[0]) }, texts(a[1]), texts(a[2]))) else { return Ok(-14i64 as u64) };
        let dir = vm.proc().cwd.clone();
        if let Err(e) = exec::able(vm, &path, &dir) { vm.log(3, "exec", &format!("{path}: error {e}")); return Ok(-(e as i64) as u64); }
        if !single(vm, c)? { return Ok(0); }
        let path = if path.contains('/') { path } else { format!("./{path}") };
        if argv.is_empty() { argv.push(path); } else { argv[0] = path; }
        let f = open(vm);
        let me = vm.proc().who;
        let who = if me.pid == first() { Who { pid: exec::number(vm), of: first(), ..me } } else { me };
        if let Err(e) = exec::launch(vm, who, argv, env, dir, f) { return Ok(-(e as i64) as u64); }
        if me.pid != first() { return exit(vm, c, None); }
        let from = vm.proc().from;
        exec::stands(vm, who.pid, (me.pid, from));
        for f in std::mem::replace(&mut vm.ext.files.fds, vec![None, None, None]).into_iter().flatten() { vm.ext.files.end(f, false); }
        vm.ext.files.stirred = true;
        vm.proc().who.turned = who.pid;
        vm.proc().timers.leave(me.pid, true);
    }
    let pid = vm.proc().who.turned as i32;
    match ended(vm, c, pid, 0, false) { Ok((_, k)) => exit(vm, c, Some(k)), Err(Ok(_)) => exit(vm, c, Some(127)), Err(r) => r }
}

const ECHILD: u64 = -10i64 as u64;
const NOHANG: u64 = 1;
/// The child that somebody waits for: (its number, how it ended), 0 while none of them has, or an error
fn ended(vm: &mut Vm, c: &mut Ctx, who: i32, opts: u64, keep: bool) -> Result<(u32, i32), NRes> {
    let me = vm.proc().who;
    match exec::ended(vm, who, keep) {
        // (one that is not here still lives)
        None if !vm.proc().aside.iter().any(|q| q.who.of == me.pid && match who { -1 => true, 0 => q.who.group == me.group, 1.. => q.who.pid == who as u32, _ => q.who.group == who.unsigned_abs() }) => Err(Ok(ECHILD)),
        Some(Some(r)) => Ok(r),
        _ if opts & NOHANG != 0 => Ok((0, 0)),
        _ => { c.pend = Pend::Until(u64::MAX); vm.t().wake_at = u64::MAX; Err(Err(Trap::Block(Wait::Io(-1, false)))) }
    }
}
pub fn wait4(vm: &mut Vm, c: &mut Ctx, a: &[u64; 6]) -> NRes {
    let (pid, k) = match ended(vm, c, a[0] as i32, a[2], false) { Ok(r) => r, Err(r) => return r };
    if pid != 0 && a[1] != 0 { w32(a[1], if k < 0 { -k as u32 } else { (k as u32 & 255) << 8 }); }
    if a[3] != 0 { sl(a[3], 144).fill(0); }
    Ok(pid as u64)
}
pub fn waitid(vm: &mut Vm, c: &mut Ctx, a: &[u64; 6]) -> NRes {
    let who = match a[0] { 0 => -1, 1 => a[1] as i32, _ => -(a[1] as i32) };
    let (pid, k) = match ended(vm, c, who, a[3], a[3] & 0x100_0000 != 0) { Ok(r) => r, Err(r) => return r };
    if a[2] != 0 { sl(a[2], 128).fill(0); if pid != 0 { for (at, v) in [(0, 17), (8, if k < 0 { 2 } else { 1 }), (16, pid), (20, vm.ext.uid()), (24, k.unsigned_abs())] { w32(a[2] + at, v); } } }
    Ok(0)
}
