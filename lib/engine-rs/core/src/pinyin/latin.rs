// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Latin words typed among pinyin (`LatinWords.kt`): the dictionary's (iPhone as I'P'H'O'N'E) and the user's.

use super::SyllableMatches;
use super::nine_keys::NineKeyLetters;
use crate::data::PinyinDictionary;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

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

    /// As [for_each_at](Self::for_each_at) for [input] typed on grouped [keys]: key codes, or letters typed as
    /// themselves (upper case).
    fn for_each_at_keys(&self, input: &[u16], at: usize, keys: &NineKeyLetters, visit: &mut dyn FnMut(usize));

    /// [for_each_at_keys](Self::for_each_at_keys) from every place of [input]: each word's place and length.
    fn for_each_on_keys(&self, input: &[u16], keys: &NineKeyLetters, visit: &mut dyn FnMut(usize, usize)) {
        for at in 0..input.len() {
            self.for_each_at_keys(input, at, keys, &mut |length| visit(at, length));
        }
    }
}

fn is_fixed(c: u16) -> bool {
    (b'A' as u16..=b'Z' as u16).contains(&c)
}

// the letters [c] stands for on [keys]: itself typed as a letter, a key's, or none
fn letters_of(c: u16, keys: &NineKeyLetters) -> Option<Vec<u16>> {
    if is_fixed(c) {
        Some(vec![c + 32])
    } else if keys.is_code(c) {
        Some(keys.letters(c).to_vec())
    } else {
        None
    }
}

// the most nodes a keyboard's trie of other typings grows to: a custom keyboard with letters on several keys
// types each word many ways
const MAX_KEY_NODES: usize = 100_000;

/// Words as [keys] type them: node 0 the root, each node's children together and in key order.
struct KeyTrie {
    start: Vec<u32>,
    key: Vec<u16>,
    word: Vec<bool>,
}

impl KeyTrie {
    fn new(words: &[Vec<u16>], keys: &NineKeyLetters) -> Self {
        let mut next: Vec<BTreeMap<u16, usize>> = vec![BTreeMap::new()];
        let mut ends = vec![false];
        let mut add = |typed: &[u16], next: &mut Vec<BTreeMap<u16, usize>>| {
            let mut node = 0;
            for &k in typed {
                node = match next[node].get(&k) {
                    Some(&n) => n,
                    None => {
                        next.push(BTreeMap::new());
                        ends.push(false);
                        let n = next.len() - 1;
                        next[node].insert(k, n);
                        n
                    }
                };
            }
            ends[node] = true;
        };
        // every word by its letters' first keys, then its other typings while the trie is small enough
        for w in words {
            let typed: Vec<u16> = w.iter().map(|&c| keys.key(c)).collect();
            add(&typed, &mut next);
        }
        if (b'a'..=b'z').any(|c| keys.keys_of(c as u16).len() > 1) {
            for w in words {
                if next.len() >= MAX_KEY_NODES {
                    break;
                }
                for t in keys.typings(w).iter().skip(1) {
                    add(t, &mut next);
                }
            }
        }
        // breadth first, so each node's children are numbered together
        let n = next.len();
        let mut start = vec![0u32; n + 1];
        let mut key = vec![0u16; n];
        let mut word = vec![false; n];
        let mut order = vec![0usize; n];
        let mut count = 1;
        for i in 0..n {
            let old = order[i];
            word[i] = ends[old];
            start[i] = count as u32;
            for (&k, &child) in &next[old] {
                key[count] = k;
                order[count] = child;
                count += 1;
            }
        }
        start[n] = count as u32;
        KeyTrie { start, key, word }
    }

    fn child(&self, node: usize, k: u16) -> Option<usize> {
        let (from, to) = (self.start[node] as usize, self.start[node + 1] as usize);
        self.key[from..to].binary_search(&k).ok().map(|i| from + i)
    }
}

/// A dictionary's Latin words, one-letter words left out (`LatinWords`).
pub struct LatinWords<'d, 'a> {
    dictionary: &'d PinyinDictionary<'a>,
    pub size: usize,
    // the words' keys per keyboard: finding them is then a walk with no branching
    by_keys: Mutex<Vec<(NineKeyLetters, Arc<KeyTrie>)>>,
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
        LatinWords { dictionary, size, by_keys: Mutex::new(Vec::new()) }
    }

    // every word in lower-case letters
    fn spellings(&self) -> Vec<Vec<u16>> {
        fn visit(d: &PinyinDictionary, node: i32, letters: &mut Vec<u16>, out: &mut Vec<Vec<u16>>) {
            if letters.len() >= 2 && d.word_count(node) > 0 {
                out.push(letters.clone());
            }
            let first = d.first_child(node);
            for child in first..first + d.child_count(node) {
                let s = d.syllable(child);
                if is_letter(s) {
                    letters.push(b'a' as u16 + (s - FIRST_LETTER) as u16);
                    visit(d, child, letters, out);
                    letters.pop();
                }
            }
        }
        let mut out = Vec::with_capacity(self.size);
        visit(self.dictionary, 0, &mut Vec::new(), &mut out);
        out
    }

    fn trie(&self, keys: &NineKeyLetters) -> Arc<KeyTrie> {
        let mut held = self.by_keys.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((_, t)) = held.iter().find(|(k, _)| k == keys) {
            return t.clone();
        }
        let t = Arc::new(KeyTrie::new(&self.spellings(), keys));
        // nine keys, 14, 18 and a custom one or two
        if held.len() >= 5 {
            held.remove(0);
        }
        held.push((keys.clone(), t.clone()));
        t
    }

    fn at_keys(&self, trie: &KeyTrie, input: &[u16], at: usize, keys: &NineKeyLetters, visit: &mut dyn FnMut(usize)) {
        let mut node = 0;
        let mut end = at;
        let mut fixed = false;
        while end < input.len() {
            let c = input[end];
            let key = if keys.is_code(c) {
                c
            } else if is_fixed(c) {
                fixed = true;
                keys.key(c + 32)
            } else {
                return;
            };
            let Some(n) = trie.child(node, key) else { return };
            node = n;
            end += 1;
            if end - at < 2 || !trie.word[node] {
                continue;
            }
            // the keys' trie knows no letter: one typed as itself is checked letter by letter
            if !fixed || self.spells(input, at, end, keys) {
                visit(end - at);
            }
        }
    }

    // whether a word is spelt by [input]'s keys from [at] to [end], each letter typed as itself kept
    fn spells(&self, input: &[u16], at: usize, end: usize, keys: &NineKeyLetters) -> bool {
        fn go(d: &PinyinDictionary, input: &[u16], node: i32, i: usize, end: usize, keys: &NineKeyLetters) -> bool {
            if i == end {
                return d.word_count(node) > 0;
            }
            for letter in letters_of(input[i], keys).unwrap_or_default() {
                if !is_lower(letter) {
                    continue;
                }
                let child = d.child(node, letter_syllable(letter));
                if child >= 0 && go(d, input, child, i + 1, end, keys) {
                    return true;
                }
            }
            false
        }
        go(self.dictionary, input, 0, at, end, keys)
    }
}

impl LatinSource for LatinWords<'_, '_> {
    fn for_each_at_keys(&self, input: &[u16], at: usize, keys: &NineKeyLetters, visit: &mut dyn FnMut(usize)) {
        self.at_keys(&self.trie(keys), input, at, keys, visit);
    }

    // the keys' trie found once (a lock and a compare of keyboards), not per place
    fn for_each_on_keys(&self, input: &[u16], keys: &NineKeyLetters, visit: &mut dyn FnMut(usize, usize)) {
        let trie = self.trie(keys);
        for at in 0..input.len() {
            self.at_keys(&trie, input, at, keys, &mut |length| visit(at, length));
        }
    }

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
    fn for_each_at_keys(&self, input: &[u16], at: usize, keys: &NineKeyLetters, visit: &mut dyn FnMut(usize)) {
        // few words: down every letter of each key
        fn go(
            w: &UserLatinWords,
            input: &[u16],
            at: usize,
            node: usize,
            end: usize,
            keys: &NineKeyLetters,
            visit: &mut dyn FnMut(usize),
        ) {
            if end - at >= 2 && w.word[node] {
                visit(end - at);
            }
            if end >= input.len() {
                return;
            }
            let Some(letters) = letters_of(input[end], keys) else { return };
            for letter in letters {
                if let Some(&n) = w.next[node].get(&letter) {
                    go(w, input, at, n, end + 1, keys, visit);
                }
            }
        }
        if !self.next.is_empty() {
            go(self, input, at, 0, at, keys, visit);
        }
    }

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

/// As [marked] for [input] typed on [keys] (`LatinWords.markedOnKeys`).
pub fn marked_on_keys(input: &[u16], keys: &NineKeyLetters, sources: &[&dyn LatinSource]) -> Option<Vec<bool>> {
    let mut marks: Option<Vec<bool>> = None;
    for s in sources {
        s.for_each_on_keys(input, keys, &mut |at, length| {
            let m = marks.get_or_insert_with(|| vec![false; input.len()]);
            m[at..at + length].fill(true);
        });
    }
    marks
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A custom keyboard with each letter on two keys types a word 64 ways: the trie stops growing, and every word is
    /// still found by its letters' first keys.
    #[test]
    fn a_keyboard_with_letters_on_several_keys_keeps_its_trie_bounded() {
        let keys = NineKeyLetters::of(&["abcde", "abcde", "fghij", "fghij"]);
        let word = |n: u32| -> Vec<u16> {
            (0..12).map(|i| b'a' as u16 + (n.wrapping_mul(2_654_435_761).rotate_left(i * 5) % 10) as u16).collect()
        };
        let words: Vec<Vec<u16>> = (1..=2000).map(word).collect();
        let longest = 64 * 12;
        assert!(words.iter().all(|w| keys.typings(w).len() == 64));
        let trie = KeyTrie::new(&words, &keys);
        assert!((MAX_KEY_NODES..MAX_KEY_NODES + longest).contains(&trie.key.len()), "{}", trie.key.len());
        for w in &words {
            let node = w.iter().try_fold(0, |node, &c| trie.child(node, keys.key(c)));
            assert!(node.is_some_and(|n| trie.word[n]));
        }
        // under the bound, every way of typing
        let few = KeyTrie::new(&words[..10], &keys);
        for typed in words[..10].iter().flat_map(|w| keys.typings(w)) {
            assert!(typed.iter().try_fold(0, |node, &k| few.child(node, k)).is_some_and(|n| few.word[n]));
        }
    }
}
