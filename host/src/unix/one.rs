//! The claim of the device (crate::one) on Linux: two locks on /dev/full. A kernel has one file system for its devices, so whoever opens this node opens the same one, whichever user, network
//! or mount he sees; a name for a socket is another one in each network. Nothing is ever written there, nobody else has a use for a lock on it, and the kernel lets go of it when the process
//! ends, however it ends. One of the locks (fcntl) belongs to the process. Who has it can pass on the open file, but not the lock, and a process that replaces itself with the next app (`again`)
//! keeps it. But it goes when the process closes the same node anywhere else, which an app may bring about by way of a shared folder. The other one (flock) belongs to the open file and lasts
//! until `look` has got the first one back. A container may have a node of its own: there nobody can say whether another device runs, and none starts.
use super::sock;
use crate::one::Claim;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::sync::atomic::*;
use std::sync::Mutex;

/// The same for ever: a version that looks elsewhere would run beside this one
const NODE: &str = "/dev/full";
/// It stays open for as long as this process is the device. (More than once if somebody has put another one in its place)
static HELD: Mutex<Vec<i32>> = Mutex::new(Vec::new());
fn last() -> i32 { std::io::Error::last_os_error().raw_os_error().unwrap_or(5) }
/// Where the system shows an open file of this process
fn at(s: i32) -> String { format!("/proc/self/fd/{s}") }
/// Which node is that? None: another device, or no device
fn which(p: &str) -> Option<(u64, u64)> { let m = std::fs::metadata(p).ok()?; (m.file_type().is_char_device() && m.rdev() == libc::makedev(1, 7)).then(|| (m.dev(), m.ino())) }
fn open() -> i32 { unsafe { libc::open(c"/dev/full".as_ptr(), libc::O_RDWR | libc::O_CLOEXEC) } }
fn whole() -> libc::flock { libc::flock { l_type: libc::F_WRLCK as _, l_whence: libc::SEEK_SET as _, l_start: 0, l_len: 0, l_pid: 0 } }
/// Get both locks. Whoever has them already gets them again. 0, or why not; EAGAIN: somebody else has one of them
fn lock(s: i32) -> i32 { if unsafe { libc::flock(s, libc::LOCK_EX | libc::LOCK_NB) == 0 && libc::fcntl(s, libc::F_SETLK, &whole()) == 0 } { 0 } else { last() } }
/// Is what lies there now the node that all of the computer sees? It has to be in the file system of the kernel, and to have its own name there: whoever may make nodes could make one for each
/// device. None: the system does not say
fn common() -> Option<bool> {
    let f = std::fs::File::open("/proc/self/mountinfo").ok()?;
    // (somebody may have put another file there that says what he likes)
    let mut v: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::fstatfs(f.as_raw_fd(), &mut v) } != 0 || v.f_type != libc::PROC_SUPER_MAGIC { return Some(false); }
    let mut x: libc::statx = unsafe { std::mem::zeroed() };
    if unsafe { libc::statx(libc::AT_FDCWD, c"/dev/full".as_ptr(), 0, libc::STATX_MNT_ID, &mut x) } != 0 { return None; }
    // (Linux before 5.8 does not say by which mount one gets there)
    listed(&std::io::read_to_string(f).ok()?, (x.stx_mask & libc::STATX_MNT_ID != 0).then(|| x.stx_mnt_id.to_string()).as_deref(), &format!("{}:{}", x.stx_dev_major, x.stx_dev_minor))
}
/// What does the list of mounts say to that? `by`: the number of the mount by which one gets there. Without it the longest place counts, and of several the last one, which covers the others.
/// `d`: the file system in which the node lies.
fn listed(t: &str, by: Option<&str>, d: &str) -> Option<bool> {
    // A line: number, that of the one above, file system, which part of it is there, where, how - kind, ...
    t.lines().filter_map(|l| {
        let (l, kind) = l.split_once(" - ")?;
        let w: Vec<&str> = l.split(' ').collect();
        let rest = NODE.strip_prefix(w.get(4)?.trim_end_matches('/')).filter(|r| (r.is_empty() || r.starts_with('/')) && by.is_none_or(|n| n == w[0]))?;
        Some((w[4].len(), w[2] == d && kind.starts_with("devtmpfs ") && format!("{}{rest}", w[3].trim_end_matches('/')) == "/full"))
    }).max_by_key(|x| x.0).map(|x| x.1)
}
pub fn claim() -> Claim {
    let me = std::process::id() as i32;
    let mut held = HELD.lock().unwrap();
    // If this process has replaced itself, it has them already. What somebody else has passed on is not marked with its number, and stays as it is
    *held = std::fs::read_dir("/proc/self/fd").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).filter(|s| which(&at(*s)).is_some() && unsafe { libc::fcntl(*s, libc::F_GETOWN) } == me).collect();
    let (heir, here) = (!held.is_empty(), which(NODE));
    for s in held.iter() { sock::alone(*s); if lock(*s) == libc::EAGAIN { return Claim::Taken; } }
    if !held.iter().any(|s| which(&at(*s)) == here) {
        let s = open();
        let e = if s < 0 { last() } else { lock(s) };
        if e != 0 { if s >= 0 { sock::close(s); } return if e == libc::EAGAIN { Claim::Taken } else { Claim::Unknown(format!("{NODE}: {}. {HOW}", std::io::Error::from_raw_os_error(e))) }; }
        unsafe { libc::fcntl(s, libc::F_SETOWN, me); }
        held.push(s);
    }
    if common() != Some(true) { for s in held.drain(..) { sock::close(s); } return Claim::Unknown(format!("{NODE} is not that of the computer here. {HOW}")); }
    if heir { Claim::Heir } else { Claim::New }
}
const HOW: &str = "In a container it needs the one of the computer: docker run -v /dev/full:/dev/full ...";
/// This process is about to replace itself, and keeps them.
pub fn keep() { for s in HELD.lock().unwrap().iter() { if which(&at(*s)).is_some() { super::inherit(*s); } } }
/// Is it still there, or here again? It can go away by mistake once, not twice.
pub fn look() -> bool {
    static LOST: AtomicBool = AtomicBool::new(false);
    let here = which(NODE);
    let mine: Vec<i32> = HELD.lock().unwrap().iter().copied().filter(|s| which(&at(*s)).is_some()).collect();
    let there = !mine.is_empty() && mine.iter().all(|s| lock(*s) != libc::EAGAIN) && (here.is_none() || mine.iter().any(|s| which(&at(*s)) == here)) && common() != Some(false);
    there || !LOST.swap(true, Ordering::Relaxed) && matches!(claim(), Claim::New | Claim::Heir)
}
/// The process that has it, if one can see it from here. (Not for the device itself: it would lose a lock by closing the node)
pub fn whose() -> Option<i32> {
    let (s, mut l) = (open(), whole());
    if s < 0 { return None; }
    let r = unsafe { libc::fcntl(s, libc::F_GETLK, &mut l) };
    sock::close(s);
    (r == 0 && l.l_type != libc::F_UNLCK as i16 && l.l_pid > 0).then_some(l.l_pid)
}
/// Has the device started this process, with this same program? Or has a program of an app that it has started: those may start others, too, and all of them up to the device are this
/// same program.
pub fn child() -> bool {
    let file = |p: &str| std::fs::metadata(format!("/proc/{p}/exe")).map(|m| (m.dev(), m.ino())).ok();
    // (behind its name, in which anything may stand)
    let parent = |p: i32| std::fs::read_to_string(format!("/proc/{p}/stat")).ok()?.rsplit_once(") ")?.1.split(' ').nth(1)?.parse::<i32>().ok();
    let Some(me) = file("self") else { return false };
    let up: Vec<i32> = std::iter::successors(Some(std::os::unix::process::parent_id() as i32), |p| parent(*p)).take_while(|p| file(&p.to_string()) == Some(me)).collect();
    !up.is_empty() && whose().is_some_and(|p| up.contains(&p))
}

#[cfg(test)]
mod tests {
    use super::listed;
    /// Only the node with this name in the file system of the kernel will do, by whichever way one gets there.
    #[test]
    fn mounts() {
        let root = "22 1 254:0 / / rw,relatime shared:1 - ext4 /dev/root rw\n";
        let with = |l: &str| format!("{root}{l}\n30 22 0:21 / /proc rw - proc proc rw\n");
        let own = "700 22 0:57 / /dev rw,nosuid - tmpfs tmpfs rw,size=65536k,mode=755\n";
        for (what, l, by, d, r) in [
            ("a computer", with("23 22 0:6 / /dev rw,relatime shared:2 - devtmpfs devtmpfs rw,mode=755"), "23", "0:6", Some(true)),
            ("WSL 2", with("23 22 0:5 / /dev rw,nosuid,relatime shared:5 - devtmpfs none rw,mode=755"), "23", "0:5", Some(true)),
            ("a container with nodes of its own", with(own), "700", "0:57", Some(false)),
            ("one that has the node of the computer", with(&format!("{own}712 700 0:6 /full /dev/full rw,relatime - devtmpfs udev rw,mode=755")), "712", "0:6", Some(true)),
            ("another node", with(&format!("{own}712 700 0:6 /full2 /dev/full rw - devtmpfs udev rw")), "712", "0:6", Some(false)),
            ("one of that name in a folder", with("23 22 0:6 /more /dev rw - devtmpfs devtmpfs rw"), "23", "0:6", Some(false)),
            ("one that somebody has deleted", with(&format!("{own}712 700 0:6 /full//deleted /dev/full rw - devtmpfs udev rw")), "712", "0:6", Some(false)),
            ("a kind with a similar name", with("23 22 0:44 / /dev rw - fuse.devtmpfs devtmpfs rw"), "23", "0:44", Some(false)),
            ("a list that is about something else", with("23 22 0:6 / /dev rw - devtmpfs devtmpfs rw"), "912", "0:6", None),
        ] {
            assert_eq!(listed(&l, Some(by), d), r, "{what}");
            if r.is_some() { assert_eq!(listed(&l, None, d), r, "{what}, without the number"); }
        }
        // what lies on top counts
        let l = with("23 22 0:6 / /dev rw - devtmpfs devtmpfs rw\n40 23 0:6 /full /dev/full rw - devtmpfs devtmpfs rw\n41 40 0:6 /zero /dev/full rw - devtmpfs devtmpfs rw");
        assert_eq!((listed(&l, Some("41"), "0:6"), listed(&l, None, "0:6")), (Some(false), Some(false)));
    }
}
