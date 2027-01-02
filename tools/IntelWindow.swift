import Accelerate
import AppKit
import AVFoundation
import IOSurface

final class Screen: NSView, NSWindowDelegate {
    var socket: URLSessionWebSocketTask?
    // The picture lies in memory that the window server reads itself, so nobody makes a copy of it. While it shows one surface the next picture goes into another.
    // `old`: the part of a surface that has changed since it was the one in front
    struct Sheet { let s: IOSurface; var old: NSRect }
    var sheets: [Sheet] = []
    var front = -1
    var size = NSSize.zero
    // The picture has another shape than before, and the window follows
    var reshaped = false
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
        guard front >= 0 else { return .zero }
        let scale = min(bounds.width/size.width, bounds.height/size.height)
        let w = size.width*scale, h = size.height*scale
        return NSRect(x:(bounds.width-w)/2,y:(bounds.height-h)/2,width:w,height:h)
    }
    override init(frame: NSRect) {
        super.init(frame:frame)
        let l = CALayer()
        l.backgroundColor = .black
        l.isOpaque = true
        l.contentsGravity = .resizeAspect
        layer = l
        wantsLayer = true
    }
    required init?(coder: NSCoder) { nil }
    // A surface that can be written to, with everything in it that the one in front has. The window server may still read the last one: then there is a third.
    func back() -> Int? {
        var i = sheets.indices.first { $0 != front && !sheets[$0].s.isInUse }
        if i == nil && sheets.count < 3 {
            guard let s = IOSurface(properties:[.width:Int(size.width),.height:Int(size.height),.bytesPerElement:4,.pixelFormat:kCVPixelFormatType_32BGRA]) else { return nil }
            sheets.append(Sheet(s:s,old:NSRect(origin:.zero,size:size)))
            i = sheets.count-1
        }
        guard let i = i ?? sheets.indices.first(where:{ $0 != front }) else { return nil }
        let to = sheets[i].s, r = sheets[i].old
        to.lock(options:[],seed:nil)
        if front >= 0, !r.isEmpty {
            let from = sheets[front].s
            from.lock(options:.readOnly,seed:nil)
            for y in Int(r.minY)..<Int(r.maxY) { memcpy(to.baseAddress+y*to.bytesPerRow+Int(r.minX)*4, from.baseAddress+y*from.bytesPerRow+Int(r.minX)*4, Int(r.width)*4) }
            from.unlock(options:.readOnly,seed:nil)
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
                if t == "pick" { self.pick() } else if t == "more" { self.more() } else if t == "window full" { self.window?.toggleFullScreen(nil) }
            case .success(.data(let d)):
                // (0 and 1 is what lies above the picture of a page: nobody asks for that here)
                if d.count >= 4 && d[0] == 0 && d[1] == 0 { if d[2] == 0 { self.sound(d) } }
                else if self.frameData(d) { if self.reshaped { self.reshaped = false; self.shape() }; self.send("ok") }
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
            if Int(size.width) != w || Int(size.height) != height || front < 0 {
                sheets = []; front = -1
                size = NSSize(width:w,height:height)
                reshaped = true
                window?.title = "Tinydroid · Intel   \(w) × \(height)"
                NSLog("Frame %dx%d",w,height)
            }
            guard let i = back() else { return false }
            let s = sheets[i].s, line = s.bytesPerRow, pixels = s.baseAddress
            let changed = NSRect(x:x,y:y,width:width,height:rows)
            // (until all of it is there)
            sheets[i].old = changed
            // Red and blue change places on the way.
            func turned(_ from: UnsafeRawPointer, _ step: Int) {
                guard width > 0, rows > 0 else { return }
                var a = vImage_Buffer(data:UnsafeMutableRawPointer(mutating:from),height:vImagePixelCount(rows),width:vImagePixelCount(width),rowBytes:step)
                var b = vImage_Buffer(data:pixels+y*line+x*4,height:vImagePixelCount(rows),width:vImagePixelCount(width),rowBytes:line)
                vImagePermuteChannels_ARGB8888(&a,&b,[2,1,0,3],vImage_Flags(kvImageDoNotTile))
            }
            if d.count == 12 {
                let ok = shared != nil && w*height <= 4194304 && width > 0 && rows > 0
                if ok { turned(shared!+(y*w+x)*4,w*4) }
                s.unlock(options:[],seed:nil)
                guard ok else { return false }
                show(i,changed)
                sharedFrames += 1
                if sharedFrames == 1 { NSLog("AppKit: shared frame received") }
                return true
            }
            func unpack() -> Bool {
                let src = raw.bindMemory(to:UInt32.self)
                var at = 3
                for row in y..<(y+rows) {
                    var col = x
                    while col < x+width {
                        guard at < src.count else { return false }
                        let k = src[at]; at += 1
                        let literal = k & 0x80000000 != 0
                        let count = literal ? Int(k & 65535) : Int(k)
                        let words = literal ? count : 1
                        guard count > 0, col+count <= x+width, at+words <= src.count else { return false }
                        let dest = pixels+row*line+col*4
                        if literal { memcpy(dest,src.baseAddress!+at,4*count) }
                        else { memset_pattern4(dest,src.baseAddress!+at,4*count) }
                        col += count; at += words
                    }
                }
                return at == src.count
            }
            let ok = unpack()
            if ok { turned(pixels+y*line+x*4,line) }
            s.unlock(options:[],seed:nil)
            guard ok else { return false }
            show(i,changed)
            return true
        }
    }
    func point(_ event: NSEvent) -> String? {
        guard front >= 0, area.width > 0 else { return nil }
        let p = convert(event.locationInWindow,from:nil)
        let x = max(0,min(Int(size.width)-1,Int((p.x-area.minX)*size.width/area.width)))
        let y = max(0,min(Int(size.height)-1,Int((p.y-area.minY)*size.height/area.height)))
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
    // (0: as big as the device wants them, and part of its picture)
    @objc func quick() { send("quick 0 1") }
    @objc func reconnect() { files = []; file = nil; window?.subtitle = ""; socket?.cancel(); sheets = []; front = -1; connect() }
    override func keyDown(with e: NSEvent) {
        if let k = [53:4,36:66,51:67,48:61,123:21,124:22,125:20,126:19][Int(e.keyCode)] { tap(k) }
        else if !e.modifierFlags.contains(.command), let text = e.characters { send("x "+text) }
    }
    func windowWillClose(_ notification: Notification) { socket?.cancel(); NSApp.terminate(nil) }
    // On the way into full screen the window gets its size before it says that it is there.
    var full = false
    func windowWillEnterFullScreen(_ notification: Notification) { full = true }
    func windowDidFailToEnterFullScreen(_ window: NSWindow) { full = false }
    func windowDidExitFullScreen(_ notification: Notification) { full = false; shape() }
    // As big as it fits in there, with the shape of the picture
    static func fit(_ p: NSSize, _ room: NSSize) -> NSSize {
        let k = min(room.width/p.width, room.height/p.height)
        return NSSize(width:(p.width*k).rounded(),height:(p.height*k).rounded())
    }
    // How much higher than the picture the window is, and how big the picture can be on this screen
    func room(_ w: NSWindow) -> (CGFloat, NSSize) {
        let more = w.frameRect(forContentRect:.zero).height+bar
        let all = (w.screen ?? NSScreen.main)?.visibleFrame.size ?? NSSize(width:820,height:660)
        return (more, NSSize(width:all.width,height:all.height-more))
    }
    // The window takes the shape of the picture, so that nothing black is beside it. When the device is turned the long side stays as long as it was, if there is room.
    func shape() {
        guard let w = window, front >= 0, !full, !w.inLiveResize else { return }
        let (more, most) = room(w), long = max(bounds.width,bounds.height)
        let n = Screen.fit(size,NSSize(width:min(long,most.width),height:min(long,most.height)))
        var f = NSRect(x:w.frame.midX-n.width/2,y:w.frame.midY-(n.height+more)/2,width:n.width,height:n.height+more)
        if let v = (w.screen ?? NSScreen.main)?.visibleFrame {
            f.origin.x = max(v.minX,min(f.minX,v.maxX-f.width)).rounded()
            f.origin.y = max(v.minY,min(f.minY,v.maxY-f.height)).rounded()
        }
        w.setFrame(f,display:true)
    }
    func windowWillResize(_ w: NSWindow, to: NSSize) -> NSSize {
        guard front >= 0, !full else { return to }
        let (more, most) = room(w)
        // The side that somebody pulls decides
        let wide = to.width != w.frame.width
        var n = Screen.fit(size,NSSize(width:wide ? min(to.width,most.width) : most.width,height:wide ? most.height : min(to.height-more,most.height)))
        // (the buttons need some room)
        if min(n.width,n.height) < 240 { let k = 240/min(size.width,size.height); n = NSSize(width:(size.width*k).rounded(),height:(size.height*k).rounded()) }
        return NSSize(width:n.width,height:n.height+more)
    }
}
// How high the bar below the picture is
let bar: CGFloat = 44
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
        toolTip = name
        setAccessibilityLabel(name)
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
    let all = NSView(frame:NSRect(origin:.zero,size:r.size))
    all.wantsLayer = true
    all.layer?.backgroundColor = CGColor(red:10/255,green:15/255,blue:28/255,alpha:1)
    screen.frame = NSRect(x:0,y:bar,width:r.width,height:max(1,r.height-bar))
    screen.autoresizingMask = [.width,.height]
    let back = Key("Back",Key.lines([(5,-8),(-6,0),(5,8)])) { screen.tap(4) }
    let home = Key("Home",Key.ring(7.5)) { screen.tap(3) }
    let more = Key("Quick settings",Key.dots()) { screen.quick() }
    back.frame.origin.x = 4
    home.frame.origin.x = 68
    more.frame.origin.x = r.width-60
    for k in [back,home] { k.autoresizingMask = [.maxXMargin,.maxYMargin] }
    more.autoresizingMask = [.minXMargin,.maxYMargin]
    for v in [screen,back,home,more] as [NSView] { all.addSubview(v) }
    return all
}
let app = NSApplication.shared
let screen = Screen()
if CommandLine.arguments.contains("--test") {
    func packet(_ words:[UInt32]) -> Data { words.withUnsafeBytes { Data($0) } }
    func dot(_ x: Int, _ y: Int) -> UInt32 {
        let s = screen.sheets[screen.front].s
        s.lock(options:.readOnly,seed:nil); defer { s.unlock(options:.readOnly,seed:nil) }
        let v = (s.baseAddress+y*s.bytesPerRow+x*4).loadUnaligned(as:UInt32.self)
        return v & 0xff00ff00 | v >> 16 & 255 | (v & 255) << 16
    }
    precondition(screen.frameData(packet([0x10003,0,0x10003,2,0xff0000ff,0x80000001,0xff112233])))
    precondition(dot(2,0) == 0xff112233 && dot(0,0) == 0xff0000ff)
    precondition(!screen.frameData(packet([0x10003,0,0x10003,4,0])))
    precondition(!screen.frameData(packet([0x10003,0,0x10003,0x80000003])))
    screen.frame = NSRect(x:0,y:0,width:600,height:400)
    precondition(screen.area == NSRect(x:0,y:100,width:600,height:200))
    precondition(screen.frameData(packet([0x20002,0,0x20002,0x80000002,1,2,0x80000002,3,4])))
    precondition(dot(1,1) == 4)
    precondition(screen.frameData(packet([0x20002,0x10001,0x10001,0x80000001,9])))
    precondition(dot(1,1) == 9 && dot(0,1) == 3)
    // Small parts one after the other: each surface gets what went into the others.
    var want: [UInt32] = [1,2,3,9]
    for n in 0..<12 {
        let (x, y, v) = (n%2, n/2%2, UInt32(100+n))
        precondition(screen.frameData(packet([0x20002,UInt32(y << 16 | x),0x10001,0x80000001,v])))
        want[y*2+x] = v
        precondition((0..<4).allSatisfy { dot($0%2,$0/2) == want[$0] })
    }
    // What is broken off does not get in front.
    precondition(!screen.frameData(packet([0x20002,0,0x20002,0x80000002,7,7])) && dot(0,0) == want[0])
    precondition(screen.frameData(packet([0x20002,0x10001,0x10001,0x80000001,5])))
    want[3] = 5
    precondition((0..<4).allSatisfy { dot($0%2,$0/2) == want[$0] } && screen.sheets.count < 4)
    let dir = FileManager.default.temporaryDirectory.appendingPathComponent("tinydroid-\(getpid())")
    try! FileManager.default.createDirectory(at:dir,withIntermediateDirectories:true)
    let some = ["a.APK","b.txt","c.xapk"].map { dir.appendingPathComponent($0) }
    for u in some { try! Data().write(to:u) }
    let (one, none, two) = (Screen.order([some[0],some[1]]), Screen.order([dir]), Screen.order(some))
    try! FileManager.default.removeItem(at:dir)
    precondition(one == [some[1],some[0]] && none == nil && two == nil)
    // The bar stays at the lower edge, whatever size the window gets.
    let all = desk(screen,NSRect(x:0,y:0,width:405,height:900))
    all.setFrameSize(NSSize(width:800,height:500))
    precondition(screen.frame == NSRect(x:0,y:44,width:800,height:456))
    precondition(all.subviews.dropFirst().map { $0.frame } == ([4,68,740] as [CGFloat]).map { NSRect(x:$0,y:4,width:56,height:36) })
    // The window has the shape of the picture, whichever side is the short one.
    precondition(Screen.fit(NSSize(width:720,height:1600),NSSize(width:1000,height:1000)) == NSSize(width:450,height:1000))
    precondition(Screen.fit(NSSize(width:1600,height:720),NSSize(width:1000,height:1000)) == NSSize(width:1000,height:450))
    print("Frame tests OK"); exit(0)
}
app.setActivationPolicy(.regular)
// A phone stands up: the window opens as tall as the screen allows, with the shape of a phone
let vis = NSScreen.main?.visibleFrame ?? NSRect(x:0,y:0,width:820,height:660)
let wh = min(1050, (vis.height * 0.85).rounded())
let shape = NSRect(x:0,y:0,width:((wh - bar) * 0.45).rounded(),height:wh)
let window = NSWindow(contentRect:shape,styleMask:[.titled,.closable,.miniaturizable,.resizable],backing:.buffered,defer:false)
window.title = "Tinydroid · Connecting…"
window.contentView = desk(screen,shape)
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
for (title,shortcut,action,code) in [("Back","[",#selector(Screen.key(_:)),4),("Home","1",#selector(Screen.key(_:)),3),("Rotate","t",#selector(Screen.turnScreen),0),("Quick settings",",",#selector(Screen.quick),0),("Connect again","r",#selector(Screen.reconnect),0),("Quit","q",#selector(NSApplication.terminate(_:)),0)] {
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
