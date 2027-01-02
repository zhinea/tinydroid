//! xHE-AAC, with the AAC decoder of Windows: it knows this kind since the update of 2022 for Windows 11 (22H2). It is only loaded when an app plays such sound. Windows 10 has the same decoder without
//! this kind, and says so when it is told what is to come.
use super::api::*;
use tinydroid_core::fw::media::Foreign;

type R = i32;
/// An object of COM: its first word leads to its functions
type P = *mut *const usize;
const NONE: P = std::ptr::null_mut();
#[repr(C)] #[derive(Clone, Copy, PartialEq)] struct Guid(u32, u16, u16, [u8; 8]);
const fn guid(a: u32, b: u16, c: u16, d: [u8; 8]) -> Guid { Guid(a, b, c, d) }
#[link(name = "ole32")]
extern "system" { fn CoInitializeEx(r: usize, how: u32) -> R; fn CoCreateInstance(class: *const Guid, outer: usize, how: u32, face: *const Guid, to: *mut P) -> R; }
/// Call function n of an object
macro_rules! com { ($o:expr, $n:expr $(, $t:ty : $a:expr)*) => {{ let o: P = $o; let f: unsafe extern "system" fn(P $(, $t)*) -> R = std::mem::transmute(*(*o).add($n)); f(o $(, $a)*) }} }
/// If something of Windows fails, that is the answer.
macro_rules! need { ($r:expr) => {{ let r: R = $r; if r < 0 { return r; } }} }
/// An object that is given back at the end
struct Own(P);
impl Drop for Own { fn drop(&mut self) { if !self.0.is_null() { unsafe { com!(self.0, 2); } } } }

const DECODER: Guid = guid(0x32d186a7, 0x218f, 0x4c75, [0x88, 0x76, 0xdd, 0x77, 0x27, 0x3a, 0x89, 0x99]);
const TRANSFORM: Guid = guid(0xbf94c121, 0x5b05, 0x4e6f, [0x80, 0, 0xba, 0x59, 0x89, 0x61, 0x41, 0x4d]);
const MAJOR: Guid = guid(0x48eba18e, 0xf8c9, 0x4687, [0xbf, 0x11, 0x0a, 0x74, 0xc9, 0xf9, 0x6a, 0x8f]);
const SUBTYPE: Guid = guid(0xf7e34c9a, 0x42e8, 0x4714, [0xb7, 0x4b, 0xcb, 0x29, 0xd7, 0x2c, 0x35, 0xe5]);
const AUDIO: Guid = guid(0x73647561, 0, 0x10, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
const AAC: Guid = guid(0x1610, 0, 0x10, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
const PCM: Guid = guid(1, 0, 0x10, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
const FLOAT: Guid = guid(3, 0, 0x10, [0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]);
const CHANNELS: Guid = guid(0x37e48bf5, 0x645e, 0x4c5b, [0x89, 0xde, 0xad, 0xa9, 0xe2, 0x9b, 0x69, 0x6a]);
const RATE: Guid = guid(0x5faeeae7, 0x0290, 0x4c31, [0x9e, 0x8a, 0xc5, 0x34, 0xf6, 0x8d, 0x9d, 0xba]);
const BITS: Guid = guid(0xf2deb57f, 0x40fa, 0x4764, [0xaa, 0x33, 0xed, 0x4f, 0x2d, 0x1f, 0xf6, 0x69]);
const USER_DATA: Guid = guid(0xb6bc765f, 0x4c3b, 0x40a4, [0xbd, 0x51, 0x25, 0x35, 0xb6, 0x6f, 0xe0, 0x9d]);
const PAYLOAD: Guid = guid(0xbfbabe79, 0x7434, 0x4d1c, [0x94, 0xf0, 0x72, 0xa3, 0xb9, 0xe1, 0x71, 0x88]);
const LEVEL: Guid = guid(0x7632f0e6, 0x9538, 0x4d61, [0xac, 0xda, 0xea, 0x29, 0xc8, 0xc1, 0x44, 0x56]);
const MORE_INPUT: R = 0xc00d_6d72u32 as R;
const CHANGED: R = 0xc00d_6d61u32 as R;
const BAD_TYPE: R = 0xc00d_36b4u32 as R;

/// MFT_OUTPUT_DATA_BUFFER
#[repr(C)]
struct Data { stream: u32, sample: P, status: u32, events: P }
/// `kind`, `sample`, `memory`: MFCreateMediaType, MFCreateSample, MFCreateMemoryBuffer
struct Calls { kind: unsafe extern "system" fn(*mut P) -> R, sample: unsafe extern "system" fn(*mut P) -> R, memory: unsafe extern "system" fn(u32, *mut P) -> R }
/// Media Foundation, for as long as somebody has it
struct Running(usize);
impl Drop for Running { fn drop(&mut self) { unsafe { let f: unsafe extern "system" fn() -> R = std::mem::transmute(self.0); f(); } } }
// (what comes first is given back first: the decoder before Media Foundation ends)
pub struct Usac { t: Own, c: Calls, rate: u32, ch: u32, float: bool, room: u32, own: bool, time: i64, _run: Running }
impl Usac {
    pub fn new(config: &[u8], rate: u32, ch: u32) -> Result<Usac, String> {
        let f = |n| far("mfplat.dll", n);
        let (start, stop, a, b, m) = (f(c"MFStartup"), f(c"MFShutdown"), f(c"MFCreateMediaType"), f(c"MFCreateSample"), f(c"MFCreateMemoryBuffer"));
        // (editions of Windows without media have none of them)
        if [start, stop, a, b, m].contains(&0) { return Err("Media Foundation is missing".into()); }
        let say = |what: &str, r: R| if r < 0 { Err(format!("{what}: {r:08x}")) } else { Ok(()) };
        // SAFETY: these are the functions of mfplat.dll with their names, and everything stays in this thread
        unsafe {
            // (as web.rs has it: whoever comes first decides for the thread)
            CoInitializeEx(0, 2 | 4);
            let start: unsafe extern "system" fn(u32, u32) -> R = std::mem::transmute(start);
            say("Media Foundation", start(0x2_0070, 1))?;
            let run = Running(stop);
            let c = Calls { kind: std::mem::transmute::<usize, unsafe extern "system" fn(*mut P) -> R>(a), sample: std::mem::transmute::<usize, unsafe extern "system" fn(*mut P) -> R>(b), memory: std::mem::transmute::<usize, unsafe extern "system" fn(u32, *mut P) -> R>(m) };
            let mut t = Own(NONE);
            say("Windows has no decoder for AAC", CoCreateInstance(&DECODER, 0, 1, &TRANSFORM, &mut t.0))?;
            let mut u = Usac { t, c, rate, ch, float: false, room: 0, own: false, time: 0, _run: run };
            // the level is not known; not every version takes both ways to say so
            let mut r = u.input(config, 0);
            if r < 0 { r = u.input(config, 0xfe); }
            say("the decoder of Windows does not know this kind (Windows 11 22H2 or later does)", r)?;
            say("the decoder of Windows gives nothing that is known here", u.output())?;
            com!(u.t.0, 23, u32: 0x1000_0000, usize: 0);
            com!(u.t.0, 23, u32: 0x1000_0003, usize: 0);
            Ok(u)
        }
    }
    /// What will come. The setup stands behind the end of HEAACWAVEINFO: payload, level, structure, and six bytes for nothing.
    unsafe fn input(&mut self, config: &[u8], level: u32) -> R {
        let mut t = Own(NONE);
        need!((self.c.kind)(&mut t.0));
        need!(com!(t.0, 24, *const Guid: &MAJOR, *const Guid: &AUDIO));
        need!(com!(t.0, 24, *const Guid: &SUBTYPE, *const Guid: &AAC));
        for (k, v) in [(&RATE, self.rate), (&CHANNELS, self.ch), (&BITS, 16), (&PAYLOAD, 0), (&LEVEL, level)] { need!(com!(t.0, 21, *const Guid: k, u32: v)); }
        let mut d = vec![0u8; 12];
        d[2] = level as u8;
        d.extend_from_slice(config);
        need!(com!(t.0, 26, *const Guid: &USER_DATA, *const u8: d.as_ptr(), u32: d.len() as u32));
        com!(self.t.0, 15, u32: 0, P: t.0, u32: 0)
    }
    /// What is to come out: samples of 16 bits or floating point, two channels rather than more
    unsafe fn output(&mut self) -> R {
        let (mut best, mut score) = (Own(NONE), 0);
        for i in 0.. {
            let mut t = Own(NONE);
            if com!(self.t.0, 14, u32: 0, u32: i, *mut P: &mut t.0) < 0 || t.0.is_null() { break; }
            let (mut g, mut bits, mut ch) = (guid(0, 0, 0, [0; 8]), 0u32, 0u32);
            com!(t.0, 10, *const Guid: &SUBTYPE, *mut Guid: &mut g);
            com!(t.0, 7, *const Guid: &BITS, *mut u32: &mut bits);
            com!(t.0, 7, *const Guid: &CHANNELS, *mut u32: &mut ch);
            let s = match (g == PCM, g == FLOAT, bits) { (true, _, 16) => 2, (_, true, 32) => 1, _ => continue } + if ch == self.ch { 8 } else if ch == 1 || ch == 2 { 4 } else { 0 };
            if s > score { score = s; best = t; }
        }
        if best.0.is_null() { return BAD_TYPE; }
        need!(com!(self.t.0, 16, u32: 0, P: best.0, u32: 0));
        let (mut g, mut rate, mut ch) = (guid(0, 0, 0, [0; 8]), 0u32, 0u32);
        need!(com!(best.0, 10, *const Guid: &SUBTYPE, *mut Guid: &mut g));
        need!(com!(best.0, 7, *const Guid: &RATE, *mut u32: &mut rate));
        need!(com!(best.0, 7, *const Guid: &CHANNELS, *mut u32: &mut ch));
        if rate == 0 || ch == 0 { return BAD_TYPE; }
        (self.rate, self.ch, self.float) = (rate, ch, g == FLOAT);
        // {flags, size, alignment}; 0x100: it brings its own memory
        let mut i = [0u32; 3];
        need!(com!(self.t.0, 7, u32: 0, *mut u32: i.as_mut_ptr()));
        (self.own, self.room) = (i[0] & 0x100 != 0, i[1].max(4096 * 4 * ch));
        0
    }
    unsafe fn give(&mut self, p: &[u8]) -> R {
        let (mut b, mut s, mut at) = (Own(NONE), Own(NONE), std::ptr::null_mut::<u8>());
        need!((self.c.memory)(p.len() as u32, &mut b.0));
        need!(com!(b.0, 3, *mut *mut u8: &mut at, usize: 0, usize: 0));
        std::ptr::copy_nonoverlapping(p.as_ptr(), at, p.len());
        com!(b.0, 4);
        need!(com!(b.0, 6, u32: p.len() as u32));
        need!((self.c.sample)(&mut s.0));
        need!(com!(s.0, 42, P: b.0));
        // nobody reads the time, but some versions want one that grows
        need!(com!(s.0, 36, i64: self.time));
        self.time += 200_000;
        com!(self.t.0, 24, u32: 0, P: s.0, u32: 0)
    }
    /// Everything that is ready. Negative: why it is not more, and usually that it wants another packet
    unsafe fn take(&mut self, out: &mut Vec<i16>) -> R {
        for _ in 0..64 {
            let mut s = Own(NONE);
            if !self.own {
                let mut b = Own(NONE);
                need!((self.c.memory)(self.room, &mut b.0));
                need!((self.c.sample)(&mut s.0));
                need!(com!(s.0, 42, P: b.0));
            }
            let (mut d, mut status) = (Data { stream: 0, sample: s.0, status: 0, events: NONE }, 0u32);
            let r = com!(self.t.0, 25, u32: 0, u32: 1, *mut Data: &mut d, *mut u32: &mut status);
            drop(Own(d.events));
            if self.own { s = Own(d.sample); }
            if r == CHANGED { need!(self.output()); continue; }
            need!(r);
            if s.0.is_null() { continue; }
            let (mut b, mut at, mut n) = (Own(NONE), std::ptr::null::<u8>(), 0u32);
            need!(com!(s.0, 41, *mut P: &mut b.0));
            need!(com!(b.0, 3, *mut *const u8: &mut at, usize: 0, *mut u32: &mut n));
            let (d, ch, k) = (std::slice::from_raw_parts(at, n as usize), self.ch as usize, self.ch.min(2) as usize);
            if self.float { for f in d.chunks_exact(4 * ch) { for c in 0..k { out.push((f32::from_le_bytes(f[c * 4..][..4].try_into().unwrap()) * 32768.).round().clamp(-32768., 32767.) as i16); } } }
            else { for f in d.chunks_exact(2 * ch) { for c in 0..k { out.push(i16::from_le_bytes([f[c * 2], f[c * 2 + 1]])); } } }
            com!(b.0, 4);
        }
        0
    }
}
impl Foreign for Usac {
    fn packet(&mut self, p: &[u8], out: &mut Vec<i16>) -> Result<(), String> {
        unsafe {
            let r = self.give(p);
            if r < 0 { return Err(format!("the packet was refused: {r:08x}")); }
            match self.take(out) { r if r >= 0 || r == MORE_INPUT => Ok(()), r => Err(format!("the packet could not be decoded: {r:08x}")) }
        }
    }
    fn reset(&mut self) { unsafe { com!(self.t.0, 23, u32: 0, usize: 0); } }
    fn form(&self) -> (u32, u32) { (self.rate, self.ch.min(2)) }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// TINYDROID_ADTS=<file with plain AAC, a tone of 440 Hz, stereo, 44100>: Wine knows no xHE-AAC, but the same decoder takes both, and only the setup differs.
    #[test]
    fn windows_decodes() {
        let Ok(name) = std::env::var("TINYDROID_ADTS") else { return };
        let d = std::fs::read(name).unwrap();
        let mut u = Usac::new(&[0x12, 0x10], 44100, 2).unwrap();
        let (mut out, mut at, mut n, mut most) = (vec![], 0, 0, 0);
        while at + 7 < d.len() {
            let len = (d[at + 3] as usize & 3) << 11 | (d[at + 4] as usize) << 3 | d[at + 5] as usize >> 5;
            let k = out.len();
            u.packet(&d[at + 7..at + len], &mut out).unwrap();
            most = most.max(out.len() - k);
            (at, n) = (at + len, n + 1);
        }
        let left: Vec<i16> = out.iter().step_by(2).copied().collect();
        let up = left[4096..4096 + 44100].windows(2).filter(|w| w[0] < 0 && w[1] >= 0).count();
        println!("{n} packets, {} samples for each channel, {most} at once, {:?}, float {}, {up} Hz", left.len(), u.form(), u.float);
        assert_eq!(u.form(), (44100, 2));
        assert!((438..=442).contains(&up) && left.len() + 4096 > n * 1024);
        u.reset();
        let k = out.len();
        for _ in 0..4 { u.packet(&d[7..(d[3] as usize & 3) << 11 | (d[4] as usize) << 3 | d[5] as usize >> 5], &mut out).unwrap(); }
        assert!(out.len() > k);
        // rubbish is no reason to fall
        let _ = u.packet(&[0xff; 40], &mut out);
        println!("xHE-AAC: {:?}", Usac::new(&[0xf9, 0x48, 0x42, 0x21, 0x80], 44100, 2).err());
    }
}
