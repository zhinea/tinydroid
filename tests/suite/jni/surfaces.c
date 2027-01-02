// Pictures and shared memory from native code: AHardwareBuffer, ASharedMemory, AImageDecoder, AndroidBitmap_compress, images of EGL.
typedef unsigned char u8;
typedef unsigned u32;
typedef unsigned long u64;
typedef struct { u32 w, h, layers, format; u64 usage; u32 stride, a; u64 b; } desc;
typedef struct { u32 w, h, stride, format, flags; } info;
void *dlopen(const char *, int), *dlsym(void *, const char *), *mmap(void *, u64, int, int, int, long);
int munmap(void *, u64), close(int), memcmp(const void *, const void *, u64), *__errno(void);
void *memcpy(void *, const void *, u64);
#define JNI(n) ((void *)((void **)*env)[n])
#define F(ret, lib, name, ...) ret (*name)(__VA_ARGS__) = dlsym(lib, #name); if (!name) return 1000 + __LINE__
#define OK(x) do { if (!(x)) return __LINE__; } while (0)
static u8 out[4096]; static u64 outs; static int calls;
static int take(void *me, const void *p, u64 n) { calls++; if (outs + n > sizeof out) return 0; memcpy(out + outs, p, n); outs += n; return (long)me == 77; }
/** 0, or the line that is wrong. `hard` is 4x2 with red at (1, 0); `pal` is shared memory that begins with 1, 2, 3; `png` is 3x2: red, green, blue over half transparent white. */
int Java_id_tinydroid_suite_Surfaces_nativeImage(void **env, void *cls, void *hard, void *pal, void *png, void **back) {
    void *a = dlopen("libandroid.so", 2), *j = dlopen("libjnigraphics.so", 2);
    F(void *, a, AHardwareBuffer_fromHardwareBuffer, void *, void *);
    F(int, a, AHardwareBuffer_allocate, const desc *, void **);
    F(void, a, AHardwareBuffer_acquire, void *);
    F(void, a, AHardwareBuffer_release, void *);
    F(void, a, AHardwareBuffer_describe, const void *, desc *);
    F(int, a, AHardwareBuffer_lock, void *, u64, int, const void *, void **);
    F(int, a, AHardwareBuffer_lockAndGetInfo, void *, u64, int, const void *, void **, int *, int *);
    F(int, a, AHardwareBuffer_unlock, void *, int *);
    F(int, a, AHardwareBuffer_isSupported, const desc *);
    void *h = AHardwareBuffer_fromHardwareBuffer(env, hard); OK(h);
    desc d = { 0 }; AHardwareBuffer_describe(h, &d); OK(d.w == 4 && d.h == 2 && d.layers == 1 && d.format == 1 && d.stride >= 4);
    u32 *p = 0; int bpp = 0, row = 0, fence = 5; AHardwareBuffer_acquire(h);
    OK(AHardwareBuffer_lock(h, 3, -1, 0, (void **)&p) == 0 && p[1] == 0xff0000ff); p[1] = 0xff00ff00; OK(AHardwareBuffer_unlock(h, &fence) == 0 && fence == -1); AHardwareBuffer_release(h);
    desc n = { 16, 8, 1, 1, 0x333 }; OK(AHardwareBuffer_isSupported(&n)); desc bad = { 16, 8, 1, 0x7777, 3 }; OK(!AHardwareBuffer_isSupported(&bad)); void *m = 0; OK(AHardwareBuffer_allocate(&bad, &m) != 0);
    OK(AHardwareBuffer_allocate(&n, &m) == 0 && m); OK(AHardwareBuffer_lockAndGetInfo(m, 0x33, -1, 0, (void **)&p, &bpp, &row) == 0 && bpp == 4 && row >= 64);
    for (int y = 0; y < 8; y++) for (int x = 0; x < 16; x++) p[y * row / 4 + x] = 0xff000000 | x * 16 | y * 32 << 8; AHardwareBuffer_unlock(m, 0);

    // shared memory: from Java, and of our own
    F(int, a, ASharedMemory_dupFromJava, void *, void *);
    F(int, a, ASharedMemory_create, const char *, u64);
    F(u64, a, ASharedMemory_getSize, int);
    F(int, a, ASharedMemory_setProt, int, int);
    int fd = ASharedMemory_dupFromJava(env, pal); OK(fd > 2); OK(ASharedMemory_getSize(fd) == 5000); u8 *q = mmap(0, 5000, 3, 1, fd, 0); OK((long)q > 0 && q[0] == 1 && q[2] == 3); q[4999] = 42; munmap(q, 5000); close(fd);
    fd = ASharedMemory_create("attempt", 9000); OK(fd > 2 && ASharedMemory_getSize(fd) == 9000); q = mmap(0, 9000, 3, 1, fd, 0); OK((long)q > 0 && q[8999] == 0); q[0] = 9;
    OK(ASharedMemory_setProt(fd, 1) == 0 && ASharedMemory_setProt(fd, 3) != 0); OK(mmap(0, 9000, 3, 1, fd, 0) == (void *)-1); u8 *r = mmap(0, 9000, 1, 1, fd, 0); OK((long)r > 0 && r[0] == 9); q[1] = 8; OK(r[1] == 8); munmap(q, 9000); munmap(r, 9000); close(fd); OK(ASharedMemory_getSize(999) == 0);

    // a picture is read and written
    F(int, j, AImageDecoder_createFromBuffer, const void *, u64, void **);
    F(const void *, j, AImageDecoder_getHeaderInfo, void *);
    F(int, j, AImageDecoderHeaderInfo_getWidth, const void *);
    F(const char *, j, AImageDecoderHeaderInfo_getMimeType, const void *);
    F(int, j, AImageDecoder_setTargetSize, void *, int, int);
    F(u64, j, AImageDecoder_getMinimumStride, void *);
    F(int, j, AImageDecoder_decodeImage, void *, void *, u64, u64);
    F(int, j, AImageDecoder_setUnpremultipliedRequired, void *, int);
    F(void, j, AImageDecoder_delete, void *);
    F(int, j, AndroidBitmap_compress, const info *, int, const void *, int, int, void *, int (*)(void *, const void *, u64));
    int len = ((int (*)(void *, void *))JNI(171))(env, png); void *bytes = ((void *(*)(void *, void *, void *))JNI(184))(env, png, 0); void *k = 0; u32 px[24];
    OK(AImageDecoder_createFromBuffer("keine", 5, &k) == -9); OK(AImageDecoder_createFromBuffer(bytes, len, &k) == 0 && k); const void *i = AImageDecoder_getHeaderInfo(k); OK(AImageDecoderHeaderInfo_getWidth(i) == 3 && !memcmp(AImageDecoderHeaderInfo_getMimeType(i), "image/png", 10));
    OK(AImageDecoder_getMinimumStride(k) == 12 && AImageDecoder_decodeImage(k, px, 8, 96) == -5 && AImageDecoder_decodeImage(k, px, 16, 32) == 0); OK(px[0] == 0xff0000ff && px[1] == 0xff00ff00 && px[2] == 0xffff0000 && px[4] == 0x80808080);
    AImageDecoder_setUnpremultipliedRequired(k, 1); OK(AImageDecoder_decodeImage(k, px, 12, 24) == 0 && px[3] == 0x80ffffff); OK(AImageDecoder_setTargetSize(k, 6, 4) == 0 && AImageDecoder_getMinimumStride(k) == 24 && AImageDecoder_decodeImage(k, px, 24, 96) == 0 && px[0] == 0xff0000ff); AImageDecoder_delete(k);
    info f = { 3, 2, 12, 1, 0 }; u32 src[6] = { 0xff0000ff, 0xff00ff00, 0xffff0000, 0x80808080, 0, 0xffffffff }; OK(AndroidBitmap_compress(&f, 0, src, 1, 100, (void *)77, take) == 0 && calls > 0 && outs > 40); OK(AndroidBitmap_compress(&f, 0, src, 9, 100, (void *)77, take) == -1);
    OK(AImageDecoder_createFromBuffer(out, outs, &k) == 0 && AImageDecoder_decodeImage(k, px, 12, 24) == 0 && !memcmp(px, src, 24)); AImageDecoder_delete(k); outs = 0; OK(AndroidBitmap_compress(&f, 0, src, 1, 100, (void *)78, take) < 0);
    // one that lies in shared memory
    fd = ASharedMemory_create("", len); q = mmap(0, len, 3, 1, fd, 0); OK((long)q > 0); memcpy(q, bytes, len); F(int, j, AImageDecoder_createFromFd, int, void **); k = 0;
    OK(AImageDecoder_createFromFd(fd, &k) == 0 && AImageDecoderHeaderInfo_getWidth(AImageDecoder_getHeaderInfo(k)) == 3 && AImageDecoder_decodeImage(k, px, 12, 24) == 0 && px[1] == 0xff00ff00); AImageDecoder_delete(k); munmap(q, len); close(fd);
    ((void (*)(void *, void *, void *, int))JNI(192))(env, png, bytes, 2);

    // the picture in a texture, by way of an image of EGL; there is a context
    void *e = dlopen("libEGL.so", 2), *g = dlopen("libGLESv2.so", 2);
    F(void *, e, eglGetProcAddress, const char *);
    F(void *, e, eglGetCurrentDisplay);
    F(void, g, glGenTextures, int, u32 *); F(void, g, glBindTexture, u32, u32); F(void, g, glGenFramebuffers, int, u32 *); F(void, g, glBindFramebuffer, u32, u32); F(void, g, glFramebufferTexture2D, u32, u32, u32, u32, int); F(void, g, glReadPixels, int, int, int, int, u32, u32, void *); F(u32, g, glGetError); F(u32, g, glCheckFramebufferStatus, u32);
    void *(*client)(const void *) = eglGetProcAddress("eglGetNativeClientBufferANDROID"), *(*make)(void *, void *, u32, void *, const int *) = eglGetProcAddress("eglCreateImageKHR"); void (*target)(u32, void *) = eglGetProcAddress("glEGLImageTargetTexture2DOES"); int (*gone)(void *, void *) = eglGetProcAddress("eglDestroyImageKHR"); OK(client && make && target && gone);
    void *image = make(eglGetCurrentDisplay(), 0, 0x3140, client(m), 0); OK(image); OK(!make(eglGetCurrentDisplay(), 0, 0x3140, 0, 0));
    u32 t = 0, fb = 0, c = 0; glGenTextures(1, &t); glBindTexture(0x0de1, t); target(0x0de1, image); OK(glGetError() == 0); glGenFramebuffers(1, &fb); glBindFramebuffer(0x8d40, fb); glFramebufferTexture2D(0x8d40, 0x8ce0, 0x0de1, t, 0); OK(glCheckFramebufferStatus(0x8d40) == 0x8cd5);
    glReadPixels(5, 6, 1, 1, 0x1908, 0x1401, &c); OK(c == (0xff000000 | 5 * 16 | 6 * 32 << 8)); glBindFramebuffer(0x8d40, 0); OK(gone(eglGetCurrentDisplay(), image)); OK(glGetError() == 0);

    // what is made here goes to Java
    F(void *, a, AHardwareBuffer_toHardwareBuffer, void *, void *);
    void *o = AHardwareBuffer_toHardwareBuffer(env, m); OK(o); ((void (*)(void *, void *, int, void *))JNI(174))(env, back, 0, o); AHardwareBuffer_release(m);
    // a graphics card that is not there is not found either
    void *v = dlopen("libvulkan.so", 2); if (v) { F(int, v, vkCreateInstance, const void *, const void *, void **); void *in = 0; OK(vkCreateInstance(0, 0, &in) < 0);
        // engines ask for all functions by name, as Flutter does: without an instance only for those that make one
        F(void *, v, vkGetInstanceProcAddr, void *, const char *); int (*make)(const void *, const void *, void **) = vkGetInstanceProcAddr(0, "vkCreateInstance"), (*list)(const char *, u32 *, void *) = vkGetInstanceProcAddr(0, "vkEnumerateInstanceExtensionProperties"), (*version)(u32 *) = vkGetInstanceProcAddr(0, "vkEnumerateInstanceVersion");
        u32 n = 7; OK(make && make(0, 0, &in) < 0); OK(list && list(0, &n, 0) == 0 && n == 0); OK(version && version(&n) == 0 && n >> 22 == 1); OK(!vkGetInstanceProcAddr(0, "vkCreateDevice")); }
    return 0;
}

/** Textures made of one image of EGL have the same pixels, also in contexts that have nothing else in common. There is a context; 0, or the line that is wrong. */
int Java_id_tinydroid_suite_Surfaces_images(void **env, void *cls) {
    void *e = dlopen("libEGL.so", 2), *g = dlopen("libGLESv2.so", 2); const u32 red = 0xff0000ff, green = 0xff00ff00, blue = 0xffff0000; const u32 reds[] = { red, red, red, red }, blues[] = { blue, blue, blue, blue };
    F(void *, e, eglGetProcAddress, const char *); F(void *, e, eglGetCurrentDisplay); F(void *, e, eglGetCurrentContext); F(void *, e, eglGetCurrentSurface, int); F(u32, e, eglMakeCurrent, void *, void *, void *, void *); F(void *, e, eglCreateContext, void *, void *, void *, const int *); F(u32, e, eglDestroyContext, void *, void *); F(int, e, eglGetError);
    F(void, g, glGenTextures, int, u32 *); F(void, g, glDeleteTextures, int, const u32 *); F(void, g, glBindTexture, u32, u32); F(void, g, glTexParameteri, u32, u32, int); F(void, g, glTexImage2D, u32, int, int, int, int, int, u32, u32, const void *); F(void, g, glTexSubImage2D, u32, int, int, int, int, int, u32, u32, const void *);
    F(void, g, glGenFramebuffers, int, u32 *); F(void, g, glBindFramebuffer, u32, u32); F(void, g, glFramebufferTexture2D, u32, u32, u32, u32, int); F(void, g, glReadPixels, int, int, int, int, u32, u32, void *); F(void, g, glClearColor, float, float, float, float); F(void, g, glClear, u32); F(void, g, glFlush); F(u32, g, glGetError);
    F(u32, g, glCreateShader, u32); F(void, g, glShaderSource, u32, int, const char **, const int *); F(void, g, glCompileShader, u32); F(u32, g, glCreateProgram); F(void, g, glAttachShader, u32, u32); F(void, g, glLinkProgram, u32); F(void, g, glUseProgram, u32); F(int, g, glGetAttribLocation, u32, const char *); F(void, g, glVertexAttribPointer, u32, int, u32, int, int, const void *); F(void, g, glEnableVertexAttribArray, u32); F(void, g, glDrawArrays, u32, int, int); F(void, g, glViewport, int, int, int, int);
    void *(*make)(void *, void *, u32, void *, const int *) = eglGetProcAddress("eglCreateImageKHR"); void (*target)(u32, void *) = eglGetProcAddress("glEGLImageTargetTexture2DOES"); int (*gone)(void *, void *) = eglGetProcAddress("eglDestroyImageKHR"); OK(make && target && gone);
    static const int want[] = { 0x3098, 2, 0x3038 }; static const float all[] = { -1, -1, 1, -1, -1, 1, 1, 1 };
    void *d = eglGetCurrentDisplay(), *s = eglGetCurrentSurface(0x3059), *one = eglGetCurrentContext(), *two = eglCreateContext(d, 0, 0, want); OK(d && s && one && two);
    u32 a[2] = { 0 }, b[2] = { 0 }, fa = 0, fb = 0, c = 0;
#define IN(x) OK(eglMakeCurrent(d, s, s, x))
#define PIXEL (glReadPixels(1, 1, 1, 1, 0x1908, 0x1401, &c), c)
#define SEE(t) (glFramebufferTexture2D(0x8d40, 0x8ce0, 0x0de1, t, 0), PIXEL)
#define FILL(t, r, g, b) (glFramebufferTexture2D(0x8d40, 0x8ce0, 0x0de1, t, 0), glClearColor(r, g, b, 1), glClear(0x4000))
    // what was drawn into it just before belongs to the image, too
    glGenTextures(2, a); glBindTexture(0x0de1, a[0]); glTexImage2D(0x0de1, 0, 0x1908, 2, 2, 0, 0x1908, 0x1401, blues); glGenFramebuffers(1, &fa); glBindFramebuffer(0x8d40, fa); FILL(a[0], 0, 1, 0);
    void *i = make(d, one, 0x30b1, (void *)(u64)a[0], 0); OK(i); OK(!make(d, one, 0x30b1, (void *)12345, 0) && eglGetError() == 0x300c); OK(!make(d, (void *)0x77770, 0x30b1, (void *)(u64)a[0], 0) && eglGetError() == 0x3006); glFlush();
    // the other context has the same number for a texture of its own
    IN(two); glGenTextures(2, b); glBindTexture(0x0de1, b[0]); glTexImage2D(0x0de1, 0, 0x1908, 2, 2, 0, 0x1908, 0x1401, blues); glGenFramebuffers(1, &fb); glBindFramebuffer(0x8d40, fb);
    glBindTexture(0x0de1, b[1]); target(0x0de1, i); glTexParameteri(0x0de1, 0x2801, 0x2600); OK(glGetError() == 0); OK(SEE(b[1]) == green); OK(SEE(b[0]) == blue); glFlush();
    // what one draws now the other one sees, and a shader as well
    IN(one); FILL(a[0], 1, 0, 0); glFlush(); IN(two); OK(SEE(b[1]) == red); OK(SEE(b[0]) == blue);
    const char *v = "attribute vec2 a; void main() { gl_Position = vec4(a, 0., 1.); }", *f = "precision mediump float; uniform sampler2D s; void main() { gl_FragColor = texture2D(s, vec2(.5)); }";
    u32 p = glCreateProgram(), h = glCreateShader(0x8b31), k = glCreateShader(0x8b30); glShaderSource(h, 1, &v, 0); glShaderSource(k, 1, &f, 0); glCompileShader(h); glCompileShader(k); glAttachShader(p, h); glAttachShader(p, k); glLinkProgram(p); glUseProgram(p); int at = glGetAttribLocation(p, "a"); OK(at >= 0); glVertexAttribPointer(at, 2, 0x1406, 0, 0, all); glEnableVertexAttribArray(at);
    glBindFramebuffer(0x8d40, 0); glViewport(0, 0, 8, 8); glDrawArrays(5, 0, 4); OK(PIXEL == red);
    IN(one); FILL(a[0], 0, 0, 1); glFlush(); IN(two); glBindTexture(0x0de1, b[1]); glDrawArrays(5, 0, 4); OK(PIXEL == blue);
    // and the other way round, also for a part of it
    glBindFramebuffer(0x8d40, fb); FILL(b[1], 0, 1, 0); glFlush(); IN(one); OK(SEE(a[0]) == green); glBindTexture(0x0de1, a[0]); glTexSubImage2D(0x0de1, 0, 1, 1, 1, 1, 0x1908, 0x1401, blues); glFlush(); IN(two); OK(SEE(b[1]) == blue);
    // two of them in the same context: what is drawn into one comes before what is written into the other one afterwards
    { u32 t; glGenTextures(1, &t); glBindTexture(0x0de1, t); target(0x0de1, i); FILL(b[1], 0, 1, 0); glTexSubImage2D(0x0de1, 0, 0, 0, 2, 2, 0x1908, 0x1401, reds); OK(PIXEL == red); OK(SEE(t) == red); glTexSubImage2D(0x0de1, 0, 0, 0, 2, 2, 0x1908, 0x1401, blues); OK(SEE(b[1]) == blue); glDeleteTextures(1, &t); glBindTexture(0x0de1, b[1]); glFlush(); }
    // a texture with a new picture goes its own way; the image stays what it was, without the texture that it was made of as well
    IN(one); glTexImage2D(0x0de1, 0, 0x1908, 2, 2, 0, 0x1908, 0x1401, reds); OK(SEE(a[0]) == red); FILL(a[0], 0, 1, 0); glFlush(); IN(two); OK(SEE(b[1]) == blue);
    IN(one); glDeleteTextures(1, a); glBindTexture(0x0de1, a[1]); target(0x0de1, i); OK(gone(d, i)); OK(SEE(a[1]) == blue); IN(two); FILL(b[1], 1, 0, 0); OK(glGetError() == 0); glFlush(); IN(one); OK(SEE(a[1]) == red);
    glBindFramebuffer(0x8d40, 0); OK(eglDestroyContext(d, two)); OK(glGetError() == 0); return 0;
}

/** An image of EGL is only made of a texture that is there, in the context that is asked. There is a context; 0, or the line that is wrong. */
int Java_id_tinydroid_suite_Surfaces_missing(void **env, void *cls) {
    void *e = dlopen("libEGL.so", 2), *g = dlopen("libGLESv2.so", 2);
    F(void *, e, eglGetProcAddress, const char *); F(void *, e, eglGetCurrentDisplay); F(void *, e, eglGetCurrentContext); F(void *, e, eglGetCurrentSurface, int); F(u32, e, eglMakeCurrent, void *, void *, void *, void *); F(void *, e, eglCreateContext, void *, void *, void *, const int *); F(u32, e, eglDestroyContext, void *, void *); F(int, e, eglGetError);
    F(void, g, glGenTextures, int, u32 *); F(void, g, glDeleteTextures, int, const u32 *); F(void, g, glBindTexture, u32, u32); F(void, g, glTexImage2D, u32, int, int, int, int, int, u32, u32, const void *); F(void, g, glGetIntegerv, u32, int *); F(u32, g, glGetError);
    void *(*make)(void *, void *, u32, void *, const int *) = eglGetProcAddress("eglCreateImageKHR"); int (*gone)(void *, void *) = eglGetProcAddress("eglDestroyImageKHR"); OK(make && gone);
    static const int want[] = { 0x3098, 2, 0x3038 };
    void *d = eglGetCurrentDisplay(), *s = eglGetCurrentSurface(0x3059), *one = eglGetCurrentContext(), *with = eglCreateContext(d, 0, one, want), *alone = eglCreateContext(d, 0, 0, want); OK(d && s && one && with && alone);
    u32 t[2] = { 0 }; int b = 0; void *i;
#define MADE(c, n) ((i = make(d, c, 0x30b1, (void *)(u64)(n), 0)) && gone(d, i))
#define NONE(c, n) (!make(d, c, 0x30b1, (void *)(u64)(n), 0) && eglGetError() == 0x300c)
    // a name alone is no texture yet
    glGenTextures(2, t); glBindTexture(0x0de1, t[0]); glTexImage2D(0x0de1, 0, 0x1908, 2, 2, 0, 0x1908, 0x1401, 0);
    OK(MADE(one, t[0])); OK(NONE(one, t[1])); OK(NONE(one, 12345)); OK(NONE(one, 0));
    // the context that is asked counts, not the current one, and that one goes on as before
    OK(MADE(with, t[0])); OK(NONE(alone, t[0])); glGetIntegerv(0x8069, &b); OK(b == t[0]);
    OK(eglMakeCurrent(d, s, s, alone)); OK(MADE(one, t[0])); OK(NONE(alone, t[0])); glGetIntegerv(0x8069, &b); OK(b == 0);
    OK(eglMakeCurrent(d, s, s, one)); glDeleteTextures(2, t); OK(NONE(one, t[0])); OK(NONE(with, t[0]));
    OK(eglDestroyContext(d, with) && eglDestroyContext(d, alone)); OK(glGetError() == 0); return 0;
}

/** A decoder of an app's own: `n` pictures of w x h into a window, each brighter by 20 than the one before, in the format YV12, NV21 or P010; U is 90, V is 200, and the first line darker. 0, or the line that is wrong. */
int Java_id_tinydroid_suite_Surfaces_video(void **env, void *cls, void *surface, int w, int h, int n, int format) {
    void *a = dlopen("libandroid.so", 2), *l = dlopen("libnativewindow.so", 2);
    typedef struct { int w, h, stride, format; void *bits; u32 r[6]; } buf;
    F(void *, a, ANativeWindow_fromSurface, void *, void *);
    F(int, a, ANativeWindow_setBuffersGeometry, void *, int, int, int);
    F(int, a, ANativeWindow_getFormat, void *);
    F(int, l, ANativeWindow_setBuffersDataSpace, void *, int);
    F(int, a, ANativeWindow_lock, void *, buf *, void *);
    F(int, a, ANativeWindow_unlockAndPost, void *);
    F(void, a, ANativeWindow_release, void *);
    void *z = ANativeWindow_fromSurface(env, surface); OK(z); OK(ANativeWindow_setBuffersGeometry(z, w, h, format) == 0 && ANativeWindow_getFormat(z) == format);
    if (format == 0x2b || format == 2) { // red 255, green 128, blue 64: as ten bits each, or without a word about the alpha
        buf b = { 0 }; OK(ANativeWindow_lock(z, &b, 0) == 0 && b.format == format); for (int i = 0; i < b.stride * h; i++) ((u32 *)b.bits)[i] = format == 2 ? 255 | 128 << 8 | 64 << 16 : 1023 | 514 << 10 | 257 << 20 | 3u << 30;
        OK(ANativeWindow_unlockAndPost(z) == 0); ANativeWindow_release(z); return 0;
    }
    OK(ANativeWindow_setBuffersGeometry(z, w, h, 0x7777) != 0 && ANativeWindow_getFormat(z) == format);
    // all 256 steps, BT.601
    OK(ANativeWindow_setBuffersDataSpace(z, 1 << 27 | 3 << 22 | 2 << 16) == 0);
    for (int k = 0; k < n; k++) {
        buf b = { 0 }; OK(ANativeWindow_lock(z, &b, 0) == 0); OK(b.w == w && b.h == h && b.format == format && b.stride >= w && b.stride % 16 == 0);
        u8 *p = b.bits; int c = (b.stride / 2 + 15) & ~15, hh = (h + 1) / 2;
        if (format == 0x36) { // ten bits in the upper part of sixteen, U first
            unsigned short *q = b.bits; for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) q[y * b.stride + x] = 60 + 20 * k - (y == 0) * 40 << 8 | 0x40;
            q += b.stride * h; for (int y = 0; y < hh; y++) for (int x = 0; x < (w + 1) / 2; x++) { q[y * b.stride + 2 * x] = 90 << 8 | 0x80; q[y * b.stride + 2 * x + 1] = 200 << 8; }
            OK(ANativeWindow_unlockAndPost(z) == 0); continue;
        }
        for (int y = 0; y < h; y++) for (int x = 0; x < w; x++) p[y * b.stride + x] = 60 + 20 * k - (y == 0) * 40;
        p += b.stride * h;
        if (format == 0x11) { for (int y = 0; y < hh; y++) for (int x = 0; x < (w + 1) / 2; x++) { p[y * b.stride + 2 * x] = 200; p[y * b.stride + 2 * x + 1] = 90; } }
        else for (int y = 0; y < hh; y++) for (int x = 0; x < (w + 1) / 2; x++) { p[y * c + x] = 200; p[(hh + y) * c + x] = 90; }
        OK(ANativeWindow_unlockAndPost(z) == 0);
    }
    ANativeWindow_release(z); return 0;
}
/** Pictures of w x h in a window of another size: it says its own size all the same, `lock` has theirs, and 0 x 0 gives them the size of the window again. 0, or the line that is wrong. */
int Java_id_tinydroid_suite_Surfaces_smaller(void **env, void *cls, void *surface, int w, int h) {
    void *a = dlopen("libandroid.so", 2);
    typedef struct { int w, h, stride, format; void *bits; u32 r[6]; } buf; buf b = { 0 };
    F(void *, a, ANativeWindow_fromSurface, void *, void *);
    F(int, a, ANativeWindow_setBuffersGeometry, void *, int, int, int);
    F(int, a, ANativeWindow_getWidth, void *);
    F(int, a, ANativeWindow_getHeight, void *);
    F(int, a, ANativeWindow_lock, void *, buf *, void *);
    F(int, a, ANativeWindow_unlockAndPost, void *);
    F(void, a, ANativeWindow_release, void *);
    void *z = ANativeWindow_fromSurface(env, surface); OK(z); int ww = ANativeWindow_getWidth(z), hh = ANativeWindow_getHeight(z); OK(ww > w && hh > h);
    OK(ANativeWindow_setBuffersGeometry(z, w, h, 1) == 0); OK(ANativeWindow_getWidth(z) == ww && ANativeWindow_getHeight(z) == hh);
    OK(ANativeWindow_lock(z, &b, 0) == 0); OK(b.w == w && b.h == h && b.stride >= w); for (int i = 0; i < b.stride * h; i++) ((u32 *)b.bits)[i] = 0xff4080ff;
    OK(ANativeWindow_unlockAndPost(z) == 0); OK(ANativeWindow_getWidth(z) == ww && ANativeWindow_getHeight(z) == hh);
    OK(ANativeWindow_setBuffersGeometry(z, 0, 0, 0) == 0 && ANativeWindow_lock(z, &b, 0) == 0); OK(b.w == ww && b.h == hh); OK(ANativeWindow_unlockAndPost(z) == 0);
    ANativeWindow_release(z); return 0;
}
/** What a bitmap answers that is asked for its buffer: only those of Config.HARDWARE have one. */
int Java_id_tinydroid_suite_Surfaces_box(void **env, void *cls, void *bitmap) {
    void *a = dlopen("libandroid.so", 2), *j = dlopen("libjnigraphics.so", 2), *h = 0;
    F(void, a, AHardwareBuffer_release, void *); F(int, j, AndroidBitmap_getHardwareBuffer, void *, void *, void **);
    int r = AndroidBitmap_getHardwareBuffer(env, bitmap, &h); if (r == 0) { OK(h); AHardwareBuffer_release(h); } return r;
}
/** Walks along a path as androidx.graphics.path does in Android 11: in the memory of Skia. 0, or the line that is wrong. */
int Java_id_tinydroid_suite_Surfaces_points(void **env, void *cls, void *path) {
    void *k = ((void *(*)(void *, void *))JNI(31))(env, path), *f = ((void *(*)(void *, void *, const char *, const char *))JNI(94))(env, k, "mNativePath", "J"); OK(f);
    char *ref = *((char **(*)(void *, void *, void *))JNI(101))(env, path, f); OK(ref);
    float *p = *(float **)(ref + 0x18); u8 *v = *(u8 **)(ref + 0x28); static const u8 want[] = { 0, 1, 2, 4, 5 };
    OK(*(int *)(ref + 0x24) == 7); OK(*(int *)(ref + 0x34) == 5); OK(memcmp(v, want, 5) == 0);
    for (int i = 0; i < 14; i++) OK(p[i] == i + 1);
    return 0;
}
/** Reading Executable.artMethod over JNI returns a readable method record matching FromReflectedMethod; invalid writes are ignored safely. 0, or the line that is wrong. */
int Java_id_tinydroid_suite_Surfaces_artMethod(void **env, void *cls, void *method, void *field) {
    void *k = ((void *(*)(void *, const char *))JNI(6))(env, "java/lang/reflect/Executable"); OK(k);
    void *f = ((void *(*)(void *, void *, const char *, const char *))JNI(94))(env, k, "artMethod", "J"); OK(f);
    void *f2 = ((void *(*)(void *, void *))JNI(8))(env, field); OK(f2 == f);
    long (*getJ)(void *, void *, void *) = JNI(101);
    void (*setJ)(void *, void *, void *, long) = JNI(110);
    unsigned long m = (unsigned long)getJ(env, method, f); OK(m >= 4096);
    void *mid = ((void *(*)(void *, void *))JNI(7))(env, method); OK((unsigned long)mid == m);
    volatile unsigned long sum = 0;
    for (int i = 0; i < 50; i++) sum += ((unsigned long *)m)[i];
    (void)sum;
    // Ignored invalid writes must not crash or corrupt the method handle.
    setJ(env, method, f, 0);
    setJ(env, method, f, 0x10000L);
    setJ(env, method, f, (long)0xfffffffffffffff0ULL);
    OK((unsigned long)getJ(env, method, f) == m);
    // Valid round-trip keeps the same id.
    setJ(env, method, f, (long)m);
    OK((unsigned long)getJ(env, method, f) == m);
    // Null receiver still throws NullPointerException.
    setJ(env, 0, f, 0);
    OK(((int (*)(void *))JNI(228))(env));
    ((void (*)(void *))JNI(17))(env);
    return 0;
}
typedef struct { u64 dev, ino; u32 mode, links, uid, gid; u64 rdev, a; long size, b, blocks, times[7]; } file;
int fstat(int, file *), stat(const char *, file *), fcntl(int, int, ...), ioctl(int, int, ...), open(const char *, int, ...), memfd_create(const char *, u32), ftruncate(int, long), snprintf(char *, u64, const char *, ...);
long read(int, void *, u64), write(int, const void *, u64), pread(int, void *, u64, long), pwrite(int, const void *, u64, long), lseek(int, long, int), readlink(const char *, char *, u64);
#define NO(x, e) do { *__errno() = 0; if ((long)(x) != -1 || *__errno() != (e)) return __LINE__; } while (0)
/** Which kind of shared memory is this, and what may be done with it? Libraries find out this way, and some end if the answer fits no kind that they know. 0, or the line that is wrong. */
int Java_id_tinydroid_suite_Surfaces_kinds(void **env, void *cls) {
    void *a = dlopen("libandroid.so", 2);
    F(int, a, ASharedMemory_create, const char *, u64); F(u64, a, ASharedMemory_getSize, int); F(int, a, ASharedMemory_setProt, int, int);
    file s, d; char at[64], name[300], boot[40]; u8 *p, *q, b[8]; long n; int fd, o, r;
    // that of the library is a device. As a file it has no size, but it can be asked for it, for its name and for what may be done with it
    fd = ASharedMemory_create("attempt", 9000); OK(fd > 2); NO(fcntl(fd, 1034), 22);
    OK(stat("/dev/ashmem", &d) == 0 && (d.mode & 0170000) == 0020000 && d.dev && d.rdev);
    OK(fstat(fd, &s) == 0 && (s.mode & 0170000) == 0020000 && s.dev == d.dev && s.rdev == d.rdev && s.size == 0);
    OK(ioctl(fd, 0x7704, 0) == 9000 && ioctl(fd, 0x7706, 0) == 7); OK(ioctl(fd, (int)0x81007702, name) == 0 && !memcmp(name, "attempt", 8));
    p = mmap(0, 9000, 3, 1, fd, 0); OK((long)p > 0 && p[8999] == 0); p[0] = 9; NO(mmap(0, 20000, 1, 1, fd, 0), 22);
    // rights only become fewer
    OK(ioctl(fd, 0x40087705, 3) == 0 && ASharedMemory_setProt(fd, 1) == 0 && ioctl(fd, 0x7706, 0) == 1);
    NO(ioctl(fd, 0x40087705, 3), 22); OK(ASharedMemory_setProt(fd, 3) == -1 && ioctl(fd, 0x7706, 0) == 1);
    NO(mmap(0, 9000, 3, 1, fd, 0), 1); NO(mmap(0, 9000, 2, 1, fd, 0), 1); q = mmap(0, 9000, 1, 1, fd, 0); OK((long)q > 0 && q[0] == 9); p[1] = 8; OK(q[1] == 8);
    // it can be read like a file, but it is written by way of a map only, and once there is one its size stays
    NO(write(fd, b, 1), 22); NO(ftruncate(fd, 1), 22); NO(ioctl(fd, 0x40087703, 5000l), 22); NO(ioctl(fd, 0x41007701, "other"), 22);
    OK(pread(fd, b, 8, 0) == 8 && b[0] == 9 && b[1] == 8); OK(lseek(fd, 0, 2) == 9000); munmap(p, 9000); munmap(q, 9000);
    // the device has the number of this start of the system in its name, and whoever opens it gets new memory. The one without is for old apps.
    snprintf(at, 64, "/proc/self/fd/%d", fd); n = readlink(at, name, 299); OK(n == 11 + 36 && !memcmp(name, "/dev/ashmem", 11)); name[n] = 0;
    o = open("/proc/sys/kernel/random/boot_id", 0); OK(read(o, boot, 36) == 36 && !memcmp(name + 11, boot, 36)); close(o);
    o = open(name, 2); OK(o > 2 && ioctl(o, 0x7704, 0) == 0); NO(mmap(0, 4096, 3, 1, o, 0), 22); OK(ioctl(o, 0x40087703, 5000l) == 0 && ASharedMemory_getSize(o) == 5000); close(o);
    NO(open("/dev/ashmem", 2), 13); NO(ioctl(fd, 0x5401, name), 25); close(fd);

    // that of the kernel is a file without a name. It has seals, but only whoever wanted them from the start can set any
    o = memfd_create("another", 1); OK(o > 2 && fcntl(o, 1034) == 1); NO(fcntl(o, 1033, 2), 1); OK(ASharedMemory_getSize(o) == 0); close(o); NO(memfd_create("another", 64), 22);
    o = memfd_create("another", 3); OK(o > 2 && fcntl(o, 1034) == 0 && ftruncate(o, 5000) == 0 && pwrite(o, "ab", 2, 0) == 2);
    OK(fstat(o, &s) == 0 && (s.mode & 0170000) == 0100000 && s.size == 5000 && s.links == 0);
    OK(fcntl(o, 1033, 2 | 4) == 0 && fcntl(o, 1034) == 6 && ftruncate(o, 5000) == 0); NO(ftruncate(o, 4000), 1); NO(ftruncate(o, 6000), 1); NO(pwrite(o, "abc", 3, 4998), 1);
    // once more by its number, only to read: with a place of its own
    snprintf(at, 64, "/proc/self/fd/%d", o); n = readlink(at, name, 299); OK(n == 24 && !memcmp(name, "/memfd:another (deleted)", 24));
    r = open(at, 0); OK(r > 2 && read(r, b, 2) == 2 && b[0] == 'a' && b[1] == 'b' && read(o, b + 2, 2) == 2 && b[2] == 'a'); NO(mmap(0, 5000, 3, 1, r, 0), 13); NO(write(r, b, 1), 9);
    q = mmap(0, 5000, 1, 1, r, 0); OK((long)q > 0 && q[1] == 'b'); OK(pwrite(o, "c", 1, 1) == 1 && q[1] == 'c');
    // from now on nobody writes, but for himself
    OK(fcntl(o, 1033, 8) == 0); NO(pwrite(o, "x", 1, 0), 1); NO(mmap(0, 5000, 3, 1, o, 0), 1); p = mmap(0, 5000, 3, 2, o, 0); OK((long)p > 0); p[0] = 'x'; OK(q[0] == 'a');
    OK(fcntl(o, 1033, 1) == 0 && fcntl(o, 1034) == 15); NO(fcntl(o, 1033, 16), 1); close(o); OK(fcntl(r, 1034) == 15 && q[1] == 'c'); munmap(p, 5000); munmap(q, 5000); close(r);
    // a file has none, and what no kernel knows is refused
    o = open("/system/lib64/libandroid.so", 0); OK(o > 2); NO(fcntl(o, 1034), 22); NO(fcntl(o, 9999), 22); close(o);
    return 0;
}
