// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::java_max;
use crate::data::{NO_WORD, NgramModel, WordIndex};

/// The model's words at the end of text the engine did not commit, and text scored as the model splits it:
/// `TextWords` of `engine/lattice/TextWords.kt` with its default scorer (the model's scores as they are, not
/// held to 0). Here for 笔画, its first user; its home is `lattice` once the sessions move.
pub struct TextWords<'m, 'a> {
    pub model: &'m NgramModel<'a>,
    pub index: &'m WordIndex<'m, 'a>,
}

/// `TextWords.Scratch`: [`TextWords::log_prob`]'s working arrays, kept by a caller scoring many texts.
#[derive(Default)]
pub struct TextWordsScratch {
    score: Vec<f32>,
    last: Vec<i32>,
    before: Vec<i32>,
    ids: [i32; MAX_WORD + 1],
}

/// The longest word looked for: the model's are shorter, but for a few names.
pub const MAX_WORD: usize = 8;
const WINDOW: usize = 3 * MAX_WORD;
// log_prob's states at an offset: a word ending there per length, or the word before
const STATES: usize = MAX_WORD + 1;

impl<'m, 'a> TextWords<'m, 'a> {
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

    /// `previous`: the last two of [words] as the decoder takes them, second-last first: [`NO_WORD`] for each
    /// missing, and before a non-word last.
    pub fn previous(words: &[i32]) -> (i32, i32) {
        let n = words.len();
        let prev = if n >= 1 { words[n - 1] } else { NO_WORD };
        let prev2 = if n >= 2 && prev != NO_WORD { words[n - 2] } else { NO_WORD };
        (prev2, prev)
    }

    // the default WordScorer's score: the model's, through its context and trigrams as `score(prev2, prev, word)`
    #[inline]
    fn score(&self, prev2: i32, prev: i32, word: i32) -> f32 {
        let context = self.model.context(prev2, prev);
        self.model.score_after(context, self.model.trigrams(context), word)
    }

    /// `logProb(text, prev2, prev, scratch)`: log10 P of [text] split to be likeliest, each word after the two
    /// before it; an uncovered char is `<unk>`.
    pub fn log_prob(&self, text: &[u16], prev2: i32, prev: i32, scratch: &mut TextWordsScratch) -> f32 {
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
        let TextWordsScratch { score, last, before, ids } = scratch;
        score[..size].fill(f32::NEG_INFINITY);
        score[0] = 0.0;
        last[0] = prev;
        before[0] = prev2;
        for begin in 0..n {
            let longest = MAX_WORD.min(n - begin);
            for length in 1..=longest {
                ids[length] = self.index.find(&text[begin..begin + length]);
            }
            for s in begin * STATES..(begin + 1) * STATES {
                if score[s] == f32::NEG_INFINITY {
                    continue;
                }
                // the default scorer packs the words and looks nothing up ahead: each score looks its context up
                let (p2, p) = (before[s], last[s]);
                for (length, &id) in ids.iter().enumerate().take(longest + 1).skip(1) {
                    if id == NO_WORD && length > 1 {
                        continue;
                    }
                    let to = (begin + length) * STATES + length;
                    let next = score[s] + self.score(p2, p, id);
                    if next > score[to] {
                        score[to] = next;
                        last[to] = id;
                        before[to] = last[s];
                    }
                }
            }
        }
        let mut best = f32::NEG_INFINITY;
        for &s in &score[n * STATES..(n + 1) * STATES] {
            best = java_max(best, s);
        }
        best
    }

    // the likeliest split of [text]: the word ending at each offset and its start
    fn split(&self, text: &[u16], longest: usize) -> (Vec<i32>, Vec<usize>) {
        let n = text.len();
        let mut best = vec![f32::NEG_INFINITY; n + 1];
        let mut word = vec![NO_WORD; n + 1];
        let mut start = vec![0; n + 1];
        best[0] = 0.0;
        let unknown = self.model.score1(NO_WORD);
        for end in 1..=n {
            for length in 1..=longest.min(end) {
                let begin = end - length;
                let id = self.index.find(&text[begin..end]);
                let score = if id != NO_WORD {
                    self.model.score1(id)
                } else if length == 1 {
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
