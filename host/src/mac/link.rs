//! Who takes addresses with a name of their own (unix/link.rs). macOS gives them only to programs that are installed as an app, and this one is not. Whoever has such an
//! address can still bring it, with --link.
use std::io::{Read, Write};
use std::os::unix::net::*;
use std::sync::Mutex;
pub fn claim(_names: &[String], _start: &[String]) -> Vec<String> { vec![] }
pub fn release(_names: &[String]) { if let Some((_, p)) = DOOR.lock().unwrap().take() { let _ = std::fs::remove_file(p); } }
/// Where the next one knocks. (Its name may have 103 letters; where the folder has a longer one, nobody can)
static DOOR: Mutex<Option<(UnixListener, String)>> = Mutex::new(None);
fn place(data: &str) -> String { format!("{data}/data/system/schemes.s") }
pub fn listen(data: &str) {
    let mut d = DOOR.lock().unwrap();
    if d.is_some() { return; }
    let _ = std::fs::remove_file(place(data));
    // nobody but this user may knock
    let old = unsafe { libc::umask(0o177) };
    let l = UnixListener::bind(place(data));
    unsafe { libc::umask(old); }
    if let Ok(l) = l { let _ = l.set_nonblocking(true); *d = Some((l, place(data))); }
}
/// Has somebody brought an address?
pub fn come() -> Option<String> {
    let d = DOOR.lock().unwrap();
    let (mut s, _) = d.as_ref()?.0.accept().ok()?;
    let _ = (s.set_nonblocking(false), s.set_read_timeout(Some(std::time::Duration::from_millis(300))));
    let mut b = vec![];
    let _ = (&mut s).take(9000).read_to_end(&mut b);
    let _ = s.write_all(b"ok");
    String::from_utf8(b).ok()
}
/// Bring one to the Tinydroid that has this folder. False: there is none.
pub fn send(data: &str, u: &str) -> bool {
    let Ok(mut s) = UnixStream::connect(place(data)) else { return false };
    let _ = s.set_read_timeout(Some(std::time::Duration::from_secs(10)));
    let mut b = [0u8; 2];
    s.write_all(u.as_bytes()).and_then(|_| s.shutdown(std::net::Shutdown::Write)).and_then(|_| s.read_exact(&mut b)).is_ok()
}
