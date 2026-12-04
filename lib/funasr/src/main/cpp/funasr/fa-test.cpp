/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
#include <fcntl.h>
#include <gtest/gtest.h>
#include <unistd.h>
#if defined(__linux__)
#include <sched.h>
#endif

#include <chrono>
#include <cstdlib>
#include <new>
#include <thread>

#include "fa-impl.h"

namespace fa {
namespace {

std::vector<std::string> chars(const std::string &s) {
    std::vector<std::string> v;
    for (size_t i = 0; i < s.size();) {
        size_t j = i + 1;
        while (j < s.size() && ((unsigned char)s[j] & 0xC0) == 0x80) j++;
        v.push_back(s.substr(i, j - i));
        i = j;
    }
    return v;
}

std::string repeat(const std::string &s, int n) {
    std::string r;
    for (int i = 0; i < n; i++) r += s;
    return r;
}

std::string kept(const std::string &pfx, const std::vector<std::string> &pieces, bool hit_cap) {
    std::string r = pfx;
    size_t n = loop_keep(pfx, pieces, hit_cap);
    for (size_t i = 0; i < n; i++) r += pieces[i];
    return r;
}

TEST(LoopCut, RealRepeatWithSpeechAfterIsKept) {
    // 14 对 with marks, then the sentence goes on: below the cap, and the repeat does not reach the end anyway
    std::string s = repeat("对，", 14) + "那有一个自由选择的问题。";
    EXPECT_EQ(kept("", chars(s), false), s);
    EXPECT_EQ(kept("", chars(s), true), s);
}

TEST(LoopCut, NumbersAreSpeech) {
    std::string s = "三四一十二十二。十二十二个人";
    EXPECT_EQ(kept("", chars(s), true), s);
    EXPECT_EQ(loop_cut_tail(s, 0), std::string::npos);
}

TEST(LoopCut, RunawayAtTheCapIsCutToTwoCopies) {
    std::string s = "我们说" + repeat("然后，", 22);
    EXPECT_EQ(kept("", chars(s), true), "我们说然后，然后，");
    // below the cap nothing is cut, however it looks
    EXPECT_EQ(kept("", chars(s), false), s);
}

TEST(LoopCut, NeverIntoTheFrozenPrefix) {
    std::string pfx = "我们说" + repeat("然后，", 3);
    std::vector<std::string> gen = chars(repeat("然后，", 19));
    EXPECT_EQ(kept(pfx, gen, true), pfx);
}

TEST(LoopCut, ShortRepeatsAreNotLoops) {
    EXPECT_EQ(loop_cut_tail("这个这个这个", 0), std::string::npos);    // 3 copies
    EXPECT_EQ(loop_cut_tail("哈哈哈哈哈哈哈", 0), std::string::npos);  // 7 code points
    EXPECT_EQ(loop_cut_tail(repeat("哈", 8), 0), repeat("哈", 2).size());
}

TEST(LoopCut, MultiCharacterTokensBackToTheCut) {
    // tokens of two copies each: the cut after the 2nd copy keeps the first token whole
    std::vector<std::string> gen(6, "好的，好的，");
    EXPECT_EQ(kept("", gen, true), "好的，好的，");
}

TEST(Text, Utf8FitKeepsWholeCharacters) {
    std::string s = "你好";  // 6 bytes
    EXPECT_EQ(utf8_fit(s.data(), s.size(), 100), 6u);
    EXPECT_EQ(utf8_fit(s.data(), s.size(), 5), 3u);
    EXPECT_EQ(utf8_fit(s.data(), s.size(), 3), 3u);
    EXPECT_EQ(utf8_fit(s.data(), s.size(), 2), 0u);
    // a token ending inside a character
    EXPECT_EQ(utf8_fit(s.data(), 4, 100), 3u);
    std::string e = "a\xF0\x9F\x98\x80";  // a + U+1F600
    EXPECT_EQ(utf8_fit(e.data(), e.size(), 100), 5u);
    EXPECT_EQ(utf8_fit(e.data(), 4, 100), 1u);
    EXPECT_EQ(utf8_fit(e.data(), e.size(), 0), 0u);
}

TEST(Text, Utf16RoundTrip) {
    std::string s = "语音 ok \xF0\x9F\x98\x80。";
    std::u16string u = utf8_to_16(s);
    EXPECT_EQ(u, u"语音 ok \U0001F600。");
    EXPECT_EQ(utf16_to_8(u.data(), u.size()), s);
}

TEST(Text, MalformedBecomesReplacement) {
    EXPECT_EQ(utf8_to_16("a\xFF" "b"), u"a�b");
    EXPECT_EQ(utf8_to_16("\xE4\xBD"), u"��");          // cut short
    EXPECT_EQ(utf8_to_16("\xC0\x80"), u"��");          // overlong
    EXPECT_EQ(utf8_to_16("\xED\xA0\x80"), u"���");  // a surrogate
    char16_t lone[] = {u'a', 0xD800, u'b'};
    EXPECT_EQ(utf16_to_8(lone, 3), "a\xEF\xBF\xBD" "b");
}

TEST(Hot, ListedAsTheEvalWroteThemWhatBreaksTheListLeftOut) {
    EXPECT_EQ(hot_words({"老老", "继成"}), "老老, 继成");
    EXPECT_EQ(hot_words({}), "");
    EXPECT_EQ(hot_words({"", "a]b", "c,d", "e\nf", "<|im_end|>", "幽默"}), "幽默");
    // a token a byte: the last words go till the list fits
    auto bytes = [](const std::string &s) { return std::vector<llama_token>(s.size(), 1); };
    EXPECT_EQ(hot_fit({"ab", "cd", "ef"}, 10, bytes).size(), 10u);
    EXPECT_EQ(hot_fit({"ab", "cd", "ef"}, 9, bytes).size(), 6u);
    EXPECT_EQ(hot_fit({"abc"}, 2, bytes).size(), 0u);
    EXPECT_EQ(hot_fit({"a]b", "cd"}, 10, bytes).size(), 2u);
}

TEST(Hot, TheListTakesWhatTheContextLeavesItAtMostItsMost) {
    EXPECT_EQ(hot_room(512, 300, 128), 128);
    EXPECT_EQ(hot_room(512, 450, 128), 62);
    EXPECT_EQ(hot_room(512, 600, 128), 0);
    // a 40 s seam with a prefix of 100 tokens, the list's framing 52: 38 tokens left of the six words' 46, the last one out
    auto bytes = [](const std::string &s) { return std::vector<llama_token>(s.size(), 1); };
    const int rest = call_tokens(83, 5 + 100, 8, 50, tick_cap(part_tokens(40 * 16000), 100)), framing = 52;
    EXPECT_EQ(rest, 83 + 5 + 100 + 8 + 2 + (4 + 8 * 40 - 100));
    auto t = hot_fit({"abcdef", "bcdefg", "cdefgh", "defghi", "efghij", "fghijk"}, hot_room(512, rest + framing, 128), bytes);
    EXPECT_EQ(t.size(), 5u * 6 + 4 * 2);
    EXPECT_EQ(framing + (int)t.size() + rest, 512);
}

TEST(Budget, TheDraftInFlightIsWhatItHasUpToK) {
    // the audio, the suffix with the prefix, the draft tokens a batch may hold, the cap and 2
    EXPECT_EQ(call_tokens(83, 105, 8, 50, 220), 83 + 105 + 8 + 2 + 220);
    // a whole block or seam without a draft keeps no room for one, nor for more than a short one has
    EXPECT_EQ(call_tokens(83, 105, 8, 0, 220), 83 + 105 + 2 + 220);
    EXPECT_EQ(call_tokens(83, 105, 8, 3, 220), 83 + 105 + 3 + 2 + 220);
    EXPECT_EQ(gen_room(512, 35 + 83, 105, 8, 50), 512 - 118 - 105 - 8 - 2);
    EXPECT_EQ(gen_room(512, 35 + 83, 105, 8, 0), 512 - 118 - 105 - 2);
}

TEST(Budget, ASeamsPrefixLosesItsStartTillTheCallFits) {
    const int pre = 35, audio = 83, suf = 5, k = 8, nd = 50, cap = part_tokens(40 * 16000);
    // a 40 s seam whose typed prefix spelled what it heard: it fits
    EXPECT_EQ(prefix_over(512, 512, pre, audio, suf, 100, k, nd, tick_cap(cap, 100)), 0);
    // a prefix of more tokens than the audio's cap, its own cap the least: what the context lacks goes
    const int lim = tick_cap(cap, 400), over = prefix_over(512, 512, pre, audio, suf, 400, k, nd, lim);
    EXPECT_EQ(over, pre + audio + suf + 400 + k + 2 + lim - 512);
    // what is left leaves generation its cap whole
    EXPECT_EQ(gen_room(512, pre + audio, suf + 400 - over, k, nd), lim);
    // in a large context the batch is what it must fit: the suffix, the prefix and the draft's first k
    EXPECT_EQ(prefix_over(4096, 512, pre, audio, suf, 520, k, nd, 4), suf + 520 + k - 512);
    // never more than the prefix, which then fails the call as before
    EXPECT_EQ(prefix_over(512, 512, pre, 500, suf, 10, k, nd, 4), 10);
    EXPECT_EQ(prefix_over(512, 512, pre, audio, suf, 0, k, nd, 4), 0);
}

TEST(Budget, ATrimmedPrefixStartsOnAWholeCharacter) {
    // 你 (E4 BD A0) over two byte-level tokens, then 好 whole
    const std::vector<std::string> pieces = {"\xE4\xBD", "\xA0", "\xE5\xA5\xBD", "\xE5"};
    const auto piece = [&](int i) { return pieces[i]; };
    EXPECT_EQ(char_over(1, 4, piece), 2);
    EXPECT_EQ(char_over(2, 4, piece), 2);
    EXPECT_EQ(char_over(0, 4, piece), 0);
    // nothing but the rest of a character left: all of it goes
    const std::vector<std::string> tail = {"\xE4", "\xBD", "\xA0"};
    EXPECT_EQ(char_over(1, 3, [&](int i) { return tail[i]; }), 3);
}

TEST(Banned, FirstTokensAloneAndAfterASpaceOnce) {
    // a fake BPE: a leading space is a token of its own kind (100 + the first byte), else the first byte
    auto tokenize = [](const std::string &s) {
        std::vector<llama_token> t;
        if (s.empty()) return t;
        t.push_back(s[0] == ' ' ? 100 + (unsigned char)s[1] : (unsigned char)s[0]);
        return t;
    };
    EXPECT_EQ((std::vector<llama_token>{'d', 100 + 'd'}), banned_starts({"damn", "", "dang"}, tokenize));
    EXPECT_TRUE(banned_starts({}, tokenize).empty());
}

TEST(Cap, FourAndEightASecond) {
    EXPECT_EQ(part_tokens(0), 4);
    EXPECT_EQ(part_tokens(16000), 12);
    EXPECT_EQ(part_tokens(15999), 11);  // whole tokens of the seconds heard, as funasr-cli's cast
    EXPECT_EQ(part_tokens(8 * 16000), 68);
    EXPECT_EQ(part_tokens(20 * 16000), 164);
    EXPECT_EQ(tick_cap(68, 20), 48);
    EXPECT_EQ(tick_cap(12, 10), 4);
    EXPECT_EQ(tick_cap(12, 0), 12);
}

TEST(Draft, NextFollowsOrRealigns) {
    std::vector<llama_token> d = {10, 11, 12, 13, 14};
    EXPECT_EQ(draft_next(d, 0, {10}), 1u);
    EXPECT_EQ(draft_next(d, 2, {10, 11, 12}), 3u);
    // a token off the draft: found again after the last two generated
    EXPECT_EQ(draft_next(d, 1, {10, 99}), d.size());
    EXPECT_EQ(draft_next(d, 1, {99, 12, 13}), 4u);
    EXPECT_EQ(draft_next(d, 0, {50, 13}), d.size());
    EXPECT_EQ(draft_next({}, 0, {1, 2}), 0u);
}

// A model whose greedy pick hashes the whole sequence before it, so a draft token left in the sequence by mistake
// changes every pick after it.
struct FakeLm : Lm {
    std::vector<llama_token> seq, batch_ctx_end;
    int decodes = 0, eog_after;
    explicit FakeLm(int eog_after_) : eog_after(eog_after_) {}
    int decode(const llama_token *t, int n, int first_logits) override {
        decodes++;
        size_t start = seq.size();
        seq.insert(seq.end(), t, t + n);
        batch_ctx_end.clear();
        for (int i = 0; i < n; i++) batch_ctx_end.push_back(i >= first_logits ? (llama_token)(start + i + 1) : -1);
        return 0;
    }
    llama_token pick(int i) override {
        EXPECT_GE(batch_ctx_end.at(i), 0) << "no logits at " << i;
        size_t end = batch_ctx_end.at(i);
        if ((int)end >= eog_after) return 0;
        uint32_t h = 2166136261u;
        for (size_t k = 0; k < end; k++) h = (h ^ (uint32_t)seq[k]) * 16777619u;
        return (llama_token)(1 + h % 7);  // few tokens: repeats make the realignment matter
    }
    bool eog(llama_token t) override { return t == 0; }
    void keep(int pos) override { seq.resize(pos); }
    int past() override { return (int)seq.size(); }
};

TEST(Draft, SameTokensAsWithoutFewerSteps) {
    const std::vector<llama_token> suffix = {100, 101, 102};
    FakeLm plain(40);
    Gen g0 = generate(plain, suffix, {}, 0, 100);
    ASSERT_GT(g0.tokens.size(), 20u);
    EXPECT_FALSE(g0.hit_cap);
    EXPECT_EQ(g0.n_draft, 0);

    // the right text but for a changed token and a dropped one: the draft is found again after each
    std::vector<llama_token> d = g0.tokens;
    d[4] = d[4] % 7 + 1;
    d.erase(d.begin() + 12);
    for (int k : {6, 8}) {
        FakeLm lm(40);
        Gen g = generate(lm, suffix, d, k, 100);
        EXPECT_EQ(g.tokens, g0.tokens) << "k=" << k;
        EXPECT_GT(g.n_accepted, (int)g0.tokens.size() / 2);
        EXPECT_LT(lm.decodes, plain.decodes / 2);
        // what stays in the sequence is the suffix and the text, no draft token left over
        std::vector<llama_token> want = suffix;
        want.insert(want.end(), g0.tokens.begin(), g0.tokens.end() - 1);
        EXPECT_EQ(std::vector<llama_token>(lm.seq.begin(), lm.seq.begin() + want.size()), want);
    }
}

TEST(Draft, WrongDraftStillGivesTheGreedyText) {
    const std::vector<llama_token> suffix = {100, 101};
    FakeLm plain(30);
    Gen g0 = generate(plain, suffix, {}, 0, 100);
    FakeLm lm(30);
    Gen g = generate(lm, suffix, std::vector<llama_token>(20, 3), 8, 100);
    EXPECT_EQ(g.tokens, g0.tokens);
}

// no room at all writes nothing, which is not a runaway stopped at the cap
TEST(Draft, NoRoomIsNoCapHit) {
    FakeLm lm(200);
    Gen g = generate(lm, {100}, {}, 0, 0);
    EXPECT_TRUE(g.tokens.empty());
    EXPECT_FALSE(g.hit_cap);
}

TEST(Draft, CapStopsInsideAcceptedDraft) {
    const std::vector<llama_token> suffix = {100};
    FakeLm plain(200);
    Gen g0 = generate(plain, suffix, {}, 0, 10);
    EXPECT_EQ(g0.tokens.size(), 10u);
    EXPECT_TRUE(g0.hit_cap);
    FakeLm lm(200);
    Gen g = generate(lm, suffix, g0.tokens, 8, 10);
    EXPECT_EQ(g.tokens, g0.tokens);
    EXPECT_TRUE(g.hit_cap);
}

// fa_decode_seam forces the typed text after the suffix: what it returns starts after it, and the sequence holds it
TEST(Seam, ForcedPrefixStaysInTheSequenceNotInTheText) {
    const std::vector<llama_token> suffix = {100, 101}, prefix = {3, 5, 2, 6};
    std::vector<llama_token> forced = suffix;
    forced.insert(forced.end(), prefix.begin(), prefix.end());
    FakeLm lm(30);
    Gen g = generate(lm, forced, {}, 0, 100);
    ASSERT_GT(g.tokens.size(), 3u);
    std::vector<llama_token> want = forced;
    want.insert(want.end(), g.tokens.begin(), g.tokens.end() - 1);
    EXPECT_EQ(std::vector<llama_token>(lm.seq.begin(), lm.seq.begin() + want.size()), want);
    // the picks follow the prefix: a different one gives different text
    std::vector<llama_token> other = suffix;
    other.insert(other.end(), {3, 5, 2, 7});
    FakeLm lm2(30);
    EXPECT_NE(generate(lm2, other, {}, 0, 100).tokens, g.tokens);
}

// the typed text may hold a repeat a loop cut would take (「对，」 said six times): only what follows it is judged
TEST(Seam, ARepeatInThePrefixIsNeverCut) {
    std::string pfx = "好的" + repeat("对，", 6);
    EXPECT_EQ(kept(pfx, chars("那就这样定了。"), true), pfx + "那就这样定了。");
    // the runaway going on past the cap: cut back to the prefix's end, not into it
    EXPECT_EQ(kept(pfx, chars(repeat("对，", 20)), true), pfx);
}

// A vocabulary of one character a token: the seeded ones first, a character tokenize meets for the first time added.
struct FakeVocab : Vocab {
    mutable std::vector<std::string> pieces;
    FakeVocab() : pieces(chars("·一二三四五六七八九十百千万甲乙丙丁戊己庚辛")) {}
    std::vector<llama_token> tokenize(const std::string &s) const override {
        std::vector<llama_token> t;
        for (const auto &c : chars(s)) {
            auto at = std::find(pieces.begin(), pieces.end(), c);
            if (at == pieces.end()) at = pieces.insert(pieces.end(), c);
            t.push_back((llama_token)(at - pieces.begin()));
        }
        return t;
    }
    std::string piece(llama_token t) const override { return pieces.at(t); }
};

// What the part handed the call, and the call: FakeLm's greedy text after the suffix and the prefix, or a set result.
struct FakeCall {
    std::vector<llama_token> prefix, draft;
    bool trim = false;
    int k = -1, lim = -1, calls = 0;
    int32_t code = 0;
    int trim_by = 0;  // the prefix's first tokens left out, as run's prefix_over would
    std::vector<llama_token> set;  // non-empty: the tokens generated, the cap hit, instead of FakeLm's
    Call call() {
        return [this](std::vector<llama_token> &p, bool tr, const std::vector<llama_token> &d, int k_, int lim_, Gen &gen) {
            calls++;
            if (tr) p.erase(p.begin(), p.begin() + std::min<size_t>(trim_by, p.size()));
            prefix = p, draft = d, trim = tr, k = k_, lim = lim_;
            if (code != 0) return code;
            if (!set.empty()) {
                gen.tokens = set;
                gen.hit_cap = true;
                return 0;
            }
            std::vector<llama_token> suffix = {100};
            suffix.insert(suffix.end(), p.begin(), p.end());
            FakeLm lm(16);
            gen = generate(lm, suffix, d, k_, lim_);
            return 0;
        };
    }
};

// fa_tick: the tokens shown but the last keep are the prefix, those keep the draft; the text the prefix's and the new
TEST(Part, ATickSplitsWhatShowedIntoPrefixAndDraft) {
    FakeVocab v;
    FakeCall f;
    std::vector<llama_token> shown = {10, 11, 12, 13, 14};
    Out o = tick(v, shown, true, 2, 40, false, 6, f.call());
    EXPECT_EQ(o.code, 0);
    EXPECT_EQ(f.prefix, (std::vector<llama_token>{10, 11, 12}));
    EXPECT_EQ(f.draft, (std::vector<llama_token>{13, 14}));
    EXPECT_FALSE(f.trim);
    EXPECT_EQ(f.k, 6);
    EXPECT_EQ(f.lim, tick_cap(40, 3));
    ASSERT_GT(shown.size(), 3u);
    // shown is now the prefix and the new tokens: the next tick's prefix grows from it
    EXPECT_EQ(std::vector<llama_token>(shown.begin(), shown.begin() + 3), f.prefix);
    std::vector<llama_token> fresh(shown.begin() + 3, shown.end());
    EXPECT_EQ(o.text, "十百千" + v.text(fresh));
    EXPECT_FALSE(o.loop_cut);
}

TEST(Part, AKeepPastWhatShowedIsAllDraftANegativeOneNone) {
    FakeVocab v;
    FakeCall f;
    std::vector<llama_token> shown = {10, 11};
    tick(v, shown, true, 5, 40, false, 6, f.call());
    EXPECT_TRUE(f.prefix.empty());
    EXPECT_EQ(f.draft, (std::vector<llama_token>{10, 11}));
    shown = {10, 11};
    tick(v, shown, true, -3, 40, false, 6, f.call());
    EXPECT_EQ(f.prefix, (std::vector<llama_token>{10, 11}));
    EXPECT_TRUE(f.draft.empty());
    // the prefix takes its share of the part's cap, never below 4
    EXPECT_EQ(f.lim, tick_cap(40, 2));
    shown = std::vector<llama_token>(50, 10);
    tick(v, shown, true, 0, 40, false, 6, f.call());
    EXPECT_EQ(f.lim, 4);
}

// FA_ABORTED and FA_ERROR leave the prefix and draft as they were, final or not
TEST(Part, AFailedTickLeavesWhatShowed) {
    FakeVocab v;
    for (int32_t code : {(int32_t)FA_ABORTED, (int32_t)FA_ERROR}) {
        FakeCall f;
        f.code = code;
        std::vector<llama_token> shown = {10, 11, 12};
        Out o = tick(v, shown, true, 1, 40, true, 6, f.call());
        EXPECT_EQ(o.code, code);
        EXPECT_EQ(shown, (std::vector<llama_token>{10, 11, 12}));
        EXPECT_TRUE(o.text.empty());
    }
}

// too little audio for a frame: no call, what showed is the text, its draft too; final ends the part
TEST(Part, ATickWithoutAFrameShowsWhatShowed) {
    FakeVocab v;
    FakeCall f;
    std::vector<llama_token> shown = {10, 11, 12};
    Out o = tick(v, shown, false, 2, 40, false, 6, f.call());
    EXPECT_EQ(f.calls, 0);
    EXPECT_EQ(o.text, "十百千");
    EXPECT_EQ(shown.size(), 3u);
    o = tick(v, shown, false, 2, 40, true, 6, f.call());
    EXPECT_EQ(o.text, "十百千");
    EXPECT_TRUE(shown.empty());
    // and a final tick that heard ends it too, its text kept
    FakeCall g;
    shown = {10, 11, 12};
    o = tick(v, shown, true, 1, 40, true, 6, g.call());
    EXPECT_TRUE(shown.empty());
    EXPECT_EQ(o.text.substr(0, std::string("十百").size()), "十百");
}

// a runaway at the cap is cut after the prefix, measured on the prefix's own text: never into it
TEST(Part, ATicksLoopIsCutAfterThePrefix) {
    FakeVocab v;
    FakeCall f;
    std::vector<llama_token> shown = v.tokenize("好的" + repeat("对，", 6) + "嗯");
    f.set = v.tokenize(repeat("对，", 20));
    Out o = tick(v, shown, true, 1, 200, false, 6, f.call());
    EXPECT_TRUE(o.loop_cut);
    std::string pfx = "好的" + repeat("对，", 6);
    EXPECT_EQ(o.text, pfx);
    EXPECT_EQ(v.text(shown), pfx);
    // speech after a repeat stays whole
    FakeCall g;
    shown = v.tokenize("好的" + repeat("对，", 6) + "嗯");
    g.set = v.tokenize("那就这样定了。");
    o = tick(v, shown, true, 1, 200, false, 6, g.call());
    EXPECT_FALSE(o.loop_cut);
    EXPECT_EQ(o.text, pfx + "那就这样定了。");
}

// fa_decode_seam: the typed text forced and trimmable, the draft checked, only what follows the prefix returned
TEST(Part, ABlockForcesThePrefixAndReturnsWhatFollows) {
    FakeVocab v;
    FakeCall f;
    Out o = block(v, true, "一二三", "四五", false, 40, 8, f.call());
    EXPECT_EQ(o.code, 0);
    EXPECT_TRUE(f.trim);
    EXPECT_EQ(f.prefix, (std::vector<llama_token>{1, 2, 3}));
    EXPECT_EQ(f.draft, (std::vector<llama_token>{4, 5}));
    EXPECT_EQ(f.k, 8);
    EXPECT_EQ(f.lim, tick_cap(40, 3));
    // FakeLm's text after the suffix and the prefix, as the call made it: no prefix in front
    std::vector<llama_token> suffix = {100, 1, 2, 3};
    FakeLm lm(16);
    EXPECT_EQ(o.text, v.text(generate(lm, suffix, {4, 5}, 8, tick_cap(40, 3)).tokens));
    // a whole block has no prefix; banned phrases take the draft away (it would steer to them); no draft, none
    block(v, true, "", "四五", true, 40, 8, f.call());
    EXPECT_TRUE(f.prefix.empty());
    EXPECT_TRUE(f.draft.empty());
    block(v, true, "", nullptr, false, 40, 8, f.call());
    EXPECT_TRUE(f.draft.empty());
}

// the cap counts the prefix as typed; a runaway after what the trim left of it is cut back to its end
TEST(Part, ATrimmedBlockIsCappedByThePrefixAsTypedAndCutAfterIt) {
    FakeVocab v;
    FakeCall f;
    f.trim_by = 2;
    f.set = v.tokenize(repeat("对，", 20));
    Out o = block(v, true, "好的" + repeat("对，", 6), nullptr, false, 200, 8, f.call());
    EXPECT_EQ(f.lim, tick_cap(200, 14));
    EXPECT_EQ(v.text(f.prefix), repeat("对，", 6));
    EXPECT_TRUE(o.loop_cut);
    EXPECT_EQ(o.text, "");
}

TEST(Part, ABlockWithoutAFrameOrThatFailedSaysNothing) {
    FakeVocab v;
    FakeCall f;
    Out o = block(v, false, "一二", "三", false, 40, 8, f.call());
    EXPECT_EQ(f.calls, 0);
    EXPECT_EQ(o.code, 0);
    EXPECT_TRUE(o.text.empty());
    f.code = FA_ABORTED;
    o = block(v, true, "一二", "三", false, 40, 8, f.call());
    EXPECT_EQ(o.code, FA_ABORTED);
    EXPECT_TRUE(o.text.empty());
    EXPECT_FALSE(o.loop_cut);
}

TEST(Load, EveryIndexOnceOnAnyNumberOfThreads) {
    for (int nth : {1, 4}) {
        std::vector<std::atomic<int>> done(1000);
        std::atomic<int> bad_w{0};
        EXPECT_TRUE(parallel_for(1000, nth, 0, [&](int64_t i, int w) {
            done[i]++;
            if (w < 0 || w >= nth) bad_w++;
            return true;
        }));
        for (auto &d : done) EXPECT_EQ(d, 1);
        EXPECT_EQ(bad_w, 0);
    }
}

TEST(Load, AFailedJobStopsTheRest) {
    std::vector<int64_t> ran;
    EXPECT_FALSE(parallel_for(10, 1, 0, [&](int64_t i, int) {
        ran.push_back(i);
        return i != 3;
    }));
    EXPECT_EQ(ran, (std::vector<int64_t>{0, 1, 2, 3}));
}

// the file one tensor short: that read fails whichever thread makes it, and so does the load
TEST(Load, AShortReadFailsTheLoad) {
    char path[] = "/tmp/fa-test-XXXXXX";
    int fd = mkstemp(path);
    ASSERT_GE(fd, 0);
    unlink(path);
    std::vector<char> bytes(95);
    for (size_t i = 0; i < bytes.size(); i++) bytes[i] = (char)i;
    ASSERT_EQ(write(fd, bytes.data(), bytes.size()), (ssize_t)bytes.size());
    std::vector<std::vector<char>> got(10, std::vector<char>(10));
    auto job = [&](int64_t i, int) { return pread_full(fd, got[i].data(), 10, (uint64_t)i * 10); };
    EXPECT_TRUE(parallel_for(9, 4, 0, job));
    EXPECT_EQ(got[8][9], (char)89);
    EXPECT_FALSE(parallel_for(10, 4, 0, job));
    close(fd);
}

// a throw on a thread of its own would end the process
TEST(Load, AThrowOnAWorkerFailsTheLoad) {
    std::atomic<bool> threw{false};
    EXPECT_FALSE(parallel_for(100, 4, 0, [&](int64_t, int w) {
        if (w != 0) {
            threw = true;
            throw std::bad_alloc();
        }
        auto end = std::chrono::steady_clock::now() + std::chrono::seconds(5);
        while (!threw && std::chrono::steady_clock::now() < end) std::this_thread::yield();
        return true;
    }));
    EXPECT_TRUE(threw);
}

#if defined(__linux__)
TEST(Load, WorkersOnTheCoresAsked) {
    cpu_set_t all;
    ASSERT_EQ(sched_getaffinity(0, sizeof all, &all), 0);
    int core = 0;
    while (core < 64 && !CPU_ISSET(core, &all)) core++;
    ASSERT_LT(core, 64);
    std::atomic<int> wrong{0}, workers{0};
    parallel_for(100, 3, 1ull << core, [&](int64_t, int w) {
        if (w != 0) {
            workers++;
            cpu_set_t s;
            if (sched_getaffinity(0, sizeof s, &s) != 0 || CPU_COUNT(&s) != 1 || !CPU_ISSET(core, &s)) wrong++;
        }
        std::this_thread::sleep_for(std::chrono::milliseconds(1));
        return true;
    });
    EXPECT_GT(workers, 0);
    EXPECT_EQ(wrong, 0);
}
#endif

}  // namespace
}  // namespace fa
