//! Only a desktop window with something to play needs a Core Audio unit.
//! Android owns the playback clock, even if the output device goes away.
use std::ffi::c_void;
use std::ptr::NonNull;
use std::time::{Duration, Instant};
use tinydroid_core::fw::audio::RATE;

type Unit = *mut c_void;
extern "C" {
    fn td_sound_new() -> Unit;
    fn td_sound_start(s: Unit, rate: u32) -> i32;
    fn td_sound_write(s: Unit, input: *const i16, frames: usize, lead: usize) -> usize;
    #[cfg(any(test, feature = "trace"))]
    fn td_sound_position(s: Unit) -> u64;
    fn td_sound_close(s: Unit) -> i32;
    #[cfg(test)]
    fn td_sound_read(s: Unit, output: *mut i16, frames: usize) -> usize;
}

const LEAD: usize = RATE as usize / 50;
const QUIET: Duration = Duration::from_secs(5);
struct Output {
    unit: NonNull<c_void>, last: Instant, full: Option<Instant>,
    #[cfg(feature = "trace")]
    dropped: usize,
}
impl Output {
    fn new(now: Instant) -> Option<Self> {
        Some(Self { unit: NonNull::new(unsafe { td_sound_new() })?, last: now, full: None, #[cfg(feature = "trace")] dropped: 0 })
    }
    fn write(&mut self, pcm: &[i16], lead: usize) -> usize {
        let n = unsafe { td_sound_write(self.unit.as_ptr(), pcm.as_ptr(), pcm.len() / 2, lead) };
        #[cfg(feature = "trace")]
        { self.dropped += pcm.len() / 2 - n; }
        n
    }
    fn start(&mut self) -> i32 { unsafe { td_sound_start(self.unit.as_ptr(), RATE) } }
    #[cfg(any(test, feature = "trace"))]
    fn position(&self) -> u64 { unsafe { td_sound_position(self.unit.as_ptr()) } }
}
impl Drop for Output {
    fn drop(&mut self) {
        #[cfg(feature = "trace")]
        if std::env::var_os("TINYDROID_AUDIO").is_some() {
            eprintln!("Core Audio: {} frames consumed including lead, {} dropped", self.position(), self.dropped);
        }
        let e = unsafe { td_sound_close(self.unit.as_ptr()) };
        if e != 0 { eprintln!("Core Audio: cannot dispose output ({e})"); }
    }
}

#[derive(Default)]
pub struct Speaker { out: Option<Output>, retry: Option<Instant> }
impl Speaker {
    pub fn play(&mut self, pcm: &[i16]) {
        let now = Instant::now();
        if pcm.len() < 2 || self.retry.is_some_and(|t| now < t) { return; }
        let audible = pcm.iter().any(|&s| s != 0);
        if let Some(out) = &mut self.out {
            if audible { out.last = now; }
            if out.write(pcm, LEAD) > 0 { out.full = None; }
            // A full queue for a whole second means the device has stopped asking.
            else if now.duration_since(*out.full.get_or_insert(now)) >= Duration::from_secs(1) {
                self.close();
                self.retry = Some(now + QUIET);
            }
        } else if audible {
            self.retry = Some(now + QUIET);
            let Some(mut out) = Output::new(now) else { return };
            out.write(pcm, LEAD);
            let e = out.start();
            if e != 0 { eprintln!("Core Audio: cannot start output ({e})"); return; }
            self.out = Some(out);
            self.retry = None;
        }
    }
    pub fn tick(&mut self) { if self.out.as_ref().is_some_and(|o| o.last.elapsed() >= QUIET) { self.close(); } }
    pub fn close(&mut self) { self.out = None; }
}

#[cfg(test)]
mod tests {
    use super::*;
    impl Output {
        // Without a started unit the test is the only reader.
        fn read(&mut self, dst: &mut [i16]) -> usize {
            unsafe { td_sound_read(self.unit.as_ptr(), dst.as_mut_ptr(), dst.len() / 2) }
        }
    }

    #[test]
    fn short_bursts_keep_both_channels_and_zero_fill() {
        let mut out = Output::new(Instant::now()).unwrap();
        assert_eq!(out.write(&[1, -2], 2), 1);
        assert_eq!(out.write(&[3, -4], 2), 1);
        let mut dst = [7; 10];
        assert_eq!(out.read(&mut dst), 4);
        assert_eq!(dst, [0, 0, 0, 0, 1, -2, 3, -4, 0, 0]);
        assert_eq!(out.read(&mut dst), 0);
        assert_eq!(dst, [0; 10]);
        assert_eq!(out.position(), 4);
        assert_eq!(out.write(&[5, -6], 1), 1);
        assert_eq!(out.read(&mut dst), 2);
        assert_eq!(&dst[..4], &[0, 0, 5, -6]);
    }

    #[test]
    fn wrap_and_overflow_never_overwrite_pending_frames() {
        let mut out = Output::new(Instant::now()).unwrap();
        let pcm: Vec<i16> = (0..20000).collect();
        let n = out.write(&pcm, 0);
        assert!(n > 100 && n < pcm.len() / 2);
        assert_eq!(out.write(&[1, 2], 0), 0);
        let mut dst = vec![0; n * 2];
        assert_eq!(out.read(&mut dst[..34]), 17);
        assert_eq!(&dst[..34], &pcm[..34]);
        assert_eq!(out.write(&pcm, 0), 17);
        assert_eq!(out.read(&mut dst), n);
        assert_eq!(dst, [&pcm[34..n*2], &pcm[..34]].concat());
        // Both ends now start at frame 17. One write must span the end of the ring.
        assert_eq!(out.write(&pcm[..n*2], 0), n);
        assert_eq!(out.read(&mut dst), n);
        assert_eq!(dst, pcm[..n*2]);
    }

    #[test]
    fn silence_and_retry_do_not_open_the_device() {
        let mut s = Speaker::default();
        s.play(&[0; 2048]);
        assert!(s.out.is_none() && s.retry.is_none());
        s.retry = Some(Instant::now() + QUIET);
        s.play(&[1, 2]);
        assert!(s.out.is_none());
        s.out = Output::new(Instant::now() - QUIET);
        s.tick();
        assert!(s.out.is_none());
    }

    #[test]
    fn stalled_output_closes_and_backs_off() {
        let mut s = Speaker::default();
        let mut out = Output::new(Instant::now()).unwrap();
        let samples = [1; 20000];
        assert!(out.write(&samples, 0) < samples.len() / 2);
        s.out = Some(out);
        s.play(&[1, 2]);
        assert!(s.out.as_ref().unwrap().full.is_some());
        s.out.as_mut().unwrap().full = Some(Instant::now() - Duration::from_secs(2));
        s.play(&[1, 2]);
        assert!(s.out.is_none() && s.retry.unwrap() > Instant::now());
    }

    #[test]
    #[ignore = "requires the default macOS audio output"]
    fn default_output_drains_and_reopens() {
        let mut s = Speaker::default();
        for _ in 0..2 {
            // One least significant bit, with no change to the system volume.
            s.play(&[1, -1]);
            let out = s.out.as_ref().expect("no default output");
            let until = Instant::now() + Duration::from_secs(3);
            while out.position() < LEAD as u64 + 1 && Instant::now() < until { std::thread::sleep(Duration::from_millis(5)); }
            assert_eq!(out.position(), LEAD as u64 + 1);
            s.close();
        }
    }
}
