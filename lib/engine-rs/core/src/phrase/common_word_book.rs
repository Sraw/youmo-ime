// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::common_words::{Index, Spell};
use super::phrase_keys::{Taken, Ways};
use super::{CommonWords, Found, PhraseKeys};
use crate::pinyin::NineKeyLetters;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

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
/// few kept. A clone is the same book, as Kotlin's one object every session holds.
#[derive(Clone)]
pub struct CommonWordBook(Rc<RefCell<Book>>);

struct Book {
    words: Rc<CommonWords>,
    save: SaveWords,
    indexes: HashMap<(Spelling, bool), Rc<Index>>,
}

// a keyboard or two in use; others rebuilt when switched to
const MAX_INDEXES: usize = 4;

impl CommonWordBook {
    pub fn new(words: CommonWords, save: SaveWords) -> Self {
        CommonWordBook(Rc::new(RefCell::new(Book { words: Rc::new(words), save, indexes: HashMap::new() })))
    }

    pub fn none() -> Self {
        Self::new(CommonWords::default(), Box::new(|_| Ok(())))
    }

    pub fn words(&self) -> Rc<CommonWords> {
        self.0.borrow().words.clone()
    }

    /// `indexFor`: the index for [spelling] and [lettered]; only full pinyin's 26 keys key a two-syllable word by
    /// initials (elsewhere they spell a syllable) and type lüe as `lue`.
    pub fn index_for(&self, spelling: &Spelling, spell: Spell, lettered: bool) -> Rc<Index> {
        let key = (spelling.clone(), lettered);
        let mut b = self.0.borrow_mut();
        if let Some(index) = b.indexes.get(&key) {
            return index.clone();
        }
        if b.indexes.len() >= MAX_INDEXES {
            b.indexes.clear();
        }
        let full = *spelling == Spelling::FullPinyin && !lettered;
        let index =
            Rc::new(b.words.index(spell, full, &|s| if full { CommonWords::full_pinyin_also(s) } else { None }));
        b.indexes.insert(key, index.clone());
        index
    }

    /// `typed`: replacements [typed] is a key of: as typed on letter keys, `'` only at the word's syllable ends; with
    /// [letters], each grouped key any of its letters ([`PhraseKeys`]).
    pub fn typed(
        &self,
        typed: &[u16],
        spelling: &Spelling,
        spell: Spell,
        letters: Option<&NineKeyLetters>,
        ways: Ways,
        taken: Taken,
        initials: bool,
    ) -> Vec<Found> {
        if self.0.borrow().words.is_empty() {
            return Vec::new();
        }
        let index = self.index_for(spelling, spell, letters.is_some());
        let Some(letters) = letters else { return index.found_typed(&String::from_utf16_lossy(typed), initials) };
        let keys = PhraseKeys::of(typed, Some(letters), ways, taken).map(|k| index.keys_read(&k)).unwrap_or_default();
        if keys.is_empty() { Vec::new() } else { index.found(&keys, initials) }
    }

    /// `remove`: from every word that offered it ([`Found::words`]).
    pub fn remove(&self, texts: &[String], replacement: &str) {
        let mut b = self.0.borrow_mut();
        let to = b.words.without(texts, replacement);
        if (b.save)(&to).is_err() {
            return;
        }
        b.words = Rc::new(to);
        b.indexes.clear();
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
