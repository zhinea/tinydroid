import AppKit
import AVFoundation

final class Screen: NSView, NSWindowDelegate, NSTextInputClient, NSMenuItemValidation {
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
        // (`rect` can be more than this view: a Mac does not cut it off)
        NSColor.black.setFill()
        bounds.fill()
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
                if self.closing { NSApp.terminate(nil); return }
                NSLog("%@",e.localizedDescription)
                self.held = [:]; self.owed = 0
                self.window?.title = "Tinydroid · Disconnected, ⌘R connects again"
                self.socket = nil
                self.files = []; self.file = nil; self.say("")
                return
            case .success(.string(let t)):
                self.told(t)
            case .success(.data(let d)):
                if d.count >= 4 && d[0] == 0 && d[1] == 0 { self.sound(d) }
                else if self.frameData(d) { if self.turned { self.turned = false; self.shape() }; self.needsDisplay = true; self.owed += 1; self.pay() }
                else { NSLog("Invalid frame"); s.cancel(); return }
            default: break
            }
            self.receive(s)
        }}
    }
    // Nothing is drawn for a window that nobody sees: the next picture comes only after an "ok"
    var owed = 0
    // The picture has another shape. The window follows when all of it is there, or it would draw what is not
    var turned = false
    func pay() {
        guard window?.occlusionState.contains(.visible) == true else { return }
        while owed > 0 { owed -= 1; send("ok") }
    }
    func windowDidChangeOcclusionState(_ notification: Notification) { pay() }
    // What the device says, and what it runs with now
    var rate = 0, game = "auto", net: Bool?
    var memory = ""
    func say(_ copying: String) { window?.subtitle = copying.isEmpty ? memory : copying }
    func told(_ t: String) {
        let w = t.split(separator:" ",maxSplits:1).map(String.init), v = w.count > 1 ? w[1] : ""
        switch w.first {
        case "pick": pick()
        case "more": more()
        case "mem": memory = v; if file == nil { say("") }
        case "fps": rate = Int(v) ?? 0
        case "chosen": game = v
        case "game": window?.title = v == "1" ? "Tinydroid · Game mode" : "Tinydroid"
        case "net": net = v == "1"; (superview as? Shell)?.network()
        case "typing": typing = v == "1"; drop()
        case "caret": let n = v.split(separator:" ").compactMap { Double($0) }; if n.count == 4 { caret = NSRect(x:n[0],y:n[1],width:n[2]-n[0],height:n[3]-n[1]); inputContext?.invalidateCharacterCoordinates() }
        case "full": if v == "1", !full { asked = true; window?.toggleFullScreen(nil) }
        case "url": if let u = URL(string:v), ["http","https"].contains(u.scheme?.lowercased()) { open(u) }
        case "reveal":
            let u = URL(fileURLWithPath:v)
            if (try? u.resourceValues(forKeys:[.isDirectoryKey]))?.isDirectory == true { NSWorkspace.shared.open(u) } else { NSWorkspace.shared.activateFileViewerSelecting([u]) }
        default: break
        }
    }
    func open(_ u: URL) {
        guard let window else { return }
        let a = NSAlert()
        a.messageText = "An app wants to open this page in the browser:"
        a.informativeText = String(u.absoluteString.prefix(300))
        a.addButton(withTitle:"Open")
        a.addButton(withTitle:"Cancel")
        a.beginSheetModal(for:window) { if $0 == .alertFirstButtonReturn { NSWorkspace.shared.open(u) } }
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
    @objc func pick() {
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
            say("Copying \(u.lastPathComponent)")
            send("file \(n) \(u.lastPathComponent)")
            more()
            return
        }
        say("")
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
                NSLog("Frame %dx%d",w,height)
                turned = true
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
        // Who taps somewhere else is done with the word
        if !marked.isEmpty { let t = marked; drop(); send("x "+t) }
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
        if let p = point(e) { send("w \(p) \(scale*e.scrollingDeltaX) \(scale*e.scrollingDeltaY) \(e.hasPreciseScrollingDeltas ? 0 : 1)") }
    }
    @objc func key(_ sender: Any) { tap((sender as? NSButton)?.tag ?? (sender as? NSMenuItem)?.tag ?? 0) }
    func tap(_ k: Int) { send("k 0 \(k) 0"); send("k 1 \(k) 0") }
    @objc func turnScreen() { send("turn") }
    @objc func reconnect() { files = []; file = nil; held = [:]; owed = 0; window?.title = "Tinydroid"; say(""); socket?.cancel(); bitmap = nil; connect() }
    // A key is down for as long as somebody holds it, and comes up as what it went down as: it may stand for something else by then.
    var held: [UInt16:Int] = [:]
    var typing = false
    static let always: [UInt16:Int] = [53:4,36:66,76:66,51:67,48:61,117:112,115:122,119:123,116:92,121:93,123:21,124:22,125:20,126:19]
    // Those with characters on them are keys only when nobody writes text
    static let signs: [UInt16:Int] = [49:62,43:55,47:56,27:69,24:70,33:71,30:72,42:73,41:74,39:75,44:76,50:68,29:7,18:8,19:9,20:10,21:11,23:12,22:13,26:14,28:15,25:16,
        82:144,83:145,84:146,85:147,86:148,87:149,88:150,89:151,91:152,92:153,65:158,67:155,69:157,75:154,78:156,122:131,120:132,99:133,118:134,96:135,97:136,98:137,100:138,101:139,111:142]
    static let sides: [UInt16:(Int,UInt)] = [56:(59,0x2),60:(60,0x4),59:(113,0x1),62:(114,0x2000)]
    static func code(_ key: UInt16, _ text: String?, _ typing: Bool) -> Int? {
        if let k = always[key] { return k }
        if typing { return nil }
        // By what stands on the key, as another keyboard has the letters elsewhere
        if let c = text?.uppercased().utf8.first, text?.utf8.count == 1, c >= 65, c <= 90 { return Int(c)-65+29 }
        return signs[key]
    }
    // Shift, Ctrl and Caps Lock as Android counts them
    static func meta(_ f: NSEvent.ModifierFlags) -> Int { (f.contains(.shift) ? 0x41 : 0) | (f.contains(.control) ? 0x3000 : 0) | (f.contains(.capsLock) ? 0x100000 : 0) }
    func letGo() { for k in held.values { send("k 1 \(k) 0") }; held = [:] }
    func windowDidResignKey(_ notification: Notification) { letGo() }
    override func keyDown(with e: NSEvent) {
        let f = e.modifierFlags, m = Screen.meta(f)
        if f.contains(.command) { return }
        if e.keyCode == 109 { if !e.isARepeat { meter() }; return }
        if e.keyCode == 103 { if !e.isARepeat { fill() }; return }
        if e.keyCode == 101, f.contains(.control), f.contains(.shift) { if !e.isARepeat { gameKeys() }; return }
        // An input method has the keys while it works on a word
        if !marked.isEmpty { inputContext?.handleEvent(e); return }
        if let k = held[e.keyCode] ?? (f.contains(.option) && !typing ? Screen.always[e.keyCode] : Screen.code(e.keyCode,e.charactersIgnoringModifiers,typing)) { held[e.keyCode] = k; send("k 0 \(k) \(m)"); return }
        if typing { inputContext?.handleEvent(e) } else if let t = e.characters, Screen.isText(t) { send("x "+t) }
    }
    override func keyUp(with e: NSEvent) { if let k = held.removeValue(forKey:e.keyCode) { send("k 1 \(k) \(Screen.meta(e.modifierFlags))") } }
    override func flagsChanged(with e: NSEvent) {
        // While Command is down a Mac does not say that another key comes up
        if e.modifierFlags.contains(.command) { letGo(); return }
        guard let (k,bit) = Screen.sides[e.keyCode] else { return }
        if e.modifierFlags.rawValue & bit != 0 { if !typing { held[e.keyCode] = k; send("k 0 \(k) \(Screen.meta(e.modifierFlags))") } } else { keyUp(with:e) }
    }
    // Function keys have characters of their own on a Mac, which are no text
    static func isText(_ t: String) -> Bool { !t.isEmpty && t.unicodeScalars.allSatisfy { $0.value >= 32 && $0.value != 127 && !(0xf700...0xf8ff).contains($0.value) } }
    // ---- input methods: macOS shows their lists of words, what they work on stands in the app ----
    var marked = "", caret = NSRect.zero
    func drop() { marked = ""; inputContext?.discardMarkedText() }
    static func plain(_ x: Any) -> String { (x as? NSAttributedString)?.string ?? x as? String ?? "" }
    func insertText(_ x: Any, replacementRange: NSRange) {
        let t = Screen.plain(x), half = !marked.isEmpty
        marked = ""
        if Screen.isText(t) { send("x "+t) } else if half { send("c ") }
    }
    func setMarkedText(_ x: Any, selectedRange: NSRange, replacementRange: NSRange) { marked = Screen.plain(x); send("c "+marked) }
    func unmarkText() { if !marked.isEmpty { let t = marked; marked = ""; send("x "+t) } }
    func hasMarkedText() -> Bool { !marked.isEmpty }
    func markedRange() -> NSRange { marked.isEmpty ? NSRange(location:NSNotFound,length:0) : NSRange(location:0,length:marked.utf16.count) }
    func selectedRange() -> NSRange { NSRange(location:marked.utf16.count,length:0) }
    func validAttributesForMarkedText() -> [NSAttributedString.Key] { [] }
    func attributedSubstring(forProposedRange range: NSRange, actualRange: NSRangePointer?) -> NSAttributedString? { nil }
    func characterIndex(for point: NSPoint) -> Int { NSNotFound }
    override func doCommand(by selector: Selector) {}
    func firstRect(forCharacterRange range: NSRange, actualRange: NSRangePointer?) -> NSRect {
        guard let b = bitmap, let window else { return .zero }
        let k = area.width/b.size.width
        return window.convertToScreen(convert(NSRect(x:area.minX+caret.minX*k,y:area.minY+caret.minY*k,width:max(1,caret.width*k),height:max(8,caret.height*k)),to:nil))
    }
    // ---- what there is to choose ----
    @objc func paste(_ sender: Any?) { if let t = NSPasteboard.general.string(forType:.string), !t.isEmpty { send("x "+t.prefix(100_000)) } }
    @objc func meter() { send("meter") }
    @objc func gameKeys() { send("k 0 139 \(0x3001)"); send("k 1 139 \(0x3001)") }
    @objc func setRate(_ i: NSMenuItem) { send("fps \(i.tag)") }
    @objc func setGame(_ i: NSMenuItem) { if let how = i.representedObject as? String { send("game "+how) } }
    @objc func network() { if net != nil { send("net") } }
    func validateMenuItem(_ i: NSMenuItem) -> Bool {
        if i.action == #selector(setRate) { i.state = i.tag == rate ? .on : .off }
        if i.action == #selector(setGame) { i.state = i.representedObject as? String == game ? .on : .off }
        if i.action == #selector(network) { i.state = net == true ? .on : .off; return net != nil }
        if i.action == #selector(fill) { i.title = full ? "Exit Full Screen" : "Full Screen" }
        return true
    }
    func choices() -> NSMenu {
        let m = NSMenu(title:"View")
        func add(_ t: String, _ a: Selector, _ key: String = "", _ tag: Int = 0, _ o: String? = nil) { let i = m.addItem(withTitle:t,action:a,keyEquivalent:key); i.target = self; i.tag = tag; i.representedObject = o }
        for n in [0,30,60,90,120] { add(n == 0 ? "Dynamic FPS" : "\(n) FPS",#selector(setRate),"",n) }
        m.addItem(.separator())
        for (t,o) in [("Game mode: automatic","auto"),("Game mode: on","on"),("Game mode: off","off")] { add(t,#selector(setGame),"",0,o) }
        m.addItem(.separator())
        add("Network for Apps",#selector(network))
        add("Keys for This Game",#selector(gameKeys),"k")
        add("Show FPS",#selector(meter),"p")
        add("Rotate",#selector(turnScreen),"t")
        add("Full Screen",#selector(fill),"f")
        return m
    }
    @objc func choose(_ b: NSButton) { choices().popUp(positioning:nil,at:NSPoint(x:0,y:b.bounds.height+4),in:b) }
    // An app in front gets the time to save, as if somebody had pressed Home. The end of the connection says that this is done.
    var closing = false
    func windowShouldClose(_ w: NSWindow) -> Bool { quit(); return false }
    @objc func quit() {
        if closing || socket == nil { NSApp.terminate(nil); return }
        closing = true
        window?.subtitle = "Closing"
        letGo()
        send("close")
        DispatchQueue.main.asyncAfter(deadline:.now()+4) { NSApp.terminate(nil) }
    }
    func windowWillClose(_ notification: Notification) { socket?.cancel(); NSApp.terminate(nil) }
    @objc func fill() { window?.toggleFullScreen(nil) }
    // Remembered for each app. `asked`: the device wants it, and knows
    var full: Bool { (superview as? Shell)?.full == true }
    var asked = false
    func windowWillEnterFullScreen(_ notification: Notification) { (superview as? Shell)?.full = true; if !asked { send("full 1") }; asked = false }
    func windowWillExitFullScreen(_ notification: Notification) { send("full 0") }
    func windowDidFailToEnterFullScreen(_ window: NSWindow) { asked = false; (superview as? Shell)?.full = false; shape() }
    func windowDidExitFullScreen(_ notification: Notification) { (superview as? Shell)?.full = false; shape() }
    // As big as it fits in there, with the shape of the picture
    static func fit(_ p: NSSize, _ room: NSSize) -> NSSize {
        let k = min(room.width/p.width, room.height/p.height)
        return NSSize(width:(p.width*k).rounded(),height:(p.height*k).rounded())
    }
    // What the window has around the picture, and how big the picture can be on this screen
    func around(_ w: NSWindow) -> (NSSize, NSSize) {
        let more = NSSize(width:0,height:w.frameRect(forContentRect:.zero).height+Shell.bar)
        let all = (w.screen ?? NSScreen.main)?.visibleFrame.size ?? NSSize(width:820,height:660)
        return (more, NSSize(width:all.width-more.width,height:all.height-more.height))
    }
    // The window takes the shape of the picture, so that nothing black is beside it. When the device is turned the long side stays as long as it was, if there is room.
    func shape() {
        guard let w = window, let b = bitmap, !full, !w.inLiveResize else { return }
        let (more, most) = around(w), long = max(bounds.width,bounds.height)
        let n = Screen.fit(b.size,NSSize(width:min(long,most.width),height:min(long,most.height)))
        var f = NSRect(x:w.frame.midX-n.width/2,y:w.frame.midY-(n.height+more.height)/2,width:n.width,height:n.height+more.height)
        if let v = (w.screen ?? NSScreen.main)?.visibleFrame {
            f.origin.x = max(v.minX,min(f.minX,v.maxX-f.width)).rounded()
            f.origin.y = max(v.minY,min(f.minY,v.maxY-f.height)).rounded()
        }
        w.setFrame(f,display:true)
    }
    func windowWillResize(_ w: NSWindow, to size: NSSize) -> NSSize {
        guard let b = bitmap, !full else { return size }
        let (more, most) = around(w), least = 240/min(b.size.width,b.size.height)
        // The side that somebody pulls decides
        let wide = size.width != w.frame.width
        let n = Screen.fit(b.size,NSSize(width:wide ? min(size.width,most.width) : most.width,height:wide ? most.height : min(size.height-more.height,most.height)))
        // The buttons need some room
        if n.width < b.size.width*least { return NSSize(width:b.size.width*least,height:b.size.height*least+more.height) }
        return NSSize(width:n.width,height:n.height+more.height)
    }
}
// The picture, and below it the buttons that a phone has there. In full screen they lie over the picture, and come when the mouse touches the lower edge.
final class Shell: NSView {
    static let bar: CGFloat = 44
    final class Strip: NSView { override func draw(_ rect: NSRect) { NSColor.black.setFill(); bounds.fill() } }
    let screen: Screen
    let strip = Strip()
    let buttons: [NSButton]
    var full = false { didSet { up = false; needsLayout = true } }
    var up = false { didSet { if up != oldValue { needsLayout = true } } }
    static func icon(_ n: String, _ what: String) -> NSImage { NSImage(systemSymbolName:n,accessibilityDescription:what)! }
    init(_ s: Screen) {
        screen = s
        buttons = [("Back","chevron.backward",#selector(Screen.key(_:)),4),("Home","house",#selector(Screen.key(_:)),3),("Open APK","plus.app",#selector(Screen.pick),0),("Network","wifi",#selector(Screen.network),0),("Frame rate and more","slider.horizontal.3",#selector(Screen.choose(_:)),0),("Rotate","rotate.right",#selector(Screen.turnScreen),0),("Full screen","arrow.up.left.and.arrow.down.right",#selector(Screen.fill),0)].map { name,icon,action,code in
            let b = NSButton(image:Shell.icon(icon,name),target:s,action:action)
            b.tag = code
            b.toolTip = name
            b.isBordered = false
            b.contentTintColor = .white
            b.symbolConfiguration = .init(pointSize:16,weight:.medium)
            // The keys stay with the device
            b.refusesFirstResponder = true
            return b
        }
        super.init(frame:.zero)
        addSubview(s)
        addSubview(strip)
        buttons.forEach(strip.addSubview)
        network()
        addTrackingArea(NSTrackingArea(rect:.zero,options:[.mouseMoved,.mouseEnteredAndExited,.activeInKeyWindow,.inVisibleRect],owner:self))
    }
    required init?(coder: NSCoder) { nil }
    func network() {
        let b = buttons[3], name = screen.net == nil ? "The network cannot be switched here" : screen.net == true ? "Network on" : "Network off"
        b.image = Shell.icon(screen.net == true ? "wifi" : "wifi.slash",name)
        b.toolTip = name
        b.isEnabled = screen.net != nil
    }
    var rest: Timer?
    override func mouseMoved(with e: NSEvent) {
        guard full else { return }
        let y = convert(e.locationInWindow,from:nil).y
        up = y < (up ? Shell.bar*1.5 : 3)
        // A mouse that rests is in the way of a film or a game
        rest?.invalidate()
        rest = up ? nil : Timer.scheduledTimer(withTimeInterval:3,repeats:false) { [weak self] _ in if self?.full == true { NSCursor.setHiddenUntilMouseMoves(true) } }
    }
    override func mouseExited(with e: NSEvent) { up = false }
    override func draw(_ rect: NSRect) { NSColor.black.setFill(); bounds.fill() }
    override func layout() {
        super.layout()
        let h = full ? 0 : Shell.bar, w = bounds.width/CGFloat(buttons.count)
        screen.frame = NSRect(x:0,y:h,width:bounds.width,height:max(0,bounds.height-h))
        strip.isHidden = full && !up
        strip.frame = NSRect(x:0,y:0,width:bounds.width,height:Shell.bar)
        for (i,b) in buttons.enumerated() { b.frame = NSRect(x:w*CGFloat(i),y:0,width:w,height:Shell.bar) }
    }
}
let app = NSApplication.shared
let screen = Screen()
// A second start brings the window that is open to the front. 1: there is none
if CommandLine.arguments.contains("--front") {
    let me = Bundle.main.executableURL?.resolvingSymlinksInPath()
    let other = NSWorkspace.shared.runningApplications.first { $0.processIdentifier != getpid() && $0.executableURL?.resolvingSymlinksInPath() == me }
    other?.activate(options:[.activateAllWindows])
    exit(other == nil ? 1 : 0)
}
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
    precondition(Screen.fit(NSSize(width:540,height:960),NSSize(width:900,height:800)) == NSSize(width:450,height:800))
    precondition(Screen.fit(NSSize(width:960,height:540),NSSize(width:800,height:800)) == NSSize(width:800,height:450))
    let shell = Shell(screen)
    shell.frame = NSRect(x:0,y:0,width:400,height:844)
    shell.layout()
    precondition(screen.frame == NSRect(x:0,y:44,width:400,height:800) && shell.strip.frame == NSRect(x:0,y:0,width:400,height:44) && !shell.strip.isHidden)
    shell.full = true
    shell.layout()
    precondition(screen.frame == shell.bounds && shell.strip.isHidden)
    shell.up = true
    shell.layout()
    precondition(screen.frame == shell.bounds && !shell.strip.isHidden)
    precondition(Screen.code(0,"a",false) == 29 && Screen.code(0,"a",true) == nil && Screen.code(12,"a",false) == 29 && Screen.code(29,"0",false) == 7 && Screen.code(36,"\r",true) == 66)
    precondition(Screen.isText("é") && !Screen.isText("\u{f704}") && !Screen.isText("\r"))
    precondition(Screen.meta([.shift,.control]) == 0x3041)
    screen.told("fps 90"); screen.told("chosen off"); screen.told("net 0"); screen.told("typing 1")
    precondition(screen.rate == 90 && screen.game == "off" && screen.net == false && screen.typing && shell.buttons[3].isEnabled)
    let list = screen.choices()
    list.items.forEach { _ = screen.validateMenuItem($0) }
    precondition(list.items.filter { $0.state == .on }.map(\.title) == ["90 FPS","Game mode: off"])
    // The strip leaves the picture alone
    shell.full = false
    shell.layout()
    let shot = NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:400,pixelsHigh:844,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep:shot)
    NSColor.red.setFill()
    shell.bounds.fill()
    shell.strip.draw(shell.bounds)
    precondition(shot.colorAt(x:200,y:400)!.redComponent > 0.9 && shot.colorAt(x:200,y:830)!.redComponent < 0.1)
    print("Frame tests OK"); exit(0)
}
app.setActivationPolicy(.regular)
// A phone stands up: the window opens as tall as the screen allows, with the shape of a phone
let vis = NSScreen.main?.visibleFrame ?? NSRect(x:0,y:0,width:820,height:660)
let wh = min(1050, (vis.height * 0.85).rounded()) - Shell.bar
let window = NSWindow(contentRect:NSRect(x:0,y:0,width:(wh * 0.45).rounded(),height:wh+Shell.bar),styleMask:[.titled,.closable,.miniaturizable,.resizable],backing:.buffered,defer:false)
window.title = "Tinydroid"
window.subtitle = "Connecting"
window.collectionBehavior = [.fullScreenPrimary]
window.contentView = Shell(screen)
window.contentMinSize = NSSize(width:220,height:220)
window.delegate = screen
screen.registerForDraggedTypes([.fileURL])
window.center()
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(screen)
let menu = NSMenu()
func add(_ title: String, _ items: [(String,String,Selector,Int)]) {
    let m = NSMenu(title:title)
    for (name,key,action,code) in items { let i = m.addItem(withTitle:name,action:action,keyEquivalent:key); i.target = screen; i.tag = code }
    menu.addItem(withTitle:title,action:nil,keyEquivalent:"").submenu = m
}
add("Tinydroid",[("Open APK…","o",#selector(Screen.pick),0),("Connect Again","r",#selector(Screen.reconnect),0),("Quit Tinydroid","q",#selector(Screen.quit),0)])
add("Edit",[("Paste","v",#selector(Screen.paste(_:)),0)])
add("Device",[("Back","[",#selector(Screen.key(_:)),4),("Home","1",#selector(Screen.key(_:)),3)])
menu.addItem(withTitle:"View",action:nil,keyEquivalent:"").submenu = screen.choices()
app.mainMenu = menu
// A key that is held repeats, and offers no accents
UserDefaults.standard.register(defaults:["ApplePressAndHoldEnabled":false])
if let p = ProcessInfo.processInfo.environment["TINYDROID_ICON"], let i = NSImage(contentsOfFile:p) { app.applicationIconImage = i }
screen.audio.attach(screen.player)
screen.audio.connect(screen.player,to:screen.audio.mainMixerNode,format:screen.format)
do { try screen.audio.start(); screen.player.play() } catch { NSLog("Audio: %@",error.localizedDescription) }
screen.connect()
app.activate(ignoringOtherApps:true)
app.run()
