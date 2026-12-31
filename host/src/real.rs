//! A device needs a computer (one.rs), and a real one. Two systems on one computer know nothing of each other: what runs in a virtual machine cannot see whether there is a device outside, or in the machine beside it, so
//! each of them would get a claim of its own. A container hides from its programs what else runs. So a device starts in none of them, and not where a program plays the processor either.
//! This does not go by names. Whoever makes a virtual machine can give it those of any computer, and decides whether it says that it is one. But it has no body: every processor that can run this program has a
//! thermometer and says so, and where there is nothing to measure there is none. And the parts on the bus of a computer were made by somebody who sells parts.
#[cfg(not(target_vendor = "apple"))]
use crate::os::real as its;

/// Why there is no computer for a device here; None: there is one. In a few words of English: if this should ever be wrong about a real computer, somebody has to find out why
#[cfg(not(target_vendor = "apple"))]
pub fn not() -> Option<String> { its::apart().or_else(|| guest().filter(|_| !tests())) }
/// The tests of this project run on computers of GitHub, and those are virtual ones of Microsoft and Amazon, with this on their case. What is built for the tests starts there; what people get, in no virtual machine at all
#[cfg(not(target_vendor = "apple"))]
pub fn tests() -> bool { cfg!(feature = "github") && std::env::var_os("GITHUB_ACTIONS").is_some() && its::case(&["7783-7084-3265-9085-8269-3286-77", "Amazon EC2"]) }
/// Is this a virtual machine?
#[cfg(not(target_vendor = "apple"))]
pub fn guest() -> Option<String> { its::guest().or_else(|| parts(&its::parts())) }

/// Does somebody only play this processor? `ask`: what it says about itself when it is asked for that number (CPUID: eax, ebx, ecx, edx). `windows`: it is Windows that runs on it
pub fn played(ask: impl Fn(u32) -> [u32; 4], windows: bool) -> Option<String> {
    let text = |v: [u32; 3]| v.iter().flat_map(|x| x.to_le_bytes()).filter(u8::is_ascii_graphic).map(char::from).collect::<String>();
    let [most, b, c, d] = ask(0);
    // it says so itself. But Windows is on top of its own hypervisor on many computers, as the first one there, and that is no virtual machine: it alone may make others
    if ask(1)[2] >> 31 != 0 {
        let [_, b, c, d] = ask(0x4000_0000);
        if !(windows && first(ask(0x4000_0001)[0], ask(0x4000_0003)[1])) { return Some(format!("virtual processor, {}", text([b, c, d]))); }
    }
    // Intel and those who follow it have the thermometer in one place, AMD and Hygon in another. A virtual machine that has a hypervisor of its own, in which Windows is the first one, too, gets no further than here
    let warm = most >= 6 && ask(6)[0] & 1 != 0 || ask(0x8000_0000)[0] >= 0x8000_0007 && ask(0x8000_0007)[3] & 1 != 0;
    (!warm).then(|| format!("processor without a thermometer, {}", text([b, d, c])))
}
/// Hyper-V, and whoever this is may make virtual machines there: Hv#1 and CreatePartitions in Microsoft's Hypervisor Top Level Functional Specification ("Feature and Interface Discovery")
pub fn first(name: u32, may: u32) -> bool { name == u32::from_le_bytes(*b"Hv#1") && may & 1 != 0 }

/// Is there a part that only a virtual machine has? Each one: who made it and what it is, and the same of the card on which it sits (numbers of the PCI ID Repository). These are Red Hat, for QEMU and for virtio, which
/// others take as well; VMware; VirtualBox; Parallels
fn parts(l: &[[u16; 4]]) -> Option<String> {
    let odd = |m: u16| matches!(m, 0x1af4 | 0x1b36 | 0x15ad | 0x80ee | 0x1ab8);
    l.iter().find(|p| odd(p[0]) || odd(p[2])).map(|p| format!("virtual part, {:04x}:{:04x}", p[0], p[1]))
}
/// These numbers out of what Windows calls a part: PCI\VEN_8086&DEV_1904&SUBSYS_505317AA&REV_08\3&11583659&0&00
#[cfg(any(windows, test))]
pub fn part(s: &str) -> Option<[u16; 4]> {
    let n = |k: &str, on: usize| { let i = s.find(k)? + k.len() + on; u16::from_str_radix(s.get(i..i + 4)?, 16).ok() };
    Some([n("VEN_", 0)?, n("DEV_", 0)?, n("SUBSYS_", 4).unwrap_or(0), n("SUBSYS_", 0).unwrap_or(0)])
}

#[cfg(test)]
mod tests {
    use super::*;
    /// What real computers and virtual ones say. The numbers are theirs: from this program on some of them, and from the collection of InstLatx64
    #[test]
    fn processors() {
        // who made it; what it can do; 6; the name of the hypervisor, its kind, what one may do there; 8000_0007
        struct C(&'static str, u32, u32, &'static str, &'static str, u32, u32);
        let is = |c: &C, windows| {
            let n = |s: &str, k: usize| s.as_bytes().get(k..k + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
            played(|l| match l {
                0 => [0x16, n(c.0, 0), n(c.0, 8), n(c.0, 4)],
                1 => [0, 0, c.1, 0],
                6 => [c.2, 0, 0, 0],
                0x4000_0000 => [0, n(c.3, 0), n(c.3, 4), n(c.3, 8)],
                0x4000_0001 => [n(c.4, 0), 0, 0, 0],
                0x4000_0003 => [0, c.5, 0, 0],
                0x8000_0000 => [0x8000_0008, 0, 0, 0],
                0x8000_0007 => [0, 0, 0, c.6],
                _ => [0; 4],
            }, windows)
        };
        const HV: &str = "Microsoft Hv";
        for (what, c, linux, windows) in [
            ("Intel", C("GenuineIntel", 0x7ffa_fbbf, 0x27f7, "", "", 0, 0x100), true, true),
            ("AMD", C("AuthenticAMD", 0x7ed8_320b, 4, "", "", 0, 0x6799), true, true),
            ("Windows on top of its hypervisor, Intel", C("GenuineIntel", 0xfefa_3203, 0x71, HV, "Hv#1", 0x2b_b9ff, 0x100), false, true),
            ("the same, AMD", C("AuthenticAMD", 0xfed8_3203, 0, HV, "Hv#1", 0x2b_b9ff, 0x789), false, true),
            ("a machine of Hyper-V", C("AuthenticAMD", 0xfefa_3203, 0, HV, "Hv#1", 0x3b_8030, 0x100), false, false),
            ("one that has Hyper-V in it", C("GenuineIntel", 0xfefa_3203, 0, HV, "Hv#1", 0x2b_b9ff, 0x100), false, false),
            ("KVM", C("GenuineIntel", 0xfefa_3203, 4, "KVMKVMKVM\0\0\0", "", 0, 0x100), false, false),
            ("KVM that does not say so", C("GenuineIntel", 0x7efa_3203, 4, "", "", 0, 0x100), false, false),
            ("KVM that says it is Hyper-V", C("GenuineIntel", 0xfefa_3203, 4, HV, "Hv#1", 0x30, 0x100), false, false),
            ("VMware with a thermometer", C("GenuineIntel", 0xfefa_3203, 0x77, "VMwareVMware", "", 0, 0x100), false, false),
            ("a Mac in a Mac", C("GenuineIntel", 0xfefa_7a37, 4, "AKNAAKNAAKNA", "", 0, 0), false, false),
            ("QEMU without KVM", C("AuthenticAMD", 0xfffa_320b, 4, "TCGTCGTCGTCG", "", 0, 0), false, false),
            ("Apple's translator", C("VirtualApple", 0x0298_2203, 0, "", "", 0, 0), false, false),
        ] {
            assert_eq!((is(&c, false).is_none(), is(&c, true).is_none()), (linux, windows), "{what}");
        }
        assert_eq!(is(&C("GenuineIntel", 0xfefa_3203, 4, "KVMKVMKVM\0\0\0", "", 0, 0), false).as_deref(), Some("virtual processor, KVMKVMKVM"));
        assert_eq!(is(&C("VirtualApple", 0, 0, "", "", 0, 0), false).as_deref(), Some("processor without a thermometer, VirtualApple"));
        // an old one that does not even have these places
        assert!(played(|l| if l == 0 { [2, 0, 0, 0] } else if l == 0x8000_0000 { [0x8000_0004, 0, 0, 0] } else { [!0 >> 1; 4] }, true).is_some());
    }
    #[test]
    fn on_the_bus() {
        let real = [[0x8086, 0x1904, 0x17aa, 0x5053], [0x10ec, 0x522a, 0x17aa, 0x5053], [0x8086, 0x24f3, 0x8086, 0x1130]];
        assert_eq!(parts(&real), None);
        for (p, what) in [([0x15ad, 0x0740, 0x15ad, 0x0740], "15ad:0740"), ([0x8086, 0x29c0, 0x1af4, 0x1100], "8086:29c0"), ([0x80ee, 0xbeef, 0, 0], "80ee:beef"), ([0x1ab8, 0x4005, 0x1ab8, 0x0400], "1ab8:4005")] {
            assert_eq!(parts(&[real[0], p]), Some(format!("virtual part, {what}")));
        }
        assert_eq!(parts(&[]), None);
        assert_eq!(part("PCI\\VEN_8086&DEV_1904&SUBSYS_505317AA&REV_08\\3&11583659&0&00"), Some(real[0]));
        assert_eq!(part("PCI\\VEN_15AD&DEV_0740").as_ref().map(|p| parts(&[*p]).is_some()), Some(true));
        assert_eq!((part(""), part("PCI\\VEN_80")), (None, None));
    }
}

#[cfg(target_vendor = "apple")]
pub fn not() -> Option<String> {
    for key in [c"sysctl.proc_translated", c"kern.hv_vmm_present"] {
        let mut flag = 0i32;
        let mut len = std::mem::size_of_val(&flag);
        if unsafe { libc::sysctlbyname(key.as_ptr(), (&mut flag as *mut i32).cast(), &mut len, std::ptr::null_mut(), 0) } == 0 && flag != 0 {
            return Some(key.to_string_lossy().into_owned());
        }
    }
    #[cfg(target_arch = "x86_64")]
    return played(|l| { let r = std::arch::x86_64::__cpuid(l); [r.eax, r.ebx, r.ecx, r.edx] }, false);
    #[cfg(not(target_arch = "x86_64"))]
    None
}
