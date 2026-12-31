// Which library an address is in, asked for messages alone: nothing says so.
#pragma once
typedef struct {
    const char *dli_fname;
    void *dli_fbase;
    const char *dli_sname;
    void *dli_saddr;
} Dl_info;
static inline int dladdr(const void *, Dl_info *) { return 0; }
