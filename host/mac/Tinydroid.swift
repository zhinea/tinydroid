// The Mac app: a window for the device, which is a process of its own (../src) and ends with this one. They talk through the web socket of --serve (../src/serve.rs), as the page
// in a browser does; only the pixels go through memory that both have (../src/mac/frame.rs). tools/app.sh builds it.
import AppKit
import AVFoundation
import UniformTypeIdentifiers

let packages = ["apk", "xapk", "apks", "apkm", "apk+"]
let frameSize = 16 << 20

/// What Android calls a key that has no text (android.view.KeyEvent), by its place on the keyboard
let special: [UInt16: Int] = [51: 67, 36: 66, 76: 66, 48: 61, 53: 4, 126: 19, 125: 20, 123: 21, 124: 22, 117: 112, 115: 122, 119: 123, 116: 92, 121: 93]
/// The digits of the top row, by their place, because some languages have other characters there
let digits: [UInt16: Int] = [29: 7, 18: 8, 19: 9, 20: 10, 21: 11, 23: 12, 22: 13, 26: 14, 28: 15, 25: 16]
/// Which key it is for the device, if it is one. While somebody writes, letters are text; otherwise they are keys as well, as games want them.
func keyCode(_ code: UInt16, _ letters: String?, writing: Bool) -> Int? {
    if let k = special[code] { return k }
    if writing { return nil }
    if code == 49 { return 62 }
    if let k = digits[code] { return k }
    guard let l = letters?.uppercased().unicodeScalars.first, ("A"..."Z").contains(l) else { return nil }
    return Int(l.value) - 65 + 29
}
/// The last address in what the device has printed: each one that starts to listen says where
func port(in log: String) -> Int? {
    guard let r = log.range(of: "http://localhost:", options: .backwards) else { return nil }
    let rest = log[r.upperBound...]
    guard let end = rest.firstIndex(of: "/") else { return nil }
    return Int(rest[..<end])
}

final class Screen: NSView, NSTextInputClient {
    var bitmap: NSBitmapImageRep?
    var shared: UnsafeRawPointer?
    var say: (String) -> Void = { _ in }
    var dropped: ([URL]) -> Void = { _ in }
    var resized: (NSSize) -> Void = { _ in }
    /// The device has a field for text in front, or its keyboard is up
    var typing = false { didSet { if typing != oldValue { inputContext?.discardMarkedText(); marked = "" } } }
    var keyboard = false
    var caret = NSRect.zero
    private var marked = ""
    private var held: [UInt16: Int] = [:]
    private var pressed = false

    override init(frame: NSRect) { super.init(frame: frame); registerForDraggedTypes([.fileURL]) }
    required init?(coder: NSCoder) { fatalError() }
    override var acceptsFirstResponder: Bool { true }
    override var isFlipped: Bool { true }
    override var isOpaque: Bool { true }

    // pictures

    /// Where the picture is: as big as it fits
    var area: NSRect {
        guard let b = bitmap else { return .zero }
        let k = min(bounds.width / b.size.width, bounds.height / b.size.height), w = b.size.width * k, h = b.size.height * k
        return NSRect(x: (bounds.width - w) / 2, y: (bounds.height - h) / 2, width: w, height: h)
    }
    override func draw(_ rect: NSRect) {
        NSColor.black.setFill()
        rect.fill()
        bitmap?.draw(in: area, from: .zero, operation: .copy, fraction: 1, respectFlipped: true, hints: [.interpolation: NSImageInterpolation.high.rawValue])
    }
    /// u16 width and height of the screen, then x, y, width and height of the part that is new. Its pixels are in the shared memory, or follow as rows of runs (count, colour).
    func picture(_ d: Data) -> Bool {
        guard d.count >= 12, d.count % 4 == 0 else { return false }
        return d.withUnsafeBytes { raw in
            let h = raw.bindMemory(to: UInt16.self).prefix(6).map(Int.init), (w, height, x, y, width, rows) = (h[0], h[1], h[2], h[3], h[4], h[5])
            guard w > 0, height > 0, w * height <= 16777216, x + width <= w, y + rows <= height else { return false }
            if bitmap?.pixelsWide != w || bitmap?.pixelsHigh != height {
                bitmap = NSBitmapImageRep(bitmapDataPlanes: nil, pixelsWide: w, pixelsHigh: height, bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: w * 4, bitsPerPixel: 32)
                guard let p = bitmap?.bitmapData else { return false }
                memset(p, 0, w * height * 4)
                resized(NSSize(width: w, height: height))
            }
            guard let pixels = bitmap?.bitmapData else { return false }
            if d.count == 12 && width > 0 && rows > 0 {
                guard let shared, w * height * 4 <= frameSize else { return false }
                // a copy, because the device goes on writing there after our "ok"
                for r in y..<(y + rows) { memcpy(pixels + (r * w + x) * 4, shared + (r * w + x) * 4, width * 4) }
                return true
            }
            let src = raw.bindMemory(to: UInt32.self)
            var i = 3
            for r in y..<(y + rows) {
                var col = x
                while col < x + width {
                    guard i < src.count else { return false }
                    let k = src[i], literal = k & 0x80000000 != 0, count = literal ? Int(k & 65535) : Int(k), words = literal ? count : 1
                    i += 1
                    guard count > 0, col + count <= x + width, i + words <= src.count else { return false }
                    let to = pixels.advanced(by: 4 * (r * w + col))
                    if literal { memcpy(to, src.baseAddress! + i, 4 * count) } else { memset_pattern4(to, src.baseAddress! + i, 4 * count) }
                    col += count; i += words
                }
            }
            return i == src.count
        }
    }

    // fingers

    private func point(_ e: NSEvent) -> String? {
        guard let b = bitmap, area.width > 0 else { return nil }
        let p = convert(e.locationInWindow, from: nil), k = b.size.width / area.width
        return "\(max(0, min(b.pixelsWide - 1, Int((p.x - area.minX) * k)))) \(max(0, min(b.pixelsHigh - 1, Int((p.y - area.minY) * k))))"
    }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func mouseDown(with e: NSEvent) {
        unmarkText(); inputContext?.discardMarkedText()
        if area.contains(convert(e.locationInWindow, from: nil)), let p = point(e) { pressed = true; say("t 0 " + p) }
    }
    override func mouseDragged(with e: NSEvent) { if pressed, let p = point(e) { say("t 2 " + p) } }
    override func mouseUp(with e: NSEvent) { if pressed, let p = point(e) { pressed = false; say("t 1 " + p) } }
    override func rightMouseDown(with e: NSEvent) { tap(4) }
    /// A trackpad says how far in points, a wheel in notches
    override func scrollWheel(with e: NSEvent) {
        let k: CGFloat = e.hasPreciseScrollingDeltas ? 1.4 : 46
        if e.scrollingDeltaX != 0 || e.scrollingDeltaY != 0, let p = point(e) { say("w \(p) \(k * e.scrollingDeltaX) \(k * e.scrollingDeltaY) \(e.hasPreciseScrollingDeltas ? 0 : 1)") }
    }

    // keys

    private var writing: Bool { typing || keyboard }
    func tap(_ k: Int) { say("k 0 \(k) 0"); say("k 1 \(k) 0") }
    override func keyDown(with e: NSEvent) {
        if e.keyCode == 109 { if !e.isARepeat { say("meter") }; return }
        // an input method that is in the middle of a word gets all keys
        if !hasMarkedText(), e.modifierFlags.isDisjoint(with: [.command, .option, .control]), let k = held[e.keyCode] ?? keyCode(e.keyCode, e.charactersIgnoringModifiers, writing: writing) {
            held[e.keyCode] = k
            say("k 0 \(k) \(e.modifierFlags.contains(.shift) ? 1 : 0)")
            return
        }
        interpretKeyEvents([e])
    }
    override func keyUp(with e: NSEvent) { if let k = held.removeValue(forKey: e.keyCode) { say("k 1 \(k) \(e.modifierFlags.contains(.shift) ? 1 : 0)") } }
    override func flagsChanged(with e: NSEvent) {
        // (a Mac does not say that a key comes up while Command is down)
        if e.modifierFlags.contains(.command) { release(); return }
        guard let (k, flag) = [56: (59, NSEvent.ModifierFlags.shift), 60: (60, .shift), 59: (113, .control)][Int(e.keyCode)] else { return }
        if held.removeValue(forKey: e.keyCode) != nil { say("k 1 \(k) 0") } else if !writing && e.modifierFlags.contains(flag) { held[e.keyCode] = k; say("k 0 \(k) 0") }
    }
    /// Somebody else gets the keys: nobody says any more that one of them comes up.
    func release() { for k in held.values { say("k 1 \(k) 0") }; held = [:] }
    override func resignFirstResponder() -> Bool { release(); return true }
    @objc func paste(_ sender: Any?) { if let t = NSPasteboard.general.string(forType: .string), !t.isEmpty { say("x " + t.replacingOccurrences(of: "\r\n", with: "\n")) } }

    // text, also from input methods, dead keys and the panel with emoji

    private func plain(_ s: Any) -> String { (s as? NSAttributedString)?.string ?? s as? String ?? "" }
    func insertText(_ string: Any, replacementRange: NSRange) { marked = ""; let t = plain(string); if !t.isEmpty { say("x " + t) } }
    func setMarkedText(_ string: Any, selectedRange: NSRange, replacementRange: NSRange) { marked = plain(string); say("c " + marked) }
    func unmarkText() { if !marked.isEmpty { say("x " + marked); marked = "" } }
    func hasMarkedText() -> Bool { !marked.isEmpty }
    func markedRange() -> NSRange { marked.isEmpty ? NSRange(location: NSNotFound, length: 0) : NSRange(location: 0, length: marked.utf16.count) }
    func selectedRange() -> NSRange { NSRange(location: marked.utf16.count, length: 0) }
    func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
    func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? { nil }
    func characterIndex(for point: NSPoint) -> Int { NSNotFound }
    /// The list of words of an input method opens at the caret.
    func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
        guard let b = bitmap, let window else { return .zero }
        let k = area.width / b.size.width, r = NSRect(x: area.minX + caret.minX * k, y: area.minY + caret.minY * k, width: max(1, caret.width * k), height: max(8, caret.height * k))
        return window.convertToScreen(convert(r, to: nil))
    }
    /// (what is a key for us never comes here, and for the others there is nothing to do, not even a beep)
    override func doCommand(by selector: Selector) {}

    // files

    private func files(_ i: NSDraggingInfo) -> [URL] { i.draggingPasteboard.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] ?? [] }
    override func draggingEntered(_ i: NSDraggingInfo) -> NSDragOperation { files(i).isEmpty ? [] : .copy }
    override func performDragOperation(_ i: NSDraggingInfo) -> Bool { let l = files(i); dropped(l); return !l.isEmpty }
}

/// A port where adb looks for emulators by itself. An emulator that runs has the first one, and the next is as good.
func adbPort() -> Int? {
    stride(from: 5555, through: 5585, by: 2).first { p in
        let s = Darwin.socket(AF_INET, SOCK_STREAM, 0)
        defer { close(s) }
        // (as the device does it, or a port that somebody has just left would count as taken)
        var on: Int32 = 1, a = sockaddr_in()
        setsockopt(s, SOL_SOCKET, SO_REUSEADDR, &on, 4)
        a.sin_family = sa_family_t(AF_INET); a.sin_port = in_port_t(p).bigEndian; a.sin_addr.s_addr = inet_addr("127.0.0.1")
        return withUnsafePointer(to: &a) { $0.withMemoryRebound(to: sockaddr.self, capacity: 1) { bind(s, $0, socklen_t(MemoryLayout<sockaddr_in>.size)) } } == 0
    }
}

/// The process that is the device
final class Device {
    let process = Process(), log: URL, frame: URL
    var shared: UnsafeRawPointer?
    /// `more`: options from the command line, as in `open Tinydroid.app --args --offline`
    init(_ program: URL, image: URL, storage: URL, more: [String]) throws {
        try FileManager.default.createDirectory(at: storage, withIntermediateDirectories: true)
        log = storage.appendingPathComponent("tinydroid.log")
        frame = FileManager.default.temporaryDirectory.appendingPathComponent("tinydroid-\(UUID().uuidString)")
        let f = open(frame.path, O_RDWR | O_CREAT | O_EXCL | O_NOFOLLOW, 0o600)
        guard f >= 0, ftruncate(f, off_t(frameSize)) == 0, let p = mmap(nil, frameSize, PROT_READ, MAP_SHARED, f, 0), p != MAP_FAILED else { throw CocoaError(.fileWriteUnknown) }
        close(f)
        shared = UnsafeRawPointer(p)
        // both ends of its output go into the log, not through here: so the device can save and end in peace if this process is gone
        let l = open(log.path, O_WRONLY | O_CREAT | O_TRUNC | O_APPEND, 0o600)
        guard l >= 0 else { throw CocoaError(.fileWriteNoPermission) }
        let out = FileHandle(fileDescriptor: l, closeOnDealloc: true)
        process.executableURL = program
        // a Mac has at least 8 GB: games and debug builds need not have their memory packed all the time. (An option that comes later counts.)
        process.arguments = ["--sys", image.path, "--data", storage.path, "--serve", "0", "--net", "--budget", "512"] + (more.contains("--adb") || more.contains("--no-adb") ? [] : adbPort().map { ["--adb", String($0)] } ?? []) + more
        process.standardInput = FileHandle.nullDevice; process.standardOutput = out; process.standardError = out
        var e = ProcessInfo.processInfo.environment
        e["TINYDROID_FRAME"] = frame.path
        // whoever starts an app in the Finder has no LANG
        if e["LC_ALL"] == nil && e["LANG"] == nil {
            let one = { (l: String) in let c = Locale(identifier: l); return [c.languageCode ?? "en", c.regionCode ?? Locale.current.regionCode].compactMap { $0 }.joined(separator: "_") }
            let l = Locale.preferredLanguages.map(one)
            // (LANGUAGE has all of them, because it comes before the other one)
            e["LANG"] = (l.first ?? "en_US") + ".UTF-8"; e["LANGUAGE"] = l.joined(separator: ":")
        }
        process.environment = e
        do { try process.run() } catch { clean(); throw error }
    }
    var text: String { (try? Data(contentsOf: log)).map { String(decoding: $0, as: UTF8.self) } ?? "" }
    func clean() { try? FileManager.default.removeItem(at: frame) }
}

/// Files on their way into the device: a piece goes when it has written the one before.
final class Gifts {
    var say: (String) -> Void = { _ in }, give: (Data) -> Void = { _ in }, problem: (String) -> Void = { _ in }
    private var wait: [URL] = [], file: FileHandle?, left = 0, opens = false
    func add(_ l: [URL]) { wait += l; next() }
    /// The device is there, or here again after it has opened the app that came last.
    func ready() { opens = false; next() }
    /// The connection is gone, and what was on its way with it
    func stop() { file = nil; opens = false }
    func more() {
        guard let f = file else { return }
        guard left > 0 else { return done() }
        guard let d = try? f.read(upToCount: min(left, 32768)), !d.isEmpty else { file = nil; say("done"); problem("The file could not be read."); return next() }
        left -= d.count
        give(d)
    }
    private func done() { file = nil; say("done"); next() }
    var connected = false
    private func next() {
        guard connected, file == nil, !opens, !wait.isEmpty else { return }
        let u = wait.removeFirst()
        guard let v = try? u.resourceValues(forKeys: [.fileSizeKey, .isRegularFileKey]), v.isRegularFile == true, let n = v.fileSize, let f = try? FileHandle(forReadingFrom: u) else { problem("\(u.lastPathComponent) is not a file that can be read."); return next() }
        file = f; left = n
        opens = packages.contains { u.lastPathComponent.lowercased().hasSuffix("." + $0) }
        // (if it says nothing, the app could not be opened, and the next one may come)
        if opens { DispatchQueue.main.asyncAfter(deadline: .now() + 30) { [weak self] in if let s = self, s.file == nil, s.opens { s.ready() } } }
        say("file \(n) \(u.lastPathComponent)")
        more()
    }
}

final class App: NSObject, NSApplicationDelegate, NSWindowDelegate, URLSessionDelegate {
    let screen = Screen(frame: NSRect(x: 0, y: 0, width: 405, height: 720)), gifts = Gifts()
    var window: NSWindow!, device: Device?, socket: URLSessionWebSocketTask?, quitting = false, full = false
    let audio = AVAudioEngine(), player = AVAudioPlayerNode(), format = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 2)!
    var queued = 0, heard = Date.distantPast
    lazy var session: URLSession = { let c = URLSessionConfiguration.ephemeral; c.timeoutIntervalForRequest = 1e9; c.timeoutIntervalForResource = 1e9; c.connectionProxyDictionary = [:]; return URLSession(configuration: c) }()
    let folder = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Tinydroid")

    func applicationDidFinishLaunching(_ n: Notification) {
        window = NSWindow(contentRect: screen.frame, styleMask: [.titled, .closable, .miniaturizable, .resizable], backing: .buffered, defer: false)
        window.title = "Tinydroid"; window.contentView = screen; window.delegate = self; window.isReleasedWhenClosed = false; window.collectionBehavior = .fullScreenPrimary
        window.center(); window.makeKeyAndOrderFront(nil); window.makeFirstResponder(screen)
        screen.say = { [weak self] in self?.say($0) }
        screen.dropped = { [weak self] in self?.gifts.add($0) }
        screen.resized = { [weak self] in self?.fit($0) }
        gifts.say = { [weak self] in self?.say($0) }
        gifts.give = { [weak self] in self?.socket?.send(.data($0)) { _ in } }
        gifts.problem = { [weak self] in self?.tell("The file was not copied", $0) }
        audio.attach(player); audio.connect(player, to: audio.mainMixerNode, format: format)
        NSApp.activate(ignoringOtherApps: true)
        start()
    }

    // the device

    func start() {
        let own = Bundle.main.bundleURL.appendingPathComponent("Contents")
        let images = [own.appendingPathComponent("Resources/image"), folder.appendingPathComponent("image")]
        guard let image = images.first(where: { FileManager.default.fileExists(atPath: $0.appendingPathComponent("system").path) }) else {
            tell("Android is missing", "This app was built without the system image. Build it again with tools/app.sh <image folder>, or put the folder \"image\" into \(folder.path).")
            return NSApp.terminate(nil)
        }
        do { device = try Device(own.appendingPathComponent("Helpers/tinydroid"), image: image, storage: folder.appendingPathComponent("storage"), more: options()) }
        catch { tell("Tinydroid can't start", error.localizedDescription); return NSApp.terminate(nil) }
        screen.shared = device?.shared
        device?.process.terminationHandler = { [weak self] p in DispatchQueue.main.async { self?.ended(p.terminationStatus) } }
        connect()
    }
    /// (macOS has some of its own for whoever starts an app from Xcode or a terminal: -NSName value)
    func options() -> [String] { let a = Array(CommandLine.arguments.dropFirst()); return a.firstIndex { $0.hasPrefix("--") }.map { Array(a[$0...]) } ?? [] }
    func ended(_ code: Int32) {
        device?.clean()
        if quitting { return NSApp.reply(toApplicationShouldTerminate: true) }
        // (a device that ends by itself has said why in its last lines)
        let last = device?.text.split(separator: "\n").suffix(4).joined(separator: "\n") ?? ""
        device = nil
        tell(code == 3 ? "Tinydroid is already running" : "Tinydroid has ended", last)
        NSApp.terminate(nil)
    }
    func connect() {
        guard let d = device, d.process.isRunning, !quitting else { return }
        guard let p = port(in: d.text) else { return again(0.05) }
        var r = URLRequest(url: URL(string: "ws://127.0.0.1:\(p)/ws")!)
        r.setValue("http://127.0.0.1:\(p)", forHTTPHeaderField: "Origin")
        r.setValue("1", forHTTPHeaderField: "X-Tinydroid-App")
        let s = session.webSocketTask(with: r)
        s.maximumMessageSize = 80 << 20
        socket = s
        s.resume()
        receive(s)
        say("sound")
    }
    func again(_ t: Double) { DispatchQueue.main.asyncAfter(deadline: .now() + t) { [weak self] in self?.connect() } }
    func say(_ t: String) { socket?.send(.string(t)) { _ in } }
    func receive(_ s: URLSessionWebSocketTask) {
        s.receive { [weak self] r in DispatchQueue.main.async {
            guard let self, s === self.socket else { return }
            switch r {
            case .failure:
                self.socket = nil; self.gifts.connected = false; self.gifts.stop()
                return self.again(0.3)
            case .success(.data(let d)):
                if d.count >= 4 && d[0] == 0 && d[1] == 0 { self.hear(d) } else { if self.screen.picture(d) { self.screen.needsDisplay = true } else { NSLog("a picture that makes no sense") }; self.say("ok") }
            case .success(.string(let t)): self.heard(t)
            default: break
            }
            self.receive(s)
        } }
    }
    func heard(_ t: String) {
        let w = t.split(separator: " ", maxSplits: 1, omittingEmptySubsequences: false).map(String.init), v = w.count > 1 ? w[1] : ""
        switch w[0] {
        // the first word to whoever is new, also from the next process
        case "fps": gifts.connected = true; gifts.ready()
        case "more": gifts.more()
        case "typing": screen.typing = v == "1"
        case "keyboard": screen.keyboard = v == "1"
        case "caret": let n = v.split(separator: " ").compactMap { Double($0) }; if n.count == 4 { screen.caret = NSRect(x: n[0], y: n[1], width: n[2] - n[0], height: n[3] - n[1]) }
        case "full": if v.hasPrefix("1") != full { window.toggleFullScreen(nil) }
        case "pick": choose(nil)
        case "reveal": NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: v)])
        case "url": if let u = URL(string: v), ["http", "https"].contains(u.scheme?.lowercased()), ask("An app wants to open this page in the browser", String(v.prefix(300)), "Open") { NSWorkspace.shared.open(u) }
        default: break
        }
    }

    // sound: 48 kHz, left and right in turn. The computer's own part of it runs only while there is some.

    func hear(_ d: Data) {
        let n = (d.count - 4) / 4
        guard n > 0, n <= 48000, queued < 9600, let b = AVAudioPCMBuffer(pcmFormat: format, frameCapacity: UInt32(n)) else { return }
        if !audio.isRunning { do { try audio.start() } catch { return } }
        if !player.isPlaying { player.play() }
        b.frameLength = UInt32(n)
        d.withUnsafeBytes { raw in let p = raw.bindMemory(to: Int16.self); for c in 0...1 { let to = b.floatChannelData![c]; for i in 0..<n { to[i] = Float(p[2 + i * 2 + c]) / 32768 } } }
        queued += n; heard = Date()
        player.scheduleBuffer(b) { DispatchQueue.main.async { self.queued -= n } }
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { if self.audio.isRunning && Date().timeIntervalSince(self.heard) > 4.9 { self.player.stop(); self.audio.stop() } }
    }

    // the window

    /// The device has another size, or lies now: the window keeps its area, and stays on the monitor.
    func fit(_ s: NSSize) {
        window.contentAspectRatio = s
        guard !full, let most = (window.screen ?? NSScreen.main)?.visibleFrame.insetBy(dx: 10, dy: 30) else { return }
        let now = screen.bounds.size, k = min((now.width * now.height / (s.width * s.height)).squareRoot(), most.width / s.width, most.height / s.height)
        let old = window.frame; var f = window.frameRect(forContentRect: NSRect(x: 0, y: 0, width: (s.width * k).rounded(), height: (s.height * k).rounded()))
        f.origin = NSPoint(x: min(max(old.midX - f.width / 2, most.minX), most.maxX - f.width), y: min(max(old.maxY - f.height, most.minY - 20), most.maxY + 20 - f.height))
        window.setFrame(f, display: true)
    }
    func windowDidEnterFullScreen(_ n: Notification) { full = true }
    func windowDidExitFullScreen(_ n: Notification) { full = false }
    func windowDidResignKey(_ n: Notification) { screen.release() }
    func windowShouldClose(_ w: NSWindow) -> Bool { NSApp.terminate(nil); return false }
    /// The device sees that the window is gone, lets the app in front save, and ends.
    func applicationShouldTerminate(_ a: NSApplication) -> NSApplication.TerminateReply {
        guard let d = device, d.process.isRunning else { return .terminateNow }
        if quitting { return .terminateLater }
        quitting = true
        window.orderOut(nil)
        // (one that nobody has reached yet cannot see that)
        if let s = socket, gifts.connected { s.cancel(with: .goingAway, reason: nil) } else { d.process.terminate() }
        DispatchQueue.main.asyncAfter(deadline: .now() + 6) { if d.process.isRunning { d.process.terminate() } }
        return .terminateLater
    }
    func application(_ a: NSApplication, open l: [URL]) { gifts.add(l.filter { $0.isFileURL }) }
    func applicationSupportsSecureRestorableState(_ a: NSApplication) -> Bool { true }
    func tell(_ what: String, _ why: String) { let a = NSAlert(); a.messageText = what; a.informativeText = why; a.runModal() }
    func ask(_ what: String, _ why: String, _ yes: String) -> Bool { let a = NSAlert(); a.messageText = what; a.informativeText = why; a.addButton(withTitle: yes); a.addButton(withTitle: "Cancel"); return a.runModal() == .alertFirstButtonReturn }

    // the menu

    @objc func choose(_ s: Any?) {
        let p = NSOpenPanel(); p.allowsMultipleSelection = true; p.message = "Apps are installed, other files go to Downloads."
        // (no sheet: that would be wider than the window)
        p.begin { if $0 == .OK { self.gifts.add(p.urls) } }
    }
    @objc func key(_ s: NSMenuItem) { screen.tap(s.tag) }
    @objc func turn(_ s: Any?) { say("turn") }
    @objc func meter(_ s: Any?) { say("meter") }
    @objc func storage(_ s: Any?) { NSWorkspace.shared.open(folder.appendingPathComponent("storage")) }
    func menu() -> NSMenu {
        let bar = NSMenu()
        func add(_ title: String, _ l: [NSMenuItem]) { let i = NSMenuItem(), m = NSMenu(title: title); l.forEach(m.addItem); i.submenu = m; bar.addItem(i) }
        func item(_ t: String, _ a: Selector, _ k: String, to: AnyObject? = nil, tag: Int = 0) -> NSMenuItem { let i = NSMenuItem(title: t, action: a, keyEquivalent: k); i.target = to; i.tag = tag; return i }
        add("Tinydroid", [item("About Tinydroid", #selector(NSApplication.orderFrontStandardAboutPanel(_:)), ""), .separator(), item("Hide Tinydroid", #selector(NSApplication.hide(_:)), "h"), .separator(), item("Quit Tinydroid", #selector(NSApplication.terminate(_:)), "q")])
        add("File", [item("Install App or Copy File…", #selector(choose), "o", to: self), item("Show Storage in Finder", #selector(storage), "", to: self), .separator(), item("Close", #selector(NSWindow.performClose(_:)), "w")])
        add("Edit", [item("Paste", #selector(Screen.paste(_:)), "v")])
        add("Device", [item("Back", #selector(key), "[", to: self, tag: 4), item("Home", #selector(key), "1", to: self, tag: 3), item("Rotate", #selector(turn), "t", to: self), .separator(), item("Show Frames per Second", #selector(meter), "", to: self)])
        add("Window", [item("Minimize", #selector(NSWindow.performMiniaturize(_:)), "m"), item("Enter Full Screen", #selector(NSWindow.toggleFullScreen(_:)), "f")])
        bar.items.last?.submenu?.items.last?.keyEquivalentModifierMask = [.command, .control]
        return bar
    }
}

if CommandLine.arguments.contains("--test") {
    func check(_ ok: Bool, _ what: String) { if !ok { print("FAILED: \(what)"); exit(1) } }
    func packet(_ w: [UInt32]) -> Data { w.withUnsafeBytes { Data($0) } }
    let s = Screen(frame: NSRect(x: 0, y: 0, width: 600, height: 400))
    check(s.picture(packet([0x10003, 0, 0x10003, 2, 0xff0000ff, 0x80000001, 0xff112233])) && s.bitmap!.bitmapData![8] == 0x33, "runs of pixels")
    check(!s.picture(packet([0x10003, 0, 0x10003, 4, 0])) && !s.picture(packet([0x10003, 0, 0x10003, 0x80000003])), "runs that are too long")
    check(s.area == NSRect(x: 0, y: 100, width: 600, height: 200), "where the picture is")
    check(s.picture(packet([0x20002, 0, 0x20002, 0x80000002, 1, 2, 0x80000002, 3, 4])) && s.picture(packet([0x20002, 0x10001, 0x10001, 0x80000001, 9])), "a part of the picture")
    check(s.bitmap!.bitmapData![12] == 9 && s.bitmap!.bitmapData![8] == 3, "only that part")
    check(!s.picture(packet([0x20002, 0, 0x20002])), "no shared memory")
    let m = UnsafeMutableRawPointer.allocate(byteCount: frameSize, alignment: 4096); memset(m, 7, 16); s.shared = UnsafeRawPointer(m)
    check(s.picture(packet([0x20002, 0, 0x10001])) && s.bitmap!.bitmapData![0] == 7 && s.bitmap!.bitmapData![4] == 2, "shared memory")
    check(port(in: "a\nhttp://localhost:80/\nhttp://localhost:4711/\nb") == 4711 && port(in: "http://localhost:47") == nil && port(in: "") == nil, "the port")
    check(keyCode(0, "a", writing: false) == 29 && keyCode(0, "a", writing: true) == nil && keyCode(36, "\r", writing: true) == 66 && keyCode(29, "à", writing: false) == 7 && keyCode(0, "ф", writing: false) == nil, "keys")
    var said: [String] = []; s.say = { said.append($0) }
    s.setMarkedText("ni", selectedRange: NSRange(), replacementRange: NSRange()); check(s.hasMarkedText(), "half a word")
    s.insertText("你", replacementRange: NSRange()); check(said == ["c ni", "x 你"] && !s.hasMarkedText(), "a word of an input method: \(said)")
    let g = Gifts(), f = FileManager.default.temporaryDirectory.appendingPathComponent("tinydroid test.txt"); try! Data(count: 40000).write(to: f)
    var pieces: [Int] = []; said = []; g.say = { said.append($0) }; g.give = { pieces.append($0.count) }
    g.add([f]); check(said.isEmpty, "nothing before the device is there"); g.connected = true; g.ready(); g.more(); g.more()
    check(said == ["file 40000 tinydroid test.txt", "done"] && pieces == [32768, 7232], "a file in pieces: \(said) \(pieces)")
    try? FileManager.default.removeItem(at: f)
    print("all right"); exit(0)
}
// a key that is held repeats, instead of offering its accents
UserDefaults.standard.register(defaults: ["ApplePressAndHoldEnabled": false])
let delegate = App(), app = NSApplication.shared
app.setActivationPolicy(.regular)
app.delegate = delegate
app.mainMenu = delegate.menu()
app.run()
