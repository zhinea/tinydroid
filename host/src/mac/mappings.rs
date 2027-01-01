//! Load both file-backed and synthetic ARM64 programs through the real Darwin file system.
use tinydroid_core::{a64::{cpu::Stop, elfw, hle, proc::{self, Ctx}}, vfs::*, vm::{Host, Trap, Vm}};
struct Clock;
impl Host for Clock {
    fn now(&self) -> u64 { 1 }
    fn wall_ms(&self) -> i64 { 0 }
    fn random(&mut self, b: &mut [u8]) { b.fill(42); }
    fn log(&mut self, _: i32, _: &str, _: &str) {}
}

#[test]
fn elf_and_syscalls() {
    let _alone = crate::ahead::tests::ALONE.lock();
    let t = std::env::temp_dir().join(format!("tinydroid-elf-{}", std::process::id()));
    std::fs::create_dir(&t).unwrap();
    let mut fs = super::fs::HostFs::new("/", t.to_str().unwrap());
    let path = "/data/local/tmp/native";
    // svc #0; str x1, [x0]. Drive each call through the interpreter and scheduler.
    let text = [0xd4000001u32, 0xf9000001].into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>();
    let mut elf = elfw::build(None, &[], &[], &text, &[17], None);
    let data = 64 + 56;
    elf[data + 40..data + 48].copy_from_slice(&8192u64.to_le_bytes());
    let h = fs.open(path, 2 | O_CREAT, 0o600).unwrap();
    fs.write(h, 0, &elf).unwrap();
    fs.close(h);
    let mut vm = Vm::new(Box::new(Clock));
    vm.ext.files = Files::new(Box::new(Named::new(Box::new(fs))));
    let apk = "/data/app/test-1/base.apk";
    vm.ext.files.fs.name(apk, path);
    let fd = vm.ext.files.open(path, 0, 0).unwrap();
    assert_eq!(proc::mmap(&mut vm, 0, 4096, 3, 1, fd, 0), Err(EACCES));
    vm.ext.files.close(fd).unwrap();
    let fd = vm.ext.files.open(apk, 0, 0).unwrap();
    assert_eq!(proc::mmap(&mut vm, 0, 4096, 3, 1, fd, 0), Err(EACCES));
    let zip = proc::mmap(&mut vm, 0, 4096, 1, 1, fd, 0).unwrap();
    vm.ext.files.close(fd).unwrap();
    let pages = vm.ext.files.fs.pages().unwrap();
    assert_eq!(pages.protect(zip, 4096, 3), Err(EACCES));
    assert_eq!(pages.check(zip, 4096, 1), Ok(()));
    assert_eq!(pages.check(zip, 1, 2), Err(zip));
    tinydroid_core::a64::child::unmap(&mut vm, zip, 4096);
    let id = vm.new_thread("main");
    vm.cur = vm.thread(id);
    vm.ext.files.synth.insert("/system/bin/test".into(), std::rc::Rc::new(elf.clone()));
    for name in [path, "/system/bin/test"] {
        let (cpu, _) = proc::image(&mut vm, name, &[], &[], None).unwrap();
        let (pc, sp) = (cpu.pc, cpu.sp);
        let m = cpu.memory.clone().unwrap();
        assert!(std::rc::Rc::ptr_eq(&m, &vm.ext.files.fs.pages().unwrap()));
        assert_eq!(m.check(pc, 4, 5), Ok(()));
        assert_eq!(m.check(pc, 4, 2), Err(pc));
        assert_eq!(m.check(sp, 8, 4), Err(sp));
        let rw = (pc & !4095) + 4096;
        assert_eq!(m.check(rw, 8192, 3), Ok(()));
        let mut b = [1; 8192];
        m.read(rw, &mut b).unwrap();
        assert_eq!(b[96], 17);
        assert!(b[97..].iter().all(|&x| x == 0));
        vm.proc().ctx.insert(id, Box::new(Ctx::new(cpu, id)));
        let svc = |vm: &mut Vm, nr, args: [u64; 6]| {
            let c = vm.ctx().unwrap();
            c.cpu.pc = pc;
            c.cpu.x[8] = nr;
            c.cpu.x[..6].copy_from_slice(&args);
            assert!(matches!(proc::pump(vm, 1), Err(Trap::Yield)));
            assert_eq!(c.cpu.pc, pc + 4);
            c.cpu.x[0] as i64
        };
        let a = svc(&mut vm, 222, [0, 8192, 3, 0x22, u64::MAX, 0]) as u64;
        assert_eq!(m.check(a, 8192, 3), Ok(()));
        let store = |vm: &mut Vm, at| {
            let cpu = &mut vm.ctx().unwrap().cpu;
            cpu.pc = pc + 4;
            cpu.x[0] = at;
            cpu.x[1] = 42;
            cpu.run(1).0
        };
        assert_eq!(store(&mut vm, a), Stop::Budget);
        assert_eq!(svc(&mut vm, 226, [a + 4096, 4096, 5, 0, 0, 0]), 0);
        assert_eq!(m.check(a + 4096, 1, 4), Ok(()));
        assert_eq!(store(&mut vm, a + 4092), Stop::Fault(a + 4096));
        assert_eq!(svc(&mut vm, 63, [0, a + 4092, 8, 0, 0, 0]), -14);
        assert_eq!(svc(&mut vm, 65, [0, u64::MAX, 2, 0, 0, 0]), -14);
        assert_eq!(svc(&mut vm, 215, [a + 1, 4096, 0, 0, 0, 0]), -22);
        assert_eq!(svc(&mut vm, 215, [a + 4096, 4096, 0, 0, 0, 0]), 0);
        assert_eq!(svc(&mut vm, 226, [a, 8192, 1, 0, 0, 0]), -12);
        assert_eq!(m.check(a, 4096, 3), Ok(()));
        assert_eq!(svc(&mut vm, 216, [a, 4096, 8192, 0, 0, 0]), a as i64);
        m.read(a, &mut b).unwrap();
        assert_eq!(b[0], 42);
        assert!(b[1..].iter().all(|&x| x == 0));
        assert_eq!(svc(&mut vm, 233, [a, 4096, 4, 0, 0, 0]), 0);
        m.read(a, &mut b[..1]).unwrap();
        assert_eq!(b[0], 0);
        assert_eq!(svc(&mut vm, 215, [a, 8192, 0, 0, 0, 0]), 0);
        assert_eq!(store(&mut vm, a), Stop::Fault(a));
    }
    elf[data + 40..data + 48].copy_from_slice(&u64::MAX.to_le_bytes());
    vm.ext.files.synth.insert("/system/bin/bad".into(), std::rc::Rc::new(elf));
    assert!(proc::image(&mut vm, "/system/bin/bad", &[], &[], None).is_err());
    // A one-instruction interpreter fixture returns to the runtime. No Android libraries are needed.
    let linker = elfw::build(None, &[], &[], &hle::hlt(0).to_le_bytes(), &[], None);
    vm.ext.files.synth.insert("/system/bin/linker64".into(), std::rc::Rc::new(linker));
    proc::start(&mut vm).unwrap();
    let c = vm.ctx().unwrap();
    let m = c.cpu.memory.clone().unwrap();
    let p = vm.proc();
    assert_eq!(m.check(p.stubs, 8, 5), Ok(()));
    assert_eq!(m.check(p.sigret, 8, 2), Err(p.sigret));
    let mut ptr = [0; 8];
    m.read(p.env, &mut ptr).unwrap();
    assert_eq!(u64::from_le_bytes(ptr), p.table);
    assert_eq!(m.check(p.table, 8, 4), Err(p.table));
    let b = hle::g_alloc(64, 16);
    assert_ne!(b, 0);
    m.write(b, &[1; 64]).unwrap();
    c.cpu.x[1] = b;
    assert!(matches!(hle::get(hle::id("NewStringUTF").unwrap())(&mut vm, c), Err(Trap::New(..))));
    hle::g_free(b);
    assert_eq!(m.check(b, 1, 1), Err(b));
    std::fs::remove_dir_all(t).unwrap();
}

#[test]
#[ignore = "requires an installed Android NDK for macOS"]
fn ndk_pie() {
    let _alone = crate::ahead::tests::ALONE.lock();
    let ndk = std::path::PathBuf::from(std::env::var_os("ANDROID_NDK_HOME").expect("set ANDROID_NDK_HOME"));
    let clang = ndk.join("toolchains/llvm/prebuilt/darwin-x86_64/bin/aarch64-linux-android30-clang");
    let t = std::env::temp_dir().join(format!("tinydroid-ndk-{}", std::process::id()));
    std::fs::create_dir(&t).unwrap();
    let fs = super::fs::HostFs::new("/", t.to_str().unwrap());
    let path = "/data/local/tmp/probe";
    let status = std::process::Command::new(clang).args(["-nostdlib", "-fpie", "-pie", "-Wl,--no-dynamic-linker", "-Wl,-e,_start"])
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/src/mac/probe.S")).arg("-o").arg(t.join(&path[1..])).status().unwrap();
    assert!(status.success());
    let mut vm = Vm::new(Box::new(Clock));
    vm.ext.files = Files::new(Box::new(Named::new(Box::new(fs))));
    let tid = vm.new_thread("main");
    vm.cur = vm.thread(tid);
    let (cpu, _) = proc::image(&mut vm, path, &[], &[], None).unwrap();
    vm.proc().ctx.insert(tid, Box::new(Ctx::new(cpu, tid)));
    assert!(matches!(proc::pump(&mut vm, 1000), Err(Trap::Yield)));
    let cpu = &vm.ctx().unwrap().cpu;
    assert_eq!(cpu.x[0], 42);
    assert_eq!(cpu.memory.as_ref().unwrap().check(cpu.x[19], 1, 1), Err(cpu.x[19]));
    std::fs::remove_dir_all(t).unwrap();
}

#[test]
#[ignore = "measures the process footprint; run alone"]
fn mapping_cost() {
    let mut fs = super::fs::HostFs::new("/", "/");
    let pages = fs.pages().unwrap();
    let n = 64 << 20;
    let start = super::shown().0;
    let a = pages.map(0, n, 3, &[]).unwrap();
    for i in (0..n).step_by(4096) { pages.write(a + i as u64, &[42]).unwrap(); }
    let full = super::shown().0;
    let t = std::time::Instant::now();
    pages.unmap(a, n).unwrap();
    let after = super::shown().0;
    let b = pages.map(a, n, 3, &[]).unwrap();
    let elapsed = t.elapsed();
    let reused = super::shown().0;
    let mut x = [1];
    for i in (0..n).step_by(4096) { pages.read(b + i as u64, &mut x).unwrap(); assert_eq!(x, [0]); }
    println!("64 MiB footprint KiB: {start} -> {full} -> {after} -> {reused}, unmap and reuse: {elapsed:?}");
}

#[test]
fn neighbours_and_file_views() {
    let _alone = crate::ahead::tests::ALONE.lock();
    let t = std::env::temp_dir().join(format!("tinydroid-views-{}", std::process::id()));
    std::fs::create_dir(&t).unwrap();
    let mut f = super::fs::HostFs::new("/", t.to_str().unwrap());
    let m = f.pages().unwrap();
    let a = m.map(0, 49152, 3, &[42; 49152]).unwrap();
    m.discard(a + 4096, 40960).unwrap();
    for i in 0..12 {
        let mut b = [0];
        m.read(a + i * 4096, &mut b).unwrap();
        assert_eq!(b, [if i == 0 || i == 11 { 42 } else { 0 }]);
    }
    m.unmap(a + 4096, 45056).unwrap();
    let mut b = [0];
    m.read(a, &mut b).unwrap();
    assert_eq!(b, [42]);
    m.unmap(a, 4096).unwrap();
    m.map(a, 4096, 3, &[]).unwrap();
    m.read(a, &mut b).unwrap();
    assert_eq!(b, [0]);
    let path = "/data/local/tmp/view";
    let fd = f.open(path, O_CREAT | 2, 0o600).unwrap();
    f.truncate(fd, 131072).unwrap();
    let p = f.mmap(0, 12288, 3, 1, Some(fd), 4096).unwrap();
    let q = f.mmap(0, 8192, 1, 1, Some(fd), 8192).unwrap();
    let v = f.mmap(0, 65536, 3, 2, Some(fd), 8192).unwrap();
    assert_eq!(m.protect(q, 4096, 3), Err(EACCES));
    m.write(p + 4096, &[77]).unwrap();
    m.read(q, &mut b).unwrap();
    assert_eq!(b, [77]);
    m.write(v, &[55]).unwrap();
    f.msync(p, 12288);
    f.read(fd, 8192, &mut b).unwrap();
    assert_eq!(b, [77]);
    m.protect(p + 4096, 4096, 1).unwrap();
    assert_eq!(m.write(p + 4095, &[1, 2]), Err(p + 4096));
    f.truncate(fd, 8192).unwrap();
    assert_eq!(m.check(q, 1, 1), Err(q));
    assert_eq!(m.check(v, 1, 1), Err(v));
    f.write(fd, 8192, &[19]).unwrap();
    m.read(q, &mut b).unwrap();
    assert_eq!(b, [19]);
    m.unmap(p + 4096, 4096).unwrap();
    assert_eq!(m.check(p + 4096, 1, 1), Err(p + 4096));
    m.write(p, &[35]).unwrap();
    let h = f.open(path, O_TRUNC | 2, 0).unwrap();
    assert_eq!(m.check(p, 1, 1), Err(p));
    f.close(h);
    f.close(fd);
    for (a, n) in [(p, 12288), (q, 8192), (v, 65536)] { m.unmap(a, n).unwrap(); }
    assert!(!m.has_views());
    std::fs::remove_dir_all(t).unwrap();
}
