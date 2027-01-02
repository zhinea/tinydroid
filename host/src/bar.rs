//! The bar below the picture, the same one in every window: Back and Home on the left, three dots on the right for everything else, and nothing in between. They are where a phone has them and look like there,
//! so nobody has to read anything. The pictures on them are drawn here, without a font and without a library.

pub const BACK: i32 = 0;
pub const HOME: i32 = 1;
pub const MORE: i32 = 2;
pub const BUTTONS: i32 = 3;
/// Colours of the bar, of a button below the mouse, and of what is on it: 0xRRGGBB
pub const DARK: u32 = 0x0a0f1c;
pub const LIT: u32 = 0x182443;
pub const LIGHT: u32 = 0xdbe7ff;

/// From where to where a button goes in a bar that is `w` wide and `h` high
pub fn place(i: i32, w: i32, h: i32) -> (i32, i32) {
    let n = (h * 64 / 44).min(w / BUTTONS).max(1);
    let l = if i == MORE { w - n } else { i * n };
    (l, l + n)
}
/// Which one is there? None: -1
pub fn at(x: i32, w: i32, h: i32) -> i32 { (0..BUTTONS).find(|i| { let (l, r) = place(*i, w, h); x >= l && x < r }).unwrap_or(-1) }

type P = (f32, f32);
/// How far it is from `p` to the line from `a` to `b`
fn line(p: P, a: P, b: P) -> f32 {
    let (u, v, x, y) = (b.0 - a.0, b.1 - a.1, p.0 - a.0, p.1 - a.1);
    let k = ((x * u + y * v) / (u * u + v * v)).clamp(0., 1.);
    (x - k * u).hypot(y - k * v)
}
fn around(p: P, v: &[P]) -> f32 { (0..v.len()).map(|i| line(p, v[i], v[(i + 1) % v.len()])).fold(f32::MAX, f32::min) }
fn ring(p: P, r: f32) -> f32 { (p.0.hypot(p.1) - r).abs() }
/// So much of `b` over `a`
fn mix(a: u32, b: u32, k: f32) -> u32 {
    let k = (k.clamp(0., 1.) * 256.) as u32;
    [0, 8, 16].iter().fold(0, |s, n| s | ((a >> n & 255) * (256 - k) + (b >> n & 255) * k) >> 8 << n)
}
/// A button with its ground, `n` wide and `h` high, row by row
pub fn draw(i: i32, n: i32, h: i32, lit: bool) -> Vec<u32> {
    // (everything is measured for a bar of 44, where a picture has 24)
    let k = h as f32 / 44.;
    let mut out = Vec::with_capacity((n * h).max(0) as usize);
    for y in 0..h {
        for x in 0..n {
            let p = ((x as f32 + 0.5 - n as f32 / 2.) / k, (y as f32 + 0.5 - h as f32 / 2.) / k);
            let mut c = DARK;
            if lit { c = mix(c, LIT, 0.5 - (((p.0.abs() - (n as f32 / k / 2. - 22.)).max(0.)).hypot(p.1) - 18.) * k); }
            let d = match i { BACK => around(p, &[(5., -8.), (-6., 0.), (5., 8.)]), HOME => ring(p, 7.5), _ => [-6.5, 0., 6.5].iter().map(|y| p.0.hypot(p.1 - y)).fold(f32::MAX, f32::min) - 1.05 };
            out.push(mix(c, LIGHT, 0.5 - (d - 0.95) * k));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn buttons_are_where_they_are_drawn() {
        for (w, h) in [(405, 44), (810, 88), (1920, 44), (100, 44), (3, 44)] {
            for i in 0..BUTTONS { let (l, r) = place(i, w, h); assert!(l >= 0 && r <= w && l < r); assert_eq!((at(l, w, h), at(r - 1, w, h)), (i, i)); }
            assert_eq!((at(-1, w, h), at(w, w, h)), (-1, -1));
        }
        assert_eq!(at(200, 405, 44), -1);
        // on a screen with twice the dots they are twice as wide
        assert_eq!((place(HOME, 405, 44), place(HOME, 810, 88), place(MORE, 405, 44)), ((64, 128), (128, 256), (341, 405)));
    }
    #[test]
    fn something_is_on_them() {
        for i in 0..BUTTONS {
            let (v, l) = (draw(i, 64, 44, false), draw(i, 64, 44, true));
            assert_eq!((v.len(), v[0], l[0]), (64 * 44, DARK, DARK));
            assert!(v.iter().filter(|c| **c != DARK).count() > 30);
            assert!(l.iter().filter(|c| **c == LIT).count() > 1000);
            assert_ne!(v, draw((i + 1) % BUTTONS, 64, 44, false));
        }
    }
}
