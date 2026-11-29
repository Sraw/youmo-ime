/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <algorithm>

#include "fa-impl.h"

namespace fa {

int part_tokens(int64_t n_samples) { return 4 + (int)(8.0 * (double)n_samples / kRate); }

int tick_cap(int max_tokens, int n_prefix) { return std::max(4, max_tokens - n_prefix); }

int hot_room(int n_ctx, int used, int max) { return std::clamp(n_ctx - used, 0, max); }

namespace {

// generate() puts at most this many draft tokens in a batch
int in_flight(int k, int n_draft) { return std::max(0, std::min(k, n_draft)); }

}  // namespace

int call_tokens(int n_audio, int n_forced, int k, int n_draft, int lim) {
    return n_audio + n_forced + in_flight(k, n_draft) + 2 + lim;
}

int gen_room(int n_ctx, int n_past, int n_forced, int k, int n_draft) {
    return n_ctx - n_past - n_forced - in_flight(k, n_draft) - 2;
}

int prefix_over(int n_ctx, int n_batch, int n_prompt, int n_audio, int n_suffix, int n_prefix, int k, int n_draft, int lim) {
    const int batch = n_suffix + n_prefix + in_flight(k, n_draft) - n_batch;
    const int ctx = n_prompt + call_tokens(n_audio, n_suffix + n_prefix, k, n_draft, lim) - n_ctx;
    return std::clamp(std::max(batch, ctx), 0, std::max(0, n_prefix));
}

namespace {

// the length of the sequence a lead byte starts, 0 for a byte no sequence starts with
int lead_len(unsigned char c) {
    if (c < 0x80) return 1;
    if (c >= 0xC2 && c <= 0xDF) return 2;
    if (c >= 0xE0 && c <= 0xEF) return 3;
    if (c >= 0xF0 && c <= 0xF4) return 4;
    return 0;
}

bool cont(unsigned char c) { return (c & 0xC0) == 0x80; }

}  // namespace

int char_over(int over, int n, const std::function<std::string(int)> &piece) {
    while (over > 0 && over < n) {
        const std::string p = piece(over);
        if (p.empty() || !cont((unsigned char)p[0])) break;
        over++;
    }
    return over;
}

size_t utf8_fit(const char *s, size_t n, size_t cap) {
    size_t e = std::min(n, cap);
    // a byte-level token can end inside a character: drop what is left of an unfinished one at the end
    size_t b = e;
    while (b > 0 && e - b < 4 && cont((unsigned char)s[b - 1])) b--;
    if (b > 0) {
        int len = lead_len((unsigned char)s[b - 1]);
        if (len > 1 && (size_t)len > e - b + 1) return b - 1;
    }
    return e;
}

std::string hot_words(const std::vector<std::string> &words) {
    std::string out;
    for (const auto &w : words) {
        if (w.empty() || w.find_first_of("[],\r\n") != std::string::npos || w.find("<|") != std::string::npos) continue;
        if (!out.empty()) out += ", ";
        out += w;
    }
    return out;
}

std::u16string utf8_to_16(const std::string &s) {
    std::u16string out;
    out.reserve(s.size());
    for (size_t i = 0; i < s.size();) {
        unsigned char c = s[i];
        int len = lead_len(c);
        uint32_t cp = 0;
        bool ok = len > 0 && i + len <= s.size();
        if (ok) {
            cp = len == 1 ? c : c & (0x7F >> len);
            for (int k = 1; k < len && ok; k++) {
                unsigned char d = s[i + k];
                ok = cont(d);
                cp = (cp << 6) | (d & 0x3F);
            }
            // overlong, surrogate or past U+10FFFF
            ok = ok && !(len == 3 && cp < 0x800) && !(len == 4 && (cp < 0x10000 || cp > 0x10FFFF)) &&
                 !(cp >= 0xD800 && cp <= 0xDFFF);
        }
        if (!ok) {
            out.push_back(0xFFFD);
            i++;
            continue;
        }
        if (cp >= 0x10000) {
            cp -= 0x10000;
            out.push_back((char16_t)(0xD800 + (cp >> 10)));
            out.push_back((char16_t)(0xDC00 + (cp & 0x3FF)));
        } else {
            out.push_back((char16_t)cp);
        }
        i += len;
    }
    return out;
}

std::string utf16_to_8(const char16_t *s, size_t n) {
    std::string out;
    out.reserve(n * 3);
    for (size_t i = 0; i < n; i++) {
        uint32_t cp = s[i];
        if (cp >= 0xD800 && cp <= 0xDBFF && i + 1 < n && s[i + 1] >= 0xDC00 && s[i + 1] <= 0xDFFF) {
            cp = 0x10000 + ((cp - 0xD800) << 10) + (s[++i] - 0xDC00);
        } else if (cp >= 0xD800 && cp <= 0xDFFF) {
            cp = 0xFFFD;
        }
        if (cp < 0x80) {
            out.push_back((char)cp);
        } else if (cp < 0x800) {
            out.push_back((char)(0xC0 | (cp >> 6)));
            out.push_back((char)(0x80 | (cp & 0x3F)));
        } else if (cp < 0x10000) {
            out.push_back((char)(0xE0 | (cp >> 12)));
            out.push_back((char)(0x80 | ((cp >> 6) & 0x3F)));
            out.push_back((char)(0x80 | (cp & 0x3F)));
        } else {
            out.push_back((char)(0xF0 | (cp >> 18)));
            out.push_back((char)(0x80 | ((cp >> 12) & 0x3F)));
            out.push_back((char)(0x80 | ((cp >> 6) & 0x3F)));
            out.push_back((char)(0x80 | (cp & 0x3F)));
        }
    }
    return out;
}

}  // namespace fa
