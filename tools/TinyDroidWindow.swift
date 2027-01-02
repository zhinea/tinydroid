import AppKit
import AVFoundation
import Accelerate
import IOSurface

// The link between the device and this window: a stream of messages of one byte for the kind, four for the length, and the rest.
// Writing and reading are on queues of their own, so neither waits for the other.
final class Link {
    let fd: Int32
    private static let writeQ = DispatchQueue(label: "tinydroid.link.write")
    private static let readQ = DispatchQueue(label: "tinydroid.link.read")
    init(fd: Int32) { self.fd = fd }

    func send(_ kind: UInt8, _ data: Data) {
        var packet = Data(capacity: 5 + data.count)
        packet.append(kind)
        let n = UInt32(data.count)
        packet.append(UInt8(n & 255)); packet.append(UInt8((n >> 8) & 255)); packet.append(UInt8((n >> 16) & 255)); packet.append(UInt8((n >> 24) & 255))
        packet.append(data)
        let fd = self.fd
        Link.writeQ.async { Link.writeAll(fd, packet) }
    }
    func send(_ text: String) { send(1, Data(text.utf8)) }

    private static func writeAll(_ fd: Int32, _ data: Data) {
        data.withUnsafeBytes { raw in
            guard let base = raw.baseAddress else { return }
            var off = 0
            while off < raw.count {
                let n = Darwin.write(fd, base + off, raw.count - off)
                if n > 0 { off += n; continue }
                if n < 0 && errno == EINTR { continue }
                return
            }
        }
    }
    private static func readFull(_ fd: Int32, _ buf: UnsafeMutablePointer<UInt8>, _ n: Int) -> Bool {
        var off = 0
        while off < n {
            let r = Darwin.read(fd, buf + off, n - off)
            if r > 0 { off += r; continue }
            if r < 0 && errno == EINTR { continue }
            return false
        }
        return true
    }
    func start(onMessage: @escaping (UInt8, Data) -> Void, onClose: @escaping () -> Void) {
        let fd = self.fd
        Link.readQ.async {
            while true {
                var head = [UInt8](repeating: 0, count: 5)
                let ok = head.withUnsafeMutableBufferPointer { b in Link.readFull(fd, b.baseAddress!, 5) }
                if !ok { break }
                let kind = head[0]
                let n = Int(UInt32(head[1]) | UInt32(head[2]) << 8 | UInt32(head[3]) << 16 | UInt32(head[4]) << 24)
                if n > 1 << 20 { break }
                var payload = Data(count: n)
                if n > 0 {
                    let ok2 = payload.withUnsafeMutableBytes { raw in Link.readFull(fd, raw.bindMemory(to: UInt8.self).baseAddress!, n) }
                    if !ok2 { break }
                }
                let k = kind, p = payload
                DispatchQueue.main.async { onMessage(k, p) }
            }
            DispatchQueue.main.async { onClose() }
        }
    }
}

final class Screen: NSView, NSWindowDelegate, NSApplicationDelegate {
    var link: Link?
    // The picture lies in memory that the window server reads itself, so nobody makes a copy of it. While it shows one surface the next picture goes into another.
    // `old`: the part of a surface that has changed since it was the one in front
    struct Sheet { let s: IOSurface; var old: NSRect }
    var sheets: [Sheet] = []
    var front = -1
    var size = NSSize.zero
    var shared: UnsafeMutableRawPointer?
    var sharedMapped = false
    let sharedSize = 16 << 20
    private func mapShared() -> UnsafeMutableRawPointer? {
        guard let s = ProcessInfo.processInfo.environment["TINYDROID_FRAME_FD"], let fd = Int32(s), fd >= 0 else { return nil }
        var info = stat()
        guard fstat(fd, &info) == 0, info.st_uid == geteuid(), info.st_mode & 0o077 == 0,
              info.st_mode & S_IFMT == S_IFREG, info.st_size == sharedSize else { return nil }
        let p = mmap(nil, sharedSize, PROT_READ, MAP_SHARED, fd, 0)
        return p == MAP_FAILED ? nil : p
    }
    override init(frame: NSRect) {
        super.init(frame: frame)
        shared = mapShared()
        sharedMapped = shared != nil
        let l = CALayer()
        l.backgroundColor = .black
        l.isOpaque = true
        l.contentsGravity = .resizeAspect
        layer = l
        wantsLayer = true
    }
    required init?(coder: NSCoder) { fatalError("not used") }
    deinit { if sharedMapped, let p = shared { munmap(p, sharedSize) } }
    var audio: AVAudioEngine?, player: AVAudioPlayerNode?, format: AVAudioFormat?
    var queued = 0
    var isFull = false
    var closing = false
    var quitting = false
    override var acceptsFirstResponder: Bool { true }
    override var isFlipped: Bool { true }
    var area: NSRect {
        guard front >= 0 else { return .zero }
        let scale = min(bounds.width / size.width, bounds.height / size.height)
        let w = size.width * scale, h = size.height * scale
        return NSRect(x: (bounds.width - w) / 2, y: (bounds.height - h) / 2, width: w, height: h)
    }
    static func shapeSize(_ w: Int, _ h: Int, from old: (Int, Int), content: NSSize, room: NSSize) -> NSSize {
        guard w > 0, h > 0, room.width > 0, room.height > 0 else { return content }
        // Keep the same scale when the device turns; on the first frame the current height says how tall it may be.
        let zoom = old.0 > 0 && old.1 > 0 ? min(content.width / CGFloat(old.0), content.height / CGFloat(old.1)) : content.height / CGFloat(h)
        let k = min(zoom, room.width * 0.9 / CGFloat(w), room.height * 0.85 / CGFloat(h))
        return NSSize(width: max(1, (CGFloat(w) * k).rounded()), height: max(1, (CGFloat(h) * k).rounded()))
    }
    func shape(_ w: Int, _ h: Int, from old: (Int, Int)) {
        guard let window else { return }
        let room = (window.screen ?? NSScreen.main)?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900)
        let size = Screen.shapeSize(w, h, from: old, content: window.contentRect(forFrameRect: window.frame).size, room: room.size)
        let before = window.frame
        window.setContentSize(size)
        window.contentAspectRatio = NSSize(width: w, height: h)
        // Around the same center, as far as the screen allows
        let after = window.frame
        let x = min(max(before.midX - after.width / 2, room.minX), room.maxX - after.width)
        let y = min(max(before.midY - after.height / 2, room.minY), room.maxY - after.height)
        window.setFrameOrigin(NSPoint(x: x, y: y))
    }
    // A surface that can be written to, with everything in it that the one in front has. There are two: the window server may still read the one that is not in front, and then this waits a moment for it instead of taking another few megabytes.
    func back() -> Int? {
        var i = sheets.indices.first { $0 != front && !sheets[$0].s.isInUse }
        if i == nil {
            if sheets.count < 2 {
                guard let s = IOSurface(properties: [.width: Int(size.width), .height: Int(size.height), .bytesPerElement: 4, .pixelFormat: kCVPixelFormatType_32BGRA]) else { return nil }
                sheets.append(Sheet(s: s, old: NSRect(origin: .zero, size: size)))
                i = sheets.count - 1
            } else if let k = sheets.indices.first(where: { $0 != front }) {
                var spins = 0
                while sheets[k].s.isInUse && spins < 500 { usleep(200); spins += 1 }
                i = k
            }
        }
        guard let i else { return nil }
        let to = sheets[i].s, r = sheets[i].old
        to.lock(options: [], seed: nil)
        if front >= 0, !r.isEmpty {
            let from = sheets[front].s
            from.lock(options: .readOnly, seed: nil)
            for y in Int(r.minY)..<Int(r.maxY) { memcpy(to.baseAddress + y * to.bytesPerRow + Int(r.minX) * 4, from.baseAddress + y * from.bytesPerRow + Int(r.minX) * 4, Int(r.width) * 4) }
            from.unlock(options: .readOnly, seed: nil)
            sheets[i].old = .zero
        }
        return i
    }
    func show(_ i: Int, _ changed: NSRect) {
        for k in sheets.indices where k != i { sheets[k].old = sheets[k].old.union(changed) }
        sheets[i].old = .zero
        front = i
        CATransaction.begin()
        CATransaction.setDisableActions(true)
        layer?.contents = sheets[i].s
        CATransaction.commit()
    }
    func send(_ text: String) { link?.send(text) }
    func room() -> String {
        guard let s = NSScreen.main ?? NSScreen.screens.first else { return "1440 900" }
        let f = s.visibleFrame, k = s.backingScaleFactor
        return "\(Int(f.width * k)) \(Int(f.height * k))"
    }
    func connect() -> Bool {
        guard let s = ProcessInfo.processInfo.environment["TINYDROID_WINDOW_FD"], let fd = Int32(s), fd >= 0 else { return false }
        let l = Link(fd: fd)
        link = l
        l.start(onMessage: { [weak self] kind, data in self?.got(kind, data) }, onClose: { [weak self] in self?.closed() })
        l.send("screen " + room())
        l.send("sound")
        return true
    }
    func got(_ kind: UInt8, _ d: Data) {
        switch kind {
        case 1: handle(String(decoding: d, as: UTF8.self))
        case 2: sound(d)
        case 3:
            if frameData(d) { link?.send("ok") }
            else { NSLog("Invalid frame"); link = nil; closed() }
        case 4: buildMenu(String(decoding: d, as: UTF8.self))
        default: break
        }
    }
    func closed() {
        guard !quitting else { return }
        quitting = true
        NSApp.terminate(nil)
    }
    func handle(_ s: String) {
        if s.hasPrefix("title ") { window?.title = String(s.dropFirst(6)); return }
        if s == "pick" { pick(); return }
        if s.hasPrefix("fullscreen ") { let on = s.hasSuffix("1"); if isFull != on { window?.toggleFullScreen(nil) }; return }
        if s.hasPrefix("reveal ") { NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: String(s.dropFirst(7)))]); return }
        if s.hasPrefix("askurl") {
            let f = s.split(separator: Character("\0"), omittingEmptySubsequences: false).map(String.init)
            if f.count == 3, let url = URL(string: f[2]) {
                let a = NSAlert()
                a.messageText = f[1]
                a.informativeText = String(f[2].prefix(300))
                a.addButton(withTitle: "Open")
                a.addButton(withTitle: "Cancel")
                if a.runModal() == .alertFirstButtonReturn { NSWorkspace.shared.open(url) }
            }
            return
        }
    }
    // Files go to the device as a path: the device copies them, where they belong.
    var picking = false
    static func isApp(_ u: URL) -> Bool { ["apk", "xapk", "apks", "apkm", "apk+"].contains(u.pathExtension.lowercased()) }
    // An app opens as soon as it is there, and nothing that comes behind it would arrive: it goes last, and alone.
    static func order(_ l: [URL]) -> [URL]? {
        let apps = l.filter(isApp)
        guard !l.isEmpty, apps.count < 2, l.allSatisfy({ (try? $0.resourceValues(forKeys: [.isRegularFileKey]))?.isRegularFile == true }) else { return nil }
        return l.filter { !isApp($0) } + apps
    }
    func pick() {
        guard !picking, let window else { return }
        picking = true
        let panel = NSOpenPanel()
        panel.message = "Choose an APK to install. Other files go to Downloads."
        panel.beginSheetModal(for: window) { answer in
            self.picking = false
            if answer == .OK { self.put(panel.urls) }
        }
    }
    func put(_ l: [URL]) {
        guard link != nil, let l = Screen.order(l) else { NSSound.beep(); return }
        for u in l { link?.send("file " + u.path) }
    }
    func dropped(_ s: NSDraggingInfo) -> [URL]? {
        Screen.order(s.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? [])
    }
    override func draggingEntered(_ s: NSDraggingInfo) -> NSDragOperation { dropped(s) == nil ? [] : .copy }
    override func performDragOperation(_ s: NSDraggingInfo) -> Bool {
        guard let l = dropped(s) else { return false }
        put(l)
        return true
    }
    // The engine takes memory and processor time, so it exists only while something is heard.
    var heard = 0, deaf = false
    func listen() -> Bool {
        if let a = audio, a.isRunning { return true }
        if deaf { return false }
        if audio == nil {
            let a = AVAudioEngine(), p = AVAudioPlayerNode(), f = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 2)!
            a.attach(p)
            a.connect(p, to: a.mainMixerNode, format: f)
            audio = a; player = p; format = f
        }
        do { try audio!.start(); player!.play(); return true }
        catch { NSLog("Audio: %@", error.localizedDescription); deaf = true; audio = nil; player = nil; format = nil; return false }
    }
    func quiet() {
        let last = heard
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in
            guard let self, self.heard == last, self.queued == 0 else { return }
            self.player?.stop()
            self.audio?.stop()
            self.audio = nil; self.player = nil; self.format = nil
        }
    }
    func sound(_ d: Data) {
        guard listen(), let format, let player else { return }
        let n = d.count / 4
        guard n > 0, n <= 48000, queued < 9600, let b = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: UInt32(n)) else { return }
        b.frameLength = UInt32(n)
        var scale: Float = 1 / 32768
        d.withUnsafeBytes { raw in
            let p = raw.bindMemory(to: Int16.self)
            guard let base = p.baseAddress else { return }
            for ch in 0...1 {
                let dest = b.floatChannelData![ch]
                vDSP_vflt16(base + ch, 2, dest, 1, vDSP_Length(n))
                vDSP_vsmul(dest, 1, &scale, dest, 1, vDSP_Length(n))
            }
        }
        queued += n
        heard += 1
        player.scheduleBuffer(b) { DispatchQueue.main.async { [weak self] in guard let self else { return }; self.queued -= n; if self.queued == 0 { self.quiet() } } }
    }
    // One picture: where it changed in the device, read from the memory both have open.
    func frameData(_ d: Data) -> Bool {
        guard d.count == 12, let sh = shared else { return false }
        return d.withUnsafeBytes { raw in
            let h = raw.bindMemory(to: UInt16.self)
            let w = Int(h[0]), height = Int(h[1]), x = Int(h[2]), y = Int(h[3]), width = Int(h[4]), rows = Int(h[5])
            guard w > 0, height > 0, w * height <= 4194304, width > 0, rows > 0, x >= 0, y >= 0, x + width <= w, y + rows <= height else { return false }
            if Int(size.width) != w || Int(size.height) != height || front < 0 {
                let old = (Int(size.width), Int(size.height))
                sheets = []; front = -1
                size = NSSize(width: w, height: height)
                shape(w, height, from: old)
                NSLog("Frame %dx%d", w, height)
            }
            guard let i = back() else { return false }
            let s = sheets[i].s, line = s.bytesPerRow, pixels = s.baseAddress
            let changed = NSRect(x: x, y: y, width: width, height: rows)
            sheets[i].old = changed
            // Red and blue change places on the way.
            var src = vImage_Buffer(data: UnsafeMutableRawPointer(mutating: sh + (y * w + x) * 4), height: vImagePixelCount(rows), width: vImagePixelCount(width), rowBytes: w * 4)
            var dst = vImage_Buffer(data: pixels + y * line + x * 4, height: vImagePixelCount(rows), width: vImagePixelCount(width), rowBytes: line)
            let ok = vImagePermuteChannels_ARGB8888(&src, &dst, [2, 1, 0, 3], vImage_Flags(kvImageDoNotTile)) == kvImageNoError
            s.unlock(options: [], seed: nil)
            guard ok else { return false }
            show(i, changed)
            return true
        }
    }
    func point(_ event: NSEvent) -> String? {
        guard front >= 0, area.width > 0 else { return nil }
        let p = convert(event.locationInWindow, from: nil)
        let x = max(0, min(Int(size.width) - 1, Int((p.x - area.minX) * size.width / area.width)))
        let y = max(0, min(Int(size.height) - 1, Int((p.y - area.minY) * size.height / area.height)))
        return "\(x) \(y)"
    }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func rightMouseDown(with event: NSEvent) { tap(4) }
    var pressed = false
    var release: String?
    func finishTouch() {
        if let p = release { send("t 1 " + p); release = nil }
    }
    var gesture = 0
    var downAt = 0.0
    override func mouseDown(with e: NSEvent) {
        if area.contains(convert(e.locationInWindow, from: nil)), let p = point(e) { finishTouch(); gesture += 1; pressed = true; downAt = ProcessInfo.processInfo.systemUptime; send("t 0 " + p) }
    }
    override func mouseDragged(with e: NSEvent) { if pressed, let p = point(e) { send("t 2 " + p) } }
    override func mouseUp(with e: NSEvent) {
        guard pressed, let p = point(e) else { return }
        pressed = false
        release = p
        // Keep a quick click down until the game can sample it on another frame.
        let id = gesture
        let delay = max(0, 0.24 - (ProcessInfo.processInfo.systemUptime - downAt))
        if delay > 0.10 {
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.10) {
                if self.gesture == id, self.release != nil { self.send("t 2 " + p) }
            }
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) { if self.gesture == id { self.finishTouch() } }
    }
    override func scrollWheel(with e: NSEvent) {
        let scale: CGFloat = e.hasPreciseScrollingDeltas ? 1.4 : 46
        if let p = point(e) { send("w \(p) \(scale * e.scrollingDeltaX) \(scale * e.scrollingDeltaY) 0") }
    }
    func tap(_ k: Int) { send("k 0 \(k) 0"); send("k 1 \(k) 0") }
    static func pasted(_ b: NSPasteboard) -> String? {
        guard let t = b.string(forType: .string), !t.isEmpty else { return nil }
        return "x " + t
    }
    func paste() { if let m = Screen.pasted(.general) { send(m) } }
    override func keyDown(with e: NSEvent) {
        if e.modifierFlags.intersection([.control, .option, .command]) == .command, e.charactersIgnoringModifiers?.lowercased() == "v" {
            if !e.isARepeat { paste() }
            return
        }
        if e.keyCode == 109 { send("meter"); return }
        if let k = [53: 4, 36: 66, 51: 67, 48: 61, 123: 21, 124: 22, 125: 20, 126: 19][Int(e.keyCode)] { tap(k) }
        else if !e.modifierFlags.contains(.command), let text = e.characters { send("x " + text) }
    }
    // The menu bar: the device sends the words and keys of everything it offers; this window puts them where a Mac expects them.
    @objc func menuAction(_ sender: NSMenuItem) {
        guard let id = sender.representedObject as? String else { return }
        switch id {
        case "paste": paste()
        case "open": pick()
        case "full": window?.toggleFullScreen(nil)
        default: send("cmd " + id)
        }
    }
    func appMenuItem() -> NSMenuItem {
        let item = NSMenuItem()
        let m = NSMenu(title: "Tinydroid")
        m.addItem(withTitle: "Hide Tinydroid", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h")
        m.addItem(NSMenuItem.separator())
        m.addItem(withTitle: "Quit Tinydroid", action: #selector(NSApplication.terminate(_:)), keyEquivalent: "q")
        item.submenu = m
        return item
    }
    private static func keyChar(_ k: String) -> String {
        if k.hasPrefix("F"), let n = Int(k.dropFirst()), n >= 1, n <= 35 { return String(UnicodeScalar(0xF703 + n)!) }
        return k.lowercased()
    }
    private static func mods(_ s: String) -> NSEvent.ModifierFlags {
        var f: NSEvent.ModifierFlags = []
        if s.contains("p") { f.insert(.command) }
        if s.contains("c") { f.insert(.control) }
        if s.contains("s") { f.insert(.shift) }
        if s.contains("a") { f.insert(.option) }
        return f
    }
    func buildMenu(_ text: String) {
        let zero = Character("\0")
        var groups: [(id: String, parent: String, title: String)] = []
        var items: [(group: String, id: String, label: String, key: String, mods: String, checked: Bool)] = []
        for line in text.split(separator: "\n", omittingEmptySubsequences: true) {
            let f = line.split(separator: zero, omittingEmptySubsequences: false).map(String.init)
            if f.first == "group" && f.count == 4 { groups.append((f[1], f[2], f[3])) }
            else if f.first == "item" && f.count == 7 { items.append((f[1], f[2], f[3], f[4], f[5], f[6] == "1")) }
        }
        let main = NSMenu()
        main.addItem(appMenuItem())
        var menus: [String: NSMenu] = [:]
        for g in groups {
            let it = NSMenuItem(title: g.title, action: nil, keyEquivalent: "")
            let m = NSMenu(title: g.title)
            it.submenu = m
            if g.parent.isEmpty { main.addItem(it) }
            else if let pm = menus[g.parent] { pm.addItem(it) }
            menus[g.id] = m
        }
        for i in items {
            guard let m = menus[i.group] else { continue }
            let it = NSMenuItem(title: i.label, action: #selector(menuAction(_:)), keyEquivalent: Screen.keyChar(i.key))
            it.target = self
            it.representedObject = i.id
            it.keyEquivalentModifierMask = Screen.mods(i.mods)
            it.state = i.checked ? .on : .off
            m.addItem(it)
        }
        NSApp.mainMenu = main
    }
    func windowDidEnterFullScreen(_ notification: Notification) { isFull = true; send("full 1") }
    func windowDidExitFullScreen(_ notification: Notification) { isFull = false; send("full 0") }
    func windowWillClose(_ notification: Notification) { if !closing { closing = true; send("close") } }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        if quitting || link == nil { return .terminateNow }
        if !closing { closing = true; send("close") }
        return .terminateCancel
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}

let app = NSApplication.shared
let screen = Screen(frame: .zero)
if CommandLine.arguments.contains("--test") {
    func dot(_ x: Int, _ y: Int) -> UInt32 {
        let s = screen.sheets[screen.front].s
        s.lock(options: .readOnly, seed: nil); defer { s.unlock(options: .readOnly, seed: nil) }
        let v = (s.baseAddress + y * s.bytesPerRow + x * 4).loadUnaligned(as: UInt32.self)
        return v & 0xff00ff00 | v >> 16 & 255 | (v & 255) << 16
    }
    func header(_ w: Int, _ h: Int, _ x: Int, _ y: Int, _ cw: Int, _ rows: Int) -> Data {
        let a = [UInt16(w), UInt16(h), UInt16(x), UInt16(y), UInt16(cw), UInt16(rows)]
        return a.withUnsafeBytes { Data($0) }
    }
    // The picture comes from the memory both have open, and only the part that changed is copied.
    let buf = UnsafeMutableRawPointer.allocate(byteCount: 64, alignment: 4)
    let p = buf.bindMemory(to: UInt32.self, capacity: 16)
    p[0] = 0xff112233; p[1] = 0xff445566; p[2] = 0xff778899; p[3] = 0xffaabbcc
    screen.shared = buf; screen.sharedMapped = false
    precondition(screen.frameData(header(2, 2, 0, 0, 2, 2)))
    precondition(dot(0, 0) == 0xff112233 && dot(1, 1) == 0xffaabbcc)
    p[1] = 0xff010203
    precondition(screen.frameData(header(2, 2, 1, 0, 1, 1)))
    precondition(dot(1, 0) == 0xff010203 && dot(0, 1) == 0xff778899)
    precondition(!screen.frameData(header(2, 2, 1, 1, 2, 1)) && dot(0, 0) == 0xff112233)
    precondition(!screen.frameData(header(0, 0, 0, 0, 1, 1)))
    precondition(!screen.frameData(Data(count: 5)))
    // Small parts one after the other: each surface gets what went into the others.
    p[0] = 0xff000001; p[1] = 0xff000002; p[2] = 0xff000003; p[3] = 0xff000009
    precondition(screen.frameData(header(2, 2, 0, 0, 2, 2)))
    var want: [UInt32] = [0xff000001, 0xff000002, 0xff000003, 0xff000009]
    for n in 0..<12 {
        let (x, y, v) = (n % 2, n / 2 % 2, UInt32(0xff000064 + n))
        p[y * 2 + x] = v
        precondition(screen.frameData(header(2, 2, x, y, 1, 1)))
        want[y * 2 + x] = v
        precondition((0..<4).allSatisfy { dot($0 % 2, $0 / 2) == want[$0] })
    }
    // What is broken off does not get in front.
    precondition(!screen.frameData(header(2, 2, 1, 1, 2, 1)) && dot(0, 0) == want[0])
    precondition(screen.sheets.count == 2)
    // 3:1 picture in a 3:2 view: centered and full of width
    screen.frame = NSRect(x: 0, y: 0, width: 600, height: 400)
    precondition(screen.frameData(header(3, 1, 0, 0, 3, 1)))
    precondition(screen.area == NSRect(x: 0, y: 100, width: 600, height: 200))
    let room = NSSize(width: 2056, height: 1218)
    let upright = Screen.shapeSize(720, 1280, from: (0, 0), content: NSSize(width: 465, height: 1035), room: room)
    precondition(upright == NSSize(width: 582, height: 1035))
    let sideways = Screen.shapeSize(1280, 720, from: (720, 1280), content: upright, room: room)
    precondition(sideways == NSSize(width: 1035, height: 582))
    precondition(Screen.shapeSize(720, 1280, from: (1280, 720), content: sideways, room: room) == upright)
    precondition(Screen.shapeSize(1280, 720, from: (720, 1280), content: upright, room: NSSize(width: 1000, height: 800)) == NSSize(width: 900, height: 506))
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("tinydroid-\(getpid())")
    try! FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    let some = ["a.APK", "b.txt", "c.xapk"].map { dir.appendingPathComponent($0) }
    for u in some { try! Data().write(to: u) }
    let (one, none, two) = (Screen.order([some[0], some[1]]), Screen.order([dir]), Screen.order(some))
    try! FileManager.default.removeItem(at: dir)
    precondition(one == [some[1], some[0]] && none == nil && two == nil)
    let board = NSPasteboard.withUniqueName()
    board.declareTypes([.string], owner: nil)
    board.setString("hello world", forType: .string)
    precondition(Screen.pasted(board) == "x hello world")
    board.clearContents()
    precondition(Screen.pasted(board) == nil)
    // The device sends the menu; the window puts it in the menu bar with its keys and ticks.
    let menuText = "group\0file\0\0File\nitem\0file\0open\0Open APK\0o\0p\00\ngroup\0edit\0\0Edit\nitem\0edit\0paste\0Paste\0v\0p\00\n"
    screen.buildMenu(menuText)
    let top = NSApp.mainMenu?.items ?? []
    precondition(top.count == 3)
    precondition(top[1].submenu?.items.first?.title == "Open APK")
    precondition(top[1].submenu?.items.first?.keyEquivalent == "o")
    precondition(top[1].submenu?.items.first?.keyEquivalentModifierMask.contains(.command) == true)
    precondition(top[2].submenu?.items.first?.keyEquivalent == "v")
    buf.deallocate()
    print("Frame tests OK"); exit(0)
}
app.setActivationPolicy(.regular)
// A phone stands up: the window opens as tall as the screen allows, with the shape of a phone
let vis = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 820, height: 660)
let wh = min(1050, (vis.height * 0.85).rounded())
let window = NSWindow(contentRect: NSRect(x: 0, y: 0, width: (wh * 0.45).rounded(), height: wh), styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
window.title = "Tinydroid"
window.collectionBehavior.insert(.fullScreenPrimary)
window.contentView = screen
window.delegate = screen
app.delegate = screen
screen.registerForDraggedTypes([.fileURL])
window.center()
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(screen)
let main = NSMenu()
main.addItem(screen.appMenuItem())
app.mainMenu = main
guard screen.connect() else {
    FileHandle.standardError.write(Data("TINYDROID_WINDOW_FD is missing\n".utf8))
    exit(2)
}
app.activate(ignoringOtherApps: true)
app.run()
