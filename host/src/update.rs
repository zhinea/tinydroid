//! The newest release in place of this one: its package is fetched beside the running program, and put into its folder when that has ended. Both are done by processes of their own,
//! so the device needs no thread and no code for the network here. curl and tar do the work: Windows has had both since 1803.
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tinydroid_core::crypto::{Hash, SHA256};

const RELEASES: &str = "https://github.com/zhinea/tinydroid/releases";
/// Beside the program: what is fetched, and what was there before
const DIR: &str = "update";

fn releases() -> String {
    // (a test serves releases of its own)
    if cfg!(feature = "trace") { if let Ok(u) = std::env::var("TINYDROID_RELEASES") { return u; } }
    RELEASES.into()
}
fn home() -> Option<PathBuf> { std::env::current_exe().ok()?.parent().map(Path::to_path_buf) }
/// The name of the package of a version for this system
fn package(tag: &str) -> String { if cfg!(windows) { format!("tinydroid-{tag}.zip") } else { format!("tinydroid-{tag}-linux-x86_64.tar.xz") } }
/// Can this folder take a new version? Only one that was unpacked from a package, and only by somebody who may write there.
pub fn possible(sys: &str) -> bool {
    let Some(h) = home() else { return false };
    let ours = crate::own::packaged() || cfg!(feature = "trace") && std::env::var_os("TINYDROID_RELEASES").is_some();
    ours && cfg!(target_arch = "x86_64") && std::path::absolute(sys).is_ok_and(|s| s == h.join("image")) && writable(&h)
}
/// May new files be made there? The system is asked: nothing is written to find out.
#[cfg(unix)]
fn writable(d: &Path) -> bool { std::ffi::CString::new(std::os::unix::ffi::OsStrExt::as_bytes(d.as_os_str())).is_ok_and(|p| unsafe { libc::access(p.as_ptr(), libc::W_OK | libc::X_OK) == 0 }) }
#[cfg(windows)]
fn writable(d: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    // FILE_ADD_FILE | FILE_ADD_SUBDIRECTORY, and FILE_FLAG_BACKUP_SEMANTICS to open a folder
    std::fs::OpenOptions::new().access_mode(0x2 | 0x4).custom_flags(0x0200_0000).open(d).is_ok()
}
fn run(program: &str, args: &[&str]) -> Result<String, String> {
    // those of Windows itself, not others of the same name that somebody has installed
    let p = if cfg!(windows) { format!("{}\\System32\\{program}.exe", std::env::var("SystemRoot").unwrap_or("C:\\Windows".into())) } else { program.into() };
    let mut c = Command::new(p);
    c.args(args).stdin(Stdio::null());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut c, 0x0800_0000); // CREATE_NO_WINDOW
    let o = c.output().map_err(|e| format!("{program}: {e}"))?;
    if o.status.success() { Ok(String::from_utf8_lossy(&o.stdout).into_owned()) } else { Err(format!("{program}: {}", String::from_utf8_lossy(&o.stderr).trim())) }
}
fn fetch(url: &str, to: &Path) -> Result<(), String> { run("curl", &["-fsSL", "--connect-timeout", "20", "--max-time", "1800", "-o", &to.to_string_lossy(), url]).map(|_| ()) }
/// "v1.2.3" from the address that "latest" leads to
fn tag(address: &str) -> Option<&str> {
    let t = address.trim().rsplit_once("/tag/")?.1;
    (t.starts_with('v') && t.len() > 1 && t[1..].bytes().all(|b| b.is_ascii_digit() || b == b'.')).then_some(t)
}
fn newer(a: &str, b: &str) -> bool {
    let n = |v: &str| v.trim_start_matches('v').split('.').map(|x| x.parse().unwrap_or(0)).collect::<Vec<u64>>();
    n(a) > n(b)
}
/// Is the file what the list of checksums of the release says?
fn sound(file: &Path, sums: &str, name: &str) -> Result<bool, String> {
    let Some(want) = sums.lines().find_map(|l| { let (h, n) = l.split_once("  ")?; (n.trim() == name).then_some(h) }) else { return Ok(false) };
    let mut f = std::fs::File::open(file).map_err(|e| e.to_string())?;
    let (mut h, mut b) = (Hash::new(SHA256), vec![0; 1 << 16]);
    loop { let n = std::io::Read::read(&mut f, &mut b).map_err(|e| e.to_string())?; if n == 0 { break; } h.update(&b[..n]); }
    Ok(h.finish().iter().map(|x| format!("{x:02x}")).collect::<String>() == want)
}
/// Fetches a newer release into `update/new`. Ok(None): there is none.
fn get(dir: &Path) -> Result<Option<String>, String> {
    let base = releases();
    let at = run("curl", &["-fsSL", "--connect-timeout", "20", "--max-time", "60", "-I", "-o", if cfg!(windows) { "NUL" } else { "/dev/null" }, "-w", "%{url_effective}", &format!("{base}/latest")])?;
    let tag = tag(&at).ok_or("no release")?;
    if !newer(tag, env!("CARGO_PKG_VERSION")) { return Ok(None); }
    let name = package(tag);
    let (file, sums, x, new) = (dir.join(&name), dir.join("SHA256SUMS"), dir.join("unpacked"), dir.join("new"));
    for d in [&x, &new] { let _ = std::fs::remove_dir_all(d); }
    fetch(&format!("{base}/download/{tag}/{name}"), &file)?;
    fetch(&format!("{base}/download/{tag}/SHA256SUMS"), &sums)?;
    if !sound(&file, &std::fs::read_to_string(&sums).map_err(|e| e.to_string())?, &name)? { let _ = std::fs::remove_file(&file); return Err("checksum".into()); }
    std::fs::create_dir_all(&x).map_err(|e| e.to_string())?;
    run("tar", &["-xf", &file.to_string_lossy(), "-C", &x.to_string_lossy()])?;
    let top = x.join(if cfg!(windows) { "tinydroid-windows" } else { "tinydroid-linux-x86_64" });
    if !top.join("image/system").is_dir() || program(&top).is_none() { return Err("not a package of Tinydroid".into()); }
    std::fs::rename(&top, &new).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&x);
    for f in [&file, &sums] { let _ = std::fs::remove_file(f); }
    Ok(Some(tag.into()))
}
/// The program in a package: on Windows it has the version in its name
fn program(d: &Path) -> Option<std::ffi::OsString> {
    std::fs::read_dir(d).ok()?.flatten().map(|e| e.file_name()).find(|n| { let n = n.to_string_lossy(); if cfg!(windows) { n.starts_with("tinydroid") && n.ends_with(".exe") } else { n == "tinydroid" } })
}
/// Everything that the new package has takes the place of what is there, except `storage`, which is the user's. All of it or nothing.
fn swap(home: &Path, was: &std::ffi::OsStr) -> Result<(), String> {
    let (new, old) = (home.join(DIR).join("new"), home.join(DIR).join("old"));
    std::fs::create_dir_all(&old).map_err(|e| e.to_string())?;
    // the program keeps the name it has, so that shortcuts and pins still find it
    if let Some(p) = program(&new).filter(|p| p != was) { std::fs::rename(new.join(&p), new.join(was)).map_err(|e| format!("{}: {e}", p.to_string_lossy()))?; }
    let names: Vec<_> = std::fs::read_dir(&new).map_err(|e| e.to_string())?.flatten().map(|e| e.file_name()).filter(|n| n != "storage").collect();
    let mut done: Vec<(PathBuf, PathBuf)> = vec![];
    let mut step = |from: PathBuf, to: PathBuf| std::fs::rename(&from, &to).map(|()| done.push((from.clone(), to))).map_err(|e| format!("{}: {e}", from.display()));
    let r = names.iter().try_for_each(|n| {
        if home.join(n).symlink_metadata().is_ok() { step(home.join(n), old.join(n))?; }
        if new.join(n).symlink_metadata().is_ok() { step(new.join(n), home.join(n))?; }
        Ok(())
    });
    if r.is_err() { for (from, to) in done.iter().rev() { let _ = std::fs::rename(to, from); } }
    r
}
/// `--update get`: fetch, and leave word for the home screen. `--update apply <options>`: the device has ended; put the new version in its place and start it.
pub fn step(a: &[String]) -> i32 {
    let Some(home) = home() else { return 1 };
    let dir = home.join(DIR);
    match a.first().map(String::as_str) {
        Some("get") => {
            let _ = std::fs::create_dir_all(&dir);
            // one at a time. (One that was cut off long ago does not count)
            let busy = dir.join("busy");
            if busy.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(2000))) { let _ = std::fs::remove_file(&busy); }
            if std::fs::OpenOptions::new().write(true).create_new(true).open(&busy).is_err() { return 0; }
            let word = match get(&dir) { Ok(Some(t)) => format!("new {t}"), Ok(None) => "same".into(), Err(e) => { eprintln!("update: {e}"); format!("failed {e}") } };
            let r = std::fs::write(dir.join("said"), word);
            let _ = std::fs::remove_file(busy);
            r.is_err() as i32
        }
        Some("apply") => {
            let Some(was) = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_os_string())) else { return 1 };
            // the device that has started this is still on its way out, and Windows keeps its files until then
            let t = Instant::now();
            let r = loop { match swap(&home, &was) { Err(_) if t.elapsed() < Duration::from_secs(30) => std::thread::sleep(Duration::from_millis(200)), r => break r } };
            if let Err(e) = &r { eprintln!("update: {e}"); let _ = std::fs::write(dir.join("said"), format!("failed {e}")); }
            if let Err(e) = Command::new(home.join(&was)).args(&a[1..]).spawn() { eprintln!("update: {e}"); return 1; }
            r.is_err() as i32
        }
        _ => 2,
    }
}
fn own(args: &[String]) -> std::io::Result<()> {
    let mut c = Command::new(std::env::current_exe()?);
    c.arg("--update").args(args);
    c.spawn().map(|_| ())
}
/// Begins to fetch. What comes of it is found with `said`.
pub fn begin() -> bool { own(&["get".into()]).is_ok() }
/// What there is to tell, once
pub fn said() -> Option<String> {
    let f = home()?.join(DIR).join("said");
    let s = std::fs::read_to_string(&f).ok()?;
    std::fs::remove_file(f).ok()?;
    Some(s)
}
/// Puts it in its place as soon as this process has ended, and starts with the same options
pub fn apply() -> bool {
    let mut v = vec!["apply".to_string()];
    let mut a = std::env::args().skip(1);
    // without what was for this process alone
    while let Some(x) = a.next() { if ["--open", "--script", "--age", "--from", "--fds", "--adb-fds", "--died", "--rose"].contains(&x.as_str()) { a.next(); } else if x == "--link" { break; } else { v.push(x); } }
    own(&v).is_ok()
}
/// What was there before goes with the next start: Windows does not delete a program that runs
pub fn tidy() { if let Some(d) = home().map(|h| h.join(DIR)) { if d.join("old").is_dir() { let _ = std::fs::remove_dir_all(d.join("old")); let _ = std::fs::remove_dir_all(d.join("new")); } } }

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("tinydroid-update-{n}-{}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d }
    fn put(p: PathBuf, s: &str) { std::fs::create_dir_all(p.parent().unwrap()).unwrap(); std::fs::write(p, s).unwrap(); }
    fn is(p: PathBuf) -> String { std::fs::read_to_string(p).unwrap_or_default() }
    #[test]
    fn versions() {
        assert_eq!(tag("https://github.com/zhinea/tinydroid/releases/tag/v0.12.0"), Some("v0.12.0"));
        for s in ["https://github.com/zhinea/tinydroid/releases", "x/tag/v1/../..", "x/tag/latest", "x/tag/v"] { assert_eq!(tag(s), None, "{s}"); }
        assert!(newer("v0.11.10", "0.11.9") && newer("v1.0", "0.99.9") && !newer("v0.11.5", "0.11.5") && !newer("v0.11.4", "0.11.5"));
    }
    #[test]
    fn checksum() {
        let d = tmp("sum");
        put(d.join("p"), "abc");
        let sums = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  p\n";
        assert_eq!(sound(&d.join("p"), sums, "p"), Ok(true));
        assert_eq!(sound(&d.join("p"), sums, "other"), Ok(false));
        put(d.join("p"), "abd");
        assert_eq!(sound(&d.join("p"), sums, "p"), Ok(false));
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn storage_stays_and_the_rest_is_new() {
        let h = tmp("swap");
        for (p, s) in [("image/system/a", "old"), ("image/system/gone", "old"), ("storage/data/x", "mine"), ("tinydroid-v1.exe", "old"), ("note.txt", "mine")] { put(h.join(p), s); }
        for (p, s) in [("update/new/image/system/a", "new"), ("update/new/storage/data/x", "theirs"), (if cfg!(windows) { "update/new/tinydroid-v2.exe" } else { "update/new/tinydroid" }, "new")] { put(h.join(p), s); }
        swap(&h, "tinydroid-v1.exe".as_ref()).unwrap();
        assert_eq!((is(h.join("image/system/a")), is(h.join("tinydroid-v1.exe"))), ("new".into(), "new".into()));
        assert!(!h.join("image/system/gone").exists() && !h.join("tinydroid-v2.exe").exists() && !h.join("tinydroid").exists());
        assert_eq!((is(h.join("storage/data/x")), is(h.join("note.txt"))), ("mine".into(), "mine".into()));
        let _ = std::fs::remove_dir_all(h);
    }
}
