//! xHE-AAC, with the AAC decoder of macOS (AudioToolbox, 10.15 or later). The framework is loaded only when an app plays such sound; older systems say so when they are told what is to come.
use std::ffi::c_void;
use tinydroid_core::fw::media::Foreign;

type R = i32;
type P = *mut c_void;
/// No packet for the converter right now: it may still give what it has, then says this.
const NO_MORE: R = -12345;
const USAC: u32 = u32::from_be_bytes(*b"usac");
const LPCM: u32 = u32::from_be_bytes(*b"lpcm");
const FORMAT_INFO: u32 = u32::from_be_bytes(*b"fmti");
const MAGIC_COOKIE: u32 = u32::from_be_bytes(*b"dmgc");
const TARGET_LEVEL: u32 = u32::from_be_bytes(*b"pptl");
const DRCP: u32 = u32::from_be_bytes(*b"drcp");
const SIGNED_INT: u32 = 1 << 2;
const PACKED: u32 = 1 << 3;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Asbd { rate: f64, id: u32, flags: u32, bytes_packet: u32, frames_packet: u32, bytes_frame: u32, channels: u32, bits: u32, reserved: u32 }
#[repr(C)]
struct Buffer { channels: u32, bytes: u32, data: *mut c_void }
#[repr(C)]
struct BufferList { count: u32, buffers: [Buffer; 1] }
#[repr(C)]
struct PacketDesc { start: i64, variable: u32, bytes: u32 }
struct Input { p: *const u8, len: u32, used: bool, desc: PacketDesc }

type InputProc = unsafe extern "C" fn(P, *mut u32, *mut BufferList, *mut *mut PacketDesc, *mut c_void) -> R;
struct Lib {
    lib: P,
    format: unsafe extern "C" fn(u32, u32, *const c_void, *mut u32, *mut c_void) -> R,
    new: unsafe extern "C" fn(*const Asbd, *const Asbd, *mut P) -> R,
    dispose: unsafe extern "C" fn(P) -> R,
    set: unsafe extern "C" fn(P, u32, u32, *const c_void) -> R,
    reset: unsafe extern "C" fn(P) -> R,
    fill: unsafe extern "C" fn(P, InputProc, *mut c_void, *mut u32, *mut BufferList, *mut c_void) -> R,
}

/// One packet from the player, or nothing when it has all it needs for now
unsafe extern "C" fn input(_conv: P, num: *mut u32, data: *mut BufferList, desc: *mut *mut PacketDesc, user: *mut c_void) -> R {
    let s = &mut *(user as *mut Input);
    if s.used || s.len == 0 { *num = 0; (*data).count = 0; return NO_MORE; }
    s.used = true;
    s.desc = PacketDesc { start: 0, variable: 0, bytes: s.len };
    (*data).count = 1;
    (*data).buffers[0] = Buffer { channels: 0, bytes: s.len, data: s.p as *mut c_void };
    if !desc.is_null() { *desc = &mut s.desc; }
    *num = 1;
    0
}

/// An ES_Descriptor around the AudioSpecificConfig: a plain config is refused by AudioFormatGetProperty.
fn esds(asc: &[u8]) -> Vec<u8> {
    fn size(v: &mut Vec<u8>, n: usize) { v.extend_from_slice(&[0x80 | ((n >> 21) & 0x7f) as u8, 0x80 | ((n >> 14) & 0x7f) as u8, 0x80 | ((n >> 7) & 0x7f) as u8, (n & 0x7f) as u8]); }
    let mut v = Vec::with_capacity(asc.len() + 31);
    v.push(3); size(&mut v, asc.len() + 26);
    v.extend_from_slice(&[0, 0, 0]);
    v.push(4); size(&mut v, asc.len() + 18);
    v.extend_from_slice(&[0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    v.push(5); size(&mut v, asc.len());
    v.extend_from_slice(asc);
    v
}

pub struct Usac { f: Lib, conv: P, rate: u32, ch: u32 }
impl Usac {
    pub fn new(config: &[u8], rate: u32, ch: u32) -> Result<Usac, String> {
        unsafe {
            let lib = libc::dlopen(c"/System/Library/Frameworks/AudioToolbox.framework/AudioToolbox".as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
            if lib.is_null() { return Err("AudioToolbox.framework is not available".into()); }
            macro_rules! sym {
                ($name:literal) => {{
                    let p = libc::dlsym(lib, $name.as_ptr());
                    if p.is_null() { libc::dlclose(lib); return Err(format!("AudioToolbox.framework has no {:?}", $name)); }
                    std::mem::transmute(p)
                }};
            }
            let f = Lib { lib, format: sym!(c"AudioFormatGetProperty"), new: sym!(c"AudioConverterNew"), dispose: sym!(c"AudioConverterDispose"), set: sym!(c"AudioConverterSetProperty"), reset: sym!(c"AudioConverterReset"), fill: sym!(c"AudioConverterFillComplexBuffer") };
            let esds = esds(config);
            let mut input = Asbd { id: USAC, ..Default::default() };
            let mut n = std::mem::size_of::<Asbd>() as u32;
            let r = (f.format)(FORMAT_INFO, esds.len() as u32, esds.as_ptr().cast(), &mut n, (&mut input as *mut Asbd).cast());
            if r != 0 { libc::dlclose(lib); return Err(format!("macOS does not know this kind of xHE-AAC: {r:08x}")); }
            let rate = if input.rate > 0.0 { input.rate as u32 } else { rate };
            let ch = if input.channels > 0 { input.channels.min(2) } else { ch.min(2) };
            let out = Asbd { rate: rate as f64, id: LPCM, flags: SIGNED_INT | PACKED, bytes_packet: ch * 2, frames_packet: 1, bytes_frame: ch * 2, channels: ch, bits: 16, reserved: 0 };
            let mut conv = std::ptr::null_mut();
            let r = (f.new)(&input, &out, &mut conv);
            if r != 0 || conv.is_null() { libc::dlclose(lib); return Err(format!("the decoder of macOS does not take this sound: {r:08x}")); }
            let u = Usac { f, conv, rate, ch };
            let r = (u.f.set)(conv, MAGIC_COOKIE, esds.len() as u32, esds.as_ptr().cast());
            if r != 0 { return Err(format!("the decoder of macOS does not take this setup: {r:08x}")); }
            // without a loudness it plays as loud as it can, and then clips; the values are those Fraunhofer recommends
            let level: f32 = -16.0;
            let r = (u.f.set)(conv, TARGET_LEVEL, 4, (&level as *const f32).cast());
            if r != 0 { return Err(format!("the decoder of macOS takes no loudness: {r:08x}")); }
            let effect: u32 = 3;
            let r = (u.f.set)(conv, DRCP, 4, (&effect as *const u32).cast());
            if r != 0 { return Err(format!("the decoder of macOS takes no effect type: {r:08x}")); }
            Ok(u)
        }
    }
}
impl Drop for Usac {
    fn drop(&mut self) { unsafe { (self.f.dispose)(self.conv); libc::dlclose(self.f.lib); } }
}
impl Foreign for Usac {
    fn packet(&mut self, p: &[u8], out: &mut Vec<i16>) -> Result<(), String> {
        if p.len() > u32::MAX as usize { return Err("the packet is too big".into()); }
        unsafe {
            let mut inp = Input { p: p.as_ptr(), len: p.len() as u32, used: false, desc: PacketDesc { start: 0, variable: 0, bytes: 0 } };
            let mut buf = [0i16; 4096 * 2];
            loop {
                let cap = (buf.len() / self.ch as usize) as u32;
                let mut frames = cap;
                let mut list = BufferList { count: 1, buffers: [Buffer { channels: self.ch, bytes: cap * self.ch * 2, data: buf.as_mut_ptr().cast() }] };
                let r = (self.f.fill)(self.conv, input, &mut inp as *mut Input as *mut c_void, &mut frames, &mut list, std::ptr::null_mut());
                let n = frames.min(cap) as usize * self.ch as usize;
                out.extend_from_slice(&buf[..n]);
                if r == NO_MORE { return Ok(()); }
                if r != 0 { return Err(format!("the packet could not be decoded: {r:08x}")); }
                if frames == 0 { return Ok(()); }
            }
        }
    }
    fn reset(&mut self) { unsafe { (self.f.reset)(self.conv); } }
    fn form(&self) -> (u32, u32) { (self.rate, self.ch) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// The config goes into an ES_Descriptor, with the sizes that AudioFormatGetProperty reads.
    #[test]
    fn esds_frames_the_config() {
        let d = esds(&[0x12, 0x10]);
        assert_eq!(&d[..5], &[3, 0x80, 0x80, 0x80, 0x1c]);
        assert_eq!(&d[5..8], &[0, 0, 0]);
        assert_eq!(&d[8..13], &[4, 0x80, 0x80, 0x80, 0x14]);
        assert_eq!(&d[13..26], &[0x40, 0x15, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(&d[26..], &[5, 0x80, 0x80, 0x80, 2, 0x12, 0x10]);
    }
    /// TINYDROID_XHE=<file: u32 asc length, asc, then packets, each with a u32 length>: audio the system decodes is not silent, and rubbish is no reason to fall.
    #[test]
    fn mac_decodes_xhe() {
        let Ok(name) = std::env::var("TINYDROID_XHE") else { return };
        let d = std::fs::read(name).unwrap();
        let al = u32::from_be_bytes(d[..4].try_into().unwrap()) as usize;
        let mut u = Usac::new(&d[4..4 + al], 44100, 2).unwrap();
        let (mut out, mut at, mut n) = (vec![], 4 + al, 0);
        while at + 4 <= d.len() {
            let len = u32::from_be_bytes(d[at..at + 4].try_into().unwrap()) as usize;
            u.packet(&d[at + 4..at + 4 + len], &mut out).unwrap();
            at += 4 + len; n += 1;
        }
        println!("{n} packets, {} samples, {:?}", out.len(), u.form());
        assert_eq!(u.form(), (44100, 2));
        assert!(n > 0 && out.len() >= n * 1024 * 2);
        assert!(out.iter().any(|s| *s != 0));
        u.reset();
        let k = out.len();
        let len = u32::from_be_bytes(d[4 + al..8 + al].try_into().unwrap()) as usize;
        for _ in 0..4 { u.packet(&d[8 + al..8 + al + len], &mut out).unwrap(); }
        assert!(out.len() > k);
        let _ = u.packet(&[0xff; 40], &mut out);
    }
}
