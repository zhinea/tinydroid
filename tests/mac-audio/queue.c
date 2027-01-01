// Run the same ring as the default output, without the clock or a physical device.
#include "../../host/src/mac/sound.c"
#include <assert.h>
#include <pthread.h>
#include <stdio.h>
#include <unistd.h>

enum { total = 48000 * 60 };

static void *produce(void *ctx) {
    int16_t samples[2048];
    for (size_t at = 0; at < total; ) {
        size_t n = (at * 7 + 731) % 1024 + 1;
        if (n > total - at) n = total - at;
        for (size_t i = 0; i < n; ++i) {
            samples[2*i] = (int16_t)(at + i);
            samples[2*i+1] = (int16_t)~(at + i);
        }
        // Retry the tail so every frame must arrive exactly once.
        at += td_sound_write(ctx, samples, n, 0);
    }
    return NULL;
}

int main(void) {
    alarm(30);
    Speaker *s = td_sound_new();
    pthread_t thread;
    if (!s || pthread_create(&thread, NULL, produce, s)) return 1;
    int16_t samples[1536];
    for (size_t at = 0; at < total; ) {
        size_t size = (at * 19 + 102) % 768 + 1;
        size_t n = td_sound_read(s, samples, size);
        assert(n <= size);
        for (size_t i = 0; i < n; ++i) {
            assert(samples[2*i] == (int16_t)(at+i));
            assert(samples[2*i+1] == (int16_t)~(at+i));
        }
        for (size_t i = n*2; i < size*2; ++i) assert(samples[i] == 0);
        at += n;
    }
    if (pthread_join(thread, NULL)) return 1;
    assert(td_sound_position(s) == total);
    if (td_sound_close(s)) return 1;
    printf("verified %d stereo frames in the ring\n", total);
}
