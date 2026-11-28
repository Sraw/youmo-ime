/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <errno.h>
#include <unistd.h>
#if defined(__linux__)
#include <sched.h>
#endif

#include <atomic>
#include <thread>
#include <vector>

#include "fa-impl.h"

namespace fa {

bool pread_full(int fd, void *buf, size_t sz, uint64_t off) {
    auto *p = static_cast<char *>(buf);
    for (size_t got = 0; got < sz;) {
        ssize_t r = pread(fd, p + got, sz - got, (off_t)(off + got));
        if (r < 0 && errno == EINTR) continue;
        if (r <= 0) return false;
        got += (size_t)r;
    }
    return true;
}

bool parallel_for(int64_t n, int nth, uint64_t cpumask, const std::function<bool(int64_t, int)> &job) {
    std::atomic<bool> good{true};
    std::atomic<int64_t> next{0};
    // a throw out of a thread's body ends the process
    auto run = [&](int w) noexcept {
        try {
            for (int64_t i; good && (i = next++) < n;)
                if (!job(i, w)) good = false;
        } catch (...) {
            good = false;
        }
    };
    std::vector<std::thread> pool;
    try {
        pool.reserve(std::max(nth, 1) - 1);
        for (int w = 1; w < nth; w++)
            pool.emplace_back([&run, w, cpumask] {
#if defined(__linux__)
                if (cpumask) {
                    cpu_set_t s;
                    CPU_ZERO(&s);
                    for (int c = 0; c < 64; c++)
                        if ((cpumask >> c) & 1) CPU_SET(c, &s);
                    sched_setaffinity(0, sizeof s, &s);
                }
#else
                (void)cpumask;
#endif
                run(w);
            });
    } catch (...) {
        // a thread that cannot start leaves its share to those that did and this one
    }
    run(0);
    for (auto &th : pool) th.join();
    return good;
}

}  // namespace fa
