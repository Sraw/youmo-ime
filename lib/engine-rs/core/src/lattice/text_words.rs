// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use std::borrow::Cow;

use super::WordScorer;
use crate::data::{NO_WORD, NgramModel, Trigrams, WordIndex};
use crate::text::is_han;
use crate::util::java_max;

/// The longest word looked for (`TextWords.MAX_WORD`): the model's are shorter, but for a few names.
pub const MAX_WORD: usize = 8;
const WINDOW: usize = 3 * MAX_WORD;
// `MIN_SPLIT`: a word this long is split again by `splitLong`
const MIN_SPLIT: usize = 3;
// logProb's states at an offset: a word ending there per length, or the word before
const STATES: usize = MAX_WORD + 1;

/// `TextWords`' default scorer, `{ prev2, prev, word -> model.score(prev2, prev, word) }`: the model unclamped,
/// its context packed and looked up at each word.
#[derive(Clone, Copy)]
pub struct ModelScores<'m, 'a>(pub &'m NgramModel<'a>);

impl WordScorer for ModelScores<'_, '_> {
    fn score_after(&self, context: i64, _trigrams: Trigrams, word: i32) -> f32 {
        let m = self.0;
        let c = m.context((context >> 32) as i32, context as i32);
        m.score_after(c, m.trigrams(c), word)
    }
}

impl<S: WordScorer + ?Sized> WordScorer for &S {
    fn context(&self, prev2: i32, prev: i32) -> i64 {
        (**self).context(prev2, prev)
    }

    fn trigrams(&self, context: i64) -> Trigrams {
        (**self).trigrams(context)
    }

    fn score_after(&self, context: i64, trigrams: Trigrams, word: i32) -> f32 {
        (**self).score_after(context, trigrams, word)
    }
}

/// `TextWords.Scratch`: [`TextWords::log_prob_in`]'s working arrays, kept by a caller scoring many texts.
#[derive(Default)]
pub struct TextWordsScratch {
    score: Vec<f32>,
    last: Vec<i32>,
    before: Vec<i32>,
}

/// Words of text by the model (`lattice/TextWords.kt`), for text the engine did not decode (tables, 笔画):
/// [log_prob](Self::log_prob) weighs a text split to be likeliest after the words before it,
/// [last_two](Self::last_two) reads those words off the text before.
pub struct TextWords<'d, 'a, S: WordScorer> {
    model: &'d NgramModel<'a>,
    index: &'d WordIndex<'d, 'a>,
    scorer: S,
}

impl<'d, 'a, S: WordScorer> TextWords<'d, 'a, S> {
    pub fn new(model: &'d NgramModel<'a>, index: &'d WordIndex<'d, 'a>, scorer: S) -> Self {
        TextWords { model, index, scorer }
    }

    /// The same words weighed by [scorer]: `TextWords(model, index, scorer)` over the same data.
    pub fn with_scorer<T: WordScorer>(&self, scorer: T) -> TextWords<'d, 'a, T> {
        TextWords { model: self.model, index: self.index, scorer }
    }

    /// The model the words are weighed by.
    pub fn model(&self) -> &'d NgramModel<'a> {
        self.model
    }

    /// What weighs the words.
    pub fn scorer(&self) -> &S {
        &self.scorer
    }

    /// `id`: [`NO_WORD`] for none.
    pub fn id(&self, text: &[u16]) -> i32 {
        self.index.find(text)
    }

    /// `lastTwo`: the last two words [text] ends with, last last; fewer if it has fewer; none if it ends with a
    /// char no model word covers. [`NO_WORD`] for a non-word first.
    pub fn last_two(&self, text: &[u16]) -> Vec<i32> {
        let from = text.len().saturating_sub(WINDOW);
        let n = text.len() - from;
        if n == 0 {
            return Vec::new();
        }
        let (word, start) = self.split(&text[from..], MAX_WORD);
        let last = word[n];
        if last == NO_WORD {
            return Vec::new();
        }
        let begin = start[n];
        if begin == 0 { vec![last] } else { vec![word[begin], last] }
    }

    /// `logProb(text, prev2, prev)`: log10 P of [text] after [prev2] and [prev], split to be likeliest; an
    /// uncovered char is `<unk>`.
    pub fn log_prob(&self, text: &[u16], prev2: i32, prev: i32) -> f32 {
        self.log_prob_in(text, prev2, prev, &mut TextWordsScratch::default())
    }

    /// [log_prob](Self::log_prob) in [scratch]'s arrays.
    pub fn log_prob_in(&self, text: &[u16], prev2: i32, prev: i32, scratch: &mut TextWordsScratch) -> f32 {
        let n = text.len();
        if n == 0 {
            return 0.0;
        }
        let size = (n + 1) * STATES;
        if scratch.score.len() < size {
            scratch.score = vec![0.0; size];
            scratch.last = vec![0; size];
            scratch.before = vec![0; size];
        }
        let TextWordsScratch { score, last, before } = scratch;
        score[..size].fill(f32::NEG_INFINITY);
        score[0] = 0.0;
        last[0] = prev;
        before[0] = prev2;
        let mut ids = [NO_WORD; MAX_WORD + 1];
        for begin in 0..n {
            let longest = MAX_WORD.min(n - begin);
            for length in 1..=longest {
                ids[length] = self.index.find(&text[begin..begin + length]);
            }
            for s in begin * STATES..(begin + 1) * STATES {
                if score[s] == f32::NEG_INFINITY {
                    continue;
                }
                let context = self.scorer.context(before[s], last[s]);
                let trigrams = self.scorer.trigrams(context);
                for (length, &id) in ids.iter().enumerate().take(longest + 1).skip(1) {
                    if id == NO_WORD && length > 1 {
                        continue;
                    }
                    let to = (begin + length) * STATES + length;
                    let next = score[s] + self.scorer.score_after(context, trigrams, id);
                    if next > score[to] {
                        score[to] = next;
                        last[to] = id;
                        before[to] = last[s];
                    }
                }
            }
        }
        score[n * STATES..size].iter().fold(f32::NEG_INFINITY, |best, &s| java_max(best, s))
    }

    /// `logProb(text, before)`.
    pub fn log_prob_after(&self, text: &[u16], before: &[u16]) -> f32 {
        let (prev2, prev) = previous(&self.last_two(before));
        self.log_prob(text, prev2, prev)
    }

    /// `boundaries(text)`: [text]'s word boundaries as [last_two](Self::last_two) splits its end, offsets
    /// ascending, 0 and its length included; an uncovered char is its own word (one of two units too). Not `splitLong`'s.
    pub fn boundaries(&self, text: &[u16]) -> Vec<usize> {
        let mut ends = vec![0];
        if text.is_empty() {
            return ends;
        }
        let (_, start) = self.split(text, MAX_WORD);
        let mut starts = Vec::new();
        let mut at = text.len();
        while at > 0 {
            starts.push(at);
            at = start[at];
        }
        ends.extend(starts.iter().rev());
        ends
    }

    /// `boundaries(text, splitLong = true)`: as [boundaries](Self::boundaries), a word of 3+ chars split again into
    /// shorter ones.
    pub fn boundaries_split_long(&self, text: &[u16]) -> Vec<usize> {
        let mut ends = vec![0];
        self.within(text, 0, text.len(), MAX_WORD, &mut ends);
        ends
    }

    // `within`: the ends of the words in [begin, end), at most [longest] chars, 3+ char ones split again
    fn within(&self, text: &[u16], begin: usize, end: usize, longest: usize, ends: &mut Vec<usize>) {
        if end == begin {
            return;
        }
        let (_, start) = self.split(&text[begin..end], longest);
        let mut starts = Vec::new();
        let mut at = end - begin;
        while at > 0 {
            starts.push(at);
            at = start[at];
        }
        let mut from = begin;
        for &word_end in starts.iter().rev() {
            let to = begin + word_end;
            if to - from >= MIN_SPLIT {
                self.within(text, from, to, to - from - 1, ends);
            } else {
                ends.push(to);
            }
            from = to;
        }
    }

    // the likeliest split: the word ending at each offset and its start
    fn split(&self, text: &[u16], longest: usize) -> (Vec<i32>, Vec<usize>) {
        let n = text.len();
        let mut best = vec![f32::NEG_INFINITY; n + 1];
        let mut word = vec![NO_WORD; n + 1];
        let mut start = vec![0usize; n + 1];
        best[0] = 0.0;
        let unknown = self.model.score1(NO_WORD);
        let pair = |at: usize| {
            at + 1 < n
                && char::decode_utf16([text[at], text[at + 1]])
                    .next()
                    .is_some_and(|c| c.is_ok_and(|c| c.len_utf16() == 2))
        };
        for end in 1..=n {
            for length in 1..=longest.min(end) {
                let begin = end - length;
                let id = self.index.find(&text[begin..end]);
                let score = if id != NO_WORD {
                    self.model.score1(id)
                } else if length == 1 || length == 2 && pair(begin) {
                    unknown
                } else {
                    continue;
                };
                if best[begin] + score > best[end] {
                    best[end] = best[begin] + score;
                    word[end] = id;
                    start[end] = begin;
                }
            }
        }
        (word, start)
    }
}

const COMMA: u16 = 0xFF0C;

/// [text] as candidates are ranked after it: many put a space where a comma goes, so spaces after a Chinese character,
/// before another or at the end, are one `，`. Not a line's end, which parts more than a comma does, nor a space beside
/// anything else (English, digits, a mark). For ranking alone: what is learned reads the text as typed.
pub fn spaces_as_commas(text: &[u16]) -> Cow<'_, [u16]> {
    let space = |c: u16| matches!(c, 0x20 | 0xA0 | 0x3000);
    if !text.iter().any(|&c| space(c)) {
        return Cow::Borrowed(text);
    }
    let han = |c: Option<Result<char, _>>| matches!(c, Some(Ok(c)) if is_han(c as u32));
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        let run = text[at..].iter().take_while(|&&c| space(c)).count();
        if run == 0 {
            out.push(text[at]);
            at += 1;
            continue;
        }
        let (before, after) = (&text[at.saturating_sub(2)..at], &text[at + run..]);
        let before = char::decode_utf16(before.iter().copied()).last();
        let after = char::decode_utf16(after.iter().copied().take(2)).next();
        if han(before) && (after.is_none() || han(after)) {
            out.push(COMMA);
        } else {
            out.extend_from_slice(&text[at..at + run]);
        }
        at += run;
    }
    Cow::Owned(out)
}

/// `TextWords.previous`: the last two of [words] as the decoder takes them, second-last first: [`NO_WORD`] for
/// each missing, and before a non-word last.
pub fn previous(words: &[i32]) -> (i32, i32) {
    let n = words.len();
    let prev = if n >= 1 { words[n - 1] } else { NO_WORD };
    let prev2 = if n >= 2 && prev != NO_WORD { words[n - 2] } else { NO_WORD };
    (prev2, prev)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{lossy, u16s};

    #[test]
    fn a_character_of_two_units_no_word_has_is_never_split() {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data");
        let buf = std::fs::read(file).unwrap();
        let data = crate::data::PinyinData::open(&buf, true).unwrap();
        let index = crate::data::WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
        let words = TextWords::new(&data.model, &index, crate::lattice::ModelScores(&data.model));
        for text in ["𠮷", "你𠮷", "𠮷你𠮷𠮷"] {
            let text = u16s(text);
            for ends in [words.boundaries(&text), words.boundaries_split_long(&text)] {
                assert!(ends.iter().all(|&e| e == text.len() || !(0xDC00..0xE000).contains(&text[e])), "{ends:?}");
            }
        }
    }

    // @Uat("PY-432")
    #[test]
    fn spaces_between_chinese_characters_are_one_comma() {
        for (text, read) in [
            ("在吗 我到了", "在吗，我到了"),
            ("在吗 ", "在吗，"),
            ("在吗   我到了\u{3000}", "在吗，我到了，"),
            ("在吗\u{a0}我", "在吗，我"),
            ("𠮷 𠮷 ", "𠮷，𠮷，"),
            // beside anything else they stay
            ("用 iPhone 拍", "用 iPhone 拍"),
            ("买 3 个", "买 3 个"),
            ("好， 我", "好， 我"),
            (" 我", " 我"),
            ("ok ", "ok "),
            // a line's end is no comma
            ("在吗\n我", "在吗\n我"),
            ("在吗 \n", "在吗 \n"),
            ("在吗", "在吗"),
            ("", ""),
        ] {
            assert_eq!(lossy(&spaces_as_commas(&u16s(text))), read, "{text:?}");
        }
    }
}
