// Native code of the suite. No NDK needed: what it uses of Android's libc is declared here.
// Built by tests/apk.sh with clang, if there is one.
typedef unsigned long u64;
typedef struct { int p[10]; } mutex;
typedef struct { int p[12]; } cond;
typedef struct { unsigned count; int r[3]; } sem;
struct action { int flags; void (*fn)(int); u64 mask; void (*restorer)(void); };
struct time { long s, ns; };
struct event { unsigned ev; u64 data; };
int pthread_create(long *, void *, void *(*)(void *), void *), pthread_join(long, void **), pthread_kill(long, int);
int pthread_mutex_lock(mutex *), pthread_mutex_unlock(mutex *), pthread_cond_wait(cond *, mutex *), pthread_cond_signal(cond *);
int sem_init(sem *, int, unsigned), sem_post(sem *), sem_wait(sem *), sem_timedwait(sem *, const struct time *);
int sigaction(int, const struct action *, struct action *), sigsuspend(const u64 *), sigwait(const u64 *, int *), pthread_sigmask(int, const u64 *, u64 *);
int nanosleep(const struct time *, struct time *), usleep(unsigned), clock_gettime(int, struct time *), pipe(int *), getpid(void), kill(int, int);
int epoll_create1(int), epoll_ctl(int, int, int, struct event *), epoll_wait(int, struct event *, int, int), snprintf(char *, u64, const char *, ...);
long read(int, void *, u64), write(int, const void *, u64); long pread(int, void *, u64, long);
int *__errno(void);

#define STOP 30
#define GO 24
#define PING 12
#define BIT(s) (1ul << ((s) - 1))
static sem ack;
static volatile int stopped, went, pings, inside;
static mutex m;
static cond c;
static volatile int flag;
static u64 all_but_go = ~BIT(GO);
// as the garbage collectors of games stop the other threads
static void stop(int s) { stopped++; sem_post(&ack); int w = went; while (went == w) sigsuspend(&all_but_go); inside++; }
static void go(int s) { went++; }
static void ping(int s) { pings++; }
static void on(int s, void (*f)(int), int flags) { struct action a = { flags, f, s == STOP ? BIT(GO) : 0, 0 }; sigaction(s, &a, 0); }
static void *waiter(void *x) { pthread_mutex_lock(&m); while (!flag) pthread_cond_wait(&c, &m); flag = 2; pthread_mutex_unlock(&m); return 0; }
static volatile int tired;
static void *sleeper(void *x) { struct time t = { 5, 0 }, r = { 0, 0 }; tired = 1; int k = nanosleep(&t, &r); return (void *)(long)(k == -1 && *__errno() == 4 && r.s >= 3 && r.s < 5); }
static void *looker(void *x) { struct event e; tired = 1; int n = epoll_wait((int)(long)x, &e, 1, 5000); return (void *)(long)(n == -1 && *__errno() == 4); }
static void *reader(void *x) { char b = 0; tired = 1; long n = read((int)(long)x, &b, 1); return (void *)(long)(n == 1 ? b : -*__errno()); }
static void *spinner(void *x) { long n = 0; while (!flag) n++; return (void *)n; }
static void *taker(void *x) { u64 s = BIT(PING); int g = 0; tired = 1; sigwait(&s, &g); return (void *)(long)g; }

/** A thread that says when it begins, and has had the time to wait since: on a busy computer it may take a while until it does begin. */
static void begin(long *t, void *(*f)(void *), void *x) { tired = 0; pthread_create(t, 0, f, x); for (int k = 0; k < 2000 && !tired; k++) usleep(1000); usleep(20000); }

/** How many of the checks went well, and the number of the first that did not. */
static long java;
void Java_id_tinydroid_suite_Native_here(void *env, void *cls) { long pthread_self(void); java = pthread_self(); }
int Java_id_tinydroid_suite_Native_signal(void *env, void *cls) {
    int n = 0;
    void *r;
#define OK(x) do { n++; if (!(x)) return -n; } while (0)
    long t[4];
    sem_init(&ack, 0, 0);
    flag = stopped = went = pings = inside = tired = 0;
    on(STOP, stop, 0x10000000); on(GO, go, 0x10000000); on(PING, ping, 0);
    // two threads that wait and one that calculates are stopped and go on where they were
    pthread_create(t, 0, waiter, 0); pthread_create(t + 1, 0, spinner, 0); begin(t + 2, sleeper, 0);
    for (int k = 0; k < 2; k++) pthread_kill(t[k], STOP);
    sem_wait(&ack); sem_wait(&ack);
    OK(stopped == 2 && inside == 0);
    for (int k = 0; k < 2; k++) { pthread_kill(t[k], GO); }
    for (int k = 0; k < 200 && inside < 2; k++) usleep(1000);
    OK(inside == 2);
    // sleep ends early
    pthread_kill(t[2], PING);
    pthread_join(t[2], &r); OK(r == (void *)1); OK(pings == 1);
    pthread_mutex_lock(&m); flag = 1; pthread_cond_signal(&c); pthread_mutex_unlock(&m);
    pthread_join(t[0], 0); OK(flag == 2);
    pthread_join(t[1], &r); OK(r != 0);
    // waiting for descriptors ends, reading begins again if the handler says so
    int p[2]; pipe(p);
    int e = epoll_create1(0); struct event v = { 1, 0 }; epoll_ctl(e, 1, p[0], &v);
    begin(t, looker, (void *)(long)e); pthread_kill(*t, PING); pthread_join(*t, &r); OK(r == (void *)1);
    begin(t, reader, (void *)(long)p[0]); pthread_kill(*t, PING); pthread_join(*t, &r); OK(r == (void *)-4);
    on(PING, ping, 0x10000000);
    begin(t, reader, (void *)(long)p[0]); pthread_kill(*t, PING); usleep(10000); write(p[1], "x", 1); pthread_join(*t, &r); OK(r == (void *)'x');
    OK(pings == 4);
    // a blocked one waits until somebody asks for it
    u64 s = BIT(PING), old; pthread_sigmask(0, &s, &old);
    pthread_kill(({ long pthread_self(void); pthread_self(); }), PING); OK(pings == 4);
    int g = 0; sigwait(&s, &g); OK(g == PING && pings == 4);
    begin(t, taker, 0); kill(getpid(), PING); pthread_join(*t, &r); OK(r == (void *)PING && pings == 4);
    pthread_sigmask(2, &old, 0);
    // a thread that waits in Java code stands still while its handler runs, and then goes on
    pthread_kill(java, STOP); sem_wait(&ack); OK(stopped == 3 && inside == 2);
    pthread_kill(java, GO); for (int k = 0; k < 200 && inside < 3; k++) usleep(1000);
    OK(inside == 3);
    return n;
}

// Signals that come while the thread is in the middle of its calls: each call answers what it would have, or that it was interrupted, each handler hears which
// signal it is, and that at once, also when the thread was just about to sleep.
int close(int);
static volatile int hits, odd, enough, turn, slept;
static void hit(int s) { hits++; if (s != PING) odd++; }
static void compute(int n) { for (volatile int i = 0; i < n; i++) { } }
static void *napper(void *x) {
    long bad = 0; struct time t = { 0, 1000 };
    while (!enough) { compute(30000); int r = nanosleep(&t, 0); if (r != 0 && !(r == -1 && *__errno() == 4)) bad++; compute(30000); if (write((int)(long)x, "x", 1) != 1) bad++; }
    return (void *)bad;
}
/* somebody who never rests: only then the others are sent to other processors, too */
static void *busy(void *x) { while (!enough) { } return 0; }
static void *dozer(void *x) { for (int k = 1; k <= 150; k++) { while (turn < k) { } compute(k * 37 % 4000); struct time t = { 0, 300000000 }; nanosleep(&t, 0); slept = k; } return 0; }
int Java_id_tinydroid_suite_Native_middle(void *env, void *cls) {
    int n = 0, late = 0, p[2];
    long t[4];
    void *r;
    hits = odd = enough = turn = slept = 0;
    on(PING, hit, 0); pipe(p);
    pthread_create(t + 3, 0, busy, 0); usleep(30000);
    for (int k = 0; k < 3; k++) pthread_create(t + k, 0, napper, (void *)(long)p[1]);
    usleep(5000);
    for (int i = 0; i < 1500; i++) { for (int k = 0; k < 3; k++) pthread_kill(t[k], PING); usleep(i % 8 * 20); }
    enough = 1;
    for (int k = 0; k < 4; k++) { pthread_join(t[k], &r); OK(r == 0); }
    OK(odd == 0); OK(hits > 0);
    pthread_create(t, 0, dozer, 0);
    for (int k = 1; k <= 150; k++) {
        int h = hits, i = 0;
        turn = k; compute(k * 53 % 4000); pthread_kill(*t, PING);
        while (hits == h && i < 1000) { i++; usleep(100); }
        late += hits == h;
        while (slept < k) { pthread_kill(*t, PING); usleep(200); }
    }
    pthread_join(*t, &r); OK(late == 0); OK(odd == 0);
    close(p[0]); close(p[1]);
    return n;
}

int close(int);
// ---- a collector that stops the world, again and again, whatever the others are doing ----
u64 strlen(const char *); void *malloc(u64); void free(void *);
static volatile int over, held, wrong; static sem token; static mutex hot; static sem nap; static int line[2];
static void halt(int s) { __atomic_add_fetch(&held, 1, 5); sem_post(&ack); int w = went; while (went == w) sigsuspend(&all_but_go); __atomic_sub_fetch(&held, 1, 5); }
static void resume(int s) { went++; }
static void *bustle(void *x) {
    long k = (long)x, n = 0;
    while (!over) {
        // what computes for a while goes to another processor, and its next call comes back from there; calls of the system that come back with an answer, functions of ours, and locks that somebody else has
        if (k == 0) { char b = 'x'; for (volatile int i = 0; i < 12000; i++); if (write(line[1], &b, 1) != 1 || read(line[0], &b, 1) != 1 || b != 'x') wrong = 1; }
        else if (k == 1) { char *p = malloc(40); for (int i = 0; i < 39; i++) p[i] = 'x'; p[39] = 0; if (strlen(p) != 39) wrong = 2; free(p); }
        else if (k == 2) { pthread_mutex_lock(&hot); n++; pthread_mutex_unlock(&hot); }
        else if (k == 3) { pthread_mutex_lock(&hot); for (int i = 0; i < 300; i++) n++; pthread_mutex_unlock(&hot); sem_post(&nap); }
        else { sem_wait(&nap); for (int i = 0; i < 2000; i++) n++; }
    }
    return 0;
}
/** 0, or the round in which somebody did not stop or did not go on */
int Java_id_tinydroid_suite_Native_world(void *env, void *cls) {
    long t[6]; int bad = 0; void *r;
    sem_init(&ack, 0, 0); sem_init(&nap, 0, 0); over = held = wrong = went = 0; if (pipe(line)) return -9;
    on(STOP, halt, 0x10000000); on(GO, resume, 0x10000000);
    for (long k = 0; k < 6; k++) pthread_create(&t[k], 0, bustle, (void *)k);
    usleep(5000);
    for (int i = 1; i <= 80 && !bad; i++) {
        for (int k = 0; k < 6; k++) pthread_kill(t[k], STOP);
        struct time e; clock_gettime(0, &e); e.s += 4;
        for (int k = 0; k < 6; k++) if (sem_timedwait(&ack, &e)) { bad = i; break; }
        for (int k = 0; k < 6; k++) pthread_kill(t[k], GO);
        for (int k = 0; k < 4000 && held; k++) usleep(1000);
        if (held) bad = i;
        usleep(i % 5 * 100);
    }
    over = 1; for (int k = 0; k < 50; k++) { sem_post(&nap); usleep(100); }
    if (bad) return bad;
    for (int k = 0; k < 6; k++) pthread_join(t[k], &r);
    close(line[0]); close(line[1]);
    return wrong ? -wrong : 0;
}

/** Computes for a while, and then it is Java's turn again. */
void Java_id_tinydroid_suite_Native_count(void *env, void *cls, int n) { long pthread_self(void); java = pthread_self(); for (volatile int i = 0; i < n; i++); }
/** The thread that does so stops soon after `us`, wherever it is by then, and goes on. Less than 0: another one will do so from now on. */
int Java_id_tinydroid_suite_Native_stop(void *env, void *cls, int us) {
    if (us < 0) { java = 0; return 0; }
    int h = held; sem_init(&ack, 0, 0); on(STOP, halt, 0x10000000); on(GO, resume, 0x10000000);
    for (int k = 0; k < 2000 && !java; k++) usleep(100);
    if (us) usleep(us);
    struct time e; clock_gettime(0, &e); e.s += 2;
    pthread_kill(java, STOP); if (sem_timedwait(&ack, &e)) return 1;
    pthread_kill(java, GO); for (int k = 0; k < 2000 && held > h; k++) usleep(1000);
    java = 0;
    return held > h ? 2 : 0;
}

// ---- addresses where nothing is ----
struct part { void *p; u64 n; };
long process_vm_readv(int, const struct part *, u64, const struct part *, u64, u64), syscall(long, ...);
void *mmap(void *, u64, int, int, int, long);
int munmap(void *, u64), open(const char *, int, ...), close(int);
long lseek(int, long, int);
int sigsetjmp(long *, int) __attribute__((returns_twice)); void siglongjmp(long *, int);
static volatile int fell, seen;
static u64 far[6];
static long back[32];
/** What unwinders do: they ask the kernel for memory that may not be there. */
static int peek(u64 a, void *to, u64 n) { struct part l = { to, n }, r = { (void *)a, n }; return process_vm_readv(getpid(), &l, 1, &r, 1, 0); }
static __attribute__((noinline)) long touch(volatile long *p) { return *p; }
static void broken(int s) { long b[6]; fell++; for (int k = 0; k < 6; k++) if (peek(far[k], b, 24 + k) < 0 && *__errno() == 14) seen++; siglongjmp(back, 1); }
int Java_id_tinydroid_suite_Native_address(void *env, void *cls, int fd) {
    int n = 0;
    char b[64];
    // two pages, of which nobody may read the second; and one that is gone
    char *m = mmap(0, 65536 * 2, 3, 0x22, -1, 0); OK(m != (void *)-1);
    munmap(m + 65536, 65536);
    m[65535] = 7;
    char *shut = mmap(0, 65536, 0, 0x22, -1, 0);
    OK(peek((u64)m + 65535, b, 1) == 1 && b[0] == 7);
    OK(peek((u64)m + 65536, b, 16) == -1 && *__errno() == 14);
    OK(peek((u64)m + 65536 - 8, b, 16) <= 8);
    OK(peek((u64)shut, b, 32) == -1 && *__errno() == 14);
    OK(peek(0, b, 8) == -1 && *__errno() == 14);
    OK(peek(0x10, b, 48) == -1); OK(peek(~0ul - 64, b, 48) == -1);
    // reading and writing: an error, and the file can still be used
    long at = lseek(fd, 0, 0); OK(at == 0);
    OK(read(fd, shut, 16) == -1 && *__errno() == 14);
    OK(read(fd, b, 4) > 0);
    int p[2]; pipe(p);
    OK(write(p[1], shut, 16) == -1 && *__errno() == 14);
    OK(write(p[1], "ab", 2) == 2 && read(p[0], b, 2) == 2 && b[1] == 'b');
    // the same from the handler of a fault, as crash reporters do it
    u64 f[6] = { (u64)m + 65536, (u64)shut, (u64)shut + 65520, 16, ~0ul - 32, (u64)m + 65536 + 4080 }; for (int k = 0; k < 6; k++) far[k] = f[k];
    struct action a = { 0x40000004, broken, 0, 0 }, old; sigaction(11, &a, &old);
    fell = seen = 0;
    if (!sigsetjmp(back, 1)) touch((long *)shut);
    sigaction(11, &old, 0);
    OK(fell == 1); OK(seen == 6);
    munmap(m, 65536); munmap(shut, 65536); close(p[0]); close(p[1]);
    return n;
}

// ---- hooks: an instruction that does not exist at the start of a function, and a handler that goes on elsewhere (the crash recorder of Threads
// does that with the function that every C++ exception comes by). They may be needed any number of times, as may a page that is shut again and again. ----
int mprotect(void *, u64, int);
static __attribute__((noinline, aligned(64))) int hooked(int x) { __asm__ volatile("nop\nnop"); return x + 1; }
static __attribute__((noinline)) int instead(int x) { return x + 2; }
static char *gate; static volatile int opened, stood;
static void lead(int s, void *info, void *uc) { u64 *r = (u64 *)((char *)uc + 176); if (r[33] == (u64)hooked) { r[33] = (u64)instead; opened++; } }
static void unlock(int s, void *info, void *uc) { opened++; mprotect(gate, 4096, 3); }
static void look(int s, void *info, void *uc) { stood++; }
static void *opener(void *x) { usleep(30000); mprotect(gate, 4096, 3); return 0; }
static void fresh(volatile unsigned *c) { __asm__ volatile("dc cvau, %0\ndsb ish\nic ivau, %0\ndsb ish\nisb" : : "r"(c) : "memory"); }
int Java_id_tinydroid_suite_Native_trap(void *env, void *cls) {
    int n = 0, sum = 0;
    struct action a = { 0x58000004, (void (*)(int))lead, 0, 0 }, old; sigaction(4, &a, &old);
    int (*volatile f)(int) = hooked; OK(f(1) == 2);
    volatile unsigned *code = (volatile unsigned *)hooked; unsigned was = *code; void *page = (void *)((u64)hooked & ~4095ul);
    OK(mprotect(page, 4096, 7) == 0); *code = 0xf4ccffcc; OK(mprotect(page, 4096, 5) == 0); fresh(code);
    opened = 0; for (int k = 0; k < 500; k++) sum += f(k);
    OK(opened == 500); OK(sum == 500 * 499 / 2 + 1000);
    OK(mprotect(page, 4096, 7) == 0); *code = was; OK(mprotect(page, 4096, 5) == 0); fresh(code);
    opened = 0; OK(f(1) == 2 && opened == 0);
    sigaction(4, &old, 0);
    gate = mmap(0, 4096, 3, 0x22, -1, 0); *(long *)gate = 3; sum = 0;
    a.fn = (void (*)(int))unlock; sigaction(11, &a, &old);
    for (int k = 0; k < 50; k++) { mprotect(gate, 4096, 0); sum += touch((long *)gate); }
    OK(opened == 50); OK(sum == 150);
    // a handler that changes nothing: another thread does it, sooner or later
    a.fn = (void (*)(int))look; sigaction(11, &a, 0);
    long t; mprotect(gate, 4096, 0); pthread_create(&t, 0, opener, 0); OK(touch((long *)gate) == 3); OK(stood > 0); pthread_join(t, 0);
    sigaction(11, &old, 0); munmap(gate, 4096);
    return n;
}

// ---- the network, as engines with a loop of their own use it (Dart, libuv): edges, "how much is there", many datagrams at once ----
struct to { unsigned short family, port; unsigned char ip[4], zero[8]; };
struct msg { void *name; unsigned len; struct part *iov; u64 n; void *control; u64 more; int flags; };
struct many { struct msg m; unsigned got; };
int socket(int, int, int), connect(int, const void *, unsigned), ioctl(int, int, ...), sendmmsg(int, struct many *, unsigned, int), recvmmsg(int, struct many *, unsigned, int, const struct time *);
long recv(int, void *, u64, int);
int getsockopt(int, int, int, void *, unsigned *), setsockopt(int, int, int, const void *, unsigned), memcmp(const void *, const void *, u64);
static int left(int s) { int n = -1; ioctl(s, 0x541b, &n); return n; }
int Java_id_tinydroid_suite_Native_socket(void *env, void *cls, int port) {
    int n = 0;
    struct to a = { 2, (unsigned short)(port >> 8 | port << 8), { 10, 0, 2, 2 }, { 0 } };
    int s = socket(2, 0x801, 0), e = epoll_create1(0); OK(s >= 0);
    struct event v = { 0x80002005u, 7 }, w = { 0, 0 };
    OK(epoll_ctl(e, 1, s, &v) == 0);
    int r = connect(s, &a, 16); OK(r == 0 || *__errno() == 115);
    OK(epoll_wait(e, &w, 1, 2000) == 1 && w.data == 7 && w.ev & 4);
    int x = -1; unsigned l = 4; OK(getsockopt(s, 1, 4, &x, &l) == 0 && x == 0);
    OK(left(s) == 0);
    static const char ask[] = "GET /hello HTTP/1.0\r\n\r\n";
    OK(write(s, ask, sizeof ask - 1) == sizeof ask - 1);
    // only as much is read as is said to be there, never into the void: what comes later has to be an edge of its own
    static char b[4096]; int at = 0, end = 0, odd = 0;
    while (!end && epoll_wait(e, &w, 1, 2000) == 1) {
        if (!(w.ev & 1)) continue;
        int k = left(s);
        if (k == 0) { char c; end = read(s, &c, 1) == 0; continue; }
        if (k < 0 || at + k > (int)sizeof b || read(s, b + at, k) != k) { odd = 1; break; }
        at += k;
    }
    OK(!odd); OK(end); OK(at > 16 && memcmp(b + at - 16, "hail from server", 16) == 0);
    close(s); close(e);
    // three datagrams in one call, each out of two parts, and the answers in two parts, too
    int u = socket(2, 2, 0); OK(u >= 0); OK(connect(u, &a, 16) == 0);
    struct part o[3][2], i[3][2]; struct many q[3] = { 0 }, g[3] = { 0 }; char t[3][2] = { "x", "y", "z" }, c[3][2][8] = { 0 };
    for (int k = 0; k < 3; k++) {
        o[k][0] = (struct part){ "digit ", 6 }; o[k][1] = (struct part){ t[k], 1 }; q[k].m.iov = o[k]; q[k].m.n = 2;
        i[k][0] = (struct part){ c[k][0], 5 }; i[k][1] = (struct part){ c[k][1], 8 }; g[k].m.iov = i[k]; g[k].m.n = 2;
    }
    OK(sendmmsg(u, q, 3, 0) == 3); OK(q[0].got == 7 && q[2].got == 7);
    int have = 0; while (have < 3) { r = recvmmsg(u, g + have, 3 - have, 0, 0); if (r <= 0) break; have += r; }
    OK(have == 3); OK(g[0].got == 12 && g[1].got == 12);
    OK(memcmp(c[0][0], "pong ", 5) == 0); OK(memcmp(c[1][1], "digit y", 7) == 0);
    // options that promise what there is not here
    x = 1200; OK(getsockopt(u, 17, 103, &x, &l) == -1 && *__errno() == 92);
    x = 0; OK(getsockopt(u, 1, 3, &x, &l) == 0 && x == 2); OK(left(u) == 0);
    // whoever has said how long it waits gets an answer then
    struct { long s, us; } t0 = { 0, 30000 }; struct time b0, b1; OK(setsockopt(u, 1, 20, &t0, 16) == 0);
    clock_gettime(1, &b0); OK(recv(u, b, 9, 0) == -1 && *__errno() == 11); OK(read(u, b, 9) == -1 && *__errno() == 11); clock_gettime(1, &b1);
    long ms = (b1.s - b0.s) * 1000 + (b1.ns - b0.ns) / 1000000; OK(ms >= 59 && ms < 1000);
    close(u);
    return n;
}
// a function that frees something for a NativeAllocationRegistry, what it is given, and what it has got
static long given = 7, freed;
static void let_go(long *p) { freed += *p; }
long Java_id_tinydroid_suite_Native_releaser(void *env, void *cls, int what) { return what == 0 ? (long)let_go : what == 1 ? (long)&given : freed; }

// threads that come and go and wait for one lock, while threads of Java's meet native code for the first time
static void *nothing(void *x) { pthread_mutex_lock(&m); flag++; pthread_mutex_unlock(&m); return x; }
static void *maker(void *x) { for (int i = 0; i < 60; i++) { long t; if (pthread_create(&t, 0, nothing, 0)) return (void *)1; for (int k = 0; k < 50; k++) nothing(0); pthread_join(t, 0); } return 0; }
int Java_id_tinydroid_suite_Native_busy(void **env, void *cls) { long t[4]; void *r; int bad = 0; for (int i = 0; i < 4; i++) bad += pthread_create(&t[i], 0, maker, 0); for (int i = 0; i < 4; i++) { pthread_join(t[i], &r); bad += (int)(long)r; } return bad; }

// threads of native code that call Java all the time, while others come and go: what they hand over has to arrive whenever somebody collects
static void *jvm;
static volatile int enough;
#define E(i) ((void *(*)(void *, ...))(*(void ***)e)[i])
static void *caller(void *x) {
    static const char *const word[] = { "utf-8", "UTF-8", "us-ascii", "ISO-8859-1" };
    void *e = 0; long bad = 0;
    if (((int (*)(void *, void **, void *))(*(void ***)jvm)[4])(jvm, &e, 0)) return (void *)1;
    void *k = E(6)(e, "java/lang/String"), *get = E(33)(e, k, "getBytes", "(Ljava/lang/String;)[B");
    for (int i = 0; !enough; i++) {
        char t[16]; int n = snprintf(t, 16, "word %d", i);
        void *s = E(167)(e, t), *w = E(167)(e, word[i & 3]), *a = E(34)(e, s, get, w);
        if (!a || (int)(long)E(171)(e, a) != n) bad++;
        E(23)(e, a); E(23)(e, w); E(23)(e, s);
    }
    ((int (*)(void *))(*(void ***)jvm)[5])(jvm);
    return (void *)bad;
}
int Java_id_tinydroid_suite_Native_talk(void **env, void *cls, int on) {
    void *e = env; long t[6]; void *r; int bad = 0;
    enough = !on;
    if (enough) return 0;
    E(219)(e, &jvm);
    for (int i = 0; i < 6; i++) bad += pthread_create(&t[i], 0, i < 2 ? maker : caller, 0);
    for (int i = 0; i < 6; i++) { pthread_join(t[i], &r); bad += (int)(long)r; }
    return bad;
}

// ---- files that are opened while signals come ----
// On a computer where that takes long somebody else opens them (TINYDROID_SLOW), and the call is made again: none may be opened twice or not at all.
int unlink(const char *), rename(const char *, const char *);
#define AT "/data/user/0/id.tinydroid.suite/files/"
static void *filer(void *x) {
    long bad = 0; char a[80], b[80];
    for (int i = 0; i < 40; i++) {
        snprintf(a, 80, AT "open-%ld-%d", (long)x, i); snprintf(b, 80, AT "open-%ld-%d.b", (long)x, i);
        // new, and only once
        int f = open(a, 0301, 0600); if (f < 0 || write(f, a, 8) != 8) bad++;
        close(f); if (open(a, 0301, 0600) != -1 || *__errno() != 17) bad += 100;
        if (rename(a, b)) bad++;
        char c[8] = { 0 }; f = open(b, 0); if (f < 0 || read(f, c, 8) != 8 || c[1] != 'd') bad += 10000;
        close(f); if (unlink(b) || open(b, 0) != -1 || *__errno() != 2) bad += 1000000;
    }
    return (void *)bad;
}
int Java_id_tinydroid_suite_Native_open(void *env, void *cls) {
    int n = 0; long t[4]; void *r;
    hits = odd = enough = 0; on(PING, hit, 0);
    for (long k = 0; k < 3; k++) pthread_create(t + k, 0, filer, (void *)k);
    pthread_create(t + 3, 0, busy, 0);
    for (int i = 0; i < 400; i++) { pthread_kill(t[0], PING); usleep(i % 8 * 50 + 50); }
    for (int k = 0; k < 3; k++) { pthread_join(t[k], &r); if (r) return -(int)(long)r * 10 - k; n++; }
    enough = 1; pthread_join(t[3], &r); OK(odd == 0);
    return n;
}

// ---- locks with priority inheritance: several wait for one at the same time, and nobody is forgotten ----
int pthread_mutexattr_init(long *), pthread_mutexattr_setprotocol(long *, int), pthread_mutex_init(mutex *, const long *), pthread_mutex_timedlock(mutex *, const struct time *);
static mutex heir;
static volatile int sum;
static void *claimant(void *x) {
    for (int i = 0; i < 300; i++) {
        struct time e; clock_gettime(0, &e); e.s += 5;
        if (pthread_mutex_timedlock(&heir, &e)) return (void *)1;
        int v = sum; compute(i * 37 % 900); if (i % 8 == 0) usleep(60); sum = v + 1;
        pthread_mutex_unlock(&heir);
        compute(i * 53 % 1500);
    }
    return 0;
}
static void *owner(void *x) { pthread_mutex_lock(&heir); flag = 1; while (flag != 2) usleep(500); pthread_mutex_unlock(&heir); return 0; }
int Java_id_tinydroid_suite_Native_inherit(void *env, void *cls) {
    int n = 0; long t[6], a; void *r; struct time e, f;
    pthread_mutexattr_init(&a); OK(pthread_mutexattr_setprotocol(&a, 1) == 0); OK(pthread_mutex_init(&heir, &a) == 0);
    // a time that is over
    flag = 0; pthread_create(t, 0, owner, 0); while (!flag) usleep(500);
    clock_gettime(0, &e); f = e; f.ns += 60000000; if (f.ns > 999999999) { f.s++; f.ns -= 1000000000; }
    OK(pthread_mutex_timedlock(&heir, &f) == 110); clock_gettime(0, &f); long ms = (f.s - e.s) * 1000 + (f.ns - e.ns) / 1000000; OK(ms >= 55 && ms < 2000);
    flag = 2; pthread_join(*t, 0); OK(pthread_mutex_lock(&heir) == 0); pthread_mutex_unlock(&heir);
    sum = 0; for (long k = 0; k < 6; k++) pthread_create(t + k, 0, claimant, 0);
    long bad = 0; for (int k = 0; k < 6; k++) { pthread_join(t[k], &r); bad += (long)r; }
    OK(bad == 0); OK(sum == 1800);
    return n;
}

// ---- somebody who has computed for a while, on another processor, and then sleeps until something comes out of a pipe ----
static int post[2]; static long mail; static volatile int told;
static void *listener(void *x) { char b; compute(30000000); told = 0; for (int k = 1; k <= 60; k++) { compute(60000); if (read(post[0], &b, 1) != 1) return (void *)1; told = k; } return 0; }
/** 0: it begins, 1: something comes, 2: how much has arrived (-1: it is not ready yet), 3: it ends */
int Java_id_tinydroid_suite_Native_mail(void *env, void *cls, int what) {
    void *r;
    if (what == 0) { told = -1; pipe(post); pthread_create(&mail, 0, listener, 0); }
    if (what == 1) write(post[1], "x", 1);
    if (what == 3) { char b[60]; write(post[1], b, 60); pthread_join(mail, &r); close(post[0]); close(post[1]); return (int)(long)r; }
    return told;
}

/** Gives an array back and writes into it afterwards: with ART it is still the same one. */
static struct { void **vm; void *a; } late;
static void *latecomer(void *x) {
    void **e = 0; if ((*(int (***)(void *, void ***, void *))late.vm)[4](late.vm, &e, 0)) return (void *)1;
    int *p = (*(void *(***)(void *, void *, char *))e)[222](e, late.a, 0); p[0] = 1; (*(void (***)(void *, void *, void *, int))e)[223](e, late.a, p, 0); p[1] = 2; return 0;
}
/** The same by a thread of native code that ends right after it */
int Java_id_tinydroid_suite_Native_followupEnd(void **env, void *cls, int *a) {
    long t; void *r; (*(int (***)(void *, void ***))env)[219](env, &late.vm); late.a = (*(void *(***)(void *, void *))env)[21](env, a);
    pthread_create(&t, 0, latecomer, 0); pthread_join(t, &r); (*(void (***)(void *, void *))env)[22](env, late.a); return (int)(long)r;
}
int Java_id_tinydroid_suite_Native_followup(void **env, void *cls, int *a, int *b, int n) {
    void *(*get)(void *, void *, char *) = (*(void ***)env)[222];
    void (*end)(void *, void *, void *, int) = (*(void ***)env)[223];
    int *p = get(env, a, 0), *q = get(env, b, 0);
    for (int i = 0; i < n; i++) p[i] = 100 + i;
    end(env, a, p, 0); end(env, b, q, 0);
    p[0] = 7; p[1] += 1; q[n - 1] = 9;
    // the next one in the same call sees it already
    p = get(env, a, 0); int k = p[0]; end(env, a, p, 2);
    return k;
}
/* the whole of a file, from the start and then its end once more: a sum of it */
int Java_id_tinydroid_suite_Native_map(void *env, void *cls, int fd, int off, int n) {
    unsigned char *p = mmap(0, n, 1, 2, fd, off); int sum = 0;
    if (p == (void *)-1) return -1;
    for (int i = 0; i < n; i++) sum = sum * 31 + p[i];
    munmap(p, n); return sum;
}
/* a file goes through a pair of sockets, with two bytes; what is in the file that arrives? */
struct piece { void *p; unsigned long n; };
struct letter { void *name; unsigned size; struct piece *v; unsigned long k; void *c; unsigned long cn; int flags; };
int socketpair(int, int, int, int *);
long sendmsg(int, const struct letter *, int), recvmsg(int, struct letter *, int);
int Java_id_tinydroid_suite_Native_entrust(void *env, void *cls, int fd) {
    int s[2]; char b[16] = "ab"; struct { unsigned long n; int level, type; int fd[2]; } c = { 20, 1, 1, { fd, 0 } }, d = { 0 };
    struct piece v = { b, 2 }, w = { b + 4, 8 }; struct letter m = { 0, 0, &v, 1, &c, sizeof c, 0 }, r = { 0, 0, &w, 1, &d, sizeof d, 0 };
    if (socketpair(1, 1, 0, s) || write(s[0], "x", 1) != 1 || sendmsg(s[0], &m, 0) != 2 || write(s[0], "yz", 2) != 2) return -1;
    if (recvmsg(s[1], &r, 0) != 3 || d.n != 20 || d.level != 1 || d.type != 1 || d.fd[0] == fd || r.cn != 24) return -2;
    if (b[4] != 'x' || b[6] != 'b') return -3;
    r.cn = sizeof d;
    if (recvmsg(s[1], &r, 0) != 2 || r.cn != 0) return -4;
    /* nobody asks for them: they are closed */
    if (sendmsg(s[0], &m, 0) != 2 || read(s[1], b, 16) != 2) return -5;
    long n = pread(d.fd[0], b, 4, 0); close(d.fd[0]); close(s[0]); close(s[1]);
    return n == 4 ? *(int *)b : -6;
}
int Java_id_tinydroid_suite_Native_read(void *env, void *cls, int fd) {
    static unsigned char b[200000]; int sum = 0; long n;
    while ((n = read(fd, b, sizeof b)) > 0) for (long i = 0; i < n; i++) sum = sum * 31 + b[i];
    if (n < 0 || pread(fd, b, 1, 7) != 1) return -1;
    return sum + b[0];
}
// ---- a futex that changes a second word on the way and wakes who waits there (Qt's semaphores), and one that is woken for some bits only ----
long syscall(long, ...);
static unsigned door[2];
static void *guest(void *x) { long bits = (long)x; while (__atomic_load_n(door + 1, 5) >> 31) if (bits) syscall(98, door + 1, 137, door[1] | 1u << 31, 0, 0, bits); else syscall(98, door + 1, 128, door[1] | 1u << 31, 0); __atomic_fetch_add(&flag, 1, 5); return 0; }
int Java_id_tinydroid_suite_Native_gate(void *env, void *cls) {
    int n = 0; long t[2]; door[0] = 5; door[1] = 1u << 31 | 7; flag = 0;
    for (int k = 0; k < 2; k++) pthread_create(t + k, 0, guest, (void *)(long)(k * 4));
    usleep(30000); OK(flag == 0);
    // and-not bit 31, then wake them if the word was not 0
    OK(syscall(98, door, 133, 1, 0x7fffffffl, door + 1, 11u << 28 | 1u << 24 | 31u << 12) == 2);
    for (int k = 0; k < 2; k++) pthread_join(t[k], 0);
    OK(door[1] == 7 && door[0] == 5 && flag == 2);
    // add -2; the word was 7 and not less than 3: nobody would be woken
    OK(syscall(98, door, 133, 1, 1l, door + 1, 1u << 28 | 2u << 24 | 0xffeu << 12 | 3) == 0 && door[1] == 5);
    return n;
}
// ---- a local socket with a path ----
struct local { unsigned short kind; char path[108]; };
int bind(int, const void *, unsigned), listen(int, int), accept(int, void *, unsigned *), connect(int, const void *, unsigned), getsockname(int, void *, unsigned *), getpeername(int, void *, unsigned *), socket(int, int, int), unlink(const char *), access(const char *, int);
int strcmp(const char *, const char *), strncmp(const char *, const char *, u64); long getxattr(const char *, const char *, void *, u64);
int Java_id_tinydroid_suite_Native_named(void *env, void *cls, void *dir) {
    int n = 0; struct local a = { 1 }, b = { 9 }; unsigned k = sizeof b; const char *d = (*(const char *(***)(void *, void *, void *))env)[169](env, dir, 0); snprintf(a.path, sizeof a.path, "%s/gate", d);
    int s = socket(1, 1, 0), c = socket(1, 1, 0), x; unlink(a.path);
    OK(connect(c, &a, sizeof a) == -1 && *__errno() == 2);
    OK(bind(s, &a, sizeof a) == 0 && listen(s, 4) == 0 && access(a.path, 0) == 0);
    OK(getsockname(s, &b, &k) == 0 && b.kind == 1 && !strcmp(a.path, b.path));
    OK(connect(c, &a, sizeof a) == 0); OK((x = accept(s, 0, 0)) >= 0);
    k = sizeof b; b.path[0] = 'x'; OK(getpeername(c, &b, &k) == 0 && b.kind == 1 && !strcmp(a.path, b.path));
    k = sizeof b; OK(getsockname(c, &b, &k) == 0 && b.kind == 1 && k == 2);
    close(s); close(c); close(x); s = socket(1, 1, 0); c = socket(1, 1, 0);
    // the file is still there: nobody answers, and the name is taken until it goes
    OK(connect(c, &a, sizeof a) == -1 && *__errno() == 111); OK(bind(s, &a, sizeof a) == -1 && *__errno() == 98);
    OK(unlink(a.path) == 0 && bind(s, &a, sizeof a) == 0 && unlink(a.path) == 0); close(s); close(c);
    // what SELinux calls the folder: how long that is, a place that is too small, the name
    char v[128]; long m = getxattr(d, "security.selinux", 0, 0); OK(m > 25 && m < 128 && getxattr(d, "security.selinux", v, 9) == -1 && *__errno() == 34);
    OK(getxattr(d, "security.selinux", v, 128) == m && !v[m - 1] && !strncmp(v, "u:object_r:app_data_file:s0", 27)); OK(getxattr(d, "user.none", v, 128) == -1 && *__errno() == 61);
    return n;
}
// ---- symbolic links, as programs unpack them ----
unsigned long getauxval(unsigned long); int symlink(const char *, const char *), open(const char *, int, ...), chdir(const char *); long readlink(const char *, char *, u64); char *realpath(const char *, char *), *getcwd(char *, u64);
int Java_id_tinydroid_suite_Native_pautan(void *env, void *cls, void *dir) {
    int n = 0; static char b[4096], old[4096]; const char *d = (*(const char *(***)(void *, void *, void *))env)[169](env, dir, 0); getcwd(old, sizeof old); OK(chdir(d) == 0);
    int f = open("menu", 0102, 0600); OK(write(f, "1", 1) == 1); close(f); unlink("two");
    OK(symlink("menu", "two") == 0 && symlink("menu", "two") == -1 && *__errno() == 17);
    f = open("two", 0); OK(read(f, b, 9) == 1 && b[0] == '1'); close(f);
    OK(readlink("two", b, 99) == 4 && b[3] == 'u'); OK(open("two", 0100000) == -1 && *__errno() == 40);
    OK(realpath("two", b) && b[0] == '/' && b[1] == 'd'); long k = 0; while (b[k]) k++; OK(k > 5 && !strcmp(b + k - 5, "/menu"));
    OK(realpath("/proc/self/exe", b) && !strcmp(b, "/system/bin/app_process64")); OK(realpath((const char *)getauxval(31), b) && !strcmp(b, "/system/bin/app_process64"));
    OK(unlink("two") == 0 && access("menu", 0) == 0 && access("two", 0) == -1); chdir(old);
    return n;
}

/** The list of fonts for code that draws its own text: how many are in it that cannot be opened */
int Java_id_tinydroid_suite_Native_fontlist(void **env, void *cls) {
    static char b[1 << 16], path[256];
    int f = open("/system/etc/fonts.xml", 0), n = 0, bad = 0;
    for (long k; n < sizeof b - 1 && (k = read(f, b + n, sizeof b - 1 - n)) > 0; ) n += k;
    close(f);
    if (n < 100) return -1;
    for (int i = 0; i + 7 < n; i++) {
        if (b[i] != '<' || b[i + 1] != '/' || b[i + 2] != 'f' || b[i + 3] != 'o' || b[i + 6] != '>') continue;
        int a = i; while (b[a - 1] != '>') a--;
        while (b[a] <= ' ') a++;
        b[i] = 0; snprintf(path, sizeof path, "/system/fonts/%s", b + a);
        char h[4]; int g = open(path, 0); if (g < 0 || read(g, h, 4) != 4) bad++; if (g >= 0) close(g);
    }
    return bad;
}

/** What the VM of Dart does in a debug build, and other engines that make code while they run: code is written, runs often, and is changed in place. The place that is wrong, or 0. */
int memfd_create(const char *, unsigned), ftruncate(int, long); void *mremap(void *, u64, u64, int, ...);
static volatile int patched;
static int (*volatile jitted)(int);
static unsigned *volatile spot;
static void *patcher(void *x) { usleep(20000); spot[1] = 0x11000000 | 9 << 10; fresh(spot + 1); __atomic_store_n(&patched, 1, 5); return 0; }
#define ADD(n) (0x11000000 | (n) << 10)
int Java_id_tinydroid_suite_Native_write(void **env, void *cls) {
    // write, then only run: what ran a hundred thousand times is translated
    unsigned *p = mmap(0, 4096, 3, 0x22, -1, 0);
    for (int k = 1; k < 40; k++) {
        if (mprotect(p, 4096, 3)) return 1;
        p[0] = 0xd503201f; p[1] = ADD(k); p[2] = 0xd65f03c0;
        if (mprotect(p, 4096, 5)) return 2;
        for (int i = 0; i < 3; i++) fresh(p + i);
        int (*f)(int) = (void *)p; long s = 0;
        for (int i = 0; i < 3000; i++) s += f(i);
        if (s != 3000l * 2999 / 2 + 3000l * k) return 100 + k;
    }
    // written while it may run, and only the cache is told
    unsigned *q = mmap(0, 4096, 7, 0x22, -1, 0);
    if (q == (void *)-1) return 3;
    q[0] = 0xd503201f; q[2] = 0xd65f03c0;
    for (int k = 1; k < 40; k++) { q[1] = ADD(k); fresh(q); fresh(q + 1); fresh(q + 2); int (*f)(int) = (void *)q; long s = 0; for (int i = 0; i < 3000; i++) s += f(0); if (s != 3000l * k) return 200 + k; }
    // one memory in two places: written here, run there
    int fd = memfd_create("jit", 1); if (fd < 0 || ftruncate(fd, 4096)) return 4;
    unsigned *w = mmap(0, 4096, 3, 1, fd, 0), *r = mmap(0, 4096, 5, 1, fd, 0); close(fd);
    if (w == (void *)-1 || r == (void *)-1) return 5;
    w[0] = 0xd503201f; w[2] = 0xd65f03c0;
    for (int k = 1; k < 40; k++) { w[1] = ADD(k); for (int i = 0; i < 3; i++) fresh(r + i); int (*f)(int) = (void *)r; long s = 0; for (int i = 0; i < 3000; i++) s += f(0); if (s != 3000l * k) return 300 + k; }
    // another thread changes what this one is running all the time
    if (mprotect(p, 4096, 7)) return 7; p[1] = ADD(5); fresh(p + 1); spot = p; jitted = (void *)p; patched = 0;
    long t; pthread_create(&t, 0, patcher, p);
    while (!__atomic_load_n(&patched, 5)) { int k = jitted(0); if (k != 5 && k != 9) return 400 + k; }
    pthread_join(t, 0); if (jitted(0) != 9) return 6;
    // a call that is turned to another function, as an inline cache does
    q[0] = 0x14000004; q[4] = 0x52800020; q[5] = 0xd65f03c0; q[8] = 0x52800040; q[9] = 0xd65f03c0; for (int i = 0; i < 10; i++) fresh(q + i);
    for (int k = 0; k < 40; k++) { q[0] = 0x14000000 | (k & 1 ? 8 : 4); fresh(q); int (*f)(int) = (void *)q; for (int i = 0; i < 500; i++) if (f(0) != 1 + (k & 1)) return 500 + k; }
    munmap(p, 4096); munmap(q, 4096); munmap(w, 4096); munmap(r, 4096);
    return 0;
}

/** Names asked for one network, as Cronet does: the answer has to be there when it says that all is well. The step that is wrong, or 0. */
struct found { int flags, family, type, protocol; unsigned len; char *name; void *addr; struct found *next; };
void *dlopen(const char *, int), *dlsym(void *, const char *);
int Java_id_tinydroid_suite_Native_network(void **env, void *cls) {
    void *a = dlopen("libandroid.so", 2), *l = dlopen("libc.so", 2);
    int (*ask)(u64, const char *, const char *, const struct found *, struct found **) = dlsym(a, "android_getaddrinfofornetwork"), (*bind)(u64, int) = dlsym(a, "android_setsocknetwork");
    void (*done)(struct found *) = dlsym(l, "freeaddrinfo");
    if (!ask || !bind || !done) return 1;
    struct found want = { 4, 2, 1, 6 }, *r = (void *)1;
    if (ask(0, "10.1.2.3", "443", &want, &r)) return 2;
    if (r == (void *)1 || !r || r->family != 2 || r->type != 1 || r->len != 16) return 3;
    unsigned char *b = r->addr; if (b[2] != 1 || b[3] != 187 || b[4] != 10 || b[5] != 1 || b[6] != 2 || b[7] != 3) return 4;
    done(r);
    return ask(0, "not a number", 0, &want, &r) == 8 ? 0 : 5;
}

// methods marked with @CriticalNative: neither environment nor class come first, whether they are found by name or registered
long Java_id_tinydroid_suite_Native_bare(int a, long b, float c, double d, int e, long f, int g, int h, int i, int j, long k) {
    return c == 3.5f && d == 4.25 && a == 1 && b == 2 && e == 5 && f == 6 && g == 7 && h == 8 && i == 9 && j == 10 && k == 11 ? 1234567891011 : -1;
}
static double third(double x) { return x / 3; }
int Java_id_tinydroid_suite_Native_register(void ***env, void *cls) {
    struct { const char *name, *sig; void *fn; } m = { "third", "(D)D", third };
    return ((int (*)(void *, void *, const void *, int))(*env)[215])(env, cls, &m, 1);
}

/** Calls run(), has what it throws written to the log and forgets it. Was there something? */
unsigned char Java_id_tinydroid_suite_Native_describe(void ***env, void *cls, void *r) {
    void **e = *env; void *k = ((void *(*)(void *, void *))e[31])(env, r), *m = ((void *(*)(void *, void *, const char *, const char *))e[33])(env, k, "run", "()V");
    ((void (*)(void *, void *, void *, ...))e[61])(env, r, m);
    unsigned char had = ((unsigned char (*)(void *))e[228])(env);
    ((void (*)(void *))e[16])(env); ((void (*)(void *))e[17])(env);
    return had;
}

// letters that are not ASCII: the C library asks ICU's data for their kind, their capitals and their width. One bit for each right answer
int iswalpha(unsigned), iswupper(unsigned), iswprint(unsigned), iswspace(unsigned), iswpunct(unsigned), iswdigit(unsigned), wcwidth(int); unsigned towupper(unsigned), towlower(unsigned);
int Java_id_tinydroid_suite_Native_letters(void) {
    int v[] = { iswalpha(0xe9), iswalpha(0x4e2d), !iswalpha(0xd7), iswupper(0xc9), towupper(0xe9) == 0xc9, towlower(0x416) == 0x436, iswprint(0x20ac), !iswprint(0x378), iswspace(0x2003), iswpunct(0xbf), iswdigit(0x664),
        wcwidth(0x4e2d) == 2, wcwidth(0xe9) == 1, !wcwidth(0x301), wcwidth(0x1f600) == 2, !wcwidth(0x1161), wcwidth(0xac00) == 2 }, r = 0;
    for (int i = 0; i < 17; i++) r |= !!v[i] << i;
    return r;
}

// a large array comes as itself and not as a copy: what is written there has arrived without being given back, also when it is given back as unchanged. A small one is a copy
int Java_id_tinydroid_suite_Native_itself(void **env, void *cls, void *large, void *small) {
    void **e = *env; char copy = 7; int n = 0;
    int *(*get)(void *, void *, char *) = e[187], *(*lend)(void *, void *, char *) = e[222]; void (*back)(void *, void *, int *, int) = e[195], (*returns)(void *, void *, int *, int) = e[223];
    int *p = get(env, large, &copy); OK(p && !copy); p[0] = 1; p[99999] = 2;
    int *q = lend(env, large, &copy); OK(q == p && !copy); returns(env, large, q, 0); back(env, large, p, 2); OK(p[0] == 1 && p[99999] == 2);
    copy = 7; q = get(env, small, &copy); OK(q && copy == 1); q[0] = 3; back(env, small, q, 2);
    return n;
}

/** A file as a database has it: four pages of it are mapped where there is no room behind them, so when they become sixteen they are somewhere else. Then the first one is given back, something else
    comes into the middle, and the file is emptied, so that nobody can read there. Where it is; and with that once more, all of it goes. */
long Java_id_tinydroid_suite_Native_grows(void *env, void *cls, void *path, long was) {
    if (was) return munmap((void *)was, 65536);
    int fd = open((*(const char *(***)(void *, void *, void *))env)[169](env, path, 0), 0102, 0600); char *room = mmap(0, 65536, 0, 0x22, -1, 0), *a, *b;
    if (fd < 0 || room == (void *)-1 || ftruncate(fd, 65536) || (a = mmap(room, 16384, 1, 0x11, fd, 0)) != room) return -1;
    if ((b = mremap(a, 16384, 65536, 1)) == (void *)-1 || b == a) return -2;
    if (munmap(b, 4096) || mmap(b + 16384, 4096, 3, 0x32, -1, 0) != b + 16384 || ftruncate(fd, 0)) return -3;
    munmap(room + 16384, 49152); close(fd); return (long)b;
}
