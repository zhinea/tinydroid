import AppKit
import Network
import Security

final class Screen: NSView, NSWindowDelegate {
    var conn: NWConnection?
    var bitmap: NSBitmapImageRep?
    var readyForDrop = false
    var failures = 0
    var netOn = true
    weak var bar: NavBar?
    let shared: UnsafeMutableRawPointer? = {
        guard let path = ProcessInfo.processInfo.environment["TINYDROID_FRAME"] else { return nil }
        let fd = Darwin.open(path, O_RDONLY | O_NOFOLLOW)
        guard fd >= 0 else { return nil }
        defer { close(fd) }
        var info = stat()
        guard fstat(fd,&info) == 0, info.st_uid == geteuid(), info.st_mode & 0o077 == 0,
              info.st_mode & S_IFMT == S_IFREG, info.st_size == 16 << 20 else { return nil }
        let ptr = mmap(nil,16 << 20,PROT_READ,MAP_SHARED,fd,0)
        return ptr == MAP_FAILED ? nil : ptr
    }()
    deinit { if let shared { munmap(shared,16 << 20) } }
    var sharedFrames = 0
    override var acceptsFirstResponder: Bool { true }
    override var isFlipped: Bool { true }
    var area: NSRect {
        guard let b = bitmap else { return .zero }
        let scale = min(bounds.width/b.size.width, bounds.height/b.size.height)
        let w = b.size.width*scale, h = b.size.height*scale
        return NSRect(x:(bounds.width-w)/2,y:(bounds.height-h)/2,width:w,height:h)
    }
    override func draw(_ rect: NSRect) {
        NSColor.black.setFill()
        rect.fill()
        bitmap?.draw(in: area, from: .zero, operation: .copy, fraction: 1, respectFlipped: true, hints: nil)
    }
    func send(_ text: String) {
        guard let c = conn else { return }
        let d = Array(text.utf8)
        var mask = [UInt8](repeating: 0, count: 4); _ = SecRandomCopyBytes(kSecRandomDefault, 4, &mask)
        var frame: [UInt8] = [0x81]
        if d.count < 126 { frame.append(UInt8(d.count) | 0x80) }
        else if d.count < 65536 { frame.append(126 | 0x80); frame.append(UInt8((d.count >> 8) & 0xff)); frame.append(UInt8(d.count & 0xff)) }
        else { frame.append(127 | 0x80); let n = UInt64(d.count); for i in stride(from: 56, through: 0, by: -8) { frame.append(UInt8((n >> i) & 0xff)) } }
        frame.append(contentsOf: mask)
        for i in 0..<d.count { frame.append(d[i] ^ mask[i % 4]) }
        c.send(content: Data(frame), completion: .contentProcessed { _ in })
    }
    func connect() {
        if failures > 20 { window?.title = "Tinydroid · No connection"; NSApp.terminate(nil); return }
        let port = UInt16(ProcessInfo.processInfo.environment["TINYDROID_WINDOW_PORT"] ?? "8080") ?? 8080
        let c = NWConnection(host: "127.0.0.1", port: NWEndpoint.Port(rawValue: port)!, using: .tcp)
        conn = c
        c.stateUpdateHandler = { [weak self] st in
            if case .failed(let e) = st { NSLog("ws: %@", e.localizedDescription); self?.dropAndReconnect(c) }
        }
        c.start(queue: .global(qos: .userInitiated))
        var req = "GET /ws HTTP/1.1\r\nHost: 127.0.0.1:\(port)\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nOrigin: http://127.0.0.1:\(port)\r\n"
        if shared != nil { req += "X-TinyDroid-Frame: 1\r\n" }
        req += "\r\n"
        c.send(content: Data(req.utf8), completion: .contentProcessed { [weak self] err in
            if err != nil { self?.dropAndReconnect(c); return }
            self?.readHTTP(c, Data())
        })
    }
    func dropAndReconnect(_ c: NWConnection) {
        DispatchQueue.main.async {
            guard c === self.conn else { return }
            self.conn = nil
            self.window?.title = "Tinydroid · Connecting…"
            self.failures += 1
            c.cancel()
            DispatchQueue.main.asyncAfter(deadline:.now()+0.5) {
                guard self.window != nil else { return }
                self.connect()
            }
        }
    }
    func readHTTP(_ c: NWConnection, _ buf: Data) {
        c.receive(minimumIncompleteLength: 1, maximumLength: 65536) { [weak self] data, _, _, err in
            guard let self, c === self.conn else { return }
            if err != nil || data == nil { self.dropAndReconnect(c); return }
            var b = buf; b.append(data!)
            if let r = b.range(of: Data("\r\n\r\n".utf8)) {
                let rest = b[r.upperBound...]
                self.readFrame(c, Data(rest), opcode: 0, body: Data())
            } else if b.count < 65536 {
                self.readHTTP(c, b)
            } else {
                self.dropAndReconnect(c)
            }
        }
    }
    func readExact(_ c: NWConnection, _ need: Int, _ got: Data, _ done: @escaping (Data) -> Void) {
        if got.count >= need { done(got); return }
        c.receive(minimumIncompleteLength: 1, maximumLength: max(1, need - got.count)) { [weak self] data, _, _, err in
            guard let self, c === self.conn else { return }
            if err != nil || data == nil { self.dropAndReconnect(c); return }
            var b = got; b.append(data!); self.readExact(c, need, b, done)
        }
    }
    func readFrame(_ c: NWConnection, _ buf: Data, opcode: Int, body: Data) {
        readExact(c, 2, buf) { [weak self] b in
            guard let self, c === self.conn else { return }
            let bytes = [UInt8](b)
            let b0 = bytes[0], b1 = bytes[1]
            let fin = (b0 & 0x80) != 0
            let op = Int(b0 & 0x0f)
            var ln = Int(b1 & 0x7f)
            let hdrLen = ln == 126 ? 4 : ln == 127 ? 10 : 2
            self.readExact(c, hdrLen, b) { b2 in
                guard c === self.conn else { return }
                let bb = [UInt8](b2)
                var off = 2
                if ln == 126 { ln = Int(bb[2]) << 8 | Int(bb[3]); off = 4 }
                else if ln == 127 { ln = 0; for i in 0..<8 { ln = (ln << 8) | Int(bb[2+i]) }; off = 10 }
                let rest = b2.dropFirst(off)
                self.readExact(c, ln, Data(rest)) { b3 in
                    guard c === self.conn else { return }
                    let payload = b3.prefix(ln)
                    let remain = Data(b3.dropFirst(ln))
                    let curOp = op != 0 ? op : opcode
                    var curBody = body; curBody.append(payload)
                    if op == 8 { self.dropAndReconnect(c); return }
                    if op == 9 { /* ping - ignore; server doesn't need pong from client */ self.readFrame(c, remain, opcode: curOp, body: curBody); return }
                    if fin {
                        if curOp == 1, let text = String(data: curBody, encoding: .utf8) {
                            DispatchQueue.main.async {
                                guard c === self.conn else { return }
                                if text.hasPrefix("net ") { self.netOn = text.dropFirst(4) == "1"; self.bar?.needsDisplay = true }
                            }
                        } else if curOp == 2 {
                            let data = curBody
                            DispatchQueue.main.async {
                                guard c === self.conn else { return }
                                if self.frameData(data) { self.failures = 0; self.needsDisplay = true; self.send("ok") }
                                else { NSLog("Invalid frame"); self.dropAndReconnect(c); return }
                            }
                        }
                        self.readFrame(c, remain, opcode: 0, body: Data())
                    } else {
                        self.readFrame(c, remain, opcode: curOp, body: curBody)
                    }
                }
            }
        }
    }
    func frameData(_ d: Data) -> Bool {
        guard d.count >= 12, d.count%4 == 0 else { return false }
        return d.withUnsafeBytes { raw in
            let h = raw.bindMemory(to:UInt16.self)
            let w = Int(h[0]), height = Int(h[1]), x = Int(h[2]), y = Int(h[3]), width = Int(h[4]), rows = Int(h[5])
            guard w > 0, height > 0, w*height <= 16777216, x+width <= w, y+rows <= height else { return false }
            if bitmap?.pixelsWide != w || bitmap?.pixelsHigh != height {
                bitmap = NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:w,pixelsHigh:height,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:w*4,bitsPerPixel:32)
                guard let pixels = bitmap?.bitmapData else { return false }
                memset(pixels,0,w*height*4)
                window?.title = "Tinydroid · Intel   \(w) × \(height)"
                NSLog("Frame %dx%d",w,height)
            }
            guard let pixels = bitmap?.bitmapData else { return false }
            if d.count == 12 {
                guard let shared, w*height <= 4194304, width > 0, rows > 0 else { return false }
                // Keep a private image for redraws after the server receives "ok".
                for row in y..<(y+rows) {
                    let offset = (row*w+x)*4
                    memcpy(pixels+offset, shared+offset, width*4)
                }
                sharedFrames += 1
                if sharedFrames == 1 { NSLog("AppKit: shared frame received") }
                return true
            }
            let src = raw.bindMemory(to:UInt32.self)
            var i = 3
            for row in y..<(y+rows) {
                var col = x
                while col < x+width {
                    guard i < src.count else { return false }
                    let k = src[i]; i += 1
                    let literal = k & 0x80000000 != 0
                    let count = literal ? Int(k & 65535) : Int(k)
                    let words = literal ? count : 1
                    guard count > 0, col+count <= x+width, i+words <= src.count else { return false }
                    let dest = pixels.advanced(by:4*(row*w+col))
                    if literal { memcpy(dest,src.baseAddress!+i,4*count) }
                    else { memset_pattern4(dest,src.baseAddress!+i,4*count) }
                    col += count; i += words
                }
            }
            return i == src.count
        }
    }
    func point(_ event: NSEvent) -> String? {
        guard let b = bitmap, area.width > 0 else { return nil }
        let p = convert(event.locationInWindow,from:nil)
        let x = max(0,min(b.pixelsWide-1,Int((p.x-area.minX)*b.size.width/area.width)))
        let y = max(0,min(b.pixelsHigh-1,Int((p.y-area.minY)*b.size.height/area.height)))
        return "\(x) \(y)"
    }
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
    override func rightMouseDown(with event: NSEvent) { tap(4) }
    var pressed = false
    var release: String?
    func finishTouch() {
        if let p = release { send("t 1 "+p); release = nil }
    }
    var gesture = 0
    var downAt = 0.0
    var lastInput = ""
    override func mouseDown(with e: NSEvent) {
        if area.contains(convert(e.locationInWindow,from:nil)), let p = point(e) { finishTouch(); gesture += 1; pressed = true; downAt = ProcessInfo.processInfo.systemUptime; send("t 0 "+p) }
    }
    override func mouseDragged(with e: NSEvent) { if pressed, let p = point(e) { send("t 2 "+p) } }
    override func mouseUp(with e: NSEvent) {
        guard pressed, let p = point(e) else { return }
        pressed = false
        release = p
        // Keep a quick click down until the game can sample it on another frame.
        let id = gesture
        let delay = max(0,0.24 - (ProcessInfo.processInfo.systemUptime - downAt))
        if delay > 0.10 {
            DispatchQueue.main.asyncAfter(deadline:.now()+0.10) {
                if self.gesture == id, self.release != nil { self.send("t 2 "+p) }
            }
        }
        DispatchQueue.main.asyncAfter(deadline:.now()+delay) { if self.gesture == id { self.finishTouch() } }
    }
    override func scrollWheel(with e: NSEvent) {
        let scale: CGFloat = e.hasPreciseScrollingDeltas ? 1.4 : 46
        if let p = point(e) { send("w \(p) \(scale*e.scrollingDeltaX) \(scale*e.scrollingDeltaY) 0") }
    }
    @objc func key(_ sender: AnyObject) { let tag = (sender as? NSControl)?.tag ?? (sender as? NSMenuItem)?.tag ?? 4; tap(tag) }
    func tap(_ k: Int) { send("k 0 \(k) 0"); send("k 1 \(k) 0") }
    @objc func turnScreen() { send("turn") }
    @objc func reconnect() { conn?.cancel(); conn = nil; bitmap = nil; connect() }
    @objc func openApk() {
        let p = NSOpenPanel()
        p.allowsMultipleSelection = false
        p.canChooseDirectories = false
        if p.runModal() == .OK, let u = p.url { sendFile(path: u.path) }
    }
    @objc func toggleFullscreen() { NSApp.keyWindow?.toggleFullScreen(nil) }
    @objc func toggleNet() { netOn = !netOn; bar?.needsDisplay = true; send("net") }
    override func keyDown(with e: NSEvent) {
        if let k = [53:4,36:66,51:67,48:61,123:21,124:22,125:20,126:19][Int(e.keyCode)] { tap(k) }
        else if !e.modifierFlags.contains(.command), let text = e.characters { lastInput = text; send("x "+text) }
    }
    @objc func copyInput() {
        let pb = NSPasteboard.general
        pb.clearContents()
        if !lastInput.isEmpty { pb.setString(lastInput, forType: NSPasteboard.PasteboardType.string) }
    }
    @objc func paste() {
        if let t = NSPasteboard.general.string(forType: NSPasteboard.PasteboardType.string), !t.isEmpty { send("x "+t) }
    }
    func sendData(_ data: Data) {
        guard let c = conn else { return }
        let d = [UInt8](data)
        var mask = [UInt8](repeating: 0, count: 4); _ = SecRandomCopyBytes(kSecRandomDefault, 4, &mask)
        var frame: [UInt8] = [0x82]
        if d.count < 126 { frame.append(UInt8(d.count) | 0x80) }
        else if d.count < 65536 { frame.append(126 | 0x80); frame.append(UInt8((d.count >> 8) & 0xff)); frame.append(UInt8(d.count & 0xff)) }
        else { frame.append(127 | 0x80); let n = UInt64(d.count); for i in stride(from: 56, through: 0, by: -8) { frame.append(UInt8((n >> i) & 0xff)) } }
        frame.append(contentsOf: mask)
        for i in 0..<d.count { frame.append(d[i] ^ mask[i % 4]) }
        let sem = DispatchSemaphore(value: 0)
        c.send(content: Data(frame), completion: .contentProcessed { _ in sem.signal() })
        _ = sem.wait(timeout: .now() + 30)
    }
    func sendFile(path: String) {
        let url = URL(fileURLWithPath: path)
        let name = url.lastPathComponent
        let size = (try? url.resourceValues(forKeys: [.fileSizeKey]).fileSize) ?? 0
        send("file \(size) \(name)")
        DispatchQueue.global(qos: .userInitiated).async { [weak self] in
            guard let self = self else { return }
            do {
                let h = try FileHandle(forReadingFrom: url)
                defer { try? h.close() }
                while true {
                    let chunk = try h.read(upToCount: 60000) ?? Data()
                    if chunk.isEmpty { break }
                    self.sendData(chunk)
                }
            } catch {
                NSLog("sendFile: %@", error.localizedDescription)
            }
            self.send("done")
        }
    }
    override func draggingEntered(_ sender: NSDraggingInfo) -> NSDragOperation { .copy }
    override func draggingUpdated(_ sender: NSDraggingInfo) -> NSDragOperation { .copy }
    override func performDragOperation(_ sender: NSDraggingInfo) -> Bool {
        let pb = sender.draggingPasteboard
        guard let items = pb.readObjects(forClasses: [NSURL.self], options: [.urlReadingFileURLsOnly: true]) as? [URL] else { return false }
        var ok = false
        for u in items { if u.isFileURL { sendFile(path: u.path); ok = true } }
        return ok
    }
    func windowWillClose(_ notification: Notification) {
        let c = conn
        conn = nil
        if let c { sendQuit(c) }
        DispatchQueue.main.asyncAfter(deadline:.now()+0.3) { c?.cancel(); NSApp.terminate(nil) }
    }
    func sendQuit(_ c: NWConnection) {
        let d = Array("quit".utf8)
        var mask = [UInt8](repeating: 0, count: 4); _ = SecRandomCopyBytes(kSecRandomDefault, 4, &mask)
        var frame: [UInt8] = [0x81, UInt8(d.count) | 0x80]
        frame.append(contentsOf: mask)
        for i in 0..<d.count { frame.append(d[i] ^ mask[i % 4]) }
        c.send(content: Data(frame), completion: .contentProcessed { _ in c.cancel() })
    }
}
final class NavBar: NSView {
    weak var target: Screen?
    let items: [(String, Selector, Int)] = [
        ("Back", #selector(Screen.key(_:)), 4),
        ("Home", #selector(Screen.key(_:)), 3),
        ("Rotate", #selector(Screen.turnScreen), 0),
        ("Open APK", #selector(Screen.openApk), 0),
        ("Network", #selector(Screen.toggleNet), 0),
        ("Fullscreen", #selector(Screen.toggleFullscreen), 0),
    ]
    override func draw(_ dirtyRect: NSRect) {
        NSColor(calibratedRed: 0.10, green: 0.12, blue: 0.18, alpha: 1).setFill()
        bounds.fill()
        let w = bounds.width / CGFloat(items.count)
        for (i, it) in items.enumerated() {
            let r = NSRect(x: CGFloat(i) * w + 4, y: 6, width: w - 8, height: bounds.height - 12)
            NSColor(calibratedRed: 0.22, green: 0.26, blue: 0.36, alpha: 1).setFill()
            NSBezierPath(roundedRect: r, xRadius: 6, yRadius: 6).fill()
            let label = (i == 4) ? ((target?.netOn == true) ? "Network On" : "Network Off") : it.0
            let color: NSColor = (i == 4 && target?.netOn != true) ? NSColor(white: 0.72, alpha: 1) : .white
            let attrs: [NSAttributedString.Key: Any] = [.foregroundColor: color, .font: NSFont.systemFont(ofSize: 12, weight: .medium)]
            let s = NSAttributedString(string: label, attributes: attrs)
            let sz = s.size()
            s.draw(at: NSPoint(x: r.midX - sz.width/2, y: r.midY - sz.height/2))
        }
    }
    override func mouseDown(with event: NSEvent) {
        let p = convert(event.locationInWindow, from: nil)
        let w = bounds.width / CGFloat(items.count)
        let i = min(max(Int(p.x / w), 0), items.count - 1)
        let it = items[i]
        guard let t = target else { return }
        if it.2 != 0 || it.1 == #selector(Screen.key(_:)) {
            let dummy = NSMenuItem()
            dummy.tag = it.2
            _ = t.perform(it.1, with: dummy)
        } else {
            _ = t.perform(it.1)
        }
    }
}
let app = NSApplication.shared
let screen = Screen()
screen.registerForDraggedTypes([.fileURL])
app.setActivationPolicy(.regular)
let window = NSWindow(contentRect:NSRect(x:0,y:0,width:420,height:760),styleMask:[.titled,.closable,.miniaturizable,.resizable],backing:.buffered,defer:false)
window.minSize = NSSize(width:320,height:560)
let container = NSView(frame: window.contentView!.bounds)
container.autoresizingMask = [.width, .height]
let barH: CGFloat = 44
let bar = NavBar(frame: NSRect(x: 0, y: container.bounds.height - barH, width: container.bounds.width, height: barH))
bar.autoresizingMask = [.width, .minYMargin]
bar.target = screen
screen.bar = bar
screen.frame = NSRect(x: 0, y: 0, width: container.bounds.width, height: container.bounds.height - barH)
screen.autoresizingMask = [.width, .height]
container.addSubview(screen)
container.addSubview(bar)
window.contentView = container
window.title = "Tinydroid"
window.delegate = screen
window.makeKeyAndOrderFront(nil)
let menu = NSMenu()
let menuItem = NSMenuItem()
menuItem.submenu = NSMenu(title:"TinyDroid")
for (title,shortcut,action,code) in [("Back","[",#selector(Screen.key(_:)),4),("Home","1",#selector(Screen.key(_:)),3),("Recent","9",#selector(Screen.key(_:)),187),("Rotate","t",#selector(Screen.turnScreen),0),("Copy","⌘C",#selector(Screen.copyInput),0),("Paste","⌘V",#selector(Screen.paste),0),("Connect again","l",#selector(Screen.reconnect),0),("Quit","q",#selector(NSApplication.terminate(_:)),0)] {
    let sub = NSMenuItem(title:title, action:action, keyEquivalent:shortcut)
    sub.target = screen
    sub.tag = code
    menuItem.submenu?.addItem(sub)
}
menu.addItem(menuItem)
app.mainMenu = menu
screen.connect()
app.activate(ignoringOtherApps:true)
app.run()
