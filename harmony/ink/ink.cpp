/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

#include "ink.h"

#include <cerrno>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <string>

#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

#include <onnxruntime_cxx_api.h>

namespace {

Ort::Env &env() {
    // never destroyed: exit() would do it while the recognizer's thread runs a model
    static auto *e = new Ort::Env(ORT_LOGGING_LEVEL_ERROR, "ink");
    return *e;
}

// mmap takes whole pages, and a pack's models lie anywhere: mapped from the page a model starts in
class Mapping {
    void *start = MAP_FAILED;
    size_t mapped = 0;

public:
    const char *data = nullptr;

    Mapping(int fd, uint64_t offset, uint64_t length) {
        struct stat s{};
        if (fstat(fd, &s) != 0) throw std::runtime_error(std::string("the model's file: ") + strerror(errno));
        auto size = static_cast<uint64_t>(s.st_size);
        // a page past the file's end is a SIGBUS when read, not an error
        if (length == 0 || offset > size || length > size - offset) {
            throw std::runtime_error("the model is empty or past its file's end");
        }
        uint64_t lead = offset % static_cast<uint64_t>(sysconf(_SC_PAGESIZE));
        mapped = length + lead;
        start = mmap(nullptr, mapped, PROT_READ, MAP_PRIVATE, fd, static_cast<off_t>(offset - lead));
        if (start == MAP_FAILED) throw std::runtime_error(std::string("mapping the model: ") + strerror(errno));
        data = static_cast<const char *>(start) + lead;
    }

    ~Mapping() {
        if (start != MAP_FAILED) munmap(start, mapped);
    }

    Mapping(const Mapping &) = delete;
    Mapping &operator=(const Mapping &) = delete;
};

// as Android's (lib/handwriting, ort-jni.cpp), which says why of each
Ort::SessionOptions options() {
    Ort::SessionOptions o;
    // not its two: helpers are many times slower than one thread alone in a phone's keyboard process
    o.SetIntraOpNumThreads(1);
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

void floats(const Ort::TypeInfo &type, const char *which) {
    if (type.GetONNXType() != ONNX_TYPE_TENSOR ||
        type.GetTensorTypeAndShapeInfo().GetElementType() != ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT) {
        throw std::runtime_error(std::string("the model's ") + which + " is not floats");
    }
}

} // namespace

struct youmo_ink_model {
    // before the session, so gone after it: the session reads the weights there
    Mapping bytes;
    Ort::Session session;
    std::string input, output;

    youmo_ink_model(int fd, uint64_t offset, uint64_t length)
            : bytes(fd, offset, length), session(env(), bytes.data, length, options()) {
        if (session.GetInputCount() != 1 || session.GetOutputCount() != 1) {
            throw std::runtime_error("the model is not of one input and one output");
        }
        floats(session.GetInputTypeInfo(0), "input");
        floats(session.GetOutputTypeInfo(0), "output");
        Ort::AllocatorWithDefaultOptions alloc;
        input = session.GetInputNameAllocated(0, alloc).get();
        output = session.GetOutputNameAllocated(0, alloc).get();
    }
};

youmo_ink_model *youmo_ink_open(int fd, uint64_t offset, uint64_t length, char *why, size_t why_size) {
    youmo_ink_model *model = nullptr;
    guarded(why, why_size, [&] { model = new youmo_ink_model(fd, offset, length); });
    return model;
}

int youmo_ink_run(youmo_ink_model *model, const float *x, const int64_t *shape, size_t rank, float *scores,
                  size_t count, char *why, size_t why_size) {
    return guarded(why, why_size, [&] {
        size_t n = 1;
        for (size_t i = 0; i < rank; i++) {
            if (shape[i] <= 0 || __builtin_mul_overflow(n, static_cast<size_t>(shape[i]), &n)) {
                throw std::runtime_error("the input has an empty or impossible dimension");
            }
        }
        auto memory = Ort::MemoryInfo::CreateCpu(OrtDeviceAllocator, OrtMemTypeDefault);
        // onnxruntime does not write to an input
        auto in = Ort::Value::CreateTensor<float>(memory, const_cast<float *>(x), n, shape, rank);
        const char *inputs[] = {model->input.c_str()}, *outputs[] = {model->output.c_str()};
        auto out = model->session.Run(Ort::RunOptions{nullptr}, inputs, &in, 1, outputs, 1);
        size_t got = out[0].GetTensorTypeAndShapeInfo().GetElementCount();
        if (got != count) {
            throw std::runtime_error("the model gave " + std::to_string(got) + " scores, not " + std::to_string(count));
        }
        memcpy(scores, out[0].GetTensorData<float>(), count * sizeof(float));
    }) ? 0 : -1;
}

void youmo_ink_close(youmo_ink_model *model) {
    delete model;
}
