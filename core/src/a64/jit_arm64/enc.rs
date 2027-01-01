//! Minimal ARM64 instruction encoder for the Apple Silicon translator.

// Host register assignment inside translated code:
// x0..=x17  guest x0..=x17 (live across chained blocks)
// x18       reserved by macOS ABI (never touched)
// x19       *mut Cpu
// x20       Pages reservation base (0 if unchecked)
// x21       Pages::entries byte pointer (0 if unchecked)
// x22       Pages::entries length in 4 KiB pages (0 if unchecked)
// x23       remaining instruction budget (left)
// x24..=x26 scratch registers S0, S1, S2
// x27       guest sp (live across chained blocks)
// x28       scratch register S3 (NZCV preservation and 4th temporary)
// x29       host frame pointer
// x30       host link register (used for stub calls)
pub const CPU: u32 = 19;
pub const PBASE: u32 = 20;
pub const PTAB: u32 = 21;
pub const PLEN: u32 = 22;
pub const LEFT: u32 = 23;
pub const S0: u32 = 24;
pub const S1: u32 = 25;
pub const S2: u32 = 26;
pub const GSP: u32 = 27;
pub const S3: u32 = 28;
pub const FP: u32 = 29;
pub const LR: u32 = 30;
pub const XZR: u32 = 31;
pub const HSP: u32 = 31;

#[derive(Default)]
pub struct Asm {
    pub w: Vec<u32>,
}

impl Asm {
    pub fn pos(&self) -> usize { self.w.len() }
    pub fn emit(&mut self, insn: u32) { self.w.push(insn); }
    pub fn nop(&mut self) { self.emit(0xd503_201f); }
    pub fn ret(&mut self) { self.emit(0xd65f_03c0); }
    pub fn br(&mut self, rn: u32) { self.emit(0xd61f_0000 | (rn & 31) << 5); }
    pub fn blr(&mut self, rn: u32) { self.emit(0xd63f_0000 | (rn & 31) << 5); }

    pub fn b(&mut self, rel_words: i32) { self.emit(0x1400_0000 | (rel_words as u32 & 0x03ff_ffff)); }
    pub fn bl(&mut self, rel_words: i32) { self.emit(0x9400_0000 | (rel_words as u32 & 0x03ff_ffff)); }
    pub fn b_cond(&mut self, cond: u32, rel_words: i32) { self.emit(0x5400_0000 | ((rel_words as u32 & 0x7ffff) << 5) | (cond & 15)); }
    pub fn cbz(&mut self, sf: bool, rt: u32, rel_words: i32) { self.emit(((sf as u32) << 31) | 0x3400_0000 | ((rel_words as u32 & 0x7ffff) << 5) | (rt & 31)); }
    pub fn cbnz(&mut self, sf: bool, rt: u32, rel_words: i32) { self.emit(((sf as u32) << 31) | 0x3500_0000 | ((rel_words as u32 & 0x7ffff) << 5) | (rt & 31)); }
    pub fn tbz(&mut self, rt: u32, bit: u32, rel_words: i32) { self.emit(((bit >> 5) << 31) | 0x3600_0000 | ((bit & 31) << 19) | ((rel_words as u32 & 0x3fff) << 5) | (rt & 31)); }
    pub fn tbnz(&mut self, rt: u32, bit: u32, rel_words: i32) { self.emit(((bit >> 5) << 31) | 0x3700_0000 | ((bit & 31) << 19) | ((rel_words as u32 & 0x3fff) << 5) | (rt & 31)); }

    pub fn patch_b(&mut self, at: usize, target: usize) {
        let rel = target as isize - at as isize;
        let op = self.w[at] & 0xfc00_0000;
        self.w[at] = op | ((rel as i32 as u32) & 0x03ff_ffff);
    }
    pub fn patch_cond(&mut self, at: usize, target: usize) {
        let rel = target as isize - at as isize;
        debug_assert!((-0x40000..0x40000).contains(&rel));
        self.w[at] = (self.w[at] & 0xff00_001f) | (((rel as i32 as u32) & 0x7ffff) << 5);
    }
    pub fn patch_tbz(&mut self, at: usize, target: usize) {
        let rel = target as isize - at as isize;
        debug_assert!((-0x2000..0x2000).contains(&rel));
        self.w[at] = (self.w[at] & 0xfff8_001f) | (((rel as i32 as u32) & 0x3fff) << 5);
    }

    pub fn movz(&mut self, rd: u32, imm16: u16, hw: u32) { self.emit(0xd280_0000 | ((hw & 3) << 21) | ((imm16 as u32) << 5) | (rd & 31)); }
    pub fn movk(&mut self, rd: u32, imm16: u16, hw: u32) { self.emit(0xf280_0000 | ((hw & 3) << 21) | ((imm16 as u32) << 5) | (rd & 31)); }
    pub fn mov_imm(&mut self, rd: u32, val: u64) {
        self.movz(rd, val as u16, 0);
        for hw in 1..4u32 {
            let part = (val >> (hw * 16)) as u16;
            if part != 0 { self.movk(rd, part, hw); }
        }
    }
    pub fn mov(&mut self, rd: u32, rm: u32) { self.emit(0xaa00_03e0 | ((rm & 31) << 16) | (rd & 31)); }
    pub fn and_reg(&mut self, rd: u32, rn: u32, rm: u32) { self.emit(0x8a00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)); }

    pub fn add_imm(&mut self, rd: u32, rn: u32, imm12: u32) { self.emit(0x9100_0000 | ((imm12 & 0xfff) << 10) | ((rn & 31) << 5) | (rd & 31)); }
    pub fn sub_imm(&mut self, rd: u32, rn: u32, imm12: u32) { self.emit(0xd100_0000 | ((imm12 & 0xfff) << 10) | ((rn & 31) << 5) | (rd & 31)); }
    pub fn add_reg(&mut self, rd: u32, rn: u32, rm: u32) { self.emit(0x8b00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)); }
    pub fn add_reg_lsl(&mut self, rd: u32, rn: u32, rm: u32, sh: u32) { self.emit(0x8b00_0000 | ((rm & 31) << 16) | ((sh & 63) << 10) | ((rn & 31) << 5) | (rd & 31)); }
    pub fn sub_reg(&mut self, rd: u32, rn: u32, rm: u32) { self.emit(0xcb00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)); }
    pub fn cmp_reg(&mut self, rn: u32, rm: u32) { self.emit(0xeb00_001f | ((rm & 31) << 16) | ((rn & 31) << 5)); }
    pub fn eor_reg(&mut self, rd: u32, rn: u32, rm: u32) { self.emit(0xca00_0000 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rd & 31)); }
    pub fn lsr_imm(&mut self, rd: u32, rn: u32, sh: u32) { self.emit(0xd340_fc00 | ((sh & 63) << 16) | ((rn & 31) << 5) | (rd & 31)); }
    pub fn ubfx(&mut self, rd: u32, rn: u32, lsb: u32, width: u32) { self.emit(0xd340_0000 | ((lsb & 63) << 16) | (((lsb + width - 1) & 63) << 10) | ((rn & 31) << 5) | (rd & 31)); }

    pub fn ldr_u64(&mut self, rt: u32, rn: u32, off_bytes: usize) {
        debug_assert!(off_bytes % 8 == 0 && off_bytes / 8 < 4096);
        self.emit(0xf940_0000 | (((off_bytes / 8) as u32 & 0xfff) << 10) | ((rn & 31) << 5) | (rt & 31));
    }
    pub fn str_u64(&mut self, rt: u32, rn: u32, off_bytes: usize) {
        debug_assert!(off_bytes % 8 == 0 && off_bytes / 8 < 4096);
        self.emit(0xf900_0000 | (((off_bytes / 8) as u32 & 0xfff) << 10) | ((rn & 31) << 5) | (rt & 31));
    }
    pub fn ldr_u32(&mut self, rt: u32, rn: u32, off_bytes: usize) {
        debug_assert!(off_bytes % 4 == 0 && off_bytes / 4 < 4096);
        self.emit(0xb940_0000 | (((off_bytes / 4) as u32 & 0xfff) << 10) | ((rn & 31) << 5) | (rt & 31));
    }
    pub fn str_u32(&mut self, rt: u32, rn: u32, off_bytes: usize) {
        debug_assert!(off_bytes % 4 == 0 && off_bytes / 4 < 4096);
        self.emit(0xb900_0000 | (((off_bytes / 4) as u32 & 0xfff) << 10) | ((rn & 31) << 5) | (rt & 31));
    }
    pub fn ldrb_reg(&mut self, rt: u32, rn: u32, rm: u32) {
        self.emit(0x3860_6800 | ((rm & 31) << 16) | ((rn & 31) << 5) | (rt & 31));
    }

    pub fn ldp_x(&mut self, rt1: u32, rt2: u32, rn: u32, off_bytes: i32) {
        debug_assert!(off_bytes % 8 == 0 && (-64..=63).contains(&(off_bytes / 8)));
        self.emit(0xa940_0000 | (((off_bytes / 8) as u32 & 0x7f) << 15) | ((rt2 & 31) << 10) | ((rn & 31) << 5) | (rt1 & 31));
    }
    pub fn stp_x(&mut self, rt1: u32, rt2: u32, rn: u32, off_bytes: i32) {
        debug_assert!(off_bytes % 8 == 0 && (-64..=63).contains(&(off_bytes / 8)));
        self.emit(0xa900_0000 | (((off_bytes / 8) as u32 & 0x7f) << 15) | ((rt2 & 31) << 10) | ((rn & 31) << 5) | (rt1 & 31));
    }
    pub fn ldp_d(&mut self, rt1: u32, rt2: u32, rn: u32, off_bytes: i32) {
        debug_assert!(off_bytes % 8 == 0 && (-64..=63).contains(&(off_bytes / 8)));
        self.emit(0x6d40_0000 | (((off_bytes / 8) as u32 & 0x7f) << 15) | ((rt2 & 31) << 10) | ((rn & 31) << 5) | (rt1 & 31));
    }
    pub fn stp_d(&mut self, rt1: u32, rt2: u32, rn: u32, off_bytes: i32) {
        debug_assert!(off_bytes % 8 == 0 && (-64..=63).contains(&(off_bytes / 8)));
        self.emit(0x6d00_0000 | (((off_bytes / 8) as u32 & 0x7f) << 15) | ((rt2 & 31) << 10) | ((rn & 31) << 5) | (rt1 & 31));
    }
    pub fn ldp_q(&mut self, rt1: u32, rt2: u32, rn: u32, off_bytes: i32) {
        debug_assert!(off_bytes % 16 == 0 && (-64..=63).contains(&(off_bytes / 16)));
        self.emit(0xad40_0000 | (((off_bytes / 16) as u32 & 0x7f) << 15) | ((rt2 & 31) << 10) | ((rn & 31) << 5) | (rt1 & 31));
    }
    pub fn stp_q(&mut self, rt1: u32, rt2: u32, rn: u32, off_bytes: i32) {
        debug_assert!(off_bytes % 16 == 0 && (-64..=63).contains(&(off_bytes / 16)));
        self.emit(0xad00_0000 | (((off_bytes / 16) as u32 & 0x7f) << 15) | ((rt2 & 31) << 10) | ((rn & 31) << 5) | (rt1 & 31));
    }

    pub fn mrs_nzcv(&mut self, rt: u32) { self.emit(0xd53b_4200 | (rt & 31)); }
    pub fn msr_nzcv(&mut self, rt: u32) { self.emit(0xd51b_4200 | (rt & 31)); }
    pub fn mrs_fpcr(&mut self, rt: u32) { self.emit(0xd53b_4400 | (rt & 31)); }
    pub fn msr_fpcr(&mut self, rt: u32) { self.emit(0xd51b_4400 | (rt & 31)); }
}
