//! The picture that the device and the window process both see: memory that lies in one file, which both have open.
//! The device writes the changed strips into it; the window reads from it and puts the pixels on the screen.
use tinydroid_core::gfx::geom::IRect;
use tinydroid_core::gfx::paint::from565;

/// The most that the shared picture may hold: 4 million pixels, in four bytes each
pub const LEN: usize = 16 << 20;

pub struct Frame { ptr: *mut u8, len: usize, fd: i32 }
impl Frame {
    /// Map a file that both of them have open. Its name is gone already.
    pub fn from_fd(fd: i32) -> Option<Self> {
        let mut st: libc::stat = unsafe { std::mem::zeroed() };
        if unsafe { libc::fstat(fd, &mut st) } != 0 || st.st_size != LEN as libc::off_t || st.st_uid != unsafe { libc::geteuid() } || st.st_mode & 0o077 != 0 || st.st_mode & libc::S_IFMT != libc::S_IFREG { return None; }
        let ptr = unsafe { libc::mmap(std::ptr::null_mut(), LEN, libc::PROT_READ | libc::PROT_WRITE, libc::MAP_SHARED, fd, 0) };
        if ptr == libc::MAP_FAILED { return None; }
        Some(Frame { ptr: ptr.cast(), len: LEN, fd })
    }
    pub fn fd(&self) -> i32 { self.fd }
    /// Write part of a picture of `(w, h)`: four bytes for each pixel, red, green, blue and alpha, or two bytes with 16 bits of colour.
    pub fn write(&mut self, (w, h): (i32, i32), part: &IRect, px: &[u8], stride: usize) -> bool {
        let n = part.w() as usize;
        let wide = stride >= n * 4;
        if w <= 0 || h <= 0 || w as u64 * h as u64 > (self.len / 4) as u64 || part.l < 0 || part.t < 0 || part.r > w || part.b > h || n == 0 || part.h() <= 0 || !(wide || stride >= n * 2) || px.len() != stride * part.h() as usize { return false; }
        for (y, line) in px.chunks_exact(stride).take(part.h() as usize).enumerate() {
            let offset = ((part.t as usize + y) * w as usize + part.l as usize) * 4;
            let to = unsafe { std::slice::from_raw_parts_mut(self.ptr.add(offset) as *mut u32, n) };
            if wide {
                for (d, s) in to.iter_mut().zip(line.chunks_exact(4)) { *d = u32::from_le_bytes([s[0], s[1], s[2], s[3]]) | 0xff00_0000; }
            } else {
                for (d, s) in to.iter_mut().zip(line.chunks_exact(2)) { *d = from565(s[0] as u32 | (s[1] as u32) << 8); }
            }
        }
        true
    }
    /// What lies above the picture, so many pixels wide and high: it goes to the end of the memory. False: there is no room for it behind a picture of `dev`.
    pub fn beside(&mut self, dev: (i32, i32), w: i32, h: i32, px: &[u32]) -> bool {
        let n = w.max(0) as usize * h.max(0) as usize;
        if n == 0 || px.len() != n || w > 65535 || h > 65535 || (dev.0.max(0) as usize * dev.1.max(0) as usize + n) * 4 > self.len { return false; }
        unsafe { std::ptr::copy_nonoverlapping(px.as_ptr(), self.ptr.add(self.len - n * 4) as *mut u32, n); }
        true
    }
}
impl Drop for Frame {
    fn drop(&mut self) { unsafe { libc::munmap(self.ptr.cast(), self.len); libc::close(self.fd); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::io::IntoRawFd;
    #[test]
    fn rectangle_stays_inside_the_mapping() {
        let p = std::env::temp_dir().join(format!("tinydroid-frame-{}", std::process::id()));
        let f = std::fs::OpenOptions::new().read(true).write(true).create_new(true).mode(0o600).open(&p).unwrap();
        f.set_len(LEN as u64).unwrap();
        let _ = std::fs::remove_file(&p);
        let mut frame = Frame::from_fd(f.into_raw_fd()).unwrap();
        let rect = IRect::new(1, 1, 2, 3);
        assert!(frame.write((3, 3), &rect, &[1, 2, 3, 0, 4, 5, 6, 0], 4));
        let data = unsafe { std::slice::from_raw_parts(frame.ptr, 36) };
        assert_eq!(&data[16..20], &[1, 2, 3, 255]);
        assert_eq!(&data[28..36], &[4, 5, 6, 255, 0, 0, 0, 0]);
        assert!(!frame.write((3, 2), &rect, &[0; 8], 4));
        assert!(!frame.write((3, 3), &rect, &[0; 4], 4));
        assert!(!frame.write((2049, 2048), &rect, &[0; 8], 4));
        // 16 bits for each pixel, with a pad at the end of the line
        assert!(frame.write((2, 1), &IRect::new(0, 0, 2, 1), &[0x00, 0xf8, 0x00, 0x00], 4));
        let red = unsafe { (frame.ptr as *const u32).read() };
        assert_eq!(red, from565(0xf800));
        assert!(frame.fd() >= 0);
        // what lies above it is at the end, and never in the picture
        assert!(frame.beside((2, 2), 2, 1, &[7, 8]));
        assert_eq!(unsafe { std::slice::from_raw_parts((frame.ptr as *const u32).add(LEN / 4 - 2), 2) }, [7, 8]);
        assert!(!frame.beside((2048, 2048), 2, 1, &[7, 8]) && !frame.beside((2, 2), 2, 2, &[7, 8]) && !frame.beside((2, 2), 0, 0, &[]));
    }
}
