// Downloads with the console's own HTTPS. Its modules are plain imports: a title can't load them by path.
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    const char *data;
    size_t size;
} ssl_data;

int sceNetInit(void);
int sceNetPoolCreate(const char *name, int size, int flags);
int sceNetPoolDestroy(int pool);
int sceSslInit(size_t pool_size);
int sceSslTerm(int ssl);
int sceSslLoadCert(int ssl, int count, const ssl_data *const *authorities, const ssl_data *own,
                   const ssl_data *key);
int sceSslUnloadCert(int ssl);
int sceHttpInit(int net_pool, int ssl, size_t pool_size);
int sceHttpTerm(int http);
int sceHttpCreateTemplate(int http, const char *agent, int version, int proxy);
int sceHttpDeleteTemplate(int id);
int sceHttpSetAutoRedirect(int id, int on);
int sceHttpSetResponseHeaderMaxSize(int id, size_t size);
int sceHttpSetResolveTimeOut(int id, uint32_t microseconds);
int sceHttpSetConnectTimeOut(int id, uint32_t microseconds);
int sceHttpSetSendTimeOut(int id, uint32_t microseconds);
int sceHttpSetRecvTimeOut(int id, uint32_t microseconds);
int sceHttpCreateConnectionWithURL(int id, const char *url, int keep_alive);
int sceHttpDeleteConnection(int connection);
int sceHttpCreateRequestWithURL(int connection, int method, const char *url, uint64_t length);
int sceHttpDeleteRequest(int request);
int sceHttpSendRequest(int request, const void *data, size_t size);
int sceHttpGetStatusCode(int request, int *status);
int sceHttpReadData(int request, void *data, size_t size);

extern const char *const title_certificates[];

enum { HTTP_1_1 = 2, GET = 0, OK = 200, READ_SIZE = 64 * 1024, TIMEOUT = 30 * 1000 * 1000 };

// The title's log is stderr. Gives back the result.
static int check(const char *call, int result) {
    if (result < 0)
        fprintf(stderr, "https: %s failed with %#x\n", call, (unsigned)result);
    return result;
}

static int receive(int request, int (*chunk)(void *, const void *, size_t), void *user) {
    char *buffer = malloc(READ_SIZE);
    if (buffer == NULL)
        return -1;
    int size;
    while ((size = check("sceHttpReadData", sceHttpReadData(request, buffer, READ_SIZE))) > 0)
        if (chunk(user, buffer, (size_t)size) != 0)
            break;
    free(buffer);
    return size < 0 ? size : 0;
}

// Gives what is at `url` to `chunk`, piece by piece, until that returns something other than 0.
// Returns 0, the server's answer if it isn't 200, or the console's error, which is negative.
int title_download(const char *url, int (*chunk)(void *user, const void *data, size_t size), void *user) {
    enum { MOST = 16 };
    ssl_data certificates[MOST];
    const ssl_data *list[MOST];
    int count = 0;
    for (; title_certificates[count] != NULL && count < MOST; count++) {
        certificates[count] = (ssl_data){title_certificates[count], strlen(title_certificates[count])};
        list[count] = &certificates[count];
    }

    int ssl = -1, trusted = -1, http = -1, settings = -1, connection = -1, request = -1, status = 0;
    check("sceNetInit", sceNetInit());
    int result = check("sceNetPoolCreate", sceNetPoolCreate("download", 512 * 1024, 0));
    const int pool = result;
    if (result >= 0)
        result = ssl = check("sceSslInit", sceSslInit(384 * 1024));
    // The console only trusts its own list while the title is in its sandbox, which some loaders open
    if (result >= 0)
        trusted = check("sceSslLoadCert", sceSslLoadCert(ssl, count, list, NULL, NULL));
    if (result >= 0)
        result = http = check("sceHttpInit", sceHttpInit(pool, ssl, 256 * 1024));
    if (result >= 0)
        result = settings = check("sceHttpCreateTemplate", sceHttpCreateTemplate(http, "NSMF2012-PS5", HTTP_1_1, 1));
    if (result >= 0)
        result = check("sceHttpSetAutoRedirect", sceHttpSetAutoRedirect(settings, 1));
    // GitHub's redirect has more than the 5000 bytes of headers that are allowed otherwise
    if (result >= 0)
        result = check("sceHttpSetResponseHeaderMaxSize", sceHttpSetResponseHeaderMaxSize(settings, 32 * 1024));
    if (result >= 0) {
        check("sceHttpSetResolveTimeOut", sceHttpSetResolveTimeOut(settings, TIMEOUT));
        check("sceHttpSetConnectTimeOut", sceHttpSetConnectTimeOut(settings, TIMEOUT));
        check("sceHttpSetSendTimeOut", sceHttpSetSendTimeOut(settings, TIMEOUT));
        check("sceHttpSetRecvTimeOut", sceHttpSetRecvTimeOut(settings, TIMEOUT));
        result = connection = check("sceHttpCreateConnectionWithURL", sceHttpCreateConnectionWithURL(settings, url, 1));
    }
    if (result >= 0)
        result = request = check("sceHttpCreateRequestWithURL", sceHttpCreateRequestWithURL(connection, GET, url, 0));
    if (result >= 0)
        result = check("sceHttpSendRequest", sceHttpSendRequest(request, NULL, 0));
    if (result >= 0)
        result = check("sceHttpGetStatusCode", sceHttpGetStatusCode(request, &status));
    if (result >= 0)
        result = status == OK ? receive(request, chunk, user) : status;

    if (request >= 0)
        sceHttpDeleteRequest(request);
    if (connection >= 0)
        sceHttpDeleteConnection(connection);
    if (settings >= 0)
        sceHttpDeleteTemplate(settings);
    if (http >= 0)
        sceHttpTerm(http);
    if (trusted >= 0)
        sceSslUnloadCert(ssl);
    if (ssl >= 0)
        sceSslTerm(ssl);
    if (pool >= 0)
        sceNetPoolDestroy(pool);
    return result;
}
