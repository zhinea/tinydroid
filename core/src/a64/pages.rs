#![cfg_attr(not(all(target_os = "macos", target_arch = "aarch64")), allow(dead_code))]
//! A private guest address space for hosts with pages larger than Android's. The host keeps
//! the reservation writable. Only the guest's rights change, in units of 4 KiB.
//! One interpreter thread owns the space. Saved CPUs share it, including both cache entries.
use std::alloc::{alloc, alloc_zeroed, dealloc, Layout};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;
use crate::vfs::EINVAL;

pub const PAGE: usize = 4096;
const CHUNK: usize = 4096; // 16 MiB per sparse arena chunk
pub const READ: u8 = 1;
pub const WRITE: u8 = 2;
pub const EXEC: u8 = 4;
const RIGHTS: u8 = READ | WRITE | EXEC;
const MAPPED: u8 = 8; // PROT_NONE is mapped too.
const USED: u8 = 16; // A hole whose contents must be cleared before reuse.
const FILE: u8 = 32;
const PAST: u8 = 64; // A whole page beyond EOF faults even after mprotect.
const NO_WRITE: u8 = 128; // A shared view of a read-only file cannot gain write access.
const ENOMEM: i32 = 12;

// Native helpers have no CPU argument. They run on the interpreter thread, and must
// not keep its address space alive after the last CPU and file system go away.
thread_local! { static CURRENT: RefCell<std::rc::Weak<Pages>> = const { RefCell::new(std::rc::Weak::new()) }; }

struct Block { ptr: *mut u8, layout: Layout, requested: u64 }
impl Drop for Block { fn drop(&mut self) { unsafe { dealloc(self.ptr, self.layout); } } }

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
/// Guest offsets are multiples of 4 KiB, even on a 16 KiB host. Stage the file first so
/// an I/O error on MAP_FIXED leaves the old pages intact.
pub fn mmap(fs: &mut dyn crate::vfs::Fs, a: u64, n: usize, prot: i32, flags: i32, h: Option<u32>, off: u64) -> Result<u64, i32> {
    use crate::vfs::*;
    if prot & !7 != 0 || flags & 3 == 0 || off % PAGE as u64 != 0 { return Err(EINVAL); }
    if flags & 3 != 2 { return Err(95); }
    let pages = fs.pages()?;
    let a = pages.location(a, n, flags)?;
    if flags & 0x20 != 0 { return pages.map(a, n, prot as u8, &[]); }
    let h = h.ok_or(EBADF)?;
    let n = n.next_multiple_of(PAGE);
    if off > i64::MAX as u64 - n as u64 { return Err(75); }
    let len = fs.fstat(h)?.size.saturating_sub(off).min(n as u64) as usize;
    let mut buf = Vec::new();
    buf.try_reserve_exact(len).map_err(|_| 12)?;
    buf.resize(len, 0);
    let mut i = 0;
    while i < len {
        match fs.read(h, off + i as u64, &mut buf[i..]) {
            Ok(0) => break, Ok(k) => i += k, Err(4) => continue, Err(e) => return Err(e),
        }
    }
    pages.file(a, n, prot as u8, &buf[..i])
}

// The heap owns the backing arrays of direct buffers. Native code may access only
// their payload, never the Java header, and cannot free them through libc.
pub(crate) type Buffers = RefCell<BTreeMap<u64, (crate::heap::Ref, u64)>>;
// Host-allocated ranges exposed to native code (MappedByteBuffer, Unsafe.allocateMemory, NDK assets/bitmaps/windows).
// Key: start address; value: (end, rights, refcount). Never executable.
pub(crate) type Extern = RefCell<BTreeMap<u64, (u64, u8, u32)>>;

pub(crate) fn expose_range(map: &Extern, a: u64, n: usize, write: bool) {
    if a == 0 || n == 0 { return; }
    let Some(end) = a.checked_add(n as u64) else { return };
    let r = if write { READ | WRITE } else { READ };
    let mut m = map.borrow_mut();
    m.entry(a).and_modify(|e| { e.0 = e.0.max(end); e.1 |= r; e.2 = e.2.saturating_add(1); }).or_insert((end, r, 1));
}
pub(crate) fn unexpose_range(map: &Extern, a: u64) {
    if a == 0 { return; }
    let mut m = map.borrow_mut();
    if let Some(e) = m.get_mut(&a) {
        if e.2 > 1 { e.2 -= 1; } else { m.remove(&a); }
    }
}

// Sparse chunked page table for large anonymous reservations (e.g. Go / Dart / V8 multi-GiB PROT_NONE arenas).
#[derive(Clone)]
enum Chunk { Uniform(u8), Detail(Box<[Cell<u8>; CHUNK]>) }
impl Chunk {
    fn get(&self, i: usize) -> u8 { match self { Self::Uniform(v) => *v, Self::Detail(a) => a[i].get() } }
    fn any_mapped(&self, len: usize) -> bool {
        match self {
            Self::Uniform(v) => len > 0 && v & MAPPED != 0,
            Self::Detail(a) => a[..len].iter().any(|e| e.get() & MAPPED != 0),
        }
    }
    fn split(&mut self) -> &mut [Cell<u8>; CHUNK] {
        if let Self::Uniform(v) = *self {
            let b: Box<[Cell<u8>; CHUNK]> = vec![Cell::new(v); CHUNK].into_boxed_slice().try_into().ok().unwrap();
            *self = Self::Detail(b);
        }
        match self { Self::Detail(a) => a, _ => unreachable!() }
    }
    fn collapse(&mut self) {
        if let Self::Detail(a) = self {
            let v = a[0].get();
            if a.iter().all(|e| e.get() == v) { *self = Self::Uniform(v); }
        }
    }
}
struct Arena { base: *mut u8, pages: usize, chunks: Vec<Chunk>, release: unsafe fn(*mut u8, usize) }
impl Drop for Arena { fn drop(&mut self) { unsafe { (self.release)(self.base, self.pages * PAGE); } } }
impl Arena {
    fn get(&self, i: usize) -> u8 { self.chunks[i / CHUNK].get(i % CHUNK) }
    fn all_vacant(&self, r: Range<usize>) -> bool {
        let (mut i, end) = (r.start, r.end);
        while i < end {
            let (ci, off) = (i / CHUNK, i % CHUNK);
            let step = (CHUNK - off).min(end - i);
            match &self.chunks[ci] {
                Chunk::Uniform(v) => if v & MAPPED != 0 { return false; }
                Chunk::Detail(a) => if a[off..off + step].iter().any(|e| e.get() & MAPPED != 0) { return false; }
            }
            i += step;
        }
        true
    }
    fn all_mapped(&self, r: Range<usize>) -> bool {
        let (mut i, end) = (r.start, r.end);
        while i < end {
            let (ci, off) = (i / CHUNK, i % CHUNK);
            let step = (CHUNK - off).min(end - i);
            match &self.chunks[ci] {
                Chunk::Uniform(v) => if v & MAPPED == 0 { return false; }
                Chunk::Detail(a) => if a[off..off + step].iter().any(|e| e.get() & MAPPED == 0) { return false; }
            }
            i += step;
        }
        true
    }
    fn set_range(&mut self, r: Range<usize>, value: u8) {
        let (mut i, end) = (r.start, r.end);
        while i < end {
            let (ci, off) = (i / CHUNK, i % CHUNK);
            let step = (CHUNK - off).min(end - i);
            if off == 0 && step == CHUNK {
                self.chunks[ci] = Chunk::Uniform(value);
            } else if !matches!(self.chunks[ci], Chunk::Uniform(v) if v == value) {
                let a = self.chunks[ci].split();
                for e in &a[off..off + step] { e.set(value); }
                self.chunks[ci].collapse();
            }
            i += step;
        }
    }
    fn protect_range(&mut self, r: Range<usize>, rights: u8) -> Result<(), i32> {
        if !self.all_mapped(r.clone()) { return Err(ENOMEM); }
        let (mut i, end) = (r.start, r.end);
        while i < end {
            let (ci, off) = (i / CHUNK, i % CHUNK);
            let step = (CHUNK - off).min(end - i);
            if off == 0 && step == CHUNK {
                if let Chunk::Uniform(v) = self.chunks[ci] {
                    self.chunks[ci] = Chunk::Uniform(v & !RIGHTS | rights);
                    i += step;
                    continue;
                }
            }
            let a = self.chunks[ci].split();
            for e in &a[off..off + step] { e.set(e.get() & !RIGHTS | rights); }
            self.chunks[ci].collapse();
            i += step;
        }
        Ok(())
    }
    fn unmap_range(&mut self, r: Range<usize>, reset: Option<(usize, unsafe fn(*mut u8, usize) -> bool)>) {
        let (mut i, end) = (r.start, r.end);
        while i < end {
            let (ci, off) = (i / CHUNK, i % CHUNK);
            let step = (CHUNK - off).min(end - i);
            if off == 0 && step == CHUNK {
                if let Chunk::Uniform(0) = self.chunks[ci] { i += step; continue; }
                let len = CHUNK.min(self.pages - ci * CHUNK);
                let did = reset.is_some_and(|(_, f)| unsafe { f(self.base.add(ci * CHUNK * PAGE), len * PAGE) });
                self.chunks[ci] = Chunk::Uniform(if did { 0 } else { USED });
            } else {
                let a = self.chunks[ci].split();
                for e in &a[off..off + step] { if e.get() != 0 { e.set(USED); } }
                self.chunks[ci].collapse();
            }
            i += step;
        }
        if let Some((group, f)) = reset {
            let end_g = r.end.next_multiple_of(group).min(self.pages);
            let mut start = r.start / group * group;
            while start + group <= end_g {
                let mut stop = start;
                while stop + group <= end_g && self.all_vacant(stop..stop + group) { stop += group; }
                if stop > start && (start..stop).any(|k| self.get(k) != 0) && unsafe { f(self.base.add(start * PAGE), (stop - start) * PAGE) } {
                    self.set_range(start..stop, 0);
                }
                start = stop + group;
            }
        }
    }
    fn empty(&self) -> bool {
        self.chunks.iter().enumerate().all(|(ci, c)| !c.any_mapped(CHUNK.min(self.pages - ci * CHUNK)))
    }
}

// A native file view may begin 4, 8 or 12 KiB into its Darwin mapping. The
// inaccessible padding never enters the guest page table.
struct View {
    base: *mut u8, entries: Vec<Cell<u8>>, ino: u64, offset: u64, end: usize,
    release: unsafe fn(*mut u8, usize),
}
impl Drop for View {
    fn drop(&mut self) { unsafe { (self.release)(self.base, self.entries.len() * PAGE); } }
}

// Read-only JNI records must disappear with their owner, even if another VM is current.
#[derive(Debug)]
pub(crate) struct Published<const N: usize> { pages: std::rc::Weak<Pages>, starts: [u64; N] }
impl<const N: usize> Published<N> {
    pub(crate) fn belongs_to(&self, pages: &Pages) -> bool { std::ptr::eq(self.pages.as_ptr(), pages) }
}
impl<const N: usize> Drop for Published<N> {
    fn drop(&mut self) {
        if let Some(pages) = self.pages.upgrade() {
            let mut ranges = pages.read_only.borrow_mut();
            for a in self.starts { if a != 0 { ranges.remove(&a); } }
        }
    }
}

pub struct Pages {
    read_only: RefCell<BTreeMap<u64, u64>>,
    views: RefCell<BTreeMap<u64, View>>,
    arenas: RefCell<BTreeMap<u64, Arena>>,
    reset: Option<(usize, unsafe fn(*mut u8, usize) -> bool)>,
    pub(crate) buffers: RefCell<std::rc::Weak<Buffers>>,
    pub(crate) externs: RefCell<std::rc::Weak<Extern>>,
    // JNI and libc hand the guest individual blocks. Their bounds are never cached as page rights.
    blocks: RefCell<BTreeMap<u64, Block>>,
    base: *mut u8,
    release: unsafe fn(*mut u8, usize),
    entries: Box<[Cell<u8>]>,
    // Page address and permissions in the low bits. Fetches must not evict data on every instruction.
    recent: [Cell<u64>; 2],
}

impl Drop for Pages {
    fn drop(&mut self) {
        super::jit::invalidate(self.base as u64, (self.entries.len() * PAGE) as u64);
        for (&base, v) in self.views.borrow().iter() {
            super::jit::invalidate(base, (v.entries.len() * PAGE) as u64);
        }
        for (&base, ar) in self.arenas.borrow().iter() {
            super::jit::invalidate(base, (ar.pages * PAGE) as u64);
        }
        unsafe { (self.release)(self.base, self.entries.len() * PAGE); }
    }
}

impl Pages {
    /// Take ownership of a zeroed reservation. On error ownership stays with the caller.
    ///
    /// # Safety
    /// The entire reservation must remain exclusively ours, readable and writable until release.
    /// The host must release the exact reservation and may not call back into the guest from release.
    pub unsafe fn new(base: *mut u8, len: usize, release: unsafe fn(*mut u8, usize)) -> Result<Rc<Self>, i32> {
        if base.is_null() || base as usize % PAGE != 0 || len == 0 || len % PAGE != 0 || (base as u64).checked_add(len as u64).is_none_or(|e| e > 1 << 47) { return Err(EINVAL); }
        let mut v = Vec::new();
        v.try_reserve_exact(len / PAGE).map_err(|_| ENOMEM)?;
        v.resize(len / PAGE, Cell::new(0));
        Ok(Rc::new(Self { base, release, read_only: Default::default(), views: Default::default(), arenas: Default::default(), reset: None, blocks: Default::default(), buffers: Default::default(), externs: Default::default(), entries: v.into_boxed_slice(), recent: Default::default() }))
    }
    /// Take ownership of a large anonymous reservation backed by a sparse chunked page table.
    ///
    /// # Safety
    /// `p..p+n` must be an exclusively owned, zeroed, readable and writable host mapping until `release`.
    pub unsafe fn arena(&self, p: *mut u8, n: usize, prot: u8, release: unsafe fn(*mut u8, usize)) -> Result<u64, i32> {
        let a = p as u64;
        if p.is_null() || a % PAGE as u64 != 0 || n == 0 || n % PAGE != 0 || prot & !RIGHTS != 0 || a.checked_add(n as u64).is_none_or(|e| e > 1 << 47) { return Err(EINVAL); }
        let pages = n / PAGE;
        let chunks = vec![Chunk::Uniform(MAPPED | prot); pages.div_ceil(CHUNK)];
        self.arenas.borrow_mut().insert(a, Arena { base: p, pages, chunks, release });
        Ok(a)
    }
    pub fn expose(&self, a: u64, n: usize, write: bool) {
        if let Some(ext) = self.externs.borrow().upgrade() { expose_range(&ext, a, n, write); }
    }
    pub fn unexpose(&self, a: u64) {
        if let Some(ext) = self.externs.borrow().upgrade() { unexpose_range(&ext, a); }
    }
    /// # Safety
    /// The callback can replace whole host pages in this reservation with zero pages.
    /// It must leave the reservation readable and writable even on failure.
    pub unsafe fn reclaimer(&mut self, size: usize, reset: unsafe fn(*mut u8, usize) -> bool) {
        assert!(size.is_power_of_two() && size >= PAGE && self.base as usize % size == 0);
        self.reset = Some((size / PAGE, reset));
    }
    /// # Safety
    /// The caller transfers a valid file mapping. Its maximum rights must include
    /// reads and, if writable, writes. The caller must report changes to the file size.
    pub unsafe fn view(&self, p: *mut u8, n: usize, prot: u8, writable: bool, file: &crate::vfs::Stat, off: u64, release: unsafe fn(*mut u8, usize)) -> Result<u64, i32> {
        let a = p as u64;
        if a % PAGE as u64 != 0 || n == 0 || n % PAGE != 0 || prot & !RIGHTS != 0 || (!writable && prot & WRITE != 0) { return Err(EINVAL); }
        let count = n / PAGE;
        let mut entries = Vec::new();
        entries.try_reserve_exact(count).map_err(|_| ENOMEM)?;
        let end = file.size.saturating_sub(off).min(n as u64) as usize;
        let bits = MAPPED | FILE | prot | if writable { 0 } else { NO_WRITE };
        entries.resize(count, Cell::new(bits));
        self.views.borrow_mut().insert(a, View { base: p, entries, ino: file.ino, offset: off, end, release });
        Ok(a)
    }
    pub fn has_views(&self) -> bool { !self.views.borrow().is_empty() }
    pub fn resized(&self, file: &crate::vfs::Stat) {
        for (&base, v) in self.views.borrow_mut().iter_mut().filter(|(_, v)| v.ino == file.ino) {
            let old = v.end;
            v.end = file.size.saturating_sub(v.offset).min((v.entries.len() * PAGE) as u64) as usize;
            for c in &self.recent { c.set(0); }
            if v.end < old { super::jit::invalidate(base + v.end as u64, (old - v.end) as u64); }
        }
    }
    fn slice<T>(&self, a: u64, n: usize, f: impl FnOnce(&[Cell<u8>]) -> Result<T, i32>) -> Result<T, i32> {
        if a % PAGE as u64 != 0 || n == 0 { return Err(EINVAL); }
        if let Ok(r) = self.range(a, n) { return f(&self.entries[r]); }
        let views = self.views.borrow();
        let (&base, v) = views.range(..=a).next_back().ok_or(ENOMEM)?;
        let i = (a - base) as usize / PAGE;
        let end = i.checked_add(n.div_ceil(PAGE)).ok_or(ENOMEM)?;
        f(v.entries.get(i..end).ok_or(ENOMEM)?)
    }
    fn arena_range(base: u64, ar: &Arena, a: u64, n: usize) -> Result<Range<usize>, i32> {
        let first = a.checked_sub(base).ok_or(ENOMEM)? as usize / PAGE;
        let end = first.checked_add(n.div_ceil(PAGE)).ok_or(ENOMEM)?;
        if end > ar.pages { return Err(ENOMEM); }
        Ok(first..end)
    }
    // Never discard a neighbour that still belongs to the guest, even when
    // munmap releases one 4 KiB quarter of a host page at a time.
    fn reclaim(&self, r: Range<usize>) {
        let Some((group, reset)) = self.reset else { return };
        let end = r.end.next_multiple_of(group).min(self.entries.len());
        let mut start = r.start / group * group;
        while start + group <= end {
            let mut stop = start;
            while stop + group <= end && self.vacant(stop..stop + group) { stop += group; }
            if stop > start && self.entries[start..stop].iter().any(|e| e.get() != 0) && unsafe { reset(self.base.add(start * PAGE), (stop - start) * PAGE) } {
                self.change(start..stop, 0);
            }
            start = stop + group;
        }
    }
    pub(super) fn bind(self: &Rc<Self>) { CURRENT.with(|c| *c.borrow_mut() = Rc::downgrade(self)); }
    pub(super) fn current() -> Option<Rc<Self>> { CURRENT.with(|c| c.borrow().upgrade()) }
    pub(super) fn alloc(&self, n: u64, align: u64) -> u64 {
        // Bionic scans strings in aligned vector loads, including bytes before the first
        // character and after the terminator. Keep the entire line inside the allocation.
        let Some(size) = (n as usize).max(1).checked_next_multiple_of(64) else { return 0; };
        let Ok(layout) = Layout::from_size_align(size, align.max(64) as usize) else { return 0; };
        let ptr = unsafe { alloc(layout) };
        if !ptr.is_null() { self.blocks.borrow_mut().insert(ptr as u64, Block { ptr, layout, requested: n }); }
        ptr as u64
    }
    pub(super) fn alloc_zeroed(&self, n: u64, align: u64) -> u64 {
        let Some(size) = (n as usize).max(1).checked_next_multiple_of(64) else { return 0; };
        let Ok(layout) = Layout::from_size_align(size, align.max(64) as usize) else { return 0; };
        let ptr = unsafe { alloc_zeroed(layout) };
        if !ptr.is_null() { self.blocks.borrow_mut().insert(ptr as u64, Block { ptr, layout, requested: n }); }
        ptr as u64
    }
    pub(super) fn size(&self, p: u64) -> Option<u64> { self.blocks.borrow().get(&p).map(|b| b.requested) }
    pub(super) fn free(&self, p: u64) -> Option<u64> { self.blocks.borrow_mut().remove(&p).map(|b| b.requested) }
    /// # Safety
    /// Each nonempty range must be disjoint, initialized and stable until the guard drops.
    pub(crate) unsafe fn publish<const N: usize>(self: &Rc<Self>, ranges: [(u64, usize); N]) -> Published<N> {
        let mut map = self.read_only.borrow_mut();
        let starts = ranges.map(|(a, n)| {
            if n == 0 { return 0; }
            map.insert(a, a + n as u64);
            a
        });
        Published { pages: Rc::downgrade(self), starts }
    }
    fn block_end(&self, p: u64, rights: u8) -> Option<u64> {
        let blocks = self.blocks.borrow();
        if let Some((&start, b)) = blocks.range(..=p).next_back() {
            let end = start + b.layout.size() as u64;
            if p < end { return Some(end); }
        }
        if let Some(ext) = self.externs.borrow().upgrade() {
            if let Some((_, &(end, r, _))) = ext.borrow().range(..=p).next_back() {
                if p < end && r & rights == rights { return Some(end); }
            }
        }
        if rights == READ {
            if let Some((_, &end)) = self.read_only.borrow().range(..=p).next_back() {
                if p < end { return Some(end); }
            }
        }
        let buffers = self.buffers.borrow().upgrade()?;
        let (_, end) = *buffers.borrow().range(..=p).next_back()?.1;
        (p < end).then_some(end)
    }
    pub(super) fn string(&self, mut p: u64) -> Result<(), u64> {
        loop {
            self.check(p, 1, READ)?;
            let end = self.block_end(p, READ).unwrap_or((p | 4095) + 1);
            if unsafe { std::slice::from_raw_parts(p as *const u8, (end - p) as usize) }.contains(&0) { return Ok(()); }
            p = end;
        }
    }
    pub fn base(&self) -> u64 { self.base as u64 }
    /// Raw reservation base, guest page permission byte table, and entry count for inline JIT checks.
    pub fn raw_table(&self) -> (u64, *const u8, usize) {
        (self.base as u64, self.entries.as_ptr().cast(), self.entries.len())
    }
    fn range(&self, a: u64, n: usize) -> Result<Range<usize>, i32> {
        if a % PAGE as u64 != 0 || n == 0 { return Err(EINVAL); }
        let first = a.checked_sub(self.base()).ok_or(ENOMEM)? as usize / PAGE;
        let end = first.checked_add(n.div_ceil(PAGE)).ok_or(ENOMEM)?;
        if end > self.entries.len() { return Err(ENOMEM); }
        Ok(first..end)
    }
    fn change(&self, r: Range<usize>, value: u8) {
        for c in &self.recent { c.set(0); }
        for e in &self.entries[r] { e.set(value); }
    }
    pub fn validate(&self, a: u64, n: usize) -> Result<(), i32> {
        if a % PAGE as u64 != 0 || n == 0 { return Err(EINVAL); }
        if self.slice(a, n, |_| Ok(())).is_ok() { return Ok(()); }
        let arenas = self.arenas.borrow();
        if let Some((&base, ar)) = arenas.range(..=a).next_back() {
            if Self::arena_range(base, ar, a, n).is_ok() { return Ok(()); }
        }
        Err(ENOMEM)
    }
    fn vacant(&self, r: Range<usize>) -> bool { self.entries[r].iter().all(|e| e.get() & MAPPED == 0) }
    /// Check the whole destination before reading a file or replacing any pages.
    pub fn location(&self, a: u64, n: usize, flags: i32) -> Result<u64, i32> {
        if n == 0 { return Err(EINVAL); }
        if flags & 0x100010 != 0 {
            if let Ok(r) = self.range(a, n) {
                if flags & 0x100000 != 0 && !self.vacant(r) { return Err(crate::vfs::EEXIST); }
                return Ok(a);
            }
            if a % PAGE as u64 != 0 { return Err(EINVAL); }
            let arenas = self.arenas.borrow();
            let (&base, ar) = arenas.range(..=a).next_back().ok_or(ENOMEM)?;
            let r = Self::arena_range(base, ar, a, n)?;
            if flags & 0x100000 != 0 && !ar.all_vacant(r) { return Err(crate::vfs::EEXIST); }
            return Ok(a);
        }
        let hint = a & !(PAGE as u64 - 1);
        if hint != 0 {
            if self.range(hint, n).is_ok_and(|r| self.vacant(r)) { return Ok(hint); }
            let arenas = self.arenas.borrow();
            if let Some((&base, ar)) = arenas.range(..=hint).next_back() {
                if Self::arena_range(base, ar, hint, n).is_ok_and(|r| ar.all_vacant(r)) { return Ok(hint); }
            }
        }
        let count = n.div_ceil(PAGE);
        if count > self.entries.len() { return Err(ENOMEM); }
        let mut free = 0;
        let end = self.entries.iter().position(|e| {
            if e.get() & MAPPED == 0 { free += 1; } else { free = 0; }
            free == count
        }).ok_or(ENOMEM)?;
        Ok(self.base() + ((end + 1 - count) * PAGE) as u64)
    }
    /// A fixed address replaces the old mapping. Zero chooses a free run.
    pub fn map(&self, a: u64, n: usize, rights: u8, image: &[u8]) -> Result<u64, i32> {
        if rights & !RIGHTS != 0 || n == 0 || image.len() > n { return Err(EINVAL); }
        let a = if a != 0 { a } else { self.location(0, n, 0)? };
        if let Ok(r) = self.range(a, n) {
            // Do not commit untouched pages of a large anonymous reservation just to clear them.
            for (i, e) in self.entries[r.clone()].iter().enumerate() {
                let start = i * PAGE;
                let copied = image.len().saturating_sub(start).min(PAGE);
                unsafe {
                    let p = self.base.add((r.start + i) * PAGE);
                    if copied != 0 { p.copy_from_nonoverlapping(image.as_ptr().add(start), copied); }
                    if e.get() != 0 && copied < PAGE { p.add(copied).write_bytes(0, PAGE - copied); }
                }
            }
            self.change(r, MAPPED | rights);
            super::jit::invalidate(a, n.next_multiple_of(PAGE) as u64);
            return Ok(a);
        }
        if a % PAGE as u64 != 0 { return Err(EINVAL); }
        let mut arenas = self.arenas.borrow_mut();
        let (&base, ar) = arenas.range_mut(..=a).next_back().ok_or(ENOMEM)?;
        let r = Self::arena_range(base, ar, a, n)?;
        for i in 0..r.len() {
            let start = i * PAGE;
            let copied = image.len().saturating_sub(start).min(PAGE);
            let old = ar.get(r.start + i);
            unsafe {
                let p = ar.base.add((r.start + i) * PAGE);
                if copied != 0 { p.copy_from_nonoverlapping(image.as_ptr().add(start), copied); }
                if old != 0 && old != MAPPED && copied < PAGE { p.add(copied).write_bytes(0, PAGE - copied); }
            }
        }
        for c in &self.recent { c.set(0); }
        ar.set_range(r, MAPPED | rights);
        drop(arenas);
        super::jit::invalidate(a, n.next_multiple_of(PAGE) as u64);
        Ok(a)
    }
    pub fn file(&self, a: u64, n: usize, rights: u8, image: &[u8]) -> Result<u64, i32> {
        let a = self.map(a, n, rights, image)?;
        if let Ok(r) = self.range(a, n) {
            let end = r.start + image.len().div_ceil(PAGE);
            self.change(r.start..end, MAPPED | FILE | rights);
            self.change(end..r.end, MAPPED | FILE | PAST);
            return Ok(a);
        }
        let mut arenas = self.arenas.borrow_mut();
        let (&base, ar) = arenas.range_mut(..=a).next_back().ok_or(ENOMEM)?;
        let r = Self::arena_range(base, ar, a, n)?;
        let end = r.start + image.len().div_ceil(PAGE);
        for c in &self.recent { c.set(0); }
        ar.set_range(r.start..end, MAPPED | FILE | rights);
        ar.set_range(end..r.end, MAPPED | FILE | PAST);
        Ok(a)
    }
    pub fn protect(&self, a: u64, n: usize, rights: u8) -> Result<(), i32> {
        if rights & !RIGHTS != 0 || a % PAGE as u64 != 0 || n == 0 { return Err(EINVAL); }
        self.slice(a, n, |entries| {
            if entries.iter().any(|e| e.get() & MAPPED == 0) { return Err(ENOMEM); }
            if rights & WRITE != 0 && entries.iter().any(|e| e.get() & NO_WRITE != 0) { return Err(crate::vfs::EACCES); }
            for c in &self.recent { c.set(0); }
            for e in entries { e.set(e.get() & !RIGHTS | rights); }
            Ok(())
        }).or_else(|e| {
            if e != ENOMEM { return Err(e); }
            let mut arenas = self.arenas.borrow_mut();
            let (&base, ar) = arenas.range_mut(..=a).next_back().ok_or(ENOMEM)?;
            let r = Self::arena_range(base, ar, a, n)?;
            for c in &self.recent { c.set(0); }
            ar.protect_range(r, rights)
        })?;
        super::jit::invalidate(a, n.next_multiple_of(PAGE) as u64);
        Ok(())
    }
    pub fn unmap(&self, a: u64, n: usize) -> Result<(), i32> {
        if a % PAGE as u64 != 0 || n == 0 { return Err(EINVAL); }
        let len = n.checked_next_multiple_of(PAGE).ok_or(ENOMEM)?;
        let end = a.checked_add(len as u64).ok_or(ENOMEM)?;
        for c in &self.recent { c.set(0); }
        // Unmap any overlap with the primary reservation.
        let s0 = self.base();
        let e0 = s0 + (self.entries.len() * PAGE) as u64;
        if a < e0 && end > s0 {
            let lo = (a.max(s0) - s0) as usize / PAGE;
            let hi = (end.min(e0) - s0) as usize / PAGE;
            for e in &self.entries[lo..hi] { if e.get() != 0 { e.set(USED); } }
            self.reclaim(lo..hi);
        }
        // Unmap any overlapping file views and drop views that have no mapped pages left.
        {
            let mut views = self.views.borrow_mut();
            let mut dead = Vec::new();
            for (&base, v) in views.iter_mut() {
                let ve = base + (v.entries.len() * PAGE) as u64;
                if a < ve && end > base {
                    let lo = (a.max(base) - base) as usize / PAGE;
                    let hi = (end.min(ve) - base) as usize / PAGE;
                    for e in &v.entries[lo..hi] { if e.get() != 0 { e.set(USED); } }
                    if v.entries.iter().all(|e| e.get() & MAPPED == 0) { dead.push(base); }
                }
            }
            for base in dead { views.remove(&base); }
        }
        // Unmap any overlapping sparse arenas and drop empty ones.
        {
            let mut arenas = self.arenas.borrow_mut();
            let mut dead = Vec::new();
            for (&base, ar) in arenas.iter_mut() {
                let ae = base + (ar.pages * PAGE) as u64;
                if a < ae && end > base {
                    let lo = (a.max(base) - base) as usize / PAGE;
                    let hi = (end.min(ae) - base) as usize / PAGE;
                    ar.unmap_range(lo..hi, self.reset);
                    if ar.empty() { dead.push(base); }
                }
            }
            for base in dead { arenas.remove(&base); }
        }
        super::jit::invalidate(a, len as u64);
        Ok(())
    }
    /// Discard anonymous pages without changing their protection.
    pub fn discard(&self, a: u64, n: usize) -> Result<(), i32> {
        if a % PAGE as u64 != 0 || n == 0 { return Err(EINVAL); }
        let len = n.checked_next_multiple_of(PAGE).ok_or(ENOMEM)?;
        if let Ok(r) = self.range(a, n) {
            let entries = &self.entries[r.clone()];
            if entries.iter().any(|e| e.get() & MAPPED == 0) { return Err(ENOMEM); }
            if entries.iter().any(|e| e.get() & FILE != 0) {
                if entries.iter().all(|e| e.get() & WRITE == 0) {
                    super::jit::invalidate(a, len as u64);
                    return Ok(());
                }
                return Err(95);
            }
            unsafe {
                if let Some((group, reset)) = self.reset {
                    let start = r.start.next_multiple_of(group);
                    let end = r.end / group * group;
                    if start < end && reset(self.base.add(start * PAGE), (end - start) * PAGE) {
                        self.base.add(r.start * PAGE).write_bytes(0, (start - r.start) * PAGE);
                        self.base.add(end * PAGE).write_bytes(0, (r.end - end) * PAGE);
                        super::jit::invalidate(a, len as u64);
                        return Ok(());
                    }
                }
                self.base.add(r.start * PAGE).write_bytes(0, r.len() * PAGE);
            }
            super::jit::invalidate(a, len as u64);
            return Ok(());
        }
        if let Ok(ro) = self.slice(a, n, |entries| {
            if entries.iter().any(|e| e.get() & MAPPED == 0) { return Err(ENOMEM); }
            Ok(entries.iter().all(|e| e.get() & FILE != 0 && e.get() & WRITE == 0))
        }) {
            if ro { super::jit::invalidate(a, len as u64); return Ok(()); }
            return Err(95);
        }
        let arenas = self.arenas.borrow();
        let (&base, ar) = arenas.range(..=a).next_back().ok_or(ENOMEM)?;
        let r = Self::arena_range(base, ar, a, n)?;
        if !ar.all_mapped(r.clone()) { return Err(ENOMEM); }
        unsafe {
            if let Some((group, reset)) = self.reset {
                let start = r.start.next_multiple_of(group);
                let end = r.end / group * group;
                if start < end && reset(ar.base.add(start * PAGE), (end - start) * PAGE) {
                    ar.base.add(r.start * PAGE).write_bytes(0, (start - r.start) * PAGE);
                    ar.base.add(end * PAGE).write_bytes(0, (r.end - end) * PAGE);
                    drop(arenas);
                    super::jit::invalidate(a, len as u64);
                    return Ok(());
                }
            }
            ar.base.add(r.start * PAGE).write_bytes(0, r.len() * PAGE);
        }
        drop(arenas);
        super::jit::invalidate(a, len as u64);
        Ok(())
    }
    /// Only an anonymous mapping with uniform protection can grow without a backing file.
    pub fn remap(&self, a: u64, old: usize, new: usize, flags: i32, to: u64) -> Result<u64, i32> {
        if !matches!(flags, 0 | 1 | 3) || new == 0 { return Err(EINVAL); }
        let r = self.range(a, old)?;
        let bits = self.entries[r.start].get();
        if bits & MAPPED == 0 || self.entries[r.clone()].iter().any(|e| e.get() != bits) { return Err(14); }
        let old = r.len() * PAGE;
        let new = new.checked_next_multiple_of(PAGE).ok_or(ENOMEM)?;
        if bits & FILE != 0 && new > old { return Err(95); }
        if bits & PAST != 0 { return Err(95); }
        let rights = bits & RIGHTS;
        let dest = if flags == 3 {
            let d = self.range(to, new)?;
            if d.start < r.end && r.start < d.end { return Err(EINVAL); }
            to
        } else if new <= old {
            if new < old { self.unmap(a + new as u64, old - new)?; }
            return Ok(a);
        } else if self.range(a, new).is_ok_and(|d| self.vacant(r.end..d.end)) {
            self.map(a + old as u64, new - old, rights, &[])?;
            return Ok(a);
        } else if flags == 1 { self.location(0, new, 0)? } else { return Err(ENOMEM); };
        self.map(dest, new, rights, &[])?;
        unsafe { (dest as *mut u8).copy_from_nonoverlapping(a as *const u8, old.min(new)); }
        self.change(self.range(dest, new)?, bits);
        self.unmap(a, old)?;
        Ok(dest)
    }
    fn view_bits(&self, a: u64) -> Option<u8> {
        let views = self.views.borrow();
        if let Some((&base, v)) = views.range(..=a).next_back() {
            let i = (a - base) as usize / PAGE;
            if let Some(e) = v.entries.get(i) {
                return Some(e.get() | if i * PAGE >= v.end { PAST } else { 0 });
            }
        }
        drop(views);
        let arenas = self.arenas.borrow();
        let (&base, ar) = arenas.range(..=a).next_back()?;
        let i = (a - base) as usize / PAGE;
        (i < ar.pages).then(|| ar.get(i))
    }
    /// First inaccessible byte. Zero rights asks only whether the range is mapped.
    #[inline(always)]
    pub fn check(&self, a: u64, n: usize, rights: u8) -> Result<(), u64> {
        if n == 0 { return Ok(()); }
        if rights & !RIGHTS != 0 { return Err(a); }
        let last = a.checked_add(n as u64 - 1).ok_or(a)?;
        let cache = &self.recent[(rights & EXEC != 0) as usize];
        let tag = cache.get();
        let mask = !(PAGE as u64 - 1);
        let need = MAPPED | rights;
        if (a ^ tag | last ^ tag) & mask == 0 && tag as u8 & need == need { return Ok(()); }
        let mut p = a;
        loop {
            let i = p.wrapping_sub(self.base()) as usize / PAGE;
            let bits = if let Some(e) = self.entries.get(i) { e.get() } else if let Some(bits) = self.view_bits(p) { bits } else {
                if p != a || rights == 0 || rights & EXEC != 0 { return Err(p); }
                let end = self.block_end(a, rights).ok_or(a)?;
                return if last < end { Ok(()) } else { Err(end) };
            };
            if bits & need != need || bits & PAST != 0 && rights != 0 { return Err(p); }
            let page = p & mask;
            if bits & PAST == 0 { cache.set(page | bits as u64); }
            if page >= (last & mask) { return Ok(()); }
            p = page + PAGE as u64;
        }
    }
    pub fn read(&self, a: u64, out: &mut [u8]) -> Result<(), u64> {
        self.check(a, out.len(), READ)?;
        if !out.is_empty() { unsafe { out.as_mut_ptr().copy_from_nonoverlapping(a as *const u8, out.len()); } }
        Ok(())
    }
    pub fn write(&self, a: u64, src: &[u8]) -> Result<(), u64> {
        self.check(a, src.len(), WRITE)?;
        if !src.is_empty() { unsafe { (a as *mut u8).copy_from_nonoverlapping(src.as_ptr(), src.len()); } }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{alloc_zeroed, dealloc, Layout};
    const RW: u8 = READ | WRITE;
    const P: u64 = PAGE as u64;

    fn space() -> Rc<Pages> {
        fn layout(n: usize) -> Layout { Layout::from_size_align(n, PAGE * 4).unwrap() }
        unsafe fn release(p: *mut u8, n: usize) { dealloc(p, layout(n)); }
        let n = 8 * PAGE;
        unsafe { Pages::new(alloc_zeroed(layout(n)), n, release).unwrap() }
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    #[test]
    fn native_path_is_a_bounded_read_only_snapshot() {
        use crate::gfx::geom::Path;
        let m = space();
        let other = space();
        let mut path = Box::<Path>::default();
        path.move_to(1., 2.);
        path.line_to(3., 4.);
        unsafe { path.publish(&m); }
        let word = |a| { let mut b = [0; 8]; m.read(a, &mut b).unwrap(); u64::from_le_bytes(b) };
        let h = std::ptr::from_ref(&*path) as u64;
        let r = word(h);
        let (p, v) = (word(r + 24), word(r + 40));
        let ranges = [(h, 8), (r, 104), (p, 16), (v, 2)];
        for (a, n) in ranges {
            assert_eq!(m.check(a, n, READ), Ok(()));
            assert_eq!(m.check(a, n + 1, READ), Err(a + n as u64));
            assert_eq!(m.write(a, &[0]), Err(a));
            assert_eq!(m.check(a, 1, EXEC), Err(a));
            assert_eq!(m.free(a), None);
            assert_eq!(other.check(a, 1, READ), Err(a));
        }
        unsafe { path.publish(&m); }
        assert_eq!(word(h), r);
        for _ in 0..100 { path.line_to(5., 6.); }
        assert_eq!(word(p + 8), (4f32.to_bits() as u64) << 32 | 3f32.to_bits() as u64);
        let mut verbs = [0; 2];
        m.read(v, &mut verbs).unwrap();
        assert_eq!(verbs, [0, 1]);
        unsafe { path.publish(&m); }
        assert_ne!(word(h), r);
        assert_eq!(m.check(r, 1, READ), Err(r));
        *path = Path::default();
        assert!(m.read_only.borrow().is_empty());
        unsafe { path.publish(&m); }
        assert_eq!(m.read_only.borrow().len(), 2);
        drop(path);
        assert!(m.read_only.borrow().is_empty());
    }

    #[test]
    fn direct_buffers_expose_only_live_payload_bytes() {
        let m = space();
        let buffers = Rc::new(Buffers::default());
        *m.buffers.borrow_mut() = Rc::downgrade(&buffers);
        let mut array = [0u8; 16];
        let p = array.as_mut_ptr() as u64 + 8;
        buffers.borrow_mut().insert(p, (1, p + 5));
        assert_eq!(m.check(p - 1, 1, READ), Err(p - 1));
        assert_eq!(m.check(p, 5, EXEC), Err(p));
        assert_eq!(m.write(p, &[1; 6]), Err(p + 5));
        assert_eq!(array, [0; 16]);
        m.write(p, &[2; 5]).unwrap();
        assert_eq!(&array[8..13], &[2; 5]);
        assert_eq!(m.free(p), None);
        buffers.borrow_mut().clear();
        assert_eq!(m.check(p, 1, READ), Err(p));
        buffers.borrow_mut().insert(p, (1, p + 5));
        drop(buffers);
        assert_eq!(m.check(p, 1, WRITE), Err(p));
    }

    #[test]
    fn native_blocks_belong_to_one_address_space() {
        let m = space();
        let other = space();
        let p = m.alloc(24, 16);
        assert_ne!(p, 0);
        assert_eq!(p % 64, 0);
        assert_eq!(other.check(p, 1, READ), Err(p));
        assert_eq!(m.check(p, 1, EXEC), Err(p));
        assert_eq!(m.check(p - 1, 1, READ), Err(p - 1));
        m.write(p, &[1; 64]).unwrap();
        assert_eq!(m.string(p), Err(p + 64));
        assert_eq!(m.check(p + 63, 2, READ), Err(p + 64));
        assert_eq!(m.free(p + 1), None);
        assert_eq!(m.free(p), Some(24));
        assert_eq!(m.check(p, 1, READ), Err(p));
    }

    #[test]
    fn linker_can_scan_the_first_and_last_vectors_of_a_string() {
        let m = space();
        for n in 1..=128 {
            let p = m.alloc(n, 16);
            assert_eq!(m.check(p & !31, 32, READ), Ok(()));
            assert_eq!(m.check((p + n - 1) & !31, 32, READ), Ok(()));
            assert_eq!(m.check(p - 1, 1, READ), Err(p - 1));
            assert_eq!(m.free(p), Some(n));
        }
    }

    #[test]
    fn whole_pages_past_eof_fault_even_after_protect() {
        let m = space();
        let p = m.file(0, PAGE * 2, READ, &[1]).unwrap();
        assert_eq!(m.check(p, PAGE, READ), Ok(()));
        assert_eq!(m.check(p, PAGE + 1, READ), Err(p + P));
        m.protect(p, PAGE * 2, RW).unwrap();
        assert_eq!(m.check(p + P, PAGE, 0), Ok(()));
        assert_eq!(m.check(p + P, PAGE, WRITE), Err(p + P));
    }

    #[test]
    fn remap_preserves_rights_and_invalidates_both_caches() {
        let m = space();
        let a = m.map(0, PAGE, READ | EXEC, &[42]).unwrap();
        let b = m.map(0, PAGE, RW, &[5]).unwrap();
        assert_eq!(m.check(a, 4, EXEC), Ok(()));
        assert_eq!(m.check(b, 1, WRITE), Ok(()));
        assert_eq!(m.remap(a, PAGE, PAGE * 2, 0, 0), Err(12));
        assert_eq!(m.remap(a, PAGE, PAGE, 3, a), Err(EINVAL));
        assert_eq!(m.remap(a, PAGE, PAGE * 2, 3, b), Ok(b));
        assert_eq!(m.check(a, 1, EXEC), Err(a));
        assert_eq!(m.check(b, 1, WRITE), Err(b));
        assert_eq!(m.check(b, PAGE * 2, EXEC), Ok(()));
        let mut bytes = [0; PAGE + 1];
        m.read(b, &mut bytes).unwrap();
        assert_eq!(bytes[0], 42);
        assert_eq!(bytes[PAGE], 0);
    }

    #[test]
    fn cached_rights_follow_the_address_space() {
        let m = space();
        let a = m.map(0, 1, READ | EXEC, &[7]).unwrap();
        let other = m.clone();
        assert_eq!(m.check(a, PAGE, EXEC), Ok(()));
        assert_eq!(m.check(a, 1, READ), Ok(()));
        assert_ne!(m.recent[0].get(), 0);
        assert_ne!(m.recent[1].get(), 0);
        other.protect(a, PAGE, WRITE).unwrap();
        assert_eq!(m.check(a, 4, EXEC), Err(a));
        assert_eq!(m.check(a, 1, READ | WRITE), Err(a));
        m.write(a, &[9]).unwrap();
        other.unmap(a, 1).unwrap();
        assert_eq!(m.write(a, &[5]), Err(a));
        assert_eq!(m.check(a, 1, 0), Err(a));
        assert_eq!(other.map(0, PAGE, 0, &[]), Ok(a));
        assert_eq!(m.check(a, 1, 0), Ok(()));
        assert_eq!(m.check(a, 1, READ), Err(a));
        other.protect(a, PAGE, READ).unwrap();
        let mut b = [1; PAGE];
        m.read(a, &mut b).unwrap();
        assert!(b.iter().all(|&x| x == 0));
    }

    #[test]
    fn one_bad_page_leaves_the_whole_operation_undone() {
        let m = space();
        let a = m.map(0, PAGE * 8, RW, &[17; PAGE * 8]).unwrap();
        assert_eq!(m.map(0, 1, RW, &[]), Err(ENOMEM));
        m.unmap(a + 4 * P, 1).unwrap();
        assert_eq!(m.protect(a, PAGE * 6, READ), Err(ENOMEM));
        assert_eq!(m.check(a, PAGE * 4, RW), Ok(()));
        assert_eq!(m.write(a + P - 1, &[3; PAGE * 4]), Err(a + 4 * P));
        let mut b = [0; PAGE * 4];
        m.read(a, &mut b).unwrap();
        assert!(b.iter().all(|&x| x == 17));
        assert_eq!(m.read(a + P, &mut b), Err(a + 4 * P));
        assert!(b.iter().all(|&x| x == 17));
        assert_eq!(m.map(0, PAGE + 1, RW, &[]), Err(ENOMEM));
        assert_eq!(m.map(0, PAGE, RW, &[]), Ok(a + 4 * P));
        m.write(a + 4 * P - 4, &[5; 16]).unwrap();
        m.map(a + 4 * P, 3, READ, &[1, 2, 3]).unwrap();
        assert_eq!(m.write(a + 4 * P, &[5]), Err(a + 4 * P));
        let mut b = [0; 12];
        m.read(a + 4 * P - 4, &mut b).unwrap();
        assert_eq!(b, [5, 5, 5, 5, 1, 2, 3, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn invalid_ranges_and_permissions() {
        let m = space();
        let a = m.base();
        assert_eq!(m.map(a, 0, RW, &[]), Err(EINVAL));
        assert_eq!(m.map(a + 1, PAGE, RW, &[]), Err(EINVAL));
        assert_eq!(m.map(a, 1, RW, &[1, 2]), Err(EINVAL));
        assert_eq!(m.map(a, 1, 8, &[]), Err(EINVAL));
        assert_eq!(m.map(a - P, PAGE, RW, &[]), Err(ENOMEM));
        assert_eq!(m.map(a, usize::MAX, RW, &[]), Err(ENOMEM));
        assert_eq!(m.map(a, PAGE * 8, RW, &[]), Ok(a));
        assert_eq!(m.protect(a, PAGE, 0xff), Err(EINVAL));
        assert_eq!(m.unmap(a + P + 1, 1), Err(EINVAL));
        assert_eq!(m.unmap(a, usize::MAX), Err(ENOMEM));
        assert_eq!(m.check(a, PAGE * 8, RW), Ok(()));
        assert_eq!(m.check(a, PAGE * 8 + 1, RW), Err(a + 8 * P));
        assert_eq!(m.check(a, 1, 8), Err(a));
        assert_eq!(m.check(u64::MAX, 2, READ), Err(u64::MAX));
        assert_eq!(m.check(0, 1, READ), Err(0));
        assert_eq!(m.read(0, &mut []), Ok(()));
        // POSIX munmap tolerates unmapped tails and unmaps only the mapped overlap.
        assert_eq!(m.unmap(a + 7 * P, PAGE + 1), Ok(()));
        assert_eq!(m.check(a, PAGE * 7, RW), Ok(()));
        assert_eq!(m.check(a + 7 * P, 1, 0), Err(a + 7 * P));
    }

    #[test]
    fn sparse_arena_supports_large_reservations_and_partial_unmap() {
        fn layout(n: usize) -> Layout { Layout::from_size_align(n, PAGE * 4).unwrap() }
        unsafe fn release(p: *mut u8, n: usize) { dealloc(p, layout(n)); }
        let m = space();
        let n = (CHUNK + 8) * PAGE;
        let p = unsafe { alloc_zeroed(layout(n)) };
        let base = unsafe { m.arena(p, n, 0, release) }.unwrap();
        assert_eq!(m.check(base, n, 0), Ok(()));
        assert_eq!(m.check(base, 1, READ), Err(base));
        assert_eq!(m.protect(base + P, PAGE * 2, RW), Ok(()));
        m.write(base + P, &[9; PAGE * 2]).unwrap();
        assert_eq!(m.discard(base + P, PAGE), Ok(()));
        let mut b = [0; 2];
        m.read(base + P, &mut b[..1]).unwrap();
        m.read(base + 2 * P, &mut b[1..]).unwrap();
        assert_eq!(b, [0, 9]);
        // MAP_FIXED overwrite inside the second chunk
        let second = base + (CHUNK as u64) * P;
        assert_eq!(m.map(second, PAGE, READ, &[1, 2, 3]), Ok(second));
        let mut s = [0; 4];
        m.read(second, &mut s).unwrap();
        assert_eq!(s, [1, 2, 3, 0]);
        assert_eq!(m.write(second, &[4]), Err(second));
        // Partial unmap leaves rest mapped, full unmap drops arena.
        assert_eq!(m.unmap(base, CHUNK * PAGE), Ok(()));
        assert_eq!(m.check(base + P, 1, 0), Err(base + P));
        assert_eq!(m.check(second, PAGE, READ), Ok(()));
        assert_eq!(m.unmap(second, 8 * PAGE), Ok(()));
        assert_eq!(m.check(second, 1, 0), Err(second));
        assert!(m.arenas.borrow().is_empty());
    }

    #[test]
    fn extern_ranges_are_refcounted_and_bounded() {
        let m = space();
        let ext = Rc::new(Extern::default());
        *m.externs.borrow_mut() = Rc::downgrade(&ext);
        let mut buf = [0u8; 32];
        let p = buf.as_mut_ptr() as u64;
        expose_range(&ext, p, 16, false);
        expose_range(&ext, p, 16, false);
        assert_eq!(m.check(p, 16, READ), Ok(()));
        assert_eq!(m.check(p, 17, READ), Err(p + 16));
        assert_eq!(m.write(p, &[1]), Err(p));
        unexpose_range(&ext, p);
        assert_eq!(m.check(p, 16, READ), Ok(()));
        unexpose_range(&ext, p);
        assert_eq!(m.check(p, 1, READ), Err(p));
        m.expose(p, 16, true);
        m.write(p, &[7; 16]).unwrap();
        assert_eq!(&buf[..16], &[7; 16]);
        m.unexpose(p);
        assert_eq!(m.check(p, 1, READ), Err(p));
    }

    #[test]
    fn discard_allows_read_only_file_pages_and_rejects_writable_ones() {
        let m = space();
        let ro = m.file(0, PAGE, READ, &[5]).unwrap();
        assert_eq!(m.discard(ro, PAGE), Ok(()));
        let rw = m.file(0, PAGE, RW, &[5]).unwrap();
        assert_eq!(m.discard(rw, PAGE), Err(95));
    }

    #[cfg(all(target_os = "macos", target_arch = "aarch64"))]
    mod arm {
        use super::*;
        use crate::a64::cpu::{Cpu, Stop};

        fn program(m: &Rc<Pages>, op: u32) -> Cpu {
            let mut c = Cpu::default();
            c.memory = Some(m.clone());
            c.pc = m.map(m.base(), 4, EXEC, &op.to_le_bytes()).unwrap();
            c.x[0] = 42;
            c.x[2] = 43;
            c.v[0] = [44, 45];
            c
        }

        #[test]
        fn saved_cpu_observes_revocation_and_replacement() {
            let m = space();
            let mut c = program(&m, 0xf9000020); // str x0, [x1]
            let a = m.map(0, PAGE, RW, &[]).unwrap();
            c.x[1] = a;
            let mut saved = c.clone();
            assert_eq!(c.interpret(1), (Stop::Budget, 1));
            m.protect(a, PAGE, READ).unwrap();
            assert_eq!(saved.interpret(1), (Stop::Fault(a), 1));
            assert_eq!(saved.pc, m.base());
            m.unmap(m.base(), PAGE).unwrap();
            assert_eq!(saved.interpret(1), (Stop::Fault(m.base()), 1));
            m.map(m.base(), 4, EXEC, &0xf9400020u32.to_le_bytes()).unwrap(); // ldr x0, [x1]
            saved.x[0] = 0;
            drop(m);
            drop(c);
            assert_eq!(saved.interpret(1), (Stop::Budget, 1));
            assert_eq!(saved.x[0], 42);
            saved.pc += 1;
            assert_eq!(saved.interpret(1), (Stop::Fault(saved.pc), 1));
        }

        #[test]
        fn faults_precede_register_and_memory_changes() {
            let m = space();
            let edge = m.base() + 4 * P;
            m.map(edge - P, PAGE, RW, &[7; PAGE]).unwrap();
            m.map(edge, PAGE, 0, &[]).unwrap();
            // Post-index STR, LDR, STR/LDR Q, STP/LDP, ST1 with writeback, and interleaved ST2.
            for (op, before) in [(0xf8008420, 4), (0xf9400020, 4), (0x3d800020, 8), (0x3dc00020, 8),
                                 (0xa9000820, 8), (0xa9400820, 8), (0x4c9fa020, 16), (0x4c008020, 16)] {
                let mut c = program(&m, op);
                c.x[1] = edge - before;
                let old = c.clone();
                assert_eq!(c.interpret(1), (Stop::Fault(edge), 1), "{op:x}");
                assert_eq!((c.pc, c.x, c.v), (old.pc, old.x, old.v), "{op:x}");
                let mut b = [0; 32];
                m.read(edge - 32, &mut b).unwrap();
                assert_eq!(b, [7; 32], "{op:x}");
            }
        }

        #[test]
        fn atomics_cannot_write_through_read_permissions() {
            let m = space();
            let a = m.map(m.base() + P, PAGE, READ, &42u64.to_le_bytes()).unwrap();
            for op in [0xf8200022, 0xc8a07c22, 0xc8037c22] { // LDADD, CAS, STXR
                let mut c = program(&m, op);
                c.x[1] = a;
                c.excl = a;
                assert_eq!(c.interpret(1), (Stop::Fault(a), 1));
                let mut b = [0; 8];
                m.read(a, &mut b).unwrap();
                assert_eq!(u64::from_le_bytes(b), 42);
            }
            m.protect(a, PAGE, RW).unwrap();
            let mut c = program(&m, 0xc8a07c22);
            c.x[1] = a + 1;
            assert_eq!(c.interpret(1), (Stop::Fault(a + 1), 1));
            c.x[1] = a;
            assert_eq!(c.interpret(1), (Stop::Budget, 1));
            assert_eq!(c.ld::<u64>(a), 43);
        }
    }
}
