// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Candidate, CoarseWords, UserWords};
use crate::data::{NO_WORD, NgramModel, PinyinDictionary, Vocabulary};
use crate::text::{Text, code_point_count, code_points, is_letter, marks::is_letter_number};
use crate::user::UserModel;
use crate::util::LinkedMap;
use std::collections::HashMap;

/// `Predictor.DEFAULT_LIMIT`.
pub const DEFAULT_LIMIT: usize = 20;
/// Put in after a word this often, by any input method, a word is offered after it.
pub const PAIRS: f32 = 3.0;
/// `USER_WEIGHT`.
pub const USER_WEIGHT: f32 = 0.25;
// what follows a word counts as this many more than were put in after it
const PRIOR: f32 = 2.0;
const NO_CONTEXT: i64 = i64::MIN;
// readings of a word tried at most: 7 characters of 3 readings each
const MAX_READINGS: usize = 2187;
const TAIL: usize = 2;
const MIDDLE_DOT: u32 = 0xb7;

/// Per character, its readings from the dictionary's one-character words (`charReadingsOf`). Flat, not a map of lists:
/// tens of thousands of characters of mostly one reading each, held for the engine's life (an iOS keyboard on an
/// iPhone 11 has 77 MB).
pub struct CharReadings {
    // sorted; the [i]th's readings are readings[starts[i]..starts[i + 1]]
    chars: Vec<u32>,
    starts: Vec<u32>,
    readings: Vec<i32>,
}

impl CharReadings {
    // each character's readings in the order given
    fn of(mut pairs: Vec<(u32, i32)>) -> Self {
        pairs.sort_by_key(|p| p.0);
        let count = pairs.chunk_by(|a, b| a.0 == b.0).count();
        let (mut chars, mut starts) = (Vec::with_capacity(count), Vec::with_capacity(count + 1));
        let mut at = 0;
        starts.push(0);
        for one in pairs.chunk_by(|a, b| a.0 == b.0) {
            at += one.len() as u32;
            chars.push(one[0].0);
            starts.push(at);
        }
        CharReadings { chars, starts, readings: pairs.iter().map(|p| p.1).collect() }
    }

    /// [c]'s readings, none for a character without one.
    pub fn get(&self, c: &u32) -> Option<&[i32]> {
        let i = self.chars.binary_search(c).ok()?;
        Some(&self.readings[self.starts[i] as usize..self.starts[i + 1] as usize])
    }

    /// A list for each character, to change or hand out.
    pub fn to_map(&self) -> HashMap<u32, Vec<i32>> {
        self.chars.iter().filter_map(|c| Some((*c, self.get(c)?.to_vec()))).collect()
    }
}

/// `Predictor`: words to offer after a commit, before anything is typed (联想): the model's followers of the last
/// one or two words, most probable first, with what the user put in after the last word. Made per use over the
/// session's parts; [after] is what [predict](Self::predict) last predicted after.
pub struct Predictor<'a, 'd> {
    pub model: &'a NgramModel<'d>,
    pub vocabulary: &'a Vocabulary<'d>,
    pub dictionary: Option<&'a PinyinDictionary<'d>>,
    pub user: Option<&'a UserModel<'d>>,
    pub user_weight: f32,
    pub coarse: Option<&'a CoarseWords>,
    pub char_readings: &'a CharReadings,
    pub after: Text,
}

impl<'a, 'd> Predictor<'a, 'd> {
    /// `predict`: words with an end of 0, as they read no input; [tail] the model word to continue from where it
    /// has nothing after the context; [learned_after] the word user follow-ups are counted after.
    pub fn predict(
        &mut self,
        prev2: i32,
        prev: i32,
        limit: usize,
        learned_after: i32,
        tail: &mut dyn FnMut() -> i32,
    ) -> Vec<Candidate> {
        if prev == NO_WORD || limit == 0 {
            return Vec::new();
        }
        // 不再联想 and user follow-ups are filed under the word as put in, not the decoder's last piece
        let key = if learned_after == NO_WORD { prev } else { learned_after };
        self.after = self.text_of(key);
        let mut typed = self.learned(key);
        let mut best = Best::new(limit);
        let model_word = |w: i32| self.user.map_or(w, |u| UserWords::model_word(u, w));
        let model_prev = model_word(prev);
        let mut context = if model_prev < self.model.vocabulary_size {
            self.model.context(model_word(prev2), model_prev)
        } else {
            NO_CONTEXT
        };
        if context != NO_CONTEXT && !self.offer_followers(context, &mut typed, &mut best) {
            context = NO_CONTEXT;
        }
        if context == NO_CONTEXT {
            let end = tail();
            if end != NO_WORD {
                context = self.model.context(NO_WORD, end);
                self.offer_followers(context, &mut typed, &mut best);
            }
        }
        // user follow-ups not among the model's: a user word with a model word's text gains its probability
        for (&word, &p) in typed.iter() {
            if p <= 0.0 || !self.offered(word, &self.after) {
                continue;
            }
            let mw = model_word(word);
            let base = if context != NO_CONTEXT && mw < self.model.vocabulary_size {
                pow10(self.model.score_after_context(context, mw))
            } else {
                0.0
            };
            let score = log10(base + p).min(0.0);
            best.offer(word, score, &|w| self.text_of(w));
        }
        best.candidates()
    }

    // what the user put in right after prev often enough, at user_weight times its share of prev's followers
    fn learned(&self, prev: i32) -> LinkedMap<i32, f32> {
        let mut typed = LinkedMap::new();
        let Some(user) = self.user else { return typed };
        let mut total = 0.0f32;
        user.for_each_predicted(prev, &mut |_, count| total += count);
        // an imported-only word is not predicted till the user's, however often put in after prev
        if total > 0.0 {
            user.for_each_predicted(prev, &mut |word, count| {
                if count >= PAIRS && !UserWords::start_only(user, word) {
                    typed.insert(word, self.user_weight * count / (total + PRIOR));
                }
            });
        }
        typed
    }

    // the model's followers of context, each with the user's typing of it there; whether any is offerable
    fn offer_followers(&self, context: i64, typed: &mut LinkedMap<i32, f32>, best: &mut Best) -> bool {
        let mut any = false;
        self.model.for_each_after(context, |word, model_score| {
            let p = if typed.is_empty() { None } else { typed.remove(&word) };
            let score = match p {
                Some(p) if p > 0.0 => log10(pow10(model_score) + p).min(0.0),
                _ => model_score,
            };
            // ties go to the word seen first, the lower id
            let takes = best.takes(score);
            if any && !takes {
                return;
            }
            let offerable = self.offered(word, &self.after) && (p.is_some() || !self.makes_coarse(word));
            any = any || offerable;
            if takes && offerable {
                best.offer(word, score, &|w| self.text_of(w));
            }
        });
        any
    }

    /// `tail`: the model's word for the end of [text] read as [syllables]: its last two characters, else its last.
    pub fn tail(&self, text: &[u16], syllables: &[i32]) -> i32 {
        let Some(dictionary) = self.dictionary else { return NO_WORD };
        let chars = code_point_count(text);
        if chars != syllables.len() {
            return NO_WORD;
        }
        let starts: Vec<usize> = char_starts(text);
        for n in (1..=TAIL.min(chars.saturating_sub(1))).rev() {
            let node = find(dictionary, &syllables[chars - n..]);
            if node < 0 {
                continue;
            }
            let end = &text[starts[chars - n]..];
            for i in 0..dictionary.word_count(node) {
                let word = dictionary.word(node, i);
                if word < self.model.vocabulary_size && self.vocabulary.utf16(word as usize) == end {
                    return word;
                }
            }
        }
        NO_WORD
    }

    /// `reading`: the syllables to learn, forget or block [word] as a prediction under: as the user typed it if
    /// they still have it, else the dictionary's highest-weight reading.
    pub fn reading(&self, word: i32) -> Option<Vec<i32>> {
        if let Some(r) = self.user.and_then(|u| u.reading(word)) {
            return Some(r);
        }
        if word as usize >= self.vocabulary.size() {
            return None;
        }
        let dictionary = self.dictionary?;
        let text = self.vocabulary.utf16(word as usize);
        let mut options: Vec<&[i32]> = Vec::new();
        for c in code_points(&text) {
            options.push(self.char_readings.get(&c)?);
        }
        let mut r =
            Readings { dictionary, word, options, path: Vec::new(), best: None, weight: f32::NEG_INFINITY, tried: 0 };
        r.visit(0, PinyinDictionary::ROOT);
        r.best
    }

    /// `textOf`: the model's or the user's.
    pub fn text_of(&self, word: i32) -> Text {
        if (word as usize) < self.vocabulary.size() && word >= 0 {
            self.vocabulary.utf16(word as usize)
        } else {
            self.user.map(|u| UserWords::text(u, word)).unwrap_or_default()
        }
    }

    /// `candidate`: [word] as a prediction after [prev] though not among the best: one the user picked there.
    pub fn candidate(&self, prev: i32, word: i32) -> Option<Candidate> {
        if prev == NO_WORD || !self.offered(word, &self.text_of(prev)) {
            return None;
        }
        Some(Candidate {
            text: String::from_utf16_lossy(&self.text_of(word)),
            end: 0,
            score: f32::NEG_INFINITY,
            words: vec![word],
            ends: vec![0],
        })
    }

    // whether [word] put in after the context spells a listed word out: 你妈 after 艹, though neither is listed
    fn makes_coarse(&self, word: i32) -> bool {
        self.coarse.is_some_and(|c| c.has_text(&[&self.after[..], &self.text_of(word)].concat()))
    }

    fn offered(&self, word: i32, prev_text: &[u16]) -> bool {
        let user = self.user.map(|u| u as &dyn UserWords);
        if user.is_some_and(|u| u.blocked_anyhow(word))
            || self.coarse.is_some_and(|c| c.unasked(word, user, self.vocabulary.size()))
        {
            return false;
        }
        let text = self.text_of(word);
        // offered by itself, one coarse only alone is alone
        if self.coarse.is_some_and(|c| c.is_alone(&text))
            && !self.user.is_some_and(|u| u.count(word) > 0.0 || u.typed_text(&text))
        {
            return false;
        }
        if self.user.is_some_and(|u| u.not_predicted(prev_text, &text)) {
            return false;
        }
        let mut i = 0;
        while i < text.len() {
            let (c, n) = code_point_at(&text, i);
            let letter = is_letter(c) || is_letter_number(c);
            // a middle dot between two parts of a name
            let joins = c == MIDDLE_DOT && i > 0 && i < text.len() - 1;
            if !letter && !joins {
                return false;
            }
            i += n;
        }
        !text.is_empty()
    }
}

/// `charReadingsOf`.
pub fn char_readings_of(dictionary: &PinyinDictionary, vocabulary: &Vocabulary) -> CharReadings {
    let mut readings = Vec::new();
    let root = PinyinDictionary::ROOT;
    let first = dictionary.first_child(root);
    for node in first..first + dictionary.child_count(root) {
        for k in 0..dictionary.word_count(node) {
            let text = vocabulary.utf16(dictionary.word(node, k) as usize);
            if text.is_empty() {
                continue;
            }
            let (c, n) = code_point_at(&text, 0);
            if n != text.len() {
                continue;
            }
            readings.push((c, dictionary.syllable(node)));
        }
    }
    CharReadings::of(readings)
}

fn pow10(x: f32) -> f32 {
    10f64.powf(x as f64) as f32
}

fn log10(x: f32) -> f32 {
    (x as f64).log10() as f32
}

fn code_point_at(text: &[u16], i: usize) -> (u32, usize) {
    let c = text[i];
    if (0xD800..0xDC00).contains(&c) && i + 1 < text.len() && (0xDC00..0xE000).contains(&text[i + 1]) {
        (0x10000 + (((c as u32) - 0xD800) << 10) + (text[i + 1] as u32 - 0xDC00), 2)
    } else {
        (c as u32, 1)
    }
}

fn char_starts(text: &[u16]) -> Vec<usize> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < text.len() {
        out.push(i);
        i += code_point_at(text, i).1;
    }
    out
}

/// `PinyinDictionary.find`: the node reached by [syllables] from the root, or -1.
pub fn find(dictionary: &PinyinDictionary, syllables: &[i32]) -> i32 {
    let mut node = PinyinDictionary::ROOT;
    for &s in syllables {
        node = dictionary.child(node, s);
        if node < 0 {
            return -1;
        }
    }
    node
}

struct Readings<'a, 'd> {
    dictionary: &'a PinyinDictionary<'d>,
    word: i32,
    options: Vec<&'a [i32]>,
    path: Vec<i32>,
    best: Option<Vec<i32>>,
    weight: f32,
    tried: usize,
}

impl Readings<'_, '_> {
    fn visit(&mut self, depth: usize, node: i32) {
        if self.tried >= MAX_READINGS {
            return;
        }
        if depth == self.options.len() {
            self.tried += 1;
            for k in 0..self.dictionary.word_count(node) {
                if self.dictionary.word(node, k) == self.word && self.dictionary.weight(node, k) > self.weight {
                    self.weight = self.dictionary.weight(node, k);
                    self.best = Some(self.path.clone());
                }
            }
            return;
        }
        for i in 0..self.options[depth].len() {
            let s = self.options[depth][i];
            let child = self.dictionary.child(node, s);
            if child < 0 {
                continue;
            }
            self.path.truncate(depth);
            self.path.push(s);
            self.visit(depth + 1, child);
        }
    }
}

// best first, a text once
struct Best {
    limit: usize,
    words: Vec<i32>,
    texts: Vec<Text>,
    scores: Vec<f32>,
}

impl Best {
    fn new(limit: usize) -> Self {
        Best { limit, words: Vec::new(), texts: Vec::new(), scores: Vec::new() }
    }

    fn takes(&self, score: f32) -> bool {
        self.words.len() < self.limit || score > self.scores[self.words.len() - 1]
    }

    // a user word may share a dictionary word's text under another reading: one text, one place, at the higher score
    fn offer(&mut self, word: i32, score: f32, text_of: &dyn Fn(i32) -> Text) {
        if !self.takes(score) {
            return;
        }
        let text = text_of(word);
        if let Some(same) = self.texts.iter().position(|t| *t == text) {
            if self.scores[same] >= score {
                return;
            }
            self.words.remove(same);
            self.texts.remove(same);
            self.scores.remove(same);
        }
        if self.words.len() == self.limit {
            self.words.pop();
            self.texts.pop();
            self.scores.pop();
        }
        let mut k = self.words.len();
        while k > 0 && self.scores[k - 1] < score {
            k -= 1;
        }
        self.words.insert(k, word);
        self.texts.insert(k, text);
        self.scores.insert(k, score);
    }

    fn candidates(&self) -> Vec<Candidate> {
        (0..self.words.len())
            .map(|i| Candidate {
                text: String::from_utf16_lossy(&self.texts[i]),
                end: 0,
                score: self.scores[i],
                words: vec![self.words[i]],
                ends: vec![0],
            })
            .collect()
    }
}

#[cfg(test)]
mod char_readings_tests {
    use super::CharReadings;

    #[test]
    fn each_character_has_its_readings_in_the_order_given() {
        let r = CharReadings::of(vec![(0x4e50, 7), (0x4e00, 1), (0x4e50, 3), (0x20000, 9), (0x4e50, 5)]);
        assert_eq!(r.get(&0x4e50), Some(&[7, 3, 5][..]));
        assert_eq!(r.get(&0x4e00), Some(&[1][..]));
        assert_eq!(r.get(&0x20000), Some(&[9][..]));
        assert_eq!(r.get(&0x4e01), None);
        assert_eq!(r.to_map().len(), 3);
        assert_eq!(CharReadings::of(vec![]).get(&0x4e00), None);
    }
}
