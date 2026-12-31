//! MPEG-2 video, the Main profile: progressive frames, 4:2:0, 8 bits — what a broadcast sends. The headers of
//! pictures are read here; the pictures themselves are decoded by the video unit of the host's graphics card
//! (`Host::film`), or not at all if the computer has none. Field pictures and other chroma formats are not taken.
pub mod dxva;
pub use crate::video::*;
use dxva::*;
use std::cell::RefCell;
use std::rc::Rc;

/// MPEG-2 decoded by the video unit of the host's graphics card. `decode` gets one picture: picture parameters, quantiser
/// matrices, and slices that go with them, and returns luma and chroma (4:2:0, tightly packed: chroma half as wide and
/// high) or why it could not. The picture parameters tell the width and height in macroblocks.
///
/// The indices in the picture parameters (`wDecodedPictureIndex`, `wForwardRefPictureIndex`, ...) are the caller's:
/// a surface keeps the picture that was decoded into it until another picture is decoded into the same one, and the
/// caller hands out indices that are not in use. The hardware surfaces belong to the host.
pub trait Film {
    fn decode(&mut self, pic: &PictureParameters, qm: &QmatrixData, slices: &[SliceInfo], stream: &[u8]) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>), String>;
}
/// The video unit of one decoder; shared by the reader that reads headers and the one that decodes, kept across a flush
pub type Unit = Rc<RefCell<Option<Box<dyn Film>>>>;

/// zigzag scan order → row by row
const ZZ: [usize; 64] = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28, 35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];
/// The intra quantiser matrix that MPEG-2 has when the stream does not give one, row by row
const INTRA: [u16; 64] = [8, 16, 19, 22, 26, 27, 29, 34, 16, 16, 22, 24, 27, 29, 34, 37, 19, 22, 26, 27, 29, 34, 34, 38, 22, 22, 26, 27, 29, 34, 37, 40, 22, 26, 27, 29, 32, 35, 40, 48, 26, 27, 29, 32, 35, 40, 48, 58, 26, 27, 29, 34, 38, 46, 56, 69, 27, 29, 35, 38, 46, 56, 69, 83];
/// mb_incr: (code, bits) for 0..33, then escape (33), stuffing (34) and the end of a slice (35)
const INCR: [(u32, u8); 36] = [(1, 1), (3, 3), (2, 3), (3, 4), (2, 4), (3, 5), (2, 5), (7, 7), (6, 7), (0xb, 8), (0xa, 8), (9, 8), (8, 8), (7, 8), (6, 8), (0x17, 10), (0x16, 10), (0x15, 10), (0x14, 10), (0x13, 10), (0x12, 10), (0x23, 11), (0x22, 11), (0x21, 11), (0x20, 11), (0x1f, 11), (0x1e, 11), (0x1d, 11), (0x1c, 11), (0x1b, 11), (0x1a, 11), (0x19, 11), (0x18, 11), (8, 11), (0xf, 11), (0, 8)];
/// Surfaces that hold reference pictures: more than the two an MPEG-2 stream needs, so that a new picture never lands on one
const SLOTS: u16 = 5;

struct Bits<'a> { d: &'a [u8], p: usize }
impl<'a> Bits<'a> {
    fn new(d: &'a [u8]) -> Bits<'a> { Bits { d, p: 0 } }
    fn u(&mut self, n: u32) -> u32 {
        let mut v = 0;
        for _ in 0..n { let b = self.d.get(self.p >> 3).copied().unwrap_or(0); v = v << 1 | (b >> (7 - (self.p & 7)) & 1) as u32; self.p += 1; }
        v
    }
    fn flag(&mut self) -> bool { self.u(1) != 0 }
}
/// Quantiser matrices in the order of the stream (zigzag), with their defaults
#[derive(Clone)]
struct Mat { intra: [u16; 64], non: [u16; 64], cintra: [u16; 64], cnon: [u16; 64] }
impl Default for Mat {
    fn default() -> Mat { let mut i = [0u16; 64]; for k in 0..64 { i[k] = INTRA[ZZ[k]]; } Mat { intra: i, non: [16; 64], cintra: i, cnon: [16; 64] } }
}
/// What the sequence header says about the pictures
struct Seq { w: usize, h: usize, crop: [usize; 4], mbw: usize, mbh: usize }
/// The fields of the picture coding extension, or what an MPEG-1 stream has instead
#[derive(Clone, Copy)]
struct Ext { fcode: [u8; 4], dc: u8, structure: u8, tff: bool, fpf: bool, cmv: bool, qst: bool, ivf: bool, alt: bool, rff: bool, c420: bool, pf: bool }
impl Default for Ext { fn default() -> Ext { Ext { fcode: [1; 4], dc: 0, structure: 3, tff: false, fpf: true, cmv: false, qst: false, ivf: false, alt: false, rff: false, c420: true, pf: true } } }
/// The picture that is being read
struct Cur { to: Rc<Frame>, ty: u8, w: usize, h: usize, ext: Ext, buf: Vec<u8>, slices: Vec<(SliceInfo, usize)> }
struct Ref { slot: u16 }
/// What is remembered from one picture to the next
struct State {
    t: Told, seq: Option<Rc<Seq>>, base: (u32, u32), more: (u32, u32), mat: Mat,
    cur: Option<Cur>, last: Option<Ref>, next: Option<Ref>, slot: u16, gop: i32, prev: u16,
    low_delay: bool, prog: bool, /* the video unit of the host, only in the reader that decodes */ unit: Unit,
}
pub fn reader(unit: Unit) -> Box<dyn Reader> { Box::new(State { mat: Mat::default(), unit, ..Default::default() }) }
impl Default for State {
    fn default() -> State { State { t: Told::default(), seq: None, base: (0, 0), more: (0, 0), mat: Mat::default(), cur: None, last: None, next: None, slot: 0, gop: 0, prev: 0, low_delay: false, prog: true, unit: Unit::default() } }
}
impl State {
    /// Sizes from the sequence header and its extension: whole macroblocks, and the part to show
    fn dims(&mut self) {
        let (h, v) = (self.base.0 | self.more.0 << 12, self.base.1 | self.more.1 << 12);
        if h == 0 || v == 0 || h > 4096 || v > 4096 { self.seq = None; return; }
        let (mbw, mbh) = ((h as usize).div_ceil(16), (v as usize).div_ceil(16));
        let same = self.seq.as_ref().map_or(false, |s| s.mbw == mbw && s.mbh == mbh);
        if same { return; }
        self.seq = Some(Rc::new(Seq { w: mbw * 16, h: mbh * 16, crop: [0, 0, h as usize, v as usize], mbw, mbh }));
        self.last = None;
        self.next = None;
    }
    fn picture(&mut self, d: &[u8], pts: i64) -> Option<()> {
        let mut b = Bits::new(&d[1..]);
        let tref = b.u(10) as u16;
        let ty = b.u(3) as u8;
        b.u(16);
        if !(1..=3).contains(&ty) { return None; }
        let mut ext = Ext::default();
        if ty != 1 { b.flag(); let f = b.u(3) as u8; ext.fcode = [f.max(1); 4]; }
        if ty == 3 { b.flag(); let f = b.u(3) as u8; ext.fcode[2] = f.max(1); ext.fcode[3] = f.max(1); }
        let (w, h, crop) = { let sq = self.seq.clone()?; (sq.w, sq.h, sq.crop) };
        self.finish();
        if ty != 3 {
            if tref < self.prev { self.gop += 1; }
            self.prev = tref;
        }
        let poc = self.gop * 2048 + tref as i32;
        self.t.ids += 1;
        let id = self.t.ids;
        let make = || Frame { w, h, crop, px: Px::new(w * h * 3 / 2), pts, bt709: wide(w, h), key: ty == 1, poc, id, refd: ty != 3, ..Default::default() };
        let to = if self.t.job == Job::Plan { self.t.promise(make()) } else { self.t.promised(make) };
        if self.t.job == Job::Decode { to.px.open(&*to); }
        self.cur = Some(Cur { to, ty, w, h, ext, buf: vec![], slices: vec![] });
        Some(())
    }
    fn sequence(&mut self, d: &[u8]) {
        let mut b = Bits::new(&d[1..]);
        let (h, v) = (b.u(12), b.u(12));
        b.u(4 + 4 + 18 + 1 + 10 + 1);
        if b.flag() { for k in 0..64 { let x = b.u(8) as u16; self.mat.intra[k] = x; self.mat.cintra[k] = x; } }
        if b.flag() { for k in 0..64 { let x = b.u(8) as u16; self.mat.non[k] = x; self.mat.cnon[k] = x; } }
        self.base = (h, v);
        self.more = (0, 0);
        self.dims();
    }
    /// 0xB5: sequence extension (1), quantiser matrices (3), picture coding extension (8)
    fn extension(&mut self, d: &[u8]) {
        let id = d.get(1).map_or(0, |b| b >> 4);
        let mut b = Bits::new(&d[1..]);
        match id {
            1 => {
                b.u(4 + 8);
                self.prog = b.flag();
                let chroma = b.u(2);
                self.more = (b.u(2), b.u(2));
                b.u(12 + 8);
                self.low_delay = b.flag();
                if chroma != 1 { self.seq = None; return; }
                self.dims();
            }
            3 => {
                b.u(4);
                for k in 0..4 {
                    if b.flag() {
                        let mut m = [0u16; 64];
                        for x in &mut m { *x = b.u(8) as u16; }
                        match k { 0 => { self.mat.intra = m; self.mat.cintra = m; } 1 => { self.mat.non = m; self.mat.cnon = m; } 2 => self.mat.cintra = m, _ => self.mat.cnon = m }
                    }
                }
            }
            8 => {
                b.u(4);
                let mut x = Ext::default();
                for f in &mut x.fcode { *f = (b.u(4) as u8).max(1); }
                x.dc = b.u(2) as u8;
                x.structure = b.u(2) as u8;
                x.tff = b.flag(); x.fpf = b.flag(); x.cmv = b.flag(); x.qst = b.flag(); x.ivf = b.flag(); x.alt = b.flag(); x.rff = b.flag(); x.c420 = b.flag(); x.pf = b.flag();
                if let Some(c) = self.cur.as_mut() { c.ext = x; }
            }
            _ => {}
        }
    }
    /// A slice: where it starts, its quantiser, and where its macroblocks begin
    fn slice(&mut self, d: &[u8]) {
        let c = match self.cur.as_mut() { Some(c) => c, None => return };
        let sq = match &self.seq { Some(s) => s.clone(), None => return };
        let row = (d[0] - 1) as usize;
        if row >= sq.mbh { return; }
        let mut b = Bits::new(&d[1..]);
        let q = b.u(5) as u16;
        while b.flag() { b.u(8); }
        // where the first macroblock begins: the start code, the quantiser and its stuffing, and the skip to the first one
        let head = (32 + b.p) as u16;
        let mut mbx = 0i32;
        loop {
            let mut code = 0u32;
            let mut sym = None;
            for len in 1..=11u8 {
                code = code << 1 | b.u(1);
                if let Some(k) = INCR.iter().position(|&(c, l)| l == len && c == code) { sym = Some(k); break; }
            }
            match sym { Some(s) if s < 33 => { mbx += s as i32; break; } Some(33) => mbx += 33, Some(34) => {} Some(_) => return, None => return }
            if mbx > 4096 { return; }
        }
        if mbx as usize >= sq.mbw { return; }
        // the driver finds the first macroblock itself; the offset is where the slice's own data begins before the skip
        let off = head;
        let first = row * sq.mbw + mbx as usize;
        let at = c.buf.len();
        c.buf.extend([0, 0, 1, d[0]]);
        c.buf.extend(&d[1..]);
        let size = (c.buf.len() - at) as u32;
        c.slices.push((SliceInfo { wHorizontalPosition: mbx as u16, wVerticalPosition: row as u16, dwSliceBitsInBuffer: size * 8, dwSliceDataLocation: at as u32, bStartCodeBitOffset: 0, bReservedBits: 0, wMBbitOffset: off, wNumberMBsInSlice: first as u16, wQuantizerScaleCode: q, wBadSliceChopping: 0 }, first));
    }
    /// A slot that is not the forward or the backward reference
    fn slot_for(&mut self, fwd: Option<u16>, bwd: Option<u16>) -> u16 {
        for _ in 0..SLOTS { let s = self.slot; self.slot = (s + 1) % SLOTS; if Some(s) != fwd && Some(s) != bwd { return s; } }
        0
    }
    /// Decode the picture that was read: `film` by the video unit, or grey
    fn show(&mut self, cur: &Cur) {
        let grey = |f: &Frame| { if f.px.len() > 0 { let p = f.px.as_ptr() as *mut u8; unsafe { std::ptr::write_bytes(p, 128, f.px.len()); } } };
        let (w, h) = (cur.w, cur.h);
        if cur.ext.structure != 3 || cur.slices.is_empty() { grey(&cur.to); self.t.bad += 1; return; }
        // a B picture is made from the one before it and the one after it; a P picture from the one before it, which is the newest reference there is
        let fwd = (if cur.ty == 3 { self.last.as_ref() } else if cur.ty == 2 { self.next.as_ref() } else { None }).map(|r| r.slot);
        let bwd = if cur.ty == 3 { self.next.as_ref().map(|r| r.slot) } else { None };
        let slot = self.slot_for(fwd, bwd);
        let e = cur.ext;
        let pp = PictureParameters {
            wDecodedPictureIndex: slot,
            wForwardRefPictureIndex: fwd.unwrap_or(0xffff),
            wBackwardRefPictureIndex: bwd.unwrap_or(0xffff),
            wPicWidthInMBminus1: (w / 16 - 1) as u16, wPicHeightInMBminus1: (h / 16 - 1) as u16,
            bMacroblockWidthMinus1: 15, bMacroblockHeightMinus1: 15, bBlockWidthMinus1: 7, bBlockHeightMinus1: 7, bBPPminus1: 7,
            bPicStructure: e.structure, bSecondField: 0, bPicIntra: (cur.ty == 1) as u8, bPicBackwardPrediction: (cur.ty == 3) as u8,
            bChromaFormat: 1, bPicScanFixed: 1, bPicScanMethod: e.alt as u8,
            wBitstreamFcodes: (e.fcode[0] as u16) << 12 | (e.fcode[1] as u16) << 8 | (e.fcode[2] as u16) << 4 | e.fcode[3] as u16,
            wBitstreamPCEelements: (e.dc as u16) << 14 | (e.structure as u16) << 12 | (e.tff as u16) << 11 | (e.fpf as u16) << 10 | (e.cmv as u16) << 9 | (e.qst as u16) << 8 | (e.ivf as u16) << 7 | (e.alt as u16) << 6 | (e.rff as u16) << 5 | (e.c420 as u16) << 4 | (e.pf as u16) << 3,
            ..Default::default()
        };
        let qm = QmatrixData { bNewQmatrix: [1; 4], Qmatrix: [self.mat.intra, self.mat.non, self.mat.cintra, self.mat.cnon] };
        let total = (w / 16) * (h / 16);
        let mut slices: Vec<SliceInfo> = cur.slices.iter().map(|(s, _)| *s).collect();
        for i in 0..slices.len() { let first = cur.slices[i].1; slices[i].wNumberMBsInSlice = if i + 1 < slices.len() { (cur.slices[i + 1].1 - first) as u16 } else { (total - first) as u16 }; }
        let r = match self.unit.borrow_mut().as_mut() { Some(d) => d.decode(&pp, &qm, &slices, &cur.buf), None => Err("no video unit on this computer".to_string()) };
        match r {
            Ok((y, u, v)) => {
                let (c, f) = ((w / 2) * (h / 2), &cur.to);
                if y.len() < w * h || u.len() < c || v.len() < c { grey(f); self.t.bad += 1; return; }
                let (o1, _) = f.plane(1);
                let (o2, _) = f.plane(2);
                // the promise's memory is written directly: its `Px` is not ours to borrow mutably
                unsafe {
                    let p = f.px.as_ptr() as *mut u8;
                    std::ptr::copy_nonoverlapping(y.as_ptr(), p, w * h);
                    std::ptr::copy_nonoverlapping(u.as_ptr(), p.add(o1), c);
                    std::ptr::copy_nonoverlapping(v.as_ptr(), p.add(o2), c);
                }
            }
            Err(_) => { grey(&cur.to); self.t.bad += 1; }
        }
        // what a picture of each kind leaves behind for the pictures that come next: an I or P picture becomes the newest reference, a B picture keeps what it was made from
        if cur.ty != 3 { self.last = self.next.take(); self.next = Some(Ref { slot }); }
    }
}
impl Reader for State {
    fn told(&mut self) -> &mut Told { &mut self.t }
    fn heard(&self) -> &Told { &self.t }
    fn fresh(&self, same: bool) -> Box<dyn Reader> {
        // the reader that only reads headers of the next pictures has no unit; the one that decodes keeps it
        let unit = if same { self.unit.clone() } else { Unit::default() };
        if !same { return Box::new(State { unit, ..Default::default() }); }
        Box::new(State { seq: self.seq.clone(), base: self.base, more: self.more, mat: self.mat.clone(), low_delay: self.low_delay, gop: self.gop, prev: self.prev, unit, ..Default::default() })
    }
    fn first(&self, d: &[u8]) -> bool { d.first() == Some(&0) }
    fn now(&self) -> Option<&Rc<Frame>> { self.cur.as_ref().map(|c| &c.to) }
    fn size(&self) -> Option<(usize, usize, [usize; 4])> { self.seq.as_ref().map(|s| (s.w, s.h, s.crop)) }
    fn step(&mut self, _: &mut usize) -> bool { true }
    fn nal(&mut self, d: &[u8], pts: i64) -> Option<()> {
        let code = *d.first()?;
        match code {
            0x00 => return self.picture(d, pts),
            0xB3 => self.sequence(d),
            0xB5 => self.extension(d),
            0xB7 => { self.finish(); self.last = None; self.next = None; }
            0x01..=0xAF => if self.t.job == Job::Decode { self.slice(d); },
            _ => {}
        }
        Some(())
    }
    fn finish(&mut self) {
        let mut cur = match self.cur.take() { Some(c) => c, None => return };
        match self.t.job {
            Job::Plan => {
                // pictures are decoded in one order and seen in another: one is held back for the picture after it that
                // others are made from, and of the rest the one with the earliest time goes out (B pictures are seen
                // before the picture they were decoded after). A feed that says its pictures come late keeps none.
                self.t.wait.push(cur.to);
                self.t.show(if self.low_delay { 0 } else { 1 });
            }
            Job::Decode => { self.show(&cur); self.t.kept(&cur.to); }
            Job::Pass => { self.t.job = Job::Decode; }
        }
        cur.buf.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A video unit that writes what it is given: M2V=in.m2v M2V_OUT=out.bin cargo test -p tinydroid-core mpeg2_dump -- --nocapture
    struct Dump(std::fs::File);
    impl Film for Dump {
        fn decode(&mut self, pp: &PictureParameters, qm: &QmatrixData, slices: &[SliceInfo], stream: &[u8]) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>), String> {
            use std::io::Write;
            let sb = unsafe { std::slice::from_raw_parts(slices.as_ptr() as *const u8, slices.len() * std::mem::size_of::<SliceInfo>()) };
            let mut r = Vec::new();
            r.extend(dxva::as_bytes(pp)); r.extend(dxva::as_bytes(qm));
            r.extend((slices.len() as u32).to_le_bytes()); r.extend(sb);
            r.extend((stream.len() as u32).to_le_bytes()); r.extend(stream);
            self.0.write_all(&r).map_err(|e| e.to_string())?;
            let (w, h) = ((pp.wPicWidthInMBminus1 as usize + 1) * 16, (pp.wPicHeightInMBminus1 as usize + 1) * 16);
            Ok((vec![0; w * h], vec![0; w * h / 4], vec![0; w * h / 4]))
        }
    }
    /// The head of a stream in pictures, each with the headers that come before it: the whole file up to the first picture with the fields of the sequence, and after that each picture with what follows it.
    fn pictures(d: &[u8]) -> Vec<(usize, usize)> {
        let (mut at, mut pic, mut head) = (vec![], None, None);
        let mut i = 0;
        while i + 3 < d.len() {
            if d[i] == 0 && d[i + 1] == 0 && d[i + 2] == 1 {
                if head.is_none() { head = Some(i); }
                if d[i + 3] == 0 { if let Some(p) = pic.replace(i) { at.push((p, i)); } }
                i += 3;
            } else { i += 1; }
        }
        if let Some(p) = pic { at.push((p, d.len())); }
        if let Some((p, _)) = at.first_mut() { *p = head.unwrap_or(0); }
        at
    }
    #[test]
    fn mpeg2_dump() {
        let (Ok(src), Ok(out)) = (std::env::var("M2V"), std::env::var("M2V_OUT")) else { return };
        let d = std::fs::read(&src).unwrap();
        let unit: Unit = Rc::new(RefCell::new(Some(Box::new(Dump(std::fs::File::create(&out).unwrap())))));
        let mut dec = Decoder::mpeg2(unit);
        let mut order = vec![];
        for (n, (a, b)) in pictures(&d).into_iter().enumerate() {
            dec.push(&d[a..b], n as i64);
            while dec.due() { dec.work(100000); }
            while let Some(f) = dec.frame() { order.push(f.pts); f.look(); }
        }
        dec.drain();
        while dec.due() { dec.work(100000); }
        while let Some(f) = dec.frame() { order.push(f.pts); f.look(); }
        println!("{} pictures shown, {} bad: {:?}", order.len(), dec.bad(), &order[..order.len().min(16)]);
    }
}
