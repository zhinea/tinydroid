// needs: libc.so program
// A program of its own, not a library: what an app starts with ProcessBuilder.
typedef unsigned long u64;
long read(int, void *, u64), write(int, const void *, u64);
int snprintf(char *, u64, const char *, ...), strcmp(const char *, const char *), usleep(unsigned), pthread_create(long *, void *, void *(*)(void *), void *), pthread_join(long, void **), printf(const char *, ...);
char *getcwd(char *, u64), *getenv(const char *);
void *malloc(u64), free(void *), abort(void), __libc_init(void *, void *, int (*)(int, char **, char **), void *);
static void *half(void *x) { long n = 0; for (long i = 0; i < 1000000; i++) n += i ^ (long)x; return (void *)n; }
int timerfd_create(int, int), timerfd_settime(int, int, const long *, long *), raise(int), pclose(void *); void *popen(const char *, const char *), (*signal(int, void (*)(int)))(int); char *fgets(char *, int, void *);
int iswprint(unsigned), wcwidth(int);
long readlink(const char *, char *, u64); int socketpair(int, int, int, int *), fchdir(int), unlink(const char *), setitimer(int, const long *, long *), timer_create(int, void *, void **), timer_settime(void *, int, const long *, long *), timer_delete(void *), getresuid(unsigned *, unsigned *, unsigned *); unsigned getuid(void); long pwritev(int, const void *, int, long), preadv(int, const void *, int, long);
static volatile int rang; static void bell(int s) { rang = s; }
// Android's runtime holds back SIGQUIT, SIGUSR1 and SIGPIPE, and whatever an app starts has that from it
int sigprocmask(int, const u64 *, u64 *); static void loose(void) { u64 all = ~0UL; sigprocmask(1, &all, 0); }
// ---- one that starts others ----
int setpgid(int, int), getpgid(int), setsid(void), open(const char *, int, ...), ioctl(int, int, ...), fcntl(int, int, ...), fork(void), vfork(void), pipe(int *), pipe2(int *, int), dup2(int, int), close(int), execve(const char *, char *const *, char *const *), waitpid(int, int *, int), kill(int, int), access(const char *, int), chdir(const char *), getpid(void), getppid(void); void _exit(int); int *__errno(void); int system(const char *); u64 strlen(const char *); void *opendir(const char *), *readdir(void *); int closedir(void *);
#define OK(x) do { k++; if (!(x)) return k; } while (0)
static int number = 7;
/// 0, or which step went wrong. `me`: this program, `lib`: another library of the app
static int parent(char *me, char *lib, char **e) {
    int k = 0, to[2], from[2], err[2], st = -1, pid; char b[300]; char *v[] = { me, "copy", 0 }, *none[] = { "nothing", 0 }, *sleep[] = { me, "sleep", 0 }; long n, all = 0;
    OK(access(lib, 0) == 0); OK(waitpid(-1, &st, 0) == -1 && *__errno() == 10);
    // what a terminal wants to know of letters that are not ASCII
    OK(iswprint(0xe9) && wcwidth(0x4e2d) == 2);
    // what goes in comes back, each bit turned; this side keeps its files and its variables
    OK(pipe(to) == 0 && pipe(from) == 0); int mark = 11;
    pid = fork(); if (pid == 0) { mark = 12; int me = getpid(); dup2(to[0], 0); dup2(from[1], 1); close(to[0]); close(to[1]); close(from[0]); close(from[1]); chdir("/"); if (me == 4321) _exit(9); execve(v[0], v, e); _exit(1); }
    OK(pid > 0 && pid != getpid() && mark == 11); close(to[0]); close(from[1]); OK(write(to[1], "abc", 3) == 3); OK(waitpid(pid, &st, 1) == 0); close(to[1]);
    while ((n = read(from[0], b + all, 100)) > 0) all += n; close(from[0]); OK(all == 3 && b[0] == ('a' ^ 1) && b[2] == ('c' ^ 1)); OK(waitpid(pid, &st, 0) == pid && st == 0); OK(getcwd(b, 200) && b[1]);
    // what is not there says so through a pipe that exec would have closed
    OK(pipe2(err, 02000000) == 0); pid = vfork(); if (pid == 0) { execve(none[0], none, e); int x = *__errno(); write(err[1], &x, 4); _exit(127); }
    close(err[1]); OK(read(err[0], &st, 4) == 4 && st == 2); close(err[0]); OK(waitpid(-1, &st, 0) == pid && st == 127 << 8);
    pid = fork(); if (pid == 0) _exit(3); OK(waitpid(pid, &st, 0) == pid && st == 3 << 8); OK(waitpid(pid, &st, 0) == -1);
    // one that would go on for ever
    OK(pipe(from) == 0); pid = fork(); if (pid == 0) { dup2(from[1], 1); execve(sleep[0], sleep, e); _exit(1); } close(from[1]); OK(read(from[0], b, 1) == 1); OK(kill(pid, 0) == 0 && kill(pid, 15) == 0); OK(waitpid(pid, &st, 0) == pid && st == 15); close(from[0]);
    OK(system("exit 5") == 5 << 8); snprintf(b, 300, "echo from the shell | %s copy | %s copy", me, me); OK(system(b) == 0);
    return number == 7 ? 0 : 99;
}
// ---- one that is its own child ----
static char big[200000];
// Three threads write 400,000 bytes each, a thousand at a time and in turns, into a pipe that holds less than all of it. How it ends: the first thread waits for the others, the last one ends all of them, it becomes another program, or it falls
int pthread_mutex_lock(void *), pthread_mutex_unlock(void *), pthread_cond_wait(void *, void *), pthread_cond_broadcast(void *); long syscall(long, ...); void *mmap(void *, u64, int, int, int, long);
static struct { int to, how; volatile int turn; long lock[5], bell[6]; char *me, **e; } job;
static void *hand(void *x) {
    long me = (long)x; char b[1000]; for (int i = 0; i < 1000; i++) b[i] = 'a' + me; half(x);
    for (int i = 0; i < 400; i++) { pthread_mutex_lock(job.lock); while (job.turn % 3 != me) pthread_cond_wait(job.bell, job.lock); write(job.to, b, 1000); job.turn++; pthread_cond_broadcast(job.bell); pthread_mutex_unlock(job.lock); }
    if (me == 2 && job.how == 1) _exit(6);
    if (me == 2 && job.how == 2) { char *v[] = { job.me, "number", 0 }; dup2(job.to, 1); execve(v[0], v, job.e); }
    if (me == 2 && job.how == 3) *(volatile int *)8 = 1;
    if (job.how) for (;;) usleep(1000000);
    return x;
}
static void crew(int to, int how, char *me, char **e) {
    long t[3]; void *r[3]; job.to = to; job.how = how; job.me = me; job.e = e;
    for (long i = 0; i < 3; i++) pthread_create(t + i, 0, hand, (void *)i); for (int i = 0; i < 3; i++) pthread_join(t[i], r + i);
    _exit(job.turn == 1200 && r[2] == (void *)2 ? 5 : 1);
}
static int split(char *me, char **e) {
    int k = 0, p[2], q[2], st = -1, pid; char b[300], *heap = malloc(5000), *more, *v[] = { me, "copy", 0 }, *w[] = { me, "x", 0 }; long n, all = 0;
    loose(); for (int i = 0; i < 5000; i++) heap[i] = i % 100; big[100000] = 1; OK(pipe(p) == 0);
    // what it does with its memory the parent does not see. It has a child, too, which writes more than a pipe holds before anybody reads
    pid = fork(); if (pid == 0) {
        number = 8; big[100000] = 2; big[150000] = 3; for (int i = 0; i < 5000; i++) heap[i] = 0; free(heap); more = malloc(3000000); for (int i = 0; i < 3000000; i += 4096) more[i] = 1; chdir("/"); close(p[0]);
        int in = fork(); if (in == 0) { number = 9; more[4096] = 2; for (int i = 0; i < 100; i++) write(p[1], big, 1000); _exit(4); }
        _exit(waitpid(in, &st, 0) == in && in != getpid() && st == 4 << 8 && number == 8 && more[4096] == 1 && more[8192] == 1 ? 9 : 1);
    }
    OK(pid > 0 && number == 7 && big[100000] == 1 && big[150000] == 0); for (int i = 0; i < 5000; i++) if (heap[i] != i % 100) return 98;
    close(p[1]); while ((n = read(p[0], b, 300)) > 0) all += n; close(p[0]); OK(all == 100000); OK(waitpid(-1, &st, 0) == pid && st == 9 << 8); OK(waitpid(-1, &st, 0) == -1 && *__errno() == 10);
    more = malloc(5000); OK(more && more != heap); free(heap); free(more); OK(getcwd(b, 200) && b[1]);
    pid = fork(); if (pid == 0) { *(volatile int *)8 = 1; _exit(0); } OK(waitpid(pid, &st, 0) == pid && (st & 127) == 11);
    pid = fork(); if (pid == 0) { kill(getpid(), 15); _exit(0); } OK(waitpid(pid, &st, 0) == pid && st == 15);
    // an open file has a link, also one without a path, and whoever opens that has the same pipe
    OK(pipe(p) == 0); snprintf(b, 300, "/dev/fd/%d", p[0]); int same = open(b, 0); OK(same > 2 && write(p[1], "k", 1) == 1 && read(same, b + 200, 1) == 1 && b[200] == 'k'); close(same);
    OK(readlink(b, b + 200, 100) > 7 && b[200] == 'p' && b[204] == ':' && b[205] == '['); close(p[0]); close(p[1]); OK(open(b, 0) == -1 && *__errno() == 2);
    // the number of a folder leads to what lies in it
    int place = open(".", 0); OK(place > 2); snprintf(b, 300, "/proc/self/fd/%d/made", place); close(open(b, 0101, 0600)); OK(access("made", 0) == 0 && unlink(b) == 0 && access("made", 0) == -1); OK(access(b, 0) == -1 && *__errno() == 2);
    char was[300]; OK(getcwd(was, 300)); snprintf(b, 300, "/proc/self/fd/%d", place); OK(chdir(b) == 0 && getcwd(b, 300) && !strcmp(b, was)); close(place);
    // one that waits for what a program says
    OK(pipe(p) == 0 && pipe(q) == 0); pid = fork(); if (pid == 0) { dup2(p[0], 0); dup2(q[1], 1); close(p[1]); execve(v[0], v, e); _exit(1); } OK(write(p[1], "abc", 3) == 3); close(p[0]); close(p[1]); close(q[1]);
    int two = fork(); if (two == 0) { all = 0; while ((n = read(q[0], b + all, 100)) > 0) all += n; _exit(all == 3 && b[1] == ('b' ^ 1) ? 8 : 1); } OK(waitpid(two, &st, 0) == two && st == 8 << 8); OK(waitpid(-1, &st, 0) == pid && st == 0);
    // what it has open goes along under its number, except for what is to be closed then: with fork, and with vfork, where a child runs in the memory of its parent
    for (int i = 0; i < 2; i++) {
        OK(pipe(p) == 0 && pipe(q) == 0); int far = fcntl(p[0], 0, 20), shut = fcntl(q[0], 1030, 20); OK(far == 20 && shut == 21 && fcntl(far, 1) == 0 && fcntl(shut, 1) == 1 && fcntl(q[1], 2, 1) == 0 && fcntl(q[1], 1) == 1);
        char *z[] = { me, "other", 0 }; pid = i ? vfork() : fork(); if (pid == 0) { dup2(q[1], 9); close(p[1]); execve(z[0], z, e); _exit(1); }
        // (the second time this side keeps what the other one reads. That one sees the end all the same)
        close(p[0]); if (!i) close(far); close(q[1]); close(shut); OK(write(p[1], "wxyz", 4) == 4); close(p[1]); all = 0; while ((n = read(q[0], b + all, 100)) > 0) all += n; close(q[0]); OK(all == 4 && b[0] == ('w' ^ 1) && b[3] == ('z' ^ 1)); OK(waitpid(-1, &st, 0) == pid && st == 6 << 8); if (i) close(far);
    }
    // and one that writes on and on hears that nobody reads any more, though this side could write there as well
    OK(pipe(p) == 0); char *y[] = { me, "noise", "on", 0 }; pid = fork(); if (pid == 0) { dup2(p[1], 1); dup2(p[1], 2); close(p[0]); execve(y[0], y, e); _exit(1); } OK(read(p[0], b, 300) == 300); close(p[0]); OK(waitpid(pid, &st, 0) == pid && st == 13); y[2] = 0;
    // unless it does not want to hear that, which it has from whoever has started it
    signal(13, (void (*)(int))1); OK(pipe(q) == 0); pid = fork(); if (pid == 0) { dup2(q[1], 1); dup2(q[1], 2); close(q[0]); execve(y[0], y, e); _exit(1); } OK(read(q[0], b, 300) == 300); close(q[0]); OK(waitpid(pid, &st, 0) == pid && st == 7 << 8); signal(13, (void (*)(int))0); close(q[1]); close(p[1]);
    // one that falls
    pid = fork(); if (pid == 0) { char *z[] = { me, "crash", 0 }; execve(z[0], z, e); _exit(1); } OK(waitpid(pid, &st, 0) == pid && (st & 127) == 6);
    // a connection goes both ways
    OK(socketpair(1, 1, 0, p) == 0); pid = fork(); if (pid == 0) { dup2(p[1], 20); close(p[0]); char *z[] = { me, "two", 0 }; execve(z[0], z, e); _exit(1); } close(p[1]); OK(write(p[0], "ab", 2) == 2 && read(p[0], b, 9) == 2 && b[0] == ('a' ^ 1) && read(p[0], b, 9) == 0); close(p[0]); OK(waitpid(pid, &st, 0) == pid && st == 7 << 8);
    // a child of vfork has the memory of its parent: what it writes stays, also in the lists of the heap
    for (int i = 1; i <= 40; i++) {
        volatile int seen = 0; char *x[60]; pid = vfork(); if (pid == 0) { for (int j = 0; j < 60; j++) x[j] = malloc(16 + j * 40); for (int j = 0; j < 60; j += 2) free(x[j]); seen = i; _exit(3); }
        if (seen != i || waitpid(pid, &st, 0) != pid || st != 3 << 8) return 97;
        for (int j = 1; j < 60; j += 2) free(x[j]); for (int j = 0; j < 60; j++) { x[j] = malloc(16 + j * 40); for (int l = 0; l < 16 + j * 40; l++) x[j][l] = j; } for (int j = 0; j < 60; j++) { for (int l = 0; l < 16 + j * 40; l++) if (x[j][l] != j) return 95; free(x[j]); }
    }
    // both go on, in turns: each waits for what the other one says
    OK(pipe(p) == 0 && pipe(q) == 0); pid = fork(); if (pid == 0) { close(p[1]); close(q[0]); char c = 0; number = 20; while (read(p[0], &c, 1) == 1) { number++; c += number - 20; write(q[1], &c, 1); } _exit(number); }
    close(p[0]); close(q[1]); OK(waitpid(pid, &st, 1) == 0); for (int i = 0; i < 5; i++) { char c = i * 10, d = 0; number = i; write(p[1], &c, 1); if (read(q[0], &d, 1) != 1 || d != c + i + 1 || number != i) return 96; }
    close(p[1]); OK(read(q[0], b, 1) == 0); close(q[0]); OK(waitpid(pid, &st, 0) == pid && st == 25 << 8); number = 7;
    // a child with threads of its own, as a package tool has them to unpack something
    for (int i = 0; i < 4; i++) {
        OK(pipe(p) == 0); pid = fork(); if (pid == 0) { close(p[0]); crew(p[1], i, me, e); } close(p[1]); long sum = 0; all = 0; while ((n = read(p[0], b, 299)) > 0) { for (int j = 0; j < n && all + j < 1200000; j++) sum += b[j]; all += n; b[n] = 0; } close(p[0]);
        OK(sum == 400000 * ('a' + 'b' + 'c')); OK(waitpid(pid, &st, 0) == pid && (i == 3 ? (st & 127) == 11 : st == (i == 0 ? 5 << 8 : i == 1 ? 6 << 8 : 0))); OK(i == 2 ? all > 1200000 && b[strlen(b) - 1] == ';' : all == 1200000); OK(!job.turn);
    }
    // a word that both see: one waits for it and the other one wakes it
    int *word = mmap(0, 4096, 3, 0x21, -1, 0); OK(word != (void *)-1); pid = fork(); if (pid == 0) { usleep(3000); *word = 1; _exit(syscall(98, word, 1, 1, 0, 0, 0) == 1 ? 8 : 1); } OK(syscall(98, word, 0, 0, 0, 0, 0) == 0 && *word == 1); OK(waitpid(pid, &st, 0) == pid && st == 8 << 8);
    // a folder that is not there is none to go to; one that is open is
    int here = open(".", 0); OK(here > 2 && chdir("nothing") == -1 && *__errno() == 2 && chdir(me) == -1 && *__errno() == 20 && chdir("/") == 0 && getcwd(b, 200) && !b[1]); OK(fchdir(here) == 0 && getcwd(b, 200) && b[1]); close(here);
    // several pieces at a place in a file
    struct { void *p; u64 n; } l[2] = { { "ab", 2 }, { "cde", 3 } }; int file = open("cut", 01102, 0600); OK(pwritev(file, l, 2, 3) == 5); l[0].p = b; l[1].p = b + 10; OK(preadv(file, l, 2, 4) == 4 && b[0] == 'b' && b[1] == 'c' && b[10] == 'd' && b[11] == 'e'); close(file); unlink("cut");
    unsigned ids[3]; OK(getresuid(ids, ids + 1, ids + 2) == 0 && ids[0] == getuid() && ids[2] == ids[0]);
    // a clock that rings: for whoever has set it, and for a child, also when that is another program by then
    long it[4] = { 0, 0, 0, 5000 }, at[4] = { 0, 0, 0, 5000000 }; void *id; signal(14, bell);
    rang = 0; OK(setitimer(0, it, 0) == 0 && usleep(5000000) == -1 && rang == 14); rang = 0; OK(timer_create(0, 0, &id) == 0 && timer_settime(id, 0, at, 0) == 0 && usleep(5000000) == -1 && rang == 14 && timer_delete(id) == 0); rang = 0; signal(14, (void (*)(int))0);
    for (int i = 0; i < 2; i++) { pid = fork(); if (pid == 0) { it[3] = 30000; setitimer(0, it, 0); char *z[] = { me, "sleep", 0 }; dup2(open("/dev/null", 1), 1); if (i) execve(z[0], z, e); for (;;) usleep(1000000); } OK(waitpid(pid, &st, 0) == pid && st == 14 && !rang); }
    // one that waits for nothing, and one that computes for ever: a signal ends them. The second one is in a group of its own
    pid = fork(); if (pid == 0) for (;;) usleep(1000000); usleep(1000); OK(waitpid(pid, &st, 1) == 0 && kill(pid, 15) == 0 && waitpid(pid, &st, 0) == pid && st == 15);
    pid = fork(); if (pid == 0) for (volatile long i = 0;; i++) { } usleep(1000); OK(setpgid(pid, pid) == 0 && getpgid(pid) == pid && getpgid(0) != pid); OK(kill(-pid, 9) == 0 && waitpid(-pid, &st, 0) == pid && st == 9); OK(kill(pid, 15) == -1);
    // a program that wants to hear a signal hears it, whoever has sent it, and one that ignores it goes on
    OK(pipe(p) == 0); pid = fork(); if (pid == 0) { char *z[] = { me, "listen", 0 }; dup2(p[1], 1); close(p[0]); execve(z[0], z, e); _exit(1); } close(p[1]); OK(read(p[0], b, 1) == 1 && kill(pid, 15) == 0); OK(waitpid(pid, &st, 0) == pid && st == 15 << 8); close(p[0]);
    signal(15, (void (*)(int))1); pid = fork(); if (pid == 0) for (;;) usleep(1000000); OK(kill(0, 15) == 0 && kill(getpid(), 15) == 0); signal(15, (void (*)(int))0); OK(kill(pid, 9) == 0 && waitpid(pid, &st, 0) == pid && st == 9);
    // it has the number that whoever has started it knows, also once it has become another one
    OK(pipe(p) == 0); pid = fork(); if (pid == 0) { char *z[] = { me, "number", "again", 0 }; dup2(p[1], 1); close(p[0]); execve(z[0], z, e); _exit(1); } close(p[1]); all = 0; while ((n = read(p[0], b + all, 140 - all)) > 0) all += n; b[all] = 0; close(p[0]);
    snprintf(b + 150, 150, "%d %d;%d %d;", pid, getpid(), pid, getpid()); OK(!strcmp(b, b + 150)); OK(waitpid(pid, &st, 0) == pid && st == 0);
    // what no disk has: folders with something in them. A program knows its own name
    char home[200]; OK(getcwd(home, 200) && chdir("/proc/self") == 0 && access("status", 0) == 0 && chdir("/dev") == 0 && access("null", 0) == 0 && access("nothing", 0) == -1 && fchdir(here = open("/sys/devices/system/cpu", 0)) == 0 && access("cpu0/cpufreq/scaling_max_freq", 4) == 0); close(here); chdir(home);
    int own = 0, files = 0; void *dir = opendir("/proc"); struct { long ino, off; unsigned short len; unsigned char type; char name[256]; } *f; OK(dir); snprintf(b, 300, "%d", getpid()); while ((f = readdir(dir))) { files++; own += f->type == 4 && !strcmp(f->name, b); } closedir(dir); OK(own == 1 && files > 10);
    here = open("/proc/self/cmdline", 0); n = read(here, b, 299); close(here); OK(n > 6 && !strcmp(b, me) && !strcmp(b + strlen(b) + 1, "belah")); OK(access("/system/bin/sh", 1) == 0 && access("/system/bin/su", 0) == -1); here = open("/system/bin/ls", 0); OK(read(here, b, 4) == 4 && b[1] == 'E'); close(here); OK(access("/system/etc/hosts", 4) == 0); here = open("/system/etc/hosts", 0); OK(read(here, b, 9) == 9 && b[8] == '1'); close(here);
    // and in the end it becomes another one
    execve(w[0], w, e); return 97;
}
// ---- one at a terminal, where it may start another one ----
struct size { unsigned short rows, cols, x, y; }; struct termios { unsigned i, o, c, l; unsigned char line, cc[19]; };
static void say(const char *f, long a, long b, long c) { char s[200]; snprintf(s, 200, f, a, b, c); write(1, s, strlen(s)); }
static int screen(char *me, char **e, int two) {
    struct size z = { 0 }; struct termios t; char b[100]; int st, tty = ioctl(0, 0x5413, &z) == 0 && ioctl(1, 0x5401, &t) == 0; long n; say("<%d %d %d>\n", tty, z.rows, z.cols);
    n = read(0, b, 99); if (n < 1) return 9; b[n - 1] = 0; say("[%s]\n", (long)b, 0, 0);
    if (two) {
        t.l &= ~(2 | 8); ioctl(0, 0x5402, &t); say("key?\n", 0, 0, 0); n = read(0, b, 99); say("(%d %c)\n", n, b[0], 0); t.l |= 2 | 8; ioctl(0, 0x5402, &t);
        signal(2, (void (*)(int))1); int pid = fork(); if (pid == 0) { char *v[] = { me, "layar", 0 }; execve(me, v, e); _exit(1); } waitpid(pid, &st, 0); say("own %d\n", st >> 8, 0, 0);
    }
    rang = 0; signal(2, bell); signal(28, bell); say("wait\n", 0, 0, 0); while (!rang) usleep(2000); ioctl(0, 0x5413, &z); say("rang %d %d\n", rang, z.cols, 0); return 3;
}
// ---- a server for the app and for other programs: at both addresses that the device has for itself, and with a path ----
int socket(int, int, int), bind(int, const void *, unsigned), listen(int, int), accept(int, void *, unsigned *), connect(int, const void *, unsigned), poll(void *, u64, int), shutdown(int, int), atoi(const char *);
static unsigned where(char *a, int k, int port) {
    for (int i = 0; i < 110; i++) a[i] = 0;
    a[0] = k == 0 ? 2 : k == 1 ? 10 : 1; if (k == 2) { snprintf(a + 2, 100, "layan.sock"); return 110; }
    a[2] = port >> 8; a[3] = port; if (k) a[23] = 1; else { a[4] = 127; a[7] = 1; } return k ? 28 : 16;
}
static int server(int port) {
    struct { int fd; short want, got; } f[3]; char a[110]; static char b[30000]; unlink("layan.sock");
    for (int k = 0; k < 3; k++) { unsigned n = where(a, k, port); f[k].fd = socket(a[0], 1, 0); f[k].want = 1; if (bind(f[k].fd, a, n) || listen(f[k].fd, 5)) return 10 + k; }
    write(1, "x", 1);
    for (;;) { poll(f, 3, -1); for (int k = 0; k < 3; k++) if (f[k].got) {
        unsigned n = 110; int c = accept(f[k].fd, a, &n); long r; if (c < 0 || (k < 2 && (n != (k ? 28 : 16) || a[0] != (k ? 10 : 2) || a[k ? 23 : 7] != 1))) return 20 + k;
        while ((r = read(c, b, 30000)) > 0) { for (long i = 0; i < r; i++) b[i] ^= k + 1; for (long o = 0, w; o < r; o += w) if ((w = write(c, b + o, r - o)) < 0) return 30 + k; }
        // (what it has said is heard nevertheless)
        if (k == 2) return 5; close(c);
    } }
}
static int client(int port, char *s) { char a[110], b[100]; unsigned n = where(a, 1, port); int c = socket(10, 1, 0); long r; if (connect(c, a, n)) return 40; write(c, s, strlen(s)); shutdown(c, 1); while ((r = read(c, b, 100)) > 0) write(1, b, r); return 0; }
static int run(int n, char **a, char **e) {
    if (n > 2 && !strcmp(a[1], "layan")) return server(atoi(a[2]));
    if (n > 3 && !strcmp(a[1], "hubung")) return client(atoi(a[2]), a[3]);
    if (n > 1 && !strcmp(a[1], "layar")) return screen(a[0], e, n > 2);
    if (n > 1 && !strcmp(a[1], "belah")) return split(a[0], e);
    // it ends at once, and what it leaves behind goes on: a child of its child
    if (n > 1 && !strcmp(a[1], "tinggal")) { if (fork()) return 4; if (setsid() != getpid()) return 1; if (fork()) _exit(0); while (access("jalan", 0)) usleep(2000); int f = open("tinggal", 0101, 0600); write(f, "ya", 2); close(f); return 0; }
    if (n > 1 && !strcmp(a[1], "other")) { char b[20]; long k, all = 0; if (fcntl(21, 1) != -1 || *__errno() != 9) return 5; while ((k = read(20, b, 20)) > 0) { for (int i = 0; i < k; i++) b[i] ^= 1; all += write(9, b, k); } return all == 4 ? 6 : 7; }
    if (n > 1 && !strcmp(a[1], "two")) { char b[9]; long k = read(20, b, 9); for (int i = 0; i < k; i++) b[i] ^= 1; write(20, b, k); return 7; }
    if (n > 2 && !strcmp(a[1], "parent")) return parent(a[0], a[2], e);
    if (n > 1 && !strcmp(a[1], "copy")) { char *b = malloc(70000); long k, all = 0; while ((k = read(0, b, 70000)) > 0) { for (long i = 0; i < k; i++) b[i] ^= 1; for (long o = 0, w; o < k; o += w) if ((w = write(1, b + o, k - o)) < 0) return 1; all += k; } free(b); char s[40]; write(2, s, snprintf(s, 40, "%ld", all)); return 0; }
    if (n > 1 && !strcmp(a[1], "crash")) abort();
    if (n > 1 && !strcmp(a[1], "number")) { char s[60], *z[] = { a[0], "number", 0 }; write(1, s, snprintf(s, 60, "%d %d;", getpid(), getppid())); if (n > 2) execve(z[0], z, e); return 0; }
    if (n > 1 && !strcmp(a[1], "listen")) { signal(15, bell); write(1, "x", 1); while (!rang) usleep(1000); return rang; }
    if (n > 1 && !strcmp(a[1], "sleep")) { write(1, "x", 1); for (;;) usleep(100000); }
    // it hears a signal as soon as it does not hold that back any more, a timer that is read wakes it up, and it can start itself
    if (n > 1 && !strcmp(a[1], "again")) {
        signal(10, bell); raise(10); if (rang) return 6; loose(); if (rang != 10) return 1;
        int f = timerfd_create(1, 0); long at[4] = { 0, 0, 0, 5000000 }, k = 0; timerfd_settime(f, 0, at, 0); if (read(f, &k, 8) != 8 || k != 1) return 2;
        char s[300]; snprintf(s, 300, "%s x", a[0]); void *p = popen(s, "r"); if (!p || !fgets(s, 300, p) || s[0] != '2' || s[2] != 'x') return 3; return pclose(p) == 42 << 8 ? 5 : 4;
    }
    // much on the error output, whoever reads that
    // (what it has written may be on its way for a while: 400 KB have room there. With one more word it writes far more)
    if (n > 1 && !strcmp(a[1], "noise")) { char b[1000]; for (int i = 0; i < 1000; i++) b[i] = 'e'; for (int i = 0; i < (n > 2 ? 100000 : 400); i++) write(2, b, 1000); write(1, "ended", 5); return 7; }
    long t[2]; void *r[2]; for (long i = 0; i < 2; i++) pthread_create(t + i, 0, half, (void *)i); for (int i = 0; i < 2; i++) pthread_join(t[i], r + i);
    char d[200]; printf("%d", n); for (int i = 1; i < n; i++) printf("[%s]", a[i]); printf(" %s %s %ld\n", getcwd(d, 200), getenv("NAME"), (long)r[0] - (long)r[1]);
    return 42;
}
__attribute__((naked)) void _start(void) { __asm__("mov x0, sp\n b begin"); }
__attribute__((used)) void begin(void *args) { static void *none[4]; static struct { void *a, *b, *c; } s = { none, none, none }; __libc_init(args, 0, run, &s); }
