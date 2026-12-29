//! Writes ARM64 machine code: what the translator needs besides the instructions of the app itself (gen_arm.rs).
#![allow(dead_code)]

/// Register 31 is the zero register or the stack pointer; which one depends on the instruction.
pub const ZR: u8 = 31;
pub const SP: u8 = 31;
// conditions
pub const EQ: u8 = 0;
pub const NE: u8 = 1;
pub const HS: u8 = 2;
pub const LO: u8 = 3;
pub const MI: u8 = 4;
pub const PL: u8 = 5;
/// Registers of the system: flags, and how numbers with a point are handled and what came up with them
pub const NZCV: u32 = 0x1b_4200;
pub const FPCR: u32 = 0x1b_4400;
pub const FPSR: u32 = 0x1b_4420;

/// `at` is where b[0] will be when it runs.
pub struct Asm { pub b: Vec<u8>, pub at: u64 }
fn r(x: u8) -> u32 { debug_assert!(x < 32); x as u32 }
impl Asm {
    pub fn new(at: u64) -> Asm { Asm { b: vec![], at } }
    pub fn len(&self) -> usize { self.b.len() }
    pub fn here(&self) -> u64 { self.at + self.b.len() as u64 }
    pub fn u32(&mut self, v: u32) { self.b.extend(v.to_le_bytes()); }
    fn word(&self, p: usize) -> u32 { u32::from_le_bytes(self.b[p..p + 4].try_into().unwrap()) }

    // ---- numbers ---- (`w`: 64 bits)
    pub fn mov(&mut self, w: bool, d: u8, n: u8) { self.u32((w as u32) << 31 | 0x2a00_03e0 | r(n) << 16 | r(d)); }
    /// Any number, in as few instructions as `movz`, `movn` and `movk` can do it
    pub fn movi(&mut self, d: u8, v: u64) {
        let part = |k: u32| (v >> (k * 16)) as u32 & 0xffff;
        let not = (0..4).filter(|k| part(*k) == 0xffff).count() > (0..4).filter(|k| part(*k) == 0).count();
        let none = if not { 0xffff } else { 0 };
        let mut first = true;
        for k in (0..4).filter(|k| part(*k) != none) {
            let (op, x) = if !first { (0xf280_0000, part(k)) } else if not { (0x9280_0000, part(k) ^ 0xffff) } else { (0xd280_0000u32, part(k)) };
            self.u32(op | k << 21 | x << 5 | r(d));
            first = false;
        }
        if first { self.u32(if not { 0x9280_0000 } else { 0xd280_0000 } | r(d)); }
    }
    /// d = n + v, or - v; the stack pointer is 31 here, except as `d` where flags are set. `v`: 12 bits, or 12 bits further up
    pub fn addi(&mut self, w: bool, sub: bool, flags: bool, d: u8, n: u8, v: u32) {
        let (hi, v) = if v < 4096 { (0, v) } else { assert!(v & 4095 == 0 && v >> 24 == 0, "{v:x}"); (1, v >> 12) };
        self.u32((w as u32) << 31 | (sub as u32) << 30 | (flags as u32) << 29 | 0x1100_0000 | hi << 22 | v << 10 | r(n) << 5 | r(d));
    }
    /// d = n + (m << s), or - ; 31 is zero
    pub fn add(&mut self, w: bool, sub: bool, flags: bool, d: u8, n: u8, m: u8, s: u32) { self.u32((w as u32) << 31 | (sub as u32) << 30 | (flags as u32) << 29 | 0x0b00_0000 | r(m) << 16 | s << 10 | r(n) << 5 | r(d)); }
    /// `k` bits of n from bit `lo` on
    pub fn bits(&mut self, w: bool, d: u8, n: u8, lo: u32, k: u32) { let x = w as u32; self.u32(x << 31 | 0x5300_0000 | x << 22 | lo << 16 | (lo + k - 1) << 10 | r(n) << 5 | r(d)); }
    pub fn and(&mut self, w: bool, d: u8, n: u8, m: u8) { self.u32((w as u32) << 31 | 0x0a00_0000 | r(m) << 16 | r(n) << 5 | r(d)); }
    pub fn mul(&mut self, w: bool, d: u8, n: u8, m: u8) { self.u32((w as u32) << 31 | 0x1b00_7c00 | r(m) << 16 | r(n) << 5 | r(d)); }

    // ---- memory ---- (1 << sz bytes; 4: a vector)
    /// From n + o, or to there. `o` is a multiple of the size below 4096 of them, or anything from -256 to 255.
    pub fn mem(&mut self, load: bool, sz: u32, t: u8, n: u8, o: i32) {
        let op = if sz == 4 { 0x3c80_0000 | (load as u32) << 22 } else { sz << 30 | 0x3800_0000 | (load as u32) << 22 };
        if o >= 0 && o & ((1 << sz) - 1) == 0 && o >> sz < 4096 { self.u32(op | 1 << 24 | (o as u32 >> sz) << 10 | r(n) << 5 | r(t)); }
        else { assert!((-256..256).contains(&o), "{o}"); self.u32(op | (o as u32 & 511) << 12 | r(n) << 5 | r(t)); }
    }
    pub fn ldr(&mut self, w: bool, t: u8, n: u8, o: i32) { self.mem(true, 2 + w as u32, t, n, o); }
    pub fn str(&mut self, w: bool, t: u8, n: u8, o: i32) { self.mem(false, 2 + w as u32, t, n, o); }
    /// Two of 8 bytes, or two vectors (`v`); `o` is a multiple of their size, 64 of them at most either way
    pub fn pair(&mut self, load: bool, v: bool, t: u8, u: u8, n: u8, o: i32) {
        let s = 3 + v as u32;
        assert!(o & ((1 << s) - 1) == 0 && (-64..64).contains(&(o >> s)), "{o}");
        self.u32(if v { 0xad00_0000 } else { 0xa900_0000 } | (load as u32) << 22 | ((o >> s) as u32 & 127) << 15 | r(u) << 10 | r(n) << 5 | r(t));
    }

    // ---- ways ----
    /// Distance in instructions, in `b` bits
    fn far(from: u64, to: u64, b: u32) -> u32 { let d = to.wrapping_sub(from) as i64; assert!(d & 3 == 0 && (-(1i64 << (b + 1))..1 << (b + 1)).contains(&d), "{d:x} in {b} bits"); (d >> 2) as u32 & ((1 << b) - 1) }
    pub fn b(&mut self, to: u64) { let w = jump(self.here(), to, false); self.u32(w); }
    pub fn bl(&mut self, to: u64) { let w = jump(self.here(), to, true); self.u32(w); }
    /// These lead nowhere yet: `to` or `lead` says where. What they give is their place.
    pub fn b_(&mut self) -> usize { self.u32(0x1400_0000); self.len() - 4 }
    pub fn bl_(&mut self) -> usize { self.u32(0x9400_0000); self.len() - 4 }
    pub fn bc_(&mut self, c: u8) -> usize { self.u32(0x5400_0000 | r(c)); self.len() - 4 }
    /// If t is zero, or is not
    pub fn cb_(&mut self, w: bool, not: bool, t: u8) -> usize { self.u32((w as u32) << 31 | 0x3400_0000 | (not as u32) << 24 | r(t)); self.len() - 4 }
    /// If bit k of t is zero, or is not
    pub fn tb_(&mut self, not: bool, t: u8, k: u32) -> usize { self.u32((k >> 5) << 31 | 0x3600_0000 | (not as u32) << 24 | (k & 31) << 19 | r(t)); self.len() - 4 }
    pub fn to(&mut self, p: usize) { self.lead(p, self.len()); }
    /// The jump at p leads to `at`, both as places in `b`.
    pub fn lead(&mut self, p: usize, at: usize) {
        let w = self.word(p);
        let (b, s) = if w >> 26 & 31 == 5 { (26, 0) } else if w >> 25 & 63 == 0x1b { (14, 5) } else { (19, 5) };
        let w = w & !(((1u32 << b) - 1) << s) | Asm::far(p as u64, at as u64, b) << s;
        self.b[p..p + 4].copy_from_slice(&w.to_le_bytes());
    }
    pub fn br(&mut self, n: u8) { self.u32(0xd61f_0000 | r(n) << 5); }
    pub fn blr(&mut self, n: u8) { self.u32(0xd63f_0000 | r(n) << 5); }
    pub fn ret(&mut self) { self.u32(0xd65f_03c0); }
    /// The address `to`, which is less than 1 MB away
    pub fn adr(&mut self, d: u8, to: u64) { let o = to.wrapping_sub(self.here()) as i64; assert!((-(1 << 20)..1 << 20).contains(&o), "{o:x}"); let o = o as u32; self.u32(0x1000_0000 | (o & 3) << 29 | (o >> 2 & 0x7ffff) << 5 | r(d)); }

    // ---- the system ----
    pub fn mrs(&mut self, t: u8, s: u32) { self.u32(0xd520_0000 | s | r(t)); }
    pub fn msr(&mut self, s: u32, t: u8) { self.u32(0xd500_0000 | s | r(t)); }
}
/// The one instruction that jumps, or calls (`link`), from one address to another
pub fn jump(from: u64, to: u64, link: bool) -> u32 { (link as u32) << 31 | 0x1400_0000 | Asm::far(from, to, 26) }

#[cfg(test)]
mod tests {
    use super::*;
    /// The words are those of LLVM's assembler.
    #[test]
    fn words() {
        let t = |f: &dyn Fn(&mut Asm), w: &[u32]| { let mut a = Asm::new(0); f(&mut a); let g: Vec<u32> = (0..a.len() / 4).map(|k| a.word(k * 4)).collect(); assert_eq!(g, w, "{g:08x?} {w:08x?}"); };
        t(&|a| a.mov(true, 3, 28), &[0xaa1c_03e3]); // mov x3, x28
        t(&|a| a.mov(false, 3, 4), &[0x2a04_03e3]); // mov w3, w4
        t(&|a| a.movi(5, 0), &[0xd280_0005]); // mov x5, #0
        t(&|a| a.movi(5, 0x1234), &[0xd282_4685]); // mov x5, #0x1234
        t(&|a| a.movi(5, 0x12_0000_5678), &[0xd28a_cf05, 0xf2c0_0245]); // movz x5, #0x5678; movk x5, #0x12, lsl #32
        t(&|a| a.movi(5, u64::MAX), &[0x9280_0005]); // mov x5, #-1
        t(&|a| a.movi(5, -5i64 as u64), &[0x9280_0085]); // mov x5, #-5
        t(&|a| a.movi(5, 0xffff_7fff_1234_ffff), &[0x92bd_b965, 0xf2cf_ffe5]); // movn x5, #0xedcb, lsl #16; movk x5, #0x7fff, lsl #32
        t(&|a| a.movi(5, 0x1111_2222_3333_4444), &[0xd288_8885, 0xf2a6_6665, 0xf2c4_4445, 0xf2e2_2225]); // movz x5, #0x4444; movk x5, #0x3333, lsl #16; movk x5, #0x2222, lsl #32; movk x5, #0x1111, lsl #48
        t(&|a| a.addi(true, false, false, 1, SP, 176), &[0x9102_c3e1]); // add x1, sp, #176
        t(&|a| a.addi(true, true, false, SP, SP, 32), &[0xd100_83ff]); // sub sp, sp, #32
        t(&|a| a.addi(false, true, true, 27, 27, 9), &[0x7100_277b]); // subs w27, w27, #9
        t(&|a| a.addi(true, false, false, 2, 3, 0x5000), &[0x9140_1462]); // add x2, x3, #5, lsl #12
        t(&|a| a.add(true, true, true, ZR, 16, 17, 0), &[0xeb11_021f]); // cmp x16, x17
        t(&|a| a.add(true, false, false, 1, 2, 3, 4), &[0x8b03_1041]); // add x1, x2, x3, lsl #4
        t(&|a| a.add(false, true, false, 1, 2, 3, 0), &[0x4b03_0041]); // sub w1, w2, w3
        t(&|a| a.bits(true, 1, 2, 34, 30), &[0xd362_fc41]); // lsr x1, x2, #34
        t(&|a| a.bits(true, 1, 2, 2, 11), &[0xd342_3041]); // ubfx x1, x2, #2, #11
        t(&|a| a.bits(false, 1, 2, 12, 20), &[0x530c_7c41]); // lsr w1, w2, #12
        t(&|a| a.and(false, 1, 2, 3), &[0x0a03_0041]); // and w1, w2, w3
        t(&|a| a.and(true, 1, 2, 3), &[0x8a03_0041]); // and x1, x2, x3
        t(&|a| a.mul(false, 1, 2, 3), &[0x1b03_7c41]); // mul w1, w2, w3
        t(&|a| a.ldr(true, 1, 28, 256), &[0xf940_8381]); // ldr x1, [x28, #256]
        t(&|a| a.ldr(false, 1, 28, 260), &[0xb941_0781]); // ldr w1, [x28, #260]
        t(&|a| a.ldr(true, 1, 28, -8), &[0xf85f_8381]); // ldur x1, [x28, #-8]
        t(&|a| a.ldr(true, 1, 28, 9), &[0xf840_9381]); // ldur x1, [x28, #9]
        t(&|a| a.str(true, 1, SP, 32760), &[0xf93f_ffe1]); // str x1, [sp, #32760]
        t(&|a| a.str(false, ZR, 28, 4), &[0xb900_079f]); // str wzr, [x28, #4]
        t(&|a| a.mem(true, 0, 1, 2, 5), &[0x3940_1441]); // ldrb w1, [x2, #5]
        t(&|a| a.mem(false, 1, 1, 2, 6), &[0x7900_0c41]); // strh w1, [x2, #6]
        t(&|a| a.mem(true, 4, 1, 2, 272), &[0x3dc0_4441]); // ldr q1, [x2, #272]
        t(&|a| a.mem(false, 4, 31, 2, 8), &[0x3c80_805f]); // stur q31, [x2, #8]
        t(&|a| a.pair(true, false, 19, 20, SP, 16), &[0xa941_53f3]); // ldp x19, x20, [sp, #16]
        t(&|a| a.pair(false, false, 29, 30, SP, -512), &[0xa920_7bfd]); // stp x29, x30, [sp, #-512]
        t(&|a| a.pair(true, true, 8, 9, 28, 1008), &[0xad5f_a788]); // ldp q8, q9, [x28, #1008]
        t(&|a| a.pair(false, true, 8, 9, 28, -1024), &[0xad20_2788]); // stp q8, q9, [x28, #-1024]
        t(&|a| a.br(16), &[0xd61f_0200]); // br x16
        t(&|a| a.blr(17), &[0xd63f_0220]); // blr x17
        t(&|a| a.ret(), &[0xd65f_03c0]); // ret
        t(&|a| a.mrs(3, NZCV), &[0xd53b_4203]); // mrs x3, nzcv
        t(&|a| a.msr(NZCV, 3), &[0xd51b_4203]); // msr nzcv, x3
        t(&|a| a.mrs(3, FPCR), &[0xd53b_4403]); // mrs x3, fpcr
        t(&|a| a.msr(FPCR, 3), &[0xd51b_4403]); // msr fpcr, x3
        t(&|a| a.mrs(3, FPSR), &[0xd53b_4423]); // mrs x3, fpsr
        t(&|a| a.msr(FPSR, 3), &[0xd51b_4423]); // msr fpsr, x3
    }
    #[test]
    fn ways() {
        // over eight instructions, forwards and back
        let l: [(&dyn Fn(&mut Asm) -> usize, u32, u32); 7] = [
            (&|a| a.b_(), 0x1400_0008, 0x17ff_fff8),
            (&|a| a.bl_(), 0x9400_0008, 0x97ff_fff8),
            (&|a| a.bc_(LO), 0x5400_0103, 0x54ff_ff03),
            (&|a| a.cb_(true, false, 5), 0xb400_0105, 0xb4ff_ff05),
            (&|a| a.cb_(false, true, 5), 0x3500_0105, 0x35ff_ff05),
            (&|a| a.tb_(false, 5, 37), 0xb628_0105, 0xb62f_ff05),
            (&|a| a.tb_(true, 5, 3), 0x3718_0105, 0x371f_ff05),
        ];
        for (f, on, back) in l {
            let mut a = Asm::new(0);
            for _ in 0..8 { a.ret(); }
            let p = f(&mut a);
            a.lead(p, p + 32);
            assert_eq!(a.word(p), on);
            // it may be led elsewhere later
            a.lead(p, 0);
            assert_eq!(a.word(p), back);
        }
        let one = |f: &dyn Fn(&mut Asm)| { let mut a = Asm::new(0x1_0000); f(&mut a); a.word(0) };
        assert_eq!(one(&|a| a.b(0x1_1000)), 0x1400_0400);
        assert_eq!(one(&|a| a.bl(0xf000)), 0x97ff_fc00);
        assert_eq!(one(&|a| a.adr(3, 0xfffd)), 0x30ff_ffe3);
        assert_eq!(one(&|a| a.adr(3, 0x10_ffff)), 0x707f_ffe3);
    }
    #[test]
    #[should_panic]
    fn too_far() { jump(0, 1 << 27, false); }
}
