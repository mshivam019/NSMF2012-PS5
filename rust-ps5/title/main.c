// Entry point of the PS5 title: prepares the process, runs the Rust staticlib and closes.
#include <fcntl.h>
#include <pthread.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>
#include <xmmintrin.h>

typedef int download(const char *url, int (*chunk)(void *user, const void *data, size_t size), void *user);

int gm8_run(const char *game_path, const char *save_dir, download *get);
download title_download;
int sceSystemServiceLoadExec(const char *path, const char *const *arguments);
int sceKernelUsleep(unsigned microseconds);

extern int rs_stdio_fd;
extern const char *rs_random_source;

static void say(const char *format, ...) {
    char line[512];
    va_list args;
    va_start(args, format);
    int length = vsnprintf(line, sizeof(line) - 1, format, args);
    va_end(args);
    if (length < 0 || rs_stdio_fd < 0)
        return;
    if (length > (int)sizeof(line) - 2)
        length = sizeof(line) - 2;
    line[length++] = '\n';
    (void)write(rs_stdio_fd, line, (size_t)length);
    fsync(rs_stdio_fd);
}

int main(void) {
    rs_stdio_fd = open(SAVE_DIR "/title.log", O_WRONLY | O_CREAT | O_TRUNC | O_APPEND, 0644);
    say("main: started, mxcsr %#x", _mm_getcsr());
    // The OpenGL driver reports through C's streams, on stdout several times per frame. A write
    // takes about 3 ms, so stdout only reaches the file in large pieces.
    FILE *const streams[] = {stdout, stderr};
    for (int i = 0; i < 2; i++) {
        FILE *stream = freopen(SAVE_DIR "/title.log", "a", streams[i]);
        if (stream != NULL)
            setvbuf(stream, NULL, i == 0 ? _IOFBF : _IONBF, i == 0 ? 64 * 1024 : 0);
    }
    _mm_setcsr(0x1f80); // the console starts with denormal numbers flushed to zero
    mkdir(SAVE_DIR "/tmp", 0755);
    setenv("TMPDIR", SAVE_DIR "/tmp", 1);
    say("main: gm8_run(\"%s\", \"%s\")", GAME_PATH, SAVE_DIR);
    int status = gm8_run(GAME_PATH, SAVE_DIR, title_download);
    say("main: gm8_run returned %d, random numbers from %s", status, rs_random_source);
    return status;
}

// Called by the startup code after main. Leaving the process with exit() makes the console
// report a crash, so the shell is asked to close the title; it does so a little later.
void catchReturnFromMain(int status) {
    say("main: closing, status %d", status);
    fflush(NULL);
    sceSystemServiceLoadExec("exit", NULL);
    for (;;)
        sceKernelUsleep(100000);
}

// Threads get 64 KiB of stack unless they ask for more, which SDL's audio thread, and so
// the audio callback, does not.
int __real_pthread_create(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *);

int __wrap_pthread_create(pthread_t *thread, const pthread_attr_t *given, void *(*run)(void *),
                          void *argument) {
    const size_t minimum = 1024 * 1024;
    size_t size = 0;
    if (given != NULL) {
        pthread_attr_t shared = *given; // a handle: the caller's attributes
        pthread_attr_getstacksize(&shared, &size);
        if (size >= minimum)
            return __real_pthread_create(thread, given, run, argument);
        pthread_attr_setstacksize(&shared, minimum);
        int result = __real_pthread_create(thread, given, run, argument);
        pthread_attr_setstacksize(&shared, size);
        return result;
    }
    pthread_attr_t attributes;
    int result = pthread_attr_init(&attributes);
    if (result != 0)
        return result;
    pthread_attr_setstacksize(&attributes, minimum);
    result = __real_pthread_create(thread, &attributes, run, argument);
    pthread_attr_destroy(&attributes);
    return result;
}
