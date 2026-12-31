// The few Unix calls the recognizers read their files by, for Windows. A path is UTF-8, as everywhere in them.
#pragma once
#ifndef NOMINMAX
#define NOMINMAX
#endif
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#undef ERROR
#include <errno.h>
#include <fcntl.h>
#include <io.h>
#include <stdint.h>
#include <sys/stat.h>
#include <sys/types.h>

// before open is a macro
#include <fstream>
#include <string>

typedef intptr_t ssize_t;
// the C library's has 32 bits: a pack's file may be larger
#define off_t long long
#define O_CLOEXEC (_O_NOINHERIT | _O_BINARY)
// what an offset of a mapping is a multiple of
#define _SC_PAGESIZE 1

static inline long sysconf(int) {
    SYSTEM_INFO i;
    GetSystemInfo(&i);
    return (long)i.dwAllocationGranularity;
}

// the C library's reads the path in the system's old code page
static inline int open_utf8(const char *path, int flags) {
    int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, nullptr, 0);
    if (n <= 0) {
        errno = EINVAL;
        return -1;
    }
    std::wstring wide(n, L'\0');
    MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, wide.data(), n);
    return _wopen(wide.c_str(), flags);
}
#define open(path, flags) open_utf8(path, flags)

static inline ssize_t pread(int fd, void *buf, size_t n, long long off) {
    OVERLAPPED at{};
    at.Offset = (DWORD)off;
    at.OffsetHigh = (DWORD)(off >> 32);
    DWORD got = 0;
    if (n > (1u << 30)) n = 1u << 30;
    if (ReadFile((HANDLE)_get_osfhandle(fd), buf, (DWORD)n, &got, &at)) return (ssize_t)got;
    if (GetLastError() == ERROR_HANDLE_EOF) return 0;
    // one that reads on after EINTR would find an old one
    errno = EIO;
    return -1;
}
