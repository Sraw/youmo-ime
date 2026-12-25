/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// fa-parts: what each part of the encoder's call takes (0.8.1's audit, E-android-07-well-02): the sound's features,
// the places' sines, the graph. The work hangs on the length alone, so the sound is noise.
//
//   fa-parts <funasr-encoder.gguf> [threads] [rounds]

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <cstdlib>
#include <string>
#include <vector>

#include "fa-impl.h"

namespace {

using clk = std::chrono::steady_clock;

double ms(clk::time_point a) { return std::chrono::duration<double, std::milli>(clk::now() - a).count(); }

double at(std::vector<double> v, double p) {
    std::sort(v.begin(), v.end());
    return v[std::min(v.size() - 1, (size_t)(p * v.size()))];
}

// fa-encoder.cpp's add_posenc, which is its own
void posenc(std::vector<float> &x, int T, int depth) {
    double inc = log(10000.0) / (depth / 2.0 - 1.0);
    for (int t = 0; t < T; t++)
        for (int i = 0; i < depth / 2; i++) {
            double st = (t + 1) * exp(i * -inc);
            x[(size_t)t * depth + i] += (float)sin(st);
            x[(size_t)t * depth + depth / 2 + i] += (float)cos(st);
        }
}

}  // namespace

int main(int argc, char **argv) {
    const int threads = argc > 2 ? atoi(argv[2]) : 4, rounds = argc > 3 ? atoi(argv[3]) : 10;
    fa::Encoder enc;
    std::string err;
    if (argc < 2 || !enc.load(argv[1], true, threads, 0, err)) {
        fprintf(stderr, "fa-parts: %s\n", err.c_str());
        return 1;
    }
    ggml_backend_cpu_set_n_threads(enc.be, threads);
    printf("seconds\tfeatures ms\tp95\tsines ms\tencoder with sines ms\tp95\tfeatures' share\n");
    for (int s : {2, 4, 8, 15}) {
        std::vector<float> pcm((size_t)s * fa::kRate);
        unsigned seed = 1;
        for (auto &v : pcm) v = ((seed = seed * 1103515245 + 12345) >> 16 & 0x7fff) / 32768.0f * 0.2f - 0.1f;
        std::vector<double> f, p, e;
        for (int r = 0; r <= rounds; r++) {
            int T = 0, D = 0;
            auto a = clk::now();
            auto fb = fa::fbank(pcm.data(), pcm.size(), T);
            const double fm = ms(a);
            auto x = fb;
            a = clk::now();
            posenc(x, T, fa::kFbankDim);
            const double pm = ms(a);
            std::vector<float> out;
            a = clk::now();
            if (enc.run(std::move(fb), T, out, D) != GGML_STATUS_SUCCESS) return 1;
            if (r == 0) continue;
            f.push_back(fm), p.push_back(pm), e.push_back(ms(a));
        }
        printf("%d\t%.2f\t%.2f\t%.2f\t%.1f\t%.1f\t%.1f%%\n", s, at(f, .5), at(f, .95), at(p, .5), at(e, .5), at(e, .95),
               100 * at(f, .5) / (at(f, .5) + at(e, .5)));
    }
    return 0;
}
