/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

/* What fa.cpp is made of, for it, fa-replay and the host tests; the app sees only fa.h. */
#ifndef FUNASR_FA_IMPL_H
#define FUNASR_FA_IMPL_H

#include <algorithm>
#include <atomic>
#include <cstdint>
#include <functional>
#include <map>
#include <string>
#include <vector>

#include "fa.h"
#include "ggml-alloc.h"
#include "ggml-backend.h"
#include "ggml.h"
#include "llama.h"

namespace fa {

constexpr int kRate = 16000;
// fewer samples than one fbank window give no frame at all
constexpr int kWinLen = 400;
constexpr int kFbankDim = 560;

/* fa-fbank.cpp: kaldi 80-mel fbank and LFR 7/6, [T x 560] row-major. n >= kWinLen. */
std::vector<float> fbank(const float *pcm, size_t n, int &T);
/* The audio embeddings the LLM is given of T LFR frames (Fun-ASR's low frame rate: about T / 8). */
int audio_tokens(int T);

/* fa-text.cpp */
/* A part's token cap: 4 + 8 a second of its audio (speech is under ~6 characters a second). */
int part_tokens(int64_t n_samples);
/* What fa_tick generates: the part's cap less the prefix, at least 4. */
int tick_cap(int max_tokens, int n_prefix);
/* The longest prefix of s[0, n) at most cap bytes long that ends on a whole UTF-8 character. */
size_t utf8_fit(const char *s, size_t n, size_t cap);
/* UTF-8 to UTF-16 (malformed bytes as U+FFFD) and back (lone surrogates as U+FFFD). */
std::u16string utf8_to_16(const std::string &s);
std::string utf16_to_8(const char16_t *s, size_t n);
/* The words of the hotword prompt's list, 「a, b」: empty ones and those that would break the list (a bracket, a
   comma, a newline, a special token's 「<|」) left out. */
std::string hot_words(const std::vector<std::string> &words);
/* hot_words' list tokenized, its last words left out till it is at most max tokens: the prompt is one batch, and
   llama.cpp asserts on one over n_batch. */
template <class Tokenize>
std::vector<llama_token> hot_fit(std::vector<std::string> words, int max, Tokenize tokenize) {
    for (; !words.empty(); words.pop_back()) {
        std::string listed = hot_words(words);
        if (listed.empty()) break;
        auto t = tokenize(listed);
        if ((int)t.size() <= max) return t;
    }
    return {};
}
/* The tokens the hotwords' list may take: the context less what else the call holds (the list's framing too), 0 to max. */
int hot_room(int n_ctx, int used, int max);
/* What a call holds of the context after its prompt: the audio, the suffix with the prefix (n_forced), the draft tokens
   in flight (k, no more than the draft has), lim generated and 2 to spare. */
int call_tokens(int n_audio, int n_forced, int k, int n_draft, int lim);
/* What generation may write once the prompt and the audio (n_past) and the forced tokens are in the context. */
int gen_room(int n_ctx, int n_past, int n_forced, int k, int n_draft);
/* How many of a seam's prefix tokens, its first, to leave out so that the suffix with the rest and the draft are one
   batch and the context holds them after the fixed prompt (n_prompt) with lim generated: 0 to n_prefix. */
int prefix_over(int n_ctx, int n_batch, int n_prompt, int n_audio, int n_suffix, int n_prefix, int k, int n_draft, int lim);
/* over, past the tokens of piece(i) (i < n) that go on with a character the left-out ones began: what is left starts on
   a whole one, as a byte-level token may hold only part of it. 0 stays 0. */
int char_over(int over, int n, const std::function<std::string(int)> &piece);
/* The tokens a banned phrase may start with: its first alone and after a space (BPE spells 「 damn」 apart from
   「damn」, and the model writes either), each once. */
template <class Tokenize>
std::vector<llama_token> banned_starts(const std::vector<std::string> &phrases, Tokenize tokenize) {
    std::vector<llama_token> out;
    for (const auto &p : phrases) {
        if (p.empty()) continue;
        for (const auto &spelled : {p, " " + p}) {
            auto t = tokenize(spelled);
            if (!t.empty() && std::find(out.begin(), out.end(), t[0]) == out.end()) out.push_back(t[0]);
        }
    }
    return out;
}

/* fa-loop.cpp: where a runaway repeat running to the end of s is cut (after its second copy, never before keep),
   or npos. A repeat: up to 10 code points, 4 times or more in a row, 8 code points or more. */
size_t loop_cut_tail(const std::string &s, size_t keep);
/* How many of the generated tokens (their pieces) stay: all unless the cap was hit and a repeat runs to the end,
   which goes from its third copy on; the frozen prefix pfx is never cut into. */
size_t loop_keep(const std::string &pfx, const std::vector<std::string> &pieces, bool hit_cap);

/* fa-load.cpp */
/* sz bytes at off, as many reads as it takes; false on an error or the end of the file first */
bool pread_full(int fd, void *buf, size_t sz, uint64_t off);
/* job(i, w) for every i < n, w the thread (0: the calling one) of up to nth, those started pinned to cpumask (0: any);
   false once a job returns false or throws, the rest then not started */
bool parallel_for(int64_t n, int nth, uint64_t cpumask, const std::function<bool(int64_t, int)> &job);

/* fa-encoder.cpp: SAN-M encoder and adaptor on a CPU backend of its own */
/* The extra buffer the encoder's 2-D Q8_0 weights are repacked into: KleidiAI's where the backend has it, else ggml's
   own repack; null if neither. */
ggml_backend_buffer_type_t repack_buft(ggml_backend_dev_t dev);

struct Encoder {
    int d_model = 512, n_head = 4, num_blocks = 50, tp_blocks = 20, kernel = 11, adp_llm = 1024, adp_layers = 2,
        adp_head = 8;
    std::map<std::string, ggml_tensor *> t;
    ggml_context *cx[2] = {nullptr, nullptr};
    ggml_backend_buffer_t buf[2] = {nullptr, nullptr};
    ggml_backend_t be = nullptr;
    ggml_gallocr_t ga = nullptr;
    int n_repacked = 0;

    /* repack: the 2-D Q8_0 weights into repack_buft's buffer, laid out for this CPU's matmul kernels; n_threads and
       cpumask as fa_open's */
    bool load(const char *path, bool repack, int n_threads, uint64_t cpumask, std::string &err);
    /* fbank [T x 560] to the adaptor's output [T x Dout]; GGML_STATUS_ABORTED when the backend's abort callback said so */
    ggml_status run(std::vector<float> fbank, int T, std::vector<float> &out, int &Dout);
    ~Encoder();

    ggml_tensor *g(const std::string &name);
    ggml_tensor *graph(ggml_context *c, ggml_tensor *inp, int T);
};

/* fa-draft.cpp: the decode loop over what it needs of the LLM, so the host tests can give it a fake one */
struct Lm {
    virtual ~Lm() = default;
    /* n tokens appended to the sequence, logits for batch positions from first_logits on: llama_decode's code */
    virtual int decode(const llama_token *t, int n, int first_logits) = 0;
    /* the greedy pick at batch position i of the last decode */
    virtual llama_token pick(int i) = 0;
    virtual bool eog(llama_token t) = 0;
    /* the sequence cut back to its first pos tokens */
    virtual void keep(int pos) = 0;
    virtual int past() = 0;
};

struct Gen {
    std::vector<llama_token> tokens;
    int code = 0;  // llama_decode's last nonzero code, 2 when aborted
    int n_draft = 0, n_accepted = 0;
    bool hit_cap = false;
    int64_t first_us = 0;  // steady_clock µs at the first token's pick: prefill before, decoding after
};

/* Where the draft goes on after gen's last token: the next draft token if it matched, else just after the last two
   generated tokens found in the draft, else its end. */
size_t draft_next(const std::vector<llama_token> &draft, size_t at, const std::vector<llama_token> &gen);

/* Greedy decoding after suffix (the assistant's turn and its prefix), up to lim tokens. Up to k draft tokens go into
   each batch, the longest run the model would have picked itself taken: the same tokens as with no draft, fewer steps. */
Gen generate(Lm &lm, const std::vector<llama_token> &suffix, const std::vector<llama_token> &draft, int k, int lim);

/* fa-part.cpp: what fa_tick and the block decodes make of a part's tokens around the model's call, apart from llama's
   vocab and the encoder so the host tests can give them fakes */
struct Vocab {
    virtual ~Vocab() = default;
    /* no special tokens */
    virtual std::vector<llama_token> tokenize(const std::string &s) const = 0;
    virtual std::string piece(llama_token t) const = 0;
    /* the pieces one after another */
    std::string text(const std::vector<llama_token> &t) const;
};

/* fa.cpp's run as the part calls it: the prefix (its first tokens left out to fit where trim), the draft, k, the cap
   lim; 0, else FA_ABORTED / FA_ERROR */
using Call = std::function<int32_t(std::vector<llama_token> &prefix, bool trim, const std::vector<llama_token> &draft,
                                   int k, int lim, Gen &gen)>;

struct Out {
    int32_t code = 0;
    std::string text;
    bool loop_cut = false;
};

/* gen's tokens cut back as loop_keep says after pfx; whether any went */
bool cut_loop(const Vocab &v, const std::string &pfx, Gen &gen);

/* fa_tick's: shown's tokens but the last keep the prefix, those keep the draft; shown then the prefix and the new
   tokens (none once final_), unless the call failed. heard: audio enough for a frame, else what showed is the text. */
Out tick(const Vocab &v, std::vector<llama_token> &shown, bool heard, int keep, int max_tokens, bool final_, int k,
         const Call &call);

/* fa_decode_whole's and fa_decode_seam's: the typed prefix forced (its end only, should the call trim it), the draft
   unless banned phrases are set; the text is what follows the prefix. */
Out block(const Vocab &v, bool heard, const std::string &prefix, const char *draft, bool banned, int max_tokens, int k,
          const Call &call);

/* fa-decoder.cpp */
struct Llm final : Lm, Vocab {
    llama_model *model = nullptr;
    llama_context *ctx = nullptr;
    const llama_vocab *vocab = nullptr;
    std::vector<llama_token> pre, suf;
    // the hotword prompt around the words' tokens (FunASRNano's context prompt)
    std::vector<llama_token> hot_head, hot_tail;
    // the prompt tokens now in the KV from position 0: what of them the next prompt shares is not decoded again
    std::vector<llama_token> cached;
    int n_past = 0;
    std::vector<llama_token> banned, hot;

    bool load(const char *path, bool repack, int n_threads, ggml_threadpool_t tp, std::string &err);
    ~Llm() override;
    std::vector<llama_token> tokenize(const std::string &s, bool special) const;
    std::vector<llama_token> tokenize(const std::string &s) const override { return tokenize(s, false); }
    std::string piece(llama_token t) const override;
    /* the prompt (the fixed one, or with hot's words) and the audio decoded, the KV of the prompt's part the last
       one shared kept; llama_decode's code */
    int prompt(const float *embd, int n_aud, int dim);

    int decode(const llama_token *t, int n, int first_logits) override;
    llama_token pick(int i) override;
    bool eog(llama_token t) override;
    void keep(int pos) override;
    int past() override { return n_past; }
};

}  // namespace fa

struct fa_ctx {
    fa::Encoder enc;
    fa::Llm llm;
    ggml_threadpool_t tp = nullptr;
    std::atomic<bool> aborted{false};
    // the part so far: the last result's tokens, the prefix and draft of the next tick
    std::vector<llama_token> shown;
    // draft tokens checked a batch, 0 for none (fa-replay's comparison runs)
    int tick_k = 6, whole_k = 8;
};

#endif
