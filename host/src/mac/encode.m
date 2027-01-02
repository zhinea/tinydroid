// VideoToolbox can complete pictures asynchronously. Each of the two slots
// stays with its submission until the host has taken the compressed data.
#import <Foundation/Foundation.h>
#include <stdatomic.h>
#import <VideoToolbox/VideoToolbox.h>
#import <Accelerate/Accelerate.h>

typedef struct {
    CMSampleBufferRef sample;
    atomic_bool done;
} Slot;

typedef struct {
    VTCompressionSessionRef session;
    Slot slots[2];
    unsigned head, pending;
    int width, height, alarm;
    void (*wake)(int);
    bool hevc;
} Encoder;

static void receive(void *ctx, void *source, OSStatus status, VTEncodeInfoFlags flags, CMSampleBufferRef frame) {
    Encoder *e = ctx;
    Slot *slot = source;
    if (status == noErr && !(flags & kVTEncodeInfo_FrameDropped) && frame && CMSampleBufferDataIsReady(frame))
        slot->sample = (CMSampleBufferRef)CFRetain(frame);
    atomic_store(&slot->done, true);
    e->wake(e->alarm);
}

void td_video_close(Encoder *e) {
    if (e->session) {
        VTCompressionSessionCompleteFrames(e->session, kCMTimeInvalid);
        VTCompressionSessionInvalidate(e->session);
        CFRelease(e->session);
    }
    for (int i = 0; i < 2; i++) if (e->slots[i].sample) CFRelease(e->slots[i].sample);
    free(e);
}

static bool rate(Encoder *e, int bps) {
    if (VTSessionSetProperty(e->session, kVTCompressionPropertyKey_AverageBitRate, (__bridge CFNumberRef)@(bps))) return false;
    // AverageBitRate alone lets a complex scroll overshoot for several seconds.
    // Give key frames some headroom even at the lowest rates.
    NSArray *limit = @[@(MAX(160000, bps * 5 / 32)), @1];
    VTSessionSetProperty(e->session, kVTCompressionPropertyKey_DataRateLimits, (__bridge CFArrayRef)limit);
    return true;
}

Encoder *td_video_new(int w, int h, bool hevc, int bps, int alarm, void (*wake)(int)) {
    @autoreleasepool {
        Encoder *e = calloc(1, sizeof(Encoder));
        if (!e) return NULL;
        for (int i = 0; i < 2; i++) atomic_init(&e->slots[i].done, false);
        e->alarm = alarm; e->wake = wake;
        e->width = w; e->height = h; e->hevc = hevc;
        NSDictionary *attrs = @{
            (__bridge NSString *)kCVPixelBufferPixelFormatTypeKey: @(kCVPixelFormatType_32BGRA),
            (__bridge NSString *)kCVPixelBufferWidthKey: @(w),
            (__bridge NSString *)kCVPixelBufferHeightKey: @(h),
            (__bridge NSString *)kCVPixelBufferIOSurfacePropertiesKey: @{}
        };
        NSDictionary *spec = @{(__bridge NSString *)kVTVideoEncoderSpecification_RequireHardwareAcceleratedVideoEncoder: @YES};
        OSStatus status = VTCompressionSessionCreate(NULL, w, h, hevc ? kCMVideoCodecType_HEVC : kCMVideoCodecType_H264,
            (__bridge CFDictionaryRef)spec, (__bridge CFDictionaryRef)attrs, NULL, receive, e, &e->session);
        if (status) { td_video_close(e); return NULL; }
        VTCompressionSessionRef s = e->session;
        CFStringRef profile = hevc ? kVTProfileLevel_HEVC_Main_AutoLevel : kVTProfileLevel_H264_Baseline_AutoLevel;
        if (!hevc) {
            if (@available(macOS 12.0, *)) profile = kVTProfileLevel_H264_ConstrainedBaseline_AutoLevel;
        }
        if (VTSessionSetProperty(s, kVTCompressionPropertyKey_RealTime, kCFBooleanTrue) ||
            VTSessionSetProperty(s, kVTCompressionPropertyKey_AllowFrameReordering, kCFBooleanFalse) ||
            VTSessionSetProperty(s, kVTCompressionPropertyKey_ProfileLevel, profile) || !rate(e, bps)) {
            td_video_close(e); return NULL;
        }
        VTSessionSetProperty(s, kVTCompressionPropertyKey_MaxFrameDelayCount, (__bridge CFNumberRef)@1);
        VTSessionSetProperty(s, kVTCompressionPropertyKey_MaxKeyFrameInterval, (__bridge CFNumberRef)@360);
        VTSessionSetProperty(s, kVTCompressionPropertyKey_ExpectedFrameRate, (__bridge CFNumberRef)@120);
        if (VTCompressionSessionPrepareToEncodeFrames(s)) { td_video_close(e); return NULL; }
        return e;
    }
}

// Turn the length-prefixed Apple sample into Annex B, repeating decoder
// configuration with each random access point, including after a rotation.
typedef void (*Append)(void *, const uint8_t *, size_t);
static bool extract(Encoder *e, CMSampleBufferRef sample, Append put, void *out) {
    CMFormatDescriptionRef format = CMSampleBufferGetFormatDescription(sample);
    CMBlockBufferRef data = CMSampleBufferGetDataBuffer(sample);
    if (!format || !data) return false;
    CFArrayRef a = CMSampleBufferGetSampleAttachmentsArray(sample, false);
    bool sync = !a || !CFArrayGetCount(a) ||
        !CFDictionaryContainsKey(CFArrayGetValueAtIndex(a, 0), kCMSampleAttachmentKey_NotSync);
    int prefix = 0;
    size_t count = 0;
    for (size_t i = 0; i == 0 || (sync && i < count); ++i) {
        const uint8_t *p = NULL;
        size_t len = 0;
        OSStatus status = e->hevc
            ? CMVideoFormatDescriptionGetHEVCParameterSetAtIndex(format, i, &p, &len, &count, &prefix)
            : CMVideoFormatDescriptionGetH264ParameterSetAtIndex(format, i, &p, &len, &count, &prefix);
        if (status || !p || !len || prefix < 1 || prefix > 4) return false;
        if (sync) put(out, p, len);
    }
    char *p = NULL;
    size_t avail = 0, n = 0;
    if (CMBlockBufferGetDataPointer(data, 0, &avail, &n, &p) || !n) return false;
    __attribute__((objc_precise_lifetime)) NSMutableData *copy = nil;
    if (avail < n) {
        copy = [NSMutableData dataWithLength:n];
        p = copy.mutableBytes;
        if (CMBlockBufferCopyDataBytes(data, 0, n, p)) return false;
    }
    while (n) {
        if (n < (size_t)prefix) return false;
        size_t len = 0;
        for (int i = 0; i < prefix; ++i) len = (len << 8) | (uint8_t)*p++;
        n -= prefix;
        if (!len || len > n) return false;
        put(out, (const uint8_t *)p, len);
        p += len;
        n -= len;
    }
    return true;
}

bool td_video_frame(Encoder *e, const uint8_t *rgba, int64_t ticks) {
    @autoreleasepool {
        if (e->pending == 2) return false;
        CVPixelBufferPoolRef pool = VTCompressionSessionGetPixelBufferPool(e->session);
        CVPixelBufferRef pix = NULL;
        if (!pool || CVPixelBufferPoolCreatePixelBuffer(NULL, pool, &pix)) return false;
        if (CVPixelBufferLockBaseAddress(pix, 0)) { CVPixelBufferRelease(pix); return false; }
        vImage_Buffer src = {(void *)rgba, e->height, e->width, e->width * 4};
        vImage_Buffer dst = {CVPixelBufferGetBaseAddress(pix), e->height, e->width, CVPixelBufferGetBytesPerRow(pix)};
        const uint8_t map[4] = {2, 1, 0, 3};
        vImage_Error error = vImagePermuteChannels_ARGB8888(&src, &dst, map, kvImageDoNotTile);
        CVPixelBufferUnlockBaseAddress(pix, 0);
        if (error) { CVPixelBufferRelease(pix); return false; }
        CMTime time = CMTimeMake(ticks, 90000);
        Slot *slot = &e->slots[(e->head + e->pending) % 2];
        OSStatus status = VTCompressionSessionEncodeFrame(e->session, pix, time, kCMTimeInvalid,
            NULL, slot, NULL);
        CVPixelBufferRelease(pix);
        if (status) return false;
        e->pending++;
        return true;
    }
}

// Callbacks need not finish in order. Never send a dependent frame first.
int td_video_take(Encoder *e, bool flush, Append put, void *out) {
    @autoreleasepool {
        if (!e->pending) return 0;
        Slot *slot = &e->slots[e->head];
        if (flush && VTCompressionSessionCompleteFrames(e->session, kCMTimeInvalid)) return -1;
        if (!atomic_load(&slot->done)) return flush ? -1 : 0;
        bool ok = slot->sample && extract(e, slot->sample, put, out);
        if (slot->sample) CFRelease(slot->sample);
        slot->sample = NULL;
        atomic_store(&slot->done, false);
        e->head ^= 1;
        e->pending--;
        return ok ? 1 : -1;
    }
}
