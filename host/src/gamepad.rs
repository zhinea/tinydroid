//! One XInput controller for the window. The numbers are the same as on the page (web/www/gamepad.js).
use std::time::{Duration, Instant};
use tinydroid_core::keymap::PAD;

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct State { packet: u32, buttons: u16, lt: u8, rt: u8, x: i16, y: i16, rx: i16, ry: i16 }

#[cfg(windows)]
pub fn read(slot: u32) -> Option<State> {
    use crate::os::api::far;
    type Get = unsafe extern "system" fn(u32, *mut State) -> u32;
    static GET: std::sync::OnceLock<Option<Get>> = std::sync::OnceLock::new();
    let get = GET.get_or_init(|| {
        for dll in ["xinput1_4.dll", "xinput9_1_0.dll"] {
            let f = far(dll, c"XInputGetState");
            if f != 0 { return Some(unsafe { std::mem::transmute::<usize, Get>(f) }); }
        }
        None
    }).as_ref()?;
    let mut s = State::default();
    (unsafe { get(slot, &mut s) } == 0).then_some(s)
}

impl State {
    fn bits(&self, held: u32) -> u32 {
        // XINPUT_GAMEPAD in xinput.h: A B X Y, shoulders, back start, thumb buttons, cross.
        let b = self.buttons as u32;
        let mut bits = (b >> 12) | ((b & 0x300) >> 4) | ((b & 0x20) << 3) | ((b & 0x10) << 5) | ((b & 0xc0) << 4) | ((b & 15) << 12);
        for (i, v) in [(6, self.lt), (7, self.rt)] {
            if v > if held & (1 << i) == 0 { 30 } else { 20 } { bits |= 1 << i; }
        }
        // Up is positive. As on the page it takes 55% to press a direction, 35% to keep it down.
        let (x, y) = (self.x as i32, self.y as i32);
        for (i, v) in [(16, y), (17, -y), (18, -x), (19, x)] {
            if 100 * v >= 32768 * if held & (1 << i) == 0 { 55 } else { 35 } { bits |= 1 << i; }
        }
        bits
    }
}

pub struct Pad { slot: Option<u32>, next: Option<Instant>, retries: u8, last: Option<u32>, /* None until all controls are at rest */ held: Option<u32> }
impl Pad {
    pub const NEW: Self = Self { slot: None, next: None, retries: 0, last: None, held: None };
    pub fn reset(&mut self, send: impl FnOnce(bool, i32)) {
        if self.next.is_none() { return; }
        // Even when the button is up a swipe can still be under way.
        if self.held.is_some() { send(false, PAD.end); }
        *self = Self { slot: self.slot, ..Self::NEW };
    }
    // Windows can announce a device before XInput knows its slot. Give it a few seconds.
    pub fn devices_changed(&mut self, now: Instant) {
        if self.slot.is_none() && self.next.is_some() {
            if self.retries == 0 { self.next = Some(now); }
            self.retries = 40;
        }
    }
    /// An empty slot needs no timer once the search is over.
    pub fn wait(&self) -> u64 { self.next.filter(|_| self.slot.is_some() || self.retries != 0).map_or(u64::MAX, |at| at.saturating_duration_since(Instant::now()).as_nanos() as u64) }
    pub fn poll(&mut self, now: Instant, mut read: impl FnMut(u32) -> Option<State>, mut send: impl FnMut(bool, i32)) {
        if self.next.is_some_and(|at| now < at) { return; }
        // Keep the chosen slot until it goes away. Looking for empty slots every frame is expensive.
        let s = if let Some(i) = self.slot {
            let Some(s) = read(i) else {
                self.slot = None;
                self.reset(send);
                self.next = Some(now);
                self.devices_changed(now);
                return;
            };
            s
        } else {
            if self.retries != 0 { self.retries -= 1; }
            self.next = Some(now + Duration::from_millis(if self.retries != 0 { 200 } else { 2000 }));
            let Some((i, s)) = (0..4).find_map(|i| read(i).map(|s| (i, s))) else { return };
            self.slot = Some(i);
            self.retries = 0;
            s
        };
        self.next = Some(now + Duration::from_millis(10));
        if self.last.replace(s.packet) == Some(s.packet) { return; }
        // On first sight, on return to the window and after a disconnect, wait for the release threshold.
        let Some(held) = self.held else { if s.bits(u32::MAX) == 0 { self.held = Some(0); } return };
        let bits = s.bits(held);
        let mut changed = bits ^ held;
        while changed != 0 {
            let i = changed.trailing_zeros();
            send(bits & (1 << i) != 0, PAD.start + i as i32);
            changed &= changed - 1;
        }
        self.held = Some(bits);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_order() {
        assert_eq!(std::mem::size_of::<State>(), 16);
        let pad = State::default();
        let buttons = [0x1000, 0x2000, 0x4000, 0x8000, 0x100, 0x200, 0, 0, 0x20, 0x10, 0x40, 0x80, 1, 2, 4, 8];
        for (i, buttons) in buttons.into_iter().enumerate() {
            let s = State { buttons, lt: if i == 6 { 31 } else { 0 }, rt: if i == 7 { 31 } else { 0 }, ..pad };
            assert_eq!(s.bits(0), 1 << i);
        }
        for (i, (x, y)) in [(0, 32767), (0, -32768), (-32768, 0), (32767, 0)].into_iter().enumerate() {
            assert_eq!(State { x, y, ..pad }.bits(0), 1 << (16 + i));
        }
        assert_eq!(State { buttons: 0xc00, rx: 32767, ry: -32768, ..pad }.bits(0), 0);
        let both = (1 << 6) | (1 << 16) | (1 << 18);
        for (x, lt, held, want) in [(18022, 30, 0, 0), (18023, 31, 0, both), (11469, 21, both, both), (11468, 20, both, 0)] {
            assert_eq!(State { x: -x, y: x, lt, ..pad }.bits(held), want);
        }
    }

    #[test]
    fn one_slot() {
        let mut p = Pad::NEW;
        let t = Instant::now();
        let mut seen = vec![];
        let mut at = |ms, slot| p.poll(t + Duration::from_millis(ms), |i| { seen.push(i); (i >= slot).then_some(State::default()) }, |_, _| panic!());
        at(0, 4);
        at(1999, 2);
        at(2000, 2);
        at(2009, 0);
        at(2010, 0);
        assert_eq!(seen, [0, 1, 2, 3, 0, 1, 2, 2]);
        assert_ne!(p.wait(), u64::MAX);
        p.reset(|_, _| {});
        assert_eq!(p.wait(), u64::MAX);
        p.poll(t, |_| None, |_, _| panic!());
        assert_ne!(p.wait(), u64::MAX);
        p.reset(|_, _| panic!());
        assert_eq!(p.wait(), u64::MAX);
    }

    #[test]
    fn held_across_focus_and_disconnect() {
        let mut p = Pad::NEW;
        let mut t = Instant::now();
        let mut events = vec![];
        let mut send = |d, k| events.push((d, k));
        let mut frame = |p: &mut Pad, packet, buttons, x, send: &mut dyn FnMut(bool, i32)| {
            t += Duration::from_millis(10);
            p.poll(t, |_| Some(State { packet, buttons, x, ..State::default() }), send);
        };
        frame(&mut p, 0, 0x1000, 0, &mut send);
        frame(&mut p, 1, 0, 14000, &mut send);
        frame(&mut p, 2, 0x1000, 0, &mut send);
        frame(&mut p, 3, 0, 0, &mut send);
        frame(&mut p, 4, 0x1000, 30000, &mut send);
        frame(&mut p, 4, 0x1000, 30000, &mut send);
        frame(&mut p, 5, 0, 30000, &mut send);
        p.reset(&mut send);
        p.reset(&mut send);
        frame(&mut p, 5, 0, 30000, &mut send);
        frame(&mut p, 6, 0, 0, &mut send);
        frame(&mut p, 7, 0x1000, 0, &mut send);
        frame(&mut p, 8, 0, 0, &mut send);
        p.poll(t + Duration::from_millis(10), |_| None, &mut send);
        // Reconnection with the old packet number and a button down.
        for (packet, buttons) in [(8, 0x2000), (9, 0), (10, 0x2000)] {
            t += Duration::from_millis(10);
            p.poll(t, |_| Some(State { packet, buttons, ..State::default() }), &mut send);
        }
        p.poll(t + Duration::from_millis(10), |_| None, &mut send);
        assert_eq!(events, [(true, 800), (true, 819), (false, 800), (false, 820), (true, 800), (false, 800), (false, 820), (true, 801), (false, 820)]);
    }

    #[test]
    fn first_press_after_reconnect() {
        // A 193 ms press started 299 ms after the controller was seen at rest.
        for phase in [0, 11, 90, 199, 300, 499, 1300, 1999] {
            let mut p = Pad::NEW;
            let t = Instant::now();
            let mut events = vec![];
            let mut send = |d, c| events.push((d, c));
            p.poll(t, |_| Some(State::default()), &mut send);
            p.poll(t + Duration::from_millis(37918), |_| Some(State { buttons: 0x2000, packet: 659, ..State::default() }), &mut send);
            p.poll(t + Duration::from_millis(57830), |_| None, &mut send);
            let back = 61841 + phase;
            for ms in 57831..back + 530 {
                p.poll(t + Duration::from_millis(ms), |i| {
                    if ms < back || i != phase as u32 % 4 { return None; }
                    let packet = if ms < back + 299 { 2 } else if ms < back + 492 { 3 } else { 4 };
                    Some(State { packet, buttons: if packet == 3 { 0x2000 } else { 0 }, ..State::default() })
                }, &mut send);
            }
            assert_eq!(events, [(true, 801), (false, 820), (true, 801), (false, 801)], "phase {phase}");
        }
    }

    #[test]
    fn search_can_wake_an_idle_window_but_stops() {
        let t = Instant::now();
        let mut p = Pad::NEW;
        p.devices_changed(t);
        assert_eq!(p.wait(), u64::MAX);
        p.poll(t, |_| None, |_, _| panic!());
        assert_eq!(p.wait(), u64::MAX);
        let mut reads = 0;
        p.devices_changed(t);
        for _ in 0..40 {
            assert_ne!(p.wait(), u64::MAX);
            p.poll(p.next.unwrap(), |_| { reads += 1; None }, |_, _| panic!());
        }
        assert_eq!(reads, 160);
        assert_eq!(p.wait(), u64::MAX);
        let now = p.next.unwrap();
        p.devices_changed(now);
        p.poll(now, |_| Some(State { buttons: 0x2000, ..State::default() }), |_, _| panic!());
        p.poll(now + Duration::from_millis(10), |_| Some(State { packet: 1, ..State::default() }), |_, _| panic!());
        assert_eq!(p.held, Some(0));
    }
}
