import AppKit
import AVFoundation

final class Screen: NSView, NSWindowDelegate {
    var socket: URLSessionWebSocketTask?
    var bitmap: NSBitmapImageRep?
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
    let audio = AVAudioEngine(), player = AVAudioPlayerNode()
    let format = AVAudioFormat(standardFormatWithSampleRate: 48000, channels: 2)!
    var queued = 0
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
        socket?.send(.string(text)) { error in
            if let error { NSLog("Send failed: %@",error.localizedDescription) }
            else if text.hasPrefix("t 0 ") || text.hasPrefix("t 1 ") { NSLog("Touch %d",text.hasPrefix("t 0 ") ? 0 : 1) }
        }
    }
    func connect() {
        var r = URLRequest(url: URL(string:"ws://127.0.0.1:8080/ws")!)
        r.setValue("http://127.0.0.1:8080", forHTTPHeaderField:"Origin")
        if shared != nil { r.setValue("1",forHTTPHeaderField:"X-TinyDroid-Frame") }
        let s = URLSession.shared.webSocketTask(with:r)
        s.maximumMessageSize = 32 << 20
        socket = s
        s.resume()
        receive(s)
        if audio.isRunning { send("sound") }
    }
    func receive(_ s: URLSessionWebSocketTask) {
        s.receive { result in DispatchQueue.main.async {
            guard s === self.socket else { return }
            switch result {
            case .failure(let e):
                NSLog("%@",e.localizedDescription)
                self.window?.title = "Tinydroid · Disconnected, ⌘R connects again"
                self.socket = nil
                self.files = []; self.file = nil; self.window?.subtitle = ""
                return
            case .success(.string(let t)):
                if t == "pick" { self.pick() } else if t == "more" { self.more() }
            case .success(.data(let d)):
                if d.count >= 4 && d[0] == 0 && d[1] == 0 { self.sound(d) }
                else if self.frameData(d) { self.needsDisplay = true; self.send("ok") }
                else { NSLog("Invalid frame"); s.cancel(); return }
            default: break
            }
            self.receive(s)
        }}
    }
    // Files go to the device in pieces, each one when the last one is written.
    var files: [URL] = []
    var file: FileHandle?
    var picking = false
    static func isApp(_ u: URL) -> Bool { ["apk","xapk","apks","apkm","apk+"].contains(u.pathExtension.lowercased()) }
    // An app opens as soon as it is there, and nothing that comes behind it would arrive: it goes last, and alone.
    static func order(_ l: [URL]) -> [URL]? {
        let apps = l.filter(isApp)
        guard !l.isEmpty, apps.count < 2, l.allSatisfy({ (try? $0.resourceValues(forKeys:[.isRegularFileKey]))?.isRegularFile == true }) else { return nil }
        return l.filter { !isApp($0) } + apps
    }
    func pick() {
        guard !picking, let window else { return }
        picking = true
        let panel = NSOpenPanel()
        panel.message = "Choose an APK to install. Other files go to Downloads."
        panel.beginSheetModal(for:window) { answer in
            self.picking = false
            if answer == .OK { self.put(panel.urls) }
        }
    }
    func put(_ l: [URL]) {
        guard socket != nil, let l = Screen.order(l) else { NSSound.beep(); return }
        files += l
        if file == nil { next() }
    }
    func next() {
        while !files.isEmpty {
            let u = files.removeFirst()
            guard let f = try? FileHandle(forReadingFrom:u), let n = try? f.seekToEnd(), (try? f.seek(toOffset:0)) != nil else { NSSound.beep(); continue }
            file = f
            window?.subtitle = "Copying \(u.lastPathComponent)"
            send("file \(n) \(u.lastPathComponent)")
            more()
            return
        }
        window?.subtitle = ""
    }
    func more() {
        guard let f = file else { return }
        if let d = try? f.read(upToCount:32768), !d.isEmpty {
            socket?.send(.data(d)) { error in if let error { NSLog("Send failed: %@",error.localizedDescription) } }
        } else { file = nil; send("done"); next() }
    }
    func dropped(_ s: NSDraggingInfo) -> [URL]? {
        Screen.order(s.draggingPasteboard.readObjects(forClasses:[NSURL.self],options:[.urlReadingFileURLsOnly:true]) as? [URL] ?? [])
    }
    override func draggingEntered(_ s: NSDraggingInfo) -> NSDragOperation { dropped(s) == nil ? [] : .copy }
    override func performDragOperation(_ s: NSDraggingInfo) -> Bool {
        guard let l = dropped(s) else { return false }
        put(l)
        return true
    }
    func sound(_ d: Data) {
        let n = (d.count-4)/4
        guard n > 0, n <= 48000, queued < 9600, let b = AVAudioPCMBuffer(pcmFormat:format, frameCapacity:UInt32(n)) else { return }
        b.frameLength = UInt32(n)
        d.withUnsafeBytes { raw in
            let p = raw.bindMemory(to:Int16.self)
            for ch in 0...1 {
                let dest = b.floatChannelData![ch]
                for i in 0..<n { dest[i] = Float(p[2+i*2+ch])/32768 }
            }
        }
        queued += n
        player.scheduleBuffer(b) { DispatchQueue.main.async { self.queued -= n } }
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
    @objc func key(_ sender: NSMenuItem) { tap(sender.tag) }
    func tap(_ k: Int) { send("k 0 \(k) 0"); send("k 1 \(k) 0") }
    @objc func turnScreen() { send("turn") }
    @objc func reconnect() { files = []; file = nil; window?.subtitle = ""; socket?.cancel(); bitmap = nil; connect() }
    override func keyDown(with e: NSEvent) {
        if let k = [53:4,36:66,51:67,48:61,123:21,124:22,125:20,126:19][Int(e.keyCode)] { tap(k) }
        else if !e.modifierFlags.contains(.command), let text = e.characters { send("x "+text) }
    }
    func windowWillClose(_ notification: Notification) { socket?.cancel(); NSApp.terminate(nil) }
}
let app = NSApplication.shared
let screen = Screen()
if CommandLine.arguments.contains("--test") {
    func packet(_ words:[UInt32]) -> Data { words.withUnsafeBytes { Data($0) } }
    precondition(screen.frameData(packet([0x10003,0,0x10003,2,0xff0000ff,0x80000001,0xff112233])))
    precondition(screen.bitmap!.bitmapData![8] == 0x33)
    precondition(!screen.frameData(packet([0x10003,0,0x10003,4,0])))
    precondition(!screen.frameData(packet([0x10003,0,0x10003,0x80000003])))
    screen.frame = NSRect(x:0,y:0,width:600,height:400)
    precondition(screen.area == NSRect(x:0,y:100,width:600,height:200))
    precondition(screen.frameData(packet([0x20002,0,0x20002,0x80000002,1,2,0x80000002,3,4])))
    precondition(screen.bitmap!.bitmapData![12] == 4)
    precondition(screen.frameData(packet([0x20002,0x10001,0x10001,0x80000001,9])))
    precondition(screen.bitmap!.bitmapData![12] == 9 && screen.bitmap!.bitmapData![8] == 3)
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("tinydroid-\(getpid())")
    try! FileManager.default.createDirectory(at:dir,withIntermediateDirectories:true)
    let some = ["a.APK","b.txt","c.xapk"].map { dir.appendingPathComponent($0) }
    for u in some { try! Data().write(to:u) }
    let (one, none, two) = (Screen.order([some[0],some[1]]), Screen.order([dir]), Screen.order(some))
    try! FileManager.default.removeItem(at:dir)
    precondition(one == [some[1],some[0]] && none == nil && two == nil)
    print("Frame tests OK"); exit(0)
}
app.setActivationPolicy(.regular)
// A phone stands up: the window opens as tall as the screen allows, with the shape of a phone
let vis = NSScreen.main?.visibleFrame ?? NSRect(x:0,y:0,width:820,height:660)
let wh = min(1050, (vis.height * 0.85).rounded())
let window = NSWindow(contentRect:NSRect(x:0,y:0,width:(wh * 0.45).rounded(),height:wh),styleMask:[.titled,.closable,.miniaturizable,.resizable],backing:.buffered,defer:false)
window.title = "Tinydroid · Connecting…"
window.contentView = screen
window.delegate = screen
screen.registerForDraggedTypes([.fileURL])
window.center()
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(screen)
let menu = NSMenu()
let commands = NSMenu()
let root = NSMenuItem()
menu.addItem(root)
root.submenu = commands
for (title,shortcut,action,code) in [("Back","[",#selector(Screen.key(_:)),4),("Home","1",#selector(Screen.key(_:)),3),("Rotate","t",#selector(Screen.turnScreen),0),("Connect again","r",#selector(Screen.reconnect),0),("Quit","q",#selector(NSApplication.terminate(_:)),0)] {
    let item = commands.addItem(withTitle:title,action:action,keyEquivalent:shortcut)
    item.target = shortcut == "q" ? app : screen
    item.tag = code
}
app.mainMenu = menu
screen.audio.attach(screen.player)
screen.audio.connect(screen.player,to:screen.audio.mainMixerNode,format:screen.format)
do { try screen.audio.start(); screen.player.play() } catch { NSLog("Audio: %@",error.localizedDescription) }
screen.connect()
app.activate(ignoringOtherApps:true)
app.run()
