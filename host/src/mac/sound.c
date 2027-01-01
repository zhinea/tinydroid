// The interpreter writes whole stereo frames. Only the output unit reads them.
// Its real-time callback must never wait for the interpreter, allocate or log.
#include <AudioToolbox/AudioToolbox.h>
#include <stdatomic.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

enum { capacity = 8192, mask = capacity - 1 };
typedef struct {
    AudioUnit unit;
    int initialized;
    int started;
    _Atomic uint64_t put, got;
    int16_t samples[capacity][2];
} Speaker;

Speaker *td_sound_new(void) {
    Speaker *s = calloc(1, sizeof(*s));
    if (s) {
        atomic_init(&s->put, 0);
        atomic_init(&s->got, 0);
    }
    return s;
}

uint64_t td_sound_position(Speaker *s) {
    return atomic_load_explicit(&s->got, memory_order_acquire);
}

// Leave some room for a late mixer tick at the start of each burst. A short
// sound still plays even when the producer sends nothing after it.
size_t td_sound_write(Speaker *s, const int16_t *in, size_t frames, size_t lead) {
    uint64_t put = atomic_load_explicit(&s->put, memory_order_relaxed);
    size_t used = put - td_sound_position(s);
    if (!used && frames && lead < capacity) {
        for (size_t i = 0; i < lead; ++i) {
            int16_t *p = s->samples[put++ & mask];
            p[0] = p[1] = 0;
        }
        used = lead;
    }
    if (frames > capacity - used) frames = capacity - used;
    size_t at = put & mask, first = capacity - at;
    if (first > frames) first = frames;
    memcpy(s->samples + at, in, first * 4);
    if (first < frames) memcpy(s->samples, in + first * 2, (frames - first) * 4);
    atomic_store_explicit(&s->put, put + frames, memory_order_release);
    return frames;
}

size_t td_sound_read(Speaker *s, int16_t *out, size_t frames) {
    uint64_t got = atomic_load_explicit(&s->got, memory_order_relaxed);
    size_t n = atomic_load_explicit(&s->put, memory_order_acquire) - got;
    if (n > frames) n = frames;
    size_t at = got & mask, first = capacity - at;
    if (first > n) first = n;
    memcpy(out, s->samples + at, first * 4);
    if (first < n) memcpy(out + first * 2, s->samples, (n - first) * 4);
    if (n < frames) memset(out + n * 2, 0, (frames - n) * 4);
    atomic_store_explicit(&s->got, got + n, memory_order_release);
    return n;
}

static OSStatus render(void *ctx, AudioUnitRenderActionFlags *flags, const AudioTimeStamp *time,
                       UInt32 bus, UInt32 frames, AudioBufferList *io) {
    (void)time;
    (void)bus;
    if (!frames) return noErr;
    if (!io || io->mNumberBuffers != 1) return kAudio_ParamError;
    AudioBuffer *b = io->mBuffers;
    if (!b->mData || b->mNumberChannels != 2 || b->mDataByteSize / 4 < frames) return kAudio_ParamError;
    if (!td_sound_read(ctx, b->mData, frames)) *flags |= kAudioUnitRenderAction_OutputIsSilence;
    b->mDataByteSize = frames * 4;
    return noErr;
}

OSStatus td_sound_start(Speaker *s, UInt32 rate) {
    if (s->unit) return kAudio_ParamError;
    AudioComponentDescription desc = { kAudioUnitType_Output, kAudioUnitSubType_DefaultOutput, kAudioUnitManufacturer_Apple, 0, 0 };
    AudioComponent component = AudioComponentFindNext(NULL, &desc);
    if (!component) return kAudioUnitErr_FailedInitialization;
    AudioUnit unit = NULL;
    OSStatus e = AudioComponentInstanceNew(component, &unit);
    if (e) return e;
    s->unit = unit;
    AudioStreamBasicDescription fmt = {
        .mSampleRate = rate, .mFormatID = kAudioFormatLinearPCM,
        .mFormatFlags = kAudioFormatFlagIsSignedInteger | kAudioFormatFlagIsPacked | kAudioFormatFlagsNativeEndian,
        .mBytesPerPacket = 4, .mFramesPerPacket = 1, .mBytesPerFrame = 4, .mChannelsPerFrame = 2, .mBitsPerChannel = 16
    };
    AURenderCallbackStruct cb = { render, s };
    e = AudioUnitSetProperty(unit, kAudioUnitProperty_StreamFormat, kAudioUnitScope_Input, 0, &fmt, sizeof(fmt));
    if (!e) e = AudioUnitSetProperty(unit, kAudioUnitProperty_SetRenderCallback, kAudioUnitScope_Input, 0, &cb, sizeof(cb));
    if (!e) { e = AudioUnitInitialize(unit); if (!e) s->initialized = 1; }
    if (!e) { e = AudioOutputUnitStart(unit); if (!e) s->started = 1; }
    return e;
}

OSStatus td_sound_close(Speaker *s) {
    if (s->unit) {
        if (s->started) {
            OSStatus se = AudioOutputUnitStop(s->unit);
            if (se) return se;
            s->started = 0;
        }
        AURenderCallbackStruct none = { NULL, NULL };
        AudioUnitSetProperty(s->unit, kAudioUnitProperty_SetRenderCallback, kAudioUnitScope_Input, 0, &none, sizeof(none));
        if (s->initialized) {
            AudioUnitUninitialize(s->unit);
            s->initialized = 0;
        }
        // Keep the callback's memory alive if the system still owns the unit.
        OSStatus e = AudioComponentInstanceDispose(s->unit);
        if (e) return e;
        s->unit = NULL;
    }
    free(s);
    return noErr;
}
