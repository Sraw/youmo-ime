/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <algorithm>
#include <chrono>

#include "fa-impl.h"

namespace fa {

size_t draft_next(const std::vector<llama_token> &draft, size_t at, const std::vector<llama_token> &gen) {
    if (gen.empty()) return at;
    if (at < draft.size() && draft[at] == gen.back()) return at + 1;
    size_t g = gen.size();
    if (g >= 2)
        for (size_t q = 0; q + 2 <= draft.size(); q++)
            if (draft[q] == gen[g - 2] && draft[q + 1] == gen[g - 1]) return q + 2;
    return draft.size();
}

Gen generate(Lm &lm, const std::vector<llama_token> &suffix, const std::vector<llama_token> &draft, int k, int lim) {
    Gen r;
    if (k <= 0 || draft.empty()) k = 0;
    auto done = [&] {
        // a call with no room wrote nothing: no runaway to cut
        r.hit_cap = lim > 0 && (int)r.tokens.size() >= lim;
        return r;
    };
    if (lim <= 0) return done();
    // the first batch: the suffix and the draft's first k tokens, logits from the suffix's last token on
    std::vector<llama_token> b(suffix);
    const int ns = (int)suffix.size();
    b.insert(b.end(), draft.begin(), draft.begin() + std::min(draft.size(), (size_t)k));
    const int base = lm.past();
    if ((r.code = lm.decode(b.data(), (int)b.size(), ns - 1)) != 0) return r;
    r.n_draft += (int)b.size() - ns;
    llama_token tk = lm.pick(ns - 1);
    r.first_us = std::chrono::duration_cast<std::chrono::microseconds>(std::chrono::steady_clock::now().time_since_epoch()).count();
    size_t j = 0;
    while (ns + j < b.size() && tk == b[ns + j] && !lm.eog(tk) && (int)r.tokens.size() < lim) {
        r.tokens.push_back(tk);
        j++;
        tk = lm.pick(ns - 1 + (int)j);
    }
    r.n_accepted += (int)j;
    size_t dp = j;
    if (ns + j < b.size()) lm.keep(base + ns + (int)j);
    while ((int)r.tokens.size() < lim && !lm.eog(tk)) {
        r.tokens.push_back(tk);
        // the cap reached: the last token needs no decode, no one reads its logits
        if ((int)r.tokens.size() >= lim) break;
        dp = draft_next(draft, dp, r.tokens);
        std::vector<llama_token> bb(1, tk);
        for (size_t q = dp; k > 0 && q < draft.size() && bb.size() <= (size_t)k; q++) bb.push_back(draft[q]);
        const int nb = (int)bb.size(), b1 = lm.past();
        if ((r.code = lm.decode(bb.data(), nb, 0)) != 0) return r;
        r.n_draft += nb - 1;
        tk = lm.pick(0);
        int a = 0;
        while (a < nb - 1 && tk == bb[1 + a] && !lm.eog(tk) && (int)r.tokens.size() < lim) {
            r.tokens.push_back(tk);
            a++;
            dp++;
            tk = lm.pick(a);
        }
        r.n_accepted += a;
        if (a < nb - 1) lm.keep(b1 + 1 + a);
    }
    return done();
}

}  // namespace fa
