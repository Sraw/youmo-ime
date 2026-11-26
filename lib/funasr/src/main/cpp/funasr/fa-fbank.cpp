/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <cmath>
#include <cstring>

#include "fa-impl.h"

// Fun-ASR's front end as funasr-cli has it, operation for operation: the outputs are compared with its token for token.
namespace fa {
namespace {

const int SHIFT = 160, NFFT = 512, NMEL = 80, LFR_M = 7, LFR_N = 6;
const float PREEMPH = 0.97f, LOWF = 20.0f, HIGHF = 8000.0f;

inline float mel(float f) { return 1127.0f * logf(1.0f + f / 700.0f); }

void fft(std::vector<float> &re, std::vector<float> &im, int n) {
    for (int i = 1, j = 0; i < n; i++) {
        int b = n >> 1;
        for (; j & b; b >>= 1) j ^= b;
        j ^= b;
        if (i < j) {
            std::swap(re[i], re[j]);
            std::swap(im[i], im[j]);
        }
    }
    for (int len = 2; len <= n; len <<= 1) {
        double a = -2.0 * M_PI / len;
        float wr = cosf(a), wi = sinf(a);
        for (int i = 0; i < n; i += len) {
            float cr = 1, ci = 0;
            for (int k = 0; k < len / 2; k++) {
                float ur = re[i + k], ui = im[i + k];
                float vr = re[i + k + len / 2] * cr - im[i + k + len / 2] * ci,
                      vi = re[i + k + len / 2] * ci + im[i + k + len / 2] * cr;
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + len / 2] = ur - vr;
                im[i + k + len / 2] = ui - vi;
                float n2 = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = n2;
            }
        }
    }
}

}  // namespace

std::vector<float> fbank(const float *pcm, size_t n, int &T_out) {
    std::vector<float> wav(pcm, pcm + n);
    for (auto &v : wav) v *= 32768.0f;
    std::vector<float> win(kWinLen);
    for (int i = 0; i < kWinLen; i++) win[i] = 0.54f - 0.46f * cosf(2.0f * M_PI * i / (kWinLen - 1));
    const int NBIN = NFFT / 2 + 1;
    float bw = (float)kRate / NFFT, ml = mel(LOWF), mh = mel(HIGHF), dm = (mh - ml) / (NMEL + 1);
    std::vector<std::vector<float>> fb(NMEL, std::vector<float>(NBIN, 0.0f));
    for (int m = 0; m < NMEL; m++) {
        float L = ml + m * dm, C = ml + (m + 1) * dm, R = ml + (m + 2) * dm;
        for (int k = 0; k < NBIN; k++) {
            float mf = mel(bw * k);
            if (mf > L && mf < R) fb[m][k] = mf <= C ? (mf - L) / (C - L) : (R - mf) / (R - C);
        }
    }
    int N = (int)wav.size();
    int T = (N - kWinLen) / SHIFT + 1;
    std::vector<std::vector<float>> feat(T, std::vector<float>(NMEL));
    std::vector<float> re(NFFT), im(NFFT), fr(kWinLen);
    const float fl = 1.1920929e-07f;
    for (int t = 0; t < T; t++) {
        const float *s = wav.data() + t * SHIFT;
        double mn = 0;
        for (int i = 0; i < kWinLen; i++) mn += s[i];
        mn /= kWinLen;
        for (int i = 0; i < kWinLen; i++) fr[i] = s[i] - (float)mn;
        for (int i = kWinLen - 1; i > 0; i--) fr[i] -= PREEMPH * fr[i - 1];
        fr[0] -= PREEMPH * fr[0];
        for (int i = 0; i < NFFT; i++) {
            re[i] = i < kWinLen ? fr[i] * win[i] : 0.0f;
            im[i] = 0.0f;
        }
        fft(re, im, NFFT);
        for (int m = 0; m < NMEL; m++) {
            float e = 0;
            for (int k = 0; k < NBIN; k++)
                if (fb[m][k] > 0) e += fb[m][k] * (re[k] * re[k] + im[k] * im[k]);
            feat[t][m] = logf(e > fl ? e : fl);
        }
    }
    const int pad = (LFR_M - 1) / 2;
    int T_lfr = (T + LFR_N - 1) / LFR_N;
    std::vector<std::vector<float>> pd;
    pd.reserve(T + pad + LFR_M);
    for (int i = 0; i < pad; i++) pd.push_back(feat[0]);
    for (int t = 0; t < T; t++) pd.push_back(feat[t]);
    while ((int)pd.size() < (T_lfr - 1) * LFR_N + LFR_M) pd.push_back(feat[T - 1]);
    int D = LFR_M * NMEL;
    std::vector<float> out((size_t)T_lfr * D);
    for (int i = 0; i < T_lfr; i++)
        for (int j = 0; j < LFR_M; j++) memcpy(&out[(size_t)i * D + j * NMEL], pd[i * LFR_N + j].data(), NMEL * sizeof(float));
    T_out = T_lfr;
    return out;
}

int audio_tokens(int T) {
    int ol = 1 + (T - 3 + 2) / 2;
    ol = 1 + (ol - 3 + 2) / 2;
    return (ol - 1) / 2 + 1;
}

}  // namespace fa
