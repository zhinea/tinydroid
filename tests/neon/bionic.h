// What the decoders of tests/perf/neon.sh want to know about the C library of Android. There are no headers of it here, only the library itself in the image; neon.sh
// puts this file in the place of all of them.
#ifndef BIONIC
#define BIONIC
#include <stddef.h>
#include <stdint.h>
#include <stdarg.h>
#include <limits.h>
#include <float.h>
#ifdef __cplusplus
extern "C" {
#endif
typedef long ssize_t, off_t, time_t, suseconds_t; typedef int pid_t, clockid_t; typedef unsigned mode_t;
struct timespec { time_t tv_sec; long tv_nsec; }; struct timeval { time_t tv_sec; suseconds_t tv_usec; }; struct timezone { int a, b; };
struct tm { int tm_sec, tm_min, tm_hour, tm_mday, tm_mon, tm_year, tm_wday, tm_yday, tm_isdst; long tm_gmtoff; const char *tm_zone; };
int clock_gettime(clockid_t, struct timespec *), gettimeofday(struct timeval *, struct timezone *), nanosleep(const struct timespec *, struct timespec *), usleep(unsigned); time_t time(time_t *); struct tm *localtime(const time_t *); size_t strftime(char *, size_t, const char *, const struct tm *);
#define CLOCK_REALTIME 0
#define CLOCK_MONOTONIC 1
#define CLOCK_PROCESS_CPUTIME_ID 2
#define CLOCK_THREAD_CPUTIME_ID 3
void *malloc(size_t), *calloc(size_t, size_t), *realloc(void *, size_t), *memalign(size_t, size_t); void free(void *), abort(void) __attribute__((noreturn)), exit(int) __attribute__((noreturn)); int posix_memalign(void **, size_t, size_t);
int abs(int), atoi(const char *); long labs(long); long long llabs(long long); long strtol(const char *, char **, int); unsigned long strtoul(const char *, char **, int); double atof(const char *); char *getenv(const char *); void qsort(void *, size_t, size_t, int (*)(const void *, const void *));
#define EXIT_FAILURE 1
#define EXIT_SUCCESS 0
void *memcpy(void *, const void *, size_t), *memmove(void *, const void *, size_t), *memset(void *, int, size_t); int memcmp(const void *, const void *, size_t), strcmp(const char *, const char *), strncmp(const char *, const char *, size_t); size_t strlen(const char *), strnlen(const char *, size_t); char *strcpy(char *, const char *), *strncpy(char *, const char *, size_t), *strcat(char *, const char *), *strncat(char *, const char *, size_t), *strstr(const char *, const char *), *strerror(int); void *memchr(const void *, int, size_t); char *strchr(const char *, int), *strrchr(const char *, int);
typedef struct __sFILE FILE; extern FILE *stdin, *stdout, *stderr;
int printf(const char *, ...), fprintf(FILE *, const char *, ...), snprintf(char *, size_t, const char *, ...), vsnprintf(char *, size_t, const char *, va_list), vfprintf(FILE *, const char *, va_list), sprintf(char *, const char *, ...), fclose(FILE *), fflush(FILE *), fseek(FILE *, long, int), fputs(const char *, FILE *), fputc(int, FILE *), puts(const char *); FILE *fopen(const char *, const char *); size_t fread(void *, size_t, size_t, FILE *), fwrite(const void *, size_t, size_t, FILE *); long ftell(FILE *);
#define SEEK_SET 0
#define SEEK_CUR 1
#define SEEK_END 2
#define EOF (-1)
double pow(double, double), log(double), exp(double), sqrt(double), floor(double), ceil(double), fabs(double), sin(double), cos(double), log2(double); float fabsf(float), powf(float, float), sqrtf(float), floorf(float); int isdigit(int), isspace(int), tolower(int), toupper(int);
int *__errno(void);
#define errno (*__errno())
#define ENOENT 2
#define EINTR 4
#define EIO 5
#define EAGAIN 11
#define ENOMEM 12
#define EINVAL 22
#define ERANGE 34
#define ENOPROTOOPT 92
#define ETIMEDOUT 110
#define ENOSYS 38
#define EBUSY 16
void __assert2(const char *, int, const char *, const char *) __attribute__((noreturn));
typedef long pthread_t; typedef struct { int p[10]; } pthread_mutex_t; typedef struct { int p[12]; } pthread_cond_t; typedef struct { unsigned f; void *b; size_t s, g; int p, q; char r[16]; } pthread_attr_t; typedef long pthread_mutexattr_t, pthread_condattr_t; typedef int pthread_once_t; typedef struct { unsigned c[4]; } sem_t; struct sched_param { int sched_priority; };
#define PTHREAD_MUTEX_INITIALIZER { { 0 } }
#define PTHREAD_COND_INITIALIZER { { 0 } }
#define PTHREAD_ONCE_INIT 0
#define PTHREAD_CREATE_DETACHED 1
#define PTHREAD_CREATE_JOINABLE 0
#define PTHREAD_SCOPE_SYSTEM 0
#define SCHED_FIFO 1
int pthread_create(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *), pthread_join(pthread_t, void **), pthread_attr_init(pthread_attr_t *), pthread_attr_destroy(pthread_attr_t *), pthread_attr_setstacksize(pthread_attr_t *, size_t), pthread_attr_setdetachstate(pthread_attr_t *, int), pthread_attr_setscope(pthread_attr_t *, int), pthread_attr_setschedpolicy(pthread_attr_t *, int), pthread_attr_setschedparam(pthread_attr_t *, const struct sched_param *), pthread_mutex_init(pthread_mutex_t *, const pthread_mutexattr_t *), pthread_mutex_destroy(pthread_mutex_t *), pthread_mutex_lock(pthread_mutex_t *), pthread_mutex_unlock(pthread_mutex_t *), pthread_cond_init(pthread_cond_t *, const pthread_condattr_t *), pthread_cond_destroy(pthread_cond_t *), pthread_cond_wait(pthread_cond_t *, pthread_mutex_t *), pthread_cond_timedwait(pthread_cond_t *, pthread_mutex_t *, const struct timespec *), pthread_cond_signal(pthread_cond_t *), pthread_cond_broadcast(pthread_cond_t *), pthread_once(pthread_once_t *, void (*)(void)), pthread_setname_np(pthread_t, const char *), pthread_equal(pthread_t, pthread_t), pthread_kill(pthread_t, int); pthread_t pthread_self(void); void pthread_exit(void *) __attribute__((noreturn));
int sem_init(sem_t *, int, unsigned), sem_destroy(sem_t *), sem_wait(sem_t *), sem_trywait(sem_t *), sem_post(sem_t *), sem_timedwait(sem_t *, const struct timespec *), sem_unlink(const char *), sem_close(sem_t *); sem_t *sem_open(const char *, int, ...);
#define SEM_FAILED ((sem_t *)0)
typedef struct { unsigned long b[16]; } cpu_set_t; int sched_getaffinity(pid_t, size_t, cpu_set_t *);
#define CPU_COUNT_S(n, s) __builtin_popcountl((s)->b[0])
#define CPU_COUNT(s) __builtin_popcountl((s)->b[0])
#define CPU_ZERO(s) memset((s), 0, sizeof(cpu_set_t))
#define CPU_ISSET(k, s) ((s)->b[0] >> (k) & 1)
unsigned long getauxval(unsigned long);
#define AT_HWCAP 16
#define AT_HWCAP2 26
long sysconf(int); int prctl(int, ...); long read(int, void *, size_t), write(int, const void *, size_t); int close(int), open(const char *, int, ...);
#define _SC_NPROCESSORS_CONF 0x60
#define _SC_NPROCESSORS_ONLN 0x61
#define PR_SET_NAME 15
#define O_CREAT 64
#define S_IRUSR 0400
#define S_IWUSR 0200
struct timeb { time_t time; unsigned short millitm; short timezone, dstflag; }; int ftime(struct timeb *);
int __android_log_print(int, const char *, const char *, ...);
#define PRId64 "ld"
#define PRIu64 "lu"
#define PRIx64 "lx"
#define PRIi64 "li"
#define PRIu8 "u"
#define PRIu32 "u"
#define PRId32 "d"
#define PRIX8 "X"
#ifdef __cplusplus
}
#endif
#endif
#undef assert
#ifdef NDEBUG
#define assert(x) ((void)0)
#else
#define assert(x) ((x) ? (void)0 : __assert2(__FILE__, __LINE__, "", #x))
#endif
#if !defined(__cplusplus) && !defined(static_assert)
#define static_assert _Static_assert
#endif
