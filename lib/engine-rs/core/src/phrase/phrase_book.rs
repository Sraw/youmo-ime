// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::phrase_keys::{Taken, Ways};
use super::{CustomPhrases, Now, PhraseKeys};
use crate::pinyin::NineKeyLetters;
use std::cell::RefCell;
use std::rc::Rc;

/// Saves the user's phrases whole; an error is a refused save, which takes no effect.
pub type SavePhrases = Box<dyn FnMut(&CustomPhrases) -> std::io::Result<()>>;

/// The custom phrases pinyin, tables and English share, with keyboard edits saved whole (`PhraseBook.kt`).
/// Built-in phrases (`rq` date) show under keys the user has none of; an edit there adopts them, so deleting the
/// date turns it off. Built-ins are for full pinyin only: in 双拼 `sj`/`xq` spell syllables, so there user lines
/// matching a built-in are left out too. A clone is the same book, as Kotlin's one object every session holds.
#[derive(Clone)]
pub struct PhraseBook(Rc<RefCell<Book>>);

struct Book {
    user: CustomPhrases,
    built_in: CustomPhrases,
    save: SavePhrases,
    phrases: Rc<CustomPhrases>,
    // the user's without the built-ins they adopted
    own: Rc<CustomPhrases>,
}

impl PhraseBook {
    /// Words whose built-in phrases every Chinese input method offers beside them, by key.
    pub const WORD_KEYS: [(&'static str, &'static str); 3] = [("日期", "rq"), ("时间", "sj"), ("星期", "xq")];

    pub fn new(phrases: CustomPhrases, built_in: CustomPhrases, save: SavePhrases) -> Self {
        let own = Rc::new(Self::without_built_ins(&built_in, &phrases));
        let over = Rc::new(phrases.over(&built_in));
        PhraseBook(Rc::new(RefCell::new(Book { phrases: over, user: phrases, built_in, save, own })))
    }

    pub fn phrases(&self) -> Rc<CustomPhrases> {
        self.0.borrow().phrases.clone()
    }

    pub fn offered(&self, built_ins: bool) -> Rc<CustomPhrases> {
        let b = self.0.borrow();
        if built_ins { b.phrases.clone() } else { b.own.clone() }
    }

    /// `typed`: what is offered and the keys [typed] is: itself on letter keys; on grouped keys each key any of its
    /// letters, [taken] spelling a bar syllable.
    pub fn typed(
        &self,
        typed: &[u16],
        built_ins: bool,
        letters: Option<&NineKeyLetters>,
        ways: Ways,
        taken: Taken,
    ) -> (Rc<CustomPhrases>, Vec<String>) {
        let offered = self.offered(built_ins);
        // letters typed as themselves, unless each has its ways (乱序17)
        let all_ways = !typed.is_empty() && typed.iter().all(|&c| ways(c).is_some());
        let keys = if offered.is_empty() {
            Vec::new()
        } else if letters.is_some() || all_ways {
            PhraseKeys::of(typed, letters, ways, taken).map(|k| offered.keys_read(&k)).unwrap_or_default()
        } else {
            let t = String::from_utf16_lossy(typed);
            if offered.contains(&t) { vec![t] } else { Vec::new() }
        };
        (offered, keys)
    }

    /// `pin`: built-ins under [key] are adopted first, so pinning keeps them.
    pub fn pin(&self, key: &str, value: &str) {
        let to = {
            let b = self.0.borrow();
            b.user.adopting(key, &b.built_in).pinned(key, value)
        };
        self.change(to);
    }

    /// `remove`: removes [value] under [key]: an adopted built-in is turned off so it stays gone; deleting the last
    /// of the user's own gives the key back to the built-ins.
    pub fn remove(&self, key: &str, value: &str) {
        let to = {
            let b = self.0.borrow();
            let built_in_one = b.built_in.all().iter().any(|p| p.key == key && p.value == value);
            let mine = b.user.adopting(key, &b.built_in);
            if built_in_one { mine.turned_off(key, value) } else { mine.without(key, value) }
        };
        self.change(to);
    }

    /// `builtInsOf`: texts at [now] of the built-in phrases [word] stands for ([WORD_KEYS](Self::WORD_KEYS)), only
    /// those still offered under their key.
    pub fn built_ins_of(&self, word: &str, now: impl FnOnce() -> Now) -> Vec<String> {
        let Some(&(_, key)) = Self::WORD_KEYS.iter().find(|(w, _)| *w == word) else { return Vec::new() };
        let b = self.0.borrow();
        let built_in = b.built_in.all();
        b.phrases
            .offered_one(key, &now())
            .into_iter()
            .filter(|o| built_in.iter().any(|p| p.key == key && p.value == o.phrase.value))
            .map(|o| o.text)
            .collect()
    }

    fn without_built_ins(built_in: &CustomPhrases, phrases: &CustomPhrases) -> CustomPhrases {
        built_in.all().iter().fold(phrases.clone(), |p, b| p.without(&b.key, &b.value))
    }

    fn change(&self, to: CustomPhrases) {
        let mut b = self.0.borrow_mut();
        // a refused save takes no effect, rather than holding this run and vanishing at the next start
        if (b.save)(&to).is_err() {
            return;
        }
        b.phrases = Rc::new(to.over(&b.built_in));
        b.own = Rc::new(Self::without_built_ins(&b.built_in, &to));
        b.user = to;
    }
}
