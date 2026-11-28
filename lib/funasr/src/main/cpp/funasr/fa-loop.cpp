/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <algorithm>

#include "fa-impl.h"

namespace fa {

// Only a repeat reaching the end is cut, and only after the token cap was hit (the caller's test): real repeats
// (「对对对…那就这样」) have more speech after them and end before the cap; upstream's fix_hallucination cut those too.
size_t loop_cut_tail(const std::string &s, size_t keep) {
    std::vector<size_t> at;
    for (size_t i = 0; i < s.size(); i++)
        if (((unsigned char)s[i] & 0xC0) != 0x80) at.push_back(i);
    std::vector<std::string> c;
    for (size_t k = 0; k < at.size(); k++) c.push_back(s.substr(at[k], (k + 1 < at.size() ? at[k + 1] : s.size()) - at[k]));
    const size_t N = c.size();
    for (size_t i = 0; i < N; i++)
        for (size_t n = 1; n <= 10 && i + 4 * n <= N; n++) {
            size_t k = 1;
            while (i + (k + 1) * n <= N) {
                bool same = true;
                for (size_t j = 0; j < n; j++)
                    if (c[i + j] != c[i + k * n + j]) {
                        same = false;
                        break;
                    }
                if (!same) break;
                k++;
            }
            // i + k*n + n >= N: what follows the last whole copy is shorter than a copy, so the repeat runs to the end
            if (k >= 4 && k * n >= 8 && i + k * n + n >= N) {
                size_t e = i + 2 * n;
                size_t b = e < N ? at[e] : s.size();
                return std::max(b, keep);
            }
        }
    return std::string::npos;
}

size_t loop_keep(const std::string &pfx, const std::vector<std::string> &pieces, bool hit_cap) {
    size_t n = pieces.size();
    if (!hit_cap) return n;
    std::string text = pfx;
    for (auto &p : pieces) text += p;
    size_t cut = loop_cut_tail(text, pfx.size());
    if (cut == std::string::npos) return n;
    size_t len = text.size();
    while (n > 0 && len > cut) len -= pieces[--n].size();
    return n;
}

}  // namespace fa
