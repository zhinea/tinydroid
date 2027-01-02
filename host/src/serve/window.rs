// A frame can contain several rectangles. Only its final rectangle consumes a slot.
// While full, view.rs keeps damage instead of encoding a queue of obsolete pictures.
use std::collections::VecDeque;
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct Window {
    pub(super) next: u64,
    sent: VecDeque<(u64, Instant, usize)>,
    bytes: usize,
}

impl Window {
    pub(super) fn resume(next: u64) -> Self { Self { next, ..Default::default() } }

    pub(super) fn ready(&self, now: Instant) -> bool {
        self.sent.len() < 3
            && self.sent.iter().map(|f| f.2).sum::<usize>() < 512 * 1024
            && self.sent.front().is_none_or(|f| now.duration_since(f.1) < Duration::from_millis(100))
    }

    pub(super) fn piece(&mut self, bytes: usize, last: bool) -> Option<u64> {
        self.bytes += bytes;
        if !last { return None; }
        self.next = self.next.wrapping_add(1);
        self.sent.push_back((self.next, Instant::now(), std::mem::take(&mut self.bytes)));
        Some(self.next)
    }

    pub(super) fn painted(&mut self, id: u64) {
        if let Some(i) = self.sent.iter().position(|f| f.0 == id) { self.sent.drain(..=i); }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cumulative_ack_is_bounded() {
        let mut w = Window::default();
        for i in 1..=3 {
            assert!(w.ready(Instant::now()));
            assert_eq!(w.piece(12, false), None);
            assert_eq!(w.piece(12, true), Some(i));
        }
        w.painted(4);
        assert!(!w.ready(Instant::now()));
        w.painted(2);
        w.painted(2);
        w.painted(1);
        assert_eq!(w.sent.len(), 1);
        assert!(w.ready(Instant::now()));
        w.painted(3);
        assert!(w.sent.is_empty());
    }
    #[test]
    fn acknowledgements_from_the_previous_app_cannot_release_a_new_frame() {
        let mut w = Window::resume(7);
        assert_eq!(w.piece(1, true), Some(8));
        w.painted(7);
        assert_eq!(w.sent.len(), 1);
    }
    #[test]
    fn old_or_large_frames_apply_backpressure() {
        let mut w = Window::default();
        w.piece(1, true);
        assert!(!w.ready(Instant::now() + Duration::from_millis(101)));
        w.painted(1);
        w.piece(300_000, false);
        w.piece(300_000, true);
        assert!(!w.ready(Instant::now()));
        w.painted(2);
        assert!(w.ready(Instant::now()));
    }
}
