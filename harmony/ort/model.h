/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// How handwriting's library (ink/ink.cpp) and voice's (voice/door.cpp) open a model with onnxruntime: mapped, its weights
// read in place, no C++ exception let out.

#pragma once

#include <cerrno>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <string>

#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

#include <onnxruntime_cxx_api.h>

namespace youmo_ort {

inline Ort::Env &env(const char *name) {
    // never destroyed: exit() would do it while a thread runs a model
    static auto *e = new Ort::Env(ORT_LOGGING_LEVEL_ERROR, name);
    return *e;
}

// mmap takes whole pages, and a pack's models lie anywhere: mapped from the page a model starts in
class Mapping {
    // the length of a file to its end
    static constexpr uint64_t WHOLE = UINT64_MAX;

    struct File {
        int fd;

        explicit File(const char *path) : fd(open(path, O_RDONLY | O_CLOEXEC)) {
            if (fd < 0) throw std::runtime_error(std::string("the model's file: ") + strerror(errno));
        }

        ~File() { close(fd); }

        File(const File &) = delete;
        File &operator=(const File &) = delete;
    };

    void *start = MAP_FAILED;
    size_t mapped = 0;

public:
    const char *data = nullptr;
    size_t size = 0;

    explicit Mapping(const char *path) : Mapping(File(path).fd, 0, WHOLE) {}

    Mapping(int fd, uint64_t offset, uint64_t length) {
        struct stat s{};
        if (fstat(fd, &s) != 0) throw std::runtime_error(std::string("the model's file: ") + strerror(errno));
        auto all = static_cast<uint64_t>(s.st_size);
        if (length == WHOLE && offset <= all) length = all - offset;
        // a page past the file's end is a SIGBUS when read, not an error
        if (length == 0 || offset > all || length > all - offset) {
            throw std::runtime_error("the model is empty or past its file's end");
        }
        uint64_t lead = offset % static_cast<uint64_t>(sysconf(_SC_PAGESIZE));
        mapped = length + lead;
        start = mmap(nullptr, mapped, PROT_READ, MAP_PRIVATE, fd, static_cast<off_t>(offset - lead));
        if (start == MAP_FAILED) throw std::runtime_error(std::string("mapping the model: ") + strerror(errno));
        data = static_cast<const char *>(start) + lead;
        size = length;
    }

    ~Mapping() {
        if (start != MAP_FAILED) munmap(start, mapped);
    }

    Mapping(const Mapping &) = delete;
    Mapping &operator=(const Mapping &) = delete;
};

// as Android's OrtModel (lib/handwriting's ort-jni.cpp): prepacking copies the weights, and crashes on bytes used in place
inline Ort::SessionOptions options(int32_t threads) {
    Ort::SessionOptions o;
    o.SetIntraOpNumThreads(threads);
    o.SetInterOpNumThreads(1);
    o.AddConfigEntry("session.intra_op.allow_spinning", "0");
    o.DisableCpuMemArena();
    o.AddConfigEntry("session.load_model_format", "ORT");
    o.AddConfigEntry("session.use_ort_model_bytes_directly", "1");
    o.AddConfigEntry("session.use_ort_model_bytes_for_initializers", "1");
    o.AddConfigEntry("session.disable_prepacking", "1");
    return o;
}

// no C++ exception may cross into the caller, which is not C++
template<typename F>
bool guarded(char *why, size_t size, F f) {
    try {
        f();
        return true;
    } catch (const std::exception &e) {
        if (why && size > 0) snprintf(why, size, "%s", e.what());
    } catch (...) {
        if (why && size > 0) snprintf(why, size, "unknown error");
    }
    return false;
}

} // namespace youmo_ort
