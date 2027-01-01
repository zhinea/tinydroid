// AppKit lives on the main thread. Even a sheet or a live resize can call
// the view while Android is painting, so the only way back is a queue.
#import <AppKit/AppKit.h>
#import <AuthenticationServices/AuthenticationServices.h>
#import <QuartzCore/QuartzCore.h>

typedef void (*SendInput)(const void *, int, int, int, float, float, float, float, const char *);
enum { Touch = 1, Wheel, Key, Text, File, Turn, Close, Compose, Answer, Full, Meter };

@interface TDView : NSView <NSWindowDelegate, NSApplicationDelegate, NSTextInputClient, ASWebAuthenticationPresentationContextProviding> {
    int held[128];
    BOOL down;
    NSPoint point;
    NSString *marked;
}
@property const void *queue;
@property SendInput send;
@property BOOL typing;
@property NSRect normalFrame;
@property BOOL restoring;
@property(strong) ASWebAuthenticationSession *login;
@property NSRect caret;
@property(strong) NSBitmapImageRep *picture;
@end

static void wakeApp(void) {
    NSEvent *e = [NSEvent otherEventWithType:NSEventTypeApplicationDefined location:NSZeroPoint modifierFlags:0 timestamp:0 windowNumber:0 context:nil subtype:0 data1:0 data2:0];
    if (e) [NSApp postEvent:e atStart:NO];
}

@implementation TDView
- (ASPresentationAnchor)presentationAnchorForWebAuthenticationSession:(ASWebAuthenticationSession *)session { return self.window; }
- (void)windowWillEnterFullScreen:(NSNotification *)note { self.normalFrame = self.window.frame; }
- (void)windowDidEnterFullScreen:(NSNotification *)note {
    if (!self.restoring) self.send(self.queue, Full, 1, 0, 0, 0, 0, 0, NULL);
    self.restoring = NO;
}
- (void)windowDidFailToEnterFullScreen:(NSWindow *)window { self.restoring = NO; }
- (void)windowDidExitFullScreen:(NSNotification *)note {
    self.restoring = NO;
    self.send(self.queue, Full, 0, 0, 0, 0, 0, 0, NULL);
}
- (BOOL)isFlipped { return YES; }
- (BOOL)isOpaque { return YES; }
- (BOOL)acceptsFirstResponder { return YES; }
- (NSRect)glass {
    NSSize s = self.bounds.size, p = self.picture.size;
    if (!p.width || !p.height) return NSZeroRect;
    CGFloat k = MIN(s.width / p.width, s.height / p.height);
    CGFloat w = k * p.width, h = k * p.height;
    return NSMakeRect((s.width-w)/2, (s.height-h)/2, w, h);
}
- (BOOL)wantsUpdateLayer { return YES; }
- (void)updateLayer {
    // Snapshot into an opaque CGImage so Core Animation never races with in-place bitmap writes or non-premultiplied alpha.
    self.layer.backgroundColor = NSColor.blackColor.CGColor;
    self.layer.contentsGravity = kCAGravityResizeAspect;
    NSBitmapImageRep *pic = self.picture;
    if (!pic || !pic.bitmapData || pic.pixelsWide <= 0 || pic.pixelsHigh <= 0) return;
    size_t len = (size_t)pic.bytesPerRow * (size_t)pic.pixelsHigh;
    NSData *copy = [NSData dataWithBytes:pic.bitmapData length:len];
    CGDataProviderRef provider = CGDataProviderCreateWithCFData((__bridge CFDataRef)copy);
    if (!provider) return;
    CGColorSpaceRef cs = CGColorSpaceCreateDeviceRGB();
    CGImageRef img = CGImageCreate((size_t)pic.pixelsWide, (size_t)pic.pixelsHigh, 8, 32, (size_t)pic.bytesPerRow, cs,
                                   kCGBitmapByteOrderDefault | kCGImageAlphaNoneSkipLast, provider, NULL, true, kCGRenderingIntentDefault);
    CGColorSpaceRelease(cs);
    CGDataProviderRelease(provider);
    if (img) {
        self.layer.contents = (__bridge_transfer id)img;
    }
}
- (BOOL)locate:(NSEvent *)event {
    NSPoint p = [self convertPoint:event.locationInWindow fromView:nil];
    NSRect r = self.glass;
    if (NSIsEmptyRect(r) || (!down && !NSPointInRect(p, r))) return NO;
    CGFloat k = self.picture.size.width / r.size.width;
    point = NSMakePoint((p.x-r.origin.x)*k, (p.y-r.origin.y)*k);
    return YES;
}
- (void)touch:(int)a { self.send(self.queue, Touch, a, 0, point.x, point.y, 0, 0, NULL); }
- (void)mouseDown:(NSEvent *)e { if ([self locate:e]) { down = YES; [self touch:0]; } }
- (void)mouseDragged:(NSEvent *)e { if (down && [self locate:e]) [self touch:2]; }
- (void)mouseUp:(NSEvent *)e { if (down) { [self locate:e]; [self touch:1]; down = NO; } }
- (void)rightMouseDown:(NSEvent *)e { [self back:nil]; }
- (void)scrollWheel:(NSEvent *)e {
    if (down || ![self locate:e]) return;
    BOOL notch = !e.hasPreciseScrollingDeltas;
    NSSize s = self.picture.size;
    CGFloat k = notch ? MIN(s.width, s.height)/5 : s.width/self.glass.size.width;
    self.send(self.queue, Wheel, notch, 0, point.x, point.y, k*e.scrollingDeltaX, k*e.scrollingDeltaY, NULL);
}
- (void)key:(int)code up:(BOOL)up flags:(NSEventModifierFlags)f {
    int meta = (f & NSEventModifierFlagShift ? 1 : 0) | (f & NSEventModifierFlagOption ? 2 : 0) | (f & NSEventModifierFlagControl ? 4096 : 0);
    self.send(self.queue, Key, up, code, meta, 0, 0, 0, NULL);
}
- (void)tap:(int)code { [self key:code up:NO flags:0]; [self key:code up:YES flags:0]; }
- (void)back:(id)sender { [self tap:4]; }
- (void)home:(id)sender { [self tap:3]; }
- (void)turn:(id)sender { self.send(self.queue, Turn, 0, 0, 0, 0, 0, 0, NULL); }
- (void)releaseKeys {
    for (int i = 0; i < 128; ++i) if (held[i]) { [self key:held[i] up:YES flags:0]; held[i] = 0; }
}
- (void)windowDidResignKey:(NSNotification *)note {
    [self releaseKeys];
    if (down) { [self touch:3]; down = NO; }
    [self unmarkText];
}
- (void)keyUp:(NSEvent *)e {
    unsigned k = e.keyCode;
    if (k < 128 && held[k]) { [self key:held[k] up:YES flags:e.modifierFlags]; held[k] = 0; }
}
- (void)keyDown:(NSEvent *)e {
    if (e.modifierFlags & NSEventModifierFlagCommand) {
        if ([e.charactersIgnoringModifiers isEqualToString:@"v"]) {
            NSString *clip = [NSPasteboard.generalPasteboard stringForType:NSPasteboardTypeString];
            if (clip.length) {
                [self.inputContext discardMarkedText];
                [self unmarkText];
                [self insertText:clip replacementRange:NSMakeRange(NSNotFound,0)];
            }
        }
        return;
    }
    if (marked.length) { [self interpretKeyEvents:@[e]]; return; }
    unsigned k = e.keyCode;
    if (k == 103) { if (!e.isARepeat) [self.window toggleFullScreen:nil]; return; }
    if (k == 101) { if (!e.isARepeat) self.send(self.queue, Meter, 0, 0, 0, 0, 0, 0, NULL); return; }
    if (k >= 128) return;
    int code = held[k];
    if (!code) switch (k) {
        case 53: code = 4; break;
        case 123: code = 21; break;
        case 124: code = 22; break;
        case 125: code = 20; break;
        case 126: code = 19; break;
        case 51: code = 67; break;
        case 117: code = 112; break;
        case 36: case 76: code = 66; break;
        case 48: code = 61; break;
        default: {
            NSString *s = e.charactersIgnoringModifiers.lowercaseString;
            BOOL ctrl = (e.modifierFlags & NSEventModifierFlagControl) != 0;
            if ((self.typing && !ctrl) || s.length != 1) break;
            unichar c = [s characterAtIndex:0];
            if (c >= 'a' && c <= 'z') code = 29 + c - 'a';
            if (c >= '0' && c <= '9') code = 7 + c - '0';
            if (c == ' ') code = 62;
        }
    }
    if (code) { held[k] = code; [self key:code up:NO flags:e.modifierFlags]; }
    else if (!(e.modifierFlags & NSEventModifierFlagControl)) [self interpretKeyEvents:@[e]];
}

// Android owns the selection. The input method sees only its unfinished text.
- (BOOL)hasMarkedText { return marked.length > 0; }
- (NSRange)markedRange { return NSMakeRange(marked.length ? 0 : NSNotFound, marked.length); }
- (NSRange)selectedRange { return NSMakeRange(marked.length, 0); }
- (NSArray *)validAttributesForMarkedText { return @[]; }
- (NSUInteger)characterIndexForPoint:(NSPoint)p { return NSNotFound; }
- (NSAttributedString *)attributedSubstringForProposedRange:(NSRange)r actualRange:(NSRangePointer)actual { return nil; }
- (NSRect)firstRectForCharacterRange:(NSRange)r actualRange:(NSRangePointer)actual {
    if (actual) *actual = r;
    NSRect rect = self.glass;
    CGFloat k = (self.picture && self.picture.size.width > 0) ? rect.size.width/self.picture.size.width : 0;
    NSRect cursor = NSMakeRect(rect.origin.x + k*NSMinX(self.caret), rect.origin.y + k*NSMinY(self.caret), 1, MAX(1, k*NSHeight(self.caret)));
    return [self.window convertRectToScreen:[self convertRect:cursor toView:nil]];
}
- (void)setMarkedText:(id)s selectedRange:(NSRange)sel replacementRange:(NSRange)r {
    NSString *raw = [s isKindOfClass:NSString.class] ? s : [s string];
    marked = raw.copy;
    self.send(self.queue, Compose, 0, 0, 0, 0, 0, 0, marked.UTF8String ?: "");
}
- (void)unmarkText {
    if (marked.length) self.send(self.queue, Compose, 0, 0, 0, 0, 0, 0, "");
    marked = nil;
}
- (void)insertText:(id)s replacementRange:(NSRange)r {
    NSString *t = [s isKindOfClass:NSString.class] ? s : [s string];
    marked = nil;
    if (t.length) self.send(self.queue, Text, 0, 0, 0, 0, 0, 0, t.UTF8String);
}
- (BOOL)take:(NSURL *)url {
    NSNumber *regular = nil;
    if (!self.queue || !url.isFileURL || ![url getResourceValue:&regular forKey:NSURLIsRegularFileKey error:nil] || !regular.boolValue) return NO;
    self.send(self.queue, File, 0, 0, 0, 0, 0, 0, url.fileSystemRepresentation);
    wakeApp();
    return YES;
}
- (void)application:(NSApplication *)sender openURLs:(NSArray<NSURL *> *)urls {
    for (NSURL *url in urls) {
        if ([self take:url]) break;
    }
}
- (void)pick:(id)sender {
    if (self.window.attachedSheet) return;
    NSOpenPanel *panel = NSOpenPanel.openPanel;
    [panel beginSheetModalForWindow:self.window completionHandler:^(NSModalResponse result) {
        if (result == NSModalResponseOK) [self take:panel.URL];
    }];
}
- (NSURL *)draggedFile:(id<NSDraggingInfo>)sender {
    NSArray *urls = [sender.draggingPasteboard readObjectsForClasses:@[NSURL.class] options:@{NSPasteboardURLReadingFileURLsOnlyKey: @YES}];
    NSURL *url = urls.firstObject;
    NSNumber *regular = nil;
    if (!url.isFileURL || ![url getResourceValue:&regular forKey:NSURLIsRegularFileKey error:nil] || !regular.boolValue) return nil;
    return url;
}
- (NSDragOperation)draggingEntered:(id<NSDraggingInfo>)sender {
    return [self draggedFile:sender] ? NSDragOperationCopy : NSDragOperationNone;
}
- (BOOL)performDragOperation:(id<NSDraggingInfo>)sender {
    NSURL *url = [self draggedFile:sender];
    return url && [self take:url];
}
- (BOOL)windowShouldClose:(NSWindow *)sender {
    self.send(self.queue, Close, 0, 0, 0, 0, 0, 0, NULL);
    return NO;
}
- (NSApplicationTerminateReply)applicationShouldTerminate:(NSApplication *)sender {
    [self windowShouldClose:self.window];
    return NSTerminateCancel;
}
@end

static TDView *view(void *w) { return (TDView *)[(__bridge NSWindow *)w contentView]; }

static void controls(TDView *v, const char *const *labels) {
    NSMenu *bar = [NSMenu new], *app = [NSMenu new], *menu = [[NSMenu alloc] initWithTitle:@(labels[7])];
    [bar addItemWithTitle:@"" action:NULL keyEquivalent:@""].submenu = app;
    [app addItemWithTitle:@(labels[6]) action:@selector(terminate:) keyEquivalent:@"q"];
    [bar addItemWithTitle:@"" action:NULL keyEquivalent:@""].submenu = menu;
    NSStackView *buttons = [NSStackView new];
    buttons.spacing = 4;
    NSArray *icons = @[@"chevron.backward", @"house", @"rotate.right", @"folder"];
    NSArray *keys = @[@"[", @"H", @"r", @"o"];
    SEL actions[] = { @selector(back:), @selector(home:), @selector(turn:), @selector(pick:) };
    for (int i = 0; i < 4; i++) {
        NSString *title = @(labels[i]);
        [menu addItemWithTitle:title action:actions[i] keyEquivalent:keys[i]].target = v;
        NSImage *icon = [NSImage imageWithSystemSymbolName:icons[i] accessibilityDescription:title];
        NSButton *b = [NSButton buttonWithImage:icon target:v action:actions[i]];
        b.bordered = NO;
        b.toolTip = title;
        [b.widthAnchor constraintEqualToConstant:26].active = YES;
        [buttons addArrangedSubview:b];
    }
    [menu addItem:[NSMenuItem separatorItem]];
    [menu addItemWithTitle:@(labels[4]) action:@selector(toggleFullScreen:) keyEquivalent:@"f"].keyEquivalentModifierMask = NSEventModifierFlagCommand | NSEventModifierFlagControl;
    [menu addItemWithTitle:@(labels[5]) action:@selector(performClose:) keyEquivalent:@"w"];
    NSApp.mainMenu = bar;
    NSTitlebarAccessoryViewController *strip = [NSTitlebarAccessoryViewController new];
    strip.layoutAttribute = NSLayoutAttributeRight;
    buttons.frame = NSMakeRect(0, 0, 124, 26);
    strip.view = buttons;
    [v.window addTitlebarAccessoryViewController:strip];
}

static NSScreen *screenFor(NSWindow *win, const double *saved) {
    if (saved && saved[2] > 0) {
        NSPoint mid = NSMakePoint(saved[0] + saved[2]/2, saved[1] + saved[3]/2);
        for (NSScreen *s in NSScreen.screens) {
            if (NSPointInRect(mid, s.frame)) return s;
        }
        NSRect r = NSMakeRect(saved[0], saved[1], saved[2], saved[3]);
        for (NSScreen *s in NSScreen.screens) {
            if (NSIntersectsRect(r, s.frame)) return s;
        }
    }
    return win.screen ?: NSScreen.mainScreen;
}

static void fit(NSWindow *win, int w, int h, const double *saved) {
    NSScreen *target = screenFor(win, saved);
    NSRect screen = target.visibleFrame;
    CGFloat scale = MAX(0.1, MIN((screen.size.height-48)/h, screen.size.width/w));
    NSRect old = win.frame;
    if (saved && saved[2] > 0) {
        old = NSMakeRect(saved[0], saved[1], saved[2], saved[3]);
        NSSize size = [win contentRectForFrameRect:old].size;
        scale = MIN(scale, MAX(size.width, size.height)/MAX(w,h));
    } else if (!saved) {
        NSSize size = win.contentView.bounds.size;
        scale = MIN(scale, MAX(size.width, size.height)/MAX(w,h));
    } else scale = MIN(scale, 1/(target.backingScaleFactor ?: win.backingScaleFactor));
    scale = MAX(0.1, scale);
    NSRect frame = [win frameRectForContentRect:NSMakeRect(0,0,round(w*scale),round(h*scale))];
    frame.origin = NSMakePoint(NSMidX(old)-NSWidth(frame)/2, NSMidY(old)-NSHeight(frame)/2);
    win.contentAspectRatio = NSMakeSize(w,h);
    [win setFrame:[win constrainFrameRect:frame toScreen:target] display:NO];
    if (saved && !saved[2]) [win center];
}

void *td_open(const void *queue, SendInput send, int w, int h, const double *saved, const char *const *labels) {
    @autoreleasepool {
        if (!NSThread.isMainThread) return NULL;
        [NSApplication sharedApplication];
        if (!NSScreen.mainScreen) return NULL;
        [NSApp setActivationPolicy:NSApplicationActivationPolicyRegular];
        NSWindowStyleMask style = NSWindowStyleMaskTitled | NSWindowStyleMaskClosable | NSWindowStyleMaskMiniaturizable | NSWindowStyleMaskResizable;
        NSWindow *win = [[NSWindow alloc] initWithContentRect:NSMakeRect(0,0,360,640) styleMask:style backing:NSBackingStoreBuffered defer:NO];
        win.releasedWhenClosed = NO;
        win.title = @"Tinydroid";
        win.backgroundColor = NSColor.blackColor;
        win.collectionBehavior = NSWindowCollectionBehaviorFullScreenPrimary;
        TDView *v = [TDView new];
        v.wantsLayer = YES;
        v.layerContentsRedrawPolicy = NSViewLayerContentsRedrawOnSetNeedsDisplay;
        v.queue = queue;
        v.send = send;
        win.contentView = v;
        win.delegate = v;
        NSApp.delegate = v;
        [v registerForDraggedTypes:@[NSPasteboardTypeFileURL]];
        controls(v, labels);
        [NSApp finishLaunching];
        fit(win, w, h, saved);
        [win makeFirstResponder:v];
        [win makeKeyAndOrderFront:nil];
        [NSApp activateIgnoringOtherApps:YES];
        return (__bridge_retained void *)win;
    }
}
void td_close(void *window) {
    @autoreleasepool {
        NSWindow *win = (__bridge_transfer NSWindow *)window;
        TDView *v = (TDView *)win.contentView;
        NSApp.delegate = nil;
        NSApp.mainMenu = nil;
        win.delegate = nil;
        v.queue = NULL;
        [v.login cancel];
        v.login = nil;
        [win close];
    }
}
bool td_frame(void *window, double *f) {
    @autoreleasepool {
        TDView *v = view(window);
        BOOL full = ((v.window.styleMask & NSWindowStyleMaskFullScreen) != 0) || v.restoring;
        NSRect r = full && !NSIsEmptyRect(v.normalFrame) ? v.normalFrame : v.window.frame;
        f[0] = r.origin.x; f[1] = r.origin.y; f[2] = r.size.width; f[3] = r.size.height;
        return full;
    }
}
void td_title(void *window, const char *title) {
    @autoreleasepool {
        if (window && title) view(window).window.title = @(title);
    }
}
size_t td_languages(char *buf, size_t cap) {
    @autoreleasepool {
        if (!buf || !cap) return 0;
        NSString *joined = [NSLocale.preferredLanguages componentsJoinedByString:@"\n"];
        const char *u = joined.UTF8String;
        if (!u) { buf[0] = 0; return 0; }
        size_t n = strnlen(u, cap - 1);
        memcpy(buf, u, n);
        buf[n] = 0;
        return n;
    }
}
void td_events(void) {
    @autoreleasepool {
        for (int i = 0; i < 128; ++i) {
            NSEvent *e = [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:NSDate.distantPast inMode:NSDefaultRunLoopMode dequeue:YES];
            if (!e) break;
            [NSApp sendEvent:e];
        }
        [NSApp updateWindows];
    }
}
void td_sleep(uint64_t ns) {
    @autoreleasepool {
        [NSApp nextEventMatchingMask:NSEventMaskAny untilDate:[NSDate dateWithTimeIntervalSinceNow:ns*1e-9] inMode:NSDefaultRunLoopMode dequeue:NO];
    }
}
uint8_t *td_pixels(void *window, int w, int h) {
    @autoreleasepool {
        TDView *v = view(window);
        if (v.picture.pixelsWide != w || v.picture.pixelsHigh != h) {
            NSBitmapImageRep *p = [[NSBitmapImageRep alloc] initWithBitmapDataPlanes:NULL pixelsWide:w pixelsHigh:h bitsPerSample:8 samplesPerPixel:4 hasAlpha:YES isPlanar:NO colorSpaceName:NSDeviceRGBColorSpace bytesPerRow:4L*w bitsPerPixel:32];
            if (!p || p.bytesPerRow != 4L*w) return NULL;
            if (v.picture) {
                if (v.window.styleMask & NSWindowStyleMaskFullScreen) v.window.contentAspectRatio = NSMakeSize(w, h);
                else fit(v.window, w, h, NULL);
            }
            v.picture = p;
            v.needsDisplay = YES;
        }
        return v.picture.bitmapData;
    }
}
void td_present(void *window) {
    @autoreleasepool {
        TDView *v = view(window);
        v.needsDisplay = YES;
        [v displayIfNeeded];
    }
}
void td_typing(void *window, bool on) {
    @autoreleasepool {
        TDView *v = view(window);
        if (v.typing != on) { [v releaseKeys]; [v unmarkText]; v.typing = on; }
    }
}
void td_caret(void *window, int l, int t, int r, int b) {
    @autoreleasepool {
        TDView *v = view(window);
        v.caret = NSMakeRect(l, t, (CGFloat)r-l, (CGFloat)b-t);
        [v.inputContext invalidateCharacterCoordinates];
    }
}
void td_pick(void *window) { @autoreleasepool { [view(window) pick:nil]; } }

void td_full(void *window, bool on) {
    @autoreleasepool {
        TDView *v = view(window);
        BOOL isFull = (v.window.styleMask & NSWindowStyleMaskFullScreen) != 0;
        if (on) {
            if (!isFull && !v.restoring) {
                v.restoring = YES;
                [v.window toggleFullScreen:nil];
            }
        } else {
            v.restoring = NO;
            if (isFull) [v.window toggleFullScreen:nil];
        }
    }
}
void td_reveal(const char *path) {
    @autoreleasepool {
        NSURL *file = [NSURL fileURLWithPath:@(path)];
        [NSWorkspace.sharedWorkspace activateFileViewerSelectingURLs:@[file]];
    }
}

// Only start a sign-in session for an explicit redirect back to this app.
// Regular web links belong in the user's browser, even for apps with URL schemes.
static NSURLComponents *webURL(const char *text) {
    NSURLComponents *url = [NSURLComponents componentsWithString:@(text)];
    if (!url.host.length || ![@[@"https", @"http"] containsObject:url.scheme.lowercaseString]) return nil;
    return url;
}
static NSString *redirect(NSURLComponents *url, NSString *allowed) {
    for (NSURLQueryItem *item in url.queryItems) {
        if (![@[@"redirect_uri", @"callback_url", @"oauth_callback"] containsObject:item.name]) continue;
        NSString *scheme = [NSURLComponents componentsWithString:item.value ?: @""].scheme.lowercaseString;
        if (scheme.length && [[allowed componentsSeparatedByString:@" "] containsObject:scheme]) return scheme;
    }
    return nil;
}
bool td_is_login(const char *text, const char *allowed) {
    @autoreleasepool { return redirect(webURL(text), @(allowed)) != nil; }
}
bool td_url(void *window, const char *text, const char *allowed) {
    @autoreleasepool {
        TDView *v = view(window);
        NSURLComponents *url = webURL(text);
        if (!url.URL) return false;
        NSString *scheme = redirect(url, @(allowed));
        if (scheme && !v.login) {
            __weak TDView *weakView = v;
            ASWebAuthenticationSessionCompletionHandler done = ^(NSURL *answer, NSError * __unused error) {
                dispatch_async(dispatch_get_main_queue(), ^{
                    TDView *owner = weakView;
                    if (!owner.queue || !owner.login) return;
                    owner.login = nil;
                    NSString *s = [scheme isEqualToString:answer.scheme.lowercaseString] ? answer.absoluteString : @"";
                    owner.send(owner.queue, Answer, 0, 0, 0, 0, 0, 0, s.UTF8String);
                    wakeApp();
                });
            };
            if (@available(macOS 14.4, *)) {
                v.login = [[ASWebAuthenticationSession alloc] initWithURL:url.URL callback:[ASWebAuthenticationSessionCallback callbackWithCustomScheme:scheme] completionHandler:done];
            } else {
                v.login = [[ASWebAuthenticationSession alloc] initWithURL:url.URL callbackURLScheme:scheme completionHandler:done];
            }
            v.login.presentationContextProvider = v;
            if ([v.login start]) return true;
            v.login = nil;
        }
        [NSWorkspace.sharedWorkspace openURL:url.URL];
        return false;
    }
}
