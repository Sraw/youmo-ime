// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::common_words::{Index, Spell};
use super::phrase_keys::{Taken, Ways};
use super::{CommonWords, Found, PhraseKeys};
use crate::pinyin::NineKeyLetters;
use std::collections::{HashMap, HashSet};

/// What syllables are spelt in for an index: full pinyin, or a 双拼 scheme by name (`indexFor`'s `spelling`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Spelling {
    FullPinyin,
    Scheme(String),
}

/// Saves the common words whole; an error is a refused save, which takes no effect.
pub type SaveWords = Box<dyn FnMut(&CommonWords) -> std::io::Result<()>>;

/// The common words the pinyin sessions share (`CommonWordBook.kt`); keyboard deletions hand the whole list to
/// [save], and a refused save takes no effect. Indexed per syllable spelling ([index_for](Self::index_for)), a
/// few kept.
pub struct CommonWordBook {
    words: CommonWords,
    save: SaveWords,
    indexes: HashMap<(Spelling, bool), Index>,
}

// a keyboard or two in use; others rebuilt when switched to
const MAX_INDEXES: usize = 4;

impl CommonWordBook {
    pub fn new(words: CommonWords, save: SaveWords) -> Self {
        CommonWordBook { words, save, indexes: HashMap::new() }
    }

    pub fn none() -> Self {
        Self::new(CommonWords::default(), Box::new(|_| Ok(())))
    }

    pub fn words(&self) -> &CommonWords {
        &self.words
    }

    /// `indexFor`: the index for [spelling] and [lettered]; only full pinyin's 26 keys key a two-syllable word by
    /// initials (elsewhere they spell a syllable) and type lüe as `lue`.
    pub fn index_for(&mut self, spelling: &Spelling, spell: Spell, lettered: bool) -> &Index {
        let key = (spelling.clone(), lettered);
        if !self.indexes.contains_key(&key) {
            if self.indexes.len() >= MAX_INDEXES {
                self.indexes.clear();
            }
            let full = *spelling == Spelling::FullPinyin && !lettered;
            let index = self.words.index(spell, full, &|s| if full { CommonWords::full_pinyin_also(s) } else { None });
            self.indexes.insert(key.clone(), index);
        }
        &self.indexes[&key]
    }

    /// `typed`: replacements [typed] is a key of: as typed on letter keys, `'` only at the word's syllable ends; with
    /// [letters], each grouped key any of its letters ([`PhraseKeys`]).
    pub fn typed(
        &mut self,
        typed: &[u16],
        spelling: &Spelling,
        spell: Spell,
        letters: Option<&NineKeyLetters>,
        ways: Ways,
        taken: Taken,
    ) -> Vec<Found> {
        if self.words.is_empty() {
            return Vec::new();
        }
        let index = self.index_for(spelling, spell, letters.is_some());
        let Some(letters) = letters else { return index.found_typed(&String::from_utf16_lossy(typed)) };
        let keys = PhraseKeys::of(typed, letters, ways, taken).map(|k| index.keys_read(&k)).unwrap_or_default();
        if keys.is_empty() { Vec::new() } else { index.found(&keys) }
    }

    /// `remove`: from every word that offered it ([`Found::words`]).
    pub fn remove(&mut self, texts: &[String], replacement: &str) {
        let to = self.words.without(texts, replacement);
        if (self.save)(&to).is_err() {
            return;
        }
        self.words = to;
        self.indexes.clear();
    }

    /// `first`: [list] with [found]'s replacements first, the same texts further down removed.
    pub fn first<C>(found: &[Found], list: Vec<C>, text: impl Fn(&C) -> &str, as_text: impl Fn(&str) -> C) -> Vec<C> {
        if found.is_empty() {
            return list;
        }
        let texts: HashSet<&str> = found.iter().map(|f| f.text.as_str()).collect();
        let mut out: Vec<C> = found.iter().map(|f| as_text(&f.text)).collect();
        out.extend(list.into_iter().filter(|c| !texts.contains(text(c))));
        out
    }
}
