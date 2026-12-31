/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

/*
 * Fun-ASR-Nano's C interface: a SAN-M encoder and a Qwen3 LLM decoding the text, on ggml's CPU backend.
 * Audio is 16 kHz mono float. Every call but fa_abort runs on one thread, the recognizer's.
 * A call writing text returns the bytes written to out (UTF-8, no NUL, never a character cut), or FA_ABORTED / FA_ERROR.
 */
#ifndef FUNASR_FA_H
#define FUNASR_FA_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef struct fa_ctx fa_ctx;

enum { FA_ABORTED = -1, FA_ERROR = -2 };

/* The longest audio a call takes (60 s), longer is FA_ERROR: the encoder's attention grows with its square. */
enum { FA_MAX_SAMPLES = 960000 };

/* fa_open's flags: weights laid out again for this CPU, in anonymous memory, as it decodes faster */
enum { FA_REPACK_ENC = 1, FA_REPACK_LLM = 2 };

/* fa_cpu_missing's bits: what the CPU lacks of armv8.2-a+dotprod+fp16, which the CPU backends are built for; on x86
   FA_CPU_AVX2 alone, for any of AVX, AVX2, BMI2, FMA and F16C */
enum { FA_CPU_ASIMDDP = 1, FA_CPU_ASIMDHP = 2, FA_CPU_FPHP = 4, FA_CPU_AVX2 = 8 };

typedef struct {
    float enc_ms, prefill_ms, dec_ms;
    /* n_audio: encoder frames; n_draft / n_accepted: draft tokens checked and taken; hit_cap: stopped at max_tokens;
       loop_cut: a runaway repeat at the end was cut */
    int32_t n_tokens, n_audio, n_draft, n_accepted, hit_cap, loop_cut;
} fa_stats;

/* 0: the CPU runs it. Only reads the CPU's features, so safe to call before deciding to import a pack. */
uint32_t fa_cpu_missing(void);

/*
 * For the log, numbers and names only: the CPU's features of those the backends tell apart ("hwcaps=..."), and once a
 * backend is loaded (fa_open did, or none: "variant=none") its library, the features it was built with and the buffer
 * the encoder's weights are repacked into where it has a layout for them (none on x86: they stay plain). The bytes written, whole characters.
 */
int32_t fa_cpu_info(char *out, int32_t out_cap);

/*
 * backend_dir: where the CPU backend variants are (the app's native library directory), the best for this CPU loaded.
 * cpumask: the cores the threads may run on, 0 for any. NULL on failure, err saying why.
 */
fa_ctx *fa_open(const char *backend_dir, const char *enc_gguf, const char *llm_gguf, int32_t n_threads,
                uint64_t cpumask, uint32_t flags, char *err, size_t err_cap);

void fa_close(fa_ctx *ctx);

/*
 * The current part's audio from its start to now. The last result's tokens but the last keep are kept as its
 * prefix, and those keep tokens are the draft checked first. max_tokens counts from the part's start (the prefix
 * taken off inside). final != 0: the part ended, this is its final text (and the part is done, as fa_part_end).
 * Audio too short for a frame decodes nothing: the last result is the text. FA_ABORTED or FA_ERROR leave the prefix
 * and draft as they were. st may be NULL.
 */
int32_t fa_tick(fa_ctx *ctx, const float *pcm, int32_t n, int32_t keep, int32_t max_tokens, int32_t final_,
                char *out, int32_t out_cap, fa_stats *st);

/* The part is done: its prefix and draft are dropped. */
void fa_part_end(fa_ctx *ctx);

/*
 * The Linux thread ids of the threads a call made on this thread runs on, this one first, then the pool's (made at
 * fa_open, kept till fa_close); at most cap. 0 where there are no such ids. On the recognizer thread, as the calls.
 */
int32_t fa_threads(fa_ctx *ctx, int32_t *tids, int32_t cap);

/* run once on each of fa_threads' threads, for what only a thread itself may set. On the recognizer thread. */
void fa_on_threads(fa_ctx *ctx, void (*run)(void));

/*
 * A whole block, no prefix. draft: what was shown of it, checked as a draft; NULL for none. banned: phrases whose first
 * token is never generated; with any, draft is ignored, as it would write them again. hotwords: the user's words the
 * speech may hold, in the prompt's 热词列表 (the fixed prompt for none; its KV is kept, the list's part decoded again when
 * it changes), its last words left out past 128 tokens. The current part's prefix and draft (fa_tick's) are left as
 * they were: a block's final may come between two ticks of a part.
 */
int32_t fa_decode_whole(fa_ctx *ctx, const float *pcm, int32_t n, const char *draft, const char *const *banned,
                        int32_t n_banned, const char *const *hotwords, int32_t n_hotwords, int32_t max_tokens,
                        char *out, int32_t out_cap, fa_stats *st);

/*
 * A block with the untyped end of the block before it: pcm runs from the previous block's start to this block's end,
 * the pause between included. prefix: what is typed of that audio, forced as the assistant's start (empty or NULL:
 * none; its start left out where the batch or the context cannot hold it all). Returns only what follows the prefix;
 * max_tokens counts from the audio's start, as fa_tick's (the prefix taken off inside). draft, banned and hotwords as
 * fa_decode_whole's, and the part's prefix and draft (fa_tick's) are left as they were too.
 */
int32_t fa_decode_seam(fa_ctx *ctx, const float *pcm, int32_t n, const char *prefix, const char *draft,
                       const char *const *banned, int32_t n_banned, const char *const *hotwords, int32_t n_hotwords,
                       int32_t max_tokens, char *out, int32_t out_cap, fa_stats *st);

/* From any thread: the call under way returns FA_ABORTED soon, and so does every later one till fa_reset_abort, so an
   abort landing just before a call starts is not lost. */
void fa_abort(fa_ctx *ctx);

/* Calls run again. The caller clears it before a call under the same lock it aborts under, so an abort meant for the
   call before never lands on the next. */
void fa_reset_abort(fa_ctx *ctx);

#ifdef __cplusplus
}
#endif

#endif
