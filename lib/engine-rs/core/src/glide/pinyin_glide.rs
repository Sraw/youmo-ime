// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{GlideLayout, GlidePath, Weights};
use crate::data::{NO_WORD, PinyinData, PinyinDictionary, WordIndex};
use crate::lattice::{Penalties, StartWords, UserWords};
use crate::learn::imported::spelled;
use crate::pinyin::{ShuangpinScheme, syllables};
use crate::session::GlideReading;
use crate::text::{Text, u16s};
use crate::util::java_max;

/// `PinyinGlide.MAX_LETTERS`.
pub const MAX_LETTERS: usize = 30;

/// `PinyinGlide.SEPARATOR`: the pinyin session reads it as a syllable boundary.
pub const SEPARATOR: u16 = b'\'' as u16;

/// `PinyinGlide.WEIGHTS`: the path weighs more than English's, unigrams being lower in a much larger vocabulary.
pub const WEIGHTS: Weights =
    Weights { near: 1.0, ends: 1.2, shape: 5.0, proximity: 6.25, edges: 2.0, corner: 1.5, turn: 0.8 };

/// `PinyinGlide.User`: the user's part, asked once per glide; [version] changes with anything that changes scores,
/// blocks or additions (None for none).
pub struct GlideUser<'u> {
    pub version: Option<Vec<i64>>,
    pub unigram: Option<&'u dyn Fn(i32) -> f32>,
    pub words: Option<&'u dyn UserWords>,
    pub learned: Option<&'u dyn Fn(i32) -> bool>,
    pub blocked: &'u dyn Fn(i32, i32) -> bool,
}

impl GlideUser<'_> {
    /// `User.NONE`.
    pub fn none() -> GlideUser<'static> {
        GlideUser { version: None, unigram: None, words: None, learned: None, blocked: &|_, _| false }
    }
}

/// `PinyinGlide.Spelling`: the keys a glide passes for a syllable per scheme; [separated]: syllables typed apart by
/// [SEPARATOR].
pub struct Spelling {
    pub separated: bool,
    spelt: Vec<Option<Text>>,
}

impl Spelling {
    /// `Spelling.FULL`.
    pub fn full() -> Self {
        let s = syllables();
        Spelling { separated: true, spelt: (0..s.count() as i32).map(|i| Some(u16s(s.spelling(i)))).collect() }
    }

    /// `Spelling.shuangpin`.
    pub fn shuangpin(scheme: &ShuangpinScheme) -> Self {
        let n = syllables().count() as i32;
        Spelling { separated: false, spelt: (0..n).map(|i| scheme.encode(i).map(|e| u16s(&e))).collect() }
    }

    pub fn of(&self, syllable: i32) -> Option<&[u16]> {
        self.spelt[syllable as usize].as_deref()
    }
}

/// Pinyin glide typing (`PinyinGlide`): one word's syllables per glide, walking the dictionary's syllable trie and
/// the user's beside it, each syllable's keys held to the path by [GlidePath]; a reading scores by its likeliest
/// unblocked word less the fitting cost.
pub struct PinyinGlide<'d> {
    data: &'d PinyinData<'d>,
    index: &'d WordIndex<'d, 'd>,
    weights: Weights,
    imported_penalty: f32,
    // each node's likeliest uncounted word score as first asked (NaN till then)
    likeliest: Vec<f32>,
    likeliest_word: Vec<i32>,
    // nodes with a counted word when [likeliest] was computed: only those are redone each glide
    has_learned: Vec<bool>,
    scored_for: Option<Vec<i64>>,
    /// `lastSteps`.
    pub last_steps: u32,
}

impl<'d> PinyinGlide<'d> {
    pub fn new(data: &'d PinyinData<'d>, index: &'d WordIndex<'d, 'd>, weights: Weights, penalties: Penalties) -> Self {
        let n = data.dictionary.node_count();
        PinyinGlide {
            data,
            index,
            weights,
            imported_penalty: penalties.imported,
            likeliest: vec![f32::NAN; n],
            likeliest_word: vec![0; n],
            has_learned: vec![false; n],
            scored_for: None,
            last_steps: 0,
        }
    }

    /// `decode`.
    pub fn decode(
        &mut self,
        path: &[f32],
        layout: &GlideLayout,
        limit: usize,
        spelling: &Spelling,
        user: &GlideUser,
    ) -> Vec<GlideReading> {
        if limit == 0 {
            return Vec::new();
        }
        let mut glide = GlidePath::new(path, layout, self.weights, MAX_LETTERS);
        if glide.points == 0 {
            return Vec::new();
        }
        if user.version != self.scored_for {
            self.likeliest.fill(f32::NAN);
        }
        self.scored_for = user.version.clone();
        let mut search = Search {
            g: self,
            user,
            glide: &mut glide,
            spelling,
            limit,
            syllables: [0; MAX_LETTERS],
            picked: NO_WORD,
            best: Vec::new(),
        };
        search.visit(search.roots(), 0, 0);
        let found = std::mem::take(&mut search.best);
        let out = found.iter().map(|f| reading(self.data, user, spelling, f)).collect();
        self.last_steps = glide.steps;
        out
    }

    fn likeliest(&mut self, user: &GlideUser, node: i32) -> f32 {
        let known = self.likeliest[node as usize];
        if !known.is_nan() {
            return known;
        }
        let d = &self.data.dictionary;
        let mut best = f32::NEG_INFINITY;
        let mut counted = false;
        for i in 0..d.word_count(node) {
            let word = d.word(node, i);
            let is_learned = user.learned.is_some_and(|l| l(word));
            if is_learned {
                counted = true;
            }
            if is_learned || (user.blocked)(word, node) {
                continue;
            }
            let score = self.score(user, word) + d.weight(node, i);
            if score > best {
                best = score;
                self.likeliest_word[node as usize] = word;
            }
        }
        self.likeliest[node as usize] = best;
        self.has_learned[node as usize] = counted;
        best
    }

    // or its characters' in sequence where likelier, as the session's best path takes them (你好 as 你 then 好)
    fn score(&self, user: &GlideUser, word: i32) -> f32 {
        let model = &self.data.model;
        let own = match user.unigram {
            Some(u) => u(word),
            None if word < model.vocabulary_size => model.score1(word),
            None => model.score1(NO_WORD),
        };
        let text = text(self.data, user, word);
        if text.len() < 2 {
            return own;
        }
        let mut prev = NO_WORD;
        let mut chars = 0f32;
        for &c in &text {
            let id = self.index.find(&[c]);
            chars += if id == NO_WORD { model.score1(NO_WORD) } else { model.score2(prev, id) };
            prev = id;
        }
        java_max(own, chars)
    }
}

fn text(data: &PinyinData, user: &GlideUser, word: i32) -> Text {
    if (word as usize) < data.vocabulary.size() {
        data.vocabulary.utf16(word as usize)
    } else {
        user.words.expect("the user's words").text(word)
    }
}

fn reading(data: &PinyinData, user: &GlideUser, spelling: &Spelling, f: &Found) -> GlideReading {
    let mut keys = Text::new();
    for (i, &s) in f.syllables.iter().enumerate() {
        if i > 0 && spelling.separated {
            keys.push(SEPARATOR);
        }
        keys.extend_from_slice(spelling.of(s).unwrap_or(&[]));
    }
    GlideReading { keys, word: text(data, user, f.word), score: f.score, pinyin: spelled(&f.syllables) }
}

/// `Search.Found`.
struct Found {
    word: i32,
    syllables: Vec<i32>,
    score: f32,
}

/// `Search.Nodes`: the dictionary's, the user's, the imported-only and the merged tries' nodes, -1 for none.
#[derive(Clone, Copy)]
struct Nodes {
    node: i32,
    user: i32,
    start: i32,
    merged: i32,
}

/// `PinyinGlide.Search`.
struct Search<'s, 'd, 'l> {
    g: &'s mut PinyinGlide<'d>,
    user: &'s GlideUser<'s>,
    glide: &'s mut GlidePath<'l>,
    spelling: &'s Spelling,
    limit: usize,
    syllables: [i32; MAX_LETTERS],
    picked: i32,
    // ties keep the earlier
    best: Vec<Found>,
}

impl<'s, 'd> Search<'s, 'd, '_> {
    fn words(&self) -> &'s dyn UserWords {
        self.user.words.expect("the user's words")
    }

    fn starts(&self) -> &'s dyn StartWords {
        self.words().start_words().expect("imported words")
    }

    fn merged(&self) -> &'s dyn StartWords {
        self.words().merged_words().expect("merged words")
    }

    fn trie(&self, starts: bool) -> &'s dyn StartWords {
        if starts { self.starts() } else { self.merged() }
    }

    fn data(&self) -> &'d PinyinData<'d> {
        self.g.data
    }

    fn roots(&self) -> Nodes {
        let words = self.user.words;
        Nodes {
            node: PinyinDictionary::ROOT,
            user: words.map_or(-1, |w| w.root()),
            start: words.and_then(|w| w.start_words()).map_or(-1, |s| s.root()),
            merged: words.and_then(|w| w.merged_words()).map_or(-1, |m| m.root()),
        }
    }

    fn user_child(&self, node: i32, s: i32) -> i32 {
        if node >= 0 { self.words().child(node, s) } else { -1 }
    }

    fn start_child(&self, node: i32, s: i32) -> i32 {
        if node >= 0 { self.starts().child(node, s) } else { -1 }
    }

    fn merged_child(&self, node: i32, s: i32) -> i32 {
        if node >= 0 { self.merged().child(node, s) } else { -1 }
    }

    fn visit(&mut self, at: Nodes, depth: usize, count: usize) {
        if at.node >= 0 {
            let d = &self.data().dictionary;
            let first = d.first_child(at.node);
            for child in first..first + d.child_count(at.node) {
                let s = d.syllable(child);
                let next = Nodes {
                    node: child,
                    user: self.user_child(at.user, s),
                    start: self.start_child(at.start, s),
                    merged: self.merged_child(at.merged, s),
                };
                self.reach(next, s, depth, count);
            }
        }
        if at.user >= 0 && self.words().child_count(at.user) > 0 {
            self.visit_users(at, depth, count);
        }
        if at.start >= 0 {
            self.visit_others(at, true, at.start, depth, count);
        }
        if at.merged >= 0 {
            self.visit_others(at, false, at.merged, depth, count);
        }
    }

    // the user's trie only tells a child by syllable, and is small
    fn visit_users(&mut self, at: Nodes, depth: usize, count: usize) {
        for s in 0..syllables().count() as i32 {
            let user_child = self.words().child(at.user, s);
            if user_child >= 0 && (at.node < 0 || self.data().dictionary.child(at.node, s) < 0) {
                let next = Nodes {
                    node: -1,
                    user: user_child,
                    start: self.start_child(at.start, s),
                    merged: self.merged_child(at.merged, s),
                };
                self.reach(next, s, depth, count);
            }
        }
    }

    // [starts]: the imported-only trie, else the merged one
    fn visit_others(&mut self, at: Nodes, starts: bool, trie_node: i32, depth: usize, count: usize) {
        let trie = self.trie(starts);
        let first = trie.first_child(trie_node);
        for child in first..first + trie.child_count(trie_node) {
            let s = trie.syllable(child);
            let in_dictionary = at.node >= 0 && self.data().dictionary.child(at.node, s) >= 0;
            let in_user_trie = at.user >= 0 && self.words().child(at.user, s) >= 0;
            let in_starts = !starts && at.start >= 0 && self.starts().child(at.start, s) >= 0;
            if !in_dictionary && !in_user_trie && !in_starts {
                let start = if starts { child } else { -1 };
                let next = Nodes { node: -1, user: -1, start, merged: self.merged_child(at.merged, s) };
                self.reach(next, s, depth, count);
            }
        }
    }

    fn reach(&mut self, at: Nodes, syllable: i32, depth: usize, count: usize) {
        let Some(d) = self.stepped(syllable, depth) else { return };
        self.syllables[count] = syllable;
        let any = (at.node >= 0 && self.data().dictionary.word_count(at.node) > 0)
            || (at.user >= 0 && self.words().word_count(at.user) > 0)
            || (at.start >= 0 && self.starts().word_count(at.start) > 0)
            || (at.merged >= 0 && self.merged().word_count(at.merged) > 0);
        if any && let Some(cost) = self.glide.cost(d) {
            let score = self.pick(at) - cost;
            self.keep(count + 1, score);
        }
        if d < MAX_LETTERS {
            self.visit(at, d, count + 1);
        }
    }

    fn pick(&mut self, at: Nodes) -> f32 {
        let user = self.user;
        let mut best = f32::NEG_INFINITY;
        self.picked = NO_WORD;
        if at.node >= 0 {
            best = self.g.likeliest(user, at.node);
            if best > f32::NEG_INFINITY {
                self.picked = self.g.likeliest_word[at.node as usize];
            }
            if user.learned.is_some() && self.g.has_learned[at.node as usize] {
                best = self.pick_learned(at.node, best);
            }
        }
        if at.user >= 0 {
            let own = self.words();
            for i in 0..own.word_count(at.user) {
                let word = own.word(at.user, i);
                if (user.blocked)(word, -1) {
                    continue;
                }
                let score = self.g.score(user, word);
                if score > best {
                    best = score;
                    self.picked = word;
                }
            }
        }
        if at.start >= 0 {
            let (imported, own) = (self.starts(), self.words());
            for i in 0..imported.word_count(at.start) {
                let word = imported.word(at.start, i);
                if !own.start_only(word) || (user.blocked)(word, -1) {
                    continue;
                }
                let score = self.g.score(user, word) + self.g.imported_penalty;
                if score > best {
                    best = score;
                    self.picked = word;
                }
            }
        }
        if at.merged >= 0
            && let Some(top) = self.pick_merged(at.merged, best)
        {
            best = top;
        }
        best
    }

    // words come best first and rime-frost has hundreds per syllable, so the first is the one scored
    fn pick_merged(&mut self, merged_node: i32, above: f32) -> Option<f32> {
        let user = self.user;
        let (trie, words) = (self.merged(), self.words());
        let learned = user.learned;
        // the user's chosen or learned words score above their file rank: look past the first
        let chosen = words.any_merged_chosen() || (learned.is_some() && words.any_merged_counted());
        let mut top = above;
        let mut best = NO_WORD;
        let mut seen = false;
        for i in 0..trie.word_count(merged_node) {
            let word = trie.word(merged_node, i);
            let theirs = words.chosen(word) || learned.is_some_and(|l| l(word));
            if (!seen || theirs) && !(user.blocked)(word, -1) {
                let score = self.g.score(user, word);
                if score > top {
                    top = score;
                    best = word;
                }
                seen = true;
                if !chosen {
                    break;
                }
            }
        }
        if best == NO_WORD {
            return None;
        }
        self.picked = best;
        Some(top)
    }

    fn pick_learned(&mut self, node: i32, above: f32) -> f32 {
        let user = self.user;
        let counted = user.learned.expect("learned");
        let d = &self.data().dictionary;
        let mut best = above;
        for i in 0..d.word_count(node) {
            let word = d.word(node, i);
            if !counted(word) || (user.blocked)(word, node) {
                continue;
            }
            let score = self.g.score(user, word) + d.weight(node, i);
            if score > best {
                best = score;
                self.picked = word;
            }
        }
        best
    }

    fn keep(&mut self, count: usize, score: f32) {
        if score == f32::NEG_INFINITY {
            return;
        }
        if self.best.len() == self.limit && self.best.last().is_some_and(|l| score <= l.score) {
            return;
        }
        let mut at = self.best.len();
        while at > 0 && self.best[at - 1].score < score {
            at -= 1;
        }
        let found = Found { word: self.picked, syllables: self.syllables[..count].to_vec(), score };
        self.best.insert(at, found);
        if self.best.len() > self.limit {
            self.best.pop();
        }
    }

    fn stepped(&mut self, syllable: i32, depth: usize) -> Option<usize> {
        let spellings: &'s Spelling = self.spelling;
        let spelling = spellings.of(syllable)?;
        let mut d = depth;
        for &ch in spelling {
            if d >= MAX_LETTERS || !self.glide.step(d, ch) {
                return None;
            }
            d += 1;
        }
        Some(d)
    }
}
