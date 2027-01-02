//! What the menu of the window offers, with its words and its keys, and the sizes a device may have. What one wants to change is in the quick settings, as in every other window.
use tinydroid_core::tr;

/// What somebody can ask the window to do, from its menu. `P` in a key is Command and `C` is Control.
pub struct Item { pub group: &'static str, pub id: &'static str, pub label: &'static str, pub key: &'static str, pub mods: &'static str }
/// The groups of the menu, the first one below the name of the program, and what is in them; `full`: the window fills the screen
pub fn menu(full: bool) -> ([(&'static str, &'static str); 4], Vec<Item>) {
    let i = |group, id, label, key, mods| Item { group, id, label, key, mods };
    ([("app", "Tinydroid"), ("file", tr!("File")), ("edit", tr!("Edit")), ("device", tr!("Device"))], vec![
        i("app", "hide", tr!("Hide Tinydroid"), "h", "P"),
        i("app", "quit", tr!("Quit Tinydroid"), "q", "P"),
        i("file", "open", tr!("Open APK"), "o", "P"),
        i("edit", "paste", tr!("Paste"), "v", "P"),
        i("device", "back", tr!("Back"), "[", "P"),
        i("device", "home", tr!("Home"), "1", "P"),
        i("device", "quick", tr!("Quick settings"), ",", "P"),
        i("device", "turn", tr!("Rotate screen"), "r", "P"),
        i("device", "full", if full { tr!("Exit full screen") } else { tr!("Full screen") }, "f", "PC"),
        i("device", "meter", tr!("Show FPS"), "F10", ""),
    ])
}

/// The sizes a device may have when nobody chose one, the largest first, with dots per inch.
pub const FITS: [(i32, i32, i32); 5] = [(720, 1280, 320), (600, 1066, 266), (540, 960, 240), (480, 854, 213), (432, 768, 192)];
/// When nothing of them fits
pub const SMALLEST: (i32, i32, i32) = (360, 640, 160);
/// The largest usual device that fits, or the smallest.
pub fn fit(fits: impl Fn(i32, i32) -> bool) -> (i32, i32, i32) { FITS.into_iter().find(|s| fits(s.0, s.1)).unwrap_or(SMALLEST) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn everything_has_a_group_and_a_key_of_its_own() {
        let (g, l) = menu(false);
        for (n, i) in l.iter().enumerate() {
            assert!(g.iter().any(|g| g.0 == i.group) && !i.label.is_empty());
            assert!(l[..n].iter().all(|o| o.id != i.id && (o.key, o.mods) != (i.key, i.mods)), "{}", i.id);
        }
        let full = |on| menu(on).1.into_iter().find(|i| i.id == "full").unwrap().label;
        assert_ne!(full(true), full(false));
    }
    #[test]
    fn a_device_fits_where_there_is_room() {
        assert_eq!(fit(|w, h| w <= 1920 && h <= 2000), FITS[0]);
        assert_eq!(fit(|w, h| w <= 600 && h <= 960), FITS[2]);
        assert_eq!(fit(|w, h| w <= 100 && h <= 100), SMALLEST);
    }
}
