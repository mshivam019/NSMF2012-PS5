// C library gaps of a title that SDL, the OpenGL driver and libc++ meet at link time.
#include <errno.h>
#include <limits.h>
#include <locale.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <strings.h>

int64_t sceKernelGetDirectMemorySize(void);
int sceKernelAllocateDirectMemory(int64_t from, int64_t to, size_t size, size_t align, int type,
                                  int64_t *start);
int sceKernelMapDirectMemory(void **address, size_t size, int protection, int flags, int64_t start,
                             size_t align);

// Memory for app_heap.c, readable and writable by CPU and GPU like the driver's own.
void *title_map_heap(size_t size) {
    const size_t align = 0x200000;
    int64_t start = 0;
    void *base = NULL;
    if (sceKernelAllocateDirectMemory(0, sceKernelGetDirectMemorySize(), size, align, 12, &start) != 0 ||
        sceKernelMapDirectMemory(&base, size, 0x33, 0, start, align) != 0)
        return NULL;
    return base;
}

// The console's own has an empty decimal point.
struct lconv *__wrap_localeconv(void) {
    static struct lconv c = {
        .decimal_point = ".", .thousands_sep = "", .grouping = "", .int_curr_symbol = "",
        .currency_symbol = "", .mon_decimal_point = "", .mon_thousands_sep = "", .mon_grouping = "",
        .positive_sign = "", .negative_sign = "", .int_frac_digits = CHAR_MAX, .frac_digits = CHAR_MAX,
        .p_cs_precedes = CHAR_MAX, .p_sep_by_space = CHAR_MAX, .n_cs_precedes = CHAR_MAX,
        .n_sep_by_space = CHAR_MAX, .p_sign_posn = CHAR_MAX, .n_sign_posn = CHAR_MAX,
    };
    return &c;
}

_Noreturn void __assert(const char *function, const char *file, int line, const char *text) {
    fprintf(stderr, "%s:%d: %s: assertion failed: %s\n", file, line, function, text);
    fflush(stderr);
    abort();
}

// The initialiser of a C++ thread-local that has none.
void glapi_context_init(void) __asm__("_ZTH23_mesa_glapi_tls_Context");
void glapi_context_init(void) {}

char *strcasestr(const char *text, const char *wanted) {
    size_t length = strlen(wanted);
    for (;; text++) {
        if (strncasecmp(text, wanted, length) == 0)
            return (char *)text;
        if (*text == 0)
            return NULL;
    }
}

int isatty(int fd) {
    (void)fd;
    errno = ENOTTY;
    return 0;
}

// The driver's debugging aids: temporary files, a disassembler process and the system log.
int mkstemp(char *name) {
    (void)name;
    errno = ENOSYS;
    return -1;
}
int mkstemps(char *name, int suffix) {
    (void)suffix;
    return mkstemp(name);
}
FILE *popen(const char *command, const char *mode) {
    (void)command, (void)mode;
    errno = ENOSYS;
    return NULL;
}
int pclose(FILE *stream) {
    (void)stream;
    errno = ENOSYS;
    return -1;
}
void openlog(const char *name, int options, int facility) { (void)name, (void)options, (void)facility; }
