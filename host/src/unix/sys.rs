//! The few calls of Linux that macOS has under other names, or not at all (mac/sys.rs).
use tinydroid_core::vfs::EINVAL;
use std::ffi::CString;

/// Files are mapped from a multiple of this on.
pub const GRAIN: u64 = 4096;
/// The number of an error as Linux has it
pub fn linux(e: i32) -> i32 { e }
/// `to` is another handle on what `f` is a handle on, from now on.
pub fn instead(f: i32, to: i32) { unsafe { libc::dup3(f, to, libc::O_CLOEXEC); } }
/// Both ends end with this process.
pub fn pipe(f: &mut [i32; 2]) -> bool { unsafe { libc::pipe2(f.as_mut_ptr(), libc::O_CLOEXEC) == 0 } }
/// Wait until what was written is on the disk.
pub fn flush(f: i32) { unsafe { libc::fdatasync(f); } }
/// The disk is told to begin; nobody waits for it.
pub fn begin(f: i32) { unsafe { libc::sync_file_range(f, 0, 0, 2); } }
fn last() -> i32 { std::io::Error::last_os_error().raw_os_error().unwrap_or(5) }
/// What is in a directory. The C library would let the kernel write into its heap, which may be locked (see cold.rs).
pub fn names(p: &str) -> Result<Vec<String>, i32> {
    let fd = unsafe { libc::open(CString::new(p).map_err(|_| EINVAL)?.as_ptr(), libc::O_RDONLY | libc::O_DIRECTORY | libc::O_CLOEXEC) };
    if fd < 0 { return Err(last()); }
    let mut v = vec![];
    let mut b = [0u64; 512];
    loop {
        let n = unsafe { libc::syscall(libc::SYS_getdents64, fd, b.as_mut_ptr(), 4096) };
        if n <= 0 { break; }
        let d = unsafe { std::slice::from_raw_parts(b.as_ptr() as *const u8, n as usize) };
        let mut i = 0;
        while i + 19 < d.len() {
            let l = u16::from_le_bytes([d[i + 16], d[i + 17]]) as usize;
            let name = d[i + 19..i + l].split(|c| *c == 0).next().unwrap_or(&[]);
            if name != b"." && name != b".." { v.push(String::from_utf8_lossy(name).into_owned()); }
            i += l;
        }
    }
    unsafe { libc::close(fd); }
    Ok(v)
}
/// Memory of this process and its children that nobody else uses, in KiB
pub fn kb(pid: u32) -> u64 {
    let mut all: Vec<(u32, u32)> = vec![];
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(p) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        if let Some(q) = std::fs::read_to_string(format!("/proc/{p}/stat")).ok().and_then(|x| x.rsplit(") ").next()?.split(' ').nth(1)?.parse().ok()) { all.push((p, q)); }
    }
    let mut mine = vec![pid];
    let mut i = 0;
    while i < mine.len() { let p = mine[i]; mine.extend(all.iter().filter(|x| x.1 == p).map(|x| x.0)); i += 1; }
    mine.iter().filter_map(|p| {
        // what is in memory for this process alone; where that file is closed to us, what does not come from files or is shared by name
        if let Ok(m) = std::fs::read_to_string(format!("/proc/{p}/smaps_rollup")) { let n: u64 = m.lines().filter(|l| l.starts_with("Private_")).filter_map(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok()).sum(); if !m.is_empty() { return Some(n); } }
        let m = std::fs::read_to_string(format!("/proc/{p}/statm")).ok()?;
        let mut v = m.split(' ').skip(1).map(|x| x.parse::<u64>().unwrap_or(0));
        let (r, s) = (v.next()?, v.next()?);
        Some((r - s.min(r)) * 4)
    }).sum()
}
