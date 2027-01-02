//! One microphone on the page of --serve. Every AudioRecord has its own clock,
//! part of a sample and queue, even when two have the same audio session id.
use super::audio::{size, RATE};
use crate::heap::Ref;
use crate::vm::*;
use std::collections::VecDeque;

#[derive(Default)]
pub struct Input {
    page: bool, next: u64, records: Map<u64, Record>,
    // Which run of the microphone is on the wire. Zero means nobody is listening.
    serial: u32, request: u32, run: u32,
}
struct Record { rate: u32, channels: usize, format: u32, capacity: usize, live: Option<Live> }
#[derive(Default)]
struct Live { id: u32, start: u64, read: u64, samples: VecDeque<i16>, sum: i64, part: u32 }

impl Input {
    fn serial(&mut self) -> u32 { self.serial = self.serial.wrapping_add(1).max(1); self.serial }
    fn add(&mut self, r: Record) -> u64 { self.next += 1; self.records.insert(self.next, r); self.next }
    fn start(&mut self, h: u64, now: u64) -> bool {
        if !self.page { return false; }
        let id = self.serial();
        let Some(r) = self.records.get_mut(&h) else { return false };
        if r.live.is_none() {
            r.live = Some(Live { id, start: now, ..Default::default() });
            if self.request == 0 { self.run = id; }
            self.request = id;
        }
        true
    }
    fn stop(&mut self, h: u64) {
        if let Some(r) = self.records.get_mut(&h) { r.live = None; }
        if !self.records.values().any(|r| r.live.is_some()) { self.request = 0; }
    }
    fn revoke(&mut self) { self.records.clear(); self.request = 0; self.run = 0; }
    pub fn page(&mut self, present: bool) {
        self.page = present;
        if !present { self.silence(); }
    }
    /// A packet belongs to one request. The page can keep the same stream while recordings overlap.
    pub fn request(&self) -> (u32, u32) { (self.request, self.run) }
    /// Discard the tail as well as whole samples. A new page cannot finish a sample of the old one.
    pub fn silence(&mut self) {
        for x in self.records.values_mut().filter_map(|r| r.live.as_mut()) {
            x.samples = VecDeque::new(); x.sum = 0; x.part = 0;
        }
        if self.request != 0 { self.request = self.serial(); }
    }
    /// Ten milliseconds at the rate of the page's AudioContext. Delayed packets
    /// for an earlier request must not become the beginning of a new recording.
    pub fn sound(&mut self, id: u32, pcm: &[u8]) {
        if !self.page || id == 0 || id != self.request || pcm.len() != RATE as usize / 100 * 2 { return; }
        for r in self.records.values_mut() {
            let Some(x) = &mut r.live else { continue };
            // Average over the time covered by each output sample. Count in
            // 1/(RATE * rate) seconds so even 44.1 kHz never drifts.
            for b in pcm.chunks_exact(2) {
                let v = i16::from_le_bytes([b[0], b[1]]) as i64;
                let mut left = r.rate;
                while left != 0 {
                    let n = left.min(RATE - x.part);
                    x.sum += v * n as i64; x.part += n; left -= n;
                    if x.part == RATE {
                        if x.samples.len() == r.capacity { x.samples.pop_front(); }
                        x.samples.push_back((x.sum / RATE as i64) as i16);
                        x.part = 0; x.sum = 0;
                    }
                }
            }
        }
    }
}

impl Record {
    fn new(rate: u32, channels: usize, format: u32, bytes: usize) -> Option<Record> {
        if !(4000..=192000).contains(&rate) || !(1..=2).contains(&channels) || !matches!(format, 2..=4) { return None; }
        let frame = channels * size(format);
        if bytes % frame != 0 { return None; }
        // A slow reader loses old sound. No app can reserve more than a quarter second.
        let capacity = (bytes / frame).clamp((rate as usize / 25).max(256), rate as usize / 4);
        Some(Record { rate, channels, format, capacity, live: None })
    }
    fn frame(&self) -> usize { self.channels * size(self.format) }
    /// The clock also runs while the browser is waiting for permission or has no sound.
    fn read(&mut self, now: u64, out: &mut [u8]) -> usize {
        let frame = self.frame();
        let Some(x) = &mut self.live else { return 0 };
        let made = (now.saturating_sub(x.start) as u128 * self.rate as u128 / 1_000_000_000) as u64;
        let n = made.saturating_sub(x.read).min(self.capacity as u64) as usize;
        let count = n.min(out.len() / frame);
        x.read = made - (n - count) as u64;
        for f in out[..count * frame].chunks_exact_mut(frame) {
            let v = x.samples.pop_front().unwrap_or(0);
            for b in f.chunks_exact_mut(size(self.format)) {
                match self.format {
                    3 => b[0] = ((v >> 8) + 128) as u8,
                    4 => b.copy_from_slice(&(v as f32 / 32768.).to_le_bytes()),
                    _ => b.copy_from_slice(&v.to_le_bytes()),
                }
            }
        }
        count * frame
    }
}

const HANDLE: &str = "mNativeRecorderInJavaObj";
const BAD_VALUE: u64 = -2i64 as u64;
const INVALID: u64 = -3i64 as u64;
const UNAVAILABLE: u64 = -20i64 as u64;

fn permission(vm: &mut Vm, f: ContFn, args: &[u32], refs: u32) -> NRes {
    let c = vm.boot("Ltinydroid/Recording;");
    vm.ensure_init(vm.t(), c)?;
    let m = vm.method(c, "allowed", "()Z");
    Err(Trap::call(m, &[]).then(f, args, refs))
}
fn setup(vm: &mut Vm, a: &[u32], allowed: Result<u64, Ref>) -> NRes {
    if allowed.map_err(Trap::Throw)? == 0 || !vm.ext.fw.mic.page { return Ok(UNAVAILABLE); }
    let rate = match vm.heap.r32(a[1], 8) { 0 => RATE, n => n };
    let Some(r) = Record::new(rate, a[3] as usize, a[4], a[5] as usize) else { return Ok(BAD_VALUE) };
    if vm.heap.r32(a[2], 8) == 0 { vm.heap.w32(a[2], 8, vm.ext.fw.audio.session()); }
    vm.heap.w32(a[1], 8, rate);
    let h = vm.ext.fw.mic.add(r);
    vm.set_field(a[0], HANDLE, h);
    Ok(0)
}
fn start(vm: &mut Vm, a: &[u32], allowed: Result<u64, Ref>) -> NRes {
    let h = vm.get_field(a[0], HANDLE);
    if allowed.map_err(Trap::Throw)? == 0 || !vm.ext.fw.mic.start(h, vm.host.now()) { return Ok(INVALID); }
    Ok(0)
}
fn release(vm: &mut Vm, a: A) -> NRes {
    let h = vm.get_field(a.r(0), HANDLE);
    vm.ext.fw.mic.stop(h);
    vm.ext.fw.mic.records.remove(&h);
    vm.set_field(a.r(0), HANDLE, 0);
    Ok(0)
}
/// Array offsets and return values count elements. Only whole frames leave the queue.
/// A blocking read can span many turns of the device, including a stop and a new start.
fn read(vm: &mut Vm, a: A, unit: usize, direct: Option<u32>) -> NRes {
    let (arr, off, len) = (a.r(1), a.u(2), a.u(3));
    if arr == 0 || off > vm.heap.len(arr) || len > vm.heap.len(arr) - off { return Ok(BAD_VALUE); }
    let h = vm.get_field(a.r(0), HANDLE);
    let t = vm.t();
    t.wake_at = u64::MAX;
    let done = if t.nstate == 0 { 0 } else { t.saved as usize };
    let invalid = if done != 0 { done as u64 } else { INVALID };
    let Some(r) = vm.ext.fw.mic.records.get_mut(&h) else { return Ok(invalid) };
    if unit > 1 && unit != size(r.format) { return Ok(INVALID); }
    let Some(x) = &r.live else { return Ok(invalid) };
    if t.nstate != 0 && t.nstate != x.id || direct.is_some_and(|id| id != x.id) { return Ok(invalid); }
    t.nstate = x.id;
    let frame = r.frame();
    let wanted = len as usize * unit / frame * frame;
    let at = off as usize * unit;
    let Some(buf) = vm.heap.bytes(arr).get_mut(at..at + wanted) else { return Ok(BAD_VALUE) };
    let now = vm.host.now();
    let got = done * unit + r.read(now, &mut buf[done * unit..]);
    if got == wanted || !a.z(4) { return Ok((got / unit) as u64); }
    t.saved = (got / unit) as u32;
    let need = ((wanted - got) / frame).min(r.capacity / 2) as u64;
    t.wake_at = now + (need * 1_000_000_000).div_ceil(r.rate as u64).min(20_000_000);
    Err(Trap::Block(Wait::Sleep))
}

pub fn register(n: &mut Nats) {
    n.class("Ltinydroid/Recording;");
    n.n("available", |vm, _| Ok(vm.ext.fw.mic.page as u64));
    n.n("revoke", |vm, _| { vm.ext.fw.mic.revoke(); Ok(0) });
    n.n("run", |vm, a| Ok(vm.ext.fw.mic.records.get(&vm.get_field(a.r(0), HANDLE)).and_then(|r| r.live.as_ref()).map_or(0, |x| x.id as u64)));
    n.n("read", |vm, a| read(vm, a, 1, Some(a.u(5))));
    n.class("Landroid/media/AudioRecord;");
    n.n("native_get_min_buff_size", |_, a| Ok(Record::new(a.u(0), a.u(1) as usize, a.u(2), 0).map_or(BAD_VALUE, |r| (r.capacity * r.frame()) as u64)));
    n.n("native_setup", |vm, a| {
        if !vm.ext.fw.mic.page || a.j(10) != 0 || a.i(7) <= 0 || [a.r(3), a.r(8)].iter().any(|&x| x == 0 || vm.heap.len(x) == 0) { return Ok(UNAVAILABLE); }
        let channels = (if a.u(5) == 0 { a.u(4) } else { a.u(5) }).count_ones();
        permission(vm, setup, &[a.r(0), a.r(3), a.r(8), channels, a.u(6), a.u(7)], 0b111)
    });
    n.n("native_start", |vm, a| permission(vm, start, &[a.r(0)], 1));
    n.n("native_stop", |vm, a| { let h = vm.get_field(a.r(0), HANDLE); vm.ext.fw.mic.stop(h); Ok(0) });
    n.n("native_release", release);
    n.n("native_finalize", release);
    n.n("native_get_buffer_size_in_frames", |vm, a| Ok(vm.ext.fw.mic.records.get(&vm.get_field(a.r(0), HANDLE)).map_or(0, |r| r.capacity as u64)));
    n.n("native_read_in_byte_array", |vm, a| read(vm, a, 1, None));
    n.n("native_read_in_short_array", |vm, a| read(vm, a, 2, None));
    n.n("native_read_in_float_array", |vm, a| read(vm, a, 4, None));
    for s in ["native_read_in_direct_buffer", "native_getMetrics"] { n.n(s, |vm, a| super::codec::ours(vm, a, "Ltinydroid/Recording;")); }
    for s in ["native_get_marker_pos", "native_get_pos_update_period", "native_setInputDevice", "native_getRoutedDeviceId", "native_enableDeviceCallback", "native_disableDeviceCallback", "native_getPortId"] { n.n(s, |_, _| Ok(0)); }
    for s in ["native_set_marker_pos", "native_set_pos_update_period", "native_get_timestamp", "native_get_active_microphones", "native_set_preferred_microphone_direction", "native_set_preferred_microphone_field_dimension"] { n.n(s, |_, _| Ok(INVALID)); }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn page() -> Input { let mut m = Input::default(); m.page(true); m }
    fn packet(f: impl Fn(i16) -> i16) -> Vec<u8> { (0..480).flat_map(|i| f(i).to_le_bytes()).collect() }
    fn take(m: &mut Input, h: u64, ms: u64, n: usize) -> Vec<u8> {
        let mut b = vec![0x55; n];
        let got = m.records.get_mut(&h).unwrap().read(ms * 1_000_000, &mut b);
        assert!(b[got..].iter().all(|x| *x == 0x55));
        b.truncate(got);
        b
    }
    #[test]
    fn same_microphone_two_clocks() {
        let mut m = page();
        let a = m.add(Record::new(16000, 1, 2, 0).unwrap());
        let b = m.add(Record::new(RATE, 2, 4, 0).unwrap());
        assert!(m.start(a, 0));
        let old = m.request;
        let ramp = packet(|i| i * 60 - 14000);
        let run = m.run;
        m.sound(old, &ramp);
        assert!(m.start(b, 10_000_000));
        assert_eq!(m.run, run);
        m.sound(old, &packet(|_| -1));
        m.sound(m.request, &packet(|_| 8192));
        let mono: Vec<u8> = (0..160i16).flat_map(|i| (i * 180 + 60 - 14000).to_le_bytes()).collect();
        assert_eq!(take(&mut m, a, 10, 321), mono);
        assert_eq!(take(&mut m, a, 10, 2), []);
        assert_eq!(take(&mut m, b, 20, 15), 0.25f32.to_le_bytes().repeat(2));
        m.stop(b);
        assert_ne!(m.request, 0);
        assert_eq!(take(&mut m, a, 20, 320), 8192i16.to_le_bytes().repeat(160));
        m.stop(a);
        assert_eq!(m.request, 0);
    }
    #[test]
    fn nothing_from_a_previous_recording() {
        let mut m = page();
        let h = m.add(Record::new(44100, 1, 3, 0).unwrap());
        m.start(h, 0);
        let first = m.request;
        let loud = packet(|_| i16::MAX);
        m.sound(first, &loud);
        m.stop(h);
        m.start(h, 0);
        assert_ne!(m.run, first);
        m.sound(first, &loud);
        m.sound(m.request, &loud[..958]);
        assert_eq!(take(&mut m, h, 10, 500), vec![128; 441]);
        m.sound(m.request, &loud);
        assert_eq!(take(&mut m, h, 20, 10), vec![255; 10]);
        m.page(false);
        assert_eq!(take(&mut m, h, 20, 500), vec![128; 431]);
        m.stop(h);
        assert!(!m.start(h, 0));
        m.page(true);
        assert!(m.start(h, 0));
        m.revoke();
        assert_eq!(m.request, 0);
        assert!(!m.start(h, 0));
    }
    #[test]
    fn a_sample_can_span_two_packets() {
        let mut m = page();
        let h = m.add(Record::new(11025, 1, 2, 0).unwrap());
        m.start(h, 0);
        // Each packet lasts 110 and a quarter samples.
        for (i, first) in [4000, -2000, 0, 2000].into_iter().enumerate() {
            let level: i16 = if i % 2 == 0 { 4000 } else { -4000 };
            m.sound(m.request, &packet(|_| level));
            let b = take(&mut m, h, (i as u64 + 1) * 10, 240);
            assert_eq!(i16::from_le_bytes([b[0], b[1]]), first);
            assert_eq!(b[2..], level.to_le_bytes().repeat(if i == 3 { 110 } else { 109 }));
        }
    }
    #[test]
    fn whole_frames_and_bounded_backlog() {
        let mut m = page();
        let h = m.add(Record::new(11025, 2, 2, 0).unwrap());
        m.start(h, 0);
        let v = packet(|_| -1234);
        for _ in 0..100 { m.sound(m.request, &v); }
        assert_eq!(take(&mut m, h, 1000, 3), []);
        assert_eq!(take(&mut m, h, 1000, 5000), (-1234i16).to_le_bytes().repeat(441 * 2));
        assert_eq!(take(&mut m, h, 1000, 8), []);
        assert_eq!(take(&mut m, h, 1001, 8), [0; 8]);
        for (r, c, f, n) in [(0, 1, 2, 2), (48000, 3, 2, 6), (48000, 1, 8, 8), (48000, 2, 2, 3)] {
            assert!(Record::new(r, c, f, n).is_none());
        }
    }
}
