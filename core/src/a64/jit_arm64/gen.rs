//! ARM64-to-ARM64 superblock translator with inline 4 KiB guest page checks.
use super::enc::*;
use crate::a64::cpu::{bitmask, rd, rm, rn, sext, Cpu};
use crate::a64::pages::EXEC;
use std::collections::HashMap;
use std::mem::offset_of;

pub const EXIT_BUDGET: u16 = 0;
pub const EXIT_LINK: u16 = 1;
pub const EXIT_INDIRECT: u16 = 2;
pub const EXIT_STEP: u16 = 3;
pub const EXIT_FAULT: u16 = 4;

/// Maximum guest instructions packed into one translated unit.
const MAX_INSNS: usize = 192;
/// Maximum basic blocks in one translated unit.
const MAX_BLOCKS: usize = 24;

pub struct Stubs {
    pub exit: usize,
    pub mem_check: usize,
    pub indirect: usize,
}

pub struct Unit {
    pub code: Vec<u32>,
    /// Guest PC -> word offset in `code` for every block header in this unit.
    pub entries: Vec<(u64, usize)>,
    /// Guest address ranges covered by this unit (for invalidation).
    pub ranges: Vec<(u64, u64)>,
    /// Word offsets in `code` where a `b` instruction must be rebased to a stub offset.
    pub stub_calls: Vec<(usize, usize)>,
    pub insns: usize,
}

struct ColdMem {
    branches: Vec<usize>,
    resume_at: usize,
    size: u8,
    rights: u8,
    guest_pc: u64,
    rem_on_fault: u32,
    flags_live: bool,
}

struct ColdExit {
    branch_at: usize,
    guest_pc: u64,
    reason: u16,
    restore_budget: u32,
    patch_site: Option<usize>,
}

fn x_off(r: u32) -> usize { offset_of!(Cpu, x) + (r as usize) * 8 }
fn tpidr_off() -> usize { offset_of!(Cpu, tpidr) }
fn site_off() -> usize { offset_of!(Cpu, site) }

/// Read a guest instruction only when it is readable/executable in the guest address space.
fn fetch(cpu: &Cpu, pc: u64) -> Option<u32> {
    if pc & 3 != 0 || !cpu.plain(pc) { return None; }
    if let Some(m) = &cpu.memory {
        if m.check(pc, 4, EXEC).is_err() { return None; }
    }
    Some(unsafe { *(pc as usize as *const u32) })
}

/// Conservative flag liveness within a single basic block: true if NZCV may be read
/// before being completely overwritten.
fn compute_flags_live(insns: &[u32]) -> Vec<bool> {
    let mut live = vec![false; insns.len()];
    // Conservative at block exit: the successor block or interpreter may read NZCV.
    let mut needed = true;
    for k in (0..insns.len()).rev() {
        let i = insns[k];
        // Any memory op can fault and any untranslatable op exits to the interpreter, both exposing NZCV.
        if !can_translate(i) || matches!(i >> 25 & 15, 4 | 6 | 12 | 14) {
            needed = true;
        }
        live[k] = needed;
        if can_translate(i) && writes_all_nzcv(i) && !reads_nzcv(i) {
            needed = false;
        } else if reads_nzcv(i) {
            needed = true;
        }
    }
    live
}

fn writes_all_nzcv(i: u32) -> bool {
    match i >> 25 & 15 {
        8 | 9 => match i >> 23 & 7 {
            2 => i >> 29 & 1 != 0,          // adds/subs imm
            4 => i >> 29 & 3 == 3,          // ands imm
            _ => false,
        },
        5 | 13 => {
            if i >> 28 & 1 == 0 {
                if i >> 24 & 1 == 0 { i >> 29 & 3 == 3 } // ands/bics reg
                else { i >> 29 & 1 != 0 }                 // adds/subs reg/ext
            } else if i >> 24 & 1 == 0 {
                matches!(i >> 21 & 7, 0 | 2) && (i >> 21 & 7 == 2 || (i >> 29 & 1 != 0 && i >> 10 & 63 == 0))
            } else { false }
        }
        _ => false,
    }
}

fn reads_nzcv(i: u32) -> bool {
    match i >> 25 & 15 {
        10 | 11 => i >> 29 == 2 && i >> 25 & 1 == 0, // b.cond
        5 | 13 => i >> 28 & 1 != 0 && i >> 24 & 1 == 0 && matches!(i >> 21 & 7, 0 | 2 | 4), // adc/ccmp/csel
        7 | 15 => {
            // fccmp / fcsel
            (i & 0x5f20_0c00) == 0x1e20_0400 || (i & 0x5f20_0c00) == 0x1e20_0c00
        }
        _ => false,
    }
}

fn is_branch(i: u32) -> bool {
    matches!(i >> 25 & 15, 10 | 11) && match i >> 29 {
        0 | 1 | 4 | 5 => true,
        2 => i >> 25 & 1 == 0,
        6 => i >> 25 & 1 == 1,
        _ => false,
    }
}

fn direct_target(pc: u64, i: u32) -> Option<(u64, bool)> {
    if !matches!(i >> 25 & 15, 10 | 11) { return None; }
    match i >> 29 {
        0 | 4 => Some((pc.wrapping_add(sext((i & 0x03ff_ffff) as u64, 26) << 2), false)), // b / bl
        1 | 5 => {
            let off = if i >> 25 & 1 == 0 { sext((i >> 5 & 0x7ffff) as u64, 19) << 2 } else { sext((i >> 5 & 0x3fff) as u64, 14) << 2 };
            Some((pc.wrapping_add(off), true)) // cbz / cbnz / tbz / tbnz
        }
        2 if i >> 25 & 1 == 0 => Some((pc.wrapping_add(sext((i >> 5 & 0x7ffff) as u64, 19) << 2), true)), // b.cond
        _ => None,
    }
}

/// Discover a small CFG of basic blocks reachable from `entry` within one page window.
fn discover(cpu: &Cpu, entry: u64) -> Vec<(u64, Vec<u32>)> {
    let mut blocks: Vec<(u64, Vec<u32>)> = Vec::new();
    let mut seen: HashMap<u64, usize> = HashMap::new();
    let mut queue: Vec<u64> = vec![entry];
    let mut total = 0usize;

    while let Some(start) = queue.pop() {
        if seen.contains_key(&start) || blocks.len() >= MAX_BLOCKS || total >= MAX_INSNS { continue; }
        let mut pc = start;
        let mut insns = Vec::new();
        while total + insns.len() < MAX_INSNS {
            let Some(i) = fetch(cpu, pc) else { break };
            // Avoid merging across another already-discovered block header.
            if !insns.is_empty() && seen.contains_key(&pc) { break; }
            insns.push(i);
            let next = pc.wrapping_add(4);
            if is_branch(i) {
                if let Some((target, cond)) = direct_target(pc, i) {
                    let is_bl = matches!(i >> 29, 4) && matches!(i >> 25 & 15, 10 | 11);
                    if cond {
                        if !seen.contains_key(&next) && next.abs_diff(entry) < 4096 { queue.push(next); }
                    }
                    if !is_bl && !seen.contains_key(&target) && target.abs_diff(entry) < 4096 {
                        queue.push(target);
                    }
                }
                break;
            }
            if !can_translate(i) { break; }
            pc = next;
        }
        if insns.is_empty() { continue; }
        let idx = blocks.len();
        seen.insert(start, idx);
        total += insns.len();
        blocks.push((start, insns));
    }
    blocks
}

pub fn translate(cpu: &Cpu, entry: u64, stubs: &Stubs, unit_base: usize) -> Option<Unit> {
    let blocks = discover(cpu, entry);
    if blocks.is_empty() { return None; }
    // If the very first instruction cannot be translated, do not emit a useless unit.
    if blocks[0].1.len() == 1 && !can_translate(blocks[0].1[0]) && !is_branch(blocks[0].1[0]) {
        return None;
    }

    let mut a = Asm::default();
    let mut block_off: HashMap<u64, usize> = HashMap::new();
    let mut internal_patches: Vec<(usize, u64, PatchKind)> = Vec::new();
    let mut cold_mems: Vec<ColdMem> = Vec::new();
    let mut cold_exits: Vec<ColdExit> = Vec::new();
    let mut stub_calls: Vec<(usize, usize)> = Vec::new();
    let mut ranges: Vec<(u64, u64)> = Vec::with_capacity(blocks.len());
    let mut total_insns = 0usize;

    let known_headers: HashMap<u64, ()> = blocks.iter().map(|(pc, _)| (*pc, ())).collect();

    for (bstart, insns) in &blocks {
        let bstart = *bstart;
        block_off.insert(bstart, a.pos());
        ranges.push((bstart, bstart.wrapping_add(insns.len() as u64 * 4)));
        total_insns += insns.len();

        let k = insns.len() as u32;
        // Deduct the whole block upfront without touching NZCV; bail out if budget < k.
        a.sub_imm(LEFT, LEFT, k);
        let budget_br = a.pos();
        a.tbnz(LEFT, 63, 0);
        cold_exits.push(ColdExit {
            branch_at: budget_br,
            guest_pc: bstart,
            reason: EXIT_BUDGET,
            restore_budget: k,
            patch_site: None,
        });

        let flags_live = compute_flags_live(insns);
        let mut terminated = false;

        for (j, &i) in insns.iter().enumerate() {
            let pc = bstart.wrapping_add(j as u64 * 4);
            let rem_after = k - (j as u32 + 1);
            let rem_before = k - j as u32;
            let fl = flags_live[j];

            if is_branch(i) {
                emit_branch(
                    &mut a, i, pc, rem_after, &known_headers,
                    &mut internal_patches, &mut cold_exits, &mut stub_calls, stubs,
                );
                terminated = true;
                break;
            }
            if !emit_insn(&mut a, i, pc, fl, rem_before, &mut cold_mems) {
                // Unsupported instruction: restore unused budget including this instruction and step in interpreter.
                let ex = a.pos();
                a.b(0);
                cold_exits.push(ColdExit {
                    branch_at: ex,
                    guest_pc: pc,
                    reason: EXIT_STEP,
                    restore_budget: rem_before,
                    patch_site: None,
                });
                terminated = true;
                break;
            }
        }

        if !terminated {
            let fall = bstart.wrapping_add(insns.len() as u64 * 4);
            if known_headers.contains_key(&fall) {
                let at = a.pos();
                a.b(0);
                internal_patches.push((at, fall, PatchKind::B));
            } else {
                let at = a.pos();
                a.b(0);
                cold_exits.push(ColdExit {
                    branch_at: at,
                    guest_pc: fall,
                    reason: EXIT_LINK,
                    restore_budget: 0,
                    patch_site: Some(at),
                });
            }
        }
    }

    // Patch internal block-to-block branches.
    for (at, target_pc, kind) in internal_patches {
        let dst = block_off[&target_pc];
        match kind {
            PatchKind::B => a.patch_b(at, dst),
            PatchKind::Cond => a.patch_cond(at, dst),
            PatchKind::Tbz => a.patch_tbz(at, dst),
        }
    }

    // Emit cold slow-path memory checks.
    for cm in cold_mems {
        let cold_start = a.pos();
        for br in cm.branches {
            let w = a.w[br];
            if (w & 0x7e00_0000) == 0x3600_0000 {
                a.patch_tbz(br, cold_start);
            } else if (w & 0xff00_0000) == 0x5400_0000 {
                a.patch_cond(br, cold_start);
            } else {
                a.patch_b(br, cold_start);
            }
        }
        // If fast path saved NZCV in S3 before branching here, restore it before calling stub.
        if cm.flags_live { a.msr_nzcv(S3); }
        // Arguments to shared mem_check stub:
        // S0 = guest address (already set)
        // S1 = size | (rights << 8)
        // S2 = guest_pc of this instruction
        // S3 = rem_on_fault (k - j - 1 to add back to LEFT if fault, because faulting insn counts as 1)
        a.movz(S1, (cm.size as u16) | ((cm.rights as u16) << 8), 0);
        a.mov_imm(S2, cm.guest_pc);
        a.movz(S3, cm.rem_on_fault as u16, 0);
        let call_at = a.pos();
        a.bl(0);
        stub_calls.push((call_at, stubs.mem_check));
        let back = a.pos();
        a.b(0);
        a.patch_b(back, cm.resume_at);
    }

    // Emit cold exit stubs.
    for ce in cold_exits {
        let cold_start = a.pos();
        let w = a.w[ce.branch_at];
        if (w & 0x7e00_0000) == 0x3600_0000 {
            a.patch_tbz(ce.branch_at, cold_start);
        } else if (w & 0xff00_0000) == 0x5400_0000 || (w & 0x7e00_0000) == 0x3400_0000 {
            a.patch_cond(ce.branch_at, cold_start);
        } else {
            a.patch_b(ce.branch_at, cold_start);
        }
        if ce.restore_budget != 0 {
            a.add_imm(LEFT, LEFT, ce.restore_budget);
        }
        if let Some(site_word) = ce.patch_site {
            a.mov_imm(S2, (unit_base + site_word * 4) as u64);
            a.str_u64(S2, CPU, site_off());
        } else {
            a.str_u64(XZR, CPU, site_off());
        }
        a.mov_imm(S0, ce.guest_pc);
        a.movz(S1, ce.reason, 0);
        let jmp = a.pos();
        a.b(0);
        stub_calls.push((jmp, stubs.exit));
    }

    let entries = blocks.iter().map(|(pc, _)| (*pc, block_off[pc])).collect();
    Some(Unit { code: a.w, entries, ranges, stub_calls, insns: total_insns })
}

#[derive(Clone, Copy)]
enum PatchKind { B, Cond, Tbz }

fn emit_branch(
    a: &mut Asm,
    i: u32,
    pc: u64,
    rem_after: u32,
    known: &HashMap<u64, ()>,
    internal: &mut Vec<(usize, u64, PatchKind)>,
    exits: &mut Vec<ColdExit>,
    stub_calls: &mut Vec<(usize, usize)>,
    stubs: &Stubs,
) {
    let next = pc.wrapping_add(4);
    match i >> 29 {
        0 | 4 => {
            // b / bl
            let target = pc.wrapping_add(sext((i & 0x03ff_ffff) as u64, 26) << 2);
            if i >> 31 != 0 {
                // bl: write link register (guest x30)
                a.mov_imm(S0, next);
                a.str_u64(S0, CPU, x_off(30));
            }
            if known.contains_key(&target) {
                let at = a.pos();
                a.b(0);
                internal.push((at, target, PatchKind::B));
            } else {
                let at = a.pos();
                a.b(0);
                exits.push(ColdExit { branch_at: at, guest_pc: target, reason: EXIT_LINK, restore_budget: rem_after, patch_site: Some(at) });
            }
        }
        2 if i >> 25 & 1 == 0 => {
            // b.cond
            let target = pc.wrapping_add(sext((i >> 5 & 0x7ffff) as u64, 19) << 2);
            let cond = i & 15;
            emit_cond_branch(a, |a| a.b_cond(cond, 0), PatchKind::Cond, target, next, rem_after, known, internal, exits);
        }
        1 | 5 => {
            let rt = rd(i) as u32;
            let hrt = load_gpr(a, rt, false, S0);
            if i >> 25 & 1 == 0 {
                // cbz / cbnz
                let target = pc.wrapping_add(sext((i >> 5 & 0x7ffff) as u64, 19) << 2);
                let sf = i >> 31 != 0;
                let nz = i >> 24 & 1 != 0;
                emit_cond_branch(
                    a,
                    |a| if nz { a.cbnz(sf, hrt, 0) } else { a.cbz(sf, hrt, 0) },
                    PatchKind::Cond,
                    target, next, rem_after, known, internal, exits,
                );
            } else {
                // tbz / tbnz
                let target = pc.wrapping_add(sext((i >> 5 & 0x3fff) as u64, 14) << 2);
                let bit = (i >> 31 << 5) | (i >> 19 & 31);
                let nz = i >> 24 & 1 != 0;
                emit_cond_branch(
                    a,
                    |a| if nz { a.tbnz(hrt, bit, 0) } else { a.tbz(hrt, bit, 0) },
                    PatchKind::Tbz,
                    target, next, rem_after, known, internal, exits,
                );
            }
        }
        6 => {
            // br / blr / ret
            let op = i >> 21 & 15;
            let target_reg = match op {
                0 | 8 | 1 | 9 => rn(i) as u32,
                2 => if i >> 10 & 63 != 0 { 30 } else { rn(i) as u32 },
                _ => {
                    let at = a.pos();
                    a.b(0);
                    exits.push(ColdExit { branch_at: at, guest_pc: pc, reason: EXIT_STEP, restore_budget: rem_after + 1, patch_site: None });
                    return;
                }
            };
            // Read target BEFORE updating x30 (matters for `blr x30`).
            let hr = load_gpr(a, target_reg, false, S0);
            if hr != S0 { a.mov(S0, hr); }
            if matches!(op, 1 | 9) {
                a.mov_imm(S1, next);
                a.str_u64(S1, CPU, x_off(30));
            }
            if rem_after != 0 { a.add_imm(LEFT, LEFT, rem_after); }
            let jmp = a.pos();
            a.b(0);
            stub_calls.push((jmp, stubs.indirect));
        }
        _ => {
            let at = a.pos();
            a.b(0);
            exits.push(ColdExit { branch_at: at, guest_pc: pc, reason: EXIT_STEP, restore_budget: rem_after + 1, patch_site: None });
        }
    }
}

fn emit_cond_branch(
    a: &mut Asm,
    emit_taken: impl FnOnce(&mut Asm),
    kind: PatchKind,
    target: u64,
    next: u64,
    rem_after: u32,
    known: &HashMap<u64, ()>,
    internal: &mut Vec<(usize, u64, PatchKind)>,
    exits: &mut Vec<ColdExit>,
) {
    let taken_at = a.pos();
    emit_taken(a);
    // Not taken -> fallthrough
    if known.contains_key(&next) {
        let fall_at = a.pos();
        a.b(0);
        internal.push((fall_at, next, PatchKind::B));
    } else {
        let fall_at = a.pos();
        a.b(0);
        exits.push(ColdExit { branch_at: fall_at, guest_pc: next, reason: EXIT_LINK, restore_budget: rem_after, patch_site: Some(fall_at) });
    }
    // Taken branch
    if known.contains_key(&target) {
        internal.push((taken_at, target, kind));
    } else {
        // Jump via a tiny patchable trampoline word so the external target can still be directly linked.
        let taken_tramp = a.pos();
        match kind {
            PatchKind::B => a.patch_b(taken_at, taken_tramp),
            PatchKind::Cond => a.patch_cond(taken_at, taken_tramp),
            PatchKind::Tbz => a.patch_tbz(taken_at, taken_tramp),
        }
        let link_at = a.pos();
        a.b(0);
        exits.push(ColdExit { branch_at: link_at, guest_pc: target, reason: EXIT_LINK, restore_budget: rem_after, patch_site: Some(link_at) });
    }
}

/// Map a guest register to a host register, emitting a load from Cpu if in 18..=30.
fn load_gpr(a: &mut Asm, r: u32, sp_ok: bool, scratch: u32) -> u32 {
    if r < 18 { r }
    else if r == 31 { if sp_ok { GSP } else { XZR } }
    else { a.ldr_u64(scratch, CPU, x_off(r)); scratch }
}

/// Host register to write for a guest destination register; returns `(host_reg, need_store_back)`.
fn dst_gpr(r: u32, sp_ok: bool, scratch: u32) -> (u32, bool) {
    if r < 18 { (r, false) }
    else if r == 31 { (if sp_ok { GSP } else { XZR }, false) }
    else { (scratch, true) }
}

fn store_dst(a: &mut Asm, r: u32, host: u32, need: bool) {
    if need { a.str_u64(host, CPU, x_off(r)); }
}

fn replace_field(insn: u32, shift: u32, reg: u32) -> u32 {
    (insn & !(31 << shift)) | ((reg & 31) << shift)
}

/// Quick check used by CFG discovery to know whether an instruction will stay in JIT.
fn can_translate(i: u32) -> bool {
    match i >> 25 & 15 {
        8 | 9 => match i >> 23 & 7 {
            0 | 1 => true,
            2 => true,
            4 => {
                let sf = i >> 31 != 0;
                let n = i >> 22 & 1;
                (sf || n == 0) && bitmask(n, i >> 16 & 63, i >> 10 & 63).is_some()
            }
            5 => {
                let sf = i >> 31 != 0;
                (i >> 29 & 3) != 1 && (sf || (i >> 21 & 2) == 0)
            }
            6 => {
                let sf = i >> 31 != 0;
                let n = i >> 22 & 1;
                (i >> 29 & 3) != 3 && n == (sf as u32) && (sf || ((i >> 16 & 32) == 0 && (i >> 10 & 32) == 0))
            }
            7 => {
                let sf = i >> 31 != 0;
                (i >> 29 & 3) == 0 && (i >> 21 & 1) == 0 && (i >> 22 & 1) == (sf as u32) && (sf || (i >> 15 & 1) == 0)
            }
            _ => false,
        },
        5 | 13 => {
            let sf = i >> 31 != 0;
            if i >> 28 & 1 == 0 {
                if i >> 24 & 1 == 0 { sf || (i >> 15 & 1) == 0 } // logic_reg
                else if i >> 21 & 1 == 0 { (i >> 22 & 3) != 3 && (sf || (i >> 15 & 1) == 0) } // addsub_reg
                else { (i >> 22 & 3) == 0 && (i >> 10 & 7) <= 4 } // addsub_ext
            } else if i >> 24 & 1 != 0 {
                let op31 = i >> 21 & 7;
                let o0 = i >> 15 & 1;
                let ra = i >> 10 & 31;
                (i >> 29 & 3) == 0 && match op31 {
                    0 => true,
                    1 | 5 => sf,
                    2 | 6 => sf && o0 == 0 && ra == 31,
                    _ => false,
                }
            } else {
                match i >> 21 & 7 {
                    0 => (i >> 10 & 63) == 0, // adc/sbc
                    2 => (i >> 10 & 1) == 0 && (i >> 4 & 1) == 0 && (i >> 29 & 1) == 1, // ccmp/ccmn
                    4 => (i >> 29 & 1) == 0 && (i >> 11 & 1) == 0, // csel/csinc/csinv/csneg
                    6 => if i >> 30 & 1 == 0 {
                        (i >> 29 & 1) == 0 && matches!(i >> 10 & 63, 2 | 3 | 8..=11 | 16..=23)
                            && !(matches!(i >> 10 & 63, 19 | 23) && !sf)
                            && !(matches!(i >> 10 & 63, 16..=18 | 20..=22) && sf)
                    } else {
                        (i >> 29 & 1) == 0 && (i >> 16 & 31) == 0 && matches!(i >> 10 & 63, 0..=5) && (sf || (i >> 10 & 63) != 3)
                    },
                    _ => false,
                }
            }
        }
        4 | 6 | 12 | 14 => can_translate_mem(i),
        10 | 11 => {
            // System hints / tpidr_el0
            (i & 0xffff_ffe0) == 0xd53b_d040 || is_nop_or_barrier(i)
        }
        7 | 15 => can_translate_fp_simd(i),
        _ => false,
    }
}

fn is_nop_or_barrier(i: u32) -> bool {
    // NOP, YIELD, WFE, WFI, SEV, SEVL, BTI, DMB, DSB, ISB
    (i & 0xffff_f01f) == 0xd503_201f || (i & 0xffff_f09f) == 0xd503_309f
}

fn can_translate_mem(i: u32) -> bool {
    let v = i >> 26 & 1 != 0;
    match i >> 28 & 3 {
        1 if i >> 24 & 1 == 0 => {
            // ldr literal
            (i >> 30) <= 2
        }
        2 => {
            // ldp / stp (GPR or FP)
            let mode = i >> 23 & 3;
            let opc = i >> 30;
            let load = i >> 22 & 1 != 0;
            if v && load && (i & 31) == (i >> 10 & 31) { return false; }
            if mode == 0 { // ldnp/stnp
                if v { opc <= 2 } else { opc == 0 || opc == 2 }
            } else {
                if v { opc <= 2 } else { opc == 0 || opc == 2 || (opc == 1 && load) }
            }
        }
        3 => {
            let valid_size_opc = if v {
                matches!((i >> 30, i >> 22 & 3), (0..=3, 0 | 1) | (0, 2 | 3))
            } else {
                !matches!((i >> 30, i >> 22 & 3), (2, 3) | (3, 3))
            };
            if !valid_size_opc { return false; }
            if i >> 24 & 1 != 0 { true } // uimm
            else if i >> 21 & 1 != 0 { (i >> 10 & 3) == 2 && matches!(i >> 13 & 7, 2 | 3 | 6 | 7) } // regoff
            else { true } // imm9 (unscaled/pre/post/unprivileged)
        }
        _ => false,
    }
}

fn can_translate_fp_simd(i: u32) -> bool {
    // Scalar FP operations (float32 / float64) that map 1:1 to Apple Silicon hardware:
    // - 1-source: fmov, fabs, fneg, fsqrt, fcvt, frint* (ty in 0..=1)
    // - 2-source: fmul, fdiv, fadd, fsub, fmax, fmin, fmaxnm, fminnm, fnmul
    // - 3-source: fmadd, fmsub, fnmadd, fnmsub
    // - fcmp / fcmpe / fccmp / fcsel / fmov (imm)
    // - GPR <-> FP: fmov / scvtf / ucvtf / fcvt*s / fcvt*u
    if (i >> 28 & 1) == 0 {
        // Advanced SIMD
        // 3-same integer / float (add, sub, mul, mla, mls, and, orr, eor, bsl, cm*, shl, fadd, fsub, fmul, fmla, etc.)
        // Only allow well-defined 2-reg/3-reg vector ops that touch ONLY v0..=v31 (no GPR, no memory).
        if (i & 0x9f20_0400) == 0x0e20_0400 {
            let q = i >> 30 & 1;
            let u = i >> 29 & 1;
            let sz = i >> 22 & 3;
            let op = i >> 11 & 31;
            // Integer 3-same: reject unallocated 1D (q==0 && sz==3) and per-op unallocated size/sign combinations.
            if op <= 23 {
                if q == 0 && sz == 3 && op != 3 { return false; }
                return match op {
                    3 => true, // bitwise ops (AND/BIC/ORR/ORN/EOR/BSL/BIT/BIF) use sz as op selector
                    0 | 2 | 4 | 12..=15 | 18 | 20 | 21 => sz < 3,
                    19 => sz < 3 && (u == 0 || sz == 0), // MUL (u=0, sz<3) / PMUL (u=1, sz==0)
                    22 => sz == 1 || sz == 2,            // SQDMULH / SQRDMULH
                    23 => u == 0 && sz < 3,              // ADDP (u=0, sz<3)
                    _ => true,
                };
            }
            // Float 3-same (sz bit 0 selects f32/f64, bit 1 is a).
            if matches!(op, 0x18..=0x1f) && !(sz & 1 == 1 && q == 0) {
                let a = sz >> 1;
                return match (u, a, op) {
                    (0, 0, 0x18 | 0x19 | 0x1a | 0x1b | 0x1e | 0x1f) => true,
                    (0, 1, 0x18 | 0x19 | 0x1a | 0x1e | 0x1f) => true,
                    (1, 0, 0x1a | 0x1b | 0x1c | 0x1e | 0x1f) => true,
                    (1, 1, 0x1a | 0x1c | 0x1e) => true,
                    _ => false,
                };
            }
        }
        // SIMD permute (uzp1/2, zip1/2, trn1/2)
        if (i & 0xbf20_8c00) == 0x0e00_0800 {
            let sz = i >> 22 & 3;
            let op = i >> 12 & 7;
            return matches!(op, 1 | 2 | 3 | 5 | 6 | 7) && (sz < 3 || (i >> 30 & 1) != 0);
        }
        // SIMD ext
        if (i & 0xbfe0_8400) == 0x2e00_0000 {
            let imm4 = i >> 11 & 15;
            return (i >> 30 & 1) != 0 || imm4 < 8;
        }
        return false;
    }
    // Scalar FP (bit 28 == 1, bit 31 == 0 or 1 for gpr-fp)
    let ty = i >> 22 & 3;
    if (i & 0x5f20_0000) == 0x1e20_0000 {
        if ty > 1 { return false; } // skip fp16 scalar (may vary)
        if (i >> 31) == 0 && (i >> 29 & 1) == 0 {
            // 1-source
            if (i & 0x0020_fc00) == 0x0020_4000 {
                let op = i >> 15 & 63;
                return matches!(op, 0..=5 | 8..=12 | 14 | 15) && !(op == 4 && ty == 0) && !(op == 5 && ty == 1);
            }
            // 2-source
            if (i & 0x0020_0c00) == 0x0020_0800 {
                return (i >> 12 & 15) <= 8;
            }
            // fcmp
            if (i & 0x0020_fc07) == 0x0020_2000 {
                return true;
            }
            // fcsel
            if (i & 0x0020_0c00) == 0x0020_0c00 {
                return true;
            }
            // fccmp / fccmpe
            if (i & 0x0020_0c00) == 0x0020_0400 {
                return true;
            }
            // fmov imm
            if (i & 0x0020_1fe0) == 0x0020_1000 {
                return true;
            }
        }
        // GPR <-> FP conversions & fmov (int)
        if (i >> 29 & 1) == 0 && (i & 0x0020_fc00) == 0x0020_0000 {
            let sf = i >> 31 != 0;
            let rmode = i >> 19 & 3;
            let op = i >> 16 & 7;
            return match (rmode, op) {
                (0, 6 | 7) => (ty == 0 && !sf) || (ty == 1 && sf), // fmov w<->s, x<->d
                (0, 2 | 3) => true,                                // scvtf / ucvtf
                (_, 0 | 1) | (0, 4 | 5) => true,                   // fcvt*s / fcvt*u
                _ => false,
            };
        }
    }
    // 3-source FP (fmadd/fmsub/fnmadd/fnmsub)
    if (i & 0xff00_0000) == 0x1f00_0000 && ty <= 1 {
        return true;
    }
    false
}

/// Emit one non-branch guest instruction. Returns false if it should fall back to interpreter.
fn emit_insn(a: &mut Asm, i: u32, pc: u64, flags_live: bool, rem_before: u32, cold_mems: &mut Vec<ColdMem>) -> bool {
    if !can_translate(i) { return false; }
    match i >> 25 & 15 {
        8 | 9 => emit_dp_imm(a, i, pc),
        5 | 13 => emit_dp_reg(a, i),
        4 | 6 | 12 | 14 => emit_mem(a, i, pc, flags_live, rem_before, cold_mems),
        10 | 11 => {
            if (i & 0xffff_ffe0) == 0xd53b_d040 {
                let d = rd(i) as u32;
                let (hd, st) = dst_gpr(d, false, S0);
                if hd != XZR {
                    a.ldr_u64(hd, CPU, tpidr_off());
                    store_dst(a, d, hd, st);
                }
                true
            } else if is_nop_or_barrier(i) {
                if (i & 0xffff_f09f) == 0xd503_309f { a.emit(i); } else { a.nop(); }
                true
            } else {
                false
            }
        }
        7 | 15 => emit_fp_simd(a, i),
        _ => false,
    }
}

fn emit_dp_imm(a: &mut Asm, i: u32, pc: u64) -> bool {
    match i >> 23 & 7 {
        0 | 1 => {
            // adr / adrp
            let imm = sext(((i >> 5 & 0x7ffff) << 2 | (i >> 29 & 3)) as u64, 21);
            let val = if i >> 31 != 0 { (pc & !0xfff).wrapping_add(imm << 12) } else { pc.wrapping_add(imm) };
            let d = rd(i) as u32;
            let (hd, st) = dst_gpr(d, false, S0);
            if hd != XZR {
                a.mov_imm(hd, val);
                store_dst(a, d, hd, st);
            }
            true
        }
        2 => {
            // add / adds / sub / subs (imm)
            let s = i >> 29 & 1 != 0;
            let n = rn(i) as u32;
            let d = rd(i) as u32;
            let hn = load_gpr(a, n, true, S0);
            let (hd, st) = dst_gpr(d, !s, S1);
            let mut w = replace_field(i, 5, hn);
            w = replace_field(w, 0, hd);
            a.emit(w);
            store_dst(a, d, hd, st);
            true
        }
        4 => {
            // logic imm
            let op = i >> 29 & 3;
            let n = rn(i) as u32;
            let d = rd(i) as u32;
            let hn = load_gpr(a, n, false, S0);
            let (hd, st) = dst_gpr(d, op != 3, S1);
            let mut w = replace_field(i, 5, hn);
            w = replace_field(w, 0, hd);
            a.emit(w);
            store_dst(a, d, hd, st);
            true
        }
        5 => {
            // movn / movz / movk
            let d = rd(i) as u32;
            let is_movk = (i >> 29 & 3) == 3;
            let (hd, st) = dst_gpr(d, false, S0);
            if is_movk && st { a.ldr_u64(hd, CPU, x_off(d)); }
            a.emit(replace_field(i, 0, hd));
            store_dst(a, d, hd, st);
            true
        }
        6 => {
            // sbfm / bfm / ubfm
            let n = rn(i) as u32;
            let d = rd(i) as u32;
            let is_bfm = (i >> 29 & 3) == 1;
            let hn = load_gpr(a, n, false, S0);
            let (hd, st) = dst_gpr(d, false, S1);
            if is_bfm && st { a.ldr_u64(hd, CPU, x_off(d)); }
            let mut w = replace_field(i, 5, hn);
            w = replace_field(w, 0, hd);
            a.emit(w);
            store_dst(a, d, hd, st);
            true
        }
        7 => {
            // extr
            let n = rn(i) as u32;
            let m = rm(i) as u32;
            let d = rd(i) as u32;
            let hn = load_gpr(a, n, false, S0);
            let hm = load_gpr(a, m, false, S1);
            let (hd, st) = dst_gpr(d, false, S2);
            let mut w = replace_field(i, 5, hn);
            w = replace_field(w, 16, hm);
            w = replace_field(w, 0, hd);
            a.emit(w);
            store_dst(a, d, hd, st);
            true
        }
        _ => false,
    }
}

fn emit_dp_reg(a: &mut Asm, i: u32) -> bool {
    if i >> 28 & 1 == 0 {
        let is_ext = (i >> 24 & 1 != 0) && (i >> 21 & 1 != 0);
        let rn_sp = is_ext;
        let rd_sp = is_ext && (i >> 29 & 1 == 0);
        let n = rn(i) as u32;
        let m = rm(i) as u32;
        let d = rd(i) as u32;
        let hn = load_gpr(a, n, rn_sp, S0);
        let hm = load_gpr(a, m, false, S1);
        let (hd, st) = dst_gpr(d, rd_sp, S2);
        let mut w = replace_field(i, 5, hn);
        w = replace_field(w, 16, hm);
        w = replace_field(w, 0, hd);
        a.emit(w);
        store_dst(a, d, hd, st);
        return true;
    }
    if i >> 24 & 1 != 0 {
        // dp3: madd/msub/smaddl/umaddl/smulh/umulh
        let n = rn(i) as u32;
        let m = rm(i) as u32;
        let ra = (i >> 10 & 31) as u32;
        let d = rd(i) as u32;
        let hn = load_gpr(a, n, false, S0);
        let hm = load_gpr(a, m, false, S1);
        let ha = load_gpr(a, ra, false, S2);
        let (hd, st) = dst_gpr(d, false, S0);
        let mut w = replace_field(i, 5, hn);
        w = replace_field(w, 16, hm);
        w = replace_field(w, 10, ha);
        w = replace_field(w, 0, hd);
        a.emit(w);
        store_dst(a, d, hd, st);
        return true;
    }
    match i >> 21 & 7 {
        0 | 4 => {
            // adc/sbc, csel/csinc/csinv/csneg
            let n = rn(i) as u32;
            let m = rm(i) as u32;
            let d = rd(i) as u32;
            let hn = load_gpr(a, n, false, S0);
            let hm = load_gpr(a, m, false, S1);
            let (hd, st) = dst_gpr(d, false, S2);
            let mut w = replace_field(i, 5, hn);
            w = replace_field(w, 16, hm);
            w = replace_field(w, 0, hd);
            a.emit(w);
            store_dst(a, d, hd, st);
            true
        }
        2 => {
            // ccmp / ccmn (reg or imm)
            let n = rn(i) as u32;
            let hn = load_gpr(a, n, false, S0);
            let mut w = replace_field(i, 5, hn);
            if i >> 11 & 1 == 0 {
                let m = rm(i) as u32;
                let hm = load_gpr(a, m, false, S1);
                w = replace_field(w, 16, hm);
            }
            a.emit(w);
            true
        }
        6 => {
            if i >> 30 & 1 == 0 {
                // dp2
                let n = rn(i) as u32;
                let m = rm(i) as u32;
                let d = rd(i) as u32;
                let hn = load_gpr(a, n, false, S0);
                let hm = load_gpr(a, m, false, S1);
                let (hd, st) = dst_gpr(d, false, S2);
                let mut w = replace_field(i, 5, hn);
                w = replace_field(w, 16, hm);
                w = replace_field(w, 0, hd);
                a.emit(w);
                store_dst(a, d, hd, st);
            } else {
                // dp1
                let n = rn(i) as u32;
                let d = rd(i) as u32;
                let hn = load_gpr(a, n, false, S0);
                let (hd, st) = dst_gpr(d, false, S1);
                let mut w = replace_field(i, 5, hn);
                w = replace_field(w, 0, hd);
                a.emit(w);
                store_dst(a, d, hd, st);
            }
            true
        }
        _ => false,
    }
}

fn emit_fp_simd(a: &mut Asm, i: u32) -> bool {
    // GPR <-> FP conversion or move: remap the GPR operand when it lies in 18..=30.
    if (i & 0x5f20_fc00) == 0x1e20_0000 {
        let rmode = i >> 19 & 3;
        let op = i >> 16 & 7;
        let gpr_is_src = matches!((rmode, op), (0, 2 | 3 | 7));
        if gpr_is_src {
            let n = rn(i) as u32;
            let hn = load_gpr(a, n, false, S0);
            a.emit(replace_field(i, 5, hn));
        } else {
            let d = rd(i) as u32;
            let (hd, st) = dst_gpr(d, false, S0);
            a.emit(replace_field(i, 0, hd));
            store_dst(a, d, hd, st);
        }
        return true;
    }
    // Pure V-register FP / SIMD instruction: v0..=v31 map 1:1 to host v0..=v31.
    a.emit(i);
    true
}

/// Emit inline 4 KiB guest page-table fast-path check for address in `S0`.
/// Preserves `S0` (the effective address) and host NZCV (when `flags_live`).
fn emit_mem_check(
    a: &mut Asm,
    size: u8,
    write: bool,
    flags_live: bool,
    guest_pc: u64,
    rem_before: u32,
    cold_mems: &mut Vec<ColdMem>,
) {
    let rights: u8 = if write { 2 } else { 1 };
    let bit: u32 = if write { 1 } else { 0 };
    let rem_on_fault = rem_before.saturating_sub(1);

    if flags_live { a.mrs_nzcv(S3); }

    let mut miss_branches = Vec::with_capacity(4);

    // 1. Cross-page check for multi-byte accesses (zero flag clobber).
    if size > 1 {
        a.add_imm(S1, S0, (size - 1) as u32);
        a.eor_reg(S1, S1, S0);
        miss_branches.push(a.pos());
        a.tbnz(S1, 12, 0);
    }

    // 2. Index into Pages reservation: idx = (addr - PBASE) >> 12; must be < PLEN.
    a.sub_reg(S1, S0, PBASE);
    a.lsr_imm(S2, S1, 12);
    a.cmp_reg(S2, PLEN);
    miss_branches.push(a.pos());
    a.b_cond(2 /* HS */, 0);

    // 3. Load guest page permission byte: READ/WRITE bit must be 1, PAST (bit 6) must be 0.
    a.ldrb_reg(S1, PTAB, S2);
    miss_branches.push(a.pos());
    a.tbz(S1, bit, 0);
    miss_branches.push(a.pos());
    a.tbnz(S1, 6, 0);

    if flags_live { a.msr_nzcv(S3); }
    let resume_at = a.pos();

    cold_mems.push(ColdMem {
        branches: miss_branches,
        resume_at,
        size,
        rights,
        guest_pc,
        rem_on_fault,
        flags_live,
    });
}

fn emit_add_signed(a: &mut Asm, dst: u32, src: u32, off: i64) {
    if off == 0 {
        if dst != src { a.mov(dst, src); }
    } else if off > 0 && off < 4096 {
        a.add_imm(dst, src, off as u32);
    } else if off < 0 && -off < 4096 {
        a.sub_imm(dst, src, (-off) as u32);
    } else {
        let tmp = if src == S1 { S2 } else { S1 };
        a.mov_imm(tmp, off as u64);
        a.add_reg(dst, src, tmp);
    }
}

fn emit_mem(a: &mut Asm, i: u32, pc: u64, flags_live: bool, rem_before: u32, cold_mems: &mut Vec<ColdMem>) -> bool {
    let v = i >> 26 & 1 != 0;
    match i >> 28 & 3 {
        1 => {
            // LDR (literal)
            let off = sext((i >> 5 & 0x7ffff) as u64, 19) << 2;
            let ea = pc.wrapping_add(off);
            let opc = i >> 30;
            let size: u8 = if v { 4u8 << opc } else if opc == 1 { 8 } else { 4 };
            a.mov_imm(S0, ea);
            emit_mem_check(a, size, false, flags_live, pc, rem_before, cold_mems);
            let t = rd(i) as u32;
            if v {
                // Emit unsigned-offset FP ldr [S0, #0]
                let insn = match opc {
                    0 => 0xbd40_0000, // ldr St, [S0]
                    1 => 0xfd40_0000, // ldr Dt, [S0]
                    2 => 0x3dc0_0000, // ldr Qt, [S0]
                    _ => return false,
                };
                a.emit(insn | (S0 << 5) | t);
            } else {
                let (ht, st) = dst_gpr(t, false, S1);
                let insn = match opc {
                    0 => 0xb940_0000, // ldr Wt, [S0]
                    1 => 0xf940_0000, // ldr Xt, [S0]
                    2 => 0xb980_0000, // ldrsw Xt, [S0]
                    _ => return false,
                };
                a.emit(insn | (S0 << 5) | ht);
                store_dst(a, t, ht, st);
            }
            true
        }
        2 => {
            // LDP / STP / LDPSW / LDNP / STNP
            let opc = i >> 30;
            let load = i >> 22 & 1 != 0;
            let mode = i >> 23 & 3; // 0: non-temporal, 1: post, 2: signed offset, 3: pre
            let scale = if v { 4u64 << opc } else { 4u64 << (opc >> 1) };
            let off = (sext((i >> 15 & 0x7f) as u64, 7) as i64) * (scale as i64);
            let n = rn(i) as u32;
            let hn = load_gpr(a, n, true, S1);
            if mode == 1 {
                a.mov(S0, hn);
            } else {
                emit_add_signed(a, S0, hn, off);
            }
            emit_mem_check(a, (scale * 2) as u8, !load, flags_live, pc, rem_before, cold_mems);
            let t1 = rd(i) as u32;
            let t2 = (i >> 10 & 31) as u32;
            if v {
                // Re-encode as signed-offset [S0, #0]
                let base_op = (i & 0xffc0_0000) & !(3 << 23) | (2 << 23);
                a.emit(base_op | (t2 << 10) | (S0 << 5) | t1);
            } else if load {
                let (ht1, st1) = dst_gpr(t1, false, S1);
                let (ht2, st2) = dst_gpr(t2, false, S2);
                let (r1, r2) = if ht1 == ht2 { (S1, S2) } else { (ht1, ht2) };
                let base_op = (i & 0xffc0_0000) & !(3 << 23) | (2 << 23);
                a.emit(base_op | (r2 << 10) | (S0 << 5) | r1);
                if ht1 != XZR && r1 != ht1 { a.mov(ht1, r1); }
                if ht2 != XZR && r2 != ht2 { a.mov(ht2, r2); }
                store_dst(a, t1, ht1, st1);
                store_dst(a, t2, ht2, st2);
            } else {
                let ht1 = load_gpr(a, t1, false, S1);
                let ht2 = load_gpr(a, t2, false, S2);
                let base_op = (i & 0xffc0_0000) & !(3 << 23) | (2 << 23);
                a.emit(base_op | (ht2 << 10) | (S0 << 5) | ht1);
            }
            if mode == 1 || mode == 3 {
                // Writeback base register AFTER successful access
                let (wd, st) = dst_gpr(n, true, S1);
                if mode == 3 {
                    if wd != S0 { a.mov(wd, S0); }
                } else {
                    emit_add_signed(a, wd, S0, off);
                }
                store_dst(a, n, wd, st);
            }
            true
        }
        3 => {
            let sz_bits = i >> 30;
            let opc = i >> 22 & 3;
            // Prefetch (prfm) is a no-op.
            if !v && sz_bits == 3 && opc == 2 {
                a.nop();
                return true;
            }
            let write = if v { (opc & 1) == 0 } else { opc == 0 };
            let byte_size: u8 = if v && (opc & 2) != 0 { 16 } else { 1u8 << sz_bits };
            let n = rn(i) as u32;
            let hn = load_gpr(a, n, true, S1);

            let mut wb_off: Option<(bool, i64)> = None; // (is_pre, off)
            if i >> 24 & 1 != 0 {
                // Unsigned immediate
                let scale = if v && (opc & 2) != 0 { 4 } else { sz_bits };
                let off = ((i >> 10 & 0xfff) as i64) << scale;
                emit_add_signed(a, S0, hn, off);
            } else if i >> 21 & 1 != 0 {
                // Register offset [rn, rm, extend/shift]
                let m = rm(i) as u32;
                let hm = load_gpr(a, m, false, S2);
                let opt = i >> 13 & 7;
                let scale = if i >> 12 & 1 != 0 { if v && (opc & 2) != 0 { 4 } else { sz_bits } } else { 0 };
                // Emit `add S0, hn, hm, <opt> #<scale>` using ADD (extended register)
                let add_ext = 0x8b20_0000 | (hm << 16) | (opt << 13) | (scale << 10) | (hn << 5) | S0;
                a.emit(add_ext);
            } else {
                // Signed 9-bit immediate (unscaled / pre-index / post-index)
                let off = sext((i >> 12 & 0x1ff) as u64, 9) as i64;
                let mode = i >> 10 & 3;
                if mode == 1 {
                    a.mov(S0, hn);
                    wb_off = Some((false, off));
                } else {
                    emit_add_signed(a, S0, hn, off);
                    if mode == 3 { wb_off = Some((true, off)); }
                }
            }

            emit_mem_check(a, byte_size, write, flags_live, pc, rem_before, cold_mems);

            // Re-encode access as unsigned-offset [S0, #0]
            let uimm_op = (sz_bits << 30) | 0x3900_0000 | ((v as u32) << 26) | (opc << 22) | (S0 << 5);
            let t = rd(i) as u32;
            if v {
                a.emit(uimm_op | t);
            } else if write {
                let ht = load_gpr(a, t, false, S1);
                a.emit(uimm_op | ht);
            } else {
                let (ht, st) = dst_gpr(t, false, S1);
                a.emit(uimm_op | ht);
                store_dst(a, t, ht, st);
            }

            if let Some((is_pre, off)) = wb_off {
                let (wd, st) = dst_gpr(n, true, S1);
                if is_pre {
                    if wd != S0 { a.mov(wd, S0); }
                } else {
                    emit_add_signed(a, wd, S0, off);
                }
                store_dst(a, n, wd, st);
            }
            true
        }
        _ => false,
    }
}
