// Exercise the actual AppKit view on the main thread, without starting a device.
#import "../host/src/mac/window.m"
#include <stdio.h>
#include <stdlib.h>

#define check(expr) do { if (!(expr)) { fprintf(stderr, "%s:%d: check failed: %s\n", __FILE__, __LINE__, #expr); abort(); } } while (0)

static int composing, committed, entered, left;
static void input(const void *q, int event, int a, int b, float x, float y, float z, float w, const char *s) {
    (void)b; (void)x; (void)y; (void)z; (void)w;
    check(q == &entered);
    if (event == Compose && !strcmp(s, "ni")) ++composing;
    if (event == Text && !strcmp(s, "你")) ++committed;
    if (event == Full) { if (a) ++entered; else ++left; }
}

static void waitFor(void *w, int *event) {
    NSDate *end = [NSDate dateWithTimeIntervalSinceNow:6];
    while (!*event && end.timeIntervalSinceNow > 0) { td_events(); td_sleep(10000000); }
    if (*event != 1) {
        td_close(w);
        check(*event == 1);
    }
}

int main(void) {
    @autoreleasepool {
        const char *labels[] = {"Back", "Home", "Rotate", "Open APK", "Full screen", "Close", "Quit Tinydroid", "Window"};
        double saved[4] = {0}, normal[4];
        void *w = td_open(&entered, input, 720, 1280, saved, labels);
        check(w != NULL);
        uint8_t *px = td_pixels(w, 720, 1280);
        check(px != NULL);
        td_present(w);
        td_events();
        bool isFull = td_frame(w, normal);
        check(!isFull && normal[2] > 0 && normal[3] > 0);
        td_typing(w, true);
        TDView *v = view(w);
        NSRange none = NSMakeRange(NSNotFound, 0);
        [v setMarkedText:@"ni" selectedRange:NSMakeRange(2, 0) replacementRange:none];
        check(v.hasMarkedText && composing == 1);
        [v insertText:@"你" replacementRange:none];
        check(!v.hasMarkedText && committed == 1);
        [v.window toggleFullScreen:nil];
        waitFor(w, &entered);
        isFull = td_frame(w, saved);
        check(isFull);
        for (int i = 0; i < 4; i++) check(fabs(saved[i] - normal[i]) < 1);
        td_full(w, false);
        waitFor(w, &left);
        isFull = td_frame(w, saved);
        check(!isFull);
        td_close(w);
        puts("AppKit composition, full screen and window geometry passed");
    }
}
