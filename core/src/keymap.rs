//! Keys for games: what a key does in the app in front, as whoever sits at the window has chosen it for that app. One press of a key is one finger or one other key,
//! and that is all there can be: nothing here presses twice, plays back several presses or waits for a time to come. The only clock is that of a swipe, which needs a
//! moment to get from one place to the other. What programs send does not come through here (robot.rs).
//!
//! The map of an app is the file /data/system/keys/<package>, a line for each key (written by tinydroid/Keymap.java). Keyboard keys have the numbers of Android, gamepad inputs use the range below; places are parts
//! of the width and of the height of the screen, and how far a stick goes is a part of the shorter side.
//!     tap 62 0.5 0.9                    a finger that is there as long as the key is down
//!     swipe 45 0.2 0.5 0.8 0.5          a finger that goes from one place to another and lifts
//!     stick 51 29 47 32 0.2 0.8 0.15    a finger that goes up, left, down and right from its place, or two of them at once
//!     key 38 66                         another key
//!     off                               for now every key is what it is
use crate::fw::os::InputEv;
use crate::vm::Vm;

/// So long a swipe takes, and so long it is from one step of it to the next, in ns
const WAY: u64 = 150_000_000;
const PACE: u64 = 8_000_000;
/// Host-only sources: standard gamepad buttons, then left stick up, down, left and right. 820 cancels the pad.
pub const PAD: std::ops::Range<i32> = 800..820;
/// Home and Back are never anything else: there is always a way out.
const OUT: [i32; 2] = [3, 4];
/// Ctrl+Shift+F9 opens the layer in which the map is made, and closes it (tinydroid/KeyEditor.java).
const EDIT: (i32, i32) = (139, 0x1001);
/// Ctrl and Shift, on the left and on the right
const WITH: [i32; 4] = [113, 114, 59, 60];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does { Tap, Swipe, Stick, Key(i32) }
struct Entry { does: Does, keys: [i32; 4], at: [f32; 4], /* which of its keys are down */ down: u8, /* when its swipe began; 0: none is under way */ since: u64 }
#[derive(Clone, Copy, PartialEq, Debug)]
enum Act { /* down, up or move, which finger, where on the screen */ Touch(i32, i32, f32, f32), /* down or up, and which one */ Key(i32, i32), /* for the layer in which the map is made */ Pressed(i32), Edit }
#[derive(Default)]
pub struct Map { all: Vec<Entry>, pad: bool, /* keys that are down and that the app knows nothing of */ held: Vec<i32>, /* somebody writes text */ pub typing: bool, /* the map is being made */ edit: bool, /* Ctrl or Shift, if one of them went down last while it is */ alone: Option<i32>, /* when swipes went on last */ went: u64, out: Vec<Act> }

/// A line of the file; None: nobody understands it
fn entry(l: &str) -> Option<Entry> {
    let w: Vec<&str> = l.split_ascii_whitespace().collect();
    let key = |i: usize| w.get(i).and_then(|k| k.parse().ok()).filter(|k| (1..1000).contains(k));
    let part = |i: usize| w.get(i).and_then(|p| p.parse().ok()).filter(|p| (0. ..=1.).contains(p));
    let (does, n, m) = match *w.first()? { "tap" => (Does::Tap, 1, 2), "swipe" => (Does::Swipe, 1, 4), "stick" => (Does::Stick, 4, 3), "key" => (Does::Key(key(2).filter(|k| !(PAD.start..=PAD.end).contains(k))?), 1, 0), _ => return None };
    let (mut keys, mut at) = ([0; 4], [0.; 4]);
    for i in 0..n { keys[i] = key(1 + i).filter(|k| !OUT.contains(k) && *k != PAD.end)?; }
    for i in 0..m { at[i] = part(1 + n + i)?; }
    Some(Entry { does, keys, at, down: 0, since: 0 })
}
fn read(s: &str) -> Vec<Entry> { if s.lines().any(|l| l.trim() == "off") { vec![] } else { s.lines().filter_map(entry).collect() } }
/// A place on a screen of this size, and never beside it
fn on((w, h): (f32, f32), x: f32, y: f32) -> (f32, f32) { (x.clamp(0., w - 1.), y.clamp(0., h - 1.)) }
impl Entry {
    fn first(&self, s: (f32, f32)) -> (f32, f32) { on(s, self.at[0] * s.0, self.at[1] * s.1) }
    /// Where the finger of a stick is while these keys are down
    fn stick(&self, s: (f32, f32)) -> (f32, f32) {
        let k = |b: u8| (self.down >> b & 1) as f32;
        let (x, y) = (k(3) - k(1), k(2) - k(0));
        let far = self.at[2] * s.0.min(s.1) / x.hypot(y).max(1.);
        on(s, self.at[0] * s.0 + x * far, self.at[1] * s.1 + y * far)
    }
    /// How far a swipe has come
    fn swipe(&self, now: u64, s: (f32, f32)) -> (f32, f32) {
        let t = (now.saturating_sub(self.since) as f32 / WAY as f32).min(1.);
        on(s, (self.at[0] + (self.at[2] - self.at[0]) * t) * s.0, (self.at[1] + (self.at[3] - self.at[1]) * t) * s.1)
    }
}
impl Map {
    /// Only the editor or an app with a binding needs the window to look for a controller.
    pub fn wants_pad(&self) -> bool { self.edit || self.pad && !self.typing }
    fn set(&mut self, all: Vec<Entry>, edit: bool) {
        self.pad = all.iter().any(|e| e.keys.iter().any(|k| PAD.contains(k)));
        (self.all, self.edit, self.alone) = (all, edit, None);
    }
    /// A key goes down (0) or comes up (1). If the app is not to hear of it, what comes of it instead is in `out`.
    fn key(&mut self, action: i32, code: i32, meta: i32, now: u64, s: (f32, f32)) -> bool {
        if code == PAD.end {
            // A swipe can still be moving after its button came up. Leave the keyboard and mouse alone.
            for k in PAD { self.key(1, k, 0, now, s); }
            for (i, e) in self.all.iter_mut().enumerate() {
                if e.since != 0 && PAD.contains(&e.keys[0]) {
                    let p = e.swipe(now, s);
                    self.out.push(Act::Touch(1, i as i32 + 1, p.0, p.1));
                    e.since = 0;
                }
            }
            return true;
        }
        let held = self.held.iter().position(|k| *k == code);
        if action == 0 {
            // whoever holds a key down has pressed it once
            if held.is_some() { return true; }
            let done = code == EDIT.0 && meta & EDIT.1 == EDIT.1;
            if done || self.edit && code != OUT[0] {
                self.held.push(code);
                // (whoever closes the layer presses Ctrl and Shift first: they are meant when they come up and nothing has come after them)
                self.alone = Some(code).filter(|k| WITH.contains(k));
                if self.alone.is_none() { self.out.push(if done { Act::Edit } else { Act::Pressed(code) }); }
                return true;
            }
            if self.typing { return PAD.contains(&code); }
        } else if let Some(i) = held {
            self.held.swap_remove(i);
            if self.alone == Some(code) { self.alone = None; self.out.push(Act::Pressed(code)); }
        } else { return PAD.contains(&code); }
        let Some((i, k)) = self.all.iter().enumerate().find_map(|(i, e)| e.keys.iter().position(|x| *x == code && code > 0).map(|k| (i, k))) else { return action != 0 || PAD.contains(&code) };
        // each entry has one finger at most, and 0 is that of the mouse
        let (e, who, out) = (&mut self.all[i], i as i32 + 1, &mut self.out);
        let was = e.down;
        if action == 0 { self.held.push(code); e.down |= 1 << k; } else { e.down &= !(1 << k); }
        // its finger is gone already
        if was == e.down { return true; }
        let p = e.first(s);
        match e.does {
            Does::Tap => out.push(Act::Touch(action, who, p.0, p.1)),
            Does::Key(c) => out.push(Act::Key(action, c)),
            Does::Swipe => if action == 0 {
                if e.since != 0 { let q = e.swipe(now, s); out.push(Act::Touch(1, who, q.0, q.1)); }
                (e.since, self.went) = (now.max(1), now);
                out.push(Act::Touch(0, who, p.0, p.1));
            },
            Does::Stick => {
                if was == 0 { out.push(Act::Touch(0, who, p.0, p.1)); }
                let up = e.down == 0;
                if up { e.down = was; }
                // (it says once more where it is before it lifts: a finger that has rested does not throw anything)
                let q = e.stick(s);
                out.push(Act::Touch(2, who, q.0, q.1));
                if up { e.down = 0; out.push(Act::Touch(1, who, q.0, q.1)); }
            }
        }
        true
    }
    /// Everything that keys hold is let go: fingers, and other keys. A key that is still down does nothing until it is pressed again.
    fn lift(&mut self, now: u64, s: (f32, f32)) {
        for (i, e) in self.all.iter_mut().enumerate() {
            let p = match e.does { Does::Swipe => e.swipe(now, s), Does::Stick => e.stick(s), _ => e.first(s) };
            let there = if e.does == Does::Swipe { e.since != 0 } else { e.down != 0 };
            (e.down, e.since) = (0, 0);
            if there { self.out.push(if let Does::Key(c) = e.does { Act::Key(1, c) } else { Act::Touch(1, i as i32 + 1, p.0, p.1) }); }
        }
    }
    /// Swipes that are under way go on. How long until the next step?
    fn go(&mut self, now: u64, s: (f32, f32)) -> u64 {
        if self.all.iter().all(|e| e.since == 0) { return u64::MAX; }
        if now < self.went + PACE { return self.went + PACE - now; }
        self.went = now;
        for (i, e) in self.all.iter_mut().enumerate().filter(|e| e.1.since != 0) {
            let (p, who) = (e.swipe(now, s), i as i32 + 1);
            self.out.push(Act::Touch(2, who, p.0, p.1));
            if now >= e.since + WAY { e.since = 0; self.out.push(Act::Touch(1, who, p.0, p.1)); }
        }
        PACE
    }
}

fn size(vm: &Vm) -> (f32, f32) { let s = &vm.ext.fw.screen; (s.w.max(1) as f32, s.h.max(1) as f32) }
/// What has come of it goes to the app, or to the layer in which the map is made.
fn say(vm: &mut Vm, meta: i32) {
    let now = vm.host.now();
    for a in std::mem::take(&mut vm.ext.fw.keymap.out) {
        let (action, x, y, key, meta) = match a {
            Act::Touch(a, who, x, y) => (a, x, y, 0, who),
            Act::Key(a, k) => (a, 0., 0., k, meta),
            Act::Pressed(k) => { crate::machine::tell(vm, "Ltinydroid/KeyEditor;", "pressed(Ljava/lang/String;)V", &k.to_string()); continue; }
            Act::Edit => { crate::machine::tell(vm, "Ltinydroid/KeyEditor;", "toggle(Ljava/lang/String;)V", ""); continue; }
        };
        crate::machine::wake(vm, now);
        vm.ext.fw.pulse.hand = now;
        crate::fw::input::inject(vm, InputEv { action, x, y, time: now as i64, key, meta });
    }
}
/// A key of whoever sits at the window. Is it one of the map, so that the app hears nothing of the key itself?
pub fn key(vm: &mut Vm, action: i32, code: i32, meta: i32) -> bool {
    let (now, s) = (vm.host.now(), size(vm));
    let m = &mut vm.ext.fw.keymap;
    // the app is left
    if code == OUT[0] { m.lift(now, s); }
    let mine = m.key(action, code, meta, now, s);
    say(vm, meta);
    mine
}
/// How long until there is something to do; 0: something has just been done
pub fn step(vm: &mut Vm) -> u64 {
    let (now, s) = (vm.host.now(), size(vm));
    let d = vm.ext.fw.keymap.go(now, s);
    if vm.ext.fw.keymap.out.is_empty() { return d; }
    say(vm, 0);
    0
}
fn lift(vm: &mut Vm) { let (now, s) = (vm.host.now(), size(vm)); vm.ext.fw.keymap.lift(now, s); say(vm, 0); }
/// The map of the app in front, which is new or has changed. `edit`: it is being made now, and the keys are for the layer that does that
pub fn begin(vm: &mut Vm, edit: bool) {
    lift(vm);
    let f = format!("/data/system/keys/{}", vm.ext.fw.pkg);
    let s = if edit { None } else { vm.ext.files.slurp(&f) };
    let m = &mut vm.ext.fw.keymap;
    m.set(s.map_or(vec![], |s| read(&String::from_utf8_lossy(&s))), edit);
}
/// Somebody begins to write text, or has done so: until then every key is what it is.
pub fn typing(vm: &mut Vm, on: bool) { if on { lift(vm); } vm.ext.fw.keymap.typing = on; }

#[cfg(test)]
mod tests {
    use super::*;
    use Act::*;
    const S: (f32, f32) = (200., 400.);
    fn map(s: &str) -> Map { Map { all: read(s), ..Default::default() } }
    /// A key at this time (ms): is it one of the map, and what comes of it?
    fn key(m: &mut Map, action: i32, code: i32, ms: u64) -> (bool, Vec<Act>) { let r = m.key(action, code, 0, ms * 1_000_000, S); (r, std::mem::take(&mut m.out)) }
    fn near(a: &[Act], b: &[Act]) { assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| match (a, b) { (Touch(a, i, x, y), Touch(b, k, u, v)) => a == b && i == k && (x - u).abs() < 0.1 && (y - v).abs() < 0.1, _ => a == b }), "{a:?} instead of {b:?}"); }

    #[test]
    fn keymap_lines() {
        // what nobody understands is left out: too short, beside the screen, no number, the way out, an unknown word
        let m = read("tap 51 0.25 0.5\n\ntap 52\ntap 52 0.5\ntap 52 1.5 0.5\ntap 52 NaN 0.5\ntap x 0.5 0.5\ntap -1 0.5 0.5\ntap 4 0.5 0.5\ntap 3 0.5 0.5\nturbo 52 0.5 0.5\nkey 52\nstick 51 29 47 0.2 0.8 0.1\n\u{fffd}\nkey 38 66\n");
        assert_eq!(m.iter().map(|e| (e.does, e.keys[0])).collect::<Vec<_>>(), [(Does::Tap, 51), (Does::Key(66), 38)]);
        assert!(read("tap 51 0.25 0.5\noff\n").is_empty() && read("").is_empty());
    }
    #[test]
    fn keymap_places() {
        let mut m = map("tap 51 0.25 0.5\ntap 32 1 1");
        assert_eq!(key(&mut m, 0, 51, 0), (true, vec![Touch(0, 1, 50., 200.)]));
        // it comes again and again while it is held
        assert_eq!(key(&mut m, 0, 51, 500), (true, vec![]));
        // another finger, at the same time, and on the screen
        assert_eq!(key(&mut m, 0, 32, 510), (true, vec![Touch(0, 2, 199., 399.)]));
        assert_eq!(key(&mut m, 1, 51, 600), (true, vec![Touch(1, 1, 50., 200.)]));
        assert_eq!(key(&mut m, 1, 32, 600), (true, vec![Touch(1, 2, 199., 399.)]));
        // others are what they are
        assert_eq!((key(&mut m, 0, 33, 700), key(&mut m, 1, 33, 710), key(&mut m, 0, 0, 720)), ((false, vec![]), (false, vec![]), (false, vec![])));
    }
    #[test]
    fn keymap_other_keys() {
        let mut m = map("key 38 66");
        assert_eq!((key(&mut m, 0, 38, 0).1, key(&mut m, 0, 38, 400).1, key(&mut m, 1, 38, 500).1), (vec![Key(0, 66)], vec![], vec![Key(1, 66)]));
    }
    #[test]
    fn keymap_sticks() {
        // up, left, down, right around (100, 200), 40 far
        let mut m = map("stick 51 29 47 32 0.5 0.5 0.2");
        near(&key(&mut m, 0, 51, 0).1, &[Touch(0, 1, 100., 200.), Touch(2, 1, 100., 160.)]);
        near(&key(&mut m, 0, 32, 10).1, &[Touch(2, 1, 128.28, 171.72)]);
        near(&key(&mut m, 1, 51, 20).1, &[Touch(2, 1, 140., 200.)]);
        // left and right together are neither
        near(&key(&mut m, 0, 29, 30).1, &[Touch(2, 1, 100., 200.)]);
        near(&key(&mut m, 1, 32, 40).1, &[Touch(2, 1, 60., 200.)]);
        near(&key(&mut m, 1, 29, 50).1, &[Touch(2, 1, 60., 200.), Touch(1, 1, 60., 200.)]);
    }
    #[test]
    fn keymap_swipes() {
        let mut m = map("swipe 45 0 0.5 1 0.5");
        let go = |m: &mut Map, ms: u64| (m.go(ms * 1_000_000, S), std::mem::take(&mut m.out));
        assert_eq!(go(&mut m, 90), (u64::MAX, vec![]));
        assert_eq!(key(&mut m, 0, 45, 100).1, [Touch(0, 1, 0., 200.)]);
        // the key may come up before the finger is there
        assert_eq!((key(&mut m, 1, 45, 101), go(&mut m, 102)), ((true, vec![]), (6_000_000, vec![])));
        near(&go(&mut m, 175).1, &[Touch(2, 1, 100., 200.)]);
        near(&go(&mut m, 260).1, &[Touch(2, 1, 199., 200.), Touch(1, 1, 199., 200.)]);
        assert_eq!(go(&mut m, 300), (u64::MAX, vec![]));
        // pressed again on the way: that finger lifts where it is, and there is a new one
        key(&mut m, 0, 45, 400); key(&mut m, 1, 45, 410);
        near(&key(&mut m, 0, 45, 475).1, &[Touch(1, 1, 100., 200.), Touch(0, 1, 0., 200.)]);
    }
    #[test]
    fn keymap_lets_go() {
        let mut m = map("tap 51 0.5 0.5\nkey 38 66\nswipe 45 0 0.5 1 0.5\nstick 19 21 20 22 0.5 0.5 0.2");
        for k in [51, 38, 45, 22] { key(&mut m, 0, k, 0); }
        m.lift(75_000_000, S);
        near(&std::mem::take(&mut m.out), &[Touch(1, 1, 100., 200.), Key(1, 66), Touch(1, 3, 100., 200.), Touch(1, 4, 140., 200.)]);
        // the keys are still down: they do nothing before they are pressed again, and the app does not hear that they come up
        for k in [51, 38, 45, 22] { assert_eq!((key(&mut m, 0, k, 100), key(&mut m, 1, k, 110)), ((true, vec![]), (true, vec![]))); }
        assert_eq!(key(&mut m, 0, 51, 200).1, [Touch(0, 1, 100., 200.)]);
        // somebody writes: the finger still lifts with its key, then every key is what it is
        m.typing = true;
        assert_eq!((key(&mut m, 1, 51, 300), key(&mut m, 0, 51, 310), key(&mut m, 1, 51, 320)), ((true, vec![Touch(1, 1, 100., 200.)]), (false, vec![]), (false, vec![])));
    }
    #[test]
    fn keymap_is_made() {
        let mut m = map("");
        assert_eq!((m.key(0, 139, 0x3041, 0, S), m.key(1, 139, 0, 0, S), std::mem::take(&mut m.out)), (true, true, vec![Edit]));
        assert_eq!((key(&mut m, 0, 139, 0), key(&mut m, 1, 139, 0)), ((false, vec![]), (false, vec![])));
        m.edit = true;
        // Back is for the layer, too, but not Home
        assert_eq!((key(&mut m, 0, 51, 0), key(&mut m, 1, 51, 0), key(&mut m, 0, 4, 0), key(&mut m, 1, 4, 0), key(&mut m, 0, 3, 0)), ((true, vec![Pressed(51)]), (true, vec![]), (true, vec![Pressed(4)]), (true, vec![]), (false, vec![])));
        // Ctrl and Shift are keys like others, but whoever closes the layer presses them, too: they count when they come up and were alone
        for k in [113, 59, 114, 60] { assert_eq!((key(&mut m, 0, k, 0), key(&mut m, 0, k, 400), key(&mut m, 1, k, 500)), ((true, vec![]), (true, vec![]), (true, vec![Pressed(k)]))); }
        for k in [113, 59] { assert_eq!(key(&mut m, 0, k, 600), (true, vec![])); }
        assert_eq!((m.key(0, 139, 0x3041, 0, S), std::mem::take(&mut m.out)), (true, vec![Edit]));
        for k in [59, 139, 113] { assert_eq!(key(&mut m, 1, k, 700), (true, vec![])); }
        // with one of them down any other key is what it always is
        assert_eq!((key(&mut m, 0, 59, 800), key(&mut m, 0, 51, 810), key(&mut m, 1, 51, 820), key(&mut m, 1, 59, 830)), ((true, vec![]), (true, vec![Pressed(51)]), (true, vec![]), (true, vec![])));
    }
    #[test]
    fn gamepad_needed() {
        let mut m = Map::default();
        for (s, edit, want) in [("", false, false), ("key 29 30", false, false), ("stick 51 29 47 819 0.5 0.5 0.2", false, true), ("off\ntap 800 0 0", false, false), ("", true, true), ("tap 800 0 0", false, true)] {
            m.set(read(s), edit);
            assert_eq!(m.wants_pad(), want);
        }
        m.typing = true;
        assert!(!m.wants_pad());
        m.set(vec![], true);
        assert!(m.wants_pad());
    }
    #[test]
    fn gamepad_switch() {
        let mut m = map("stick 816 818 817 819 0.5 0.5 0.2");
        key(&mut m, 0, 816, 0);
        key(&mut m, 0, 819, 1);
        m.lift(2, S);
        near(&std::mem::take(&mut m.out), &[Touch(1, 1, 128.28, 171.72)]);
        m.all = read("key 816 66");
        assert_eq!(key(&mut m, 0, 816, 3), (true, vec![]));
        assert_eq!(key(&mut m, 1, 816, 4), (true, vec![]));
        assert_eq!(key(&mut m, 0, 816, 5).1, [Key(0, 66)]);
        assert_eq!(key(&mut m, 1, 820, 6).1, [Key(1, 66)]);
        assert!(read("key 29 800\nkey 29 820\ntap 820 0 0").is_empty());
    }
    #[test]
    fn gamepad() {
        let mut m = map("tap 800 0.5 0.5\nkey 801 66\nswipe 812 0 0 1 1\nkey 29 30");
        assert_eq!(key(&mut m, 0, 800, 1), (true, vec![Touch(0, 1, 100., 200.)]));
        assert_eq!(key(&mut m, 0, 800, 2), (true, vec![]));
        key(&mut m, 0, 801, 3);
        key(&mut m, 0, 812, 4);
        key(&mut m, 1, 812, 5);
        key(&mut m, 0, 29, 6);
        near(&key(&mut m, 1, 820, 79).1, &[Touch(1, 1, 100., 200.), Key(1, 66), Touch(1, 3, 100., 200.)]);
        assert_eq!(key(&mut m, 1, 29, 80).1, vec![Key(1, 30)]);
        assert_eq!(m.go(999999999, S), u64::MAX);
        m.typing = true;
        assert_eq!(key(&mut m, 0, 800, 81), (true, vec![]));
        assert!(!key(&mut m, 0, 29, 82).0);
        assert_eq!(key(&mut map("off\ntap 800 0 0"), 0, 800, 83), (true, vec![]));
    }
}
