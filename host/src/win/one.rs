//! The claim of a data directory on Windows: a mutex under a name that all sessions and users of the computer see. It belongs to one thread, and Windows takes it back when that
//! thread ends, however it ends. A process cannot replace itself here: the next app gets one of its own, and the one before goes a little later. So the one before names the next one, by an
//! event with its number, and gives it handles to both. From then on the name is there whatever becomes of either of them. Who finds it there and has not been named gets nothing; who has
//! been named waits until the mutex is free. What the command line says about any of this proves nothing.
//! The device also holds a byte lock in its data directory, so both claims have the same scope.
use super::api::*;
use super::window::{ask, aware, say};
use crate::one::{Claim, TAKEN};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::*;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use tinydroid_core::tr;

#[link(name = "kernel32")]
extern "system" {
    fn CreateMutexExW(a: *const Rights, n: *const u16, flags: u32, access: u32) -> H;
    fn ReleaseMutex(h: H) -> i32;
    fn CreateEventExW(a: *const Rights, n: *const u16, flags: u32, access: u32) -> H;
    fn OpenEventW(access: u32, inherit: i32, n: *const u16) -> H;
    fn QueryFullProcessImageNameW(p: H, how: u32, b: *mut u16, n: *mut u32) -> i32;
    fn LockFileEx(h: H, how: u32, zero: u32, lo: u32, hi: u32, o: *mut Overlapped) -> i32;
}
#[link(name = "user32")]
extern "system" { fn IsWindowVisible(w: H) -> i32; }
#[repr(C)] struct Rights { size: u32, list: *const u32, inherit: i32 }
/// Waiting for it and letting go of it: all that anybody may do
const USE: u32 = 0x10_0001;
/// Whoever it is, or a start by another user could not tell what it finds. (A security descriptor in one piece: at 20 a list of 28 bytes, with a line of 20 that grants USE to S-1-1-0)
static LIST: [u32; 12] = [0x8004_0001, 0, 0, 0, 20, 0x1c_0002, 1, 0x14_0000, USE, 0x0101, 0x0100_0000, 0];
const ALL: Rights = Rights { size: std::mem::size_of::<Rights>() as u32, list: &LIST as *const _ as *const u32, inherit: 0 };
pub const CLASS_PREFIX: &str = "Tinydroid.";
struct Scope { class: Vec<u16>, lock: Vec<u16>, name: [u16; 64], len: usize }
static SCOPE: OnceLock<Scope> = OnceLock::new();

pub fn scope(data: &str) -> std::io::Result<()> {
    // A directory can be named by several paths, including a junction and its target.
    let folder = std::fs::OpenOptions::new().access_mode(0).custom_flags(0x0200_0000).open(data)?;
    let i = super::fs::info(folder.as_raw_handle() as H).ok_or_else(std::io::Error::last_os_error)?;
    let class = format!("{CLASS_PREFIX}{:08x}{:08x}{:08x}", i.vol, i.ihi, i.ilo);
    let mutex = format!("Global\\{class}");
    let mut name = [0; 64];
    for (to, from) in name.iter_mut().zip(mutex.encode_utf16()) { *to = from; }
    let lock = wide(&format!("{data}\\.tinydroid.lock"));
    SCOPE.set(Scope { class: wide(&class), lock, name, len: mutex.len() }).map_err(|_| std::io::Error::other("device scope already set"))
}
pub fn class() -> &'static [u16] { &SCOPE.get().unwrap().class }

/// That of the mutex, or of the event for a process. (Without the heap: a program that breaks starts the next one, too.)
fn name(of: Option<u32>) -> [u16; 64] {
    let s = SCOPE.get().unwrap();
    let mut b = s.name;
    if let Some(p) = of { b[s.len] = 32; for k in 0..8 { b[s.len + 1 + k] = b"0123456789abcdef"[(p >> (28 - 4 * k) & 15) as usize] as u16; } }
    b
}
/// The handle to the mutex that stays open in this process
static HELD: AtomicIsize = AtomicIsize::new(0);
/// The mutex, and whether it was not there before; then it belongs to this thread
unsafe fn open() -> (H, bool) { let h = CreateMutexExW(&ALL, name(None).as_ptr(), 1, USE); (h, h != 0 && GetLastError() != 183) }
/// Wait for it. 0x80: whoever had it has died with it
unsafe fn get(h: H, ms: u32) -> bool { matches!(WaitForSingleObject(h, ms), 0 | 0x80) }
/// The file lock belongs to the process and goes with it. 0: it is not open.
static FILE: AtomicIsize = AtomicIsize::new(0);
static WHICH: AtomicU64 = AtomicU64::new(0);
unsafe fn number(h: H) -> u64 { super::fs::info(h).map_or(0, |i| (i.ihi as u64) << 32 | i.ilo as u64) }
/// Windows takes it back from a process that has died, but not in the same moment as the mutex.
unsafe fn lock(ms: u128) -> std::io::Result<bool> {
    let f = CreateFileW(SCOPE.get().unwrap().lock.as_ptr(), 0xc000_0000, 3, 0, 4, 0, 0);
    if f == BAD { return Err(std::io::Error::last_os_error()); }
    let t = Instant::now();
    loop {
        if LockFileEx(f, 3, 0, 1, 0, &mut Overlapped::default()) != 0 { WHICH.store(number(f), Ordering::Relaxed); FILE.store(f, Ordering::Relaxed); return Ok(true); }
        let err = GetLastError();
        if err != 33 || t.elapsed().as_millis() >= ms { CloseHandle(f); return if err == 33 { Ok(false) } else { Err(std::io::Error::from_raw_os_error(err as i32)) }; }
        Sleep(10);
    }
}
/// Is it there yet? By the number of the file, because a handle that somebody has closed from outside may be something else by now
unsafe fn locked() -> bool { let f = FILE.load(Ordering::Relaxed); f != 0 && number(f) == WHICH.load(Ordering::Relaxed) }
/// Has this process been named?
unsafe fn named(pid: u32) -> bool { let h = OpenEventW(0x10_0000, 0, name(Some(pid)).as_ptr()); if h != 0 { CloseHandle(h); } h != 0 }
/// This process has started another one, which goes on with the device: name it. From any thread and without the heap: a crash may lead here.
pub fn give(p: H) {
    unsafe {
        let e = CreateEventExW(&ALL, name(Some(GetProcessId(p))).as_ptr(), 0, USE);
        // the mutex first: who has been named finds it
        for h in [HELD.load(Ordering::Relaxed), e] { let mut to = 0; DuplicateHandle(GetCurrentProcess(), h, p, &mut to, 0, 0, 2); }
        CloseHandle(e);
    }
}
/// And the other one can begin. Only the thread of the device can say so; where it cannot any more, the end of this process does the same. (As often as it has got it: `look`)
pub fn let_go() { unsafe { let (there, f) = (locked(), FILE.swap(0, Ordering::Relaxed)); if there && f != 0 { CloseHandle(f); } while ReleaseMutex(HELD.load(Ordering::Relaxed)) != 0 {} } }
pub fn claim() -> Claim {
    unsafe {
        let (h, new) = open();
        // 5: there is one that somebody has made whom this start may not even look at
        if h == 0 { let e = GetLastError(); return if e == 5 { Claim::Taken } else { Claim::Unknown(std::io::Error::from_raw_os_error(e as i32).to_string()) }; }
        if !new && !(named(GetCurrentProcessId()) && get(h, 60_000)) { CloseHandle(h); return Claim::Taken; }
        match lock(if new { 0 } else { 5000 }) {
            Ok(true) => {}
            other => { ReleaseMutex(h); CloseHandle(h); return match other { Err(e) => Claim::Unknown(e.to_string()), _ => Claim::Taken }; }
        }
        HELD.store(h, Ordering::Relaxed);
        if !new { return Claim::Heir; }
        give(GetCurrentProcess());
        Claim::New
    }
}
/// Is it still there, or here again? The mutex by its name, because its handle may be something else by now, too. It can go away by mistake once, not twice.
pub fn look() -> bool {
    static LOST: AtomicBool = AtomicBool::new(false);
    unsafe {
        let (h, new) = open();
        // whoever has it gets it again at once
        let mine = h != 0 && (new || get(h, 0));
        if new { HELD.store(h, Ordering::Relaxed); give(GetCurrentProcess()); } else if h != 0 { CloseHandle(h); }
        mine && (!new && locked() || !LOST.swap(true, Ordering::Relaxed) && (locked() || lock(0).unwrap_or(false)))
    }
}
/// Has the device started this process, with this same program? Or has a program of an app that it has started: those may start others, too, and all of them up to the device are this
/// same program.
pub fn child() -> bool {
    unsafe {
        let me = GetCurrentProcessId();
        let l = CreateToolhelp32Snapshot(2, 0);
        if l == BAD { return false; }
        let (mut e, mut all): (Program, Vec<(u32, u32)>) = (std::mem::zeroed(), vec![]);
        e.size = std::mem::size_of::<Program>() as u32;
        let mut more = Process32FirstW(l, &mut e);
        while more != 0 { all.push((e.pid, e.parent)); more = Process32NextW(l, &mut e); }
        CloseHandle(l);
        let file = |p: u32| { let h = OpenProcess(0x1000, 0, p); let (mut b, mut n) = (vec![0u16; 32768], 32768); let ok = QueryFullProcessImageNameW(h, 0, b.as_mut_ptr(), &mut n) != 0; if h != 0 { CloseHandle(h); } ok.then(|| b[..n as usize].to_vec()) };
        let Some(f) = file(me) else { return false };
        let mut p = me;
        // (a number may be somebody else's by now, so that they lead round in circles)
        for _ in 0..all.len() {
            p = all.iter().find(|x| x.0 == p).map_or(0, |x| x.1);
            if p == 0 || file(p).as_ref() != Some(&f) { return false; }
            if named(p) { return true; }
        }
        false
    }
}

// ---- a second start, and the window that is there ----
/// Who is there? Answers with its version.
pub const WELL: u32 = 0x8002;
/// As a number: 1.2.3 is 1_001_002_003
pub fn version() -> usize { env!("CARGO_PKG_VERSION").split('.').fold(1, |a, x| a * 1000 + x.parse::<usize>().unwrap_or(0) % 1000) }
/// What WM_COPYDATA brings: the folder of the device and an address for one of its apps, or files to open, a line for each
#[repr(C)] pub struct Copied { pub kind: usize, pub n: u32, pub p: *const u8 }
pub const LINK: usize = 0x4d4c_4e4b;
pub const FILES: usize = 0x4d4c_4e4c;
unsafe fn front(w: H) { if IsIconic(w) != 0 { ShowWindow(w, 9); } SetForegroundWindow(w); }
/// Give one of these to the device that runs, and bring it to the front. False: no window has an ear for it just now.
pub fn tell(kind: usize, s: &str) -> bool {
    let (c, mut w) = (Copied { kind, n: s.len() as u32, p: s.as_ptr() }, 0);
    loop {
        // (one that is about to go may stand beside the next one)
        w = unsafe { FindWindowExW(0, w, class().as_ptr(), std::ptr::null()) };
        if w == 0 { return false; }
        let mut r = 0;
        unsafe { if SendMessageTimeoutW(w, 0x4a, 0, &c as *const Copied as isize, 2, 3000, &mut r) != 0 && r == 1 { front(w); return true; } }
    }
}
/// The window of another device, its process, and whether one can see it already
unsafe fn find() -> Option<(H, u32, bool)> {
    let (mut w, mut hidden) = (0, None);
    loop {
        w = FindWindowExW(0, w, class().as_ptr(), std::ptr::null());
        if w == 0 { return hidden; }
        let mut p = 0;
        GetWindowThreadProcessId(w, &mut p);
        if IsWindowVisible(w) != 0 { return Some((w, p, true)); }
        hidden = Some((w, p, false));
    }
}
/// Another device is there, or, if this process has the claim already (`have`), maybe one of a version that knows nothing about claims. Its window comes to the front and gets the files of
/// this start; or it makes room, because it is of another version or does not get on. None: this process is the device. Otherwise it ends with this code.
pub fn meet(mut have: bool, files: &[String]) -> Option<i32> {
    aware();
    let t = Instant::now();
    // it was told to go, and has time until then; or it is to stay, although it is of another version
    let (mut until, mut stays) = (None, false);
    loop {
        have = have || matches!(claim(), Claim::New | Claim::Heir);
        let (there, late) = (unsafe { find() }, t.elapsed().as_secs());
        match there {
            None if have => return None,
            _ if until.is_some_and(|u| Instant::now() > u) => { say(&[tr!("The other Tinydroid doesn't close. End it in the Task Manager, then try again.")]); return Some(TAKEN); }
            _ if until.is_some() => {}
            Some((w, p, true)) => unsafe {
                let mut v = 0;
                if SendMessageTimeoutW(w, WELL, 0, 0, 2, 3000, &mut v) == 0 {
                    match GetLastError() {
                        // Windows lets nobody talk to a program with more rights
                        5 => { say(&[tr!("Tinydroid is already using this data directory as administrator.")]); return Some(TAKEN); }
                        // no answer in time
                        0 | 1460 => {
                            if ask(&[tr!("The Tinydroid that was opened before is stuck."), tr!("End it and start again?")], 0x34) != 6 { return Some(TAKEN); }
                            let h = OpenProcess(1, 0, p);
                            TerminateProcess(h, 1);
                            if h != 0 { CloseHandle(h); }
                            until = Some(Instant::now() + Duration::from_secs(5));
                        }
                        // it has gone in this moment
                        _ => {}
                    }
                    continue;
                }
                if v != version() && !stays {
                    let old = if v >= 1_000_000_000 { tr!("Tinydroid {0} is still open.", format!("{}.{}.{}", v / 1_000_000 % 1000, v / 1000 % 1000, v % 1000)) } else { tr!("Another version of Tinydroid is still open.").into() };
                    stays = ask(&[&old, &tr!("Close it and open Tinydroid {0}?", env!("CARGO_PKG_VERSION"))], 0x24) != 6;
                    // its app writes down first what it needs
                    if !stays { PostMessageW(w, 0x10, 0, 0); until = Some(Instant::now() + Duration::from_secs(20)); continue; }
                }
                if files.is_empty() { front(w); return Some(0); }
                // one that changes to another app has no ear for a moment, and one that shows a dialog for files has none until that is closed
                if tell(FILES, &files.join("\n")) { return Some(0); }
                if late >= 10 { front(w); say(&[tr!("The Tinydroid that is open can't take files right now. Try again later.")]); return Some(TAKEN); }
            },
            // it starts just now, which takes long where a scanner for viruses reads all of it first
            Some(_) if late < 90 => {}
            None if late < 5 => {}
            _ => { say(&[tr!("Tinydroid is already using this data directory.")]); return Some(TAKEN); }
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
