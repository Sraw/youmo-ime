/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <fcntl.h>
#include <unistd.h>

#include <algorithm>
#include <cmath>
#include <cstdio>
#include <cstring>
#include <stdexcept>
#include <vector>

#include "fa-impl.h"
#include "gguf.h"

namespace fa {
namespace {

const float LN_EPS = 1e-5f;
const int kGraphNodes = 32768;

ggml_tensor *lin(ggml_context *c, ggml_tensor *w, ggml_tensor *b, ggml_tensor *x) {
    auto y = ggml_mul_mat(c, w, x);
    return b ? ggml_add(c, y, b) : y;
}

ggml_tensor *lnorm(ggml_context *c, ggml_tensor *x, ggml_tensor *g, ggml_tensor *b) {
    return ggml_add(c, ggml_mul(c, ggml_norm(c, x, LN_EPS), g), b);
}

void add_posenc(std::vector<float> &x, int T, int depth) {
    double inc = log(10000.0) / (depth / 2.0 - 1.0);
    for (int t = 0; t < T; t++) {
        double pos = t + 1;
        for (int i = 0; i < depth / 2; i++) {
            double its = exp(i * -inc), st = pos * its;
            x[(size_t)t * depth + i] += (float)sin(st);
            x[(size_t)t * depth + depth / 2 + i] += (float)cos(st);
        }
    }
}

ggml_context *graph_ctx() {
    ggml_init_params p = {ggml_tensor_overhead() * kGraphNodes + ggml_graph_overhead_custom(kGraphNodes, false), nullptr, true};
    return ggml_init(p);
}

}  // namespace

ggml_backend_buffer_type_t repack_buft(ggml_backend_dev_t dev) {
    auto get_extra = (ggml_backend_dev_get_extra_bufts_t)ggml_backend_reg_get_proc_address(
        ggml_backend_dev_backend_reg(dev), "ggml_backend_dev_get_extra_bufts");
    ggml_backend_buffer_type_t rb = nullptr;
    for (auto *b = get_extra ? get_extra(dev) : nullptr; b && *b; b++) {
        const char *name = ggml_backend_buft_name(*b);
        if (!strcmp(name, "CPU_KLEIDIAI")) return *b;
        if (!strcmp(name, "CPU_REPACK")) rb = *b;
    }
    return rb;
}

ggml_tensor *Encoder::g(const std::string &name) {
    auto it = t.find(name);
    if (it == t.end()) throw std::runtime_error("encoder: no tensor " + name);
    return it->second;
}

bool Encoder::load(const char *path, bool repack, int n_threads, uint64_t cpumask, std::string &err) {
    ggml_context *meta = nullptr;
    gguf_init_params gp = {true, &meta};
    gguf_context *gg = gguf_init_from_file(path, gp);
    if (!gg) {
        err = std::string("cannot read ") + path;
        return false;
    }
    // gguf_get_val_u32 asserts, ending the process, on a value of another type
    bool bad = false;
    auto rd = [&](const char *k, int d) {
        int64_t i = gguf_find_key(gg, k);
        if (i < 0) return d;
        if (gguf_get_kv_type(gg, i) != GGUF_TYPE_UINT32) {
            bad = true;
            return d;
        }
        return (int)gguf_get_val_u32(gg, i);
    };
    d_model = rd("funasr.enc.output_size", 512);
    n_head = rd("funasr.enc.attention_heads", 4);
    num_blocks = rd("funasr.enc.num_blocks", 50);
    tp_blocks = rd("funasr.enc.tp_blocks", 20);
    kernel = rd("funasr.enc.kernel_size", 11);
    adp_llm = rd("funasr.adp.llm_dim", 1024);
    adp_layers = rd("funasr.adp.n_layer", 2);
    adp_head = rd("funasr.adp.attention_heads", 8);
    if (bad) {
        err = std::string(path) + ": a hyperparameter not a uint32";
        gguf_free(gg);
        ggml_free(meta);
        return false;
    }

    ggml_backend_dev_t dev = ggml_backend_dev_by_type(GGML_BACKEND_DEVICE_TYPE_CPU);
    ggml_backend_buffer_type_t rb = nullptr;
    if (repack) {
        rb = repack_buft(dev);
        if (!rb) {
            err = "no repack buffer type";
            gguf_free(gg);
            ggml_free(meta);
            return false;
        }
    }
    const int64_t n = gguf_get_n_tensors(gg);
    ggml_init_params ip = {(size_t)(n + 8) * ggml_tensor_overhead(), nullptr, true};
    cx[0] = ggml_init(ip);
    cx[1] = ggml_init(ip);
    std::vector<ggml_tensor *> dst(n);
    for (int64_t i = 0; i < n; i++) {
        const char *nm = gguf_get_tensor_name(gg, i);
        ggml_tensor *mt = ggml_get_tensor(meta, nm);
        if (!mt) {
            err = std::string(path) + ": no tensor " + nm;
            gguf_free(gg);
            ggml_free(meta);
            return false;
        }
        int k = (rb && mt->type == GGML_TYPE_Q8_0 && ggml_n_dims(mt) == 2 && mt->ne[1] % 4 == 0) ? 1 : 0;
        n_repacked += k;
        ggml_tensor *d = ggml_dup_tensor(cx[k], mt);
        ggml_set_name(d, nm);
        t[nm] = d;
        dst[i] = d;
    }
    buf[0] = ggml_backend_alloc_ctx_tensors_from_buft(cx[0], ggml_backend_cpu_buffer_type());
    if (n_repacked) buf[1] = ggml_backend_alloc_ctx_tensors_from_buft(cx[1], rb);
    // ggml has no Q8_0 layout for every CPU (none of x86's), says so by no traits alone, and setting such a weight crashes
    bool laid_out = true;
    for (ggml_tensor *w = ggml_get_first_tensor(cx[1]); buf[1] && w; w = ggml_get_next_tensor(cx[1], w)) laid_out &= w->extra != nullptr;
    if (!laid_out) {
        ggml_backend_buffer_free(buf[1]);
        for (ggml_tensor *w = ggml_get_first_tensor(cx[1]); w; w = ggml_get_next_tensor(cx[1], w)) {
            w->buffer = nullptr;
            w->data = w->extra = nullptr;
        }
        n_repacked = 0;
        buf[1] = ggml_backend_alloc_ctx_tensors_from_buft(cx[1], ggml_backend_cpu_buffer_type());
    }
    int fd = open(path, O_RDONLY | O_CLOEXEC);
    bool ok = fd >= 0 && buf[0] && (buf[1] || !ggml_get_first_tensor(cx[1]));
    const uint64_t off0 = gguf_get_data_offset(gg);
    // a repack buffer converts each weight on the thread that sets it: KleidiAI's requantizing is ~0.3 s on one. Several
    // threads may set tensors only while each set touches its own tensor alone, as at the pinned llama.cpp: recheck on a new pin
    const int nth = std::clamp(n_threads, 1, 4);
    std::vector<std::vector<char>> data(nth);
    ok = ok && parallel_for(n, nth, cpumask, [&](int64_t i, int w) {
        size_t sz = ggml_nbytes(dst[i]);
        data[w].resize(sz);
        if (!pread_full(fd, data[w].data(), sz, off0 + gguf_get_tensor_offset(gg, i))) return false;
        ggml_backend_tensor_set(dst[i], data[w].data(), 0, sz);
        return true;
    });
    if (fd >= 0) close(fd);
    gguf_free(gg);
    ggml_free(meta);
    if (!ok) {
        err = std::string("cannot load ") + path;
        return false;
    }

    be = ggml_backend_dev_init(dev, nullptr);
    ga = ggml_gallocr_new(ggml_backend_cpu_buffer_type());
    if (!be || !ga) {
        err = "no CPU backend";
        return false;
    }
    // every tensor the graph names, looked up once here: a pack missing one fails to load rather than ends the process
    ggml_context *c = graph_ctx();
    try {
        graph(c, ggml_new_tensor_2d(c, GGML_TYPE_F32, kFbankDim, 16), 16);
    } catch (const std::exception &e) {
        err = e.what();
        ok = false;
    }
    ggml_free(c);
    return ok;
}

ggml_tensor *Encoder::graph(ggml_context *c, ggml_tensor *inp, int T) {
    auto sanm_attn = [&](const std::string &p, ggml_tensor *x) {
        const int D = d_model, H = n_head, dk = D / H, K = kernel;
        ggml_tensor *qkv = lin(c, g(p + "linear_q_k_v.weight"), g(p + "linear_q_k_v.bias"), x);
        size_t nb1 = qkv->nb[1];
        ggml_tensor *q = ggml_cont(c, ggml_view_2d(c, qkv, D, T, nb1, 0));
        ggml_tensor *k = ggml_cont(c, ggml_view_2d(c, qkv, D, T, nb1, (size_t)D * sizeof(float)));
        ggml_tensor *v = ggml_cont(c, ggml_view_2d(c, qkv, D, T, nb1, (size_t)2 * D * sizeof(float)));
        const int pad = (K - 1) / 2;
        ggml_tensor *fk = g(p + "fsmn_block.weight");
        ggml_tensor *vp = ggml_pad_ext(c, v, 0, 0, pad, pad, 0, 0, 0, 0);
        ggml_tensor *fsmn = v;
        for (int j = 0; j < K; j++) {
            auto sl = ggml_view_2d(c, vp, D, T, vp->nb[1], (size_t)j * vp->nb[1]);
            auto wj = ggml_view_1d(c, fk, D, (size_t)j * fk->nb[1]);
            fsmn = ggml_add(c, fsmn, ggml_mul(c, ggml_cont(c, sl), wj));
        }
        q = ggml_permute(c, ggml_reshape_3d(c, q, dk, H, T), 0, 2, 1, 3);
        k = ggml_permute(c, ggml_reshape_3d(c, k, dk, H, T), 0, 2, 1, 3);
        ggml_tensor *vh = ggml_cont(c, ggml_permute(c, ggml_reshape_3d(c, v, dk, H, T), 1, 2, 0, 3));
        ggml_tensor *kq = ggml_soft_max(c, ggml_scale(c, ggml_mul_mat(c, k, q), 1.0f / sqrtf((float)dk)));
        ggml_tensor *o = ggml_cont_2d(c, ggml_permute(c, ggml_mul_mat(c, vh, kq), 0, 2, 1, 3), D, T);
        return ggml_add(c, lin(c, g(p + "linear_out.weight"), g(p + "linear_out.bias"), o), fsmn);
    };
    auto ffn = [&](const std::string &p, ggml_tensor *x) {
        auto h = lnorm(c, x, g(p + "norm2.weight"), g(p + "norm2.bias"));
        h = lin(c, g(p + "feed_forward.w_1.weight"), g(p + "feed_forward.w_1.bias"), h);
        h = ggml_relu(c, h);
        h = lin(c, g(p + "feed_forward.w_2.weight"), g(p + "feed_forward.w_2.bias"), h);
        return ggml_add(c, x, h);
    };
    auto sanm_layer = [&](const std::string &p, ggml_tensor *x, bool res) {
        auto h = lnorm(c, x, g(p + "norm1.weight"), g(p + "norm1.bias"));
        auto sa = sanm_attn(p + "self_attn.", h);
        return ffn(p, res ? ggml_add(c, x, sa) : sa);
    };
    auto adp_layer = [&](const std::string &p, ggml_tensor *x) {
        const int D = adp_llm, H = adp_head, dk = D / H;
        auto h = lnorm(c, x, g(p + "norm1.weight"), g(p + "norm1.bias"));
        auto q = ggml_permute(c, ggml_reshape_3d(c, lin(c, g(p + "self_attn.linear_q.weight"), g(p + "self_attn.linear_q.bias"), h), dk, H, T), 0, 2, 1, 3);
        auto k = ggml_permute(c, ggml_reshape_3d(c, lin(c, g(p + "self_attn.linear_k.weight"), g(p + "self_attn.linear_k.bias"), h), dk, H, T), 0, 2, 1, 3);
        auto vh = ggml_cont(c, ggml_permute(c, ggml_reshape_3d(c, lin(c, g(p + "self_attn.linear_v.weight"), g(p + "self_attn.linear_v.bias"), h), dk, H, T), 1, 2, 0, 3));
        auto kq = ggml_soft_max(c, ggml_scale(c, ggml_mul_mat(c, k, q), 1.0f / sqrtf((float)dk)));
        auto o = ggml_cont_2d(c, ggml_permute(c, ggml_mul_mat(c, vh, kq), 0, 2, 1, 3), D, T);
        return ffn(p, ggml_add(c, x, lin(c, g(p + "self_attn.linear_out.weight"), g(p + "self_attn.linear_out.bias"), o)));
    };
    ggml_tensor *x = sanm_layer("audio_encoder.encoders0.0.", inp, false);
    for (int i = 0; i < num_blocks - 1; i++) x = sanm_layer("audio_encoder.encoders." + std::to_string(i) + ".", x, true);
    x = lnorm(c, x, g("audio_encoder.after_norm.weight"), g("audio_encoder.after_norm.bias"));
    for (int i = 0; i < tp_blocks; i++) x = sanm_layer("audio_encoder.tp_encoders." + std::to_string(i) + ".", x, true);
    x = lnorm(c, x, g("audio_encoder.tp_norm.weight"), g("audio_encoder.tp_norm.bias"));
    x = lin(c, g("audio_adaptor.linear1.weight"), g("audio_adaptor.linear1.bias"), x);
    x = ggml_relu(c, x);
    x = lin(c, g("audio_adaptor.linear2.weight"), g("audio_adaptor.linear2.bias"), x);
    for (int i = 0; i < adp_layers; i++) x = adp_layer("audio_adaptor.blocks." + std::to_string(i) + ".", x);
    return x;
}

ggml_status Encoder::run(std::vector<float> fb, int T, std::vector<float> &out, int &Dout) {
    const int F = kFbankDim;
    float sc = sqrtf((float)d_model);
    for (auto &v : fb) v *= sc;
    add_posenc(fb, T, F);
    ggml_context *c = graph_ctx();
    ggml_tensor *inp = ggml_new_tensor_2d(c, GGML_TYPE_F32, F, T);
    ggml_set_input(inp);
    ggml_tensor *x = graph(c, inp, T);
    ggml_set_output(x);
    ggml_cgraph *gf = ggml_new_graph_custom(c, kGraphNodes, false);
    ggml_build_forward_expand(gf, x);
    ggml_status st = GGML_STATUS_ALLOC_FAILED;
    if (ggml_gallocr_alloc_graph(ga, gf)) {
        ggml_backend_tensor_set(inp, fb.data(), 0, ggml_nbytes(inp));
        st = ggml_backend_graph_compute(be, gf);
        if (st == GGML_STATUS_SUCCESS) {
            Dout = (int)x->ne[0];
            out.resize((size_t)Dout * T);
            ggml_backend_tensor_get(x, out.data(), 0, ggml_nbytes(x));
        }
    }
    ggml_free(c);
    return st;
}

Encoder::~Encoder() {
    if (ga) ggml_gallocr_free(ga);
    if (be) ggml_backend_free(be);
    for (auto *b : buf)
        if (b) ggml_backend_buffer_free(b);
    for (auto *c : cx)
        if (c) ggml_free(c);
}

}  // namespace fa
