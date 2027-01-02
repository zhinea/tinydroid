//! VP9 pictures (8 bits, 4:2:0) through the pure-Rust decoder `rusty_vp9`, for the MediaCodec
//! decoder `OMX.tinydroid.vp9.decoder`. Frames come out synchronously on push.
use crate::video::{wide, Frame, Px, Shot};
use rusty_vp9::{Error, Vp9Decoder};
use std::cell::Cell;
use std::collections::VecDeque;
use std::rc::Rc;

/// Copy one plane whose rows are `stride` bytes apart into tightly packed rows of `w`.
fn copy_plane(dst: &mut [u8], src: &[u8], w: usize, h: usize, stride: usize) -> bool {
    if w == 0 || h == 0 || stride < w || src.len() < (h - 1) * stride + w || dst.len() < w * h { return false; }
    for y in 0..h { dst[y * w..][..w].copy_from_slice(&src[y * stride..][..w]); }
    true
}

/// One visible picture, copied into a Frame. Only 8 bits and 4:2:0 (profile 0) is used; odd sizes lose one pixel.
fn made(f: &rusty_vp9::DecodedFrame, pts: i64) -> Option<Rc<Shot>> {
    if f.bit_depth != 8 || f.subsampling_x != 1 || f.subsampling_y != 1 || f.planes.len() < 3 || f.strides.len() < 3 { return None; }
    let (w, h) = ((f.width as usize) & !1, (f.height as usize) & !1);
    if w == 0 || h == 0 { return None; }
    let mut rc = Rc::new(Frame {
        w, h, vu: false, crop: [0, 0, w, h], px: Px::new(w * h * 3 / 2), pts,
        full: false, bt709: wide(w, h), done: Cell::new(true), ..Default::default()
    });
    rc.px.open(&*rc);
    let frame = Rc::get_mut(&mut rc)?;
    let (cw, ch) = (w / 2, h / 2);
    let dst = &mut frame.px[..];
    if !copy_plane(&mut dst[..w * h], &f.planes[0], w, h, f.strides[0])
        || !copy_plane(&mut dst[w * h..w * h + cw * ch], &f.planes[1], cw, ch, f.strides[1])
        || !copy_plane(&mut dst[w * h + cw * ch..], &f.planes[2], cw, ch, f.strides[2]) { return None; }
    Some(rc.shot())
}

pub struct Vp9 {
    d: Vp9Decoder,
    out: VecDeque<Rc<Shot>>,
    bad: u32,
    dims: Option<(usize, usize, [usize; 4])>,
}
impl Vp9 {
    pub fn new() -> Vp9 { Vp9 { d: Vp9Decoder::new(), out: VecDeque::new(), bad: 0, dims: None } }
    fn reopen(&mut self) { self.d = Vp9Decoder::new(); self.out.clear(); self.dims = None; self.bad = 0; }
    pub fn push(&mut self, d: &[u8], pts: i64) {
        if d.is_empty() { return; }
        if self.d.push(d, Some(pts)).is_err() { self.bad += 1; return; }
        loop {
            match self.d.next_frame() {
                Ok(f) => match made(&f, f.pts.unwrap_or(pts)) {
                    Some(s) => { self.dims = Some((s.w, s.h, s.crop)); self.out.push_back(s); }
                    None => self.bad += 1,
                },
                Err(Error::Again) => break,
                Err(_) => { self.bad += 1; break; }
            }
        }
    }
    pub fn size(&self) -> Option<(usize, usize, [usize; 4])> { self.dims }
    pub fn frame(&mut self) -> Option<Rc<Shot>> { self.out.pop_front() }
    pub fn bad(&self) -> u32 { self.bad }
    pub fn flush(&mut self) { self.reopen(); }
    pub fn drain(&mut self) {}
    pub fn due(&self) -> bool { false }
    pub fn work(&mut self, _: usize) -> bool { true }
}

#[cfg(test)]
mod tests {
    use super::*;
    // 64x64 solid colour, three frames made with ffmpeg's libvpx-vp9 (lossless): one key frame and two inter frames.
    const KEY: [u8; 45] = [130, 73, 131, 66, 0, 3, 240, 3, 246, 0, 56, 36, 28, 24, 0, 0, 0, 32, 0, 0, 120, 185, 255, 255, 251, 250, 32, 6, 63, 255, 255, 252, 24, 225, 195, 255, 255, 254, 220, 80, 102, 107, 16, 144, 0];
    const NEXT: [u8; 14] = [134, 0, 64, 146, 156, 0, 64, 0, 0, 2, 0, 0, 84, 112];
    #[test]
    fn decodes_key_and_inter_frames() {
        let mut v = Vp9::new();
        for (i, p) in [&KEY[..], &NEXT[..], &NEXT[..]].iter().enumerate() {
            v.push(p, 100 * (i as i64 + 1));
            assert_eq!(v.bad(), 0);
        }
        for i in 0..3 {
            let s = v.frame().expect("frame");
            assert_eq!((s.w, s.h, s.crop, s.pts), (64, 64, [0, 0, 64, 64], 100 * (i as i64 + 1)));
            assert_eq!((s.px[0], s.px[64 * 64], s.px[64 * 64 + 32 * 32]), (86, 156, 103));
            let mut h = 0xcbf29ce484222325u64;
            for &b in &s.px[..64 * 64 * 3 / 2] { h ^= b as u64; h = h.wrapping_mul(0x100000001b3); }
            assert_eq!(h, 0x29e82dc52fdc5725);
        }
        assert!(v.frame().is_none());
    }
    #[test]
    fn garbage_is_counted_and_flush_starts_again() {
        let mut v = Vp9::new();
        v.push(&[1, 2, 3], 0);
        assert!(v.bad() > 0);
        assert!(v.size().is_none());
        v.flush();
        assert_eq!(v.bad(), 0);
        v.push(&KEY, 7);
        assert_eq!(v.frame().expect("frame").pts, 7);
        assert_eq!(v.bad(), 0);
    }
}
