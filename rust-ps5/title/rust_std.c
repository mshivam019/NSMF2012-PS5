// What Rust's standard library and the libc crate need that a PS5 title's modules do not
// export, or do differently. build.sh renames the references inside the Rust staticlib
// (renames.txt), so these functions serve Rust code only and never replace the libc that
// SDL and the OpenGL driver use.
//
// The console's C library and Rust 1.77's std both use the FreeBSD 11 layouts of stat and
// dirent; the assertions below hold the SDK's headers to the offsets in the libc crate.
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <pthread.h>
#include <stdarg.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/types.h>
#include <sys/uio.h>
#include <time.h>
#include <unistd.h>
#include <x86intrin.h>

#include <dirent.h>
#include <sys/cpuset.h>
#include <sys/param.h>
#include <sys/sysctl.h>
#include <sys/time.h>
#include <sys/umtx.h>
typedef struct dirent rs_dirent;

_Static_assert(__FreeBSD_version < 1200000, "the SDK moved to the 64-bit inode ABI");
_Static_assert(sizeof(struct stat) == 120, "stat size");
_Static_assert(offsetof(struct stat, st_ino) == 4, "st_ino");
_Static_assert(offsetof(struct stat, st_mode) == 8, "st_mode");
_Static_assert(offsetof(struct stat, st_nlink) == 10, "st_nlink");
_Static_assert(offsetof(struct stat, st_atim) == 24, "st_atim");
_Static_assert(offsetof(struct stat, st_mtim) == 40, "st_mtim");
_Static_assert(offsetof(struct stat, st_size) == 72, "st_size");
_Static_assert(offsetof(struct stat, st_blksize) == 88, "st_blksize");
_Static_assert(offsetof(struct stat, st_birthtim) == 104, "st_birthtim");
_Static_assert(sizeof(struct _umtx_time) == 24, "_umtx_time size");
_Static_assert(offsetof(struct _umtx_time, _flags) == 16, "_umtx_time._flags");
_Static_assert(offsetof(struct _umtx_time, _clockid) == 20, "_umtx_time._clockid");
_Static_assert(UMTX_OP_WAIT_UINT_PRIVATE == 15 && UMTX_OP_WAKE_PRIVATE == 16, "umtx operations");
_Static_assert(sizeof(cpuset_t) == 32, "cpuset_t size");
_Static_assert(sizeof(pthread_attr_t) == 8 && sizeof(pthread_key_t) == 4, "pthread types");
_Static_assert(sizeof(rs_dirent) == 264, "dirent size");
_Static_assert(offsetof(rs_dirent, d_fileno) == 0, "d_fileno");
_Static_assert(offsetof(rs_dirent, d_reclen) == 4, "d_reclen");
_Static_assert(offsetof(rs_dirent, d_type) == 6, "d_type");
_Static_assert(offsetof(rs_dirent, d_namlen) == 7, "d_namlen");
_Static_assert(offsetof(rs_dirent, d_name) == 8, "d_name");

int rs_stdio_fd = -1; // the title's log

// Reports an unexpected refusal by the console and keeps errno.
static void note(const char *call, const char *detail, long number) {
    int error = errno;
    char line[PATH_MAX + 128];
    int length = snprintf(line, sizeof(line), "rust_std: %s(%s, %#lx) failed with errno %d\n", call,
                          detail, (unsigned long)number, error);
    if (rs_stdio_fd >= 0 && length > 0)
        (void)write(rs_stdio_fd, line, (size_t)length < sizeof(line) ? (size_t)length : sizeof(line) - 1);
    errno = error;
}

static int fail(int error) {
    errno = error;
    return -1;
}

// ---- working directory -------------------------------------------------------
// getcwd is listed by the SDK but resolves to an unmapped address on the console, and
// whether a title may chdir is not established. The directory is therefore kept here and
// every path-taking call resolves relative names against it.
static char cwd[PATH_MAX] = "/app0";
static pthread_mutex_t cwd_lock = PTHREAD_MUTEX_INITIALIZER;

// Absolute form of `path` without ".", ".." and repeated slashes.
static int normalize(const char *base, const char *path, char out[PATH_MAX]) {
    size_t n = 0;
    out[0] = 0;
    const char *parts[2] = {path[0] == '/' ? "" : base, path};
    for (int i = 0; i < 2; i++) {
        for (const char *p = parts[i]; *p;) {
            size_t length = strcspn(p, "/");
            if (length == 2 && p[0] == '.' && p[1] == '.') {
                while (n > 0 && out[--n] != '/') {
                }
                out[n] = 0;
            } else if (length > 0 && !(length == 1 && p[0] == '.')) {
                if (n + length + 2 > PATH_MAX)
                    return fail(ENAMETOOLONG);
                out[n++] = '/';
                memcpy(out + n, p, length);
                n += length;
                out[n] = 0;
            }
            p += length;
            p += *p == '/';
        }
    }
    if (n == 0)
        memcpy(out, "/", 2);
    return 0;
}

static const char *resolve(const char *path, char buffer[PATH_MAX]) {
    if (path[0] == '/')
        return path;
    if (path[0] == 0) {
        errno = ENOENT;
        return NULL;
    }
    pthread_mutex_lock(&cwd_lock);
    int result = normalize(cwd, path, buffer);
    pthread_mutex_unlock(&cwd_lock);
    return result == 0 ? buffer : NULL;
}

int rs_chdir(const char *path) {
    char buffer[PATH_MAX], target[PATH_MAX];
    struct stat info;
    const char *full = resolve(path, buffer);
    if (full == NULL || normalize("", full, target) != 0 || stat(target, &info) != 0)
        return -1;
    if (!S_ISDIR(info.st_mode))
        return fail(ENOTDIR);
    pthread_mutex_lock(&cwd_lock);
    strcpy(cwd, target);
    pthread_mutex_unlock(&cwd_lock);
    return 0;
}

char *rs_getcwd(char *out, size_t size) {
    pthread_mutex_lock(&cwd_lock);
    size_t length = strlen(cwd) + 1;
    int fits = length <= size;
    if (fits)
        memcpy(out, cwd, length);
    pthread_mutex_unlock(&cwd_lock);
    if (fits)
        return out;
    errno = ERANGE;
    return NULL;
}

// A title's file systems have no symbolic links to follow. Rust passes no buffer and
// frees the result.
char *rs_realpath(const char *path, char *out) {
    char buffer[PATH_MAX], target[PATH_MAX];
    struct stat info;
    const char *full = resolve(path, buffer);
    if (full == NULL || normalize("", full, target) != 0 || stat(target, &info) != 0)
        return NULL;
    if (out == NULL && (out = malloc(PATH_MAX)) == NULL)
        return NULL;
    return strcpy(out, target);
}

#define WITH_PATH(call)                                                                            \
    char buffer[PATH_MAX];                                                                         \
    const char *full = resolve(path, buffer);                                                      \
    return full == NULL ? -1 : (call)

int rs_open(const char *path, int flags, ...) {
    va_list args;
    va_start(args, flags);
    int mode = va_arg(args, int);
    va_end(args);
    WITH_PATH(open(full, flags, mode & 07777));
}
int rs_stat(const char *path, struct stat *out) { WITH_PATH(stat(full, out)); }
int rs_lstat(const char *path, struct stat *out) { WITH_PATH(lstat(full, out)); }
int rs_mkdir(const char *path, mode_t mode) { WITH_PATH(mkdir(full, mode)); }
int rs_rmdir(const char *path) { WITH_PATH(rmdir(full)); }
int rs_unlink(const char *path) { WITH_PATH(unlink(full)); }
int rs_chmod(const char *path, mode_t mode) { WITH_PATH(chmod(full, mode)); }
int rs_rename(const char *path, const char *to) {
    char to_buffer[PATH_MAX];
    const char *target = resolve(to, to_buffer);
    if (target == NULL)
        return -1;
    WITH_PATH(rename(full, target));
}

// ---- directories -------------------------------------------------------------
// readdir_r, openat and unlinkat are not exported. remove_dir_all needs the latter two
// relative to a directory it opened, so those descriptors remember their path.
typedef struct {
    int fd;
    int finished;
    int reader; // which of `readers` works on this file system
    size_t at, end;
    char data[65536];
} rs_dir;

static struct {
    int fd;
    char *path;
} open_dirs[64];
static pthread_mutex_t open_dirs_lock = PTHREAD_MUTEX_INITIALIZER;

// Path of `name` relative to directory `fd`, without following anything.
static int path_at(int fd, const char *name, char out[PATH_MAX]) {
    if (fd == AT_FDCWD || name[0] == '/') {
        char buffer[PATH_MAX];
        const char *full = resolve(name, buffer);
        return full == NULL ? -1 : normalize("", full, out);
    }
    int result = fail(EBADF);
    pthread_mutex_lock(&open_dirs_lock);
    for (size_t i = 0; i < 64; i++)
        if (open_dirs[i].path != NULL && open_dirs[i].fd == fd)
            result = normalize(open_dirs[i].path, name, out);
    pthread_mutex_unlock(&open_dirs_lock);
    return result;
}

static int remember_dir(int fd, const char *path) {
    int slot = -1;
    pthread_mutex_lock(&open_dirs_lock);
    for (int i = 0; i < 64; i++) {
        if (open_dirs[i].path != NULL && open_dirs[i].fd == fd) {
            free(open_dirs[i].path);
            open_dirs[i].path = NULL;
        }
        if (open_dirs[i].path == NULL && slot < 0)
            slot = i;
    }
    char *copy = path != NULL && slot >= 0 ? strdup(path) : NULL;
    if (copy != NULL) {
        open_dirs[slot].fd = fd;
        open_dirs[slot].path = copy;
    }
    pthread_mutex_unlock(&open_dirs_lock);
    return copy != NULL;
}

int rs_openat(int dir, const char *path, int flags, ...) {
    va_list args;
    va_start(args, flags);
    int mode = va_arg(args, int);
    va_end(args);
    char full[PATH_MAX];
    if (path_at(dir, path, full) != 0)
        return -1;
    int fd = open(full, flags, mode & 07777);
    if (fd >= 0 && (flags & O_DIRECTORY) && !remember_dir(fd, full)) {
        close(fd);
        return fail(EMFILE);
    }
    return fd;
}

int rs_unlinkat(int dir, const char *path, int flags) {
    char full[PATH_MAX];
    if (path_at(dir, path, full) != 0)
        return -1;
    return flags & AT_REMOVEDIR ? rmdir(full) : unlink(full);
}

// /download0 has refused to be listed with EPERM where /app0 allowed the same calls, so the
// ways to read a directory are tried in turn.
static int read_getdents(int fd, char *data, int size) { return getdents(fd, data, size); }
static int read_getdents_block(int fd, char *data, int size) {
    struct stat info;
    if (fstat(fd, &info) != 0)
        return -1;
    return getdents(fd, data, info.st_blksize > 0 && info.st_blksize < size ? info.st_blksize : size);
}
static int read_getdirentries(int fd, char *data, int size) {
    // No title built here has called this one; a missing import would not lie near getdents.
    int64_t distance = (int64_t)(intptr_t)getdirentries - (int64_t)(intptr_t)getdents;
    if (distance > 0x100000 || distance < -0x100000)
        return fail(ENOSYS);
    long base = 0;
    return getdirentries(fd, data, size, &base);
}
static int read_plain(int fd, char *data, int size) { return (int)read(fd, data, (size_t)size); }

static const struct {
    const char *name;
    int (*read)(int, char *, int);
} readers[] = {{"getdents", read_getdents},
               {"getdents, block size", read_getdents_block},
               {"read", read_plain},
               {"getdirentries", read_getdirentries}};
enum { READERS = sizeof(readers) / sizeof(readers[0]) };

static int read_entries(rs_dir *dir) {
    int first_error = 0;
    for (;; dir->reader++) {
        int count = readers[dir->reader].read(dir->fd, dir->data, sizeof(dir->data));
        if (count >= 0) {
            if (first_error != 0)
                note("directory readable with", readers[dir->reader].name, dir->fd);
            return count;
        }
        note(readers[dir->reader].name, "directory", dir->fd);
        if (first_error == 0)
            first_error = errno;
        if (dir->reader == READERS - 1)
            return fail(first_error);
    }
}

rs_dir *rs_fdopendir(int fd) {
    rs_dir *dir = malloc(sizeof(*dir));
    if (dir == NULL)
        return NULL;
    dir->fd = fd;
    dir->finished = dir->reader = 0;
    dir->at = dir->end = 0;
    return dir;
}

rs_dir *rs_opendir(const char *path) {
    static const int flags[] = {O_RDONLY | O_DIRECTORY | O_CLOEXEC, O_RDONLY | O_DIRECTORY, O_RDONLY};
    int fd = -1;
    for (int i = 0; i < 3 && fd < 0; i++) {
        fd = rs_open(path, flags[i], 0);
        if (fd < 0 && errno != EPERM && errno != EACCES)
            return NULL;
        if (fd < 0)
            note("open directory", path, flags[i]);
    }
    if (fd < 0)
        return NULL;
    rs_dir *dir = rs_fdopendir(fd);
    if (dir == NULL)
        close(fd);
    return dir;
}

int rs_closedir(rs_dir *dir) {
    int fd = dir->fd;
    free(dir);
    remember_dir(fd, NULL);
    return close(fd);
}

// Returns the error number, as readdir_r does.
int rs_readdir_r(rs_dir *dir, rs_dirent *entry, rs_dirent **result) {
    *result = NULL;
    while (!dir->finished) {
        if (dir->at >= dir->end) {
            int count = read_entries(dir);
            if (count <= 0) {
                dir->finished = 1;
                return count == 0 ? 0 : errno;
            }
            dir->at = 0;
            dir->end = (size_t)count;
        }
        const char *record = dir->data + dir->at;
        size_t left = dir->end - dir->at, header = offsetof(rs_dirent, d_name);
        if (left < header)
            break;
        memcpy(entry, record, header);
        if (entry->d_reclen < header + entry->d_namlen || entry->d_reclen > left)
            break;
        dir->at += entry->d_reclen;
        if (entry->d_fileno == 0) // deleted entry
            continue;
        memcpy(entry->d_name, record + header, entry->d_namlen);
        entry->d_name[entry->d_namlen] = 0;
        *result = entry;
        return 0;
    }
    if (dir->finished)
        return 0;
    dir->finished = 1;
    return EIO;
}

// ---- descriptors -------------------------------------------------------------
// The console refuses F_DUPFD_CLOEXEC (File::try_clone).
int rs_fcntl(int fd, int command, ...) {
    va_list args;
    va_start(args, command);
    long argument = va_arg(args, long);
    va_end(args);
    if (command != F_DUPFD_CLOEXEC)
        return fcntl(fd, command, argument);
    int copy = fcntl(fd, F_DUPFD, argument);
    if (copy >= 0)
        fcntl(copy, F_SETFD, FD_CLOEXEC);
    return copy;
}

// fs::copy passes the whole st_mode; the console rejects the file type bits. A title's
// storage has no other users, so a mode it will not take is reported and otherwise ignored.
int rs_fchmod(int fd, mode_t mode) {
    int result = fchmod(fd, mode & 07777);
    if (result != 0 && (errno == EPERM || errno == EINVAL)) {
        note("fchmod", "file", mode);
        return 0;
    }
    return result;
}

// Standard output and error go nowhere on the console and cannot be redirected with dup2:
// println!, eprintln! and panic messages go to the title's log instead.
ssize_t rs_write(int fd, const void *data, size_t size) {
    if ((fd == STDOUT_FILENO || fd == STDERR_FILENO) && rs_stdio_fd >= 0)
        fd = rs_stdio_fd;
    return write(fd, data, size);
}

// A short count is allowed, so the first buffer that holds anything is enough.
ssize_t rs_writev(int fd, const struct iovec *parts, int count) {
    while (count > 1 && parts->iov_len == 0)
        parts++, count--;
    return count < 1 ? 0 : rs_write(fd, parts->iov_base, parts->iov_len);
}

ssize_t rs_readv(int fd, const struct iovec *parts, int count) {
    while (count > 1 && parts->iov_len == 0)
        parts++, count--;
    return count < 1 ? 0 : read(fd, parts->iov_base, parts->iov_len);
}

// ---- time --------------------------------------------------------------------
static pthread_mutex_t time_lock = PTHREAD_MUTEX_INITIALIZER;

static struct tm *copy_tm(struct tm *(*convert)(const time_t *), const time_t *when, struct tm *out) {
    pthread_mutex_lock(&time_lock);
    struct tm *shared = convert(when);
    if (shared != NULL)
        *out = *shared;
    pthread_mutex_unlock(&time_lock);
    return shared != NULL ? out : NULL;
}
struct tm *rs_gmtime_r(const time_t *when, struct tm *out) { return copy_tm(gmtime, when, out); }
struct tm *rs_localtime_r(const time_t *when, struct tm *out) { return copy_tm(localtime, when, out); }

int rs_futimens(int fd, const struct timespec times[2]) {
    struct stat info;
    struct timespec now;
    struct timeval values[2];
    if (fstat(fd, &info) != 0 || clock_gettime(CLOCK_REALTIME, &now) != 0)
        return -1;
    const struct timespec old[2] = {info.st_atim, info.st_mtim};
    for (int i = 0; i < 2; i++) {
        struct timespec value = times == NULL || times[i].tv_nsec == UTIME_NOW ? now
                                : times[i].tv_nsec == UTIME_OMIT               ? old[i]
                                                                               : times[i];
        values[i].tv_sec = value.tv_sec;
        values[i].tv_usec = value.tv_nsec / 1000;
    }
    return futimes(fd, values);
}

// ---- random numbers ----------------------------------------------------------
// Seeds HashMap and the engine's generator; not for secrets once the kernel refuses.
const char *rs_random_source = "unused";

static int kernel_random(uint8_t *out, size_t size) {
    int name[2] = {CTL_KERN, KERN_ARND};
    for (size_t at = 0; at < size;) {
        size_t part = size - at < 256 ? size - at : 256, got = part;
        if (sysctl(name, 2, out + at, &got, NULL, 0) != 0 || got == 0)
            break;
        at += got;
        if (at == size) {
            rs_random_source = "kern.arandom";
            return 1;
        }
    }
    int fd = open("/dev/urandom", O_RDONLY);
    if (fd < 0)
        return 0;
    size_t at = 0;
    for (ssize_t got; at < size && (got = read(fd, out + at, size - at)) > 0;)
        at += (size_t)got;
    close(fd);
    if (at < size)
        return 0;
    rs_random_source = "/dev/urandom";
    return 1;
}

ssize_t rs_getrandom(void *data, size_t size, unsigned flags) {
    (void)flags;
    if (size == 0 || kernel_random(data, size))
        return (ssize_t)size;
    static uint64_t counter;
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    uint64_t seed = __rdtsc() ^ ((uint64_t)now.tv_nsec << 32) ^ (uint64_t)now.tv_sec ^
                    (uint64_t)(uintptr_t)&now;
    for (size_t at = 0; at < size;) { // SplitMix64
        uint64_t z = seed + 0x9e3779b97f4a7c15u * __atomic_add_fetch(&counter, 1, __ATOMIC_RELAXED);
        z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
        z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
        z ^= z >> 31;
        size_t part = size - at < 8 ? size - at : 8;
        memcpy((char *)data + at, &z, part);
        at += part;
    }
    rs_random_source = "clock";
    return (ssize_t)size;
}

int rs_getentropy(void *data, size_t size) {
    return rs_getrandom(data, size, 0) < 0 ? -1 : 0;
}

// ---- threads -----------------------------------------------------------------
// A PS5 thread starts with denormal numbers flushed to zero; Rust code expects IEEE rules.
struct start {
    void *(*run)(void *);
    void *argument;
};

static void *start_thread(void *raw) {
    struct start start = *(struct start *)raw;
    free(raw);
    _mm_setcsr(0x1f80);
    return start.run(start.argument);
}

int rs_pthread_create(pthread_t *thread, const pthread_attr_t *attributes, void *(*run)(void *),
                      void *argument) {
    struct start *start = malloc(sizeof(*start));
    if (start == NULL)
        return EAGAIN;
    *start = (struct start){run, argument};
    int result = pthread_create(thread, attributes, start_thread, start);
    if (result != 0)
        free(start);
    return result;
}

// std only uses the stack bounds to word its stack overflow message, and it takes a
// failure as "unknown".
int rs_pthread_attr_get_np(pthread_t thread, pthread_attr_t *out) {
    (void)thread, (void)out;
    return ENOSYS;
}

// A title's threads may run on CPUs 0 to 12, but the console rejects FreeBSD's set size and
// sysconf counts 16.
int rs_cpuset_getaffinity(int level, int which, int64_t id, size_t size, void *set) {
    (void)level, (void)which, (void)id;
    const uint64_t cpus = 0x1fff;
    if (size < sizeof(cpus))
        return fail(ERANGE);
    memset(set, 0, size);
    memcpy(set, &cpus, sizeof(cpus));
    return 0;
}

// ---- the rest ----------------------------------------------------------------
static char *no_environment[1];
char **rs_environ = no_environment; // env::vars() is empty; env::var() uses getenv

float rs_floorf(float x) { return _mm_cvtss_f32(_mm_floor_ss(_mm_set_ss(x), _mm_set_ss(x))); }
float rs_ceilf(float x) { return _mm_cvtss_f32(_mm_ceil_ss(_mm_set_ss(x), _mm_set_ss(x))); }
double rs_floor(double x) { return _mm_cvtsd_f64(_mm_floor_sd(_mm_set_sd(x), _mm_set_sd(x))); }
double rs_ceil(double x) { return _mm_cvtsd_f64(_mm_ceil_sd(_mm_set_sd(x), _mm_set_sd(x))); }

const char *rs_gai_strerror(int code) {
    (void)code;
    return "name resolution is not available";
}
void rs_freeaddrinfo(void *list) { (void)list; }

// Processes, links, owners and most socket calls: nothing a title may do.
int rs_unavailable(void) { return fail(ENOSYS); }
