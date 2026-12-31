//! AppKit reads each rectangle before acknowledging it on the control socket.
use std::{fs::OpenOptions, os::unix::{fs::{MetadataExt, OpenOptionsExt}, io::AsRawFd}};
use tinydroid_core::gfx::geom::IRect;
pub struct Frame { ptr: *mut u8, len: usize }
impl Frame {
    pub fn open() -> Option<Self> {
        let file = OpenOptions::new().read(true).write(true).custom_flags(libc::O_NOFOLLOW).open(std::env::var_os("TINYDROID_FRAME")?).ok()?;
        let meta = file.metadata().ok()?;
        if !meta.is_file() || meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 || meta.len() != 16 << 20 { return None; }
        let len = meta.len() as usize;
        let ptr = unsafe { libc::mmap(std::ptr::null_mut(), len, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, file.as_raw_fd(), 0) };
        if ptr == libc::MAP_FAILED { return None; }
        eprintln!("AppKit: shared framebuffer ready");
        Some(Self { ptr: ptr.cast(), len })
    }
    pub fn write(&mut self, (w,h): (i32,i32), part: &IRect, px: &[u8], stride: usize) -> bool {
        if w <= 0 || h <= 0 || w as u64 * h as u64 > (self.len / 4) as u64 || part.l < 0 || part.t < 0 || part.r > w || part.b > h || part.w() <= 0 || part.h() <= 0 || stride != part.w() as usize * 4 || px.len() != stride * part.h() as usize { return false; }
        for (y, line) in px.chunks_exact(stride).enumerate() {
            let offset = ((part.t as usize + y) * w as usize + part.l as usize) * 4;
            let row = unsafe { std::slice::from_raw_parts_mut(self.ptr.add(offset), stride) };
            row.copy_from_slice(line);
            for p in row.chunks_exact_mut(4) { p[3] = 255; }
        }
        true
    }
}
impl Drop for Frame { fn drop(&mut self) { unsafe { libc::munmap(self.ptr.cast(), self.len); } } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rectangle_stays_inside_the_mapping() {
        let ptr = unsafe { libc::mmap(std::ptr::null_mut(), 4096, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_PRIVATE | libc::MAP_ANON, -1, 0) };
        assert_ne!(ptr, libc::MAP_FAILED);
        let mut frame = Frame { ptr: ptr.cast(), len: 4096 };
        let rect = IRect::new(1, 1, 2, 3);
        assert!(frame.write((3,3), &rect, &[1,2,3,0,4,5,6,0], 4));
        let data = unsafe { std::slice::from_raw_parts(frame.ptr, 36) };
        assert_eq!(&data[16..20], &[1,2,3,255]);
        assert_eq!(&data[28..36], &[4,5,6,255,0,0,0,0]);
        assert!(!frame.write((3,2), &rect, &[0;8], 4));
        assert!(!frame.write((3,3), &rect, &[0;4], 4));
        assert!(!frame.write((100,100), &rect, &[0;8], 4));
    }
}
