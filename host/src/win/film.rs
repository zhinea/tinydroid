//! MPEG-2 through the video unit of the graphics card (D3D11VA). Nothing is done until the first picture: then the device
//! is made, and for each picture size a decoder and a row of NV12 surfaces, one per reference index the caller uses.
//! Each decoded picture is copied out to a staging texture and taken apart into three planes.
#![allow(non_snake_case)]
use super::api::*;
use std::ffi::c_void;
use tinydroid_core::mpeg2::dxva::{self, QmatrixData, SliceInfo};
use tinydroid_core::mpeg2::Film;

#[repr(C)] #[derive(Clone, Copy, PartialEq)] struct Guid { d1: u32, d2: u16, d3: u16, d4: [u8; 8] }
const fn g(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> Guid { Guid { d1, d2, d3, d4 } }
const IID_VIDEO_DEVICE: Guid = g(0x10ec4d5b, 0x975a, 0x4689, [0xb9, 0xe4, 0xd0, 0xaa, 0xc3, 0x0f, 0xe3, 0x33]);
const IID_VIDEO_CONTEXT: Guid = g(0x61f21c45, 0x3c0e, 0x4a74, [0x9c, 0xea, 0x67, 0x10, 0x0d, 0x9a, 0xd5, 0xe4]);
const MPEG2_VLD: Guid = g(0xee27417f, 0x5e28, 0x4e65, [0xbe, 0xea, 0x1d, 0x26, 0xb5, 0x08, 0xad, 0xc9]);
const NOENCRYPT: Guid = g(0x1b81bed0, 0xa0c7, 0x11d3, [0xb9, 0x84, 0x00, 0xc0, 0x4f, 0x2e, 0x73, 0xc5]);
const NV12: u32 = 103;
const E_PENDING: i32 = 0x8000000a_u32 as i32;
const SLICES: usize = 32;

/// What all of D3D11 shares: the device, its context, and the video faces of both
struct Dev { dev: *mut c_void, ctx: *mut c_void, vdev: *mut c_void, vctx: *mut c_void }
#[repr(C)] struct VideoDesc { guid: Guid, w: u32, h: u32, format: u32 }
#[repr(C)] #[derive(Clone, Copy)] struct Config {
    bitstream: Guid, mb: Guid, resid: Guid,
    raw: u32, raster: u32, host: u32, resid8: u32, sub: u32, clip: u32, inter: u32, unsigned: u32, accel: u32, scan: u32, idct: u32, coefs: u32,
    targets: u16, specific: u16,
}
#[repr(C)] struct OutDesc { profile: Guid, dim: u32, slice: u32 }
#[repr(C)] #[derive(Clone, Copy)] struct Enc { a: u32, b: u32, c: u32 }
#[repr(C)] #[derive(Clone, Copy)] struct BufDesc {
    ty: u32, index: u32, offset: u32, size: u32, first: u32, mbs: u32, w: u32, h: u32, stride: u32, bits: u32,
    iv: usize, ivsize: u32, partial: i32, enc: Enc,
}
#[repr(C)] struct TexDesc { w: u32, h: u32, mips: u32, array: u32, format: u32, samples: u32, quality: u32, usage: u32, bind: u32, access: u32, misc: u32 }
#[repr(C)] struct Mapped { data: *mut u8, pitch: u32, depth: u32 }

/// For each picture size: the decoder and its surfaces
struct Job { w: u32, h: u32, dec: *mut c_void, surf: *mut c_void, views: [*mut c_void; SLICES], stage: *mut c_void }
/// Created by the host; the graphics card is asked for on the first picture. `bad` remembers a first time that did not work.
pub struct Decoder { made: bool, bad: Option<String>, dev: Option<Dev>, job: Option<Job> }
impl Decoder {
    pub fn new() -> Decoder { Decoder { made: false, bad: None, dev: None, job: None } }
    /// The device, made the first time it is asked for
    fn dev(&mut self) -> Result<&Dev, String> {
        if !self.made {
            self.made = true;
            match dev() { Ok(d) => self.dev = Some(d), Err(e) => self.bad = Some(e) }
        }
        match (&self.dev, &self.bad) { (Some(d), _) => Ok(d), (None, Some(e)) => Err(e.clone()), _ => Err("no graphics card for video".into()) }
    }
    /// Drop the decoder and its surfaces (the picture size is not the same any more, or the device did not make them)
    fn free(&mut self) {
        let Some(j) = self.job.take() else { return };
        let Some(d) = &self.dev else { return };
        unsafe {
            for v in j.views { if !v.is_null() { let f: unsafe extern "system" fn(*mut c_void) -> u32 = call(v, 2); f(v); } }
            for p in [j.stage, j.surf, j.dec] { if !p.is_null() { let f: unsafe extern "system" fn(*mut c_void) -> u32 = call(p, 2); f(p); } }
            let f: unsafe extern "system" fn(*mut c_void) -> u32 = call(d.ctx, 111);
            f(d.ctx);
        }
    }
    /// The decoder, surfaces and staging texture for a picture of this size, if they are not there already
    fn job(&mut self, w: u32, h: u32) -> Result<(), String> {
        if self.job.as_ref().is_some_and(|j| j.w == w && j.h == h) { return Ok(()); }
        self.free();
        self.dev()?;
        match make(self.dev.as_ref().unwrap(), w, h) {
            Ok(j) => { self.job = Some(j); Ok(()) }
            // the device is let go of as well: it may be the reason, and a new one costs nothing until the next picture
            Err(e) => { self.free(); self.dev = None; self.made = false; Err(e) }
        }
    }
}
/// The device of the graphics card that decodes video
fn dev() -> Result<Dev, String> {
    unsafe {
        let p = far("d3d11.dll", c"D3D11CreateDevice");
        if p == 0 { return Err("no d3d11.dll".into()); }
        let make: unsafe extern "system" fn(*mut c_void, u32, H, u32, *const c_void, u32, u32, *mut *mut c_void, *mut u32, *mut *mut c_void) -> i32 = std::mem::transmute(p);
        let (mut dev, mut ctx, mut level) = (std::ptr::null_mut(), std::ptr::null_mut(), 0u32);
        // hardware, with video support: 0x800
        let hr = make(std::ptr::null_mut(), 1, 0, 0x800, std::ptr::null(), 0, 7, &mut dev, &mut level, &mut ctx);
        if hr < 0 || dev.is_null() || ctx.is_null() { return Err(format!("D3D11CreateDevice: {hr:#x}")); }
        let mut vdev = std::ptr::null_mut();
        let f: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32 = call(dev, 0);
        let hr = f(dev, &IID_VIDEO_DEVICE, &mut vdev);
        if hr < 0 || vdev.is_null() { return Err(format!("no ID3D11VideoDevice: {hr:#x}")); }
        let mut vctx = std::ptr::null_mut();
        let f: unsafe extern "system" fn(*mut c_void, *const Guid, *mut *mut c_void) -> i32 = call(ctx, 0);
        let hr = f(ctx, &IID_VIDEO_CONTEXT, &mut vctx);
        if hr < 0 || vctx.is_null() { return Err(format!("no ID3D11VideoContext: {hr:#x}")); }
        Ok(Dev { dev, ctx, vdev, vctx })
    }
}
/// The `n`th function of a COM object
unsafe fn call<T>(o: *mut c_void, n: usize) -> T { let vt = *(o as *const *const usize); std::mem::transmute_copy(&*vt.add(n)) }
/// A decoder with the surfaces of a picture size, or why there is none
fn make(d: &Dev, w: u32, h: u32) -> Result<Job, String> {
    unsafe {
        let (vdev, dev) = (d.vdev, d.dev);
        let desc = VideoDesc { guid: MPEG2_VLD, w, h, format: NV12 };
        // the profile has to be in the card's list, and NV12 has to be a format it decodes to
        // QueryInterface 0, AddRef 1, Release 2, CreateVideoDecoder 3, CreateVideoDecoderOutputView 7, then 11..15
        let profiles: unsafe extern "system" fn(*mut c_void) -> u32 = call(vdev, 11);
        let profile: unsafe extern "system" fn(*mut c_void, u32, *mut Guid) -> i32 = call(vdev, 12);
        let mut listed = false;
        for i in 0..profiles(vdev) {
            let mut g: Guid = std::mem::zeroed();
            if profile(vdev, i, &mut g) >= 0 && g == MPEG2_VLD { listed = true; break; }
        }
        if !listed { return Err("this graphics card has no MPEG-2 VLD decoder".into()); }
        let check: unsafe extern "system" fn(*mut c_void, *const Guid, u32, *mut i32) -> i32 = call(vdev, 13);
        let mut fine = 0i32;
        let hr = check(vdev, &MPEG2_VLD, NV12, &mut fine);
        if hr < 0 || fine == 0 { return Err(format!("MPEG-2 VLD does not take NV12 here: {hr:#x}")); }
        let count: unsafe extern "system" fn(*mut c_void, *const VideoDesc, *mut u32) -> i32 = call(vdev, 14);
        let mut n = 0u32;
        let hr = count(vdev, &desc, &mut n);
        if hr < 0 || n == 0 { return Err(format!("no MPEG2 VLD config for {w}x{h}: {hr:#x}")); }
        let get: unsafe extern "system" fn(*mut c_void, *const VideoDesc, u32, *mut Config) -> i32 = call(vdev, 15);
        let mut cfg: Option<Config> = None;
        for i in 0..n {
            let mut c: Config = std::mem::zeroed();
            if get(vdev, &desc, i, &mut c) < 0 || c.raw != 1 { continue; }
            if cfg.is_none() || c.bitstream == NOENCRYPT { cfg = Some(c); if c.bitstream == NOENCRYPT { break; } }
        }
        let Some(cfg) = cfg else { return Err(format!("no MPEG2 VLD config with plain bitstream for {w}x{h}")); };
        let mut j = Job { w, h, dec: std::ptr::null_mut(), surf: std::ptr::null_mut(), views: [std::ptr::null_mut(); SLICES], stage: std::ptr::null_mut() };
        let tex: unsafe extern "system" fn(*mut c_void, *const TexDesc, *const c_void, *mut *mut c_void) -> i32 = call(dev, 5);
        let texdesc = |array: u32, bind: u32, usage: u32, access: u32| TexDesc { w, h, mips: 1, array, format: NV12, samples: 1, quality: 0, usage, bind, access, misc: 0 };
        // the surfaces that the caller's indices name: the decoder writes into them and reads them again
        let hr = tex(dev, &texdesc(SLICES as u32, 0x200 | 0x8, 0, 0), std::ptr::null(), &mut j.surf);
        if hr < 0 { return Err(format!("decoder surface {w}x{h}: {hr:#x}")); }
        let view: unsafe extern "system" fn(*mut c_void, *mut c_void, *const OutDesc, *mut *mut c_void) -> i32 = call(vdev, 7);
        for i in 0..SLICES {
            let od = OutDesc { profile: MPEG2_VLD, dim: 1, slice: i as u32 };
            let hr = view(vdev, j.surf, &od, &mut j.views[i]);
            if hr < 0 { return Err(format!("output view {i}: {hr:#x}")); }
        }
        // where the picture is read from: one, and only the processor touches it
        let hr = tex(dev, &texdesc(1, 0, 3, 0x20000), std::ptr::null(), &mut j.stage);
        if hr < 0 { return Err(format!("staging texture {w}x{h}: {hr:#x}")); }
        let create: unsafe extern "system" fn(*mut c_void, *const VideoDesc, *const Config, *mut *mut c_void) -> i32 = call(vdev, 3);
        let hr = create(vdev, &desc, &cfg, &mut j.dec);
        if hr < 0 { return Err(format!("CreateVideoDecoder {w}x{h}: {hr:#x}")); }
        Ok(j)
    }
}
impl Film for Decoder {
    fn decode(&mut self, pic: &dxva::PictureParameters, qm: &QmatrixData, slices: &[SliceInfo], stream: &[u8]) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>), String> {
        let w = (pic.wPicWidthInMBminus1 as usize + 1) * 16;
        let h = (pic.wPicHeightInMBminus1 as usize + 1) * 16;
        let i = pic.wDecodedPictureIndex as usize;
        if i >= SLICES { return Err(format!("surface {i} is not one of {SLICES}")); }
        let mb = (pic.wPicWidthInMBminus1 as usize + 1) * (pic.wPicHeightInMBminus1 as usize + 1);
        if mb > 32768 { return Err(format!("{mb} macroblocks in one picture")); }
        self.job(w as u32, h as u32)?;
        let d = self.dev.as_ref().unwrap();
        let j = self.job.as_ref().unwrap();
        let bytes = |o: *const c_void, n: usize| -> &[u8] { unsafe { std::slice::from_raw_parts(o as *const u8, n) } };
        // the driver reads a byte past the end of a slice that is followed by another one (it looks at the next start code)
        let mut sl2: Vec<SliceInfo> = slices.to_vec();
        if sl2.len() > 1 { for k in 0..sl2.len() - 1 { sl2[k].dwSliceBitsInBuffer += 8; } }
        // picture, quantiser, bitstream, slice control — in this order
        let parts: [(u32, &[u8], u32); 4] = [(0, dxva::as_bytes(pic), 0), (4, dxva::as_bytes(qm), 0), (6, stream, mb as u32), (5, bytes(sl2.as_ptr() as *const c_void, std::mem::size_of_val(&sl2[..])), mb as u32)];
        unsafe {
            let begin: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut c_void, u32, *const c_void) -> i32 = call(d.vctx, 9);
            let mut tries = 0;
            let mut hr;
            loop {
                hr = begin(d.vctx, j.dec, j.views[i], 0, std::ptr::null());
                if hr != E_PENDING || tries >= 50 { break; }
                tries += 1;
                Sleep(2);
            }
            if hr < 0 { return Err(format!("DecoderBeginFrame: {hr:#x}")); }
            // the picture's own buffers, which the driver fills with what we give it
            let mut buf = [std::ptr::null_mut::<c_void>(); 4];
            let get: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *mut u32, *mut *mut c_void) -> i32 = call(d.vctx, 7);
            let put: unsafe extern "system" fn(*mut c_void, *mut c_void, u32) -> i32 = call(d.vctx, 8);
            let end: unsafe extern "system" fn(*mut c_void, *mut c_void) -> i32 = call(d.vctx, 10);
            let mut descs = [BufDesc { ty: 0, index: 0, offset: 0, size: 0, first: 0, mbs: 0, w: 0, h: 0, stride: 0, bits: 0, iv: 0, ivsize: 0, partial: 0, enc: Enc { a: 0, b: 0, c: 0 } }; 4];
            let mut fail: Option<String> = None;
            for (k, (ty, data, mbs)) in parts.iter().enumerate() {
                let mut size = 0u32;
                let hr = get(d.vctx, j.dec, *ty, &mut size, &mut buf[k]);
                if hr < 0 || buf[k].is_null() { fail = Some(format!("GetDecoderBuffer {ty}: {hr:#x}")); break; }
                if (size as usize) < data.len() { let _ = put(d.vctx, j.dec, *ty); fail = Some(format!("decoder buffer {ty}: {size} < {}", data.len())); break; }
                std::ptr::copy_nonoverlapping(data.as_ptr(), buf[k] as *mut u8, data.len());
                let hr = put(d.vctx, j.dec, *ty);
                if hr < 0 { fail = Some(format!("ReleaseDecoderBuffer {ty}: {hr:#x}")); break; }
                descs[k].ty = *ty;
                descs[k].size = data.len() as u32;
                descs[k].mbs = *mbs;
            }
            let mut hr = 0;
            if fail.is_none() {
                let submit: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, *const BufDesc) -> i32 = call(d.vctx, 11);
                hr = submit(d.vctx, j.dec, 4, descs.as_ptr());
            }
            let e = end(d.vctx, j.dec);
            if let Some(f) = fail { return Err(f); }
            if hr < 0 { return Err(format!("SubmitDecoderBuffers: {hr:#x}")); }
            if e < 0 { return Err(format!("DecoderEndFrame: {e:#x}")); }
            // the picture into memory
            let copy: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32, u32, u32, *mut c_void, u32, *const c_void) = call(d.ctx, 46);
            copy(d.ctx, j.stage, 0, 0, 0, 0, j.surf, i as u32, std::ptr::null());
            let map: unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32, u32, *mut Mapped) -> i32 = call(d.ctx, 14);
            let mut m = Mapped { data: std::ptr::null_mut(), pitch: 0, depth: 0 };
            let hr = map(d.ctx, j.stage, 0, 1, 0, &mut m);
            if hr < 0 || m.data.is_null() { return Err(format!("Map staging: {hr:#x}")); }
            let pitch = m.pitch as usize;
            let mut y = vec![0u8; w * h];
            for r in 0..h { std::ptr::copy_nonoverlapping(m.data.add(r * pitch), y.as_mut_ptr().add(r * w), w); }
            let (cw, ch) = (w / 2, h / 2);
            let (mut u, mut v) = (vec![0u8; cw * ch], vec![0u8; cw * ch]);
            let uv = m.data.add(h * pitch);
            for r in 0..ch {
                for c in 0..cw { u[r * cw + c] = *uv.add(r * pitch + c * 2); v[r * cw + c] = *uv.add(r * pitch + c * 2 + 1); }
            }
            let unmap: unsafe extern "system" fn(*mut c_void, *mut c_void, u32) = call(d.ctx, 15);
            unmap(d.ctx, j.stage, 0);
            Ok((y, u, v))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// M2V=in.m2v M2V_OUT=out.yuv cargo test -p tinydroid film -- --nocapture: the stream through the reader and the
    /// video unit of this computer, every picture as the planes that ffmpeg would print
    #[test]
    fn film_decodes_a_stream() {
        let (Ok(src), Ok(out)) = (std::env::var("M2V"), std::env::var("M2V_OUT")) else { return };
        let d = std::fs::read(src).unwrap();
        let unit: tinydroid_core::mpeg2::Unit = std::rc::Rc::new(std::cell::RefCell::new(Some(Box::new(Decoder::new()))));
        let mut dec = tinydroid_core::video::Decoder::mpeg2(unit);
        // one access unit per picture: the headers before the first picture go with it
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
        // pictures come out in the order of display; that is where ffmpeg's frames are too
        let mut all = Vec::new();
        let mut take = |f: &std::rc::Rc<tinydroid_core::video::Shot>| { f.look(); for p in 0..3 { let (o, st) = f.plane(p); let k = (p > 0) as usize; let (w, h) = (f.w >> k, f.h >> k); for y in 0..h { all.extend(&f.px[o + y * st..][..w]); } } };
        let n = at.len();
        for (n, (a, b)) in at.into_iter().enumerate() {
            dec.push(&d[a..b], n as i64);
            while dec.due() { dec.work(100000); }
            while let Some(f) = dec.frame() { take(&f); }
        }
        dec.drain();
        while dec.due() { dec.work(100000); }
        while let Some(f) = dec.frame() { take(&f); }
        eprintln!("{n} pictures, {} bad, {} bytes", dec.bad(), all.len());
        std::fs::write(out, &all).unwrap();
    }
}

