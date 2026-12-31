//! The host's device claim is per data directory on Windows and per computer on Linux.
//! The system releases it when the process ends. The host checks the environment separately (real.rs).
use crate::{link, os, real, Opt};
use std::sync::atomic::*;
use std::time::{Duration, Instant};
use tinydroid_core::machine::Machine;
use tinydroid_core::lang;
#[cfg(windows)]
use tinydroid_core::tr;

pub enum Claim { /* nobody had it */ New, /* the process before this one has left it to it, for the next app */ Heir, /* somebody else has it */ Taken, /* the system does not say whether somebody has it, and why */ Unknown(String) }
/// With this code a process ends that is not the one
pub const TAKEN: i32 = 3;

/// Try to get it, for so long
fn within(most: Duration) -> Claim { let t = Instant::now(); loop { match os::one::claim() { Claim::Taken if t.elapsed() < most => std::thread::sleep(Duration::from_millis(20)), c => return c } } }
/// Before anything is read or written: this process is the device from now on, or it ends here. `turn`: a script has started it, and it waits until the others are done.
pub fn claim(o: &mut Opt, turn: bool, #[cfg(windows)] focus_only: bool) {
    // a program of an app needs none: it is a part of the device that has started it, and of nobody else's
    if o.program { if !os::one::child() { eprintln!("--program: no app has started this"); std::process::exit(TAKEN); } return; }
    // where this system is not the only one on the computer, no claim says anything about the others
    if let Some(e) = real::not() {
        let why = |tr: fn(&'static str) -> &'static str| lang::fill(tr("Tinydroid doesn't run in a virtual machine, an emulator or a container. Start it on the computer itself. ({0})"), &[&e]);
        eprintln!("{}", why(|x| x));
        #[cfg(windows)]
        if o.window { os::window::say(&[&why(lang::find)]); }
        std::process::exit(TAKEN)
    }
    // one that was ended a moment ago may still be on its way out; and on Windows whoever follows another process may be here before that has said so
    let mut c = within(Duration::from_millis(if cfg!(windows) && (o.age != 0. || std::env::args().any(|a| a == "--from" || a == "--rose")) { 10_000 } else { 300 }));
    if let Claim::Heir = c { return; }
    // an address from the browser is for the device that runs, which has no ear for a moment while it goes over to another app
    if let Some(u) = &o.link {
        let d = std::path::absolute(&o.data).map_or(o.data.clone(), |p| p.to_string_lossy().into_owned());
        for _ in 0..100 {
            if !matches!(c, Claim::Taken) { break; }
            match link::pass(&d, u) { Some(false) => c = within(Duration::from_millis(100)), Some(true) => std::process::exit(0), None => { eprintln!("nobody waits for this address"); std::process::exit(0) } }
        }
    }
    #[cfg(windows)]
    let check = std::env::args().any(|a| a == "--check");
    #[cfg(windows)]
    if o.window && !check && !matches!(c, Claim::Unknown(_)) {
        let files: Vec<String> = if focus_only { Vec::new() } else {
            Some(&o.apk).filter(|a| !a.is_empty()).into_iter().chain(&o.apps).map(|a| std::path::absolute(a).map_or(a.clone(), |p| p.to_string_lossy().into_owned())).collect()
        };
        if let Some(code) = os::one::meet(matches!(c, Claim::New), &files) { std::process::exit(code); }
        c = Claim::New;
    }
    if cfg!(feature = "trace") && turn { while let Claim::Taken = c { c = within(Duration::from_secs(60)); } }
    if let Claim::Taken = c { c = within(Duration::from_secs(1)); }
    // what one process tells the next one means nothing when somebody else says it
    if let Claim::New | Claim::Heir = c { (o.age, o.fds, o.afds) = (0., None, None); #[cfg(windows)] { (o.from, o.died, o.rose) = (0, None, None); } return; }
    // in English where it goes to a terminal or a log
    let why = |tr: fn(&'static str) -> &'static str| match &c {
        #[cfg(windows)]
        Claim::Unknown(e) => lang::fill(tr("Tinydroid can't secure this data directory: {0}"), &[e]),
        #[cfg(windows)]
        _ => tr("Tinydroid is already using this data directory.").to_string(),
        #[cfg(unix)]
        Claim::Unknown(e) => lang::fill(tr("Tinydroid can't make sure that it is the only one on this computer: {0}"), &[e]),
        #[cfg(unix)]
        _ => tr("Tinydroid is already running on this computer. A computer can only run one.").to_string(),
    };
    // (Windows does not say it. And only a process that does not have it may ask)
    #[cfg(unix)]
    let by = if let Claim::Taken = c { os::one::whose().map_or(String::new(), |p| format!(" It is process {p}.")) } else { String::new() };
    #[cfg(windows)]
    let by = "";
    eprintln!("{}{by}", why(|x| x));
    #[cfg(windows)]
    if o.window { os::window::say(&[&why(lang::find), if check { tr!("Close that one first, then check again.") } else { "" }]); }
    std::process::exit(TAKEN)
}
/// If a device loses its claim while running, it saves and ends.
pub fn look(m: &mut Machine) {
    static BEGIN: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    static NEXT: AtomicU64 = AtomicU64::new(EVERY);
    const EVERY: u64 = 5;
    let now = BEGIN.get_or_init(Instant::now).elapsed().as_secs();
    if now < NEXT.load(Ordering::Relaxed) { return; }
    NEXT.store(now + EVERY, Ordering::Relaxed);
    if os::one::look() { return; }
    eprintln!("This Tinydroid ends because it has lost its device claim.");
    tinydroid_core::hands::halt();
    crate::leave(m);
    #[cfg(windows)]
    os::window::end(TAKEN as u32);
    #[cfg(unix)]
    std::process::exit(TAKEN)
}
