//! Executable memory for translated ARM64 code on Apple Silicon using MAP_JIT.
use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use tinydroid_core::a64::jit;

extern "C" {
    fn pthread_jit_write_protect_np(enabled: libc::c_int);
    fn sys_icache_invalidate(start: *mut c_void, len: usize);
}

static BASE: AtomicUsize = AtomicUsize::new(0);
static LEN: AtomicUsize = AtomicUsize::new(0);

fn write_mode(writable: bool) {
    // Flip thread-local W^X permission between writing JIT bytes and executing them.
    unsafe { pthread_jit_write_protect_np(if writable { 0 } else { 1 }); }
}

fn sync_icache(addr: usize, len: usize) {
    if len != 0 {
        unsafe { sys_icache_invalidate(addr as *mut c_void, len); }
    }
}

fn drop_pages(offset: usize, len: usize, all: bool) {
    if !all || len == 0 { return; }
    let base = BASE.load(Relaxed);
    let total = LEN.load(Relaxed);
    if base == 0 || total == 0 { return; }
    let page = 16 * 1024;
    // Only advise whole host pages strictly inside [offset, offset + len) so live stubs below offset are never zeroed.
    let start = offset.next_multiple_of(page);
    let end = offset.saturating_add(len).min(total) & !(page - 1);
    if end <= start { return; }
    unsafe { libc::madvise((base + start) as *mut c_void, end - start, libc::MADV_FREE); }
}

/// Reserve a MAP_JIT region for translated ARM64 code. Fails cleanly when signing denies JIT.
pub fn provide(len: usize, less: bool, _near: usize) -> Result<(), &'static str> {
    let page = 16 * 1024;
    let len = len.next_multiple_of(page);
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
            libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_JIT,
            -1,
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        return Err("macOS refused MAP_JIT memory for translated code");
    }
    let rx = ptr as usize;
    BASE.store(rx, Relaxed);
    LEN.store(len, Relaxed);
    jit::provide(jit::Space { rx, len, write: write_mode, sync: sync_icache, drop: drop_pages }, less);
    if !jit::on() {
        BASE.store(0, Relaxed);
        LEN.store(0, Relaxed);
        unsafe { libc::munmap(ptr, len); }
        return Err("translated code buffer was rejected");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn map_jit_executes_and_flips_write_protect() {
        let page = 16 * 1024;
        let ptr = unsafe {
            libc::mmap(
                std::ptr::null_mut(),
                page,
                libc::PROT_READ | libc::PROT_WRITE | libc::PROT_EXEC,
                libc::MAP_PRIVATE | libc::MAP_ANON | libc::MAP_JIT,
                -1,
                0,
            )
        };
        assert_ne!(ptr, libc::MAP_FAILED, "MAP_JIT allocation failed");
        write_mode(true);
        unsafe {
            // add x0, x0, #7; ret
            *(ptr as *mut u32) = 0x9100_1c00;
            *((ptr as *mut u32).add(1)) = 0xd65f_03c0;
        }
        write_mode(false);
        sync_icache(ptr as usize, 8);
        let f: extern "C" fn(u64) -> u64 = unsafe { std::mem::transmute(ptr) };
        assert_eq!(f(35), 42);
        unsafe { libc::munmap(ptr, page); }
    }
}
