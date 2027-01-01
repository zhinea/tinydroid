//! The machine-wide claim only means something in the host system. An ARM Mac has no x86 CPUID.
use std::ffi::CStr;
use std::io;
use std::mem::size_of;

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const libc::c_char) -> *mut libc::c_void;
    fn IOServiceGetMatchingService(port: u32, matching: *mut libc::c_void) -> u32;
    fn IOObjectRelease(object: u32) -> i32;
}

pub fn not() -> Option<String> { apart().or_else(guest) }

/// A process with its own root may see a different set of device nodes.
fn apart() -> Option<String> {
    let mut v: libc::proc_vnodepathinfo = unsafe { std::mem::zeroed() };
    let n = size_of::<libc::proc_vnodepathinfo>() as i32;
    let got = unsafe { libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDVNODEPATHINFO, 0, (&raw mut v).cast(), n) };
    if got != n { return Some("unknown process root".into()); }
    (v.pvi_rdir.vip_vi.vi_stat.vst_ino != 0).then(|| "private process root".into())
}

fn read<'a>(name: &CStr, bytes: &'a mut [u8]) -> Result<&'a [u8], String> {
    let mut n = bytes.len();
    if unsafe { libc::sysctlbyname(name.as_ptr(), bytes.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) } != 0 {
        return Err(format!("{name:?}: {}", io::Error::last_os_error()));
    }
    bytes.get(..n).ok_or_else(|| format!("invalid {name:?}"))
}
fn number(name: &CStr) -> Result<i32, String> {
    Ok(i32::from_ne_bytes(read(name, &mut [0; 4])?.try_into().map_err(|_| format!("invalid {name:?}"))?))
}
fn service(name: &CStr) -> bool {
    // The lookup consumes the dictionary. We only need to know whether a driver matched.
    unsafe {
        let dict = IOServiceMatching(name.as_ptr());
        if dict.is_null() { return false; }
        let object = IOServiceGetMatchingService(0, dict);
        if object == 0 { return false; }
        IOObjectRelease(object);
        true
    }
}

fn check(vmm: i32, arm: i32, model: &str, power: bool, smc: bool) -> Result<(), String> {
    if vmm != 0 { return Err("virtual or unknown processor".into()); }
    if arm != 1 { return Err("no native arm64".into()); }
    let family = model.trim_end_matches(|c: char| c.is_ascii_digit() || c == ',');
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !matches!(family, "Mac" | "MacBookPro" | "MacBookAir" | "Macmini" | "iMac") ||
        !model[family.len()..].split_once(',').is_some_and(|(a, b)| digits(a) && digits(b)) { return Err("unknown Mac model".into()); }
    if !power || !smc { return Err("missing power or system management controller".into()); }
    Ok(())
}

/// The ability to host a VM (kern.hv_support) says nothing about being a guest.
fn guest() -> Option<String> {
    fn probe() -> Result<(), String> {
        let mut buf = [0; 128];
        let model = CStr::from_bytes_with_nul(read(c"hw.model", &mut buf)?).ok().and_then(|s| s.to_str().ok()).ok_or("invalid hw.model")?;
        check(number(c"kern.hv_vmm_present")?, number(c"hw.optional.arm64")?, model, service(c"ApplePMGR"), service(c"AppleSMC"))
    }
    probe().err()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signals() {
        for model in ["Mac17,2", "MacBookAir10,1", "iMac21,1"] { assert!(check(0, 1, model, true, true).is_ok()); }
        for (vmm, arm, model, power, smc) in [
            (1, 1, "Mac17,2", true, true), (-1, 1, "Mac17,2", true, true), (0, 0, "Mac17,2", true, true),
            (0, 1, "VirtualMac2,1", true, true), (0, 1, "", true, true), (0, 1, "Mac17,2", false, true), (0, 1, "Mac17,2", true, false),
            (0, 1, "Mac", true, true), (0, 1, "Mac17,", true, true), (0, 1, "Mac17,2,1", true, true),
        ] { assert!(check(vmm, arm, model, power, smc).is_err()); }
    }
    #[test]
    fn unknown() {
        assert!(number(c"hw.tinydroid_missing").is_err());
        assert!(number(c"hw.model").is_err());
        assert!(!service(c"TinyDroidMissingService"));
    }
}
