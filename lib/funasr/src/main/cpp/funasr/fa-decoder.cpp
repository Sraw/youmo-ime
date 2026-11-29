/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <algorithm>
#include <cmath>

#include "fa-impl.h"

namespace fa {

bool Llm::load(const char *path, bool repack, int n_threads, ggml_threadpool_t tp, std::string &err) {
    llama_model_params mp = llama_model_default_params();
    mp.n_gpu_layers = 0;
    mp.use_extra_bufts = repack;
    model = llama_model_load_from_file(path, mp);
    if (!model) {
        err = std::string("cannot load ") + path;
        return false;
    }
    vocab = llama_model_get_vocab(model);
    llama_context_params cp = llama_context_default_params();
    // the whole KV is resident, so no larger than a 40 s seam needs: ~83 audio embeddings, ~35 prompt and suffix
    // tokens, at most 324 generated with its prefix; run() leaves hotwords out that would not fit. A q8_0 KV wrote worse
    // text for 27 MB less
    cp.n_ctx = 512;
    cp.n_batch = cp.n_ubatch = 512;
    cp.n_threads = cp.n_threads_batch = n_threads;
    cp.no_perf = true;
    ctx = llama_init_from_model(model, cp);
    if (!ctx) {
        err = "cannot make the LLM's context";
        return false;
    }
    if (tp) llama_attach_threadpool(ctx, tp, tp);
    // FunASRNano.get_prompt()'s, 语音转写成中文
    pre = tokenize("<|im_start|>system\nYou are a helpful assistant.<|im_end|>\n<|im_start|>user\n语音转写成中文：", true);
    suf = tokenize("<|im_end|>\n<|im_start|>assistant\n", true);
    // FunASRNano.get_prompt()'s with hotwords; the words are tokenized apart, as plain text, and split no differently
    hot_head = tokenize("<|im_start|>system\nYou are a helpful assistant.<|im_end|>\n<|im_start|>user\n"
                        "请结合上下文信息，更加准确地完成语音转写任务。如果没有相关信息，我们会留空。\n\n\n"
                        "**上下文信息：**\n\n\n热词列表：[",
                        true);
    hot_tail = tokenize("]\n语音转写成中文：", false);
    return true;
}

Llm::~Llm() {
    if (ctx) llama_free(ctx);
    if (model) llama_model_free(model);
}

std::vector<llama_token> Llm::tokenize(const std::string &s, bool special) const {
    int n = -llama_tokenize(vocab, s.c_str(), (int32_t)s.size(), nullptr, 0, false, special);
    std::vector<llama_token> v(std::max(n, 0));
    if (n > 0) llama_tokenize(vocab, s.c_str(), (int32_t)s.size(), v.data(), n, false, special);
    return v;
}

std::string Llm::piece(llama_token t) const {
    char buf[256];
    int k = llama_token_to_piece(vocab, t, buf, sizeof(buf), 0, true);
    return k > 0 ? std::string(buf, k) : std::string();
}

std::string Llm::text(const std::vector<llama_token> &t) const {
    std::string s;
    for (auto x : t) s += piece(x);
    return s;
}

namespace {

int decode_at(llama_context *ctx, int n, llama_token *tok, float *embd, int &n_past, int first_logits) {
    std::vector<llama_pos> pos(n);
    std::vector<int32_t> nsid(n, 1);
    llama_seq_id s0 = 0;
    std::vector<llama_seq_id *> sid(n, &s0);
    std::vector<int8_t> lg(n, 0);
    for (int i = 0; i < n; i++) {
        pos[i] = n_past + i;
        lg[i] = i >= first_logits;
    }
    llama_batch b = {n, tok, embd, pos.data(), nsid.data(), sid.data(), lg.data()};
    int r = llama_decode(ctx, b);
    if (r == 0) n_past += n;
    return r;
}

}  // namespace

int Llm::prompt(const float *embd, int n_aud, int dim) {
    if (dim != llama_model_n_embd(model)) return -1;  // an encoder pack of another LLM's width
    std::vector<llama_token> want = pre;
    if (!hot.empty()) {
        want = hot_head;
        want.insert(want.end(), hot.begin(), hot.end());
        want.insert(want.end(), hot_tail.begin(), hot_tail.end());
    }
    auto mem = llama_get_memory(ctx);
    size_t k = 0;
    while (k < cached.size() && k < want.size() && cached[k] == want[k]) k++;
    if (k == 0) llama_memory_clear(mem, true);
    else llama_memory_seq_rm(mem, 0, (llama_pos)k, -1);
    n_past = (int)k;
    cached.resize(k);
    if (k < want.size()) {
        int n = (int)(want.size() - k);
        if (int r = decode_at(ctx, n, want.data() + k, nullptr, n_past, n)) {
            cached.clear();
            return r;
        }
    }
    cached = want;
    return decode_at(ctx, n_aud, nullptr, const_cast<float *>(embd), n_past, n_aud);
}

int Llm::decode(const llama_token *t, int n, int first_logits) {
    return decode_at(ctx, n, const_cast<llama_token *>(t), nullptr, n_past, first_logits);
}

llama_token Llm::pick(int i) {
    const float *lg = llama_get_logits_ith(ctx, i);
    if (!lg) return llama_vocab_eos(vocab);
    const int nv = llama_vocab_n_tokens(vocab);
    for (auto b : banned) {
        if (b >= 0 && b < nv) const_cast<float *>(lg)[b] = -INFINITY;
    }
    // the first of equal maxima, as llama.cpp's greedy sampler
    int best = 0;
    for (int k = 1; k < nv; k++)
        if (lg[k] > lg[best]) best = k;
    return best;
}

bool Llm::eog(llama_token t) { return llama_vocab_is_eog(vocab, t); }

void Llm::keep(int pos) {
    llama_memory_seq_rm(llama_get_memory(ctx), 0, (llama_pos)pos, -1);
    n_past = pos;
}

}  // namespace fa
