//! Darwin host with Apple Silicon ARM64 translation.
#[cfg(not(target_arch = "aarch64"))]
compile_error!("The macOS host requires Apple Silicon.");
#[path = "../unix/common.rs"]
mod common;
#[path = "../unix/browser.rs"]
pub mod browser;
pub use common::*;
#[path = "../unix/fs.rs"]
pub mod fs;
#[path = "../unix/sock.rs"]
pub mod sock;
#[path = "../unix/pipe.rs"]
pub mod page;
pub mod code;
pub mod gl;
pub mod one;
pub mod real;
pub mod screen;
mod sound;
mod pages;
#[cfg(test)]
mod mappings;

pub fn translate(len: usize, less: bool, near: usize) -> Result<(), &'static str> { code::provide(len, less, near) }

/// Locate the directory holding `image/system`, preferring `../Resources` inside a `.app` bundle.
pub fn bundle_home(exe_dir: &std::path::Path) -> (std::path::PathBuf, bool) {
    let in_app = exe_dir.file_name().is_some_and(|n| n == "MacOS")
        && exe_dir.parent().and_then(|p| p.file_name()).is_some_and(|n| n == "Contents");
    if in_app {
        let res = exe_dir.join("../Resources");
        if res.join("image/system").exists() {
            return (res, true);
        }
    }
    let home = [exe_dir.to_path_buf(), exe_dir.join("../.."), ".".into()]
        .into_iter()
        .find(|d| d.join("image/system").exists())
        .unwrap_or_else(|| exe_dir.to_path_buf());
    (home, in_app)
}

/// Writable user storage for a signed `.app` bundle (writing inside `.app` breaks its seal).
pub fn default_data() -> Option<String> {
    let home = std::env::var_os("HOME")?;
    let dir = std::path::PathBuf::from(home).join("Library/Application Support/Tinydroid/storage");
    let _ = std::fs::create_dir_all(&dir);
    Some(dir.to_string_lossy().into_owned())
}

pub fn init() {
    if unsafe { libc::sysconf(libc::_SC_PAGESIZE) } != PAGE as libc::c_long {
        eprintln!("The Apple Silicon host needs 16 KiB pages.");
        std::process::exit(1);
    }
    limits();
}
pub fn again(args: &[String]) -> ! {
    use std::os::unix::process::CommandExt;
    let mut next = std::process::Command::new(std::env::current_exe().expect("executable path"));
    next.args(args);
    one::keep().expect("cannot pass the device claim");
    panic!("exec: {}", next.exec())
}

fn resources() -> libc::rusage_info_v2 {
    let mut r = unsafe { std::mem::zeroed::<libc::rusage_info_v2>() };
    unsafe { libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V2, (&raw mut r).cast()); }
    r
}
pub fn written() -> u64 { resources().ri_diskio_byteswritten }
/// Darwin does not break RSS down into Linux PSS; report physical footprint in the private-dirty slot.
pub fn resident() -> (u64, u64) { (resources().ri_resident_size >> 10, 0) }
pub fn usage() -> (u64, u64, u64, u64) { let r = resources(); (r.ri_resident_size >> 10, 0, r.ri_phys_footprint >> 10, 0) }
pub fn shown() -> (u64, u64) { (resources().ri_phys_footprint >> 10, 0) }
pub fn preferred_languages() -> Vec<String> { screen::preferred_languages() }
pub fn parts() -> String { format!("footprint {} KiB ", shown().0) }
pub fn most() -> u64 {
    let mut r = unsafe { std::mem::zeroed::<libc::rusage>() };
    unsafe { libc::getrusage(libc::RUSAGE_SELF, &mut r); }
    r.ru_maxrss as u64 >> 10
}
pub fn kind() -> (String, u64, usize, bool) {
    let mut ram = 0u64;
    let mut n = std::mem::size_of_val(&ram);
    unsafe { libc::sysctlbyname(c"hw.memsize".as_ptr(), (&raw mut ram).cast(), &mut n, std::ptr::null_mut(), 0); }
    ("macOS".into(), ram, std::thread::available_parallelism().map_or(1, usize::from), true)
}

/// Exercise the same interpreter and permission checks that will load Android code, without an image.
pub fn check() -> Result<(), String> {
    use tinydroid_core::a64::{cpu::{Cpu, Stop}, pages::{PAGE, READ, EXEC, WRITE}};
    if !one::look() { return Err("lost device claim".into()); }
    let host = self::PAGE;
    let error = |e: i32| format!("guest mapping failed ({e})");
    let m = pages::reserve(host).map_err(error)?;
    // Store x0 into the adjacent page. The same instruction must fault after revoking write access.
    let text = m.map(0, PAGE, READ | EXEC, &0xf9000020u32.to_le_bytes()).map_err(error)?;
    let data = m.map(text + PAGE as u64, PAGE, READ | WRITE, &[]).map_err(error)?;
    let mut cpu = Cpu::default();
    cpu.memory = Some(m.clone());
    cpu.pc = text;
    cpu.x[0] = 42;
    cpu.x[1] = data;
    let mut b = [0; 8];
    if cpu.interpret(1) != (Stop::Budget, 1) || m.read(data, &mut b).is_err() || u64::from_le_bytes(b) != 42 { return Err("ARM64 store failed".into()); }
    m.protect(data, PAGE, READ).map_err(error)?;
    cpu.pc = text;
    if cpu.interpret(1) != (Stop::Fault(data), 1) { return Err("guest write protection failed".into()); }
    // A store spanning two guest pages must not partially update the first one.
    let edge = data + PAGE as u64 - 4;
    m.protect(data, PAGE, READ | WRITE).map_err(error)?;
    m.map(data + PAGE as u64, PAGE, READ, &[]).map_err(error)?;
    cpu.pc = text;
    cpu.x[1] = edge;
    if cpu.interpret(1) != (Stop::Fault(edge + 4), 1) || m.read(edge, &mut b).is_err() || b != [0; 8] { return Err("cross-page store failed".into()); }
    println!("macOS arm64: host checks and device claim OK, host page {host}, guest page {PAGE}, ARM64 interpreter and write protection OK");
    Ok(())
}

const PAGE: usize = 16 * 1024;
/// Files and sockets report Linux errno values to Android. Darwin assigns different numbers above ERANGE.
fn errno(e: i32) -> i32 {
    match e {
        libc::EAGAIN => 11, libc::EDEADLK => 35, libc::EINPROGRESS => 115, libc::EALREADY => 114,
        libc::ENOTSOCK => 88, libc::EDESTADDRREQ => 89, libc::EMSGSIZE => 90, libc::EPROTOTYPE => 91,
        libc::ENOPROTOOPT => 92, libc::EPROTONOSUPPORT => 93, libc::ESOCKTNOSUPPORT => 94,
        libc::ENOTSUP | libc::EOPNOTSUPP => 95, libc::EPFNOSUPPORT => 96, libc::EAFNOSUPPORT => 97,
        libc::EADDRINUSE => 98, libc::EADDRNOTAVAIL => 99, libc::ENETDOWN => 100, libc::ENETUNREACH => 101,
        libc::ENETRESET => 102, libc::ECONNABORTED => 103, libc::ECONNRESET => 104, libc::ENOBUFS => 105,
        libc::EISCONN => 106, libc::ENOTCONN => 107, libc::ESHUTDOWN => 108, libc::ETOOMANYREFS => 109,
        libc::ETIMEDOUT => 110, libc::ECONNREFUSED => 111, libc::EHOSTDOWN => 112, libc::EHOSTUNREACH => 113,
        libc::ELOOP => 40, libc::ENAMETOOLONG => 36, libc::ENOTEMPTY => 39, libc::EDQUOT => 122,
        libc::ESTALE => 116, libc::ENOLCK => 37, libc::ENOSYS => 38, libc::EOVERFLOW => 75, libc::ECANCELED => 125,
        libc::EILSEQ => 84, libc::EPROTO => 71, libc::ENODATA => 61,
        0..=34 => e, _ => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tinydroid_core::vfs::*;

    #[test]
    fn files() {
        let _alone = crate::ahead::tests::ALONE.lock();
        let t = std::env::temp_dir().join(format!("tinydroid-darwin-{}", std::process::id()));
        std::fs::create_dir(&t).unwrap();
        let mut f = fs::HostFs::new("/", t.to_str().unwrap());
        let path = "/data/local/tmp/pages";
        assert_eq!(f.open(path, 0, 0), Err(ENOENT));
        let h = f.open(path, 2 | O_CREAT | O_EXCL, 0o600).unwrap();
        assert_eq!(f.open(path, 2 | O_CREAT | O_EXCL, 0o600), Err(EEXIST));
        let bytes: Vec<u8> = (0..PAGE * 2).map(|i| (i / 4096) as u8).collect();
        assert_eq!(f.write(h, 0, &bytes), Ok(bytes.len()));
        assert_eq!(f.list("/data/local/tmp").unwrap(), ["pages"]);
        for off in [0, 4096, 8192, 12288, 16384, 16385] {
            let p = f.map(h, off, 4097, false, false).unwrap();
            assert_eq!(unsafe { std::slice::from_raw_parts(p, 4097) }, &bytes[off as usize..off as usize + 4097]);
            f.unmap(p, 4097);
        }
        let p = f.map(h, 12288, 4097, true, true).unwrap();
        unsafe { *p.add(4096) = 91; }
        f.unmap(p, 4097);
        let mut b = [0; 3];
        assert_eq!(f.read(h, 16383, &mut b), Ok(3));
        assert_eq!(b, [3, 91, 4]);
        let a = f.mmap(0, 4097, 3, 2, Some(h), 4096).unwrap();
        let m = f.pages().unwrap();
        assert_eq!(m.check(a, 8192, 3), Ok(()));
        let mut b = [0; 2];
        m.read(a + 4095, &mut b).unwrap();
        assert_eq!(b, [1, 2]);
        m.write(a, &[91]).unwrap();
        assert_eq!(f.read(h, 4096, &mut b), Ok(2));
        assert_eq!(b, [1, 1]);
        assert_eq!(f.mmap(a, 1, 3, 0x100022, None, 0), Err(EEXIST));
        assert_eq!(f.mmap(a, 1, 3, 0x12, Some(h), 1), Err(EINVAL));
        assert_eq!(f.mmap(a, 1, 3, 0x11, Some(h), 0), Err(95));
        assert_ne!(f.mmap(a, 1, 3, 0x22, None, 0).unwrap(), a);
        f.close(h);
        assert_eq!(f.mmap(a, 1, 3, 0x12, Some(h), 0), Err(EBADF));
        m.read(a, &mut b).unwrap();
        assert_eq!(b, [91, 1]);
        let h = f.open(path, 2 | O_TRUNC, 0).unwrap();
        assert_eq!(f.fstat(h).unwrap().size, 0);
        f.close(h);
        assert_eq!(f.mmap(0, 4096, 3, 0x32, None, 0), Err(12));
        assert!(!f.mapped(0, 4096));
        let mut named = Named::new(Box::new(f));
        let h = named.open(path, 2, 0).unwrap();
        named.write(h, 0, &[1, 2, 3, 4, 5]).unwrap();
        assert!(named.part(h, 1, 2, 42));
        let p = named.mmap(0, 8192, 1, 2, Some(h), 0).unwrap();
        let mut b = [0; 3];
        m.read(p, &mut b).unwrap();
        assert_eq!(b, [2, 3, 0]);
        assert_eq!(m.check(p + 4096, 1, 1), Err(p + 4096));
        named.close(h);
        std::fs::remove_dir_all(t).unwrap();
    }

    #[test]
    fn sockets() {
        use std::net::{Ipv4Addr, TcpListener, UdpSocket};
        use std::os::fd::{FromRawFd, OwnedFd};
        let local = Ipv4Addr::LOCALHOST;
        sock::door();
        assert!(sock::belled());
        sock::stir();
        sock::wait(&[], 1_000_000);
        assert!(sock::rang());
        assert!(!sock::rang());
        let listener = TcpListener::bind((local, 0)).unwrap();
        let s = sock::open(false).unwrap();
        let _tcp = unsafe { OwnedFd::from_raw_fd(s) };
        assert_eq!(unsafe { libc::fcntl(s, libc::F_GETFD) }, libc::FD_CLOEXEC);
        assert!(matches!(sock::connect(s, (local.octets(), listener.local_addr().unwrap().port())), Ok(()) | Err(115)));
        let (mut peer, _) = listener.accept().unwrap();
        sock::wait(&[(s, true)], 500_000_000);
        assert_eq!(sock::connected(s), Some(0));
        let mut b = [0u8; 8];
        assert_eq!(sock::recv(s, &mut b, false), Err(11));
        sock::rang();
        peer.write_all(b"test").unwrap();
        sock::rest(500_000_000);
        assert!(sock::rang());
        assert_eq!(sock::recv(s, &mut b, false).unwrap().0, 4);
        assert_eq!(&b[..4], b"test");
        let peer = UdpSocket::bind((local, 0)).unwrap();
        peer.set_read_timeout(Some(std::time::Duration::from_secs(1))).unwrap();
        let d = sock::open(true).unwrap();
        let _udp = unsafe { OwnedFd::from_raw_fd(d) };
        assert_eq!(sock::send_to(d, b"udp", (local.octets(), peer.local_addr().unwrap().port())), Ok(3));
        assert_eq!(peer.recv(&mut b).unwrap(), 3);
        assert_eq!(&b[..3], b"udp");
    }
    #[test]
    fn memory() {
        assert_eq!(unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as usize, PAGE);
        assert!(resident().0 > 0 && shown().0 > 0 && most() > 0);
        let (_, ram, n, arm) = kind();
        assert!(ram > 0 && n > 0 && arm);
    }

    #[test]
    fn bundle_paths() {
        let t = std::env::temp_dir().join(format!("tinydroid-bundle-{}", std::process::id()));
        let macos = t.join("Tinydroid.app/Contents/MacOS");
        let img = t.join("Tinydroid.app/Contents/Resources/image/system");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::create_dir_all(&img).unwrap();
        let (home, bundled) = bundle_home(&macos);
        assert!(bundled);
        assert!(home.join("image/system").exists());
        let (dev_home, dev_bundled) = bundle_home(&t);
        assert!(!dev_bundled);
        let _ = dev_home;
        std::fs::remove_dir_all(t).unwrap();
    }
}
