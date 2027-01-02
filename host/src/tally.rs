//! What the statistics say, unless somebody has turned them off (java/tinydroid/Stats.java, docs/privacy.md): the most memory that Tinydroid has had, how many pictures there were a second
//! while something moved, how often something has crashed, which app that was and where in its code or ours, and what kind of computer this is. All of it waits in a small file until the home
//! screen sends it. Whoever has turned them off has no such file, and no app gets to see it (vault.rs).
use crate::{disk, os, Machine};
use std::sync::{atomic::{AtomicBool, AtomicU32, Ordering::Relaxed}, Mutex, MutexGuard, OnceLock};
use tinydroid_core::{a64::trap, fall, gl};

/// PostHog has the project there
const TO: &str = "https://us.i.posthog.com";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// This line in the settings of the device: the home screen has said that names of what crashed and the kind of computer go with the numbers (Prefs.java)
const TOLD: &str = "stats-told=2";
/// So many different crashes wait at a time.
const MOST: usize = 20;
static OFF: AtomicBool = AtomicBool::new(false);
static CRASHES: AtomicU32 = AtomicU32::new(0);
static DATA: OnceLock<String> = OnceLock::new();
/// Whose process this is: the name of an app and its version. Empty for the home screen and before there is an app; None for one under development, whose name may be a secret
static WHO: Mutex<Option<(String, String)>> = Mutex::new(Some((String::new(), String::new())));
/// What has crashed in this process
static FELL: Mutex<Vec<Crash>> = Mutex::new(vec![]);
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// --no-stats: nothing is said, counted or sent.
pub fn off() { OFF.store(true, Relaxed); }
/// For the home screen: where to, the key for it, the version and the system. Only the packages of this project are built with a key (.github/workflows/release.yml), so a Tinydroid that
/// somebody has built for himself sends nothing and says nothing about it.
pub fn begin(data: &str) -> Option<String> {
    if OFF.load(Relaxed) { return None; }
    let key = option_env!("TINYDROID_STATS").map(String::from);
    // tests have a server of their own: "https://10.0.2.2:1234 key"
    #[cfg(feature = "trace")]
    let key = std::env::var("TINYDROID_STATS").ok().or(key);
    let key = key.filter(|k| !k.is_empty())?;
    let _ = DATA.set(data.into());
    Some(format!("{}{key} {VERSION} {}", if key.contains(' ') { String::new() } else { format!("{TO} ") }, if cfg!(windows) { "windows" } else if cfg!(target_vendor = "apple") { "macos" } else { "linux" }))
}
/// This app is in front from now on (`Host::runs`).
pub fn runs(app: &str, version: &str, own: bool) {
    let who = (!own).then(|| if app == "id.tinydroid.home" { Default::default() } else { (app.to_string(), version.to_string()) });
    #[cfg(windows)]
    std::env::set_var(WAS, who.as_ref().map_or("-".into(), |w| format!("{}\t{}", w.0, w.1).replace('\0', "")));
    *lock(&WHO) = who;
}
/// An app has crashed. `stuck`: it did not answer any more, and its user did not want to wait
pub fn crashed(m: &mut Machine, stuck: bool) {
    let (kind, at) = if stuck { fall::stuck(&m.vm) } else { m.vm.ext.fw.fall.last.take().unwrap_or(("unknown".into(), String::new())) };
    note(&kind, &at);
}
/// A panic ends the program: nobody is there afterwards who could write that down.
pub fn panicked(i: &std::panic::PanicHookInfo) { note("panic", &trap::place(i)); write(0, 0); }
fn note(kind: &str, at: &str) {
    CRASHES.fetch_add(1, Relaxed);
    let Some((app, of)) = lock(&WHO).clone() else { return };
    let (app, of) = if app.is_empty() { ("tinydroid", VERSION) } else { (&app[..], &of[..]) };
    let what = [(VERSION, 40), (app, 100), (of, 40), (kind, 120), (at, 400)].map(|(s, n)| clean(s, n)).join("\t");
    let c = Crash { day: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs() / 86400), times: 1, what, card: card() };
    put(&mut lock(&FELL), c);
}

// ---- Windows: a process that breaks leaves its last word to the one that comes after it (window::rise, window::next) ----
/// Whose the process before this one was: "<app>\t<version>", or "-" for an app under development
#[cfg(windows)]
const WAS: &str = "TINYDROID_WAS";
/// The next process is for this app. It says so itself (`runs`), unless it breaks before that.
#[cfg(windows)]
pub fn next(m: &mut Machine, apk: &str) {
    let about = apk.get(1..).and_then(|k| m.vm.ext.files.slurp(&format!("/data/system/apps/{}.txt", k.replace('/', "-")))).unwrap_or_default();
    let (about, own) = (String::from_utf8_lossy(&about).into_owned(), !apk.is_empty() && tinydroid_core::robot::debuggable(&mut m.vm, apk));
    runs(about.lines().nth(1).unwrap_or(""), about.lines().nth(4).unwrap_or(""), own);
}
/// It has ended with this error, at this place in the program (0: somewhere else).
#[cfg(windows)]
pub fn broke(code: u32, at: u32) {
    // a panic has been written down (`panicked`)
    if code == 101 { return; }
    let was = std::env::var(WAS).unwrap_or_default();
    *lock(&WHO) = (was != "-").then(|| was.split_once('\t').map_or(Default::default(), |(a, v)| (a.into(), v.into())));
    // as Linux calls them; 5 and 134 are ours (`watch`, page::die)
    let kind = match code { os::STUCK | 5 => "stuck".into(), 0xc000_0005 | 0xc000_00fd => "SIGSEGV".into(), 0xc000_001d => "SIGILL".into(), 0x8000_0003 => "SIGTRAP".into(), 134 => "SIGABRT".into(), c => format!("exit {c:x}") };
    note(&kind, &if at == 0 { String::new() } else { format!("tinydroid+0x{at:x}") });
    // (this one may break as well)
    write(0, 0);
}

// ---- the file ----
/// The day in UTC, how often, what (`note`), and the graphics card if one was used
struct Crash { day: u64, times: u64, what: String, card: String }
/// The same app, version, kind and place is one crash.
fn put(all: &mut Vec<Crash>, c: Crash) {
    match all.iter_mut().find(|o| o.what == c.what) {
        Some(o) => { o.times += c.times; o.day = o.day.max(c.day); if !c.card.is_empty() { o.card = c.card; } }
        None => if all.len() < MOST { all.push(c); }
    }
}
/// All that comes from outside: letters, digits and what names of code have besides them. Anything else is a space, and `n` is the end of it. Nobody finds a message, a link or a path in that.
fn clean(s: &str, n: usize) -> String {
    let s: String = s.chars().take(4 * n).map(|c| if c.is_ascii_alphanumeric() || "._$:<>+-".contains(c) { c } else { ' ' }).collect();
    s.split(' ').filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ").chars().take(n).collect::<String>().trim_end().into()
}
/// The graphics card that this process has used. Nobody loads a driver to ask for its name.
fn card() -> String { clean(gl::host::model().unwrap_or(""), 100) }
/// The name that the processor gives itself
#[cfg(target_arch = "x86_64")]
fn processor() -> String {
    use std::arch::x86_64::__cpuid;
    if __cpuid(0x8000_0000).eax < 0x8000_0004 { return String::new(); }
    let b: Vec<u8> = (0x8000_0002..=0x8000_0004).map(|k| __cpuid(k)).flat_map(|r| [r.eax, r.ebx, r.ecx, r.edx]).flat_map(u32::to_le_bytes).take_while(|b| *b != 0).collect();
    String::from_utf8_lossy(&b).into_owned()
}
#[cfg(not(target_arch = "x86_64"))]
fn processor() -> String { String::new() }
/// What kind of computer this is: its system, GB of memory, its processor, how many threads that has and of which kind it is, and the graphics card
fn computer() -> [String; 6] {
    let (system, ram, threads, arm) = os::kind();
    [clean(&system, 40), ((ram + (1 << 29)) >> 30).to_string(), clean(&processor(), 64), threads.to_string(), if arm { "arm64" } else { std::env::consts::ARCH }.into(), card()]
}
/// A process ends, and what the device has written is on the disk: its numbers go to those of the processes before.
pub fn keep(m: &Machine) { let n = m.vm.ext.fw.pulse.smooth; write(n.pictures, n.ns); }
fn write(pictures: u64, ns: u64) {
    let Some(d) = DATA.get() else { return };
    let set = disk::text(format!("{d}/data/system/prefs")).unwrap_or_default();
    if !set.lines().any(|l| l.starts_with("stats=") && l != "stats=0") { return; }
    let f = format!("{d}/data/system/tally");
    // 0.11.4 has promised numbers without names: whoever has agreed to that has nothing else in this file until the new notice was closed, and what crashed before that stays without a name
    let fell = std::mem::take(&mut *lock(&FELL));
    let more = set.lines().any(|l| l == TOLD).then(|| (computer(), fell));
    let _ = std::fs::write(&f, add(&disk::text(&f).unwrap_or_default(), [os::most(), pictures, ns, CRASHES.swap(0, Relaxed) as u64], more));
}
/// The file as it was, and what this process adds to it. The first line has the numbers, the second one the computer, and then there is one for each crash.
fn add(was: &str, now: [u64; 4], more: Option<([String; 6], Vec<Crash>)>) -> String {
    let mut l = was.lines();
    let mut n = l.next().unwrap_or("").split(' ').map(|v| v.trim().parse::<u64>().unwrap_or(0)).chain([0; 4]);
    let mut had = || n.next().unwrap_or(0);
    let mut o = format!("{} {} {} {}\n", had().max(now[0]), had() + now[1], had() + now[2], had() + now[3]);
    let Some((mut pc, fell)) = more else { return o };
    // the card stays that of the last game
    let old = l.next().and_then(|l| l.split('\t').nth(5)).unwrap_or("");
    if pc[5].is_empty() { pc[5] = old.into(); }
    let mut all = vec![];
    let line = |l: &str| { let (head, card) = l.rsplit_once('\t')?; let (day, rest) = head.split_once('\t')?; let (times, what) = rest.split_once('\t')?; (what.split('\t').count() == 5).then_some(Crash { day: day.parse().ok()?, times: times.parse().ok()?, what: what.into(), card: card.into() }) };
    for c in l.filter_map(line).chain(fell) { put(&mut all, c); }
    o.push_str(&format!("{}\n", pc.join("\t")));
    for c in all { o.push_str(&format!("{}\t{}\t{}\t{}\n", c.day, c.times, c.what, c.card)); }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nothing_but_names_of_code_passes() {
        for (s, n, r) in [
            ("com.example.Foo$bar$1.<init>:12 lib-a_b.so+0x5c8", 100, "com.example.Foo$bar$1.<init>:12 lib-a_b.so+0x5c8"),
            ("https://example.org/?q=a&token=b\t\n\0c", 100, "https: example.org q a token b c"),
            ("C:\\Users\\somebody\\\u{1f600} \u{e4}\u{202e}", 100, "C: Users somebody"),
            ("Intel(R) Core(TM) i7-10700 CPU @ 2.90GHz", 64, "Intel R Core TM i7-10700 CPU 2.90GHz"),
            ("      Intel(R)   Xeon(R)  \0\0\0garbage", 64, "Intel R Xeon R garbage"),
            ("QEMU Virtual CPU \"version\" 2.5+", 64, "QEMU Virtual CPU version 2.5+"),
            ("AMD Ryzen 7 5800X 8-Core Processor             ", 64, "AMD Ryzen 7 5800X 8-Core Processor"),
            ("", 64, ""), ("\u{fffd}\u{fffd}", 64, ""), ("1.2.3 (45)", 7, "1.2.3 4"), ("ab (cd)", 3, "ab"),
        ] { assert_eq!(clean(s, n), r); }
        assert_eq!(clean(&"x".repeat(1000), 40).len(), 40);
        assert!(processor().len() <= 48 && clean(&processor(), 64).len() <= 48);
    }
    fn crash(day: u64, what: &str, card: &str) -> Crash { Crash { day, times: 1, what: ["0.1", what, "1", "kind", "at"].join("\t"), card: card.into() } }
    fn pc(card: &str) -> [String; 6] { ["linux 1", "16", "a processor", "8", "x86_64", card].map(String::from) }
    #[test]
    fn processes_add_up() {
        // a file of 0.11.4 goes on, and whoever has not seen the new notice has no other line in it
        assert_eq!(add("9000 10 20 1", [8000, 1, 2, 3], None), "9000 11 22 4\n");
        assert_eq!(add("", [8000, 1, 2, 3], None), "8000 1 2 3\n");
        let one = add("9000 10 20 1", [9500, 0, 0, 2], Some((pc("card"), vec![crash(7, "a", ""), crash(7, "b", "card")])));
        assert_eq!(one, "9500 10 20 3\nlinux 1\t16\ta processor\t8\tx86_64\tcard\n7\t1\t0.1\ta\t1\tkind\tat\t\n7\t1\t0.1\tb\t1\tkind\tat\tcard\n");
        // the same crash again is the same line, with the day of the last one; the card stays
        let two = add(&one, [0; 4], Some((pc(""), vec![crash(8, "b", ""), crash(8, "a", "other")])));
        assert_eq!(two, "9500 10 20 3\nlinux 1\t16\ta processor\t8\tx86_64\tcard\n8\t2\t0.1\ta\t1\tkind\tat\tother\n8\t2\t0.1\tb\t1\tkind\tat\tcard\n");
        // and somebody who takes back what he was told has the numbers alone
        assert_eq!(add(&two, [0; 4], None), "9500 10 20 3\n");
    }
    #[test]
    fn only_so_many_wait() {
        let all = add("", [0; 4], Some((pc(""), (0..MOST + 5).map(|k| crash(1, &format!("app{k}"), "")).collect())));
        assert_eq!(all.lines().count(), 2 + MOST);
        // one of them may still happen again
        let more = add(&all, [0; 4], Some((pc(""), vec![crash(2, "app3", ""), crash(2, "new", "")])));
        assert_eq!((more.lines().count(), more.contains("2\t2\t0.1\tapp3\t"), more.contains("new")), (2 + MOST, true, false));
    }
    #[test]
    fn a_damaged_file_is_no_reason_to_fall() {
        let good = add("", [1; 4], Some((pc("card"), vec![crash(1, "a", "")])));
        for n in 0..good.len() { let r = add(&good[..n], [0; 4], Some((pc(""), vec![]))); assert!(r.lines().skip(2).all(|l| l.split('\t').count() == 8), "{r}"); }
        assert_eq!(add("x y\n\n\t\t\n1\t2\t3\n\u{0}", [0; 4], Some((pc(""), vec![]))).lines().count(), 2);
    }
}
