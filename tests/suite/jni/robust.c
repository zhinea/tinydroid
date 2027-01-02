// Mistakes that apps make in native code: they may end what the app was doing, never the device. Most answer 0, or the line that is wrong.
typedef unsigned u32;
typedef unsigned long u64;
typedef struct { int p[10]; } mutex;
struct part { void *p; u64 n; };
struct event { u32 ev; u64 data; };
struct look { int fd; short ask, got; };
typedef u32 (**tab)();
int pthread_create(long *, void *, void *(*)(void *), void *), pthread_join(long, void **), usleep(u32), munmap(void *, u64), mprotect(void *, u64, int), dup3(int, int, int), pipe2(int *, int), close(int), *__errno(void);
int eventfd(unsigned, int), epoll_wait(int, struct event *, int, int), epoll_create1(int), epoll_ctl(int, int, int, struct event *), poll(struct look *, u64, int), posix_memalign(void **, u64, u64);
long syscall(long, ...); int socket(int, int, int), bind(int, const void *, unsigned), listen(int, int), accept(int, void *, void *), connect(int, const void *, unsigned);
void *dlopen(const char *, int), *dlsym(void *, const char *), *mmap(void *, u64, int, int, int, long), *malloc(u64), *realloc(void *, u64), *reallocarray(void *, u64, u64), *memalign(u64, u64), *calloc(u64, u64), *memset(void *, int, u64);
void free(void *), *pthread_getspecific(int);
int pthread_key_create(int *, void *), pthread_setspecific(int, const void *);
u64 malloc_usable_size(void *);
long write(int, const void *, u64), read(int, void *, u64), readv(int, const struct part *, int);
#define OK(x) do { if (!(x)) return __LINE__; } while (0)
#define F(ret, lib, name, ...) ret (*name)(__VA_ARGS__) = dlsym(lib, #name); if (!name) return 1000 + __LINE__
#define JNI(ret, n, ...) ((ret (*)(void *, ##__VA_ARGS__))((void **)*env)[n])

// ---- a player is taken away while its callback is at work, as mixers do it: right after that their memory is gone ----
static volatile int inside, calls;
static short some[4410];
static void work(void) { inside = 1; calls++; usleep(60000); inside = 0; }
static void filled(void *q, void *me) { work(); }
static int data(void *s, void *me, void *to, int n) { work(); return 0; }
static int begun(void) { for (int k = 0; k < 2000 && !inside; k++) usleep(1000); return inside; }
int Java_id_tinydroid_suite_Robust_sound(void **env, void *cls) {
    void *lib = dlopen("libOpenSLES.so", 2); OK(lib);
    u32 (*create)() = dlsym(lib, "slCreateEngine"); tab *o = 0, *e = 0, *mix = 0, *p = 0, *play = 0, *q = 0;
    OK(create(&o, 0, 0, 0, 0, 0) == 0 && (*o)[0](o, 0) == 0 && (*o)[3](o, *(void **)dlsym(lib, "SL_IID_ENGINE"), &e) == 0);
    OK((*e)[7](e, &mix, 0, 0, 0) == 0 && (*mix)[0](mix, 0) == 0);
    struct { u32 kind, n; } from = { 0x800007bd, 2 }; u32 pcm[7] = { 2, 1, 44100000, 16, 16, 4, 2 }; void *src[2] = { &from, pcm };
    struct { u32 kind; void *mix; } out = { 4, mix }; void *sink[2] = { &out, 0 }, *ids[1] = { *(void **)dlsym(lib, "SL_IID_BUFFERQUEUE") }; u32 need[1] = { 1 };
    OK((*e)[2](e, &p, src, sink, 1, ids, need) == 0 && (*p)[0](p, 0) == 0);
    OK((*p)[3](p, *(void **)dlsym(lib, "SL_IID_PLAY"), &play) == 0 && (*p)[3](p, ids[0], &q) == 0);
    inside = calls = 0; OK((*q)[3](q, filled, 0) == 0);
    for (int k = 0; k < 2; k++) OK((*q)[0](q, some, 882) == 0);
    OK((*play)[0](play, 3) == 0); OK(begun());
    (*p)[6](p); OK(!inside); int n = calls; usleep(80000); OK(calls == n);
    (*mix)[6](mix); (*o)[6](o);
    void *a = dlopen("libaaudio.so", 2); OK(a);
    F(int, a, AAudio_createStreamBuilder, void **); F(void, a, AAudioStreamBuilder_setDataCallback, void *, void *, void *); F(int, a, AAudioStreamBuilder_openStream, void *, void **); F(int, a, AAudioStreamBuilder_delete, void *);
    F(int, a, AAudioStream_requestStart, void *); F(int, a, AAudioStream_close, void *);
    void *b = 0, *s = 0; OK(AAudio_createStreamBuilder(&b) == 0); AAudioStreamBuilder_setDataCallback(b, data, 0); OK(AAudioStreamBuilder_openStream(b, &s) == 0); AAudioStreamBuilder_delete(b);
    inside = calls = 0; OK(AAudioStream_requestStart(s) == 0); OK(begun());
    OK(AAudioStream_close(s) == 0); OK(!inside); n = calls; usleep(80000); OK(calls == n);
    return 0;
}

// ---- a bitmap that is recycled while native code draws into it ----
int Java_id_tinydroid_suite_Robust_lock(void **env, void *cls, void *b, void *back) {
    int (*lock)(void *, void *, void **) = dlsym(dlopen("libjnigraphics.so", 2), "AndroidBitmap_lockPixels"); void *p = 0; int r = lock(env, b, &p);
    if (r == 0) JNI(void, 214, void *, int, int, void *)(env, back, 0, 1, &p);
    return r;
}
void Java_id_tinydroid_suite_Robust_content(void **env, void *cls, void *p, int n) { memset(p, 0x5a, n); }
int Java_id_tinydroid_suite_Robust_release(void **env, void *cls, void *b) { int (*un)(void *, void *) = dlsym(dlopen("libjnigraphics.so", 2), "AndroidBitmap_unlockPixels"); return un(env, b); }

// ---- references that are given back twice, or were never any ----
int Java_id_tinydroid_suite_Robust_twice(void **env, void *cls, void *a, void *b) {
#define NEW(o) JNI(void *, 21, void *)(env, o)
#define DEL(r) JNI(void, 22, void *)(env, r)
#define SAME(x, y) JNI(int, 24, void *, void *)(env, x, y)
    void *g = NEW(a); OK(g && SAME(g, a)); DEL(g); DEL(g);
    void *x = NEW(a), *y = NEW(b), *z = NEW(a); OK(SAME(x, a)); OK(SAME(y, b)); OK(SAME(z, a)); OK(!SAME(x, y)); OK(!SAME(y, z));
    // the old one does not mean who has its place now
    DEL(g); OK(SAME(x, a)); OK(SAME(y, b)); OK(SAME(z, a)); OK(SAME(g, 0));
    DEL((void *)(0x7ffffful << 3 | 2)); DEL((void *)~0ul); DEL(0); DEL(x); DEL(y); DEL(z);
    void *w = JNI(void *, 226, void *)(env, a); OK(w && SAME(w, a)); for (int k = 0; k < 2; k++) JNI(void, 227, void *)(env, w); OK(SAME(w, 0));
    return 0;
}

// ---- absurd sizes ----
int Java_id_tinydroid_suite_Robust_large(void **env, void *cls) {
    volatile long minus = -1; void *p = 0;
    // (the compiler must not believe that it knows the answers)
    void *(*volatile malloc)(u64) = dlsym(0, "malloc"), *(*volatile calloc)(u64, u64) = dlsym(0, "calloc"), *(*volatile realloc)(void *, u64) = dlsym(0, "realloc"), *(*volatile reallocarray)(void *, u64, u64) = dlsym(0, "reallocarray"), *(*volatile memalign)(u64, u64) = dlsym(0, "memalign");
    OK(!malloc(minus)); OK(!malloc(minus - 40)); OK(!calloc(minus, 2)); OK(!memalign(64, minus - 5)); OK(posix_memalign(&p, 64, minus) == 12); OK(!reallocarray(0, 1ul << 40, 1ul << 40));
    char *q = malloc(100); q[99] = 7; OK(!realloc(q, minus)); OK(q[99] == 7); free(q);
    void *l = JNI(void *, 180, int)(env, 1 << 30); OK(!l); OK(JNI(int, 228)(env)); JNI(void, 17)(env);
    l = JNI(void *, 180, int)(env, 0x3fffffff); OK(!l); OK(JNI(int, 228)(env)); JNI(void, 17)(env);
    l = JNI(void *, 180, int)(env, 4); OK(l && !JNI(int, 228)(env));
    return 0;
}

// ---- descriptors ----
int Java_id_tinydroid_suite_Robust_pipe(void **env, void *cls) {
    static char big[1 << 20]; int p[2]; OK(pipe2(p, 0x800) == 0); long all = 0, n; big[5] = 'x';
    for (int k = 0; k < 8 && (n = write(p[1], big, sizeof big)) > 0; k++) all += n;
    OK(n == -1 && *__errno() == 11); OK(all >= 65536 && all <= 4 << 20);
    struct look l = { p[1], 4, 0 }; OK(poll(&l, 1, 0) == 0);
    long got = 0; while ((n = read(p[0], big, sizeof big)) > 0) got += n; OK(got == all);
    OK(poll(&l, 1, 0) == 1 && l.got == 4);
    // into memory that may only be read: an error, and the pipe still works
    char *shut = mmap(0, 4096, 1, 0x22, -1, 0), c[4]; OK(write(p[1], "abc", 3) == 3); struct part v[2] = { { shut, 2 }, { c, 2 } };
    OK(read(p[0], shut, 3) == -1 && *__errno() == 14); OK(readv(p[0], v, 2) == -1 && *__errno() == 14); OK(read(p[0], c, 3) == 3 && c[2] == 'c'); munmap(shut, 4096);
    OK(dup3(p[0], -1, 0) == -1 && *__errno() == 9); close(p[0]); OK(poll(&l, 1, 0) == 1 && l.got & 8); close(p[1]);
    // each watches the other
    // a block of calloc is zero to its end, also behind what was asked for
    for (int k = 0; k < 64; k++) { char *b = malloc(32); memset(b, 0x5a, 32); free(b); b = calloc(1, 19); int bad = 0; if (malloc_usable_size(b) >= 32) for (int i = 0; i < 32; i++) bad |= b[i]; OK(!bad); free(b); }
    // whoever is told once of each change is told of each write to an eventfd, also when nobody has read the one before
    { int q = eventfd(0, 0x800), l = epoll_create1(0); struct event e = { 1u << 31 | 1, 5 }, g; u64 one = 1; OK(epoll_ctl(l, 1, q, &e) == 0); OK(epoll_wait(l, &g, 1, 0) == 0);
      for (int k = 0; k < 3; k++) { OK(write(q, &one, 8) == 8); OK(epoll_wait(l, &g, 1, 1000) == 1 && g.data == 5); OK(epoll_wait(l, &g, 1, 0) == 0); } OK(read(q, &one, 8) == 8 && one == 3); close(q); close(l); }
    // one that is a semaphore gives one at a time
    { int q = eventfd(2, 0x801); u64 one = 0; for (int k = 0; k < 2; k++) OK(read(q, &one, 8) == 8 && one == 1); OK(read(q, &one, 8) == -1 && *__errno() == 11); close(q); }
    // whether the kernel has something is found out with flags that none has: an error, and nothing is open afterwards. The answer is the call that takes them
    { long odd[][5] = { { 19, 0, -1 }, { 20, -1 }, { 24, 0, 60, -1 }, { 26, -1 }, { 59, (long)p, -1 }, { 85, 1, -1 }, { 198, 1, 0x40001 }, { 199, 1, 0x40001, 0, (long)p }, { 242, 0, 0, 0, -1 }, { 278, (long)big, 8, -1 }, { 279, (long)"", -1 } };
      for (int k = 0; k < sizeof odd / sizeof *odd; k++) { long *o = odd[k]; if (syscall(o[0], o[1], o[2], o[3], o[4]) != -1 || *__errno() != 22) return 2000 + o[0]; } }
    // somebody who only hears of changes takes all who are at the door; whoever comes after that is one
    { struct { unsigned short f; char n[14]; } at = { 1, "\0port-edge" }; int d = socket(1, 0x801, 0), l = epoll_create1(0), c[2], got; struct event e = { 1u << 31 | 1, 6 }, g;
      OK(bind(d, &at, 13) == 0); OK(listen(d, 8) == 0); OK(epoll_ctl(l, 1, d, &e) == 0);
      for (int k = 0; k < 2; k++) { c[k] = socket(1, 1, 0); OK(connect(c[k], &at, 13) == 0); if (k == 0) { OK(epoll_wait(l, &g, 1, 1000) == 1 && g.data == 6); } else OK(epoll_wait(l, &g, 1, 1000) == 1); OK((got = accept(d, 0, 0)) >= 0); close(got); OK(accept(d, 0, 0) == -1); }
      close(c[0]); close(c[1]); close(d); close(l); }
    int a = epoll_create1(0), b = epoll_create1(0); struct event e = { 1, 0 }; OK(epoll_ctl(a, 1, b, &e) == 0); OK(epoll_ctl(b, 1, a, &e) == -1 && *__errno() == 40); close(a); close(b);
    return 0;
}

// ---- 16 MiB of nothing, of which parts are opened later ----
int Java_id_tinydroid_suite_Robust_spare(void **env, void *cls) {
    u64 n = 16 << 20, at = 8 << 20; char *p[4];
    for (int k = 0; k < 4; k++) { p[k] = mmap(0, n, 0, 0x22, -1, 0); OK(p[k] != (void *)-1); for (int i = 0; i < k; i++) OK(p[k] >= p[i] + n || p[i] >= p[k] + n); }
    for (int k = 0; k < 4; k++) { OK(mprotect(p[k] + at, 65536, 3) == 0); OK(p[k][at] == 0); memset(p[k] + at, k + 1, 65536); }
    for (int k = 0; k < 4; k++) OK(p[k][at + 65535] == k + 1);
    for (int k = 0; k < 4; k++) munmap(p[k], n);
    return 0;
}

// ---- eight gigabytes of nothing, cut to four that begin at a multiple of four, with a heap in them: pointers of 32 bits, as Dart and V8 have them ----
static u32 word(u64 i) { return i % 7 ? (u32)(i / 256) : (u32)i * 2654435761u; }
static int right(u32 *p, u64 from, u64 to) { for (u64 i = from; i < to; i++) if (p[i] != word(i)) return 0; return 1; }
// ---- whoever asks a call to write where nobody may write hears that. Chrome looks in this way whether its pages are protected, and ends if they are not; the pages beside them can be written to ----
int Java_id_tinydroid_suite_Robust_probe(void **env, void *cls) {
    char *p = mmap(0, 65536, 3, 0x22, -1, 0); OK(p != (void *)-1);
    for (int k = 0; k < 16; k++) p[k * 4096] = k + 1;
    for (int k = 1; k < 16; k += 3) {
        char *q = p + k * 4096; OK(mprotect(q, 4096, 1) == 0); OK(*q == k + 1);
        // getrlimit, prlimit64, getrandom
        OK(syscall(163, 6, q) == -1 && *__errno() == 14); OK(syscall(261, 0, 6, 0, q) == -1 && *__errno() == 14);
        OK(syscall(278, q - 8, 16, 0) == -1 && *__errno() == 14); OK(*q == k + 1);
        OK(syscall(163, 6, q - 16) == 0); OK(syscall(163, 6, q + 4096) == 0);
        OK(mprotect(q, 4096, 3) == 0); OK(syscall(163, 6, q) == 0);
        // and from a page that nobody may read nothing is written
        int f[2]; OK(pipe2(f, 0) == 0); OK(mprotect(q, 4096, 0) == 0); OK(write(f[1], q, 8) == -1 && *__errno() == 14); OK(write(f[1], q - 8, 8) == 8); OK(read(f[0], q, 8) == -1 && *__errno() == 14); OK(read(f[0], q + 4096, 8) == 8); close(f[0]); close(f[1]);
    }
    return munmap(p, 65536);
}
int Java_id_tinydroid_suite_Robust_cage(void **env, void *cls) {
    u64 g = 4ul << 30, n = 12 << 20, w = n / 4; char *all = mmap(0, 2 * g, 0, 0x4022, -1, 0); OK(all != (void *)-1);
    char *lo = (char *)(((u64)all + g - 1) & ~(g - 1)); if (lo > all) OK(munmap(all, lo - all) == 0); OK(munmap(lo + g, all + g - lo) == 0);
    u32 *p = mmap(lo, n, 3, 0x32, -1, 0); OK(p == (void *)lo); for (u64 i = 0; i < w; i++) p[i] = word(i);
    // long enough to be forgotten: it is packed, and comes back as it was
    usleep(2500000); OK(right(p, 0, w));
    // for reading only, open again, partly given back, partly mapped once more
    usleep(1500000); OK(mprotect(p, n / 2, 1) == 0); OK(right(p, 0, w)); OK(mprotect(p, n / 2, 3) == 0); p[5]++; OK(p[5] == word(5) + 1); p[5]--;
    int (*advise)(void *, u64, int) = dlsym(dlopen("libc.so", 2), "madvise"); OK(advise); OK(advise(lo + (4 << 20), 1 << 20, 4) == 0); for (u64 i = 1 << 20; i < 5 << 18; i++) OK(p[i] == 0);
    OK(advise(lo + (5 << 20), 1 << 20, 8) == 0); p[(5 << 18) + 9] = 9; OK(p[(5 << 18) + 9] == 9);
    OK(mmap(lo + (8 << 20), 1 << 20, 3, 0x32, -1, 0) == lo + (8 << 20)); for (u64 i = 2 << 20; i < 9 << 18; i++) OK(p[i] == 0);
    OK(right(p, 0, 1 << 20)); OK(right(p, 6 << 18, 2 << 20)); OK(right(p, 9 << 18, w));
    // somewhere behind a hole, and all of it goes
    char *q = lo + (64 << 20); OK(mprotect(q, 65536, 3) == 0); OK(q[65535] == 0); memset(q, 3, 65536); OK(q[1] == 3);
    OK(munmap(lo, n) == 0); OK(mmap(lo, 65536, 3, 0x32, -1, 0) == lo); OK(p[0] == 0 && p[16383] == 0); OK(q[65535] == 3); OK(munmap(lo, g) == 0);
    return 0;
}

// ---- threads that end without a word, exceptions in a circle, code that has lost its way ----
static void **jvm; static void *me, *note;
static void *guest(void *x) { void **env = 0; if (((int (**)(void *, void ***, void *))*jvm)[4](jvm, &env, 0) == 0) JNI(void, 141, void *, void *, ...)(env, me, note); return 0; }
int Java_id_tinydroid_suite_Robust_visit(void **env, void *cls) {
    OK(JNI(int, 219, void ***)(env, &jvm) == 0); me = NEW(cls); note = JNI(void *, 113, void *, const char *, const char *)(env, cls, "record", "()V"); OK(note);
    long t; OK(pthread_create(&t, 0, guest, 0) == 0); pthread_join(t, 0); DEL(me); return 0;
}
// one that says goodbye to Java and comes again is a new one there each time, and between that it is none
#define VM(n, ...) ((int (**)(void *, ...))*jvm)[n](jvm, ##__VA_ARGS__)
static void *over;
static int comes(void) {
    void **env = (void **)1; OK(VM(6, &env, 0x10006) == -2 && !env); OK(VM(5) == -1);
    for (int k = 0; k < 50; k++) {
        OK(VM(4, &env, (void *)0) == 0 && env); if (k) OK(JNI(int, 129, void *, void *, ...)(env, me, over) == 0);
        JNI(void, 141, void *, void *, ...)(env, me, note); OK(VM(5) == 0); OK(VM(6, &env, 0x10006) == -2 && !env);
    }
    return VM(5) == -1 ? 0 : __LINE__;
}
static void *caller(void *x) { return (void *)(long)comes(); }
int Java_id_tinydroid_suite_Robust_leave(void **env, void *cls) {
    OK(JNI(int, 219, void ***)(env, &jvm) == 0); me = NEW(cls); note = JNI(void *, 113, void *, const char *, const char *)(env, cls, "record", "()V"); OK(note);
    over = JNI(void *, 113, void *, const char *, const char *)(env, cls, "over", "()I"); OK(over);
    long t; void *r; OK(pthread_create(&t, 0, caller, 0) == 0); pthread_join(t, &r); if (r) return (int)(long)r;
    // this one cannot go: Java waits for its answer
    void **e = 0; OK(VM(5) != 0); OK(VM(6, &e, 0x10006) == 0 && e == env); DEL(me); return 0;
}
void Java_id_tinydroid_suite_Robust_cycle(void **env, void *cls, void *e) { JNI(int, 13, void *)(env, e); JNI(void, 16)(env); JNI(void, 17)(env); }
void Java_id_tinydroid_suite_Robust_crash(void **env, void *cls) {
    // the frame pointer leads into memory that nobody may read
    char *m = mmap(0, 2 << 20, 3, 0x22, -1, 0); mprotect(m + (1 << 20), 1 << 20, 0);
    __asm__ volatile("mov sp, %0\n mov x29, %1\n mov x9, #0\n str xzr, [x9]" : : "r"(m + (1 << 20) - 4096), "r"(m + (1 << 20) + 4096));
}
/** With 0 it falls while the thread's own data has a pointer to its stack, as fbjni does with the JNIEnv. Then: 1 if that is gone, and 2 if one to elsewhere is still there. */
int Java_id_tinydroid_suite_Robust_keep(void **env, void *cls, int how) {
    static int stack, other, there; long here = 5;
    if (!there) { OK(pthread_key_create(&stack, 0) == 0 && pthread_key_create(&other, 0) == 0); there = 1; }
    if (how) return (pthread_getspecific(stack) == 0) | (pthread_getspecific(other) == &there) << 1;
    pthread_setspecific(stack, &here); pthread_setspecific(other, &there);
    __asm__ volatile("mov x9, #0\n str xzr, [x9]" : : : "x9", "memory");
    return 0;
}

// ---- a library puts a table of functions of its own into the JNIEnv of its thread, as some games do: the others go on with the plain one ----
static int odd(void **env) { return 77; }
static void **envs[2]; static int heard[2];
static void *other(void *x) {
    void **env = 0; int k = (int)(long)x;
    if (((int (**)(void *, void ***, void *))*jvm)[4](jvm, &env, 0) == 0) { envs[k] = env; heard[k] = JNI(int, 4)(env); ((int (**)(void *))*jvm)[5](jvm); }
    return 0;
}
/** Which version of JNI this thread is told. 1: from now on it is told 77; 2: no longer; 3: and what threads of native code are told, which come one after the other */
int Java_id_tinydroid_suite_Robust_table(void **env, void *cls, int how) {
    static void *mine[240], **plain; void **again = 0;
    if (how == 1) { plain = *env; for (int k = 0; k < 233; k++) mine[k] = plain[k]; mine[4] = odd; *env = mine; }
    if (how == 2) *env = plain;
    OK(JNI(int, 219, void ***)(env, &jvm) == 0);
    OK(((int (**)(void *, void ***, int))*jvm)[6](jvm, &again, 0x10006) == 0 && again == env);
    if (how == 3) for (int k = 0; k < 2; k++) {
        long t; envs[k] = 0; OK(pthread_create(&t, 0, other, (void *)(long)k) == 0); pthread_join(t, 0);
        OK(envs[k] && envs[k] != env); OK(heard[k] == 0x10006);
        // the first one is over, and whoever still has its environment finds the plain functions there
        OK(*envs[0] == plain);
    }
    return JNI(int, 4)(env);
}

// ---- code that gives up, and a handler that falls itself: what is called next is not part of it any more ----
struct action { int flags; void (*fn)(int); u64 mask; void (*restorer)(void); };
void abort(void); int sigaction(int, const struct action *, struct action *), pthread_sigmask(int, const u64 *, u64 *);
static void clumsy(int s) { __asm__ volatile("mov x9, #0\n str xzr, [x9]" : : : "x9", "memory"); }
void Java_id_tinydroid_suite_Robust_drop(void **env, void *cls, int how) {
    if (how == 0) abort();
    // 1: the handler is not meant to be called while it runs; 2: it falls in itself until the stack is full
    struct action a = { how == 2 ? 0x40000000 : 0, clumsy, 0, 0 }; sigaction(11, &a, 0);
    __asm__ volatile("mov x9, #0\n str xzr, [x9]" : : : "x9", "memory");
}
/** Which signals are shut out; `clean`: nobody handles a fault from now on */
long Java_id_tinydroid_suite_Robust_mask(void **env, void *cls, int clean) { u64 m = 5; if (clean) { struct action a = { 0, 0, 0, 0 }; sigaction(11, &a, 0); } pthread_sigmask(0, 0, &m); return m; }

// ---- handles that are none ----
int Java_id_tinydroid_suite_Robust_nothing(void **env, void *cls, void *s) {
    void *a = dlopen("libandroid.so", 2), *u = dlopen("libaaudio.so", 2);
    F(void, a, AAsset_close, void *); F(void, a, AAssetDir_close, void *); F(void, a, AConfiguration_delete, void *); F(int, u, AAudioStream_close, void *); F(int, u, AAudioStreamBuilder_delete, void *);
    AAsset_close(0); AAssetDir_close(0); AConfiguration_delete(0); OK(AAudioStream_close(0) < 0); OK(AAudioStreamBuilder_delete(0) < 0);
    JNI(void, 221, void *, int, int, char *)(env, s, 0, 0, 0); OK(!JNI(int, 228)(env));
    return 0;
}
/** A field or a method by a number that means nothing. */
int Java_id_tinydroid_suite_Robust_wild(void **env, void *cls, void *o, int how) {
    static long zeros[16] __attribute__((aligned(16)));
    if (how == 0) return JNI(int, 100, void *, void *)(env, o, 0);
    if (how == 1) return JNI(int, 100, void *, void *)(env, o, (void *)0x7fffffff);
    if (how == 2) JNI(void, 61, void *, void *, ...)(env, o, zeros);
    if (how == 3) JNI(void *, 33, void *, const char *, const char *)(env, o, "x", "()V");
    return 0;
}
/* The format of a bitmap in the upper half, its first point in the lower one */
long Java_id_tinydroid_suite_Robust_form(void **env, void *cls, void *b) {
    void *l = dlopen("libjnigraphics.so", 2); int (*info)(void *, void *, unsigned *) = dlsym(l, "AndroidBitmap_getInfo"), (*lock)(void *, void *, void **) = dlsym(l, "AndroidBitmap_lockPixels"), (*un)(void *, void *) = dlsym(l, "AndroidBitmap_unlockPixels");
    unsigned i[8] = { 0 }; unsigned *p = 0; if (info(env, b, i) || lock(env, b, (void **)&p)) return -1; long r = (long)i[3] << 32 | *p; un(env, b); return i[2] == i[0] * (i[3] == 1 ? 4 : 2) ? r : -2;
}
