/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include "fa-impl.h"

namespace fa {

std::string Vocab::text(const std::vector<llama_token> &t) const {
    std::string s;
    for (auto x : t) s += piece(x);
    return s;
}

bool cut_loop(const Vocab &v, const std::string &pfx, Gen &gen) {
    std::vector<std::string> pieces;
    for (auto t : gen.tokens) pieces.push_back(v.piece(t));
    size_t keep = loop_keep(pfx, pieces, gen.hit_cap);
    if (keep == gen.tokens.size()) return false;
    gen.tokens.resize(keep);
    return true;
}

Out tick(const Vocab &v, std::vector<llama_token> &shown, bool heard, int keep, int max_tokens, bool final_, int k,
         const Call &call) {
    Out o;
    keep = std::max(0, keep);
    std::vector<llama_token> prefix, draft;
    if ((int)shown.size() > keep) prefix.assign(shown.begin(), shown.end() - keep);
    draft.assign(shown.begin() + (ptrdiff_t)prefix.size(), shown.end());
    // too short to hear anything new: what showed stands, its last keep tokens too
    if (!heard) {
        o.text = v.text(shown);
        if (final_) shown.clear();
        return o;
    }
    const std::string pfx = v.text(prefix);
    Gen gen;
    o.code = call(prefix, false, draft, k, tick_cap(max_tokens, (int)prefix.size()), gen);
    if (o.code < 0) return o;
    o.loop_cut = cut_loop(v, pfx, gen);
    shown = prefix;
    shown.insert(shown.end(), gen.tokens.begin(), gen.tokens.end());
    o.text = pfx + v.text(gen.tokens);
    if (final_) shown.clear();
    return o;
}

Out block(const Vocab &v, bool heard, const std::string &prefix, const char *draft, bool banned, int max_tokens, int k,
          const Call &call) {
    Out o;
    std::vector<llama_token> dr, forced;
    if (draft && !banned) dr = v.tokenize(draft);
    if (!prefix.empty()) forced = v.tokenize(prefix);
    Gen gen;
    if (heard) {
        // counted from the audio's start as a tick's: a seam from far back writes only the end after its prefix
        o.code = call(forced, true, dr, k, tick_cap(max_tokens, (int)forced.size()), gen);
        // the prefix's text as the tokens left after the call's trim spell it, so the cut is measured where they end
        if (o.code == 0) o.loop_cut = cut_loop(v, v.text(forced), gen);
    }
    if (o.code >= 0) o.text = v.text(gen.tokens);
    return o;
}

}  // namespace fa
