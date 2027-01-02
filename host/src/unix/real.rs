//! What Linux says about the computer (crate::real).
use std::path::Path;

/// The parts of the computer, a folder for each
const BUS: &str = "/sys/bus/pci/devices";

/// Is this program kept apart from the rest of the computer, in a container?
pub fn apart() -> Option<String> {
    // the first ones of all, which the kernel itself makes, always have these numbers (include/uapi/linux/nsfs.h). Whoever starts a container makes others
    for (n, first) in [("pid", "pid:[4026531836]"), ("cgroup", "cgroup:[4026531835]")] {
        if let Ok(l) = std::fs::read_link(format!("/proc/self/ns/{n}")) { if l != Path::new(first) { return Some(format!("container, {}", l.display())); } }
    }
    // those that share them with the computer leave a note
    ["/.dockerenv", "/run/.containerenv", "/run/systemd/container"].iter().find(|f| Path::new(f).exists()).map(|f| format!("container, {f}"))
}
/// Does one of these stand on the case of the computer?
pub fn case(names: &[&str]) -> bool { std::fs::read_to_string("/sys/class/dmi/id/chassis_asset_tag").is_ok_and(|t| names.contains(&t.trim())) }
/// Not every computer with such a processor has a bus for parts, so where there is none nothing follows from it
#[cfg(not(target_arch = "x86_64"))]
pub fn guest() -> Option<String> { ["/proc/device-tree/hypervisor", "/sys/hypervisor/type", "/sys/bus/vmbus"].iter().find(|f| Path::new(f).exists()).map(|f| format!("virtual machine, {f}")) }
/// What does the processor say? And every PC has parts: where there are none, the kernel is a program like others. (But a computer may keep it to itself what it has)
#[cfg(target_arch = "x86_64")]
pub fn guest() -> Option<String> {
    let none = || match std::fs::read_dir(BUS) { Ok(mut l) => l.next().is_none(), Err(e) => e.kind() == std::io::ErrorKind::NotFound };
    crate::real::played(|l| { let r = std::arch::x86_64::__cpuid(l); [r.eax, r.ebx, r.ecx, r.edx] }, false).or_else(|| none().then(|| "no parts".into()))
}
/// The parts on the bus
pub fn parts() -> Vec<[u16; 4]> {
    let two = |t: &str, k: &str| { let (a, b) = t.lines().find_map(|l| l.strip_prefix(k))?.split_once(':')?; Some([u16::from_str_radix(a, 16).ok()?, u16::from_str_radix(b, 16).ok()?]) };
    std::fs::read_dir(BUS).into_iter().flatten().flatten().filter_map(|d| {
        let t = std::fs::read_to_string(d.path().join("uevent")).ok()?;
        let ([a, b], [c, d]) = (two(&t, "PCI_ID=")?, two(&t, "PCI_SUBSYS_ID=").unwrap_or_default());
        Some([a, b, c, d])
    }).collect()
}
