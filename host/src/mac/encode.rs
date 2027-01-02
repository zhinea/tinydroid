//! The host keeps the last RGBA picture. VideoToolbox reads its own copy in
//! the pixel buffer pool and wakes the usual event loop when output is ready.
use crate::os::bell::Alarm;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::collections::VecDeque;
use std::time::{Instant, Duration};
use tinydroid_core::vm::Sheets;
use std::ffi::c_void;
use std::ptr::NonNull;

type Append = unsafe extern "C" fn(*mut c_void, *const u8, usize);
extern "C" {
    fn td_video_new(w: i32, h: i32, hevc: bool, bps: i32, alarm: i32, wake: extern "C" fn(i32)) -> *mut c_void;
    fn td_video_close(session: *mut c_void);
    fn td_video_frame(session: *mut c_void, rgba: *const u8, ticks: i64) -> bool;
    fn td_video_take(session: *mut c_void, flush: bool, put: Append, out: *mut c_void) -> i32;
}

struct Encoder { session: NonNull<c_void>, alarm: OwnedFd, size: (i32, i32) }
impl Encoder {
    fn new(size: (i32, i32), hevc: bool, bps: i32) -> Option<Self> {
        if !valid(size) { return None; }
        extern "C" fn wake(fd: i32) { Alarm(fd).ring(); }
        let fd = Alarm::new().0;
        if fd < 0 { return None; }
        // Drop invalidates the session and waits for callbacks before the descriptor is closed.
        let alarm = unsafe { OwnedFd::from_raw_fd(fd) };
        let session = NonNull::new(unsafe { td_video_new(size.0, size.1, hevc, bps, fd, wake) })?;
        Some(Self { session, alarm, size })
    }
    fn submit(&mut self, rgba: &[u8], ticks: u64) -> bool {
        if rgba.len() != (self.size.0 * self.size.1 * 4) as usize { return false; }
        unsafe { td_video_frame(self.session.as_ptr(), rgba.as_ptr(), ticks as i64) }
    }
    fn take(&mut self, flush: bool) -> Result<Option<Vec<u8>>, &'static str> {
        // Only called synchronously during extraction, after VideoToolbox has finished.
        unsafe extern "C" fn append(out: *mut c_void, p: *const u8, len: usize) {
            let out = &mut *out.cast::<Vec<u8>>();
            out.extend_from_slice(&[0, 0, 0, 1]);
            out.extend_from_slice(std::slice::from_raw_parts(p, len));
        }
        let mut out = Vec::new();
        match unsafe { td_video_take(self.session.as_ptr(), flush, append, std::ptr::from_mut(&mut out).cast()) } {
            0 => Ok(None),
            1 if !out.is_empty() => Ok(Some(out)),
            _ => Err("VideoToolbox failed to encode a picture"),
        }
    }
}
impl Drop for Encoder {
    fn drop(&mut self) { unsafe { td_video_close(self.session.as_ptr()); } }
}

fn valid((w, h): (i32, i32)) -> bool {
    w > 0 && h > 0 && w % 2 == 0 && h % 2 == 0 && w as i64 * h as i64 <= 4096 * 4096
}

pub struct Video {
    hevc: bool,
    encoder: Option<Encoder>,
    screen: Vec<u8>,
    pending: VecDeque<Instant>,
    start: Instant,
    sent: VecDeque<(u64, Instant, usize)>,
    next: u64,
    pub failed: bool,
}

impl Video {
    pub fn new(hevc: bool) -> Self {
        Self { hevc, encoder: None, screen: vec![], pending: VecDeque::new(), start: Instant::now(), sent: VecDeque::new(), next: 0, failed: false }
    }
    // A slow viewer holds back the next composition. Never discard an encoded
    // frame that the following pictures may already depend on.
    pub fn ready(&self) -> bool {
        !self.failed && self.pending.len() < 2 && self.pending.len() + self.sent.len() < 12
            && self.sent.iter().map(|x| x.2).sum::<usize>() < 192 * 1024
            && self.sent.front().is_none_or(|x| x.1.elapsed() < Duration::from_millis(180))
    }
    pub fn painted(&mut self, id: u64) {
        if let Some(i) = self.sent.iter().position(|x| x.0 == id) { self.sent.drain(..=i); }
    }
    pub fn kept(&mut self, w: i32, h: i32) -> Option<Sheets> {
        let same = self.encoder.as_ref().is_some_and(|e| e.size == (w, h));
        if !same {
            self.pending.clear();
            self.encoder = None;
            self.encoder = Encoder::new((w, h), self.hevc, 8_000_000);
            if self.encoder.is_none() { self.failed = true; return None; }
            self.screen.resize((w * h * 4) as usize, 0);
        }
        let to = self.screen.as_mut_ptr();
        Some(Sheets { to, last: same.then_some(to as *const u8), stride: w as usize * 4, turned: false })
    }
    pub fn submit(&mut self) {
        let at = Instant::now();
        let stamp = (at.duration_since(self.start).as_micros() * 9 / 100) as u64;
        if self.encoder.as_mut().is_some_and(|e| e.submit(&self.screen, stamp)) { self.pending.push_back(at); }
        else { self.failed = true; }
    }
    pub fn alarm(&self) -> Option<(i32, u64)> {
        let age = self.pending.front()?.elapsed().as_nanos() as u64;
        Some((self.encoder.as_ref()?.alarm.as_raw_fd(), 40_000_000u64.saturating_sub(age)))
    }
    pub fn packet(&mut self) -> Option<(u64, bool, Vec<u8>)> {
        let (fd, left) = self.alarm()?;
        Alarm(fd).calm();
        // A quiet screen may never supply the next picture. Flush the tail
        // after a short wait even if the hardware has kept one frame.
        let bytes = match self.encoder.as_mut()?.take(left == 0) {
            Ok(Some(d)) => d,
            Ok(None) => return None,
            Err(_) => { self.failed = true; return None; }
        };
        self.pending.pop_front();
        self.next += 1;
        self.sent.push_back((self.next, Instant::now(), bytes.len()));
        // The parameter sets precede the first picture after a rotation.
        let key = bytes.get(4).is_some_and(|n| if self.hevc { n >> 1 & 63 == 32 } else { n & 31 == 7 });
        Some((self.next, key, bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn slow_viewer() {
        let mut v = Video::new(false);
        for i in 1..=12 { assert!(v.ready()); v.sent.push_back((i, Instant::now(), 512)); }
        assert!(!v.ready());
        v.painted(13);
        assert!(!v.ready());
        v.painted(11);
        assert!(v.ready());
        v.sent.push_back((13, Instant::now(), 192 * 1024));
        assert!(!v.ready());
        v.painted(13);
        assert!(v.ready());
        assert!(v.kept(101, 102).is_none() && v.failed);
        assert!(!valid((i32::MAX - 1, 4096)));
    }
    #[test]
    #[ignore = "requires hardware HEVC and AVC encoders"]
    fn a_new_size_starts_a_new_sequence() {
        for hevc in [true, false] {
            let mut v = Video::new(hevc);
            for (w, h) in [(1080, 2400), (2400, 1080)] {
                assert!(v.kept(w, h).unwrap().last.is_none());
                v.screen.fill(128);
                v.submit();
                assert!(v.kept(w, h).unwrap().last.is_some());
                v.submit();
                assert!(!v.ready());
                for first in [true, false] {
                    let until = Instant::now() + Duration::from_secs(2);
                    let (id, key, data) = loop {
                        if let Some(p) = v.packet() { break p; }
                        assert!(!v.failed && Instant::now() < until);
                        std::thread::sleep(Duration::from_millis(1));
                    };
                    if first {
                        assert!(key);
                        let nal: Vec<_> = data.windows(5).filter(|p| p[..4] == [0,0,0,1]).map(|p| if hevc { p[4] >> 1 & 63 } else { p[4] & 31 }).collect();
                        assert!(nal.starts_with(if hevc { &[32,33,34] } else { &[7,8] }), "{nal:?}");
                    }
                    v.painted(id);
                }
                assert!(v.ready() && v.alarm().is_none());
            }
        }
    }
}
