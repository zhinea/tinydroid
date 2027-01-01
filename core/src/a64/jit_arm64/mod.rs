//! ARM64-to-ARM64 translating JIT for Apple Silicon.
//!
//! Guest ARM64 code cannot run directly on macOS because 16 KiB host pages cannot enforce
//! Android's 4 KiB guest page permissions or Tinydroid's cooperative instruction budgets.
//! Hot guest blocks are translated into host ARM64 instructions with inline 4 KiB page-table
//! checks and exact fallback to the interpreter for unsupported or faulting instructions.
mod enc;
mod gen;

use super::cpu::{Cpu, Stop};
use enc::*;
use gen::*;
use std::collections::HashMap;
use std::mem::offset_of;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// Executable MAP_JIT buffer supplied by the macOS host.
#[derive(Clone, Copy)]
pub struct Space {
    pub rx: usize,
    pub len: usize,
    pub write: fn(bool),
    pub sync: fn(usize, usize),
    pub drop: fn(usize, usize, bool),
}

/// First 16 KiB (one Apple Silicon host page) holds shared trampoline and slow-path stubs so page drops never touch them.
const FIXED: usize = 16 * 1024;
/// Worst-case size reserved before compiling a single unit.
const MAX_UNIT_BYTES: usize = 64 * 1024;
/// Default code cache size (3 MiB, 32 MiB in game mode).
const ROOM: usize = 3 << 20;
const GAME_ROOM: usize = 32 << 20;
/// Executions before a block is considered hot enough to translate.
const OFTEN: u32 = 16;
const NEAR_LEN: usize = 1024;
const MAX_COUNTS: usize = 16384;

#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub units: u64,
    pub insns: u64,
    pub bytes: u64,
    pub flushes: u64,
    pub trips: u64,
    pub links: u64,
    pub faults: u64,
}

struct Region {
    ranges: Vec<(u64, u64)>,
    dead: bool,
}

struct Jit {
    s: Space,
    top: usize,
    high: usize,
    enter: usize,
    stubs: Stubs,
    entries: HashMap<u64, usize>,
    near: Box<[[u64; 2]; NEAR_LEN]>,
    counts: HashMap<u64, u32>,
    regions: Vec<Region>,
    often: u32,
    stats: Stats,
}

static mut JIT: Option<Box<Jit>> = None;
static mut OFFER: Option<fn(usize, bool, usize) -> Result<(), &'static str>> = None;
static mut WHY: Option<&'static str> = None;
static GAME: AtomicBool = AtomicBool::new(false);
static HELD: AtomicUsize = AtomicUsize::new(0);
#[cfg(test)]
static JIT_GUARD: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[allow(static_mut_refs)]
fn jit() -> Option<&'static mut Jit> { unsafe { JIT.as_mut().map(|j| j.as_mut()) } }

pub fn offer(f: fn(usize, bool, usize) -> Result<(), &'static str>) {
    unsafe { OFFER = Some(f); }
}

pub fn game(on: bool) {
    GAME.store(on, Relaxed);
}

pub fn why() -> Option<&'static str> {
    unsafe { WHY }
}

pub fn held() -> usize {
    HELD.load(Relaxed)
}

pub fn many() -> bool { false }

/// Lazily initialize the JIT buffer on first use if the host offered one.
#[allow(static_mut_refs)]
pub fn on() -> bool {
    if unsafe { JIT.is_some() } { return true; }
    let Some(f) = (unsafe { OFFER.take() }) else { return false };
    let len = if GAME.load(Relaxed) { GAME_ROOM } else { ROOM };
    if let Err(e) = f(len, false, 0) {
        unsafe { WHY = Some(e); }
        return false;
    }
    unsafe { JIT.is_some() }
}

pub fn provide(s: Space, _less: bool) {
    #[cfg(test)]
    let _g = JIT_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    if s.rx == 0 || s.len < FIXED + MAX_UNIT_BYTES { return; }
    let (stub_words, enter_off, stubs) = build_stubs();
    assert!(stub_words.len() * 4 <= FIXED);
    write_words(&s, s.rx, &stub_words);
    let enter = s.rx + enter_off * 4;
    let stubs = Stubs {
        exit: s.rx + stubs.exit * 4,
        mem_check: s.rx + stubs.mem_check * 4,
        indirect: s.rx + stubs.indirect * 4,
    };
    #[cfg(feature = "trace")]
    let often = std::env::var("TINYDROID_JIT_HOT")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(OFTEN);
    #[cfg(not(feature = "trace"))]
    let often = OFTEN;
    let j = Jit {
        s,
        top: FIXED,
        high: FIXED,
        enter,
        stubs,
        entries: HashMap::new(),
        near: Box::new([[0; 2]; NEAR_LEN]),
        counts: HashMap::new(),
        regions: Vec::new(),
        often,
        stats: Stats::default(),
    };
    HELD.store(FIXED, Relaxed);
    unsafe { JIT = Some(Box::new(j)); }
}

/// Slow-path memory permission check invoked from translated code when the inline
/// 4 KiB reservation table misses (file views, malloc blocks, direct buffers, cross-page, or fault).
extern "C" fn jit_check(cpu: *mut Cpu, addr: u64, size: u64, rights: u64) -> u64 {
    let cpu = unsafe { &mut *cpu };
    if cpu.bad(addr) { return 1; }
    if let Some(m) = &cpu.memory {
        if let Err(p) = m.check(addr, size as usize, rights as u8) {
            cpu.stop = Some(Stop::Fault(p));
            return 1;
        }
    }
    0
}

fn write_words(s: &Space, dst_addr: usize, words: &[u32]) {
    if words.is_empty() { return; }
    (s.write)(true);
    unsafe {
        std::ptr::copy_nonoverlapping(words.as_ptr(), dst_addr as *mut u32, words.len());
    }
    (s.write)(false);
    (s.sync)(dst_addr, words.len() * 4);
}

fn build_stubs() -> (Vec<u32>, usize, Stubs) {
    let mut a = Asm::default();
    let x_off = offset_of!(Cpu, x);
    let sp_off = offset_of!(Cpu, sp);
    let v_off = offset_of!(Cpu, v);
    let pc_off = offset_of!(Cpu, pc);
    let left_off = offset_of!(Cpu, left);
    let mx_off = offset_of!(Cpu, mx);
    let fpcr_off = offset_of!(Cpu, fpcr);
    let near_off = offset_of!(Cpu, near);
    let site_off = offset_of!(Cpu, site);

    // ---- enter_jit(x0=cpu, x1=entry, x2=pbase, x3=ptab, x4=plen, x5=left) -> u64 ----
    let enter = a.pos();
    a.sub_imm(HSP, HSP, 176);
    a.stp_x(19, 20, HSP, 0);
    a.stp_x(21, 22, HSP, 16);
    a.stp_x(23, 24, HSP, 32);
    a.stp_x(25, 26, HSP, 48);
    a.stp_x(27, 28, HSP, 64);
    a.stp_x(FP, LR, HSP, 80);
    a.stp_d(8, 9, HSP, 96);
    a.stp_d(10, 11, HSP, 112);
    a.stp_d(12, 13, HSP, 128);
    a.stp_d(14, 15, HSP, 144);
    a.mrs_fpcr(S0);
    a.str_u64(S0, HSP, 160);

    a.mov(CPU, 0);
    a.mov(S0, 1);
    a.mov(PBASE, 2);
    a.mov(PTAB, 3);
    a.mov(PLEN, 4);
    a.mov(LEFT, 5);

    a.ldr_u32(S1, CPU, fpcr_off);
    // Keep only DN, FZ and RMode bits modeled by fpu.rs so Apple Silicon FEAT_AFP/FZ16 bits cannot diverge.
    a.mov_imm(S2, 0x03c0_0000);
    a.and_reg(S1, S1, S2);
    a.msr_fpcr(S1);
    a.ldr_u32(S1, CPU, mx_off);
    a.msr_nzcv(S1);
    for k in 0..16u32 {
        a.ldp_q(k * 2, k * 2 + 1, CPU, (v_off + (k as usize) * 32) as i32);
    }
    a.ldr_u64(GSP, CPU, sp_off);
    for k in 0..9u32 {
        a.ldp_x(k * 2, k * 2 + 1, CPU, (x_off + (k as usize) * 16) as i32);
    }
    a.br(S0);

    // ---- exit_stub (S0 = next guest_pc, S1 = reason) ----
    let exit = a.pos();
    for k in 0..9u32 {
        a.stp_x(k * 2, k * 2 + 1, CPU, (x_off + (k as usize) * 16) as i32);
    }
    a.str_u64(GSP, CPU, sp_off);
    for k in 0..16u32 {
        a.stp_q(k * 2, k * 2 + 1, CPU, (v_off + (k as usize) * 32) as i32);
    }
    a.mrs_nzcv(S2);
    a.str_u32(S2, CPU, mx_off);
    a.str_u32(LEFT, CPU, left_off);
    a.str_u64(S0, CPU, pc_off);
    a.mov(0, S1);

    a.ldr_u64(S0, HSP, 160);
    a.msr_fpcr(S0);
    a.ldp_d(8, 9, HSP, 96);
    a.ldp_d(10, 11, HSP, 112);
    a.ldp_d(12, 13, HSP, 128);
    a.ldp_d(14, 15, HSP, 144);
    a.ldp_x(19, 20, HSP, 0);
    a.ldp_x(21, 22, HSP, 16);
    a.ldp_x(23, 24, HSP, 32);
    a.ldp_x(25, 26, HSP, 48);
    a.ldp_x(27, 28, HSP, 64);
    a.ldp_x(FP, LR, HSP, 80);
    a.add_imm(HSP, HSP, 176);
    a.ret();

    // ---- mem_check_stub (called via bl; S0=addr, S1=size|(rights<<8), S2=guest_pc, S3=rem_on_fault) ----
    let mem_check = a.pos();
    a.sub_imm(HSP, HSP, 672);
    for k in 0..9u32 {
        a.stp_x(k * 2, k * 2 + 1, HSP, (k as i32) * 16);
    }
    a.mrs_nzcv(0);
    a.stp_x(LR, 0, HSP, 144);
    for k in 0..16u32 {
        a.stp_q(k * 2, k * 2 + 1, HSP, 160 + (k as i32) * 32);
    }
    a.mov(0, CPU);
    a.mov(1, S0);
    a.ubfx(2, S1, 0, 8);
    a.ubfx(3, S1, 8, 8);
    a.mov_imm(S1, jit_check as *const () as usize as u64);
    a.blr(S1);
    a.mov(S1, 0);
    for k in 0..16u32 {
        a.ldp_q(k * 2, k * 2 + 1, HSP, 160 + (k as i32) * 32);
    }
    a.ldp_x(LR, 0, HSP, 144);
    a.msr_nzcv(0);
    for k in 0..9u32 {
        a.ldp_x(k * 2, k * 2 + 1, HSP, (k as i32) * 16);
    }
    a.add_imm(HSP, HSP, 672);
    let fault_br = a.pos();
    a.cbnz(true, S1, 0);
    a.ret();
    let fault_path = a.pos();
    a.patch_cond(fault_br, fault_path);
    a.add_reg(LEFT, LEFT, S3);
    a.mov(S0, S2);
    a.movz(S1, EXIT_FAULT, 0);
    let to_exit = a.pos();
    a.b(0);
    a.patch_b(to_exit, exit);

    // ---- indirect_stub (jumped via b; S0 = target guest_pc) ----
    let indirect = a.pos();
    a.mrs_nzcv(S3);
    a.ldr_u64(S1, CPU, near_off);
    let m1 = a.pos();
    a.cbz(true, S1, 0);
    a.ubfx(S2, S0, 2, 10);
    a.add_reg_lsl(S1, S1, S2, 4);
    a.ldp_x(S1, S2, S1, 0);
    a.cmp_reg(S1, S0);
    let m2 = a.pos();
    a.b_cond(1 /* NE */, 0);
    let m3 = a.pos();
    a.cbz(true, S2, 0);
    a.msr_nzcv(S3);
    a.br(S2);
    let miss = a.pos();
    a.patch_cond(m1, miss);
    a.patch_cond(m2, miss);
    a.patch_cond(m3, miss);
    a.msr_nzcv(S3);
    a.str_u64(XZR, CPU, site_off);
    a.movz(S1, EXIT_INDIRECT, 0);
    let to_exit2 = a.pos();
    a.b(0);
    a.patch_b(to_exit2, exit);

    (a.w, enter, Stubs { exit, mem_check, indirect })
}

impl Jit {
    fn flush(&mut self) {
        self.entries.clear();
        self.counts.clear();
        self.near.fill([0, 0]);
        self.regions.clear();
        let old = self.high;
        self.top = FIXED;
        self.high = FIXED;
        self.stats.flushes += 1;
        if old > FIXED {
            (self.s.drop)(FIXED, old - FIXED, true);
        }
        HELD.store(FIXED, Relaxed);
    }

    fn invalidate(&mut self, a: u64, n: u64) {
        if self.regions.is_empty() || n == 0 { return; }
        let hi = a.saturating_add(n);
        let mut hit = false;
        for r in &mut self.regions {
            if r.dead { continue; }
            if r.ranges.iter().any(|&(lo, end)| lo < hi && a < end) {
                r.dead = true;
                hit = true;
            }
        }
        if hit {
            // Reclaim cleanly by flushing all cross-unit direct links that might point into dead regions.
            self.flush();
        }
    }

    fn ensure_compiled(&mut self, cpu: &Cpu, pc: u64) -> Option<usize> {
        if let Some(&addr) = self.entries.get(&pc) {
            return Some(addr);
        }
        if self.top + MAX_UNIT_BYTES > self.s.len {
            self.flush();
        }
        let unit_base = self.s.rx + self.top;
        let mut unit = translate(cpu, pc, &self.stubs, unit_base)?;
        let bytes = unit.code.len() * 4;
        if self.top + bytes > self.s.len {
            self.flush();
            let unit_base = self.s.rx + self.top;
            unit = translate(cpu, pc, &self.stubs, unit_base)?;
            if self.top + unit.code.len() * 4 > self.s.len { return None; }
        }
        let unit_base = self.s.rx + self.top;
        // Resolve calls/branches to shared stubs now that unit_base is fixed.
        for &(at_word, stub_addr) in &unit.stub_calls {
            let from_addr = unit_base + at_word * 4;
            let rel_words = (stub_addr as isize - from_addr as isize) >> 2;
            let op = unit.code[at_word] & 0xfc00_0000;
            unit.code[at_word] = op | ((rel_words as i32 as u32) & 0x03ff_ffff);
        }
        let bytes = unit.code.len() * 4;
        write_words(&self.s, unit_base, &unit.code);
        self.top += bytes;
        self.high = self.high.max(self.top);
        HELD.store(self.high, Relaxed);

        let mut entry_addr = None;
        for (gpc, off_word) in unit.entries {
            let haddr = unit_base + off_word * 4;
            self.entries.insert(gpc, haddr);
            let slot = ((gpc >> 2) & (NEAR_LEN as u64 - 1)) as usize;
            self.near[slot] = [gpc, haddr as u64];
            if gpc == pc { entry_addr = Some(haddr); }
        }
        self.regions.push(Region { ranges: unit.ranges, dead: false });
        self.stats.units += 1;
        self.stats.insns += unit.insns as u64;
        self.stats.bytes += bytes as u64;
        entry_addr
    }

    fn link_site(&mut self, site_addr: usize, target_addr: usize) {
        if site_addr < self.s.rx + FIXED || site_addr + 4 > self.s.rx + self.top { return; }
        let rel_words = (target_addr as isize - site_addr as isize) >> 2;
        if !(-0x0200_0000..0x0200_0000).contains(&rel_words) { return; }
        let insn = 0x1400_0000 | ((rel_words as i32 as u32) & 0x03ff_ffff);
        write_words(&self.s, site_addr, &[insn]);
        self.stats.links += 1;
    }

    fn run(&mut self, cpu: &mut Cpu, n: u32) -> (Stop, u32) {
        let mut left = n;
        let enter_fn: extern "C" fn(*mut Cpu, usize, u64, *const u8, u64, i64) -> u64 =
            unsafe { std::mem::transmute(self.enter) };

        while left > 0 {
            let pc = cpu.pc;
            let host_entry = if let Some(&addr) = self.entries.get(&pc) {
                Some(addr)
            } else {
                if self.counts.len() >= MAX_COUNTS { self.counts.clear(); }
                let count = self.counts.entry(pc).or_insert(0);
                *count = count.saturating_add(1);
                if *count >= self.often {
                    self.counts.remove(&pc);
                    self.ensure_compiled(cpu, pc)
                } else {
                    None
                }
            };

            let Some(mut entry) = host_entry else {
                let (stop, used) = cpu.walk(left);
                left = left.saturating_sub(used);
                if stop != Stop::Budget { return (stop, n - left); }
                continue;
            };

            loop {
                let (pbase, ptab, plen) = match &cpu.memory {
                    Some(m) => m.raw_table(),
                    None => (0, std::ptr::null(), 0),
                };
                cpu.mx = cpu.nzcv();
                cpu.near = self.near.as_ptr() as u64;
                cpu.site = 0;
                cpu.stop = None;
                self.stats.trips += 1;
                let step = left.min(i32::MAX as u32);
                let reason = enter_fn(cpu as *mut Cpu, entry, pbase, ptab, plen as u64, step as i64) as u16;
                cpu.set_nzcv(cpu.mx);
                cpu.x[31] = 0;
                let rem = cpu.left.max(0) as u32;
                left = left.saturating_sub(step.saturating_sub(rem));

                match reason {
                    EXIT_BUDGET => {
                        if left == 0 { return (Stop::Budget, n); }
                        // Remaining budget is smaller than the next basic block: finish exactly in interpreter.
                        let (stop, used) = cpu.interpret(left);
                        left = left.saturating_sub(used);
                        return (stop, n - left);
                    }
                    EXIT_FAULT => {
                        self.stats.faults += 1;
                        let stop = cpu.stop.take().unwrap_or(Stop::Fault(cpu.pc));
                        return (stop, n - left);
                    }
                    EXIT_STEP => {
                        if left == 0 { return (Stop::Budget, n); }
                        let (stop, used) = cpu.interpret(1);
                        left = left.saturating_sub(used);
                        if stop != Stop::Budget { return (stop, n - left); }
                        break;
                    }
                    EXIT_LINK => {
                        let site = cpu.site as usize;
                        let target_pc = cpu.pc;
                        if left == 0 { return (Stop::Budget, n); }
                        let flushes = self.stats.flushes;
                        if let Some(target_addr) = self.ensure_compiled(cpu, target_pc) {
                            if site != 0 && self.stats.flushes == flushes { self.link_site(site, target_addr); }
                            entry = target_addr;
                            continue;
                        }
                        break;
                    }
                    EXIT_INDIRECT => {
                        let target_pc = cpu.pc;
                        if left == 0 { return (Stop::Budget, n); }
                        if let Some(&target_addr) = self.entries.get(&target_pc) {
                            let slot = ((target_pc >> 2) & (NEAR_LEN as u64 - 1)) as usize;
                            self.near[slot] = [target_pc, target_addr as u64];
                            entry = target_addr;
                            continue;
                        }
                        break;
                    }
                    _ => break,
                }
            }
        }
        (Stop::Budget, n - left)
    }
}

pub fn run(c: &mut Cpu, n: u32) -> (Stop, u32) {
    #[cfg(test)]
    let _g = JIT_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    match jit() {
        Some(j) => j.run(c, n),
        None => c.interpret(n),
    }
}

pub fn invalidate(a: u64, n: u64) {
    #[cfg(test)]
    let _g = JIT_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(j) = jit() { j.invalidate(a, n); }
}

pub fn report() -> String {
    #[cfg(test)]
    let _g = JIT_GUARD.lock().unwrap_or_else(|e| e.into_inner());
    match jit() {
        Some(j) => format!(
            "arm64 jit: {} units, {} insns, {} KiB code, {} trips, {} links, {} flushes, {} faults",
            j.stats.units, j.stats.insns, j.high >> 10, j.stats.trips, j.stats.links, j.stats.flushes, j.stats.faults
        ),
        None => format!("arm64 jit: off ({})", why().unwrap_or("not offered")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a64::pages::{Pages, PAGE, READ, WRITE, EXEC};
    use std::alloc::{alloc_zeroed, dealloc, Layout};
    use std::ffi::c_void;
    use std::rc::Rc;

    extern "C" {
        fn mmap(a: *mut u8, n: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut u8;
        fn pthread_jit_write_protect_np(enabled: i32);
        fn sys_icache_invalidate(start: *mut c_void, len: usize);
    }

    static TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn ensure_test_jit() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| {
            let len = 4 << 20;
            // PROT_READ|PROT_WRITE|PROT_EXEC = 7, MAP_PRIVATE|MAP_ANON|MAP_JIT = 0x1802
            let p = unsafe { mmap(std::ptr::null_mut(), len, 7, 0x1802, -1, 0) };
            assert_ne!(p as isize, -1, "MAP_JIT failed in core test");
            fn w(on: bool) { unsafe { pthread_jit_write_protect_np(if on { 0 } else { 1 }); } }
            fn s(a: usize, n: usize) { if n != 0 { unsafe { sys_icache_invalidate(a as *mut c_void, n); } } }
            fn d(_: usize, _: usize, _: bool) {}
            provide(Space { rx: p as usize, len, write: w, sync: s, drop: d }, false);
            if let Some(j) = jit() { j.often = 1; }
        });
    }

    fn guest_space(pages: usize) -> Rc<Pages> {
        fn lay(n: usize) -> Layout { Layout::from_size_align(n, PAGE * 4).unwrap() }
        unsafe fn rel(p: *mut u8, n: usize) { dealloc(p, lay(n)); }
        let n = pages * PAGE;
        unsafe { Pages::new(alloc_zeroed(lay(n)), n, rel).unwrap() }
    }

    fn run_both(code: &[u32], setup: impl Fn(&mut Cpu, &Rc<Pages>, u64), budget: u32) -> (Cpu, (Stop, u32)) {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ensure_test_jit();
        let bytes: Vec<u8> = code.iter().flat_map(|w| w.to_le_bytes()).collect();

        let m_i = guest_space(8);
        let base_i = m_i.map(0, PAGE, READ | EXEC, &bytes).unwrap();
        let data_i = m_i.map(base_i + PAGE as u64, 4 * PAGE, READ | WRITE, &[]).unwrap();
        let mut ci = Cpu::default();
        ci.memory = Some(m_i.clone());
        ci.pc = base_i;
        ci.sp = data_i + 2 * PAGE as u64;
        setup(&mut ci, &m_i, data_i);
        let ri = ci.interpret(budget);

        let m_j = guest_space(8);
        let base_j = m_j.map(0, PAGE, READ | EXEC, &bytes).unwrap();
        let data_j = m_j.map(base_j + PAGE as u64, 4 * PAGE, READ | WRITE, &[]).unwrap();
        let mut cj = Cpu::default();
        cj.memory = Some(m_j.clone());
        cj.pc = base_j;
        cj.sp = data_j + 2 * PAGE as u64;
        setup(&mut cj, &m_j, data_j);
        let rj = run(&mut cj, budget);

        assert_eq!(ri.1, rj.1, "instruction count mismatch");
        match (ri.0, rj.0) {
            (Stop::Fault(ai), Stop::Fault(aj)) => {
                assert!(
                    ai == aj || ai.wrapping_sub(data_i) == aj.wrapping_sub(data_j) || ai.wrapping_sub(base_i) == aj.wrapping_sub(base_j),
                    "fault mismatch: {ai:#x} vs {aj:#x}"
                );
            }
            (si, sj) => assert_eq!(si, sj, "stop reason mismatch"),
        }
        assert!(
            ci.pc == cj.pc || ci.pc.wrapping_sub(base_i) == cj.pc.wrapping_sub(base_j),
            "pc mismatch: {:#x} vs {:#x}", ci.pc, cj.pc
        );
        assert_eq!(ci.sp.wrapping_sub(data_i), cj.sp.wrapping_sub(data_j), "sp mismatch");
        for r in 0..32 {
            if ci.x[r] != cj.x[r] {
                let di = ci.x[r].wrapping_sub(data_i);
                let dj = cj.x[r].wrapping_sub(data_j);
                let bi = ci.x[r].wrapping_sub(base_i);
                let bj = cj.x[r].wrapping_sub(base_j);
                assert!(di == dj || bi == bj, "x[{r}] mismatch: interp={:#x} jit={:#x}", ci.x[r], cj.x[r]);
            }
        }
        assert_eq!(ci.v, cj.v, "vector registers mismatch");
        assert_eq!((ci.n, ci.z, ci.c, ci.vf), (cj.n, cj.z, cj.c, cj.vf), "NZCV mismatch");

        let mut mem_i = vec![0u8; 2 * PAGE];
        let mut mem_j = vec![0u8; 2 * PAGE];
        m_i.read(data_i, &mut mem_i).unwrap();
        m_j.read(data_j, &mut mem_j).unwrap();
        assert_eq!(mem_i, mem_j, "guest data memory mismatch");
        (cj, rj)
    }

    #[test]
    fn loop_and_high_registers_match_interpreter() {
        // Test loop, high callee-saved registers (x19..x22, x29, x30), stack pair ops, and exact budget.
        let code = [
            0xa9bf_7bfd, // stp x29, x30, [sp, #-16]!
            0x9100_03fd, // mov x29, sp
            0xaa00_03f3, // mov x19, x0
            0xd280_0014, // mov x20, #0
            // loop:
            0x8b13_0294, // add x20, x20, x19
            0xf100_0673, // subs x19, x19, #1
            0x54ff_ffc1, // b.ne loop (-2 insns)
            0xaa14_03e0, // mov x0, x20
            0xa8c1_7bfd, // ldp x29, x30, [sp], #16
            0xd65f_03c0, // ret
        ];
        let (cj, rj) = run_both(&code, |c, _, _| { c.x[0] = 100; c.x[30] = 0; }, 1000);
        assert_eq!(cj.x[0], 5050);
        assert_eq!(rj.0, Stop::Fault(0)); // fetching at pc=0 after ret
    }

    #[test]
    fn read_only_and_cross_page_store_fault_identically() {
        // str x0, [x1]; ret
        let code = [0xf900_0020, 0xd65f_03c0];
        // 1. Read-only page fault
        run_both(&code, |c, m, data| {
            m.protect(data, PAGE, READ).unwrap();
            c.x[0] = 0x1234_5678_9abc_def0;
            c.x[1] = data;
        }, 10);
        // 2. Cross-page store where second page is read-only must fault without partial write
        run_both(&code, |c, m, data| {
            m.protect(data + PAGE as u64, PAGE, READ).unwrap();
            c.x[0] = 0xdead_beef_cafe_babe;
            c.x[1] = data + PAGE as u64 - 4;
        }, 10);
    }

    #[test]
    fn flags_preserved_across_memory_ops_and_fp_simd() {
        let code = [
            0xd280_00a0, // mov x0, #5
            0xd280_00a1, // mov x1, #5
            0xeb01_001f, // cmp x0, x1  (Z=1, C=1)
            0xf900_0040, // str x0, [x2] (must NOT clobber NZCV!)
            0xf940_0043, // ldr x3, [x2] (must NOT clobber NZCV!)
            0x9a80_0064, // csel x4, x3, x0, eq
            0x9e62_0000, // scvtf d0, x0
            0x1e60_2801, // fadd d1, d0, d0
            0x4ea0_8402, // add v2.4s, v0.4s, v0.4s
            0xd65f_03c0, // ret
        ];
        let (cj, _) = run_both(&code, |c, _, data| { c.x[2] = data; c.x[30] = 0; }, 20);
        assert_eq!(f64::from_bits(cj.v[1][0]), 10.0);
    }

    #[test]
    fn bl_ret_and_slow_path_block_memory_match_interpreter() {
        // Call subroutine that writes to a malloc block (outside main reservation -> slow path!) and returns.
        // 0: bl +4 (to insn 4)
        // 1: add x0, x0, #1
        // 2: mov x1, #0
        // 3: svc #0
        // 4: str x0, [x1]
        // 5: ldr x0, [x1]
        // 6: ret
        let code = [
            0x9400_0004, // bl +4
            0x9100_0400, // add x0, x0, #1
            0xd280_0001, // mov x1, #0
            0xd400_0001, // svc #0
            0xf900_0020, // str x0, [x1]
            0xf940_0020, // ldr x0, [x1]
            0xd65f_03c0, // ret
        ];
        let (cj, rj) = run_both(&code, |c, m, _| {
            let blk = m.alloc(64, 16);
            c.x[0] = 41;
            c.x[1] = blk;
        }, 50);
        assert_eq!(cj.x[0], 42);
        assert_eq!(rj.0, Stop::Svc);
    }

    #[test]
    fn jit_benchmark_loop_and_memory() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ensure_test_jit();
        // Loop with memory load + add + store + decrement: tests inline 4 KiB page check speed!
        // 0: ldr x2, [x1]
        // 1: add x2, x2, #1
        // 2: str x2, [x1]
        // 3: subs x0, x0, #1
        // 4: b.ne -4
        // 5: svc #0
        let code = [
            0xf940_0022u32, // ldr x2, [x1]
            0x9100_0442,    // add x2, x2, #1
            0xf900_0022,    // str x2, [x1]
            0xf100_0400,    // subs x0, x0, #1
            0x54ff_ff81,    // b.ne -4
            0xd400_0001,    // svc #0
        ];
        let bytes: Vec<u8> = code.iter().flat_map(|w| w.to_le_bytes()).collect();
        let m = guest_space(4);
        let base = m.map(0, PAGE, READ | EXEC, &bytes).unwrap();
        let data = m.map(base + PAGE as u64, PAGE, READ | WRITE, &[]).unwrap();
        let iters = 2_000_000u64;
        let budget = (iters * 5 + 1) as u32;

        let mut ci = Cpu::default();
        ci.memory = Some(m.clone());
        ci.pc = base;
        ci.x[0] = iters;
        ci.x[1] = data;
        let t0 = std::time::Instant::now();
        let ri = ci.interpret(budget);
        let dt_interp = t0.elapsed();

        m.write(data, &0u64.to_le_bytes()).unwrap();
        let mut cj = Cpu::default();
        cj.memory = Some(m.clone());
        cj.pc = base;
        cj.x[0] = iters;
        cj.x[1] = data;
        let t1 = std::time::Instant::now();
        let rj = run(&mut cj, budget);
        let dt_jit = t1.elapsed();

        assert_eq!(ri, (Stop::Svc, budget));
        assert_eq!(rj, (Stop::Svc, budget));
        assert_eq!(ci.x[2], iters);
        assert_eq!(cj.x[2], iters);
        let speedup = dt_interp.as_secs_f64() / dt_jit.as_secs_f64();
        eprintln!("JIT memory+ALU loop ({iters} iters): interp={:.2}ms, jit={:.2}ms, speedup={speedup:.1}x", dt_interp.as_secs_f64() * 1000.0, dt_jit.as_secs_f64() * 1000.0);
        assert!(speedup > 2.0, "expected JIT speedup > 2x, got {speedup:.2}x");
    }

    #[test]
    fn jit_invalidates_when_code_page_changes() {
        let _guard = TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        ensure_test_jit();
        let m = guest_space(4);
        let code1 = [0xd280_0140u32, 0xd400_0001]; // mov x0, #10; svc #0
        let code2 = [0xd280_0280u32, 0xd400_0001]; // mov x0, #20; svc #0
        let b1: Vec<u8> = code1.iter().flat_map(|w| w.to_le_bytes()).collect();
        let b2: Vec<u8> = code2.iter().flat_map(|w| w.to_le_bytes()).collect();
        let base = m.map(0, PAGE, READ | EXEC, &b1).unwrap();
        let mut c = Cpu::default();
        c.memory = Some(m.clone());
        c.pc = base;
        assert_eq!(run(&mut c, 10), (Stop::Svc, 2));
        assert_eq!(c.x[0], 10);
        // Overwrite the same guest page with different code: Pages::map must invalidate JIT!
        m.map(base, PAGE, READ | EXEC, &b2).unwrap();
        c.pc = base;
        assert_eq!(run(&mut c, 10), (Stop::Svc, 2));
        assert_eq!(c.x[0], 20);
    }

    #[test]
    fn randomized_alu_and_memory_differential_fuzz() {
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut next = || -> u64 {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..40 {
            let mut code = Vec::new();
            for _ in 0..24 {
                let rd = (next() % 28) as u32;
                let rn = (next() % 28) as u32;
                let rm = (next() % 28) as u32;
                let imm = (next() & 0xfff) as u32;
                let insn = match next() % 8 {
                    0 => 0x9100_0000 | (imm << 10) | (rn << 5) | rd,             // add imm
                    1 => 0xf100_0000 | (imm << 10) | (rn << 5) | rd,             // subs imm
                    2 => 0x8b00_0000 | (rm << 16) | (rn << 5) | rd,              // add reg
                    3 => 0xca00_0000 | (rm << 16) | (rn << 5) | rd,              // eor reg
                    4 => 0x9b00_7c00 | (rm << 16) | (rn << 5) | rd,              // mul
                    5 => 0x9a80_0000 | (((next() & 15) as u32) << 12) | (rm << 16) | (rn << 5) | rd, // csel
                    6 => 0xf900_0000 | ((((next() % 16) as u32) & 0xfff) << 10) | (31 << 5) | rd,    // str x, [sp, #off]
                    _ => 0xf940_0000 | ((((next() % 16) as u32) & 0xfff) << 10) | (31 << 5) | rd,    // ldr x, [sp, #off]
                };
                code.push(insn);
            }
            code.push(0xd400_0001); // svc #0 to stop cleanly
            let s = next();
            run_both(&code, move |c, _, _| {
                let mut x = s;
                for r in 0..28 {
                    x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
                    c.x[r] = x;
                }
            }, 100);
        }
    }
}
