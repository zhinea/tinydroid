//! Keep the Darwin mapping intact while guest mappings come and go inside it.
use std::rc::Rc;
use tinydroid_core::a64::pages::Pages;

pub fn reserve(len: usize) -> Result<Rc<Pages>, i32> {
    unsafe fn release(p: *mut u8, n: usize) { libc::munmap(p.cast(), n); }
    let host = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    if host <= 0 || len == 0 || len % host as usize != 0 { return Err(tinydroid_core::vfs::EINVAL); }
    let p = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) };
    if p == libc::MAP_FAILED { return Err(12); }
    // Anonymous mappings start zeroed. Only the last owner releases the whole reservation.
    unsafe fn reset(a: *mut u8, n: usize) -> bool {
        libc::mmap(a.cast(), n, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_FIXED, -1, 0) == a.cast()
    }
    let mut pages = unsafe { Pages::new(p.cast(), len, release).inspect_err(|_| release(p.cast(), len))? };
    unsafe { Rc::get_mut(&mut pages).unwrap().reclaimer(host as usize, reset); }
    Ok(pages)
}
