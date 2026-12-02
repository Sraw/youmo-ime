// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Latin words typed among pinyin (`LatinWords.kt`): the dictionary's (iPhone as I'P'H'O'N'E) and the user's.

use super::SyllableMatches;
use crate::data::PinyinDictionary;
use std::collections::{BTreeSet, HashMap};
use std::sync::OnceLock;

/// The letters' syllables start here: `Syllables.id("A")`.
pub const FIRST_LETTER: i32 = 422;
const LETTERS: i32 = 26;

/// [Syllables]' upper-case letter syllable for lower-case [c].
pub fn letter_syllable(c: u16) -> i32 {
    FIRST_LETTER + (c as i32 - b'a' as i32)
}

pub fn is_letter(syllable: i32) -> bool {
    (FIRST_LETTER..FIRST_LETTER + LETTERS).contains(&syllable)
}

/// Each letter a–z as its syllable alone: a [Letter](super::Kind::Letter) edge's matches.
pub fn letter_matches(c: u16) -> &'static SyllableMatches {
    static M: OnceLock<Vec<SyllableMatches>> = OnceLock::new();
    &M.get_or_init(|| {
        (0..LETTERS).map(|i| SyllableMatches { syllables: vec![FIRST_LETTER + i], flags: vec![0] }).collect()
    })[(c - b'a' as u16) as usize]
}

fn is_lower(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c)
}

/// Where Latin words are found in typed input.
pub trait LatinSource {
    /// The length of each 2+-letter word [input] spells from [at].
    fn for_each_at(&self, input: &[u16], at: usize, visit: &mut dyn FnMut(usize));
}

/// A dictionary's Latin words, one-letter words left out (`LatinWords`).
pub struct LatinWords<'d, 'a> {
    dictionary: &'d PinyinDictionary<'a>,
    pub size: usize,
}

impl<'d, 'a> LatinWords<'d, 'a> {
    pub fn of(dictionary: &'d PinyinDictionary<'a>) -> Self {
        fn visit(d: &PinyinDictionary, node: i32, depth: usize, size: &mut usize) {
            if depth >= 2 && d.word_count(node) > 0 {
                *size += 1;
            }
            let first = d.first_child(node);
            for child in first..first + d.child_count(node) {
                if is_letter(d.syllable(child)) {
                    visit(d, child, depth + 1, size);
                }
            }
        }
        let mut size = 0;
        visit(dictionary, 0, 0, &mut size);
        LatinWords { dictionary, size }
    }
}

impl LatinSource for LatinWords<'_, '_> {
    fn for_each_at(&self, input: &[u16], at: usize, visit: &mut dyn FnMut(usize)) {
        // down the trie a letter at a time: a key press makes no string
        let mut node = 0;
        let mut end = at;
        while end < input.len() && is_lower(input[end]) {
            node = self.dictionary.child(node, letter_syllable(input[end]));
            end += 1;
            if node < 0 {
                return;
            }
            if end - at >= 2 && self.dictionary.word_count(node) > 0 {
                visit(end - at);
            }
        }
    }
}

/// The user's Latin words (English's learned, lower case), small and set anew as English learns (`UserLatinWords`).
#[derive(Default)]
pub struct UserLatinWords {
    next: Vec<HashMap<u16, usize>>,
    word: Vec<bool>,
    pub words: BTreeSet<String>,
}

impl UserLatinWords {
    pub fn set<I: IntoIterator<Item = String>>(&mut self, spellings: I) {
        self.words = spellings.into_iter().collect();
        self.next = vec![HashMap::new()];
        self.word = vec![false];
        for w in &self.words {
            let mut n = 0;
            for c in w.encode_utf16() {
                n = match self.next[n].get(&c) {
                    Some(&x) => x,
                    None => {
                        self.next.push(HashMap::new());
                        self.word.push(false);
                        let x = self.next.len() - 1;
                        self.next[n].insert(c, x);
                        x
                    }
                };
            }
            self.word[n] = true;
        }
    }
}

impl LatinSource for UserLatinWords {
    fn for_each_at(&self, input: &[u16], at: usize, visit: &mut dyn FnMut(usize)) {
        if self.next.is_empty() {
            return;
        }
        let mut node = 0;
        let mut end = at;
        while end < input.len() && is_lower(input[end]) {
            let Some(&n) = self.next[node].get(&input[end]) else { return };
            node = n;
            end += 1;
            if end - at >= 2 && self.word[node] {
                visit(end - at);
            }
        }
    }
}

/// True at each letter of a word one of [sources] finds typed in [input]; None for none (`LatinWords.marked`).
pub fn marked(input: &[u16], sources: &[&dyn LatinSource]) -> Option<Vec<bool>> {
    let mut marks: Option<Vec<bool>> = None;
    for at in 0..input.len() {
        for s in sources {
            s.for_each_at(input, at, &mut |length| {
                let m = marks.get_or_insert_with(|| vec![false; input.len()]);
                m[at..at + length].fill(true);
            });
        }
    }
    marks
}
