//! OpenGL ES of this computer: macOS has none. The core draws everything itself.
use tinydroid_core::gl::host::Driver;
pub fn open(_big: bool) -> Result<Box<dyn Driver>, String> { Err("macOS has no OpenGL ES".into()) }
