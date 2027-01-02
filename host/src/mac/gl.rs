//! Who draws OpenGL on a Mac with the graphics card: ANGLE, which turns it into Metal, or the OpenGL of macOS itself. Somebody may choose (`--gl apple`, or the settings); otherwise it is ANGLE,
//! and that of macOS where ANGLE is not there or this graphics card is too old for it.
#[path = "../unix/gl.rs"]
mod angle;
#[path = "apple.rs"]
mod apple;
use tinydroid_core::gl::host::{self, Driver};

pub fn open(big: bool) -> Result<Box<dyn Driver>, String> { either(big || host::apple(), || angle::open(false), || apple::open(big)) }
fn either(second: bool, first: impl FnOnce() -> Result<Box<dyn Driver>, String>, other: impl FnOnce() -> Result<Box<dyn Driver>, String>) -> Result<Box<dyn Driver>, String> {
    if second { return other(); }
    // (only a context says whether it can draw)
    let r = first().and_then(|mut d| match d.create(0) { 0 => Err("ANGLE can't use this graphics card".into()), h => { d.destroy(h); Ok(d) } });
    r.or_else(|a| other().map_err(|b| format!("{a}; {b}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    struct Fake(u64);
    impl Driver for Fake { fn create(&mut self, _: u64) -> u64 { self.0 & 1 } fn destroy(&mut self, _: u64) {} fn current(&mut self, _: u64) -> bool { true } fn address(&mut self, _: &std::ffi::CStr) -> usize { self.0 as usize } fn es(&self) -> bool { true } }
    /// The number says who it is, and an odd one that it can draw.
    #[test]
    fn who_draws() {
        let d = |n: u64| move || if n == 0 { Err("none".to_string()) } else { Ok(Box::new(Fake(n)) as Box<dyn Driver>) };
        let who = |second, a, b| either(second, d(a), d(b)).map(|mut d| d.address(c""));
        assert_eq!(who(false, 1, 3), Ok(1));
        assert_eq!(who(true, 1, 3), Ok(3));
        // not there, or it can't draw
        assert_eq!(who(false, 0, 3), Ok(3));
        assert_eq!(who(false, 2, 3), Ok(3));
        assert!(who(false, 0, 0).is_err() && who(true, 1, 0).is_err());
    }
}
