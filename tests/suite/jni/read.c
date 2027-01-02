// Details of files and system calls that are easy to get wrong. 0, or the line that is wrong.
typedef unsigned long u64;
long syscall(long, ...), read(int, void *, u64), write(int, const void *, u64), pread64(int, void *, u64, long), lseek(int, long, int);
int setenv(const char *, const char *, int), unsetenv(const char *); char *getenv(const char *);
int fork(void), waitpid(int, int *, int), mkdir(const char *, int), rmdir(const char *), chmod(const char *, int), fchmod(int, int); void _exit(int);
int open(const char *, int, ...), close(int), unlink(const char *), access(const char *, int), *__errno(void), truncate(const char *, long), fstat(int, void *), fstatat(int, const char *, void *, int), snprintf(char *, u64, const char *, ...);
#define OK(x) do { if (!(x)) return __LINE__; } while (0)
static long size(const char *p) { int f = open(p, 0); long n = lseek(f, 0, 2); close(f); return n; }
/** What a variable of the process is for native code, which sets it before if there is a value, and removes it if that is empty */
void *Java_id_tinydroid_suite_Read_variable(void **env, void *cls, void *name, void *value) {
    const char *(*text)(void *, void *, void *) = ((void **)*env)[169], *n = text(env, name, 0), *v = value ? text(env, value, 0) : 0;
    if (v) { if (*v) setenv(n, v, 1); else unsetenv(n); }
    v = getenv(n); return v ? ((void *(*)(void *, const char *))((void **)*env)[167])(env, v) : 0;
}
/** `dir`: a folder of the app */
int Java_id_tinydroid_suite_Read_calls(void **env, void *cls, void *dir) {
    const char *d = ((const char *(*)(void *, void *, void *))((void **)*env)[169])(env, dir, 0); char a[300], b[300], t[16] = { 0 };
    snprintf(a, 300, "%s/read-a", d); snprintf(b, 300, "%s/read-b", d); unlink(a); unlink(b);
    // memory with a name: any name, also one with a slash in it, or a long one
    int m = syscall(279, "/jit/cache one", 0); OK(m >= 0); OK(write(m, "memory", 6) == 6); OK(pread64(m, t, 6, 0) == 6 && t[5] == 'y');
    char l[250]; for (int i = 0; i < 249; i++) l[i] = 'n'; l[249] = 0; int k = syscall(279, l, 0); OK(k >= 0); close(k);
    // what somebody has open, asked for by an empty name: it has no other
    long s[32] = { 0 }; OK(fstatat(m, "", s, 0x1000) == 0 && s[6] == 6); close(m);
    int f = open(a, 0102, 0600); OK(f >= 0); for (int i = 0; i < 1000; i++) OK(write(f, "12345678", 8) == 8);
    // a hole is zeros, or it is said that there can be none
    long r = syscall(47, f, 3, 0L, 4096L); OK(pread64(f, t, 8, 0) == 8); OK(r == 0 ? t[0] == 0 : *__errno() == 95 && t[0] == '1');
    OK(syscall(47, f, 0, 0L, 9000L) == 0 && size(a) == 9000); close(f);
    OK(truncate(a, 10) == 0 && size(a) == 10); OK(truncate(b, 10) == -1 && *__errno() == 2);
    // not over somebody else
    f = open(b, 0102, 0600); OK(write(f, "other", 5) == 5); close(f);
    OK(syscall(276, -100, a, -100, b, 1) == -1 && *__errno() == 17); OK(size(b) == 5 && size(a) == 10);
    unlink(b); OK(syscall(276, -100, a, -100, b, 1) == 0 && size(b) == 10 && access(a, 0) == -1);
    // who may do what with it, where the storage knows
    OK(chmod(b, 0640) == 0 && fstatat(-100, b, s, 0) == 0);
    if ((s[2] & 0777) == 0640) {
        OK(chmod(b, 0400) == 0 && access(b, 4) == 0 && access(b, 2) == -1 && *__errno() == 13); OK(open(b, 1) == -1 && *__errno() == 13);
        f = open(b, 0); OK(fchmod(f, 0700) == 0 && access(b, 6) == 0); close(f);
    }
    // a child may do such things before it has a program
    int w = 0, pid = fork(); if (pid == 0) _exit(mkdir(a, 0700) == 0 && rmdir(a) == 0 && chmod(b, 0600) == 0 ? 7 : 8); OK(waitpid(pid, &w, 0) == pid && w == 7 << 8);
    // a timer says how it is set, and setting it says how it was
    int td = syscall(85, 1, 0); OK(td >= 0);
    long spec[4] = { 9, 9, 9, 9 }, old[4] = { 9, 9, 9, 9 }, set[4] = { 0, 50000000, 0, 50000000 }, off[4] = { 0, 0, 0, 0 };
    OK(syscall(87, td, spec) == 0 && !spec[0] && !spec[1] && !spec[2] && !spec[3]);
    OK(syscall(86, td, 0, set, old) == 0 && !old[0] && !old[1] && !old[2] && !old[3]);
    OK(syscall(87, td, spec) == 0 && !spec[0] && spec[1] == 50000000 && !spec[2] && spec[3] > 0 && spec[3] <= 50000000);
    OK(syscall(86, td, 0, off, old) == 0 && !old[0] && old[1] == 50000000 && !old[2] && old[3] > 0 && old[3] <= 50000000);
    OK(syscall(87, td, spec) == 0 && !spec[0] && !spec[1] && !spec[2] && !spec[3]);
    OK(syscall(87, td, 0) == -1 && *__errno() == 14);
    f = open(b, 0); OK(f >= 0); OK(syscall(87, f, spec) == -1 && *__errno() == 22); OK(syscall(86, f, 0, set, old) == -1 && *__errno() == 22); close(f);
    close(td); OK(syscall(87, td, spec) == -1 && *__errno() == 9);
    unlink(b); return 0;
}
