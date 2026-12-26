// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's custom phrases among English candidates (`EnglishPhrases`).

use super::chars::lowercase;
use crate::phrase::{CustomPhrases, Now, Phrase, PhraseBook, TextVariables};
use crate::pinyin::NineKeyLetters;
use crate::text::{Text, u16s};
use std::collections::HashMap;
use std::rc::Rc;

/// The user's custom phrases among English candidates (`EnglishPhrases`): under a typed word that is their key,
/// never first. Only the list [place](Self::place) made last knows its phrases, as the Kotlin one knows it by
/// identity: here the same `Rc`.
pub struct EnglishPhrases {
    book: PhraseBook,
    clock: Box<dyn Fn() -> Now>,
    shown: Option<Rc<Vec<Text>>>,
    placed: HashMap<usize, Phrase>,
    guessed: bool,
}

impl EnglishPhrases {
    pub fn new(book: PhraseBook, clock: Box<dyn Fn() -> Now>) -> Self {
        EnglishPhrases { book, clock, shown: None, placed: HashMap::new(), guessed: false }
    }

    /// No phrases.
    pub fn none() -> Self {
        let book = PhraseBook::new(CustomPhrases::empty(), CustomPhrases::empty(), Box::new(|_| Ok(())));
        Self::new(book, Box::new(|| Now::new(2026, 1, 1, 0, 0, 0)))
    }

    pub fn book(&self) -> &PhraseBook {
        &self.book
    }

    /// `place`: [candidates] with phrases put in; where the nine keys find no word, the [guess] goes first so space
    /// commits what is shown first.
    pub fn place(
        &mut self,
        typed: &[u16],
        nine_keys: Option<&NineKeyLetters>,
        candidates: Rc<Vec<Text>>,
        guess: impl FnOnce() -> Text,
    ) -> Rc<Vec<Text>> {
        self.shown = None;
        self.placed = HashMap::new();
        self.guessed = false;
        if typed.is_empty() {
            return candidates;
        }
        let read = if nine_keys.is_none() { lowercase(typed) } else { typed.to_vec() };
        let (custom, keys) = self.book.typed(&read, false, nine_keys, &|_| None, &|s: &str| vec![s.to_string()]);
        if keys.is_empty() {
            return candidates;
        }
        let now = (self.clock)();
        let found: HashMap<String, Phrase> =
            custom.offered(&keys, &now).into_iter().map(|o| (o.text, o.phrase)).collect();
        if found.is_empty() {
            return candidates;
        }
        self.guessed = nine_keys.is_some() && candidates.is_empty();
        let words: Vec<Text> = if self.guessed { vec![guess()] } else { (*candidates).clone() };
        // a word with a phrase's text before it is the learned word; after it, the phrase
        let words: Vec<(String, bool)> = words.iter().map(|w| (String::from_utf16_lossy(w), false)).collect();
        let out = custom.place(&keys, || now, words, |w| w.0.as_str(), |_| true, 1, |p| (p.to_string(), true));
        for (i, (text, phrase)) in out.iter().enumerate() {
            if *phrase && let Some(p) = found.get(text) {
                self.placed.insert(i, p.clone());
            }
        }
        let shown = Rc::new(out.into_iter().map(|(t, _)| u16s(&t)).collect::<Vec<_>>());
        self.shown = Some(shown.clone());
        shown
    }

    fn is_shown(&self, candidates: &Rc<Vec<Text>>) -> bool {
        self.shown.as_ref().is_some_and(|s| Rc::ptr_eq(s, candidates))
    }

    /// `at`: the phrase at [index] of [candidates] if [place](Self::place) made them.
    pub fn at(&self, candidates: &Rc<Vec<Text>>, index: i32) -> Option<&Phrase> {
        if !self.is_shown(candidates) || index < 0 {
            return None;
        }
        self.placed.get(&(index as usize))
    }

    /// What the phrase at [index] types now; None where that is what it was listed as, or it has nothing to say.
    pub fn typed(&self, candidates: &Rc<Vec<Text>>, index: i32) -> Option<Text> {
        let (template, now) = (self.at(candidates, index)?.template()?, (self.clock)());
        (!TextVariables::lacks_value(template, &now)).then(|| u16s(&TextVariables::expand(template, &now)))
    }

    /// `noWord`.
    pub fn no_word(&self, candidates: &Rc<Vec<Text>>) -> bool {
        candidates.is_empty() || self.is_shown(candidates) && self.guessed
    }

    /// `delete`: removes the phrase at [index] from the book.
    pub fn delete(&mut self, candidates: &Rc<Vec<Text>>, index: i32) -> bool {
        let Some(p) = self.at(candidates, index).cloned() else { return false };
        self.book.remove(&p.key, &p.value);
        true
    }
}
