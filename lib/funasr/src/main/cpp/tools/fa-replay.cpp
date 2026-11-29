/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

// fa-replay: the runtime (fa.h) over a list of 16 kHz mono 16-bit wavs, on a host, printing what funasr-cli printed in
// its list mode, so the two compare line for line (host-golden.sh) and voice-eval's scripts read either.
//
//   whole blocks:  fa-replay --enc E -m M -l list [--draft idx<TAB>text.tsv]           (funasr-cli --tick 999 --segmax 999)
//   ticks:         fa-replay --enc E -m M -l list --tick 2.0 [--keep 6] [--segmax 8]
//   P idx part upto_s now_s enc prefill dec ntok n_suffix final text, then E idx length_s now_s
//
// --hot: whole blocks with the list's second field as their hotwords, 「a, b」 or voice-eval's 「热词列表：[a, b]\n」.
// --no-draft: no draft verification (funasr-cli without FUNASR_SPEC). --abort-test pct: fa_abort from another thread
// pct% into each item's whole block (by an unaborted run's time) and into a tick; A idx whole_code whole_ms tick_code
// tick_ms same|DIFFERENT kept|LOST abort_at_ms.
// --seam: each list line wav<TAB>from<TAB>to<TAB>prefix[<TAB>hotwords], samples [from, to) by fa_decode_seam (the cap
// 4 + 8 a second of them); B idx code text enc prefill dec ntok hit_cap, and kept|LOST: a part's prefix (fa_tick's)
// set before it is there after.

#include <atomic>
#include <chrono>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <functional>
#include <map>
#include <string>
#include <thread>
#include <vector>

#include "fa-impl.h"

namespace {

using clk = std::chrono::steady_clock;

double secs(clk::time_point a, clk::time_point b) { return std::chrono::duration<double>(b - a).count(); }

bool read_wav(const std::string &path, std::vector<float> &out) {
    std::ifstream f(path, std::ios::binary);
    std::vector<char> d((std::istreambuf_iterator<char>(f)), std::istreambuf_iterator<char>());
    if (d.size() < 12 || memcmp(d.data(), "RIFF", 4) || memcmp(d.data() + 8, "WAVE", 4)) return false;
    auto u16 = [&](size_t o) { return (uint32_t)(uint8_t)d[o] | (uint32_t)(uint8_t)d[o + 1] << 8; };
    auto u32 = [&](size_t o) { return u16(o) | u16(o + 2) << 16; };
    bool fmt_ok = false;
    for (size_t o = 12; o + 8 <= d.size();) {
        uint32_t sz = u32(o + 4);
        if (!memcmp(d.data() + o, "fmt ", 4) && o + 24 <= d.size())
            fmt_ok = u16(o + 8) == 1 && u16(o + 10) == 1 && u32(o + 12) == fa::kRate && u16(o + 22) == 16;
        if (!memcmp(d.data() + o, "data", 4)) {
            if (!fmt_ok) return false;
            size_t n = std::min<size_t>(sz, d.size() - o - 8) / 2;
            out.resize(n);
            // what miniaudio's s16 to f32 gives funasr-cli: x / 32768
            for (size_t i = 0; i < n; i++) out[i] = (int16_t)u16(o + 8 + 2 * i) / 32768.0f;
            return true;
        }
        o += 8 + sz + (sz & 1);
    }
    return false;
}

std::string clean(std::string s) {
    for (auto &c : s)
        if (c == '\n' || c == '\t') c = ' ';
    return s;
}

std::map<int, std::string> read_drafts(const char *path) {
    std::map<int, std::string> m;
    std::ifstream f(path);
    std::string line;
    while (std::getline(f, line)) {
        size_t tab = line.find('\t');
        if (tab == std::string::npos) continue;
        std::string s = line.substr(tab + 1);
        while (!s.empty() && (s.back() == '\r' || s.back() == '\n')) s.pop_back();
        m[atoi(line.c_str())] = s;
    }
    return m;
}

struct Totals {
    double enc = 0, prefill = 0, dec = 0;
    long calls = 0, draft = 0, accepted = 0, cuts = 0;
    void add(const fa_stats &s) {
        enc += s.enc_ms;
        prefill += s.prefill_ms;
        dec += s.dec_ms;
        calls++;
        draft += s.n_draft;
        accepted += s.n_accepted;
        cuts += s.loop_cut;
    }
};

// funasr-cli's run_ticks: a virtual clock, a tick taking the audio heard by then, a slow tick delaying the next
void ticks(fa_ctx *c, int idx, const std::vector<float> &w, double tick, int keep, double segmax, Totals &tot) {
    const double FS = fa::kRate, L = w.size() / FS;
    double now = 0;
    size_t base = 0;
    int part = 0;
    std::vector<char> out(16384);
    while (base < w.size()) {
        size_t end = std::min(w.size(), base + (size_t)(segmax * FS));
        double endS = end / FS, due = base / FS + tick;
        int nt = 0;
        auto wall0 = clk::now();
        while (true) {
            now = std::max(now, std::min(due, endS));
            double upS = std::min(now, endS);
            size_t upto = upS >= endS ? end : std::min(end, (size_t)llround(upS * FS));
            if (++nt > (int)(segmax / tick) + 8 || secs(wall0, clk::now()) > 120) {
                if (upto < end) fprintf(stderr, "X\t%d\t%d\tcapped\n", idx, part);
                upto = end;
            }
            bool fin = upto >= end;
            int n_pre = (int)c->llm.suf.size() + std::max(0, (int)c->shown.size() - keep);
            fa_stats st{};
            auto a = clk::now();
            int r = fa_tick(c, w.data() + base, (int)(upto - base), keep, fa::part_tokens((int64_t)(upto - base)), fin,
                            out.data(), (int)out.size(), &st);
            now += secs(a, clk::now());
            if (r < 0) {
                fprintf(stderr, "tick failed %d\n", r);
                exit(1);
            }
            tot.add(st);
            if (st.loop_cut) fprintf(stderr, "H\t%d\t%d\t%.3f\n", idx, part, upto / FS);
            printf("P\t%d\t%d\t%.3f\t%.3f\t%.1f\t%.1f\t%.1f\t%d\t%d\t%d\t%s\n", idx, part, upto / FS, now, st.enc_ms,
                   st.prefill_ms, st.dec_ms, st.n_tokens, n_pre, fin ? 1 : 0, clean(std::string(out.data(), r)).c_str());
            if (fin) break;
            due = upto / FS + tick;
        }
        base = end;
        part++;
    }
    printf("E\t%d\t%.3f\t%.3f\n", idx, L, now);
    fflush(stdout);
}

// 「a, b」 or 「热词列表：[a, b]\n」 to its words
std::vector<std::string> hot_list(std::string f) {
    size_t l = f.find('['), r = f.rfind(']');
    if (l != std::string::npos && r != std::string::npos && r > l) f = f.substr(l + 1, r - l - 1);
    std::vector<std::string> out;
    for (size_t i = 0; i <= f.size();) {
        size_t j = f.find(", ", i);
        if (j == std::string::npos) j = f.size();
        if (j > i) out.push_back(f.substr(i, j - i));
        i = j + 2;
    }
    return out;
}

void whole(fa_ctx *c, int idx, const std::vector<float> &w, const char *draft, const std::vector<std::string> &hot,
           Totals &tot) {
    std::vector<char> out(16384);
    fa_stats st{};
    std::vector<const char *> hp;
    for (auto &h : hot) hp.push_back(h.c_str());
    auto a = clk::now();
    int r = fa_decode_whole(c, w.data(), (int)w.size(), draft, nullptr, 0, hp.data(), (int)hp.size(),
                            fa::part_tokens((int64_t)w.size()), out.data(), (int)out.size(), &st);
    double now = w.size() / (double)fa::kRate + secs(a, clk::now());
    if (r < 0) {
        fprintf(stderr, "whole failed %d\n", r);
        exit(1);
    }
    tot.add(st);
    if (st.loop_cut) fprintf(stderr, "H\t%d\t0\t%.3f\n", idx, w.size() / (double)fa::kRate);
    printf("P\t%d\t0\t%.3f\t%.3f\t%.1f\t%.1f\t%.1f\t%d\t%d\t1\t%s\n", idx, w.size() / (double)fa::kRate, now, st.enc_ms,
           st.prefill_ms, st.dec_ms, st.n_tokens, (int)c->llm.suf.size(), clean(std::string(out.data(), r)).c_str());
    printf("E\t%d\t%.3f\t%.3f\n", idx, w.size() / (double)fa::kRate, now);
    fflush(stdout);
}

// fa_abort from another thread pct% into a whole block, then into a tick: each returns FA_ABORTED, the next call gives
// the unaborted text, and the part's tick state (the first half's tick) survives the whole blocks and the aborted tick
void abort_test(fa_ctx *c, int idx, const std::vector<float> &w, int pct) {
    std::vector<char> ref(16384), out(16384);
    const int n = (int)w.size(), mt = fa::part_tokens(n);
    fa_part_end(c);
    fa_tick(c, w.data(), n / 2, 6, fa::part_tokens(n / 2), 0, out.data(), (int)out.size(), nullptr);
    const std::vector<llama_token> part = c->shown;
    bool kept = true;
    auto r0 = clk::now();
    int rr = fa_decode_whole(c, w.data(), n, nullptr, nullptr, 0, nullptr, 0, mt, ref.data(), (int)ref.size(), nullptr);
    const auto after = std::chrono::duration_cast<std::chrono::microseconds>((clk::now() - r0) * pct / 100);
    kept &= c->shown == part;
    auto aborted = [&](const std::function<int()> &call) {
        clk::time_point at;
        std::atomic<bool> fired{false};
        std::thread t([&] {
            std::this_thread::sleep_for(after);
            at = clk::now();
            fired = true;
            fa_abort(c);
        });
        int r = call();
        auto back = clk::now();
        t.join();
        fa_reset_abort(c);
        printf("%d\t%.2f\t", r, fired && r == FA_ABORTED ? secs(at, back) * 1000 : -1);
        return r;
    };
    printf("A\t%d\t", idx);
    aborted([&] { return fa_decode_whole(c, w.data(), n, nullptr, nullptr, 0, nullptr, 0, mt, out.data(), (int)out.size(), nullptr); });
    kept &= c->shown == part;
    int r2 = fa_decode_whole(c, w.data(), n, nullptr, nullptr, 0, nullptr, 0, mt, out.data(), (int)out.size(), nullptr);
    bool same = r2 == rr && !memcmp(out.data(), ref.data(), rr > 0 ? rr : 0);
    kept &= c->shown == part;
    // a tick done before the abort fired moves the part on, as it should
    if (aborted([&] { return fa_tick(c, w.data(), n, 6, mt, 0, out.data(), (int)out.size(), nullptr); }) == FA_ABORTED)
        kept &= c->shown == part;
    printf("%s\t%s\t%.1f\n", same ? "same" : "DIFFERENT", kept ? "kept" : "LOST", after.count() / 1000.0);
    fflush(stdout);
}

void seam(fa_ctx *c, int idx, const std::vector<float> &w, const std::string &line, Totals &tot) {
    std::vector<std::string> f;
    for (size_t a = 0;;) {
        size_t t = line.find('\t', a);
        f.push_back(line.substr(a, t == std::string::npos ? std::string::npos : t - a));
        if (t == std::string::npos) break;
        a = t + 1;
    }
    f.resize(std::max<size_t>(f.size(), 5));
    long from = std::max(0L, atol(f[1].c_str())), to = std::min((long)w.size(), atol(f[2].c_str()));
    int n = (int)std::max(0L, to - from);
    auto words = hot_list(f[4]);
    std::vector<const char *> hp;
    for (auto &s : words) hp.push_back(s.c_str());
    const std::vector<llama_token> part = {11, 12, 13};
    c->shown = part;
    std::vector<char> out(1 << 16);
    fa_stats st{};
    int32_t r = fa_decode_seam(c, w.data() + from, n, f[3].c_str(), nullptr, nullptr, 0, hp.data(), (int32_t)hp.size(),
                               fa::part_tokens(n), out.data(), (int32_t)out.size() - 1, &st);
    std::string text = r > 0 ? std::string(out.data(), r) : std::string();
    for (auto &ch : text)
        if (ch == '\t' || ch == '\n') ch = ' ';
    printf("B\t%d\t%d\t%s\t%.1f\t%.1f\t%.1f\t%d\t%d\t%s\n", idx, r < 0 ? r : 0, text.c_str(), st.enc_ms, st.prefill_ms,
           st.dec_ms, st.n_tokens, st.hit_cap, c->shown == part ? "kept" : "LOST");
    fflush(stdout);
    c->shown.clear();
    if (r >= 0) tot.add(st);
}

}  // namespace

int main(int argc, char **argv) {
    std::string enc, llm, list, drafts;
    int threads = 4, keep = 6, abort_ms = -1;
    double tick = 0, segmax = 999;
    bool draft = true, rp_enc = true, rp_llm = true, hot = false, seams = false;
    for (int i = 1; i < argc; i++) {
        std::string a = argv[i];
        auto next = [&] { return i + 1 < argc ? argv[++i] : (fprintf(stderr, "%s needs a value\n", a.c_str()), exit(2), ""); };
        if (a == "--enc") enc = next();
        else if (a == "-m") llm = next();
        else if (a == "-l") list = next();
        else if (a == "-t") threads = atoi(next());
        else if (a == "--tick") tick = atof(next());
        else if (a == "--keep") keep = atoi(next());
        else if (a == "--segmax") segmax = atof(next());
        else if (a == "--draft") drafts = next();
        else if (a == "--no-draft") draft = false;
        else if (a == "--hot") hot = true;
        else if (a == "--seam") seams = true;
        else if (a == "--no-repack-enc") rp_enc = false;
        else if (a == "--no-repack-llm") rp_llm = false;
        else if (a == "--abort-test") abort_ms = atoi(next());
        else {
            fprintf(stderr, "usage: %s --enc enc.gguf -m llm.gguf -l list [-t 4] [--tick s [--keep 6] [--segmax s]] "
                            "[--draft tsv] [--no-draft] [--hot] [--seam] [--no-repack-enc] [--no-repack-llm] [--abort-test pct]\n", argv[0]);
            return 2;
        }
    }
    if (enc.empty() || llm.empty() || list.empty()) {
        fprintf(stderr, "--enc, -m and -l are needed\n");
        return 2;
    }
    char err[512];
    auto t0 = clk::now();
    fa_ctx *c = fa_open(nullptr, enc.c_str(), llm.c_str(), threads, 0, (rp_enc ? FA_REPACK_ENC : 0) | (rp_llm ? FA_REPACK_LLM : 0),
                        err, sizeof err);
    if (!c) {
        fprintf(stderr, "fa_open: %s\n", err);
        return 1;
    }
    fprintf(stderr, "L\tload_ms %.1f\tthreads %d\tenc_repacked %d\n", secs(t0, clk::now()) * 1000, threads, c->enc.n_repacked);
    char cpu[1024];
    cpu[fa_cpu_info(cpu, sizeof cpu - 1)] = 0;
    fprintf(stderr, "C\t%s\n", cpu);
    if (!draft) c->tick_k = c->whole_k = 0;
    if (abort_ms >= 0) {
        // over FA_MAX_SAMPLES: FA_ERROR, not llama.cpp's assert, and the next call unharmed
        std::vector<float> longer(FA_MAX_SAMPLES + 1, 0.0f);
        char o[64];
        printf("M\t%d\n", fa_decode_whole(c, longer.data(), (int)longer.size(), nullptr, nullptr, 0, nullptr, 0, 512, o, sizeof o, nullptr));
    }
    auto dm = drafts.empty() ? std::map<int, std::string>() : read_drafts(drafts.c_str());
    std::ifstream lf(list);
    std::string line;
    int idx = 0;
    Totals tot;
    while (std::getline(lf, line)) {
        std::string path = line.substr(0, line.find('\t'));
        std::vector<float> w;
        if (!read_wav(path, w)) {
            printf("R\t%d\t-1\t\n", idx++);
            continue;
        }
        if (abort_ms >= 0) abort_test(c, idx, w, abort_ms);
        else if (seams) seam(c, idx, w, line, tot);
        else if (tick > 0) ticks(c, idx, w, tick, keep, segmax, tot);
        else {
            auto it = dm.find(idx);
            size_t tab = line.find('\t');
            // the second field alone: a list line may go on with others
            size_t next = tab == std::string::npos ? tab : line.find('\t', tab + 1);
            auto words = hot && tab != std::string::npos ? hot_list(line.substr(tab + 1, next == std::string::npos ? next : next - tab - 1))
                                                         : std::vector<std::string>();
            whole(c, idx, w, draft && it != dm.end() ? it->second.c_str() : nullptr, words, tot);
        }
        fa_part_end(c);
        idx++;
    }
    if (tot.calls)
        fprintf(stderr, "S\tcalls %ld\tenc %.1f\tprefill %.1f\tdec %.1f\tms_per_call %.1f\tdraft %ld\taccepted %ld\tloop_cuts %ld\n",
                tot.calls, tot.enc, tot.prefill, tot.dec, (tot.enc + tot.prefill + tot.dec) / tot.calls, tot.draft,
                tot.accepted, tot.cuts);
    fa_close(c);
    return 0;
}
