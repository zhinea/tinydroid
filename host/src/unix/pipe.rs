//! Host storage and workers for the pipes of app programs.
/// This program ends when we do. (Here it finds out by itself)
pub fn ours(_: &std::process::Child) {}
/// `f(x)` on a thread of its own that is not known to anybody else
pub fn lone<T: Send + 'static>(f: fn(T), x: T) -> bool { std::thread::Builder::new().stack_size(128 << 10).spawn(move || f(x)).is_ok() }
/// `n` bytes, zeros, that are not in the program's heap; null: there are none
pub fn own(n: usize) -> *mut u8 { let p = unsafe { libc::mmap(std::ptr::null_mut(), n, 3, libc::MAP_PRIVATE | libc::MAP_ANONYMOUS, -1, 0) }; if p == libc::MAP_FAILED { std::ptr::null_mut() } else { p as *mut u8 } }
pub fn give(p: *mut u8, n: usize) { unsafe { libc::munmap(p as *mut _, n); } }
