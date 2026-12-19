/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// libyoumo_voice.so's one door for libyoumo_ohos.so, which dlopens it at the first talk: the entry points of
// sherpa-onnx's C door (youmo-c-api.h), of Fun-ASR's runtime (fa.h) and of the polish tagger below, in one table, so
// that none of the static libraries' symbols is exported. ffi-ohos/src/voice_models.rs mirrors it field for field.

#pragma once

#include <stddef.h>
#include <stdint.h>

#include "funasr/fa.h"
#include "sherpa-onnx/c-api/youmo-c-api.h"

#ifdef __cplusplus
extern "C" {
#endif

// raised with any change to the table below
#define YOUMO_VOICE_DOOR 2

typedef struct youmo_voice_tagger youmo_voice_tagger;

// The polish tagger (polish-tagger.ort) at [path], mapped and read in place: one input of int64 ids, float outputs. NULL
// if onnxruntime refuses it, [why] then saying so, cut to its [why_size] bytes with the NUL.
youmo_voice_tagger *youmo_voice_tagger_open(const char *path, int32_t threads, char *why, size_t why_size);

// [ids] of shape [1, n] run: output i's floats into outs[i], exactly counts[i] of them, for each of [n_outs] outputs.
// 0, or -1 with why said. Any thread, but not while it is being closed.
int32_t youmo_voice_tagger_run(youmo_voice_tagger *tagger, const int64_t *ids, size_t n, float *const *outs,
                               const size_t *counts, size_t n_outs, char *why, size_t why_size);

void youmo_voice_tagger_close(youmo_voice_tagger *tagger);

typedef struct youmo_voice_door {
    uint32_t version;
    uint32_t size;
    const char *(*sherpa_last_error)(void);
    void (*sherpa_on_thread_start)(void (*start)(void));
    const SherpaOnnxOnlineRecognizer *(*create_recognizer)(const YoumoSherpaRecognizerConfig *config);
    void (*destroy_recognizer)(const SherpaOnnxOnlineRecognizer *recognizer);
    const SherpaOnnxOnlineStream *(*create_stream)(const SherpaOnnxOnlineRecognizer *recognizer, const char *hotwords,
                                                   const char *blocked);
    void (*destroy_stream)(const SherpaOnnxOnlineStream *stream);
    int32_t (*accept_waveform)(const SherpaOnnxOnlineStream *stream, int32_t sample_rate, const float *samples,
                               int32_t n);
    int32_t (*input_finished)(const SherpaOnnxOnlineStream *stream);
    int32_t (*is_ready)(const SherpaOnnxOnlineRecognizer *recognizer, const SherpaOnnxOnlineStream *stream);
    int32_t (*decode)(const SherpaOnnxOnlineRecognizer *recognizer, const SherpaOnnxOnlineStream *stream);
    int32_t (*is_endpoint)(const SherpaOnnxOnlineRecognizer *recognizer, const SherpaOnnxOnlineStream *stream);
    int32_t (*reset)(const SherpaOnnxOnlineRecognizer *recognizer, const SherpaOnnxOnlineStream *stream);
    const YoumoSherpaResult *(*get_result)(const SherpaOnnxOnlineRecognizer *recognizer,
                                           const SherpaOnnxOnlineStream *stream);
    void (*destroy_result)(const YoumoSherpaResult *result);
    const SherpaOnnxVoiceActivityDetector *(*create_vad_from_bytes)(const YoumoSherpaVadConfig *config,
                                                                    const void *data, size_t size,
                                                                    float buffer_size_in_seconds);
    void (*destroy_vad)(const SherpaOnnxVoiceActivityDetector *vad);
    int32_t (*vad_accept_waveform)(const SherpaOnnxVoiceActivityDetector *vad, const float *samples, int32_t n);
    float (*vad_compute)(const SherpaOnnxVoiceActivityDetector *vad, const float *samples, int32_t n);
    int32_t (*vad_empty)(const SherpaOnnxVoiceActivityDetector *vad);
    int32_t (*vad_detected)(const SherpaOnnxVoiceActivityDetector *vad);
    int32_t (*vad_clear)(const SherpaOnnxVoiceActivityDetector *vad);
    int32_t (*vad_reset)(const SherpaOnnxVoiceActivityDetector *vad);
    uint32_t (*fa_cpu_missing)(void);
    int32_t (*fa_cpu_info)(char *out, int32_t out_cap);
    fa_ctx *(*fa_open)(const char *backend_dir, const char *enc_gguf, const char *llm_gguf, int32_t n_threads,
                       uint64_t cpumask, uint32_t flags, char *err, size_t err_cap);
    void (*fa_close)(fa_ctx *ctx);
    void (*fa_on_threads)(fa_ctx *ctx, void (*run)(void));
    int32_t (*fa_tick)(fa_ctx *ctx, const float *pcm, int32_t n, int32_t keep, int32_t max_tokens, int32_t final_,
                       char *out, int32_t out_cap, fa_stats *st);
    void (*fa_part_end)(fa_ctx *ctx);
    int32_t (*fa_decode_whole)(fa_ctx *ctx, const float *pcm, int32_t n, const char *draft, const char *const *banned,
                               int32_t n_banned, const char *const *hotwords, int32_t n_hotwords, int32_t max_tokens,
                               char *out, int32_t out_cap, fa_stats *st);
    int32_t (*fa_decode_seam)(fa_ctx *ctx, const float *pcm, int32_t n, const char *prefix, const char *draft,
                              const char *const *banned, int32_t n_banned, const char *const *hotwords,
                              int32_t n_hotwords, int32_t max_tokens, char *out, int32_t out_cap, fa_stats *st);
    void (*fa_abort)(fa_ctx *ctx);
    void (*fa_reset_abort)(fa_ctx *ctx);
    youmo_voice_tagger *(*tagger_open)(const char *path, int32_t threads, char *why, size_t why_size);
    int32_t (*tagger_run)(youmo_voice_tagger *tagger, const int64_t *ids, size_t n, float *const *outs,
                          const size_t *counts, size_t n_outs, char *why, size_t why_size);
    void (*tagger_close)(youmo_voice_tagger *tagger);
} youmo_voice_door;

// The table, filled once; never NULL.
const youmo_voice_door *youmo_voice_door_table(void);

#ifdef __cplusplus
}
#endif
