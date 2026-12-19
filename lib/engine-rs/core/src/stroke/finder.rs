// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::words::{BUCKETED, MIN_LENGTH};
use super::{StrokeIndex, StrokeKeys, StrokeWords, java_compare};
use crate::data::NO_WORD;
use crate::lattice::{ModelScores, TextWords, TextWordsScratch, WordScorer, previous};
use std::cell::RefCell;
use std::collections::HashSet;
use std::sync::Arc;

/// What the user has learned, as the 笔画 session reads it (`TableLanguage`, its `Habits` and `UserModel`); a
/// pattern stands for its code (`Code(kind, pattern)`). Every default is the user who has learned nothing.
pub trait StrokeUser {
    /// `TableLanguage.blockedUnder(code)`: [text] blocked under [pattern].
    fn blocked_under(&self, _pattern: &[u16], _text: &[u16]) -> bool {
        false
    }

    /// `TableLanguage.held`: a character 生僻字屏蔽 holds back.
    fn held(&self, _text: &[u16]) -> bool {
        false
    }

    /// `UserModel.blocksText`: a word blocked in pinyin.
    fn blocks_text(&self, _text: &[u16]) -> bool {
        false
    }

    /// `StrokeSession.ownWords`: the user's words of [n] characters [matches] takes, most typed first.
    fn own_words(&self, _n: usize, _matches: &mut dyn FnMut(&[u16]) -> bool) -> Vec<Vec<u16>> {
        Vec::new()
    }

    /// `Habits.typedWhole`: the texts of [n] characters put in whole with no reading lately, most used first.
    fn typed_whole(&self, _n: usize) -> Arc<Vec<Vec<u16>>> {
        Arc::default()
    }

    /// `Habits.typedApart`: those only typed a character at a time, never picked.
    fn typed_apart(&self, _n: usize) -> Arc<Vec<Vec<u16>>> {
        Arc::default()
    }

    /// `Habits.used(code)`, then `Habits.pinned(code)`: what was picked or pinned under [pattern].
    fn used(&self, _pattern: &[u16]) -> Vec<Vec<u16>> {
        Vec::new()
    }

    /// `StrokeSession.byHabit` past its wildcard check: [texts] by their uses under [pattern], a pin first.
    fn by_habit(&self, _pattern: &[u16], texts: Vec<Vec<u16>>) -> Vec<Vec<u16>> {
        texts
    }
}

/// The user who has learned nothing.
pub struct NoUser;

impl StrokeUser for NoUser {}

/// [StrokeWords::matches] of many texts under one pattern.
struct FirstMatches<'f, 's, 'a> {
    words: &'f StrokeWords<'s, 'a>,
    parts: &'f [Vec<u16>],
    // by the first UTF-16 unit: not looked up, not one, one
    firsts: Vec<u8>,
}

impl<'f, 's, 'a> FirstMatches<'f, 's, 'a> {
    fn new(words: &'f StrokeWords<'s, 'a>, parts: &'f [Vec<u16>]) -> Self {
        FirstMatches { words, parts, firsts: vec![0; 1 << 16] }
    }

    fn matches(&mut self, text: &[u16]) -> bool {
        let Some(&c) = text.first() else { return false };
        let first = &mut self.firsts[c as usize];
        if *first == 0 {
            // half of a character past the BMP is none alone
            let one = (0xD800..0xE000).contains(&c) || self.words.matches(&[c], &self.parts[..1]);
            *first = 1 + one as u8;
        }
        *first == 2 && self.words.matches(text, self.parts)
    }
}

/// A candidate the 笔画 session lists: `StrokeSession.Found`. [partial]: a character of the first part alone,
/// the rest still typed after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub text: Vec<u16>,
    pub partial: bool,
}

// how many candidates a pattern gathers: pages past these are seldom turned to
const MAX_FOUND: usize = 300;
// the first ones the text before reorders, the rest as the frequencies have them
const RERANKED: usize = 64;
// the characters a pattern looks through
const MAX_LOOKED: usize = 3000;
const OWN_FIRST: usize = 2;
// a pattern of a stroke a character matches many: the most used lead, the rest wait for the dictionary's best
const TYPED_FIRST: usize = 4;
// one only recalled from characters typed apart, never picked, may be any two neighbours (才烧): so many of the
// dictionary's, then so many of these, so that the dictionary's first five stay and one is on the first page of ten
const APART_AMONG: [(usize, usize); 2] = [(5, 1), (4, 3)];
// a word made of two: the first part's likeliest few, each with the rest's likeliest many, at most so many kept
const COMPOSED_LEFT: usize = 8;
const COMPOSED_RIGHT: usize = 64;
const COMPOSED_MAX: usize = 10;
const COMPOSED_LOOKED: usize = 5_000;
// where a character of just the strokes typed goes, if not already above
const WHOLE_PLACES: [usize; 2] = [1, 2];
// the fewest strokes of each part for a new word of whole characters to go second (`of_wholes`).
const WHOLE_WORD_STROKES: usize = 3;
// PinyinSession's RECENT: the text before a session keeps
const RECENT: usize = 128;

/// What the 笔画 session (`StrokeSession`) lists for a pattern after the text before: its `update`, which is
/// `charsFound` for one character's strokes and `wordsFound` for a 分词 pattern. The session itself (keys,
/// picks, 联想, learning) is not ported; this is its ranking, the user's part through [`StrokeUser`].
pub struct StrokeFinder<'f, 's, 'a, S: WordScorer = ModelScores<'f, 'a>> {
    pub index: &'f StrokeIndex<'s, 'a>,
    pub words: &'f StrokeWords<'s, 'a>,
    pub text_words: &'f TextWords<'f, 'a, S>,
    pub user: &'f dyn StrokeUser,
    scratch: RefCell<TextWordsScratch>,
}

// a LinkedHashSet of texts
#[derive(Default)]
struct Listed {
    texts: Vec<Vec<u16>>,
    has: HashSet<Vec<u16>>,
}

impl Listed {
    fn add(&mut self, t: &[u16]) {
        if self.has.insert(t.to_vec()) {
            self.texts.push(t.to_vec());
        }
    }

    fn contains(&self, t: &[u16]) -> bool {
        self.has.contains(t)
    }
}

impl<'f, 's, 'a, S: WordScorer> StrokeFinder<'f, 's, 'a, S> {
    pub fn new(
        index: &'f StrokeIndex<'s, 'a>,
        words: &'f StrokeWords<'s, 'a>,
        text_words: &'f TextWords<'f, 'a, S>,
        user: &'f dyn StrokeUser,
    ) -> Self {
        StrokeFinder { index, words, text_words, user, scratch: RefCell::new(TextWordsScratch::default()) }
    }

    /// The session's list for [pattern] typed after [before] (`Predictions.context`: the text before, as kept).
    pub fn found(&self, pattern: &[u16], before: &[u16]) -> Vec<Found> {
        if pattern.is_empty() {
            return Vec::new();
        }
        let previous = previous(&self.text_words.last_two(recent_tail(before)));
        if pattern.contains(&StrokeKeys::SEPARATOR) {
            self.words_found(pattern, previous)
        } else {
            self.chars_found(pattern, pattern, previous, true)
                .into_iter()
                .map(|text| Found { text, partial: false })
                .collect()
        }
    }

    // `allowed(code())`: the whole pattern's blocks, whichever part is looked up
    fn allowed(&self, pattern: &[u16], text: &[u16]) -> bool {
        !self.user.blocked_under(pattern, text) && !self.user.held(text)
    }

    fn log_prob(&self, text: &[u16], (prev2, prev): (i32, i32)) -> f32 {
        self.text_words.log_prob_in(text, prev2, prev, &mut self.scratch.borrow_mut())
    }

    // `charsFound`: [ordered] false after words, whose ranks these would replace
    fn chars_found(&self, pattern: &[u16], p: &[u16], previous: (i32, i32), ordered: bool) -> Vec<Vec<u16>> {
        let ok = |t: &[u16]| self.allowed(pattern, t);
        let all: Vec<Vec<u16>> = self.index.chars(p).take(MAX_LOOKED).filter(|t| ok(t)).take(MAX_FOUND).collect();
        let head = &all[..all.len().min(RERANKED)];
        let top =
            if previous == (NO_WORD, NO_WORD) { head.to_vec() } else { by_score(head, |t| self.log_prob(t, previous)) };
        let mut texts = top;
        texts.extend_from_slice(&all[head.len()..]);
        let whole: Vec<Vec<u16>> = self.index.whole(p, WHOLE_PLACES.len() + 1).into_iter().filter(|t| ok(t)).collect();
        let listed = with_whole(&texts, &whole);
        if ordered { self.by_habit(pattern, listed) } else { listed }
    }

    // `byHabit`: none under a wildcard, no code of the character
    fn by_habit(&self, pattern: &[u16], texts: Vec<Vec<u16>>) -> Vec<Vec<u16>> {
        if pattern.contains(&StrokeKeys::WILDCARD) || texts.is_empty() {
            return texts;
        }
        self.user.by_habit(pattern, texts)
    }

    // `wordsFound`
    fn words_found(&self, pattern: &[u16], previous: (i32, i32)) -> Vec<Found> {
        let parts: Vec<Vec<u16>> = pattern.split(|&c| c == StrokeKeys::SEPARATOR).map(<[u16]>::to_vec).collect();
        // a word blocked in pinyin is no word here either, as a table has the dictionary's
        let ok = |t: &[u16]| self.allowed(pattern, t) && !self.user.blocks_text(t);
        let mut listed = Vec::new();
        if parts.len() >= MIN_LENGTH {
            // what was put in whole by its look before, however many strokes each character had then, first
            // each first character looked up once: the user's may be tens of thousands
            let mut firsts = FirstMatches::new(self.words, &parts);
            let mut fits = |t: &[u16]| firsts.matches(t) && ok(t);
            let mut matching =
                |texts: Arc<Vec<Vec<u16>>>| -> Vec<Vec<u16>> { texts.iter().filter(|t| fits(t)).cloned().collect() };
            let typed = matching(self.user.typed_whole(parts.len()));
            let apart = matching(self.user.typed_apart(parts.len()));
            // the user's typed most first, a few ahead of the dictionary's
            let mine = self.user.own_words(parts.len(), &mut fits);
            let dictionary: Vec<Vec<u16>> =
                self.words.find(&parts, super::words::MAX_LOOKED).filter(|t| ok(t)).take(MAX_FOUND).collect();
            let head = &dictionary[..dictionary.len().min(RERANKED)];
            let top = if previous == (NO_WORD, NO_WORD) {
                head.to_vec()
            } else {
                by_score(head, |t| self.log_prob(t, previous))
            };
            let mut texts = Listed::default();
            typed.iter().take(TYPED_FIRST).for_each(|t| texts.add(t));
            mine.iter().take(OWN_FIRST).for_each(|t| texts.add(t));
            let (mut top, mut apart) = (top.iter(), apart.iter());
            for (dictionary, recalled) in APART_AMONG {
                top.by_ref().take(dictionary).for_each(|t| texts.add(t));
                apart.by_ref().take(recalled).for_each(|t| texts.add(t));
            }
            top.for_each(|t| texts.add(t));
            typed.iter().skip(TYPED_FIRST).for_each(|t| texts.add(t));
            apart.for_each(|t| texts.add(t));
            mine.iter().skip(OWN_FIRST).for_each(|t| texts.add(t));
            dictionary[head.len()..].iter().for_each(|t| texts.add(t));
            // one the dictionary lacks, of each part's character of just its strokes (日'王): second, as such a
            // character is among characters, not past hundreds of the dictionary's or past a full list not at all
            let new_whole = self.of_wholes(&parts).filter(|w| !texts.contains(w) && ok(w));
            // past a full list they would never be turned to; past the buckets' length the splits are too many to weigh
            if dictionary.len() < MAX_FOUND && parts.len() <= BUCKETED {
                for t in self.composed(&parts, &texts, previous, &ok) {
                    texts.add(&t);
                }
            }
            // one pinned or picked here stays, wherever the sentence model now puts it
            let kept: Vec<Vec<u16>> = self
                .user
                .used(pattern)
                .into_iter()
                .filter(|t| !texts.contains(t) && self.words.matches(t, &parts) && ok(t))
                .collect();
            kept.iter().for_each(|t| texts.add(t));
            let mut texts = texts.texts;
            if let Some(w) = new_whole {
                texts.retain(|t| *t != w);
                texts.insert(texts.len().min(WHOLE_PLACES[0]), w);
            }
            listed = self.by_habit(pattern, texts).into_iter().map(|text| Found { text, partial: false }).collect();
        }
        // then the first character alone, the rest still typed after it
        let first = &parts[0];
        if !first.is_empty() {
            let ordered = listed.is_empty();
            listed.extend(
                self.chars_found(pattern, first, previous, ordered)
                    .into_iter()
                    .map(|text| Found { text, partial: true }),
            );
        }
        listed
    }

    // each part's likeliest character of just its strokes, none under a wildcard; a part of fewer than
    // [WHOLE_WORD_STROKES] is likelier a character's start (能不能 as znsz'h'znsz) than all of one
    fn of_wholes(&self, parts: &[Vec<u16>]) -> Option<Vec<u16>> {
        if parts.iter().any(|p| p.len() < WHOLE_WORD_STROKES || p.contains(&StrokeKeys::WILDCARD)) {
            return None;
        }
        let mut word = Vec::new();
        for p in parts {
            let c = self.index.whole(p, 1).into_iter().next()?;
            if self.user.held(&c) || self.user.blocks_text(&c) {
                return None;
            }
            word.extend(c);
        }
        Some(word)
    }

    // `composed`: what the dictionary has not whole (能不能), as the sentence model likes it after the text before
    fn composed(
        &self,
        parts: &[Vec<u16>],
        have: &Listed,
        previous: (i32, i32),
        ok: &dyn Fn(&[u16]) -> bool,
    ) -> Vec<Vec<u16>> {
        if parts.iter().any(|p| p.first().is_none_or(|&f| f == StrokeKeys::WILDCARD)) {
            return Vec::new();
        }
        let side = |p: &[Vec<u16>], n: usize| -> Vec<Vec<u16>> {
            let found: Box<dyn Iterator<Item = Vec<u16>>> = if p.len() == 1 {
                Box::new(self.index.chars(&p[0]).take(COMPOSED_LOOKED))
            } else {
                Box::new(self.words.find(p, COMPOSED_LOOKED))
            };
            found.filter(|t| !self.user.held(t) && !self.user.blocks_text(t)).take(n).collect()
        };
        // first found first among equals, as the sort is stable
        let mut scored = Listed::default();
        let mut scores = Vec::new();
        for at in 1..parts.len() {
            let right = side(&parts[at..], COMPOSED_RIGHT);
            if right.is_empty() {
                continue;
            }
            for l in side(&parts[..at], COMPOSED_LEFT) {
                for r in &right {
                    let text = [l.as_slice(), r.as_slice()].concat();
                    if !have.contains(&text) && !scored.contains(&text) && ok(&text) {
                        scores.push(self.log_prob(&text, previous));
                        scored.add(&text);
                    }
                }
            }
        }
        let mut at: Vec<usize> = (0..scored.texts.len()).collect();
        at.sort_by(|&a, &b| java_compare(scores[b], scores[a]));
        at.into_iter().take(COMPOSED_MAX).map(|i| scored.texts[i].clone()).collect()
    }
}

// `byScore`: each score worked out once, then a stable sort, likeliest first
fn by_score(texts: &[Vec<u16>], mut score: impl FnMut(&[u16]) -> f32) -> Vec<Vec<u16>> {
    let scores: Vec<f32> = texts.iter().map(|t| score(t)).collect();
    let mut at: Vec<usize> = (0..texts.len()).collect();
    at.sort_by(|&a, &b| java_compare(scores[b], scores[a]));
    at.into_iter().map(|i| texts[i].clone()).collect()
}

// `withWhole`: a character of just these strokes into the first free of WHOLE_PLACES, one already in the
// first places kept where it is
fn with_whole(texts: &[Vec<u16>], whole: &[Vec<u16>]) -> Vec<Vec<u16>> {
    let mut head: [Option<Vec<u16>>; WHOLE_PLACES[1] + 1] = Default::default();
    for w in whole {
        if let Some(at) = texts.iter().position(|t| t == w).filter(|&at| at < head.len()) {
            head[at] = Some(w.clone());
        }
    }
    let in_head = |head: &[Option<Vec<u16>>], t: &[u16]| head.iter().any(|h| h.as_deref() == Some(t));
    let lifted: Vec<Vec<u16>> = whole.iter().filter(|w| !in_head(&head, w)).cloned().collect();
    let mut lifted = lifted.into_iter();
    for at in WHOLE_PLACES {
        if head[at].is_none() {
            if let Some(w) = lifted.next() {
                head[at] = Some(w);
            }
        }
    }
    let rest: Vec<Vec<u16>> = texts.iter().filter(|t| !in_head(&head, t)).cloned().collect();
    let mut rest = rest.into_iter();
    for h in head.iter_mut() {
        if h.is_none() {
            *h = rest.next();
        }
    }
    head.into_iter().flatten().chain(rest).collect()
}

// `recentTail`: the last RECENT units of [text], not starting inside a pair
fn recent_tail(text: &[u16]) -> &[u16] {
    if text.len() <= RECENT {
        return text;
    }
    let from = text.len() - RECENT;
    &text[if (0xDC00..0xE000).contains(&text[from]) { from + 1 } else { from }..]
}
