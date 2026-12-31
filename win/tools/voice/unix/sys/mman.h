#pragma once
#include "../unistd.h"

#define PROT_READ 1
#define MAP_PRIVATE 2
#define MAP_FAILED ((void *)-1)

static inline void *mmap(void *, size_t n, int, int, int fd, long long off) {
    if (n == 0) {
        errno = EINVAL;
        return MAP_FAILED;
    }
    HANDLE m = CreateFileMappingW((HANDLE)_get_osfhandle(fd), nullptr, PAGE_READONLY, 0, 0, nullptr);
    void *p = m ? MapViewOfFile(m, FILE_MAP_READ, (DWORD)((unsigned long long)off >> 32), (DWORD)off, n) : nullptr;
    if (m) CloseHandle(m);
    if (p) return p;
    errno = EACCES;
    return MAP_FAILED;
}

static inline int munmap(void *p, size_t) { return UnmapViewOfFile(p) ? 0 : -1; }
