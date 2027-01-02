import AppKit
import AVFoundation
import Accelerate
import IOSurface
import GameController

// The link between the device and this window: a stream of messages of one byte for the kind, four for the length, and the rest.
// Writing and reading are on queues of their own, so neither waits for the other.
final class Link {
    let fd: Int32
    static let writeQ = DispatchQueue(label: "tinydroid.link.write")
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

// What lies above the picture in pixels of the monitor, as sharp as everything else there: the quick settings. A mouse goes through it to the picture, where the device knows what is there.
final class Pane: NSView {
    // Where its lower right corner is on the device, and how big it is on the monitor
    var at = (r: 0, b: 0, w: 0, h: 0)
    override func hitTest(_ point: NSPoint) -> NSView? { nil }
}

// One controller, as in the other windows (host/src/gamepad.rs): buttons and directions of the left stick are keys from 800 on, and 820 says that there is no controller any more.
// It is looked for only while the device wants one: a game has keys for it, or somebody is making them.
final class Pad: NSObject {
    var send: (Bool, Int) -> Void = { _, _ in }
    // Does the window have the keys?
    var ours: () -> Bool = { true }
    private var on = false
    private var now: GCController?
    // Which are down. nil: nobody knows, and until all of them are at rest nothing counts.
    private(set) var held: Int?
    // A B X Y, shoulders, triggers, back, start, both sticks, cross; then the left stick up, down, left and right. What is down already stays down a little longer, so nothing flickers at the edge.
    static func bits(_ b: [Bool], _ triggers: (Float, Float), _ stick: (Float, Float), _ held: Int) -> Int {
        var n = 0
        for (i, d) in b.enumerated() where d { n |= 1 << (i < 6 ? i : i + 2) }
        for (i, v) in [(6, triggers.0), (7, triggers.1)] where v > (held & 1 << i == 0 ? 0.118 : 0.079) { n |= 1 << i }
        for (i, v) in [(16, stick.1), (17, -stick.1), (18, -stick.0), (19, stick.0)] where v >= (held & 1 << i == 0 ? 0.55 : 0.35) { n |= 1 << i }
        return n
    }
    func want(_ yes: Bool) {
        guard yes != on else { return }
        on = yes
        for n in [Notification.Name.GCControllerDidConnect, .GCControllerDidDisconnect] {
            if yes { NotificationCenter.default.addObserver(self, selector: #selector(change), name: n, object: nil) } else { NotificationCenter.default.removeObserver(self, name: n, object: nil) }
        }
        change()
    }
    @objc private func change() {
        let all = on ? GCController.controllers().filter { $0.extendedGamepad != nil } : []
        // (the same one until it goes away)
        if let now, all.contains(where: { $0 === now }) { return }
        now?.extendedGamepad?.valueChangedHandler = nil
        letGo()
        now = all.first
        now?.extendedGamepad?.valueChangedHandler = { [weak self] g, _ in self?.look(g) }
        look()
    }
    // Somebody else gets the keys, or the controller is gone.
    func letGo() { if held != nil { held = nil; send(false, 820) } }
    func look() { if let g = now?.extendedGamepad { look(g) } }
    private func look(_ g: GCExtendedGamepad) {
        let b = [g.buttonA, g.buttonB, g.buttonX, g.buttonY, g.leftShoulder, g.rightShoulder, g.buttonOptions, g.buttonMenu, g.leftThumbstickButton, g.rightThumbstickButton, g.dpad.up, g.dpad.down, g.dpad.left, g.dpad.right]
        found(b.map { $0?.isPressed ?? false }, (g.leftTrigger.value, g.rightTrigger.value), (g.leftThumbstick.xAxis.value, g.leftThumbstick.yAxis.value))
    }
    func found(_ b: [Bool], _ triggers: (Float, Float), _ stick: (Float, Float)) {
        guard let was = held else {
            if ours(), Pad.bits(b, triggers, stick, -1) == 0 { held = 0 }
            return
        }
        let n = Pad.bits(b, triggers, stick, was)
        held = n
        for i in 0..<20 where (n ^ was) & 1 << i != 0 { send(n & 1 << i != 0, 800 + i) }
    }
}

final class Screen: NSView, NSWindowDelegate, NSApplicationDelegate, NSTextInputClient {
    var link: Link?
    // The picture lies in memory that the window server reads itself, so nobody makes a copy of it. While it shows one surface the next picture goes into another.
    // `old`: the part of a surface that has changed since it was the one in front
    struct Sheet { let s: IOSurface; var old: NSRect }
    var sheets: [Sheet] = []
    var front = -1
    var size = NSSize.zero
    var shared: UnsafeMutableRawPointer?
    var sharedMapped = false
    var sharedSize = 16 << 20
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
    // Does the window fill the screen, is it on the way from one to the other, and what does somebody want? macOS takes no order while it is on the way.
    var isFull = false, turning = false, wish = false
    func fill(_ on: Bool) { wish = on; if !turning, isFull != on { window?.toggleFullScreen(nil) } }
    func arrived(_ full: Bool) {
        isFull = full; turning = false
        send(full ? "full 1" : "full 0")
        // (somebody has changed their mind meanwhile)
        if wish != full { DispatchQueue.main.async { self.fill(self.wish) } }
    }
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
    // How high the bar below the picture is
    static let bar: CGFloat = 44
    static func shapeSize(_ w: Int, _ h: Int, from old: (Int, Int), content: NSSize, room: NSSize) -> NSSize {
        guard w > 0, h > 0, room.width > 0, room.height > 0 else { return content }
        // Keep the same scale when the device turns; on the first frame the current height says how tall it may be.
        let zoom = old.0 > 0 && old.1 > 0 ? min(content.width / CGFloat(old.0), content.height / CGFloat(old.1)) : content.height / CGFloat(h)
        let k = min(zoom, room.width * 0.9 / CGFloat(w), room.height * 0.85 / CGFloat(h))
        return NSSize(width: max(1, (CGFloat(w) * k).rounded()), height: max(1, (CGFloat(h) * k).rounded()))
    }
    // The picture that the window has its shape from
    var shaped = (0, 0)
    func shape(_ w: Int, _ h: Int) {
        // (one that fills the screen keeps its size, and gets the shape when it is a window again)
        guard let window, !isFull, !turning else { return }
        var room = ((window.screen ?? NSScreen.main)?.visibleFrame ?? NSRect(x: 0, y: 0, width: 1440, height: 900))
        let all = room
        room.size.height -= Screen.bar
        let size = Screen.shapeSize(w, h, from: shaped, content: bounds.size, room: room.size)
        shaped = (w, h)
        let before = window.frame
        window.setContentSize(NSSize(width: size.width, height: size.height + Screen.bar))
        // Around the same center, as far as the screen allows
        let after = window.frame
        let x = min(max(before.midX - after.width / 2, all.minX), all.maxX - after.width)
        let y = min(max(before.midY - after.height / 2, all.minY), all.maxY - after.height)
        window.setFrameOrigin(NSPoint(x: x, y: y))
    }
    // A picture of this shape in a window that somebody pulls from one size to another: the side that is pulled more says how big it gets.
    static func pulled(_ size: NSSize, from old: NSSize, to new: NSSize) -> NSSize {
        let (a, b) = (new.width / size.width, new.height / size.height)
        let k = max(abs(a - old.width / size.width) > abs(b - old.height / size.height) ? a : b, 160 / min(size.width, size.height))
        return NSSize(width: (size.width * k).rounded(), height: (size.height * k).rounded())
    }
    func windowWillResize(_ sender: NSWindow, to frameSize: NSSize) -> NSSize {
        guard front >= 0, !isFull, !turning else { return frameSize }
        var c = sender.contentRect(forFrameRect: NSRect(origin: .zero, size: frameSize)).size
        c.height -= Screen.bar
        var p = Screen.pulled(size, from: bounds.size, to: c)
        p.height += Screen.bar
        return sender.frameRect(forContentRect: NSRect(origin: .zero, size: p)).size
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
        // (the title and the bar are not for the picture)
        let f = s.visibleFrame, k = s.backingScaleFactor
        return "\(Int(f.width * k)) \(Int((f.height - 28 - Screen.bar) * k))"
    }
    func connect() -> Bool {
        guard let s = ProcessInfo.processInfo.environment["TINYDROID_WINDOW_FD"], let fd = Int32(s), fd >= 0 else { return false }
        let l = Link(fd: fd)
        link = l
        l.start(onMessage: { [weak self] kind, data in self?.got(kind, data) }, onClose: { [weak self] in self?.closed() })
        pad.ours = { [weak self] in self?.window?.isKeyWindow == true }
        pad.send = { [weak self] d, k in self?.send("k \(d ? 0 : 1) \(k) 0") }
        l.send("screen " + room())
        l.send("sound")
        return true
    }
    let pane = Pane(frame: .zero)
    func lay(_ d: Data) {
        pane.removeFromSuperview()
        pane.layer?.contents = nil
        guard d.count == 8, let shared, let place = superview else { return }
        let v = d.withUnsafeBytes { Array($0.bindMemory(to: UInt16.self)).map(Int.init) }, (w, h) = (v[2], v[3])
        guard w > 0, h > 0, w * h * 4 <= sharedSize, let s = IOSurface(properties: [.width: w, .height: h, .bytesPerElement: 4, .pixelFormat: kCVPixelFormatType_32BGRA]) else { return }
        s.lock(options: [], seed: nil)
        var src = vImage_Buffer(data: shared + sharedSize - w * h * 4, height: vImagePixelCount(h), width: vImagePixelCount(w), rowBytes: w * 4)
        var dst = vImage_Buffer(data: s.baseAddress, height: vImagePixelCount(h), width: vImagePixelCount(w), rowBytes: s.bytesPerRow)
        vImagePermuteChannels_ARGB8888(&src, &dst, [2, 1, 0, 3], vImage_Flags(kvImageDoNotTile))
        s.unlock(options: [], seed: nil)
        pane.at = (v[0], v[1], w, h)
        pane.wantsLayer = true
        pane.layerContentsRedrawPolicy = .never
        pane.layer?.contents = s
        place.addSubview(pane, positioned: .above, relativeTo: self)
        pin()
    }
    // Pixels of the monitor for each point
    var dots: CGFloat { window?.backingScaleFactor ?? 1 }
    // The panel keeps its size when the picture gets another one, and lies on whole pixels.
    func pin() {
        guard pane.superview != nil, front >= 0 else { return }
        let a = area, p = pane.at, w = CGFloat(p.w) / dots, h = CGFloat(p.h) / dots
        func whole(_ v: CGFloat) -> CGFloat { (v * dots).rounded() / dots }
        pane.frame = convert(NSRect(x: whole(a.minX + CGFloat(p.r) * a.width / size.width - w), y: whole(a.minY + CGFloat(p.b) * a.height / size.height - h), width: w, height: h), to: superview)
    }
    // How many pixels of the monitor are an inch in other windows, and how many are as wide as one of the device: so the quick settings are as big as the rest of the window, whatever size the picture has.
    var told = ""
    func look() {
        guard front >= 0, area.width > 0 else { return }
        var z = area.width * dots / size.width
        if abs(z - 1) * max(size.width, size.height) < 2 { z = 1 }
        let s = "look \(Int((160 * dots).rounded())) \(z)"
        if s != told { told = s; send(s) }
    }
    override func setFrameSize(_ s: NSSize) { super.setFrameSize(s); pin(); look() }
    override func viewDidChangeBackingProperties() { super.viewDidChangeBackingProperties(); pin(); look() }
    let pad = Pad()
    func windowDidBecomeKey(_ notification: Notification) { pad.look() }
    func got(_ kind: UInt8, _ d: Data) {
        switch kind {
        case 1: handle(String(decoding: d, as: UTF8.self))
        case 2: sound(d)
        case 3:
            if frameData(d) { taken() }
            else { NSLog("Invalid frame"); link = nil; closed() }
        // (it comes when a device begins, which does not know yet how big its pixels are)
        case 4: buildMenu(String(decoding: d, as: UTF8.self)); told = ""; look()
        case 5: lay(d)
        default: break
        }
    }
    // The device draws the next picture when it hears that this one was taken. Nobody sees a minimised or hidden window, so it hears that when the window is there again.
    var owed = false
    func taken() {
        owed = window?.isMiniaturized == true || NSApp.isHidden
        if !owed { send("ok") }
    }
    func windowDidDeminiaturize(_ notification: Notification) { if owed { taken() } }
    func applicationDidUnhide(_ notification: Notification) { if owed { taken() } }
    func closed() {
        guard !quitting else { return }
        quitting = true
        NSApp.terminate(nil)
    }
    func handle(_ s: String) {
        let f = s.split(separator: Character("\0"), omittingEmptySubsequences: false).map(String.init)
        if s.hasPrefix("title ") { window?.title = String(s.dropFirst(6)) }
        else if s.hasPrefix("typing ") { write(s.hasSuffix("1")) }
        else if s.hasPrefix("caret ") {
            let v = s.split(separator: " ").compactMap { Double($0) }
            if v.count == 4 { caret = NSRect(x: v[0], y: v[1], width: v[2] - v[0], height: v[3] - v[1]); inputContext?.invalidateCharacterCoordinates() }
        }
        else if s.hasPrefix("pad ") { pad.want(s.hasSuffix("1")) }
        else if f[0] == "pick" { pick(f.count > 1 ? f[1] : "") }
        else if s == "toggle" { fill(!wish) }
        else if s.hasPrefix("fullscreen ") { if !turning { fill(s.hasSuffix("1")) } }
        else if s.hasPrefix("reveal ") { NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: String(s.dropFirst(7)))]) }
        else if f[0] == "askurl", f.count == 5, let window, let url = URL(string: f[2]), ["http", "https"].contains(url.scheme?.lowercased()) {
            let a = NSAlert()
            a.messageText = f[1]
            a.informativeText = String(f[2].prefix(300))
            a.addButton(withTitle: f[3])
            a.addButton(withTitle: f[4])
            // (the device can end, or somebody can quit, while the question is open)
            a.window.preventsApplicationTerminationWhenModal = false
            // (the picture and the sound go on meanwhile)
            a.beginSheetModal(for: window) { if $0 == .alertFirstButtonReturn { NSWorkspace.shared.open(url) } }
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
    func pick(_ say: String) {
        guard !picking, let window else { return }
        picking = true
        let panel = NSOpenPanel()
        panel.message = say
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
    var heard = 0, retry = 0.0
    func listen() -> Bool {
        if let a = audio, a.isRunning { return true }
        // macOS stops the engine when the output changes, and what was queued in it is never reported as played.
        hush()
        let now = ProcessInfo.processInfo.systemUptime
        if now < retry { return false }
        let a = AVAudioEngine(), p = AVAudioPlayerNode(), f = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 2)!
        a.attach(p)
        a.connect(p, to: a.mainMixerNode, format: f)
        do { try a.start() }
        catch { NSLog("Audio: %@", error.localizedDescription); retry = now + 2; return false }
        p.play()
        audio = a; player = p; format = f
        return true
    }
    func hush() {
        player?.stop()
        audio?.stop()
        audio = nil; player = nil; format = nil
        queued = 0
    }
    func quiet() {
        let last = heard
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in
            guard let self, self.heard == last, self.queued == 0 else { return }
            self.hush()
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
        player.scheduleBuffer(b) { [weak self, weak player] in DispatchQueue.main.async { guard let self, let player, player === self.player else { return }; self.queued -= n; if self.queued == 0 { self.quiet() } } }
    }
    // One picture: where it changed in the device, read from the memory both have open.
    func frameData(_ d: Data) -> Bool {
        guard d.count == 12, let sh = shared else { return false }
        return d.withUnsafeBytes { raw in
            let h = raw.bindMemory(to: UInt16.self)
            let w = Int(h[0]), height = Int(h[1]), x = Int(h[2]), y = Int(h[3]), width = Int(h[4]), rows = Int(h[5])
            guard w > 0, height > 0, w * height <= 4194304, width > 0, rows > 0, x >= 0, y >= 0, x + width <= w, y + rows <= height else { return false }
            if Int(size.width) != w || Int(size.height) != height || front < 0 {
                sheets = []; front = -1
                size = NSSize(width: w, height: height)
                shape(w, height)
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
            // (the first one, or the device is held another way)
            if told.isEmpty || sheets.count == 1 { pin(); look() }
            return true
        }
    }
    func devicePoint(_ event: NSEvent) -> (CGFloat, CGFloat)? {
        guard front >= 0, area.width > 0 else { return nil }
        let p = convert(event.locationInWindow, from: nil)
        let x = (p.x - area.minX) * size.width / area.width
        let y = (p.y - area.minY) * size.height / area.height
        return (max(0, min(size.width - 1, x)), max(0, min(size.height - 1, y)))
    }
    func point(_ event: NSEvent) -> String? {
        guard let (x, y) = devicePoint(event) else { return nil }
        return "\(Int(x)) \(Int(y))"
    }
    // Trackpad gestures are two fingers on the device; the app sees them as pointer-down, moves and pointer-up of two fingers.
    let gestureIds = (1001, 1002)
    var gestureFingers: (center: (CGFloat, CGFloat), sep: CGFloat, angle: CGFloat)?
    static func fingerPoints(center: (CGFloat, CGFloat), sep: CGFloat, angle: CGFloat, size: NSSize) -> ((CGFloat, CGFloat), (CGFloat, CGFloat)) {
        let vx = cos(angle) * sep / 2, vy = sin(angle) * sep / 2
        let ex = abs(vx), ey = abs(vy)
        // keep the span instead of squeezing it at the edge of the picture
        let cx = max(ex, min(size.width - 1 - ex, center.0))
        let cy = max(ey, min(size.height - 1 - ey, center.1))
        return ((cx - vx, cy - vy), (cx + vx, cy + vy))
    }
    func sendFinger(_ who: Int, _ action: Int, _ p: (CGFloat, CGFloat)) {
        send("t \(action) \(Int(p.0.rounded())) \(Int(p.1.rounded())) \(who)")
    }
    enum Gesture { case zoom, turn }
    // Which gestures are under way, and how far they went before a finger came down
    var gestures: Set<Gesture> = [], grown: CGFloat = 1, turned: CGFloat = 0
    func twoFingers(_ what: Gesture, _ phase: NSEvent.Phase, at: (CGFloat, CGFloat)?, scale: CGFloat, turn: CGFloat) {
        if phase == .ended || phase == .cancelled {
            gestures.remove(what)
            // a pinch and a turn are one movement of the same fingers: they lift when both are over
            if !gestures.isEmpty { return }
            if let g = gestureFingers {
                let (a, b) = Screen.fingerPoints(center: g.center, sep: g.sep, angle: g.angle, size: size)
                sendFinger(gestureIds.0, 1, a)
                sendFinger(gestureIds.1, 1, b)
                gestureFingers = nil
            }
            (grown, turned) = (1, 0)
            return
        }
        guard phase == .began || phase == .changed else { return }
        gestures.insert(what)
        var (scale, turn) = (max(0.05, scale), turn)
        if gestureFingers == nil {
            // While two fingers scroll, a Mac now and then takes them for a pinch or a turn for a moment. Fingers that come down and lift at the same place would be a tap,
            // so they come when it has gone further than a tap may, and then make up for it.
            grown *= scale; turned += turn
            guard abs(log(grown)) > 0.06 || abs(turned) > 0.07, !pressed, let p = at else { return }
            (scale, turn) = (grown, turned)
            // Android starts a pinch only when the two fingers are at least 27 mm apart; start at about 70 mm on a usual phone.
            let sep = max(8, hypot(size.width, size.height) * 0.6)
            let angle = atan2(size.height, size.width)
            // both have room to move, also next to an edge
            func inside(_ v: CGFloat, _ all: CGFloat) -> CGFloat { max(all * 0.36, min(all * 0.64, v)) }
            let g = (center: (inside(p.0, size.width), inside(p.1, size.height)), sep: sep, angle: angle)
            gestureFingers = g
            let (a, b) = Screen.fingerPoints(center: g.center, sep: sep, angle: angle, size: size)
            sendFinger(gestureIds.0, 0, a)
            sendFinger(gestureIds.1, 0, b)
        }
        guard var g = gestureFingers else { return }
        let ax = abs(cos(g.angle)), ay = abs(sin(g.angle))
        let across = ax > 0.001 ? size.width * 0.96 / ax : CGFloat.greatestFiniteMagnitude
        let down = ay > 0.001 ? size.height * 0.96 / ay : CGFloat.greatestFiniteMagnitude
        let high = max(8, min(across, down))
        let low = max(8, min(size.width, size.height) * 0.2)
        g.sep = max(low, min(high, g.sep * scale))
        g.angle += turn
        gestureFingers = g
        let (a, b) = Screen.fingerPoints(center: g.center, sep: g.sep, angle: g.angle, size: size)
        sendFinger(gestureIds.0, 2, a)
        sendFinger(gestureIds.1, 2, b)
    }
    override func magnify(with e: NSEvent) { twoFingers(.zoom, e.phase, at: devicePoint(e), scale: 1 + e.magnification, turn: 0) }
    override func rotate(with e: NSEvent) { twoFingers(.turn, e.phase, at: devicePoint(e), scale: 1, turn: -CGFloat(e.rotation) * .pi / 180) }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func rightMouseDown(with event: NSEvent) { tap(4) }
    var pressed = false
    var release: String?
    func finishTouch() {
        if let p = release { send("t 1 " + p); release = nil }
    }
    var gesture = 0
    var downAt = 0.0
    var downPoint = NSPoint.zero
    var moved = false
    override func mouseDown(with e: NSEvent) {
        // Who taps somewhere else is done with the word.
        settle(true)
        tapped = convert(e.locationInWindow, from: nil)
        if area.contains(convert(e.locationInWindow, from: nil)), let p = point(e) { finishTouch(); gesture += 1; pressed = true; moved = false; downPoint = e.locationInWindow; downAt = ProcessInfo.processInfo.systemUptime; send("t 0 " + p) }
    }
    override func mouseDragged(with e: NSEvent) {
        guard pressed, let p = point(e) else { return }
        // A hand is never quite still when it clicks, so less than 4 points is no movement.
        if hypot(e.locationInWindow.x - downPoint.x, e.locationInWindow.y - downPoint.y) >= 4 { moved = true }
        send("t 2 " + p)
    }
    override func mouseUp(with e: NSEvent) {
        guard pressed, let p = point(e) else { return }
        pressed = false
        release = p
        // A game that looks once per picture has to see a short click. A finger that has moved lifts at once, or it would lose its speed, and the second click of a double click counts only 40 ms after the first one is up.
        let id = gesture
        let delay = moved ? 0 : 0.05 - (ProcessInfo.processInfo.systemUptime - downAt)
        if delay <= 0 { finishTouch(); return }
        DispatchQueue.main.asyncAfter(deadline: .now() + delay) { if self.gesture == id { self.finishTouch() } }
    }
    override func scrollWheel(with e: NSEvent) {
        if gestureFingers != nil { return }
        let scale: CGFloat = e.hasPreciseScrollingDeltas ? 1.4 : 46
        if let p = point(e) { send("w \(p) \(scale * e.scrollingDeltaX) \(scale * e.scrollingDeltaY) 0") }
    }
    func tap(_ k: Int) { send("k 0 \(k) 0"); send("k 1 \(k) 0") }
    // (the device takes no message longer than 16 MiB)
    static func pasted(_ b: NSPasteboard) -> String? {
        guard let t = b.string(forType: .string), !t.isEmpty, t.utf8.count < (16 << 20) - 2 else { return nil }
        return "x " + t
    }
    func paste() { if let m = Screen.pasted(.general) { send(m) } else { NSSound.beep() } }
    // A key is down for as long as somebody holds it, and comes up as what it went down as: by then it may stand for something else.
    var held: [UInt16:Int] = [:]
    // Does somebody write text? Then the keys with characters on them are text, otherwise they are keys, as games want them.
    var typing = false
    static let always: [UInt16:Int] = [53:4,36:66,76:66,51:67,48:61,117:112,115:122,119:123,116:92,121:93,123:21,124:22,125:20,126:19]
    static let signs: [UInt16:Int] = [49:62,43:55,47:56,27:69,24:70,33:71,30:72,42:73,41:74,39:75,44:76,50:68,29:7,18:8,19:9,20:10,21:11,23:12,22:13,26:14,28:15,25:16,
        82:144,83:145,84:146,85:147,86:148,87:149,88:150,89:151,91:152,92:153,65:158,67:155,69:157,75:154,78:156,122:131,120:132,99:133,118:134,96:135,97:136,98:137,100:138,101:139,111:142]
    // A to Z where an English keyboard has them
    static let letters: [UInt16] = [0,11,8,2,14,3,5,4,34,38,40,37,46,45,31,35,12,15,1,17,32,9,13,7,16,6]
    // Shift and Ctrl on both sides, and which bit says that they are down
    static let sides: [UInt16:(Int,UInt)] = [56:(59,0x2),60:(60,0x4),59:(113,0x1),62:(114,0x2000)]
    static func code(_ key: UInt16, _ text: String?, _ typing: Bool) -> Int? {
        if let k = always[key] { return k }
        if typing { return nil }
        // A letter goes by what stands on the key: other keyboards have them elsewhere. Those of other scripts go by their place.
        if let t = text?.uppercased().utf8, t.count == 1, let c = t.first, c >= 65, c <= 90 { return Int(c)-65+29 }
        if let c = text?.unicodeScalars.first, c.value > 126, let i = letters.firstIndex(of: key) { return i+29 }
        return signs[key]
    }
    // Shift, Ctrl and Caps Lock as Android counts them
    static func meta(_ f: NSEvent.ModifierFlags) -> Int { (f.contains(.shift) ? 0x41 : 0) | (f.contains(.control) ? 0x3000 : 0) | (f.contains(.capsLock) ? 0x100000 : 0) }
    // Function keys have characters of their own on a Mac, which are no text.
    static func isText(_ t: String) -> Bool { !t.isEmpty && t.unicodeScalars.allSatisfy { $0.value >= 32 && $0.value != 127 && !(0xf700...0xf8ff).contains($0.value) } }
    func letGo() { for k in held.values { send("k 1 \(k) 0") }; held = [:] }
    // Somebody else gets the keys from now on.
    func windowDidResignKey(_ notification: Notification) { letGo(); pad.letGo() }
    override func keyDown(with e: NSEvent) {
        let f = e.modifierFlags
        if f.contains(.command) { return }
        // (Ctrl+Shift+F9 is for the keys of a game and never a text: core/src/keymap.rs)
        let text = typing && !(e.keyCode == 101 && f.contains(.control) && f.contains(.shift))
        // What somebody writes goes through macOS, which has the accents and input methods. It calls `insertText` and the like, or `doCommand`: that one is a key.
        if text, held[e.keyCode] == nil {
            left = false
            interpretKeyEvents([e])
            if !left { return }
        }
        // Option with a key writes a character of its own.
        let k = held[e.keyCode] ?? (f.contains(.option) ? Screen.always[e.keyCode] : Screen.code(e.keyCode,e.charactersIgnoringModifiers,text))
        if let k { held[e.keyCode] = k; said = ""; send("k 0 \(k) \(Screen.meta(f))") }
        else if !text, let t = e.characters, Screen.isText(t) { send("x "+t) }
    }
    override func keyUp(with e: NSEvent) { if let k = held.removeValue(forKey:e.keyCode) { send("k 1 \(k) \(Screen.meta(e.modifierFlags))") } }
    override func flagsChanged(with e: NSEvent) {
        // While Command is down macOS does not say that another key comes up.
        if e.modifierFlags.contains(.command) { letGo(); return }
        guard let (k,bit) = Screen.sides[e.keyCode] else { return }
        if e.modifierFlags.rawValue & bit == 0 { keyUp(with:e) } else if !typing { held[e.keyCode] = k; send("k 0 \(k) \(Screen.meta(e.modifierFlags))") }
    }
    // ---- input methods: macOS shows their lists of words, what they work on stands in the app ----
    // `marked`: the word that one of them works on; `said`: what has been written since the last key or tap; `left`: a key is not for a text
    var marked = "", said = "", left = false
    // Where the caret is, in pixels of the device, and where in this view somebody has tapped last
    var caret = NSRect.zero, tapped = NSPoint.zero
    static let nowhere = NSRange(location: NSNotFound, length: 0)
    // Without a field for text the keys belong to the app: an input method would keep them.
    override var inputContext: NSTextInputContext? { typing ? super.inputContext : nil }
    // A field for text has the focus, another one than before, or none.
    func write(_ on: Bool) {
        settle(false)
        typing = on
        // (AppKit looks for the input method now and not at the first key, which would be lost)
        NSApp.updateWindows()
        if on { ask() }
    }
    // The device says where the caret is whenever it hears of a word, and this one is empty.
    func ask() { send("c ") }
    // It is to end what it works on: that stays as it is, or goes.
    func settle(_ keep: Bool) {
        if !marked.isEmpty {
            if keep { unmarkText() } else { marked = ""; ask() }
            inputContext?.discardMarkedText()
        }
        said = ""
    }
    // macOS writes the end of it anew: a letter that somebody holds becomes one with an accent, and a syllable in Korean or Vietnamese changes with every key.
    // What is the same stays in the app, and this is the rest to write. (Backspace takes the signs of a letter one by one.)
    func anew(_ r: NSRange, _ t: String) -> String {
        guard r.location != NSNotFound, r.length > 0, r.upperBound == said.utf16.count else { return t }
        let old = said.unicodeScalars[String.Index(utf16Offset: r.location, in: said)...], new = t.unicodeScalars
        let same = zip(old, new).prefix { $0 == $1 }.count, gone = old.count - same
        for _ in 0..<gone { tap(67) }
        said.unicodeScalars.removeLast(gone)
        return String(new.dropFirst(same))
    }
    static func plain(_ x: Any) -> String { (x as? NSAttributedString)?.string ?? x as? String ?? "" }
    func setMarkedText(_ x: Any, selectedRange: NSRange, replacementRange: NSRange) {
        if marked.isEmpty { _ = anew(replacementRange, "") }
        marked = Screen.plain(x)
        send("c " + marked)
    }
    func insertText(_ x: Any, replacementRange: NSRange) {
        // (some keys insert control characters when Ctrl and Option are down)
        var t = Screen.plain(x).filter { $0 == "\n" || Screen.isText(String($0)) }
        if marked.isEmpty { t = anew(replacementRange, t) }
        marked = ""
        if !t.isEmpty { said += t; send("x " + t) }
        ask()
    }
    func unmarkText() { if !marked.isEmpty { insertText(marked, replacementRange: Screen.nowhere) } }
    override func doCommand(by selector: Selector) { left = true }
    func hasMarkedText() -> Bool { !marked.isEmpty }
    func markedRange() -> NSRange { marked.isEmpty ? Screen.nowhere : NSRange(location: said.utf16.count, length: marked.utf16.count) }
    func selectedRange() -> NSRange { NSRange(location: said.utf16.count + marked.utf16.count, length: 0) }
    func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
    // (those for Korean and Vietnamese look here for the syllable that they go on with)
    func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? {
        let all = (said + marked) as NSString, r = NSIntersectionRange(range, NSRange(location: 0, length: all.length))
        guard r.length > 0 else { return nil }
        actualRange?.pointee = r
        return NSAttributedString(string: all.substring(with: r))
    }
    func characterIndex(for point: NSPoint) -> Int { NSNotFound }
    // The list of words opens at the caret. What is not a field for text (a web page) does not say where in it one writes: that is where somebody has tapped.
    var place: NSRect {
        let a = area, k = a.width / max(1, size.width)
        if caret.height > size.height / 7 { return NSRect(x: tapped.x, y: tapped.y - 12, width: 1, height: 24) }
        return NSRect(x: a.minX + caret.minX * k, y: a.minY + caret.minY * k, width: max(1, caret.width * k), height: max(8, caret.height * k))
    }
    func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect { window?.convertToScreen(convert(place, to: nil)) ?? .zero }
    // The menu bar: the device sends the words and keys of everything it offers; this window puts them where a Mac expects them.
    @objc func menuAction(_ sender: NSMenuItem) { if let id = sender.representedObject as? String { act(id) } }
    func act(_ id: String) {
        settle(true)
        switch id {
        case "hide": NSApp.hide(nil)
        case "quit": NSApp.terminate(nil)
        case "paste": paste()
        case "full": fill(!wish)
        case "back": tap(4)
        case "home": tap(3)
        default: send(id)
        }
    }
    // The buttons of the bar, which have the words of the menu
    var keys: [String: Key] = [:]
    private static func keyChar(_ k: String) -> String {
        if k.hasPrefix("F"), let n = Int(k.dropFirst()), n >= 1, n <= 35 { return String(UnicodeScalar(0xF703 + n)!) }
        return k.lowercased()
    }
    private static func mods(_ s: String) -> NSEvent.ModifierFlags {
        var f: NSEvent.ModifierFlags = []
        if s.contains("P") { f.insert(.command) }
        if s.contains("C") { f.insert(.control) }
        return f
    }
    func buildMenu(_ text: String) {
        let main = NSMenu()
        var menus: [String: NSMenu] = [:]
        for line in text.split(separator: "\n") {
            let f = line.split(separator: Character("\0"), omittingEmptySubsequences: false).map(String.init)
            if f[0] == "group", f.count == 3 {
                let it = NSMenuItem(title: f[2], action: nil, keyEquivalent: ""), m = NSMenu(title: f[2])
                it.submenu = m
                main.addItem(it)
                menus[f[1]] = m
            } else if f[0] == "item", f.count == 6, let m = menus[f[1]] {
                let it = NSMenuItem(title: f[3], action: #selector(menuAction(_:)), keyEquivalent: Screen.keyChar(f[4]))
                it.target = self
                it.representedObject = f[2]
                it.keyEquivalentModifierMask = Screen.mods(f[5])
                m.addItem(it)
                keys[f[2]]?.named(f[3])
            }
        }
        NSApp.mainMenu = main
    }
    func windowWillEnterFullScreen(_ notification: Notification) { turning = true; wish = true }
    func windowWillExitFullScreen(_ notification: Notification) { turning = true; wish = false }
    func windowDidFailToEnterFullScreen(_ window: NSWindow) { turning = false; wish = isFull }
    func windowDidFailToExitFullScreen(_ window: NSWindow) { turning = false; wish = isFull }
    func windowDidEnterFullScreen(_ notification: Notification) { arrived(true) }
    func windowDidExitFullScreen(_ notification: Notification) {
        arrived(false)
        if front >= 0, shaped != (Int(size.width), Int(size.height)) { shape(Int(size.width), Int(size.height)) }
    }
    func windowWillClose(_ notification: Notification) { if !closing { closing = true; send("close") } }
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        // The app in front gets a moment to save, and then the device ends. Who asks twice does not want to wait.
        if quitting || closing || link == nil { return .terminateNow }
        closing = true
        send("close")
        return .terminateCancel
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ sender: NSApplication) -> Bool { false }
}

// A button below the picture, drawn as in the other windows (host/src/bar.rs)
final class Key: NSButton {
    static let lit = CGColor(red:24/255,green:36/255,blue:67/255,alpha:1)
    var act: () -> Void = {}
    convenience init(_ name: String, _ lines: NSBezierPath, _ act: @escaping () -> Void) {
        self.init(frame:NSRect(x:0,y:4,width:56,height:36))
        self.act = act
        isBordered = false
        title = ""
        imagePosition = .imageOnly
        // The keyboard stays with the device.
        refusesFirstResponder = true
        named(name)
        target = self
        action = #selector(pressed)
        wantsLayer = true
        layer?.cornerRadius = 18
        image = NSImage(size:NSSize(width:24,height:24),flipped:true) { _ in
            lines.lineWidth = 1.9
            lines.lineJoinStyle = .round
            NSColor(srgbRed:219/255,green:231/255,blue:1,alpha:1).setStroke()
            lines.stroke()
            return true
        }
        addTrackingArea(NSTrackingArea(rect:.zero,options:[.mouseEnteredAndExited,.activeAlways,.inVisibleRect],owner:self,userInfo:nil))
    }
    func named(_ s: String) { toolTip = s; setAccessibilityLabel(s) }
    @objc func pressed() { act() }
    override func mouseEntered(with e: NSEvent) { layer?.backgroundColor = Key.lit }
    override func mouseExited(with e: NSEvent) { layer?.backgroundColor = nil }
    static func ring(_ r: CGFloat) -> NSBezierPath { NSBezierPath(ovalIn:NSRect(x:12-r,y:12-r,width:2*r,height:2*r)) }
    static func lines(_ p: [(CGFloat,CGFloat)]) -> NSBezierPath {
        let b = NSBezierPath()
        for (i,q) in p.enumerated() { let to = NSPoint(x:12+q.0,y:12+q.1); if i == 0 { b.move(to:to) } else { b.line(to:to) } }
        b.close()
        return b
    }
    // Three of them, one below the other
    static func dots() -> NSBezierPath {
        let b = NSBezierPath()
        for y in [5.5,12.0,18.5] { b.append(NSBezierPath(ovalIn:NSRect(x:11.05,y:y-0.95,width:1.9,height:1.9))) }
        return b
    }
}
// The picture with the bar below it: Back and Home on the left, three dots with the quick settings on the right
func desk(_ screen: Screen, _ r: NSRect) -> NSView {
    let all = NSView(frame: NSRect(origin: .zero, size: r.size)), bar = Screen.bar
    all.wantsLayer = true
    all.layer?.backgroundColor = CGColor(red: 10/255, green: 15/255, blue: 28/255, alpha: 1)
    screen.frame = NSRect(x: 0, y: bar, width: r.width, height: max(1, r.height - bar))
    screen.autoresizingMask = [.width, .height]
    all.addSubview(screen)
    // (the words come with the menu)
    for (id, lines, x) in [("back", Key.lines([(5,-8),(-6,0),(5,8)]), 4), ("home", Key.ring(7.5), 68), ("quick", Key.dots(), r.width - 60)] as [(String, NSBezierPath, CGFloat)] {
        let k = Key(id, lines) { screen.act(id) }
        k.frame.origin.x = x
        k.autoresizingMask = [id == "quick" ? .minXMargin : .maxXMargin, .maxYMargin]
        screen.keys[id] = k
        all.addSubview(k)
    }
    return all
}

let app = NSApplication.shared
let screen = Screen(frame: .zero)
if CommandLine.arguments.contains("--test") {
    // (that of Swift does not say in a fast program what was wrong)
    func precondition(_ good: @autoclosure () -> Bool, _ what: String = "", line: Int = #line) { if !good() { print("FAILED: line \(line) \(what)"); exit(1) } }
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
    let f0 = Screen.fingerPoints(center: (100, 200), sep: 40, angle: 0, size: NSSize(width: 720, height: 1280))
    precondition(f0.0 == (80, 200) && f0.1 == (120, 200))
    let f1 = Screen.fingerPoints(center: (100, 200), sep: 40, angle: .pi / 2, size: NSSize(width: 720, height: 1280))
    precondition(abs(f1.0.0 - 100) < 0.001 && abs(f1.0.1 - 180) < 0.001 && abs(f1.1.1 - 220) < 0.001)
    let f2 = Screen.fingerPoints(center: (5, 5), sep: 40, angle: 0, size: NSSize(width: 720, height: 1280))
    precondition(f2.0.0 == 0 && f2.1.0 == 40)
    // What the device hears of a gesture: "action x y finger" of each finger
    var ends: [Int32] = [0, 0]
    precondition(pipe(&ends) == 0)
    let (from, into) = (ends[0], ends[1])
    let hears = Link(fd: into), whole = screen.size
    screen.link = hears; screen.size = NSSize(width: 720, height: 1280)
    func heard(_ steps: [(Screen.Gesture, NSEvent.Phase, CGFloat)], at: (CGFloat, CGFloat) = (360, 640)) -> [[Int]] {
        for (what, phase, by) in steps { screen.twoFingers(what, phase, at: at, scale: what == .zoom ? 1 + by : 1, turn: what == .turn ? by : 0) }
        hears.send("end"); Link.writeQ.sync {}
        var all = [UInt8](repeating: 0, count: 65536)
        let n = read(from, &all, all.count)
        var i = 0, out: [[Int]] = []
        while i + 5 <= n {
            let k = Int(all[i + 1]) | Int(all[i + 2]) << 8, t = String(decoding: all[(i + 5)..<(i + 5 + k)], as: UTF8.self)
            if t.hasPrefix("t ") { out.append(t.dropFirst(2).split(separator: " ").map { Int($0)! }) }
            i += 5 + k
        }
        return out
    }
    func check(_ good: Bool, _ what: String) { if !good { print("FAILED: " + what); exit(1) } }
    // While two fingers scroll, a Mac now and then sees the beginning of a pinch or a turn in it. No finger comes down for that, or it would be a tap.
    check(heard([(.zoom, .began, 0), (.zoom, .ended, 0)]).isEmpty, "a pinch that is none")
    check(heard([(.zoom, .began, 0), (.zoom, .changed, 0.01), (.turn, .began, 0), (.turn, .changed, 0.02), (.turn, .ended, 0), (.zoom, .cancelled, 0)]).isEmpty, "a little of both")
    check(heard([(.zoom, .began, 0), (.zoom, .changed, 0.03), (.zoom, .ended, 0), (.zoom, .began, 0), (.zoom, .changed, 0.04), (.zoom, .ended, 0)]).isEmpty, "two small ones are not a large one")
    // Each finger of a real one goes further than a tap may (8 dp, 16 pixels here) before it lifts, in a corner, too.
    for at: (CGFloat, CGFloat) in [(360, 640), (0, 0), (719, 1279)] {
        for step: (Screen.Gesture, CGFloat) in [(.zoom, 0.07), (.zoom, -0.07), (.turn, 0.08), (.turn, -0.08)] {
            let t = heard([(step.0, .began, 0), (step.0, .changed, step.1), (step.0, .ended, 0)], at: at)
            for who in [1001, 1002] {
                let f = t.filter { $0[3] == who }
                check(f.map { $0[0] } == [0, 2, 1] && hypot(Double(f[2][1] - f[0][1]), Double(f[2][2] - f[0][2])) > 16, "\(step) at \(at): \(f)")
            }
        }
    }
    // The fingers stay down until both the pinch and the turn are over.
    let both = heard([(.zoom, .began, 0), (.zoom, .changed, 0.2), (.turn, .began, 0), (.turn, .changed, 0.1), (.zoom, .ended, 0), (.turn, .changed, 0.1), (.turn, .ended, 0)])
    check(both.filter { $0[0] != 2 }.map { $0[0] } == [0, 0, 1, 1], "a pinch and a turn: \(both)")
    screen.link = nil; screen.size = whole
    close(from); close(into)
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
    // Letters and digits are keys only when nobody writes text, the others always. A letter goes by what stands on the key (12 is A on a French keyboard).
    precondition(Screen.code(13,"w",false) == 51 && Screen.code(13,"w",true) == nil && Screen.code(12,"a",false) == 29 && Screen.code(29,"0",false) == 7)
    // (W on a Korean keyboard, Z on a Greek one, and a key with an umlaut, which is no letter on an English one)
    precondition(Screen.code(13,"ㅈ",false) == 51 && Screen.code(6,"ζ",false) == 54 && Screen.code(13,"ㅈ",true) == nil && Screen.code(33,"ü",false) == 71)
    precondition(Screen.code(36,"\r",true) == 66 && Screen.code(123,"\u{f702}",true) == 21 && Screen.meta([.shift,.control]) == 0x3041)
    precondition(Screen.isText("é") && !Screen.isText("\u{f704}") && !Screen.isText("\r") && !Screen.isText(""))
    // A key comes up as what it went down as, and what is held is let go when somebody else gets the keys.
    func press(_ t: NSEvent.EventType, _ n: UInt16, _ c: String) -> NSEvent { NSEvent.keyEvent(with:t,location:.zero,modifierFlags:[],timestamp:0,windowNumber:0,context:nil,characters:c,charactersIgnoringModifiers:c,isARepeat:false,keyCode:n)! }
    screen.keyDown(with:press(.keyDown,13,"w")); screen.keyDown(with:press(.keyDown,2,"d")); screen.typing = true
    precondition(screen.held == [13:51,2:32])
    screen.keyUp(with:press(.keyUp,13,"w")); screen.keyDown(with:press(.keyDown,0,"a"))
    precondition(screen.held == [2:32])
    screen.letGo()
    precondition(screen.held.isEmpty)
    // The bar stays at the lower edge, whatever size the window gets.
    let all = desk(screen, NSRect(x: 0, y: 0, width: 405, height: 900))
    all.setFrameSize(NSSize(width:800,height:500))
    precondition(screen.frame == NSRect(x:0,y:44,width:800,height:456))
    precondition(all.subviews.dropFirst().map { $0.frame } == ([4,68,740] as [CGFloat]).map { NSRect(x:$0,y:4,width:56,height:36) })
    // Whoever pulls at one side or at a corner gets a window in the shape of the picture.
    let was = NSSize(width: 360, height: 640), phone = NSSize(width: 720, height: 1280)
    precondition(Screen.pulled(phone, from: was, to: NSSize(width: 450, height: 640)) == NSSize(width: 450, height: 800))
    precondition(Screen.pulled(phone, from: was, to: NSSize(width: 360, height: 800)) == NSSize(width: 450, height: 800))
    precondition(Screen.pulled(phone, from: was, to: NSSize(width: 10, height: 10)) == NSSize(width: 160, height: 284))
    func mouse(_ type: NSEvent.EventType, _ x: CGFloat) -> NSEvent { NSEvent.mouseEvent(with: type, location: NSPoint(x: x, y: 200), modifierFlags: [], timestamp: 0, windowNumber: 0, context: nil, eventNumber: 0, clickCount: 1, pressure: 1)! }
    screen.mouseDown(with: mouse(.leftMouseDown, 300)); screen.mouseDragged(with: mouse(.leftMouseDragged, 200)); screen.mouseUp(with: mouse(.leftMouseUp, 100))
    precondition(!screen.pressed && screen.gesture == 1 && screen.release == nil, "a finger that has moved rests before it lifts, and loses its speed")
    screen.mouseDown(with: mouse(.leftMouseDown, 300)); screen.mouseDragged(with: mouse(.leftMouseDragged, 302)); screen.mouseUp(with: mouse(.leftMouseUp, 302))
    // (unless this Mac has taken longer for it than a short click)
    precondition(screen.release != nil || ProcessInfo.processInfo.systemUptime - screen.downAt > 0.05, "a short click is over before a game has seen it, because the hand was not quite still")
    screen.mouseDown(with: mouse(.leftMouseDown, 300)); screen.mouseUp(with: mouse(.leftMouseUp, 300))
    precondition(screen.release != nil || ProcessInfo.processInfo.systemUptime - screen.downAt > 0.05, "a short click is over before a game has seen it")
    // (a busy Mac comes to it later)
    let soon = Date() + 5
    repeat { RunLoop.main.run(until: Date() + 0.05) } while screen.release != nil && Date() < soon
    precondition(screen.release == nil, "a click is still down when the second one of a double click comes")
    final class Small: NSWindow { var small = true; override var isMiniaturized: Bool { small } }
    let dock = Small(contentRect: all.frame, styleMask: .miniaturizable, backing: .buffered, defer: true)
    dock.isReleasedWhenClosed = false
    dock.contentView = all; dock.delegate = screen
    screen.taken()
    precondition(screen.owed, "a minimised window asks for the next picture")
    dock.small = false
    NotificationCenter.default.post(name: NSWindow.didDeminiaturizeNotification, object: dock)
    precondition(!screen.owed, "a window that is open again still waits with its answer")
    screen.taken()
    precondition(!screen.owed, "an open window does not ask for the next picture")
    // The device says whether somebody writes. An input method is only there then, and the device is asked where the caret is.
    var pair: [Int32] = [0, 0]
    precondition(socketpair(AF_UNIX, SOCK_STREAM, 0, &pair) == 0)
    // (Swift 6.1 throws the array away before its last use when it makes a fast program)
    let (mine, theirs) = (pair[0], pair[1])
    screen.link = Link(fd: mine)
    func wrote(_ f: () -> Void) -> [String] {
        f()
        screen.send("end")
        var l: [String] = []
        while l.last != "end" {
            var head = [UInt8](repeating: 0, count: 5)
            precondition(read(theirs, &head, 5) == 5)
            var b = [UInt8](repeating: 0, count: Int(head[1]))
            precondition(read(theirs, &b, b.count) == b.count)
            l.append(String(decoding: b, as: UTF8.self))
        }
        return l.dropLast()
    }
    func half(_ s: String) { screen.setMarkedText(s, selectedRange: Screen.nowhere, replacementRange: Screen.nowhere) }
    func put(_ s: String, _ r: NSRange = Screen.nowhere) { screen.insertText(s, replacementRange: r) }
    precondition(wrote { screen.handle("typing 0") } == [] && !screen.typing && screen.inputContext == nil)
    precondition(wrote { screen.handle("typing 1") } == ["c "] && screen.typing && screen.inputContext != nil)
    // What an input method works on stands in the app, and what comes out of it takes its place.
    precondition(wrote { half("n"); half("ni hao") } == ["c n", "c ni hao"] && screen.hasMarkedText() && screen.markedRange() == NSRange(location: 0, length: 6))
    precondition(wrote { screen.insertText(NSAttributedString(string: "你好"), replacementRange: Screen.nowhere) } == ["x 你好", "c "] && !screen.hasMarkedText())
    precondition(wrote { half("n"); half("") } == ["c n", "c "] && !screen.hasMarkedText())
    // Who taps somewhere else, or chooses something, is done with the word. In another field nobody goes on with it.
    precondition(wrote { half("ni"); screen.settle(true) } == ["c ni", "x ni", "c "])
    precondition(wrote { half("ni"); screen.act("home") } == ["c ni", "x ni", "c ", "k 0 3 0", "k 1 3 0"])
    precondition(wrote { half("ni"); screen.handle("typing 1") } == ["c ni", "c ", "c "] && !screen.hasMarkedText())
    // Someone holds a letter and picks one with an accent: that one takes its place. What is further back stays, and so does what was there before the last tap.
    precondition(wrote { put("ae"); put("é", NSRange(location: 1, length: 1)) } == ["x ae", "c ", "k 0 67 0", "k 1 67 0", "x é", "c "])
    precondition(screen.selectedRange() == NSRange(location: 2, length: 0))
    precondition(wrote { put("b", NSRange(location: 0, length: 1)); screen.settle(true); put("c", NSRange(location: 2, length: 1)) } == ["x b", "c ", "x c", "c "])
    // A syllable is written anew with every key, out of what macOS finds there. Only what is different goes to the app.
    var seen = NSRange()
    precondition(wrote { screen.settle(true); put("a ㅎ"); put("하", NSRange(location: 2, length: 1)) } == ["x a ㅎ", "c ", "k 0 67 0", "k 1 67 0", "x 하", "c "])
    precondition(screen.attributedSubstring(forProposedRange: NSRange(location: 1, length: 9), actualRange: &seen)?.string == " 하" && seen == NSRange(location: 1, length: 2))
    precondition(screen.attributedSubstring(forProposedRange: NSRange(location: 3, length: 1), actualRange: nil) == nil)
    precondition(wrote { screen.settle(true); put("ti"); put("tie", NSRange(location: 0, length: 2)); put("tiê", NSRange(location: 0, length: 3)) } == ["x ti", "c ", "x e", "c ", "k 0 67 0", "k 1 67 0", "x ê", "c "])
    precondition(wrote { put("\u{17}"); put("two\nlines") } == ["c ", "x two\nlines", "c "])
    // The list of words opens at the caret, or where somebody has tapped if the app does not know where that is.
    screen.size = NSSize(width: 400, height: 228); screen.handle("caret 100 20 104 40")
    precondition(screen.place == NSRect(x: 200, y: 40, width: 8, height: 40))
    screen.tapped = NSPoint(x: 30, y: 50); screen.handle("caret 0 0 400 228")
    precondition(screen.place == NSRect(x: 30, y: 38, width: 1, height: 24))
    screen.link = nil; close(mine); close(theirs)
    // The device sends the menu, and the window puts it in the menu bar with its keys.
    screen.buildMenu("group\0file\0File\nitem\0file\0open\0Open APK\0o\0P\ngroup\0device\0Device\nitem\0device\0quick\0Quick settings\0,\0P\nitem\0device\0full\0Full screen\0f\0PC\nitem\0device\0meter\0Show FPS\0F10\0\n")
    let top = NSApp.mainMenu!.items.map { $0.submenu!.items }
    precondition(top.map { $0.count } == [1, 3])
    precondition(top[0][0].title == "Open APK" && top[0][0].keyEquivalent == "o" && top[0][0].keyEquivalentModifierMask == .command)
    precondition(top[1][1].keyEquivalentModifierMask == [.command, .control] && top[1][2].keyEquivalent == "\u{f70d}" && top[1][2].keyEquivalentModifierMask == [])
    precondition(screen.keys["quick"]?.toolTip == "Quick settings")
    func expect(_ good: Bool, _ what: String) { if !good { print("FAILED: " + what); exit(1) } }
    // An engine that macOS has stopped never says that it has played what it got. That must not keep out what comes next.
    screen.audio = AVAudioEngine(); screen.player = AVAudioPlayerNode(); screen.queued = 9615
    _ = screen.listen()
    expect(screen.queued == 0, "sound that is never played keeps out what comes next")
    screen.hush()
    // Pictures and sound go on behind the question before a page opens.
    var went = false
    DispatchQueue.main.async { expect(app.modalWindow == nil, "a question stops everything until it is answered"); went = true }
    dock.orderFront(nil)
    screen.handle("askurl\0Open?\0http://localhost:9/\0Open\0Cancel")
    // (an old Mac takes its time to show it)
    let late = Date() + 10
    while !(went && dock.attachedSheet != nil), Date() < late { RunLoop.main.run(until: Date() + 0.05) }
    expect(went, "nothing goes on while a question is there")
    expect(dock.attachedSheet != nil, "there is no question")
    dock.endSheet(dock.attachedSheet!)
    dock.orderOut(nil)
    // A panel above the picture has its own pixels, and its corner stays where it is on the device.
    let all2 = NSRect(x: 0, y: 0, width: 400, height: 444), k = dock.backingScaleFactor
    dock.setContentSize(all2.size)
    p[0] = 0xff0000ff; for n in 12..<16 { p[n] = UInt32(0xff000000 + n) }
    screen.sharedSize = 64
    precondition(screen.frameData(header(2, 2, 0, 0, 2, 2)) && screen.area == NSRect(x: 0, y: 0, width: 400, height: 400))
    func corner(_ v: [UInt16]) -> Data { v.withUnsafeBytes { Data($0) } }
    screen.lay(corner([2, 1, 2, 2]))
    expect(screen.pane.frame == NSRect(x: 400 - 2 / k, y: 244, width: 2 / k, height: 2 / k), "the panel is at \(screen.pane.frame)")
    dock.setContentSize(NSSize(width: 200, height: 244))
    expect(screen.pane.frame == NSRect(x: 200 - 2 / k, y: 144, width: 2 / k, height: 2 / k), "the panel of a smaller window is at \(screen.pane.frame)")
    expect(screen.told == "look \(Int(160 * k)) \(100 * k)", "the window says: \(screen.told)")
    precondition(all.hitTest(NSPoint(x: 199.5, y: 144.5)) === screen)
    screen.lay(Data())
    precondition(screen.pane.superview == nil)
    // A gamepad: each button has its number, a stick needs more to go down than to stay there, and what was held when it came does not count.
    let rest = [Bool](repeating: false, count: 14)
    for i in 0..<14 { var b = rest; b[i] = true; precondition(Pad.bits(b, (0, 0), (0, 0), 0) == 1 << (i < 6 ? i : i + 2)) }
    precondition(Pad.bits(rest, (1, 0), (0, 1), 0) == 1 << 6 | 1 << 16 && Pad.bits(rest, (0, 1), (-1, 0), 0) == 1 << 7 | 1 << 18 && Pad.bits(rest, (0, 0), (1, -1), 0) == 1 << 19 | 1 << 17)
    precondition(Pad.bits(rest, (0.1, 0), (0, 0.5), 0) == 0 && Pad.bits(rest, (0.1, 0), (0, 0.5), -1) == 1 << 6 | 1 << 16)
    let pad = Pad(); var buttons: [Int] = [], down = rest
    pad.send = { d, k in buttons.append(d ? k : -k) }
    down[1] = true; pad.found(down, (0, 0), (0, 0)); pad.found(rest, (0, 0), (0, 0))
    pad.found(down, (0, 0), (0, 0)); pad.found(down, (0, 0), (1, 0)); pad.found(rest, (0, 0), (1, 0)); pad.letGo(); pad.letGo()
    expect(buttons == [801, 819, -801, -820], "a gamepad says \(buttons)")
    buf.deallocate()
    print("Frame tests OK"); exit(0)
}
app.setActivationPolicy(.regular)
// A phone stands up: the window opens as tall as the screen allows, with the shape of a phone
let vis = NSScreen.main?.visibleFrame ?? NSRect(x: 0, y: 0, width: 820, height: 660)
let wh = min(1050, (vis.height * 0.85).rounded())
let shape = NSRect(x: 0, y: 0, width: ((wh - Screen.bar) * 0.5625).rounded(), height: wh)
let window = NSWindow(contentRect: shape, styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
window.title = "Tinydroid"
window.collectionBehavior.insert(.fullScreenPrimary)
window.contentView = desk(screen, shape)
window.delegate = screen
app.delegate = screen
screen.registerForDraggedTypes([.fileURL])
window.center()
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(screen)
guard screen.connect() else {
    FileHandle.standardError.write(Data("TINYDROID_WINDOW_FD is missing\n".utf8))
    exit(2)
}
app.activate(ignoringOtherApps: true)
app.run()
