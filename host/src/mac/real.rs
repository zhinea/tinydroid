//! What macOS says about the computer (crate::real).

/// A whole number the kernel keeps under this name, if it has one. The name ends in a zero byte.
fn num(name: &[u8]) -> Option<i64> {
    let mut v: i64 = 0;
    let mut n = std::mem::size_of::<i64>() as libc::size_t;
    // the kernel writes four bytes or eight and sets n to how many; v starts at zero, so the low ones are the answer
    let r = unsafe { libc::sysctlbyname(name.as_ptr().cast(), (&mut v as *mut i64).cast(), &mut n, std::ptr::null_mut(), 0) };
    (r == 0).then_some(v)
}
/// A word the kernel keeps under this name.
fn word(name: &[u8]) -> Option<String> {
    let mut n: libc::size_t = 0;
    if unsafe { libc::sysctlbyname(name.as_ptr().cast(), std::ptr::null_mut(), &mut n, std::ptr::null_mut(), 0) } != 0 || n == 0 { return None; }
    let mut b = vec![0u8; n];
    if unsafe { libc::sysctlbyname(name.as_ptr().cast(), b.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) } != 0 { return None; }
    if b.get(n.wrapping_sub(1)) == Some(&0) { b.truncate(n - 1); } else { b.truncate(n); }
    String::from_utf8(b).ok()
}

/// There are no containers here
pub fn apart() -> Option<String> { None }
/// (no test starts a device on macOS)
pub fn case(_: &[&str]) -> bool { false }
pub fn guest() -> Option<String> {
    if num(b"kern.hv_vmm_present\0").is_some_and(|n| n != 0) { return Some("virtual machine".into()); }
    #[cfg(target_arch = "x86_64")]
    if let Some(e) = crate::real::played(|l| { let r = std::arch::x86_64::__cpuid(l); [r.eax, r.ebx, r.ecx, r.edx] }, false) { return Some(e); }
    word(b"machdep.cpu.brand_string\0").filter(|b| ["VirtualApple", "VMware", "QEMU", "KVM"].iter().any(|w| b.contains(w))).map(|b| format!("virtual processor, {b}"))
}
pub fn parts() -> Vec<[u16; 4]> { vec![] }

#[cfg(test)]
mod tests {
    /// The Macs of GitHub are virtual ones. (On any other this says nothing)
    #[test]
    fn a_virtual_mac() { if std::env::var_os("GITHUB_ACTIONS").is_some() { assert!(super::guest().is_some()); } }
}
