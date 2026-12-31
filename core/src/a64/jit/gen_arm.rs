//! Turns a piece of a program into code for this processor, which is of the same kind: an instruction stays as it is, but for the numbers of its
//! registers. So numbers with a point, flags and memory are what they ought to be without any help.
//!
//! The program gets 24 registers of this machine for those that a unit uses most (`plan.rs`); others are in `Cpu`, and come into one that is free for
//! the one instruction that wants them. Vectors have the same numbers here and there, because some instructions want several in a row. Flags are
//! always in the flags of this machine, also on the way from one unit to the next.
//!
//! What names its own address, leads elsewhere, or belongs to the system is made anew. Exclusive loads and stores are left to the interpreter: between the two
//! nothing else may touch memory, which nobody can promise here. So is what this processor does not know: that raises a signal, and after a few of
//! those it is not tried again (`Jit::alarm`).
use super::super::cpu::*;
use super::arm::*;
use super::info::{Info, K};
pub use super::plan::{Look, NOH};
use super::plan::{Ins, Plan};
use std::mem::offset_of;

/// `Cpu`, and what is left of the time slice, in all translated code
pub const CPU: u8 = 28;
pub const LEFT: u8 = 27;
/// Free for everything. (18 belongs to the system on some, 29 to whoever looks for callers.)
const T: [u8; 3] = [16, 17, 30];
pub const HOSTS: [u8; 24] = [19, 20, 21, 22, 23, 24, 25, 26, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
pub const VHOSTS: [u8; 32] = { let mut v = [0; 32]; let mut k = 0; while k < 32 { v[k] = k as u8; k += 1; } v };
/// Bits of an address that say where it is in the table of the goals looked for last
pub const NEAR: i32 = 0x1ffc;
/// Why the code came back
pub const MISS: u64 = 1;
pub const INTP: u64 = 2;
pub const BRK: u64 = 3;
pub const LOOKUP: u64 = 4;
pub const STOPPED: u64 = 5;

fn slot(r: usize) -> i32 { if r == 31 { offset_of!(Cpu, sp) as i32 } else { (offset_of!(Cpu, x) + r * 8) as i32 } }
fn vslot(r: usize) -> i32 { (offset_of!(Cpu, v) + r * 16) as i32 }

/// What a field of an instruction says: nothing about a general register, or one, where 31 is zero or the stack pointer
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum F { No, Z, S }
/// Where these fields are
pub const AT: [u32; 4] = [0, 5, 16, 10];
/// Those of an instruction that `info` knows and does not call slow
pub fn fields(i: u32) -> [F; 4] {
    use F::*;
    let b = |k: u32| i >> k & 1 != 0;
    match i >> 25 & 15 {
        8 | 9 => match i >> 23 & 7 {
            2 => [if b(29) { Z } else { S }, S, No, No],
            4 => [if i >> 29 & 3 == 3 { Z } else { S }, Z, No, No],
            5 => [Z, No, No, No],
            6 => [Z, Z, No, No],
            7 => [Z, Z, Z, No],
            _ => [No; 4],
        },
        5 | 13 => if !b(28) { if b(24) && b(21) { [if b(29) { Z } else { S }, S, Z, No] } else { [Z, Z, Z, No] } }
            // (the upper half of a product has nothing to add)
            else if b(24) { [Z, Z, Z, if i >> 21 & 3 == 2 { No } else { Z }] }
            else { match i >> 21 & 7 { 2 => [No, Z, if b(11) { No } else { Z }, No], 6 if b(30) => [Z, Z, No, No], _ => [Z, Z, Z, No] } },
        4 | 6 | 12 | 14 => {
            let t = if b(26) { No } else { Z };
            // (a hint about memory has a number of its own there)
            let one = if !b(26) && i >> 30 == 3 && i >> 22 & 3 == 2 { No } else { t };
            match i >> 28 & 3 {
                0 if b(26) => [No, S, if b(23) && rm(i) != 31 { Z } else { No }, No],
                0 => [Z, S, if b(21) { Z } else { No }, No],
                1 => if b(24) { [one, S, No, No] } else { [No; 4] },
                2 => [t, S, No, t],
                _ => if b(24) || !b(21) { [one, S, No, No] } else if i >> 10 & 3 == 2 { [one, S, Z, No] } else { [Z, S, Z, No] },
            }
        }
        7 | 15 => match i >> 24 {
            0x1e | 0x9e if !b(21) => if i >> 16 & 31 < 4 { [No, Z, No, No] } else { [Z, No, No, No] },
            0x1e | 0x9e if i >> 10 & 63 == 0 => if matches!(i >> 16 & 7, 2 | 3 | 7) { [No, Z, No, No] } else { [Z, No, No, No] },
            0x0e | 0x4e if !b(21) && !b(15) && b(10) => match i >> 11 & 15 { 1 | 3 => [No, Z, No, No], 5 | 7 => [Z, No, No, No], _ => [No; 4] },
            _ => [No; 4],
        },
        _ => [No; 4],
    }
}

/// Is this one that every processor knows? `info` does not look at all bits, and a program that has lost its way may execute anything.
/// (Not among them, but most are: vectors, and what has to do with memory.)
fn sure(i: u32) -> bool {
    match i >> 25 & 15 {
        8 | 9 => true,
        5 | 13 if i >> 28 & 1 == 0 => true,
        5 | 13 if i >> 24 & 1 != 0 => i >> 29 & 3 == 0,
        5 | 13 => match i >> 21 & 7 { 2 => i >> 29 & 1 != 0 && i & 0x410 == 0, 6 => i >> 30 & 1 != 0 || i >> 10 & 63 < 16, _ => true },
        15 if i >> 24 == 0x1f => i >> 22 & 3 < 2,
        15 if i >> 24 == 0x1e => i >> 22 & 3 < 2 && i >> 21 & 1 != 0 && match i >> 10 & 3 { 0 => false, 2 => i >> 12 & 15 < 9, _ => true },
        _ => false,
    }
}
/// Words that mean something to newer processors only, and something else, or nothing, to the one that the program is told about
fn newer(i: u32) -> bool {
    // the biggest or smallest of several numbers with 16 bits, and what is done to two of those; complex numbers with one lane
    i & 0xbf3f_cc00 == 0x0e30_c800 || i & 0xdf60_c400 == 0x5e40_0400 || i & 0xbf80_9400 == 0x2f80_1000
}

/// Code that is there once: where it starts.
#[derive(Clone, Copy, Default, Debug)]
pub struct Stubs { pub enter: u64, pub leave: u64, pub miss: u64, pub intp: u64, pub brk: u64, pub disp: u64, pub far: u64, pub slow: u64 }
/// `at`: where they will be; `rx`: what places in the table of goals count from; `slow`: the function that lets the interpreter do one instruction
pub fn stubs(at: u64, rx: u64, slow: u64, mix: u32) -> (Stubs, Vec<u8>) {
    let mut a = Asm::new(at);
    let mut s = Stubs::default();
    let o = |o: usize| o as i32;
    let (land, mx, left, jf, site, pc) = (o(offset_of!(Cpu, land)), o(offset_of!(Cpu, mx)), o(offset_of!(Cpu, left)), o(offset_of!(Cpu, jf)), o(offset_of!(Cpu, site)), o(offset_of!(Cpu, pc)));
    // the four flags are the upper bits of 16
    let flags_out = |a: &mut Asm| { a.mrs(17, NZCV); a.bits(false, 17, 17, 16, 16); a.mem(false, 1, 17, CPU, jf); };
    let flags_in = |a: &mut Asm| { a.mem(true, 1, 17, CPU, jf); a.u32(0xd370_be31); /* lsl x17, x17, #16 */ a.msr(NZCV, 17); };
    // numbers are handled as the program wants it only in there, and hardly any wants something of its own
    let numbers = |a: &mut Asm, on: bool| { a.ldr(false, 17, CPU, mx); let j = a.cb_(false, false, 17); a.msr(FPCR, if on { 17 } else { ZR }); a.to(j); };
    const FRAME: u32 = 176;
    let kept = |a: &mut Asm, load: bool| {
        for k in 0..5 { a.pair(load, false, 19 + 2 * k, 20 + 2 * k, SP, 16 + 16 * k as i32); }
        // the lower halves of v8 to v15
        for k in 0..4u32 { a.u32(0x6d00_0000 | (load as u32) << 22 | (12 + 2 * k) << 15 | (9 + 2 * k) << 10 | 31 << 5 | (8 + 2 * k)); }
    };
    // enter(cpu, code)
    s.enter = a.here();
    a.addi(true, true, false, SP, SP, FRAME);
    a.pair(false, false, 29, 30, SP, 0);
    kept(&mut a, false);
    a.mov(true, CPU, 0);
    a.addi(true, false, false, 17, SP, 0);
    a.str(true, 17, CPU, land);
    a.mov(true, 16, 1);
    numbers(&mut a, true);
    a.ldr(false, LEFT, CPU, left);
    flags_in(&mut a);
    a.br(16);
    // back to who called, with a reason in x16
    s.leave = a.here();
    a.ldr(true, 17, CPU, land);
    a.addi(true, false, false, SP, 17, 0);
    flags_out(&mut a);
    a.str(false, LEFT, CPU, left);
    numbers(&mut a, false);
    a.mov(true, 0, 16);
    kept(&mut a, true);
    a.pair(true, false, 29, 30, SP, 0);
    a.addi(true, false, false, SP, SP, FRAME);
    a.ret();
    // ways out: called, so that the return address says from where
    let leave = s.leave;
    let mut way = |a: &mut Asm, why: u64| { let p = a.here(); a.str(true, 30, CPU, site); a.movi(16, why); a.b(leave); p };
    s.miss = way(&mut a, MISS);
    s.intp = way(&mut a, INTP);
    s.brk = way(&mut a, BRK);
    // x16 is an address of the guest, and all of its registers are where they belong: find the code for it. The flags stay as they are.
    let none = a.here();
    a.str(true, 16, CPU, pc);
    a.movi(16, LOOKUP);
    a.b(leave);
    s.far = a.here();
    let no = |a: &mut Asm, r: u8| { let j = a.cb_(true, true, r); a.lead(j, (none - at) as usize); };
    a.ldr(true, 0, CPU, o(offset_of!(Cpu, base)));
    a.add(true, true, false, 0, 16, 0, 0);
    a.bits(true, 1, 0, 34, 30);
    no(&mut a, 1);
    a.bits(true, 1, 0, 0, 2);
    no(&mut a, 1);
    a.bits(true, 0, 0, 2, 32);
    a.movi(1, mix as u64);
    a.mul(false, 1, 0, 1);
    a.bits(false, 1, 1, 12, 20);
    a.ldr(false, 2, CPU, o(offset_of!(Cpu, mask)));
    a.and(false, 1, 1, 2);
    a.ldr(true, 2, CPU, o(offset_of!(Cpu, tab)));
    a.add(true, false, false, 1, 2, 1, 3);
    let again = a.len();
    a.ldr(true, 2, 1, 0);
    a.addi(true, false, false, 1, 1, 8);
    a.bits(true, 3, 2, 32, 32);
    { let j = a.cb_(true, false, 3); a.lead(j, (none - at) as usize); }
    a.add(false, true, false, 2, 2, 0, 0);
    { let j = a.cb_(false, true, 2); a.lead(j, again); }
    a.movi(2, rx);
    a.add(true, false, false, 3, 3, 2, 0);
    // remember it
    a.bits(true, 0, 16, 2, 11);
    a.ldr(true, 1, CPU, o(offset_of!(Cpu, near)));
    a.add(true, false, false, 0, 1, 0, 4);
    a.pair(false, false, 16, 3, 0, 0);
    a.br(3);
    s.disp = a.here();
    goal(&mut a, s.far);
    // the interpreter does the instruction at x1; everything of the guest is in `Cpu`
    s.slow = a.here();
    a.str(true, 30, SP, FRAME as i32 - 16);
    flags_out(&mut a);
    a.str(false, LEFT, CPU, left);
    numbers(&mut a, false);
    a.mov(true, 0, CPU);
    a.movi(16, slow);
    a.blr(16);
    numbers(&mut a, true);
    a.ldr(false, LEFT, CPU, left);
    flags_in(&mut a);
    a.ldr(true, 30, SP, FRAME as i32 - 16);
    let j = a.cb_(true, true, 0);
    a.ret();
    a.to(j);
    a.movi(16, STOPPED);
    a.b(leave);
    (s, a.b)
}
/// Jump to the code for the address of the guest in x16: at once if it was looked for lately, else by way of `far`
fn goal(a: &mut Asm, far: u64) {
    a.bits(true, 17, 16, 2, 11);
    a.ldr(true, 30, CPU, offset_of!(Cpu, near) as i32);
    a.add(true, false, false, 30, 30, 17, 4);
    a.pair(true, false, 17, 30, 30, 0);
    a.add(true, true, false, 17, 17, 16, 0);
    let j = a.cb_(true, false, 17);
    a.b(far);
    a.to(j);
    a.br(30);
}

type Set = (u64, u32);
type Block = super::plan::Block<()>;
/// A way out of the unit, written behind it. `bare`: the registers are not loaded yet
struct Out { from: Vec<usize>, pc: u64, how: u64, dirty: Set, hot: bool, bare: bool }
/// What translating a unit gives. Places in the code count from its start.
pub struct Unit { pub code: Vec<u8>, pub lo: u64, pub hi: u64, /* guest address, place */ pub entries: Vec<(u64, u32)>, /* places behind a call of `miss` */ pub outs: Vec<u32>, pub traps: Vec<Trap>, pub map: [u8; 32], pub vmap: [u8; 32], pub ins: u32, pub blocks: Vec<(u64, u32)>, pub slow: Vec<u32>, pub lone: bool }
#[derive(Clone, Copy, Debug)]
pub struct Trap { pub at: u32, pub pc: u64, pub fl: u8, /* registers of this machine, by their places in HOSTS and then VHOSTS, that `Cpu` does not know about */ pub dirty: u64 }

struct Gen {
    a: Asm, s: Stubs, map: [u8; 32], vmap: [u8; 32], ins: Vec<Ins>, bl: Vec<Block>, outs: Vec<Out>, traps: Vec<Trap>, slow: Vec<u32>, lo: u64,
    pc: u64, i: u32, hot: u32, dirty: Set,
    /// Every place in the unit can be reached with the short distance that a look at one bit has.
    short: bool,
    /// Routines of this unit: to store registers, and to let the interpreter do one instruction; which registers, and who calls it
    r_st: Vec<(Set, Vec<usize>)>, r_slow: Vec<(Set, Vec<usize>)>,
    fix: Vec<(usize, usize)>, links: Vec<u32>,
}
fn note(l: &mut Vec<(Set, Vec<usize>)>, d: Set, p: usize) { match l.iter_mut().find(|x| x.0 == d) { Some(x) => x.1.push(p), None => l.push((d, vec![p])) } }

pub fn unit(entry: u64, look: &mut dyn Look, s: &Stubs, at: u64, _has: (bool, bool, bool), _careful: bool, all: bool, greedy: bool, _many: bool) -> Option<Unit> {
    let p = Plan::new(entry, look, all, greedy, (&HOSTS, &VHOSTS), ())?;
    let vmap = std::array::from_fn(|r| if p.vmap[r] == NOH { NOH } else { r as u8 });
    // no instruction with all its ways out takes more than 84 bytes
    let short = p.ins.len() <= 300;
    let g = Gen { a: Asm::new(at), s: *s, map: p.map, vmap, ins: p.ins, bl: p.bl, outs: vec![], traps: vec![], slow: vec![], lo: p.lo, pc: 0, i: 0, hot: 0, dirty: (0, 0), short, r_st: vec![], r_slow: vec![], fix: vec![], links: vec![] };
    Some(g.unit())
}

impl Gen {
    fn gmask(&self) -> u64 { (0..32).filter(|r| self.map[*r] != NOH).fold(0, |a, r| a | 1u64 << r) }
    fn vmask(&self) -> u32 { (0..32).filter(|r| self.vmap[*r] != NOH).fold(0, |a, r| a | 1u32 << r) }
    fn wrote(&mut self, f: Info) { self.dirty.0 |= f.w as u64 & self.gmask(); self.dirty.1 |= f.vw & self.vmask(); }
    /// So many instructions of the slice are used up; is it over?
    fn turn(&mut self, n: u32, pc: u64, bare: bool) {
        self.a.addi(false, true, false, LEFT, LEFT, n);
        let j = self.bit(true, LEFT, 31);
        let dirty = if bare { (0, 0) } else { self.dirty };
        self.outs.push(Out { from: vec![j], pc, how: BRK, dirty, hot: false, bare });
    }
    /// A jump if bit k of t is set (`not`: zero is the other one)
    fn bit(&mut self, not: bool, t: u8, k: u32) -> usize {
        if self.short { return self.a.tb_(not, t, k); }
        let j = self.a.tb_(!not, t, k);
        let p = self.a.b_();
        self.a.to(j);
        p
    }
    fn unit(mut self) -> Unit {
        let mut entries = vec![];
        for k in 0..self.bl.len() {
            let (pc, at, n, head, entry, live) = { let b = &self.bl[k]; (b.pc, b.at, b.n, b.head, b.entry, b.live) };
            self.dirty = (0, 0);
            if entry && k == 0 { entries.push((pc, 0)); if head == 0 { self.turn(n as u32, pc, true); } self.load(live); }
            self.bl[k].lab = self.a.len();
            self.hot = self.bl[k].w;
            self.dirty = self.bl[k].dirty;
            if head != 0 { self.turn(head, pc, false); }
            for q in 0..n {
                self.pc = pc + q as u64 * 4;
                (self.i, _) = (self.ins[at + q].i, ());
                let f = self.ins[at + q].f;
                if q + 1 < n || f.k == K::Op { self.one(f); } else { self.last(k, f); }
                self.wrote(f);
            }
            if self.ins[at + n - 1].f.k == K::Op { self.go(k, 1, pc + n as u64 * 4); }
        }
        // ways in
        for k in 0..self.bl.len() {
            let (pc, n, head, entry, live) = { let b = &self.bl[k]; (b.pc, b.n, b.head, b.entry, b.live) };
            if !entry || entries.iter().any(|e| e.0 == pc) { continue; }
            entries.push((pc, self.a.len() as u32));
            if head == 0 { self.turn(n as u32, pc, true); }
            self.load(live);
            let j = self.a.b_();
            self.fix.push((j, k));
        }
        // ways out
        for x in std::mem::take(&mut self.outs) { for j in &x.from { self.a.to(*j); } self.leave(&x); }
        // routines
        let all = (self.gmask(), self.vmask());
        let mut loads = vec![];
        for (d, who) in std::mem::take(&mut self.r_slow) {
            for p in who { self.a.to(p); }
            self.store(d);
            // behind the call stands which instruction it is
            self.a.u32(0xb880_47c1); // ldrsw x1, [x30], #4
            self.a.str(true, 30, CPU, offset_of!(Cpu, site) as i32);
            self.a.movi(16, self.lo);
            self.a.add(true, false, false, 1, 1, 16, 0);
            let to = self.s.slow;
            self.a.bl(to);
            loads.push(self.a.b_());
        }
        for (d, who) in std::mem::take(&mut self.r_st) { for p in who { self.a.to(p); } self.store(d); self.a.ret(); }
        if !loads.is_empty() {
            for p in loads { self.a.to(p); }
            self.load(all);
            self.a.ldr(true, 16, CPU, offset_of!(Cpu, site) as i32);
            self.a.br(16);
        }
        for (j, k) in std::mem::take(&mut self.fix) { let to = self.bl[k].lab; self.a.lead(j, to); }
        let hi = self.bl.last().map_or(self.lo, |b| b.pc + b.n as u64 * 4);
        let blocks = self.bl.iter().filter(|b| b.canon).map(|b| (b.pc, b.lab as u32)).collect();
        Unit { lo: self.lo, hi, entries, outs: self.links, traps: self.traps, map: self.map, vmap: self.vmap, ins: self.ins.len() as u32, blocks, slow: self.slow, lone: false, code: self.a.b }
    }
    /// Registers between `Cpu` and this machine, two at a time where they lie together
    fn both(&mut self, load: bool, s: Set) {
        let mut r = 0;
        while r < 31 {
            if s.0 >> r & 1 == 0 { r += 1; continue; }
            if r < 30 && s.0 >> (r + 1) & 1 != 0 { self.a.pair(load, false, self.map[r], self.map[r + 1], CPU, slot(r)); r += 2; } else { self.a.mem(load, 3, self.map[r], CPU, slot(r)); r += 1; }
        }
        if s.0 >> 31 & 1 != 0 { self.a.mem(load, 3, self.map[31], CPU, slot(31)); }
        let mut r = 0;
        while r < 32 {
            if s.1 >> r & 1 == 0 { r += 1; continue; }
            if r < 31 && s.1 >> (r + 1) & 1 != 0 { self.a.pair(load, true, r as u8, r as u8 + 1, CPU, vslot(r)); r += 2; } else { self.a.mem(load, 4, r as u8, CPU, vslot(r)); r += 1; }
        }
    }
    fn load(&mut self, l: Set) {
        self.both(true, l);
        // tests see to it that the others really do not matter
        if cfg!(test) {
            for r in 0..32 { if self.map[r] != NOH && l.0 >> r & 1 == 0 { self.a.movi(self.map[r], 0xbad0_0000 + r as u64); } }
            for r in 0..32 { if self.vmap[r] != NOH && l.1 >> r & 1 == 0 { self.a.mem(true, 4, r as u8, CPU, vslot((r + 1) & 31)); } }
        }
    }
    fn store(&mut self, d: Set) { self.both(false, d); }
    /// Store what may have changed and go where somebody outside of the unit says how it goes on.
    fn leave(&mut self, x: &Out) {
        let n = x.dirty.0.count_ones() + x.dirty.1.count_ones();
        if x.bare {} else if n > 4 && !x.hot { let p = self.a.bl_(); note(&mut self.r_st, x.dirty, p); } else { self.store(x.dirty); }
        self.a.bl(match x.how { MISS => self.s.miss, INTP => self.s.intp, _ => self.s.brk });
        let back = self.a.len() as u32;
        if x.how == MISS { self.links.push(back); }
        self.a.u32(x.pc.wrapping_sub(self.lo) as u32);
        self.a.u32(back);
    }
    /// The block is over; go on at `pc`, which is its way `w`.
    fn go(&mut self, k: usize, w: usize, pc: u64) {
        match self.bl[k].to[w] {
            Some(t) => if t != k + 1 { let j = self.a.b_(); self.fix.push((j, t)); },
            None => { let x = Out { from: vec![], pc, how: MISS, dirty: self.dirty, hot: self.bl[k].w >= 24 && self.bl[k].to == [None, None], bare: false }; self.leave(&x); }
        }
    }
    /// The jump at `j` is way w of block k.
    fn branch(&mut self, k: usize, w: usize, pc: u64, j: usize) {
        match self.bl[k].to[w] { Some(t) => self.fix.push((j, t)), None => self.outs.push(Out { from: vec![j], pc, how: MISS, dirty: self.dirty, hot: false, bare: false }) }
    }
    /// The instruction at the end of block k, which leads elsewhere
    fn last(&mut self, k: usize, f: Info) {
        let i = self.i;
        let next = self.pc + 4;
        match f.k {
            K::Op => unreachable!(),
            K::Jump(t) => self.go(k, 0, t),
            K::Cond(t) => {
                let j = if i >> 29 & 3 == 2 { self.a.bc_(i as u8 & 15) } else {
                    let (r, not) = (rd(i), i >> 24 & 1 != 0);
                    if r == 31 { return if not { self.go(k, 1, next) } else { self.go(k, 0, t) }; }
                    let h = self.src(r, 16);
                    if i >> 25 & 1 == 0 { self.a.cb_(i >> 31 != 0, not, h) } else { self.bit(not, h, i >> 31 << 5 | i >> 19 & 31) }
                };
                self.branch(k, 0, t, j);
                self.go(k, 1, next);
            }
            K::Call(t) => {
                if t.is_none() { self.to16(rn(i)); }
                match self.map[30] { NOH => { self.a.movi(17, next); self.a.str(true, 17, CPU, slot(30)); } h => self.a.movi(h, next) }
                self.dirty.0 |= self.gmask() & 1 << 30;
                match t { Some(t) => { let x = Out { from: vec![], pc: t, how: MISS, dirty: self.dirty, hot: self.bl[k].w >= 16, bare: false }; self.leave(&x); } None => self.away() }
            }
            K::Ind => { self.to16(if i >> 10 & 63 != 0 && i >> 21 & 15 == 2 { 30 } else { rn(i) }); self.away(); }
            K::Stop => { let x = Out { from: vec![], pc: self.pc, how: INTP, dirty: self.dirty, hot: false, bare: false }; self.leave(&x); }
        }
    }
    /// Xr, not the zero register: where it is, or in `t`
    fn src(&mut self, r: usize, t: u8) -> u8 { match self.map[r] { NOH => { self.a.ldr(true, t, CPU, slot(r)); t } h => h } }
    fn to16(&mut self, r: usize) { if r == 31 { return self.a.movi(16, 0); } let h = self.src(r, 16); if h != 16 { self.a.mov(true, 16, h); } }
    /// To the address in x16
    fn away(&mut self) { self.store(self.dirty); let (d, far) = (self.s.disp, self.s.far); if self.hot >= 8 { goal(&mut self.a, far); } else { self.a.b(d); } }
    /// What comes next may fall.
    fn trap(&mut self) {
        let mut dirty = 0;
        for r in 0..32 { if self.dirty.0 >> r & 1 != 0 { dirty |= 1 << HOSTS.iter().position(|h| *h == self.map[r]).unwrap(); } }
        self.traps.push(Trap { at: self.a.len() as u32, pc: self.pc, fl: 0, dirty: dirty | (self.dirty.1 as u64) << HOSTS.len() });
    }
    fn call_slow(&mut self) {
        self.slow.push(self.i);
        let p = self.a.bl_();
        note(&mut self.r_slow, self.dirty, p);
        self.a.u32(self.pc.wrapping_sub(self.lo) as u32);
        self.dirty = (0, 0);
    }
    /// Xd = v
    fn constant(&mut self, d: usize, v: u64) { if d == 31 { return; } match self.map[d] { NOH => { self.a.movi(16, v); self.a.str(true, 16, CPU, slot(d)); } h => self.a.movi(h, v) } }
    fn one(&mut self, f: Info) {
        let i = self.i;
        let sf = i >> 31 != 0;
        let class = i >> 25 & 15;
        // exclusive ones, alone or two at a time
        if f.slow || newer(i) || matches!(class, 4 | 6 | 12 | 14) && i >> 28 & 3 == 0 && i >> 26 & 1 == 0 && i >> 23 & 1 == 0 { return self.call_slow(); }
        match class {
            8 | 9 if i >> 24 & 1 == 0 && i >> 23 & 7 < 2 => {
                let imm = sext(((i >> 5 & 0x7ffff) << 2 | i >> 29 & 3) as u64, 21);
                self.constant(rd(i), if sf { (self.pc & !0xfff).wrapping_add(imm << 12) } else { self.pc.wrapping_add(imm) });
            }
            10 | 11 => self.system(),
            // from an address near this instruction
            4 | 6 | 12 | 14 if i >> 28 & 3 == 1 && i >> 24 & 1 == 0 => {
                let (v, t) = (i >> 26 & 1 != 0, rd(i));
                if !v && i >> 30 == 3 { return; }
                self.a.movi(17, self.pc.wrapping_add(sext((i >> 5 & 0x7ffff) as u64, 19) << 2));
                self.trap();
                if v { self.a.u32([0xbd40_0000, 0xfd40_0000, 0x3dc0_0000][(i >> 30) as usize] | 17 << 5 | t as u32); if self.vmap[t] == NOH { self.a.mem(false, 4, t as u8, CPU, vslot(t)); } return; }
                let h = if t == 31 { ZR } else if self.map[t] == NOH { 16 } else { self.map[t] };
                self.a.u32([0xb940_0000, 0xf940_0000, 0xb980_0000][(i >> 30) as usize] | 17 << 5 | h as u32);
                if h == 16 { self.a.str(true, 16, CPU, slot(t)); }
            }
            // what signs an address: nothing does that here
            5 | 13 if i >> 28 & 1 != 0 && i >> 24 & 1 == 0 && i >> 21 & 7 == 6 && i >> 30 & 1 != 0 && i >> 16 & 31 == 1 => {}
            _ => self.same(f, !sure(i)),
        }
    }
    /// The instruction with other numbers of registers. `falls`: it may not be possible
    fn same(&mut self, f: Info, falls: bool) {
        let mut i = self.i;
        let fs = fields(i);
        let of = |i: u32, k: usize| (i >> AT[k] & 31) as usize;
        // those without a register of their own: which, and where they are for this one
        let mut t: [(usize, u8); 4] = [(99, 0); 4];
        let mut n = 0;
        let mut used = 0;
        for turn in 0..2 {
            for k in 0..4 {
                let r = of(i, k);
                if fs[k] == F::No || fs[k] == F::Z && r == 31 || self.map[r] != NOH || t[..n].iter().any(|x| x.0 == r) { continue; }
                let read = f.r >> r & 1 != 0;
                if read != (turn == 0) { continue; }
                // what is only written may be where something is that is only read
                let h = if used < T.len() { used += 1; T[used - 1] } else { t[..n].iter().find(|x| f.w >> x.0 & 1 == 0).unwrap().1 };
                t[n] = (r, h);
                n += 1;
                if read { self.a.ldr(true, h, CPU, slot(r)); }
            }
        }
        for r in 0..32 { if f.vr >> r & 1 != 0 && self.vmap[r] == NOH { self.a.mem(true, 4, r as u8, CPU, vslot(r)); } }
        for k in 0..4 {
            let r = of(i, k);
            if fs[k] == F::No || fs[k] == F::Z && r == 31 { continue; }
            let h = if self.map[r] != NOH { self.map[r] } else { t[..n].iter().find(|x| x.0 == r).unwrap().1 };
            i = i & !(31 << AT[k]) | (h as u32) << AT[k];
        }
        if falls { self.trap(); }
        self.a.u32(i);
        for (r, h) in &t[..n] { if f.w >> r & 1 != 0 { self.a.str(true, *h, CPU, slot(*r)); } }
        for r in 0..32 { if f.vw >> r & 1 != 0 && self.vmap[r] == NOH { self.a.mem(false, 4, r as u8, CPU, vslot(r)); } }
    }
    fn system(&mut self) {
        let i = self.i;
        let (l, op0, op1, crn, crm, op2) = (i >> 21 & 1, i >> 19 & 3, i >> 16 & 7, i >> 12 & 15, i >> 8 & 15, i >> 5 & 7);
        let t = rd(i);
        match op0 {
            0 => if crn == 3 && op2 == 2 { self.a.str(true, ZR, CPU, offset_of!(Cpu, excl) as i32); } else if crn == 3 && matches!(op2, 4 | 5) { self.a.u32(i); },
            1 => if (op1, crn, crm, op2) == (3, 7, 4, 1) {
                // zeros for 64 bytes, however many this processor would take
                self.to16(t);
                self.a.u32(0x927a_e610); // and x16, x16, #-64
                for k in 0..4 { self.trap(); self.a.pair(false, false, ZR, ZR, 16, k * 16); }
            },
            _ => {
                let m = offset_of!(Cpu, tpidr) as i32;
                if l == 1 { if t != 31 { let h = if self.map[t] == NOH { 16 } else { self.map[t] }; self.a.ldr(true, h, CPU, m); if h == 16 { self.a.str(true, 16, CPU, slot(t)); } } }
                else { let h = if t == 31 { ZR } else { self.src(t, 16) }; self.a.str(true, h, CPU, m); }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{info::info, test::*};
    use super::*;
    /// Both know the same registers.
    #[test]
    fn fields_say_what_info_says() {
        let mut r = Rng::new(0x51de);
        for k in 0..KINDS.len() { for _ in 0..4000 {
            let i = KINDS[k].1 | r.next() as u32 & KINDS[k].2;
            let f = info(i, 4096);
            // (what has a way of its own here)
            if f.k != K::Op || f.slow || i >> 25 & 15 == 10 || i >> 25 & 15 == 11 || matches!(KINDS[k].0, "adr" | "literal" | "exclusive") { continue; }
            if i >> 21 & 0x3ff == 0x2d6 && i >> 16 & 31 == 1 { continue; }
            let m = fields(i).iter().enumerate().fold(0u32, |a, (k, f)| { let r = i >> AT[k] & 31; if *f == F::No || *f == F::Z && r == 31 { a } else { a | 1 << r } });
            assert_eq!(m, f.r | f.w, "{} {i:08x}: {:?} {f:?}", KINDS[k].0, fields(i));
        } }
    }
}
