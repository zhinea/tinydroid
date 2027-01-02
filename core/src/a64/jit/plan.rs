//! What belongs to a unit, before there is any code for it: its blocks, the flags that somebody needs, and the registers
//! that get one of this machine. The same for all processors that something is translated for (gen.rs).
use super::info::{info, Info, K};

/// No register of this machine
pub const NOH: u8 = 0xff;
/// What the translator may ask about the program: how often a block was reached, and the words of the code.
pub trait Look { fn count(&self, pc: u64) -> u32; fn word(&mut self, pc: u64) -> Option<u32>; /* is this one better left to the interpreter? */ fn odd(&self, _pc: u64) -> bool { false } }
const MOST: usize = 384;
/// `S`: what the back end wants to remember about a place where a block starts
pub struct Block<S> { /* flags needed by whom its ways out lead to */ pub ask: [u8; 2], pub pc: u64, pub at: usize, pub n: usize, pub w: u32, /* where the last instruction leads: elsewhere, and to what follows */ pub to: [Option<usize>; 2], pub canon: bool, pub head: u32, pub entry: bool, /* flags somebody still needs at its start */ pub need: u8, pub dirty: (u64, u32), /* registers that must hold what the guest has in them when it starts */ pub live: (u64, u32), /* general registers that somebody may read after it */ pub out: u32, pub state: S, pub lab: usize }
pub struct Ins { pub i: u32, pub f: Info }
pub struct Plan<S> { pub ins: Vec<Ins>, pub bl: Vec<Block<S>>, pub map: [u8; 32], pub vmap: [u8; 32], pub lo: u64, clean: S }

impl<S: Copy> Plan<S> {
    /// `hosts`: the registers of this machine that there are, general ones and vectors. `clean`: what is remembered about a place that is reached in several ways
    pub fn new(entry: u64, look: &mut dyn Look, all: bool, greedy: bool, hosts: (&[u8], &[u8]), clean: S) -> Option<Plan<S>> {
        let mut p = Plan { ins: vec![], bl: vec![], map: [NOH; 32], vmap: [NOH; 32], lo: 0, clean };
        p.find(entry, look, all)?;
        p.flags(look);
        p.choose(greedy, hosts);
        p.afterwards();
        Some(p)
    }
    /// Collect the blocks that belong to the unit.
    fn find(&mut self, entry: u64, look: &mut dyn Look, all: bool) -> Option<()> {
        use std::collections::BTreeMap;
        let mut m: BTreeMap<u64, Ins> = BTreeMap::new();
        let mut start: std::collections::BTreeSet<u64> = [entry].into();
        let mut again = std::collections::BTreeSet::new();
        let mut work = vec![entry];
        // a way is part of it if it has been taken before
        while let Some(p) = work.pop() {
            let mut pc = p;
            loop {
                if m.contains_key(&pc) || m.len() >= MOST { break; }
                let i = match look.word(pc) { Some(i) => i, None => { if pc == entry { return None; } break } };
                let mut f = info(i, pc);
                if look.odd(pc) { f.slow = true; }
                m.insert(pc, Ins { i, f });
                let next = pc + 4;
                let near = |t: u64| (t.wrapping_sub(entry) as i64).unsigned_abs() < 65536;
                match f.k {
                    K::Op => pc = next,
                    K::Stop => { if look.count(next) > 0 { again.insert(next); work.push(next); } break; }
                    K::Jump(t) => { if near(t) && (look.count(t) > 0 || all) { start.insert(t); work.push(t); } break; }
                    K::Cond(t) => {
                        if near(t) && (look.count(t) > 0 || all) { start.insert(t); work.push(t); }
                        start.insert(next);
                        if look.count(next) > 0 || all { pc = next } else { break }
                    }
                    K::Call(_) => { if look.count(next) > 0 || all { start.insert(next); again.insert(next); work.push(next); } break; }
                    K::Ind => break,
                }
            }
        }
        self.lo = *m.keys().next()?;
        // cut it into blocks, in the order of their addresses
        let mut last: Option<u64> = None;
        for (pc, x) in m {
            let cut = match last { Some(p) => p + 4 != pc || start.contains(&pc) || again.contains(&pc) || !matches!(self.ins.last().unwrap().f.k, K::Op), None => true };
            if cut { self.bl.push(Block { ask: [0; 2], pc, at: self.ins.len(), n: 0, w: 1, to: [None; 2], canon: false, head: 0, entry: pc == entry || again.contains(&pc), need: 0, dirty: (0, 0), live: (0, 0), out: !0, state: self.clean, lab: 0 }); }
            self.bl.last_mut().unwrap().n += 1;
            self.ins.push(x);
            last = Some(pc);
        }
        // how often, compared with the first
        let top = look.count(entry).max(1);
        for b in &mut self.bl { b.w = (look.count(b.pc) as u64 * 48 / top as u64).clamp(1, 255) as u32; }
        let at: std::collections::HashMap<u64, usize> = self.bl.iter().enumerate().map(|(k, b)| (b.pc, k)).collect();
        let mut preds = vec![0u32; self.bl.len()];
        for k in 0..self.bl.len() {
            let b = &self.bl[k];
            let end = b.pc + b.n as u64 * 4;
            let to = match self.ins[b.at + b.n - 1].f.k { K::Op => [None, at.get(&end).copied()], K::Jump(t) => [at.get(&t).copied(), None], K::Cond(t) => [at.get(&t).copied(), at.get(&end).copied()], _ => [None, None] };
            self.bl[k].to = to;
            for t in to.into_iter().flatten() {
                preds[t] += 1;
                // backwards: a loop, whose turns are counted at its start
                if t <= k { let len: u32 = self.bl[t..=k].iter().map(|b| b.n as u32).sum(); self.bl[t].head = self.bl[t].head.max(len.min(120)); self.bl[t].canon = true; }
            }
        }
        for (k, b) in self.bl.iter_mut().enumerate() {
            if preds[k] != 1 || b.entry { b.canon = true; }
            // a slice ends at the start of a loop, and that is where the next one begins
            if b.head != 0 { b.entry = true; }
        }
        Some(())
    }
    /// Which flags are needed where? Outside of the unit all of them, unless what follows there sets them first.
    fn flags(&mut self, look: &mut dyn Look) {
        let mut seen: Vec<(u64, u8)> = vec![];
        let mut ask = |t: u64, look: &mut dyn Look| -> u8 {
            if let Some(x) = seen.iter().find(|x| x.0 == t) { return x.1; }
            let (mut pc, mut left, mut need) = (t, 15u8, 0u8);
            for _ in 0..24 {
                let i = match look.word(pc) { Some(i) => i, None => { need |= left; left = 0; break } };
                let f = info(i, pc);
                need |= f.fr & left;
                left &= !f.fw;
                if left == 0 { break; }
                match f.k { K::Op => pc += 4, K::Jump(t) => pc = t, _ => break }
            }
            seen.push((t, need | left));
            need | left
        };
        let n = self.bl.len();
        for k in 0..n {
            let b = &self.bl[k];
            let end = b.pc + b.n as u64 * 4;
            let mut way = |w: usize, t: u64| if b.to[w].is_none() { ask(t, look) } else { 0 };
            self.bl[k].ask = match self.ins[b.at + b.n - 1].f.k { K::Op => [0, way(1, end)], K::Jump(t) | K::Call(Some(t)) => [way(0, t), 0], K::Cond(t) => [way(0, t), way(1, end)], _ => [15, 0] };
        }
        loop {
            let mut more = false;
            for k in (0..n).rev() {
                let b = &self.bl[k];
                let mut l = b.to.iter().flatten().fold(b.ask[0] | b.ask[1], |a, t| a | self.bl[*t].need);
                for x in self.ins[b.at..b.at + b.n].iter().rev() { l = l & !x.f.fw | x.f.fr; }
                if l != b.need { self.bl[k].need = l; more = true; }
            }
            if !more { break; }
        }
    }
    /// Choose the registers that get one of this machine, and find out which may differ from `Cpu` where.
    fn choose(&mut self, greedy: bool, (hosts, vhosts): (&[u8], &[u8])) {
        // as if all of them had one
        self.flow((!0, !0));
        // general registers and then vectors: how often each is used, and how often it would be loaded and stored on the ways in and out
        let (mut uses, mut ways) = ([0u32; 64], [0u32; 64]);
        let mut add = |t: &mut [u32; 64], g: u64, v: u32, w: u32| { let mut m = g & 0xffff_ffff | (v as u64) << 32; while m != 0 { t[m.trailing_zeros() as usize] += w; m &= m - 1; } };
        for b in &self.bl {
            // the start of a loop is reached from outside only now and then
            if b.entry { add(&mut ways, b.live.0, b.live.1, if b.head != 0 { b.w / 8 + 1 } else { b.w }); }
            let mut d = b.dirty;
            for x in &self.ins[b.at..b.at + b.n] {
                if x.f.slow || x.f.k == K::Stop { add(&mut ways, !0, !0, b.w); add(&mut ways, d.0, d.1, b.w); } else { add(&mut uses, x.f.r as u64, x.f.vr, b.w); add(&mut uses, x.f.w as u64, x.f.vw, b.w); }
                d.0 |= x.f.w as u64;
                d.1 |= x.f.vw;
            }
            // one of two ways that has not been taken yet will hardly be taken often
            let out = match self.ins[b.at + b.n - 1].f.k { K::Op => b.to[1].is_none(), K::Jump(_) => b.to[0].is_none(), K::Cond(_) => { if b.to.iter().any(|t| t.is_none()) { add(&mut ways, d.0, d.1, b.w / 8); } false } _ => true };
            if out { add(&mut ways, d.0, d.1, b.w); }
        }
        // what is used seldom costs less where it is
        if greedy { ways = [0; 64]; }
        let pick = |from: usize, hosts: &[u8], map: &mut [u8]| {
            let mut o: Vec<usize> = (0..32).filter(|r| uses[from + r] > ways[from + r]).collect();
            o.sort_by_key(|r| std::cmp::Reverse(uses[from + r] - ways[from + r]));
            for (h, r) in hosts.iter().zip(o) { map[r] = *h; }
        };
        pick(0, hosts, &mut self.map);
        pick(32, vhosts, &mut self.vmap);
        let m = (self.gmask(), self.vmask());
        for b in &mut self.bl { b.dirty = (b.dirty.0 & m.0, b.dirty.1 & m.1); b.live = (b.live.0 & m.0, b.live.1 & m.1); }
    }
    /// Which of these registers may differ from `Cpu` at the start of each block, and which must hold what the guest has in them?
    fn flow(&mut self, (gm, vm): (u64, u32)) {
        loop {
            let mut more = false;
            for k in 0..self.bl.len() {
                let b = &self.bl[k];
                let mut d = b.dirty;
                for x in &self.ins[b.at..b.at + b.n] { d.0 |= x.f.w as u64 & gm; d.1 |= x.f.vw & vm; }
                for t in b.to.into_iter().flatten() { let c = &mut self.bl[t].dirty; let n = (c.0 | d.0, c.1 | d.1); if n != *c { *c = n; more = true; } }
            }
            if !more { break; }
        }
        let mut own = vec![];
        for b in &self.bl {
            let (mut asks, mut has) = ((0u64, 0u32), (0u64, 0u32));
            for x in &self.ins[b.at..b.at + b.n] {
                asks.0 |= x.f.r as u64 & !has.0;
                asks.1 |= x.f.vr & !has.1;
                has.0 |= x.f.w as u64;
                has.1 |= x.f.vw;
            }
            own.push((asks, has));
        }
        loop {
            let mut more = false;
            for k in (0..self.bl.len()).rev() {
                let b = &self.bl[k];
                let after = b.to.iter().flatten().fold((0, 0), |a, t| (a.0 | self.bl[*t].live.0, a.1 | self.bl[*t].live.1));
                let (asks, has) = own[k];
                let l = ((b.dirty.0 | asks.0 | after.0 & !has.0) & gm, (b.dirty.1 | asks.1 | after.1 & !has.1) & vm);
                if l != b.live { self.bl[k].live = l; more = true; }
            }
            if !more { break; }
        }
    }
    /// Which registers may somebody read after each block? All, if it leads out of the unit.
    fn afterwards(&mut self) {
        let n = self.bl.len();
        let mut at = vec![0u32; n];
        loop {
            let mut more = false;
            for k in (0..n).rev() {
                let b = &self.bl[k];
                let ways = match self.ins[b.at + b.n - 1].f.k { K::Op => b.to[1].is_some(), K::Jump(_) => b.to[0].is_some(), K::Cond(_) => b.to[0].is_some() && b.to[1].is_some(), _ => false };
                let out = if ways { b.to.iter().flatten().fold(0, |a, t| a | at[*t]) } else { !0 };
                let l = self.ins[b.at..b.at + b.n].iter().rev().fold(out, |l, x| if x.f.slow { !0 } else { l & !x.f.w | x.f.r });
                self.bl[k].out = out;
                if l != at[k] { at[k] = l; more = true; }
            }
            if !more { break; }
        }
    }
    fn gmask(&self) -> u64 { (0..32).filter(|r| self.map[*r] != NOH).fold(0, |a, r| a | 1u64 << r) }
    fn vmask(&self) -> u32 { (0..32).filter(|r| self.vmap[*r] != NOH).fold(0, |a, r| a | 1u32 << r) }
}
