/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <dlfcn.h>

#include <algorithm>
#include <chrono>
#include <cstdarg>
#include <cstdio>
#include <cstring>
#include <memory>
#include <mutex>
#include <string>

#include "fa-impl.h"

#if defined(__aarch64__) && defined(__linux__)
#include <sys/auxv.h>
#endif
#if defined(__linux__)
#include <sys/syscall.h>
#include <unistd.h>
#endif
#ifdef __ANDROID__
#include <android/log.h>
#endif

namespace {

using ms = std::chrono::duration<float, std::milli>;
using clk = std::chrono::steady_clock;

// the hotword list's most: five words of twelve characters are about 70
constexpr int kHotTokens = 128;

void log_cb(ggml_log_level level, const char *text, void *) {
    if (level != GGML_LOG_LEVEL_WARN && level != GGML_LOG_LEVEL_ERROR) return;
#ifdef __ANDROID__
    __android_log_print(level == GGML_LOG_LEVEL_ERROR ? ANDROID_LOG_ERROR : ANDROID_LOG_WARN, "funasr", "%s", text);
#else
    fputs(text, stderr);
#endif
}

std::string self_dir() {
    Dl_info info;
    if (!dladdr((void *)&self_dir, &info) || !info.dli_fname) return {};
    std::string p = info.dli_fname;
    size_t s = p.rfind('/');
    return s == std::string::npos ? std::string() : p.substr(0, s);
}

// The CPU backend: built in on a host, else the best of the variants in dir (the app's native library directory)
// for this CPU, none if it lacks what they all need. Once a process, as ggml's registry is.
ggml_backend_dev_t cpu_device(const char *dir) {
    static std::mutex mu;
    static bool done = false;
    std::lock_guard<std::mutex> lock(mu);
    if (!done) {
        llama_log_set(log_cb, nullptr);
        ggml_log_set(log_cb, nullptr);
        // a directory without a backend for this CPU is tried again on the next call, maybe with another
        if (!ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU)) {
            std::string d = dir && *dir ? std::string(dir) : self_dir();
            ggml_backend_load_all_from_path(d.empty() ? nullptr : d.c_str());
        }
        if (ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU)) {
            llama_backend_init();
            done = true;
        }
    }
    return ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU);
}

template <typename F>
F cpu_proc(ggml_backend_dev_t dev, const char *name) {
    return (F)ggml_backend_reg_get_proc_address(ggml_backend_dev_backend_reg(dev), name);
}

bool abort_cb(void *data) { return static_cast<fa_ctx *>(data)->aborted.load(std::memory_order_relaxed); }

constexpr int kMaxThreads = 64;

#if defined(__linux__)
// each of the pool's threads, the caller as 0, writes its own id: the pool's struct is ggml's own
void put_tid(ggml_tensor *, const ggml_tensor *, int ith, int, void *ud) {
    if (ith < kMaxThreads) static_cast<int32_t *>(ud)[ith] = (int32_t)syscall(SYS_gettid);
}
#endif

void fill(fa_stats *st, const fa_stats &s) {
    if (st) *st = s;
}

// text into out: whole characters only, the bytes written
int32_t put(const std::string &s, char *out, int32_t out_cap) {
    size_t n = fa::utf8_fit(s.data(), s.size(), out_cap > 0 ? (size_t)out_cap : 0);
    if (n) memcpy(out, s.data(), n);
    return (int32_t)n;
}

// The encoder, then the LLM after the prompt (with words, the hotwords'), suffix and prefix; FA_ABORTED / FA_ERROR, else 0.
// trim: the prefix may lose its first tokens to fit (a seam's), else it is the part's own and a call it does not fit fails.
int32_t run(fa_ctx *c, const float *pcm, int32_t n, std::vector<llama_token> &prefix, bool trim,
            const std::vector<llama_token> &draft, int k, int lim, fa::Gen &gen, fa_stats &s,
            const std::vector<std::string> &words = {}) {
    if (n > FA_MAX_SAMPLES) return FA_ERROR;
    const int nb = (int)llama_n_batch(c->llm.ctx), n_ctx = (int)llama_n_ctx(c->llm.ctx), nd = (int)draft.size();
    auto t0 = clk::now();
    int T = 0;
    auto fb = fa::fbank(pcm, (size_t)n, T);
    const int n_audio = fa::audio_tokens(T);
    // a typed prefix is only the model's context: its end is enough, where the whole would fail the talk
    if (trim) {
        const int over = fa::prefix_over(n_ctx, nb, (int)c->llm.pre.size(), n_audio, (int)c->llm.suf.size(),
                                         (int)prefix.size(), k, nd, lim);
        const int from = fa::char_over(over, (int)prefix.size(), [&](int i) { return c->llm.piece(prefix[i]); });
        prefix.erase(prefix.begin(), prefix.begin() + from);
    }
    // llama.cpp asserts, killing the process, on a batch over n_batch: the audio and the suffix with the draft are each one
    if (n_audio > nb || (int)(c->llm.suf.size() + prefix.size()) + std::min(k, nd) > nb) return FA_ERROR;
    // the KV is small: what else a call holds leaves the hotwords their room, their last words left out first, so the
    // text is never cut short for them
    const int rest = fa::call_tokens(n_audio, (int)(c->llm.suf.size() + prefix.size()), k, nd, lim);
    const int framing = (int)(c->llm.hot_head.size() + c->llm.hot_tail.size());
    c->llm.hot = fa::hot_fit(words, fa::hot_room(n_ctx, rest + framing, kHotTokens), [c](const std::string &w) { return c->llm.tokenize(w, false); });
    const int prompt = c->llm.hot.empty() ? (int)c->llm.pre.size() : framing + (int)c->llm.hot.size();
    if (prompt + rest > n_ctx) {
        char w[96];
        snprintf(w, sizeof w, "fa: %d tokens over the context of %d, the text may stop short\n", prompt + rest - n_ctx, n_ctx);
        log_cb(GGML_LOG_LEVEL_WARN, w, nullptr);
    }
    if (c->aborted) return FA_ABORTED;
    std::vector<float> adp;
    int D = 0;
    ggml_status es = c->enc.run(std::move(fb), T, adp, D);
    auto t1 = clk::now();
    s.enc_ms = ms(t1 - t0).count();
    if (es == GGML_STATUS_ABORTED) return FA_ABORTED;
    if (es != GGML_STATUS_SUCCESS) return FA_ERROR;
    s.n_audio = n_audio;
    int r = c->llm.prompt(adp.data(), s.n_audio, D);
    if (r == 0) {
        std::vector<llama_token> suf = c->llm.suf;
        suf.insert(suf.end(), prefix.begin(), prefix.end());
        const int room = fa::gen_room(n_ctx, c->llm.n_past, (int)suf.size(), k, nd);
        // no token would fit: an empty text would say nothing was said
        if (room < 1) return FA_ERROR;
        gen = fa::generate(c->llm, suf, draft, k, std::min({lim, 512, room}));
        r = gen.code;
    }
    auto t2 = clk::now();
    // split where funasr-cli splits, at the first token's pick
    float all = ms(t2 - t1).count();
    s.dec_ms = gen.first_us ? (float)(std::chrono::duration_cast<std::chrono::microseconds>(t2.time_since_epoch()).count() - gen.first_us) / 1000.0f : 0.0f;
    s.prefill_ms = std::max(0.0f, all - s.dec_ms);
    s.n_tokens = (int)gen.tokens.size();
    s.n_draft = gen.n_draft;
    s.n_accepted = gen.n_accepted;
    s.hit_cap = gen.hit_cap;
    if (r == 2 || c->aborted) return FA_ABORTED;
    return r == 0 ? 0 : FA_ERROR;
}

bool cut_loop(fa_ctx *c, const std::string &pfx, fa::Gen &gen) {
    std::vector<std::string> pieces;
    for (auto t : gen.tokens) pieces.push_back(c->llm.piece(t));
    size_t keep = fa::loop_keep(pfx, pieces, gen.hit_cap);
    if (keep == gen.tokens.size()) return false;
    gen.tokens.resize(keep);
    return true;
}

// fa_decode_whole's and fa_decode_seam's: the part's prefix and draft (c->shown) never read nor written
int32_t block(fa_ctx *c, const float *pcm, int32_t n, const std::string &prefix, const char *draft,
              const char *const *banned, int32_t n_banned, const char *const *hotwords, int32_t n_hotwords,
              int32_t max_tokens, char *out, int32_t out_cap, fa_stats *st) {
    fa_stats s{};
    std::vector<llama_token> dr;
    std::vector<std::string> phrases, words;
    for (int i = 0; banned && i < n_banned; i++) phrases.emplace_back(banned[i] ? banned[i] : "");
    for (int i = 0; hotwords && i < n_hotwords; i++) words.emplace_back(hotwords[i] ? hotwords[i] : "");
    c->llm.banned = fa::banned_starts(phrases, [c](const std::string &s) { return c->llm.tokenize(s, false); });
    if (draft && c->llm.banned.empty()) dr = c->llm.tokenize(draft, false);
    std::vector<llama_token> forced = prefix.empty() ? std::vector<llama_token>() : c->llm.tokenize(prefix, false);
    fa::Gen gen;
    int32_t r = 0;
    if (n >= fa::kWinLen) {
        // counted from the audio's start as a tick's: a seam from far back writes only the end after its prefix
        r = run(c, pcm, n, forced, true, dr, c->whole_k, fa::tick_cap(max_tokens, (int)forced.size()), gen, s, words);
        // the prefix's text as the tokens spell it, so the cut is measured where they end
        if (r == 0) s.loop_cut = cut_loop(c, c->llm.text(forced), gen);
    }
    c->llm.banned.clear();
    c->llm.hot.clear();
    fill(st, s);
    return r < 0 ? r : put(c->llm.text(gen.tokens), out, out_cap);
}

}  // namespace

extern "C" {

int32_t fa_cpu_info(char *out, int32_t out_cap) {
    std::string s = "hwcaps=";
#if defined(__aarch64__) && defined(__linux__)
    const unsigned long hw = getauxval(AT_HWCAP), hw2 = getauxval(AT_HWCAP2);
    // the kernel's bit numbers (asm/hwcap.h), spelled out: an older NDK's header lacks the newer ones
    const struct { unsigned long word, bit; const char *name; } caps[] = {
        {hw, 1UL << 20, "asimddp"}, {hw, 1UL << 9, "fphp"}, {hw, 1UL << 10, "asimdhp"}, {hw2, 1UL << 13, "i8mm"},
        {hw2, 1UL << 14, "bf16"}, {hw, 1UL << 22, "sve"}, {hw2, 1UL << 1, "sve2"}, {hw2, 1UL << 23, "sme"},
        {hw2, 1UL << 37, "sme2"},
    };
    bool first = true;
    for (const auto &c : caps)
        if (c.word & c.bit) {
            s += first ? "" : ",";
            s += c.name;
            first = false;
        }
    // as DeviceInfo.hwcaps: an ARMv8.0 core's empty field would read like a failed read
    if (first) s += "none";
#else
    s += "n/a";
#endif
    ggml_backend_dev_t dev = ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU);
    if (!dev) {
        s += " variant=none";
    } else {
        auto get = cpu_proc<ggml_backend_get_features_t>(dev, "ggml_backend_get_features");
        Dl_info info;
        const char *lib = get && dladdr((void *)get, &info) && info.dli_fname ? info.dli_fname : "builtin";
        const char *slash = strrchr(lib, '/');
        s += " variant=";
        s += slash ? slash + 1 : lib;
        s += " features=";
        bool any = false;
        for (auto *f = get ? get(ggml_backend_dev_backend_reg(dev)) : nullptr; f && f->name; f++) {
            s += any ? "," : "";
            s += f->name;
            if (strcmp(f->value, "1")) s += std::string("=") + f->value;
            any = true;
        }
        ggml_backend_buffer_type_t rb = fa::repack_buft(dev);
        s += " repack=";
        s += rb ? ggml_backend_buft_name(rb) : "none";
    }
    return put(s, out, out_cap);
}

uint32_t fa_cpu_missing(void) {
#if defined(__aarch64__) && defined(__linux__)
    unsigned long hw = getauxval(AT_HWCAP);
    uint32_t m = 0;
    if (!(hw & (1UL << 20))) m |= FA_CPU_ASIMDDP;  // HWCAP_ASIMDDP
    if (!(hw & (1UL << 10))) m |= FA_CPU_ASIMDHP;  // HWCAP_ASIMDHP
    if (!(hw & (1UL << 9))) m |= FA_CPU_FPHP;      // HWCAP_FPHP
    return m;
#elif defined(__aarch64__) && defined(__APPLE__)
    return 0;
#else
    return FA_CPU_ASIMDDP | FA_CPU_ASIMDHP | FA_CPU_FPHP;
#endif
}

fa_ctx *fa_open(const char *backend_dir, const char *enc_gguf, const char *llm_gguf, int32_t n_threads,
                uint64_t cpumask, uint32_t flags, char *err, size_t err_cap) {
    std::string e;
    auto c = std::make_unique<fa_ctx>();
    ggml_backend_dev_t dev = cpu_device(backend_dir);
    if (!dev) {
        e = "no CPU backend for this CPU";
    } else {
        n_threads = std::max(1, std::min(n_threads, kMaxThreads));
        auto tp_new = cpu_proc<ggml_threadpool_t (*)(ggml_threadpool_params *)>(dev, "ggml_threadpool_new");
        ggml_threadpool_params tpp = ggml_threadpool_params_default(n_threads);
        for (int i = 0; i < 64; i++) tpp.cpumask[i] = (cpumask >> i) & 1;
        // between calls the threads sleep rather than spin on cores the UI and the VAD need
        tpp.poll = 0;
        c->tp = tp_new ? tp_new(&tpp) : nullptr;
        if (!c->tp) e = "no thread pool";
    }
    if (e.empty() && c->enc.load(enc_gguf, flags & FA_REPACK_ENC, n_threads, cpumask, e)) {
        auto set_tp = cpu_proc<void (*)(ggml_backend_t, ggml_threadpool_t)>(dev, "ggml_backend_cpu_set_threadpool");
        auto set_abort = cpu_proc<void (*)(ggml_backend_t, ggml_abort_callback, void *)>(dev, "ggml_backend_set_abort_callback");
        auto set_n = cpu_proc<void (*)(ggml_backend_t, int)>(dev, "ggml_backend_set_n_threads");
        if (set_n) set_n(c->enc.be, n_threads);
        if (set_tp) set_tp(c->enc.be, c->tp);
        if (set_abort) set_abort(c->enc.be, abort_cb, c.get());
        if (c->llm.load(llm_gguf, flags & FA_REPACK_LLM, n_threads, c->tp, e)) {
            llama_set_abort_callback(c->llm.ctx, abort_cb, c.get());
            return c.release();
        }
    }
    if (err && err_cap) snprintf(err, err_cap, "%s", e.c_str());
    fa_close(c.release());
    return nullptr;
}

void fa_close(fa_ctx *ctx) {
    if (!ctx) return;
    ggml_threadpool_t tp = ctx->tp;
    ggml_backend_dev_t dev = ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU);
    delete ctx;  // the backend and the LLM's context use the pool: they go first
    if (tp && dev) {
        auto tp_free = cpu_proc<void (*)(ggml_threadpool_t)>(dev, "ggml_threadpool_free");
        if (tp_free) tp_free(tp);
    }
}

int32_t fa_tick(fa_ctx *c, const float *pcm, int32_t n, int32_t keep, int32_t max_tokens, int32_t final_, char *out,
                int32_t out_cap, fa_stats *st) {
    fa_stats s{};
    keep = std::max(0, keep);
    std::vector<llama_token> prefix, draft;
    if ((int)c->shown.size() > keep) prefix.assign(c->shown.begin(), c->shown.end() - keep);
    draft.assign(c->shown.begin() + prefix.size(), c->shown.end());
    const std::string pfx = c->llm.text(prefix);
    fa::Gen gen;
    // too short to hear anything new: what showed stands, its last keep tokens too
    if (n < fa::kWinLen) {
        std::string text = c->llm.text(c->shown);
        if (final_) c->shown.clear();
        fill(st, s);
        return put(text, out, out_cap);
    }
    int32_t r = run(c, pcm, n, prefix, false, draft, c->tick_k, fa::tick_cap(max_tokens, (int)prefix.size()), gen, s);
    if (r < 0) {
        fill(st, s);
        return r;
    }
    s.loop_cut = cut_loop(c, pfx, gen);
    c->shown = prefix;
    c->shown.insert(c->shown.end(), gen.tokens.begin(), gen.tokens.end());
    std::string text = pfx + c->llm.text(gen.tokens);
    if (final_) c->shown.clear();
    fill(st, s);
    return put(text, out, out_cap);
}

void fa_part_end(fa_ctx *c) { c->shown.clear(); }

int32_t fa_threads(fa_ctx *c, int32_t *tids, int32_t cap) {
#if defined(__linux__)
    int32_t got[kMaxThreads] = {0};
    ggml_init_params ip = {ggml_tensor_overhead() * 4 + ggml_graph_overhead() + 1024, nullptr, false};
    ggml_context *gc = ggml_init(ip);
    if (!gc) return 0;
    ggml_tensor *a = ggml_new_tensor_1d(gc, GGML_TYPE_F32, 1);
    ggml_cgraph *gf = ggml_new_graph(gc);
    ggml_build_forward_expand(gf, ggml_map_custom1(gc, a, put_tid, GGML_N_TASKS_MAX, got));
    // one node: it runs on every thread before an abort pending could stop the graph
    ggml_backend_graph_compute(c->enc.be, gf);
    ggml_free(gc);
    int32_t n = 0;
    for (int i = 0; i < kMaxThreads && n < cap; i++)
        if (got[i] > 0) tids[n++] = got[i];
    return n;
#else
    (void)c, (void)tids, (void)cap;
    return 0;
#endif
}

int32_t fa_decode_whole(fa_ctx *c, const float *pcm, int32_t n, const char *draft, const char *const *banned,
                        int32_t n_banned, const char *const *hotwords, int32_t n_hotwords, int32_t max_tokens, char *out,
                        int32_t out_cap, fa_stats *st) {
    return block(c, pcm, n, "", draft, banned, n_banned, hotwords, n_hotwords, max_tokens, out, out_cap, st);
}

int32_t fa_decode_seam(fa_ctx *c, const float *pcm, int32_t n, const char *prefix, const char *draft,
                       const char *const *banned, int32_t n_banned, const char *const *hotwords, int32_t n_hotwords,
                       int32_t max_tokens, char *out, int32_t out_cap, fa_stats *st) {
    return block(c, pcm, n, prefix ? prefix : "", draft, banned, n_banned, hotwords, n_hotwords, max_tokens, out, out_cap, st);
}

void fa_abort(fa_ctx *c) {
    if (c) c->aborted = true;
}

void fa_reset_abort(fa_ctx *c) {
    if (c) c->aborted = false;
}

}  // extern "C"
