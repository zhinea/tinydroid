//! What every window offers: the same commands, their words, their keys and the way a device sits in a screen.
//! Each system draws them in its own style and only has to say which command was chosen.
use std::borrow::Cow;
use tinydroid_core::gfx::geom::IRect;
use tinydroid_core::tr;

/// What somebody can ask the window to do, whichever computer and whoever draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Command { Back, Home, OpenFile, Rotate, FullScreen, Network, Fps, GameMode, Meter }
impl Command {
    /// The buttons below the picture, left to right, everywhere.
    pub const BAR: [Command; 5] = [Command::Back, Command::Home, Command::OpenFile, Command::Rotate, Command::FullScreen];
    /// Everything a menu can offer, in the order it is listed.
    pub const ALL: [Command; 9] = [Command::Back, Command::Home, Command::OpenFile, Command::Rotate, Command::FullScreen, Command::Network, Command::Fps, Command::GameMode, Command::Meter];
}

/// What the words depend on: what is chosen now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State { pub full: bool, pub network: bool, pub fps: u32, pub game: u8 }
impl Default for State { fn default() -> State { State { full: false, network: true, fps: 0, game: 0 } } }

/// The frame rates that can be chosen, 0: as often as the monitor changes.
pub const RATES: [u32; 5] = [0, 30, 60, 90, 120];
/// 0: as the app is, 1: always, 2: never
pub const GAMES: [u8; 3] = [0, 1, 2];

/// The name of a command in a menu.
pub fn label(c: Command, s: &State) -> Cow<'static, str> {
    match c {
        Command::Back => tr!("Back").into(),
        Command::Home => tr!("Home").into(),
        Command::OpenFile => tr!("Open APK").into(),
        Command::Rotate => tr!("Rotate").into(),
        Command::FullScreen => if s.full { tr!("Exit full screen") } else { tr!("Full screen") }.into(),
        Command::Network => if s.network { tr!("Network on") } else { tr!("Network off") }.into(),
        Command::Fps => if s.fps == 0 { tr!("Dynamic FPS").into() } else { format!("{} FPS", s.fps).into() },
        Command::GameMode => game_label(s.game),
        Command::Meter => tr!("Show FPS").into(),
    }
}
/// The short name for a button in the bar, where there is not much room.
pub fn bar_label(c: Command, s: &State) -> Cow<'static, str> {
    match c {
        Command::FullScreen if s.full => tr!("Window").into(),
        _ => label(c, s),
    }
}

pub fn rate_label(r: u32) -> Cow<'static, str> { if r == 0 { tr!("Dynamic (follows the monitor, as needed)").into() } else { format!("{r} FPS").into() } }
pub fn game_label(g: u8) -> Cow<'static, str> { match g { 1 => tr!("Game mode: on").into(), 2 => tr!("Game mode: off").into(), _ => tr!("Game mode: automatic").into() } }

/// The systems this program runs on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Platform { Mac, Windows, Linux }
pub fn here() -> Platform { if cfg!(target_vendor = "apple") { Platform::Mac } else if cfg!(windows) { Platform::Windows } else { Platform::Linux } }

/// A key in a menu. `primary` is Cmd on a Mac and Ctrl elsewhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut { pub key: &'static str, pub primary: bool, pub control: bool, pub shift: bool, pub alt: bool }
/// The key of a command in a menu. The same key stands on the same place on every computer, with the modifier of that system.
pub fn shortcut(c: Command, p: Platform) -> Option<Shortcut> {
    let main = |key| Some(Shortcut { key, primary: true, control: false, shift: false, alt: false });
    let plain = |key| Some(Shortcut { key, primary: false, control: false, shift: false, alt: false });
    match (c, p) {
        (Command::Back, Platform::Mac) => main("["),
        (Command::Home, Platform::Mac) => main("1"),
        (Command::OpenFile, _) => main("o"),
        (Command::Rotate, _) => main("r"),
        (Command::FullScreen, Platform::Mac) => Some(Shortcut { key: "f", primary: true, control: true, shift: false, alt: false }),
        (Command::FullScreen, _) => plain("F11"),
        (Command::Meter, _) => plain("F10"),
        _ => None,
    }
}

/// A line of a menu on Windows: the name, and behind a tab the key
pub fn line(c: Command, s: &State) -> String {
    let name = label(c, s);
    match shortcut(c, Platform::Windows) { Some(k) => format!("{name}\t{}{}", if k.primary { "Ctrl+" } else { "" }, k.key.to_uppercase()), None => name.into_owned() }
}

/// The sizes a device may have when nobody chose one, the largest first, with dots per inch.
pub const FITS: [(i32, i32, i32); 5] = [(720, 1280, 320), (600, 1066, 266), (540, 960, 240), (480, 854, 213), (432, 768, 192)];
/// When nothing of them fits
pub const SMALLEST: (i32, i32, i32) = (360, 640, 160);
/// The largest usual device that fits, or the smallest.
pub fn fit(fits: impl Fn(i32, i32) -> bool) -> (i32, i32, i32) { FITS.into_iter().find(|s| fits(s.0, s.1)).unwrap_or(SMALLEST) }

/// Where a picture of a device of `dev` pixels is drawn in `room`, in the middle and with its shape kept.
pub fn picture(room: (i32, i32), dev: (i32, i32)) -> IRect {
    let (w, h) = (room.0.max(1), room.1.max(1));
    let (dw, dh) = (dev.0.max(1), dev.1.max(1));
    let k = (w as f32 / dw as f32).min(h as f32 / dh as f32);
    // a few pixels more than needed are no reason to blur all of them
    let (pw, ph) = if (k - 1.).abs() * (dw.max(dh) as f32) < 2. && dw <= w && dh <= h { (dw, dh) } else { (((dw as f32 * k).round() as i32).clamp(1, w), ((dh as f32 * k).round() as i32).clamp(1, h)) };
    let (l, t) = ((w - pw) / 2, (h - ph) / 2);
    IRect::new(l, t, l + pw, t + ph)
}

/// Where a point in the window is on the device.
pub fn point(at: IRect, dev: (i32, i32), x: i32, y: i32) -> (f32, f32) {
    ((x - at.l) as f32 * dev.0 as f32 / at.w().max(1) as f32, (y - at.t) as f32 * dev.1 as f32 / at.h().max(1) as f32)
}

/// Which of `n` buttons that share the width equally is at `x`.
pub fn slot(x: i32, width: i32, n: usize) -> usize { ((x as i64 * n as i64 / width.max(1) as i64).clamp(0, n as i64 - 1)) as usize }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_same_commands_everywhere() {
        let mut all = Command::ALL.to_vec();
        all.sort_by_key(|c| *c as u8);
        all.dedup();
        assert_eq!(all.len(), Command::ALL.len());
        for c in Command::BAR { assert!(Command::ALL.contains(&c)); }
        // the bar is as long as its buttons, and every one of them is a command
        assert_eq!(Command::BAR.len(), 5);
        assert_eq!(Command::BAR, [Command::Back, Command::Home, Command::OpenFile, Command::Rotate, Command::FullScreen]);
    }
    #[test]
    fn words_follow_the_state() {
        let mut s = State::default();
        assert_ne!(label(Command::Network, &s), { s.network = !s.network; label(Command::Network, &s) });
        s.full = true;
        assert_ne!(label(Command::FullScreen, &s), label(Command::FullScreen, &State::default()));
        assert_eq!(bar_label(Command::FullScreen, &s), tr!("Window"));
        s.fps = 60;
        assert_ne!(label(Command::Fps, &s), label(Command::Fps, &State::default()));
    }
    #[test]
    fn rates_and_games_have_their_words() {
        assert_eq!(RATES, [0, 30, 60, 90, 120]);
        assert_ne!(rate_label(0), rate_label(30));
        assert_eq!(rate_label(60), "60 FPS");
        assert_eq!(GAMES, [0, 1, 2]);
        assert_ne!(game_label(0), game_label(1));
        assert_ne!(game_label(1), game_label(2));
    }
    #[test]
    fn the_same_keys_with_the_modifier_of_the_system() {
        for p in [Platform::Mac, Platform::Windows, Platform::Linux] {
            assert_eq!(shortcut(Command::Rotate, p).unwrap().key, "r");
            assert!(shortcut(Command::Rotate, p).unwrap().primary);
            assert_eq!(shortcut(Command::OpenFile, p).unwrap().key, "o");
            assert_eq!(shortcut(Command::Meter, p).unwrap().key, "F10");
            assert!(shortcut(Command::Network, p).is_none());
        }
        assert_eq!(shortcut(Command::Back, Platform::Mac).unwrap().key, "[");
        assert_eq!(shortcut(Command::Home, Platform::Mac).unwrap().key, "1");
        assert_eq!(shortcut(Command::FullScreen, Platform::Mac).unwrap().key, "f");
        assert!(shortcut(Command::FullScreen, Platform::Mac).unwrap().control);
        assert_eq!(shortcut(Command::FullScreen, Platform::Windows).unwrap().key, "F11");
        assert_eq!(shortcut(Command::FullScreen, Platform::Linux).unwrap().key, "F11");
        assert_eq!(here(), if cfg!(target_vendor = "apple") { Platform::Mac } else if cfg!(windows) { Platform::Windows } else { Platform::Linux });
    }
    #[test]
    fn a_line_says_its_key() {
        let s = State { full: true, ..State::default() };
        for (c, key) in [(Command::Rotate, "Ctrl+R"), (Command::Meter, "F10"), (Command::FullScreen, "F11"), (Command::OpenFile, "Ctrl+O")] { assert_eq!(line(c, &s), format!("{}\t{key}", label(c, &s))); }
        assert_eq!(line(Command::Network, &s), label(Command::Network, &s));
    }
    #[test]
    fn a_device_fits_where_there_is_room() {
        assert_eq!(fit(|w, h| w <= 1920 && h <= 2000), FITS[0]);
        assert_eq!(fit(|w, h| w <= 600 && h <= 960), FITS[2]);
        assert_eq!(fit(|w, h| w <= 100 && h <= 100), SMALLEST);
    }
    #[test]
    fn the_picture_keeps_its_shape() {
        // as it is: no scaling for a pixel more room
        assert_eq!(picture((100, 100), (100, 100)), IRect::new(0, 0, 100, 100));
        assert_eq!(picture((101, 101), (100, 100)), IRect::new(0, 0, 100, 100));
        // letterboxed and centered
        let r = picture((100, 100), (100, 200));
        assert_eq!(r, IRect::new(25, 0, 75, 100));
        let r = picture((100, 100), (200, 100));
        assert_eq!(r, IRect::new(0, 25, 100, 75));
        // nothing to divide by, and it stays inside
        for room in [(0, 0), (-10, 50), (1, 1)] { for dev in [(0, 0), (720, 1280), (1, 1)] {
            let r = picture(room, dev);
            assert!(r.l >= 0 && r.t >= 0 && r.r <= room.0.max(1) && r.b <= room.1.max(1) && r.w() >= 1 && r.h() >= 1, "{room:?} {dev:?} {r:?}");
        } }
    }
    #[test]
    fn a_click_finds_the_device() {
        let at = IRect::new(10, 20, 110, 220);
        assert_eq!(point(at, (200, 400), 10, 20), (0., 0.));
        assert_eq!(point(at, (200, 400), 60, 120), (100., 200.));
        assert_eq!(point(at, (200, 400), 110, 220), (200., 400.));
        // a picture nobody can see divides by nothing it should not
        let _ = point(IRect::default(), (0, 0), 0, 0);
    }
    #[test]
    fn buttons_share_the_bar() {
        assert_eq!((slot(0, 500, 5), slot(99, 500, 5), slot(100, 500, 5), slot(499, 500, 5)), (0, 0, 1, 4));
        assert_eq!((slot(-5, 500, 5), slot(600, 500, 5), slot(0, 0, 5)), (0, 4, 0));
    }
}
