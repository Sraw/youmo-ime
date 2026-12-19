/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

#include "door.h"

#include <cerrno>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <string>
#include <vector>

#include <fcntl.h>
#include <sys/mman.h>
#include <sys/stat.h>
#include <unistd.h>

#include <onnxruntime_cxx_api.h>

namespace {

Ort::Env &env() {
    // never destroyed: exit() would do it while the voice's thread runs the model
    static auto *e = new Ort::Env(ORT_LOGGING_LEVEL_ERROR, "voice");
    return *e;
}

class Mapping {
    void *start = MAP_FAILED;

public:
    size_t size = 0;
    const char *data = nullptr;

    explicit Mapping(const char *path) {
        int fd = open(path, O_RDONLY | O_CLOEXEC);
        if (fd < 0) throw std::runtime_error(std::string("the tagger's file: ") + strerror(errno));
        struct stat s{};
        if (fstat(fd, &s) != 0 || s.st_size <= 0) {
            close(fd);
            throw std::runtime_error("the tagger's file is empty or unreadable");
        }
        size = static_cast<size_t>(s.st_size);
        start = mmap(nullptr, size, PROT_READ, MAP_PRIVATE, fd, 0);
        close(fd);
        if (start == MAP_FAILED) throw std::runtime_error(std::string("mapping the tagger: ") + strerror(errno));
        data = static_cast<const char *>(start);
    }

    ~Mapping() {
        if (start != MAP_FAILED) munmap(start, size);
    }

    Mapping(const Mapping &) = delete;
    Mapping &operator=(const Mapping &) = delete;
};

// as Android's OrtModel (lib/handwriting's ort-jni.cpp): prepacking copies the weights, and crashes on bytes used in place
Ort::SessionOptions options(int32_t threads) {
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

// fa.cpp lets C++ exceptions out (an allocation for the 700 MB pack's weights, the tokenizer's): through the table
// they would reach Rust and abort the process, so each becomes the call's own failure
template<typename F>
int32_t fa_guarded(F f) {
    try {
        return f();
    } catch (...) {
        return FA_ERROR;
    }
}

int32_t fa_cpu_info_guarded(char *out, int32_t out_cap) {
    try {
        return fa_cpu_info(out, out_cap);
    } catch (...) {
        return 0;
    }
}

fa_ctx *fa_open_guarded(const char *backend_dir, const char *enc_gguf, const char *llm_gguf, int32_t n_threads,
                        uint64_t cpumask, uint32_t flags, char *err, size_t err_cap) {
    fa_ctx *ctx = nullptr;
    guarded(err, err_cap, [&] { ctx = fa_open(backend_dir, enc_gguf, llm_gguf, n_threads, cpumask, flags, err, err_cap); });
    return ctx;
}

int32_t fa_tick_guarded(fa_ctx *ctx, const float *pcm, int32_t n, int32_t keep, int32_t max_tokens, int32_t final_,
                        char *out, int32_t out_cap, fa_stats *st) {
    return fa_guarded([&] { return fa_tick(ctx, pcm, n, keep, max_tokens, final_, out, out_cap, st); });
}

void fa_part_end_guarded(fa_ctx *ctx) {
    try {
        fa_part_end(ctx);
    } catch (...) {
    }
}

int32_t fa_decode_whole_guarded(fa_ctx *ctx, const float *pcm, int32_t n, const char *draft, const char *const *banned,
                                int32_t n_banned, const char *const *hotwords, int32_t n_hotwords, int32_t max_tokens,
                                char *out, int32_t out_cap, fa_stats *st) {
    return fa_guarded([&] {
        return fa_decode_whole(ctx, pcm, n, draft, banned, n_banned, hotwords, n_hotwords, max_tokens, out, out_cap, st);
    });
}

int32_t fa_decode_seam_guarded(fa_ctx *ctx, const float *pcm, int32_t n, const char *prefix, const char *draft,
                               const char *const *banned, int32_t n_banned, const char *const *hotwords,
                               int32_t n_hotwords, int32_t max_tokens, char *out, int32_t out_cap, fa_stats *st) {
    return fa_guarded([&] {
        return fa_decode_seam(ctx, pcm, n, prefix, draft, banned, n_banned, hotwords, n_hotwords, max_tokens, out,
                              out_cap, st);
    });
}

} // namespace

struct youmo_voice_tagger {
    // before the session, so gone after it: the session reads the weights there
    Mapping bytes;
    Ort::Session session;
    std::string input;
    std::vector<std::string> outputs;

    youmo_voice_tagger(const char *path, int32_t threads)
            : bytes(path), session(env(), bytes.data, bytes.size, options(threads)) {
        Ort::AllocatorWithDefaultOptions alloc;
        if (session.GetInputCount() != 1 ||
            session.GetInputTypeInfo(0).GetTensorTypeAndShapeInfo().GetElementType() != ONNX_TENSOR_ELEMENT_DATA_TYPE_INT64) {
            throw std::runtime_error("the tagger is not of one input of int64s");
        }
        input = session.GetInputNameAllocated(0, alloc).get();
        for (size_t i = 0; i < session.GetOutputCount(); i++) {
            if (session.GetOutputTypeInfo(i).GetTensorTypeAndShapeInfo().GetElementType() !=
                ONNX_TENSOR_ELEMENT_DATA_TYPE_FLOAT) {
                throw std::runtime_error("an output of the tagger is not floats");
            }
            outputs.emplace_back(session.GetOutputNameAllocated(i, alloc).get());
        }
    }
};

youmo_voice_tagger *youmo_voice_tagger_open(const char *path, int32_t threads, char *why, size_t why_size) {
    youmo_voice_tagger *tagger = nullptr;
    guarded(why, why_size, [&] { tagger = new youmo_voice_tagger(path, threads); });
    return tagger;
}

int32_t youmo_voice_tagger_run(youmo_voice_tagger *tagger, const int64_t *ids, size_t n, float *const *outs,
                               const size_t *counts, size_t n_outs, char *why, size_t why_size) {
    return guarded(why, why_size, [&] {
        if (n == 0) throw std::runtime_error("no ids");
        if (n_outs != tagger->outputs.size()) {
            throw std::runtime_error("the tagger has " + std::to_string(tagger->outputs.size()) + " outputs, not " +
                                     std::to_string(n_outs));
        }
        auto memory = Ort::MemoryInfo::CreateCpu(OrtDeviceAllocator, OrtMemTypeDefault);
        int64_t shape[] = {1, static_cast<int64_t>(n)};
        // onnxruntime does not write to an input
        auto in = Ort::Value::CreateTensor<int64_t>(memory, const_cast<int64_t *>(ids), n, shape, 2);
        std::vector<const char *> names;
        for (auto &o : tagger->outputs) names.push_back(o.c_str());
        const char *inputs[] = {tagger->input.c_str()};
        auto out = tagger->session.Run(Ort::RunOptions{nullptr}, inputs, &in, 1, names.data(), names.size());
        for (size_t i = 0; i < n_outs; i++) {
            size_t got = out[i].GetTensorTypeAndShapeInfo().GetElementCount();
            if (got != counts[i]) {
                throw std::runtime_error("output " + std::to_string(i) + " has " + std::to_string(got) + " values, not " +
                                         std::to_string(counts[i]));
            }
            memcpy(outs[i], out[i].GetTensorData<float>(), got * sizeof(float));
        }
    }) ? 0 : -1;
}

void youmo_voice_tagger_close(youmo_voice_tagger *tagger) {
    delete tagger;
}

const youmo_voice_door *youmo_voice_door_table(void) {
    static const youmo_voice_door door = {
        YOUMO_VOICE_DOOR,
        sizeof(youmo_voice_door),
        YoumoSherpaLastError,
        YoumoSherpaOnThreadStart,
        YoumoSherpaCreateRecognizer,
        YoumoSherpaDestroyRecognizer,
        YoumoSherpaCreateStream,
        YoumoSherpaDestroyStream,
        YoumoSherpaAcceptWaveform,
        YoumoSherpaInputFinished,
        YoumoSherpaIsReady,
        YoumoSherpaDecode,
        YoumoSherpaIsEndpoint,
        YoumoSherpaReset,
        YoumoSherpaGetResult,
        YoumoSherpaDestroyResult,
        YoumoSherpaCreateVadFromBytes,
        YoumoSherpaDestroyVad,
        YoumoSherpaVadAcceptWaveform,
        YoumoSherpaVadCompute,
        YoumoSherpaVadEmpty,
        YoumoSherpaVadDetected,
        YoumoSherpaVadClear,
        YoumoSherpaVadReset,
        fa_cpu_missing,
        fa_cpu_info_guarded,
        fa_open_guarded,
        fa_close,
        fa_on_threads,
        fa_tick_guarded,
        fa_part_end_guarded,
        fa_decode_whole_guarded,
        fa_decode_seam_guarded,
        fa_abort,
        fa_reset_abort,
        youmo_voice_tagger_open,
        youmo_voice_tagger_run,
        youmo_voice_tagger_close,
    };
    return &door;
}
