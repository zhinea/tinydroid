//! The macOS native window: a Swift helper (tools/TinyDroidWindow.swift) that shows the front in an NSWindow.
pub fn spawn(port: u16) -> Result<std::process::Child, String> {
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())).ok_or("cannot find the program")?;
    let bin = exe.join("TinyDroidWindow");
    if !bin.exists() {
        let src = match std::env::var("TINYDROID_WINDOW_SRC") {
            Ok(s) if !s.is_empty() => s,
            _ => find_src().ok_or("tools/TinyDroidWindow.swift: not found (place TinyDroidWindow next to tinydroid, or set TINYDROID_WINDOW_SRC)")?,
        };
        let st = std::process::Command::new("swiftc").arg(&src).arg("-o").arg(&bin).status().map_err(|e| format!("swiftc: {e}"))?;
        if !st.success() { return Err(format!("swiftc failed for {src}")); }
    }
    let mut c = std::process::Command::new(&bin);
    c.env("TINYDROID_WINDOW_PORT", port.to_string());
    c.stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    c.spawn().map_err(|e| format!("TinyDroidWindow: {e}"))
}
fn find_src() -> Option<String> {
    if let Ok(p) = std::env::var("TINYDROID_WINDOW_SRC") { if !p.is_empty() { return Some(p); } }
    let exe = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf()))?;
    for d in exe.ancestors() { let p = d.join("tools/TinyDroidWindow.swift"); if p.exists() { return p.to_str().map(|s| s.to_string()); } }
    None
}
