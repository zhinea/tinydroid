//! The instructions that gen.rs and mod.rs ask for, on ARM64.
//!
//! They speak the language of x86-64 (`a64/jit/x86.rs`): its registers, operands in memory, two operands of which the first one is the result, and flags.
//! Here each of these becomes one to three instructions. So there is one translator for Java, and not one for each processor.
//!
//! Registers have fixed places: those that functions leave alone here are those that they leave alone there. Flags are made only where somebody looks:
//! what a comparison or a subtraction leaves is there, of everything else the register is remembered, and asked when it comes to that (`Fl`).
//!
//! A call puts the way back into a register here, and not on the stack. Whoever calls others begins with `begin` and ends with `ret`, and whoever
//! does not ends with `back`. On the stack everything takes 16 bytes.
use crate::a64::jit::arm;
pub use crate::a64::jit::x86::{at, idx, Mem, Rm, A, ADD, AE, AND, B, BE, CMP, E, G, GE, IDIV, IMUL, L, LE, N, NE, NEG, NOT, NOX, NP, NS, OR, P66, PF2, PF3, P_, RAX, RBP, RBX, RCX, RDI, RDX, RSI, RSP, S, SAR, SHL, SHR, SUB, XOR};
use Rm::*;

/// Where the registers are, in the order of their numbers there; 31 is the stack
const REGS: [u8; 16] = [8, 3, 2, 19, 31, 20, 1, 0, 4, 5, 6, 7, 21, 22, 23, 24];
fn g(r: u8) -> u8 { REGS[r as usize] }
/// And those for numbers with a point: 8 to 15 belong to whoever calls us
fn v(x: u8) -> u8 { if x < 8 { x } else { x + 8 } }
/// For a moment: an address, a value, a constant, what a shift has pushed out; and a number with a point
const TA: u8 = 16;
const TV: u8 = 17;
const TC: u8 = 15;
const TS: u8 = 14;
const TF: u8 = 31;
const ZR: u8 = 31;
const LR: u8 = 30;

/// What the flags are, or could be
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fl {
    /// nobody knows
    No,
    /// there: after a subtraction, after something else (no carry, no overflow), after numbers with a point; only the carry, as "not zero"
    Sub, Logic, Fp, Carry,
    /// those of this register, if anybody asks
    Of(u8, bool),
    /// the same, and its lowest bit went into `TS`
    Shr(u8, bool),
}
pub struct Asm {
    a: arm::Asm, pub bmi: bool, fl: Fl,
    /// This code goes into a file, and the next time it may lie somewhere else: no number may be made from where it is.
    pub moves: bool,
    /// Behind the last instruction that never goes on with the next one: nobody comes from there as long as the code ends here.
    dead: usize,
    /// What the flags were where jumps are that lead nowhere yet: whoever comes by one of them finds them like that
    from: Vec<(usize, Fl)>,
}
impl std::ops::Deref for Asm { type Target = arm::Asm; fn deref(&self) -> &arm::Asm { &self.a } }
impl std::ops::DerefMut for Asm { fn deref_mut(&mut self) -> &mut arm::Asm { &mut self.a } }

/// The number of a mask in instructions like `and`, if it has one
fn mask(k: u64, w: bool) -> Option<u32> {
    let k = if w { k } else { (k as u32 as u64) * 0x1_0000_0001 };
    if k == 0 || k == !0 { return None; }
    let mut e = 64;
    while e > 2 { let h = e / 2; let m = (1u64 << h) - 1; if k & m != k >> h & m { break; } e = h; }
    let m = if e == 64 { !0 } else { (1u64 << e) - 1 };
    let run = |x: u64| { let t = x.trailing_zeros(); let y = x >> t; if y & y.wrapping_add(1) == 0 { Some((t, y.count_ones())) } else { None } };
    // ones in a row, or zeros in a row between them
    let (from, ones) = match run(k & m) { Some(x) => x, None => { let (t, z) = run(!k & m)?; (t + z, e - z) } };
    Some(((e == 64) as u32) << 22 | ((e - from) % e) << 16 | (!(2 * e - 1) & 0x3f | (ones - 1)) << 10)
}
/// If `w` is the place behind a call where the registers of the method are put back by d bytes: where that begins
pub fn put_back(w: u64, d: u32) -> Option<u64> { if d < 4096 && unsafe { *((w - 4) as *const u32) } == 0xf100_0000 | d << 10 | (g(RBX) as u32) << 5 | g(RBX) as u32 { Some(w - 4) } else { None } }

impl Asm {
    pub fn new(at: u64, _: bool, _: bool) -> Asm { Asm { a: arm::Asm::new(at), bmi: true, moves: false, fl: Fl::No, dead: usize::MAX, from: vec![] } }
    pub fn u8(&mut self, v: u8) { self.b.push(v); }
    pub fn u16(&mut self, v: u16) { self.b.extend(v.to_le_bytes()); }
    pub fn u64(&mut self, v: u64) { self.b.extend(v.to_le_bytes()); }
    /// Instructions begin at a multiple of four.
    pub fn align(&mut self) { while self.len() & 3 != 0 { self.b.push(0); } }

    // ---- flags ----
    fn tst(&mut self, r: u8, w: bool) { self.u32((w as u32) << 31 | 0x6a00_001f | (r as u32) << 16 | (r as u32) << 5); self.fl = Fl::Logic; }
    /// Register r gets another value: whoever wanted to know something about the old one has asked by now (`cc` says so if not).
    fn wr(&mut self, r: u8) { if let Fl::Of(x, _) | Fl::Shr(x, _) = self.fl { if x == r { self.fl = Fl::No; } } }
    /// This condition here
    fn cc(&mut self, c: u8) -> u32 {
        match self.fl {
            Fl::Shr(..) if matches!(c, B | AE) => { self.u32(0x7200_001f | (TS as u32) << 5); self.fl = Fl::Carry; }
            Fl::Of(r, w) | Fl::Shr(r, w) => self.tst(r, w),
            _ => {}
        }
        const EQ: u32 = 0;
        match (self.fl, c) {
            (Fl::Carry, B) => 1, (Fl::Carry, AE) => EQ,
            (Fl::Sub | Fl::Logic | Fl::Fp, E) => EQ, (Fl::Sub | Fl::Logic | Fl::Fp, NE) => 1,
            (Fl::Sub | Fl::Logic, S) => 4, (Fl::Sub | Fl::Logic, NS) => 5,
            (Fl::Sub | Fl::Logic, L) => 11, (Fl::Sub | Fl::Logic, GE) => 10, (Fl::Sub | Fl::Logic, LE) => 13, (Fl::Sub | Fl::Logic, G) => 12,
            (Fl::Sub, B) => 3, (Fl::Sub, AE) => 2, (Fl::Sub, BE) => 9, (Fl::Sub, A) => 8,
            (Fl::Logic, BE) => EQ, (Fl::Logic, A) => 1,
            // "less" and "not more" also mean that the two could not be compared
            (Fl::Fp, P_) => 6, (Fl::Fp, NP) => 7, (Fl::Fp, B) => 11, (Fl::Fp, AE) => 10, (Fl::Fp, A) => 12, (Fl::Fp, BE) => 13,
            (f, c) => panic!("condition {c} after {f:?}"),
        }
    }

    // ---- memory ----
    fn fits(o: i64, sz: u32) -> bool { o >= 0 && o & ((1 << sz) - 1) == 0 && o >> sz < 4096 || (-256..256).contains(&o) }
    /// d = n + o, where 31 is the stack; leaves the flags alone
    fn plus(&mut self, w: bool, d: u8, n: u8, o: i64) {
        let u = o.unsigned_abs();
        if u < 4096 || u & 4095 == 0 && u < 1 << 24 { if u != 0 || d != n { self.a.addi(w, o < 0, false, d, n, u as u32); } }
        else if u < 1 << 24 { self.a.addi(w, o < 0, false, d, n, u as u32 & !4095); self.a.addi(w, o < 0, false, d, d, u as u32 & 4095); }
        else { self.a.movi(TC, o as u64); self.a.add(w, false, false, d, n, TC, 0); }
    }
    /// An address that instructions for 1 << sz bytes can have: a register and a distance. It may be `TA`.
    fn addr(&mut self, m: Rm, sz: u32) -> (u8, i32) {
        let (b, d) = match m {
            M(m) => {
                let (mut b, d) = (g(m.b), m.d as i64);
                if m.x != NOX { self.a.add(true, false, false, TA, b, g(m.x), m.s as u32); b = TA; }
                (b, d)
            }
            P(p) => { self.page(TA, p); (TA, (p & 4095) as i64) }
            R(_) => unreachable!(),
        };
        if Asm::fits(d, sz) { return (b, d as i32); }
        let low = d & 4095;
        if (0..1 << 24).contains(&d) && Asm::fits(low, sz) { self.a.addi(true, false, false, TA, b, (d - low) as u32); return (TA, low as i32); }
        self.plus(true, TA, b, d);
        (TA, 0)
    }
    /// The page of an address that is not far away. Pages lie the same way in every process, so this may be in a file.
    fn page(&mut self, d: u8, p: u64) {
        let o = (p >> 12) as i64 - (self.here() >> 12) as i64;
        assert!((-(1 << 20)..1 << 20).contains(&o), "{p:x} from {:x}", self.here());
        self.u32(0x9000_0000 | (o as u32 & 3) << 29 | (o as u32 >> 2 & 0x7_ffff) << 5 | d as u32);
    }
    /// `op`: size, kind and direction, as in the instruction with a distance of up to nine bits
    fn access(&mut self, op: u32, sz: u32, t: u8, (b, o): (u8, i32)) {
        let r = (b as u32) << 5 | t as u32;
        if o >= 0 && o & ((1 << sz) - 1) == 0 && o >> sz < 4096 { self.u32(op | 1 << 24 | (o as u32 >> sz) << 10 | r); } else { self.u32(op | (o as u32 & 511) << 12 | r); }
    }
    fn ld(&mut self, sz: u32, t: u8, a: (u8, i32)) { self.access(sz << 30 | 0x3840_0000, sz, t, a); }
    fn st(&mut self, sz: u32, t: u8, a: (u8, i32)) { self.access(sz << 30 | 0x3800_0000, sz, t, a); }
    /// With its sign, to 64 (w) or 32 bits
    fn lds(&mut self, sz: u32, w: bool, t: u8, a: (u8, i32)) { self.access(sz << 30 | 0x3880_0000 | (!w as u32) << 22, sz, t, a); }
    fn ldf(&mut self, d: bool, t: u8, a: (u8, i32)) { self.access(0xbc40_0000 | (d as u32) << 30, 2 + d as u32, t, a); }
    fn stf(&mut self, d: bool, t: u8, a: (u8, i32)) { self.access(0xbc00_0000 | (d as u32) << 30, 2 + d as u32, t, a); }
    /// An operand in a register: where it is, or in `t`
    fn val(&mut self, w: bool, s: Rm, t: u8) -> u8 { match s { R(r) => g(r), m => { let sz = 2 + w as u32; let a = self.addr(m, sz); self.ld(sz, t, a); t } } }
    fn fval(&mut self, d: bool, s: Rm) -> u8 { match s { R(r) => v(r), m => { let a = self.addr(m, 2 + d as u32); self.ldf(d, TF, a); TF } } }

    // ---- moves ----
    pub fn mov(&mut self, w: bool, d: u8, s: impl Into<Rm>) {
        let d = g(d);
        self.wr(d);
        match s.into() { R(r) => if g(r) != d || !w { self.a.mov(w, d, g(r)); }, m => { self.val(w, m, d); } }
    }
    pub fn store(&mut self, w: bool, m: impl Into<Rm>, s: u8) { let sz = 2 + w as u32; match m.into() { R(d) => self.mov(w, d, s), m => { let a = self.addr(m, sz); self.st(sz, g(s), a); } } }
    pub fn store8(&mut self, m: Mem, s: u8) { let a = self.addr(M(m), 0); self.st(0, g(s), a); }
    pub fn store16(&mut self, m: Mem, s: u8) { let a = self.addr(M(m), 1); self.st(1, g(s), a); }
    fn sti(&mut self, sz: u32, m: Mem, k: u64) { let a = self.addr(M(m), sz); let r = if k == 0 { ZR } else { self.a.movi(TV, k); TV }; self.st(sz, r, a); }
    pub fn store_i(&mut self, w: bool, m: Mem, v: i32) { self.sti(2 + w as u32, m, if w { v as i64 as u64 } else { v as u32 as u64 }); }
    pub fn store8_i(&mut self, m: Mem, v: u8) { self.sti(0, m, v as u64); }
    pub fn store16_i(&mut self, m: Mem, v: u16) { self.sti(1, m, v as u64); }
    pub fn movi(&mut self, d: u8, k: u64) {
        let d = g(d);
        self.wr(d);
        let parts = (0..4).filter(|i| k >> (i * 16) & 0xffff != 0).count();
        if parts > 2 && !self.moves && (k >> 12) as i64 - (self.here() >> 12) as i64 >= -(1 << 20) && ((k >> 12) as i64 - (self.here() >> 12) as i64) < 1 << 20 { self.page(d, k); if k & 4095 != 0 { self.a.addi(true, false, false, d, d, k as u32 & 4095); } } else { self.a.movi(d, k); }
    }
    /// A number of 64 bits that takes the same room whatever it is
    fn wide(&mut self, d: u8, k: u64) { for i in 0..4 { self.u32(if i == 0 { 0xd280_0000 } else { 0xf280_0000 } | i << 21 | (k >> (i * 16) & 0xffff) as u32 * 32 | d as u32); } }
    pub fn lea(&mut self, w: bool, d: u8, m: Mem) {
        let (d, mut b) = (g(d), g(m.b));
        self.wr(d);
        if m.x != NOX { self.a.add(w, false, false, d, b, g(m.x), m.s as u32); b = d; }
        if m.d != 0 { self.plus(w, d, b, m.d as i64); } else if b != d || !w { if b == 31 { self.a.addi(true, false, false, d, 31, 0); } else { self.a.mov(w, d, b); } }
    }
    pub fn movzx(&mut self, n: u8, d: u8, s: impl Into<Rm>) {
        let d = g(d);
        self.wr(d);
        match s.into() { R(r) => if n == 2 { self.a.mov(false, d, g(r)); } else { self.a.bits(false, d, g(r), 0, 8 << n); }, m => { let a = self.addr(m, n as u32); self.ld(n as u32, d, a); } }
    }
    pub fn movsx(&mut self, n: u8, w: bool, d: u8, s: impl Into<Rm>) {
        let d = g(d);
        self.wr(d);
        match s.into() {
            R(r) if n == 2 && !w => self.a.mov(false, d, g(r)),
            R(r) => { let x = w as u32; self.u32(x << 31 | 0x1300_0000 | x << 22 | ((8 << n) - 1) << 10 | (g(r) as u32) << 5 | d as u32); }
            m => { let a = self.addr(m, n as u32); if n == 2 && !w { self.ld(2, d, a); } else { self.lds(n as u32, w, d, a); } }
        }
    }
    fn push_(&mut self, r: u8) { self.u32(0xf81f_0fe0 | r as u32); }
    fn pop_(&mut self, r: u8) { self.u32(0xf841_07e0 | r as u32); }
    pub fn push(&mut self, r: u8) { self.push_(g(r)); }
    pub fn pop(&mut self, r: u8) { let r = g(r); self.wr(r); self.pop_(r); }
    pub fn push_m(&mut self, m: Mem) { let r = self.val(true, M(m), TV); self.push_(r); }

    // ---- arithmetic ----
    fn logic(&mut self, op: u8, w: bool, d: u8, n: u8, m: u8) { let o = match op { AND => 0x0a00_0000, OR => 0x2a00_0000, _ => 0x4a00_0000u32 }; self.u32((w as u32) << 31 | o | (m as u32) << 16 | (n as u32) << 5 | d as u32); }
    /// d = d op s, with registers of this machine
    fn two(&mut self, op: u8, w: bool, d: u8, s: u8) {
        match op {
            ADD => { self.a.add(w, false, false, d, d, s, 0); self.fl = Fl::Of(d, w); }
            SUB => { self.a.add(w, true, true, d, d, s, 0); self.fl = Fl::Sub; }
            CMP => { self.a.add(w, true, true, ZR, d, s, 0); self.fl = Fl::Sub; }
            _ => { if op == XOR && d == s { self.a.movi(d, 0); } else { self.logic(op, w, d, d, s); } self.fl = Fl::Of(d, w); }
        }
    }
    fn two_i(&mut self, op: u8, w: bool, d: u8, k: i32) {
        let u = k.unsigned_abs();
        let short = k != i32::MIN && (u < 4096 || u & 4095 == 0 && u < 1 << 24);
        match op {
            ADD if short => { self.a.addi(w, k < 0, false, d, d, u); self.fl = Fl::Of(d, w); }
            // (adding what is missing leaves the same flags, but not for zero)
            SUB | CMP if short => { self.a.addi(w, k >= 0, true, if op == CMP { ZR } else { d }, d, u); self.fl = Fl::Sub; }
            AND | OR | XOR => {
                let v = if w { k as i64 as u64 } else { k as u32 as u64 };
                match mask(v, w) {
                    Some(m) => { let o = match op { AND => 0x1200_0000, OR => 0x3200_0000, _ => 0x5200_0000u32 }; self.u32((w as u32) << 31 | o | m | (d as u32) << 5 | d as u32); self.fl = Fl::Of(d, w); }
                    None => { self.a.movi(TC, v); self.two(op, w, d, TC); }
                }
            }
            _ => { self.a.movi(TC, if w { k as i64 as u64 } else { k as u32 as u64 }); self.two(op, w, d, TC); }
        }
    }
    pub fn alu(&mut self, op: u8, w: bool, d: u8, s: impl Into<Rm>) { let s = self.val(w, s.into(), TV); self.two(op, w, g(d), s); }
    pub fn alu_m(&mut self, op: u8, w: bool, m: impl Into<Rm>, s: u8) {
        let sz = 2 + w as u32;
        match m.into() { R(d) => self.two(op, w, g(d), g(s)), m => { let a = self.addr(m, sz); self.ld(sz, TV, a); self.two(op, w, TV, g(s)); if op != CMP { self.st(sz, TV, a); } } }
    }
    pub fn alu_i(&mut self, op: u8, w: bool, d: impl Into<Rm>, k: i32) {
        let sz = 2 + w as u32;
        match d.into() { R(d) => self.two_i(op, w, g(d), k), m => { let a = self.addr(m, sz); self.ld(sz, TV, a); self.two_i(op, w, TV, k); if op != CMP { self.st(sz, TV, a); } } }
    }
    pub fn alu8_i(&mut self, op: u8, m: Mem, k: u8) { assert!(op == CMP); let a = self.addr(M(m), 0); self.ld(0, TV, a); self.two_i(CMP, false, TV, k as i32); }
    pub fn alu8(&mut self, op: u8, d: u8, s: impl Into<Rm>) {
        assert!(op == CMP);
        match s.into() { R(r) => self.a.bits(false, TV, g(r), 0, 8), m => { let a = self.addr(m, 0); self.ld(0, TV, a); } }
        self.a.bits(false, TC, g(d), 0, 8);
        self.two(CMP, false, TC, TV);
    }
    fn ands(&mut self, w: bool, a: u8, b: u8) { self.u32((w as u32) << 31 | 0x6a00_001f | (b as u32) << 16 | (a as u32) << 5); self.fl = Fl::Logic; }
    pub fn test(&mut self, w: bool, a: u8, b: u8) { self.ands(w, g(a), g(b)); }
    pub fn test_m(&mut self, a: u8, m: Mem) { let r = self.val(false, M(m), TV); self.ands(false, g(a), r); }
    pub fn test8_i(&mut self, a: Rm, k: u8) { let r = match a { R(r) => g(r), m => { let a = self.addr(m, 0); self.ld(0, TV, a); TV } }; self.a.movi(TC, k as u64); self.ands(false, r, TC); }
    pub fn g3(&mut self, op: u8, w: bool, a: impl Into<Rm>) {
        let x = (w as u32) << 31;
        let R(r) = a.into() else { panic!("one operand in memory") };
        let (r, ax, dx) = (g(r) as u32, g(RAX) as u32, g(RDX) as u32);
        match op {
            NEG => { self.a.add(w, true, true, r as u8, ZR, r as u8, 0); self.fl = Fl::Sub; }
            NOT => { self.wr(r as u8); self.u32(x | 0x2a20_03e0 | r << 16 | r); }
            // rdx and rax: both halves of the product
            IMUL => { assert!(w); self.u32(0x9b40_7c00 | r << 16 | ax << 5 | TV as u32); self.u32(0x9b00_7c00 | r << 16 | ax << 5 | ax); self.a.mov(true, dx as u8, TV); self.fl = Fl::No; }
            // the quotient, and what is left
            IDIV => { self.u32(x | 0x1ac0_0c00 | r << 16 | ax << 5 | TV as u32); self.u32(x | 0x1b00_8000 | r << 16 | ax << 10 | (TV as u32) << 5 | dx); self.a.mov(w, ax as u8, TV); self.fl = Fl::No; }
            _ => panic!("operation {op}"),
        }
    }
    /// (a division here takes its number as it is)
    pub fn cqo(&mut self, _: bool) {}
    pub fn imul(&mut self, w: bool, d: u8, s: impl Into<Rm>) { let s = self.val(w, s.into(), TV); self.a.mul(w, g(d), g(d), s); self.fl = Fl::No; }
    pub fn imul_i(&mut self, w: bool, d: u8, s: impl Into<Rm>, k: i32) { let s = self.val(w, s.into(), TV); self.a.movi(TC, if w { k as i64 as u64 } else { k as u32 as u64 }); self.a.mul(w, g(d), s, TC); self.fl = Fl::No; }
    pub fn shift_i(&mut self, op: u8, w: bool, d: impl Into<Rm>, n: u8) {
        let R(d) = d.into() else { panic!("a shift in memory") };
        let (d, n, bits, x) = (g(d), n as u32, if w { 64 } else { 32 }, w as u32);
        assert!(n < bits);
        if n == 0 { return; }
        if op == SHR && n == 1 { self.a.bits(false, TS, d, 0, 1); }
        let (o, r, s) = match op { SHL => (0x5300_0000, bits - n, bits - 1 - n), SHR => (0x5300_0000, n, bits - 1), SAR => (0x1300_0000u32, n, bits - 1), _ => panic!("shift {op}") };
        self.u32(x << 31 | o | x << 22 | r << 16 | s << 10 | (d as u32) << 5 | d as u32);
        self.fl = if op == SHR && n == 1 { Fl::Shr(d, w) } else { Fl::Of(d, w) };
    }
    fn by(&mut self, op: u8, w: bool, d: u8, s: u8, n: u8) { let o = match op { SHL => 0x1ac0_2000, SHR => 0x1ac0_2400, SAR => 0x1ac0_2800u32, _ => panic!("shift {op}") }; self.u32((w as u32) << 31 | o | (n as u32) << 16 | (s as u32) << 5 | d as u32); }
    pub fn shift(&mut self, op: u8, w: bool, d: u8) { self.by(op, w, g(d), g(d), g(RCX)); self.fl = Fl::Of(g(d), w); }
    pub fn shiftx(&mut self, op: u8, w: bool, d: u8, s: impl Into<Rm>, n: u8) { let s = self.val(w, s.into(), TV); self.wr(g(d)); self.by(op, w, g(d), s, g(n)); }
    /// (the whole register, not only its lowest byte)
    pub fn setcc(&mut self, c: u8, d: u8) { let c = self.cc(c); self.u32(0x1a9f_07e0 | (c ^ 1) << 12 | g(d) as u32); }
    pub fn cmov(&mut self, c: u8, w: bool, d: u8, s: impl Into<Rm>) { let c = self.cc(c); let s = self.val(w, s.into(), TV); let d = g(d) as u32; self.u32((w as u32) << 31 | 0x1a80_0000 | d << 16 | c << 12 | (s as u32) << 5 | d); }

    // ---- control ----
    /// Call a function of ours, whose arguments are there: the results are in rax and rdx. It takes the same room whatever its address is, because code in
    /// files relies on where the routines are.
    pub fn func(&mut self, f: usize) { self.wide(TA, f as u64); self.a.blr(TA); self.a.mov(true, g(RAX), 0); self.a.mov(true, g(RDX), 1); self.fl = Fl::No; }
    /// enter(vm, code, registers, result of a call, ways back into the frames below, how many), and the way out, with the reason in rcx.
    /// Where things are: the stack of whoever has entered, the heap, what is left of the turn, the result, the registers of the method. `ret`: the reason of who returns
    pub fn gate(&mut self, sp: Mem, heap: Mem, left: Mem, val: Mem, regs: Mem, ret: u64) -> (u64, u64) {
        const FRAME: u32 = 96;
        let kept = |a: &mut Asm, load: bool| { for k in 0..5 { a.a.pair(load, false, 19 + 2 * k, 20 + 2 * k, 31, 16 * k as i32); } a.a.pair(load, false, 29, 30, 31, 80); };
        let enter = self.here();
        self.a.addi(true, true, false, 31, 31, FRAME);
        kept(self, false);
        self.a.mov(true, g(15), 0);
        self.a.addi(true, false, false, TV, 31, 0);
        let a = self.addr(M(sp), 3); self.st(3, TV, a);
        self.a.mov(true, g(RBX), 2);
        self.a.mov(true, g(RAX), 3);
        let a = self.addr(M(heap), 3); self.ld(3, g(13), a);
        let a = self.addr(M(left), 2); self.ld(2, g(14), a);
        // the outermost comes back here
        let home = self.len();
        self.u32(0x1000_0000 | LR as u32);
        self.push_(LR);
        let none = self.a.cb_(true, false, 5);
        let next = self.len();
        self.u32(0xf840_8400 | 4 << 5 | TV as u32); // ldr x17, [x4], #8
        self.push_(TV);
        self.a.addi(true, true, false, 5, 5, 1);
        let j = self.a.cb_(true, true, 5);
        self.a.lead(j, next);
        self.a.to(none);
        self.a.br(1);
        self.a.to(home);
        self.a.movi(g(RCX), ret);
        let leave = self.here();
        let a = self.addr(M(val), 3); self.st(3, g(RAX), a);
        let a = self.addr(M(regs), 3); self.st(3, g(RBX), a);
        let a = self.addr(M(left), 2); self.st(2, g(14), a);
        self.a.mov(false, 0, g(RCX));
        let a = self.addr(M(sp), 3); self.ld(3, TV, a);
        self.a.addi(true, false, false, 31, TV, 0);
        kept(self, true);
        self.a.addi(true, false, false, 31, 31, FRAME);
        self.a.ret();
        self.fl = Fl::No;
        (enter, leave)
    }
    /// The first instruction of whoever calls others
    pub fn begin(&mut self) { self.push_(LR); }
    fn over(&mut self) { self.fl = Fl::No; self.dead = self.a.len(); }
    pub fn ret(&mut self) { self.pop_(LR); self.a.ret(); self.over(); }
    /// The end of a routine without `begin`; whoever has called it may look at the flags.
    pub fn back(&mut self) { if let Fl::Of(r, w) | Fl::Shr(r, w) = self.fl { self.tst(r, w); } self.a.ret(); self.over(); }
    /// A method begins once more, after its `begin`: that is taken back.
    pub fn restart(&mut self, a: Mem) { let r = self.val(true, M(a), TV); self.pop_(LR); self.a.br(r); self.over(); }
    pub fn jmp(&mut self, a: u64) { self.a.b(a); self.over(); }
    /// Routines say something with flags as after `test`.
    pub fn call(&mut self, a: u64) { self.a.bl(a); self.fl = Fl::Logic; }
    /// To somewhere far away, which hardly ever happens
    pub fn jcc(&mut self, c: u8, a: u64) { let c = self.cc(c); let j = self.a.bc_(c as u8 ^ 1); self.a.b(a); self.a.to(j); }
    pub fn jmp_r(&mut self, a: impl Into<Rm>) { let r = self.val(true, a.into(), TV); self.a.br(r); self.over(); }
    pub fn call_r(&mut self, a: impl Into<Rm>) { let r = self.val(true, a.into(), TV); self.a.blr(r); self.fl = Fl::Logic; }
    pub fn jcc_(&mut self, c: u8) -> usize { let c = self.cc(c); let j = self.a.bc_(c as u8); self.from.push((j, self.fl)); j }
    pub fn jmp_(&mut self) -> usize { let f = match self.fl { Fl::Of(..) | Fl::Shr(..) => Fl::No, f => f }; let j = self.a.b_(); self.from.push((j, f)); self.over(); j }
    pub fn to(&mut self, j: usize) {
        self.a.to(j);
        let f = self.from.iter().rposition(|x| x.0 == j).map_or(Fl::No, |k| self.from.swap_remove(k).1);
        // the same whichever way one comes, or nobody knows
        self.fl = if self.dead == self.a.len() || self.fl == f { f } else { Fl::No };
        self.dead = usize::MAX;
    }
    pub fn lea_(&mut self, d: u8) -> usize { let d = g(d); self.wr(d); self.u32(0x1000_0000 | d as u32); self.len() - 4 }
    pub fn jcc8(&mut self, c: u8) -> usize { self.jcc_(c) }
    pub fn jmp8(&mut self) -> usize { self.jmp_() }
    pub fn to8(&mut self, j: usize) { self.to(j); }

    // ---- numbers with a point ----
    fn fp(&mut self, op: u32, d: bool, n: u8, m: u8, to: u8) { self.u32(0x1e20_0000 | (d as u32) << 22 | op | (m as u32) << 16 | (n as u32) << 5 | to as u32); }
    pub fn sse(&mut self, pre: u8, map: u8, op: u8, w: bool, reg: u8, rm: impl Into<Rm>, _: usize) {
        let (rm, dbl, x) = (rm.into(), matches!(pre, PF2 | P66), (w as u32) << 31);
        assert!(map == 1);
        match (op, rm) {
            (0x10, R(r)) => self.fp(0x4000, dbl, v(r), 0, v(reg)),
            (0x10, m) => { let a = self.addr(m, 2 + dbl as u32); self.ldf(dbl, v(reg), a); }
            (0x11, m) => { let a = self.addr(m, 2 + dbl as u32); self.stf(dbl, v(reg), a); }
            (0x28 | 0x55 | 0x57, _) => {
                let d = v(reg) as u32;
                if op == 0x57 && rm == R(reg) { return self.u32(0x6f00_e400 | d); }
                // all 16 bytes
                let s = match rm { R(r) => v(r), m => { let a = self.addr(m, 4); self.access(0x3cc0_0000, 4, TF, a); TF } } as u32;
                self.u32(match op { 0x28 => 0x4ea0_1c00 | s << 16 | s << 5 | d, 0x55 => 0x4e60_1c00 | d << 16 | s << 5 | d, _ => 0x6e20_1c00 | s << 16 | d << 5 | d });
            }
            (0x2e, _) => { let s = self.fval(dbl, rm); self.fp(0x2000, dbl, v(reg), s, 0); self.fl = Fl::Fp; }
            (0x51, _) => { let s = self.fval(dbl, rm); self.fp(0x1_c000, dbl, s, 0, v(reg)); }
            (0x58 | 0x59 | 0x5c | 0x5e, _) => { let s = self.fval(dbl, rm); self.fp(match op { 0x58 => 0x2800, 0x59 => 0x0800, 0x5c => 0x3800, _ => 0x1800 }, dbl, v(reg), s, v(reg)); }
            // the other kind
            (0x5a, _) => { let s = self.fval(dbl, rm); self.fp(if dbl { 0x2_4000 } else { 0x2_c000 }, dbl, s, 0, v(reg)); }
            (0x2a, _) => { let s = self.val(w, rm, TV); self.fp(x | 0x2_0000, dbl, s, 0, v(reg)); }
            // what is too big becomes the biggest, and what is no number 0, as Java wants it
            (0x2c, _) => { let s = self.fval(dbl, rm); let d = g(reg); self.wr(d); self.fp(x | 0x18_0000, dbl, s, 0, d); }
            (0x6e, R(r)) => self.fp(x | 0x7_0000, w, g(r), 0, v(reg)),
            (0x7e, R(r)) => { let d = g(r); self.wr(d); self.fp(x | 0x6_0000, w, v(reg), 0, d); }
            _ => panic!("vector instruction {pre:x} {op:x} {rm:?}"),
        }
    }
    /// The same with a constant that comes later: what this returns says where (`arm::Asm::lead`).
    pub fn sse_lit(&mut self, pre: u8, op: u8, reg: u8, wide: bool) -> usize {
        let (p, t) = (self.len(), if op == 0x10 { v(reg) } else { TF });
        self.u32(0x1c00_0000 | (wide as u32) << 30 | t as u32);
        // (24 to 31 have no name in that language, so this one goes around `fval`)
        if op != 0x10 { let (d, r) = (matches!(pre, PF2 | P66), v(reg)); match op { 0x2e => { self.fp(0x2000, d, r, TF, 0); self.fl = Fl::Fp; } 0x51 => self.fp(0x1_c000, d, TF, 0, r), 0x5a => self.fp(if d { 0x2_4000 } else { 0x2_c000 }, d, TF, 0, r), 0x58 | 0x59 | 0x5c | 0x5e => self.fp(match op { 0x58 => 0x2800, 0x59 => 0x0800, 0x5c => 0x3800, _ => 0x1800 }, d, r, TF, r), _ => panic!("vector instruction {op:x} with a constant") } }
        p
    }
    /// To a whole number: 9 down, 10 up, 8 to the nearest even one
    pub fn round(&mut self, d: u8, s: u8, how: u8) { self.fp(match how { 9 => 0x5_4000, 10 => 0x4_c000, _ => 0x4_4000 }, true, v(s), 0, v(d)); }
}
#[cfg(test)]
mod tests {
    use super::*;
    /// Each number that such an instruction can have is found, and what has none is not one.
    #[test]
    fn masks() {
        for w in [false, true] {
            let mut all = std::collections::HashSet::new();
            for n in 0..=w as u32 { for r in 0..64 { for s in 0..64 { if let Some(k) = crate::a64::cpu::bitmask(n, r, s) { all.insert(if w { k } else { k as u32 as u64 }); } } } }
            all.remove(&if w { !0 } else { 0xffff_ffff });
            assert_eq!(all.len(), if w { 5334 } else { 1302 });
            for v in &all { let m = mask(*v, w).unwrap_or_else(|| panic!("{v:x} {w}")); assert_eq!(crate::a64::cpu::bitmask(m >> 22 & 1, m >> 16 & 63, m >> 10 & 63).map(|k| if w { k } else { k as u32 as u64 }), Some(*v), "{v:x} {w}"); }
            for v in [0u64, !0, 5, 0x1234, 0xff0f, 0x8000_0001, 0x5555_5555, 0xf0f0_f0f0, 0x1_ffff_0000] { let v = if w { v } else { v as u32 as u64 }; assert_eq!(mask(v, w).is_some(), all.contains(&v), "{v:x} {w}"); }
        }
    }
}
