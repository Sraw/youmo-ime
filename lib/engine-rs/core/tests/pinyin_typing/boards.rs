// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The keyboards typed on, and someone typing who keeps no record.

use crate::typist::{Lexicon, Typist, few_words, ids, shown};
use youmo_engine::pinyin::{
    Fuzzy, GroupedShuangpinSegmenter, Keyed, NineKeyLetters, PinyinSegmenter, Segmenter, ShuangpinScheme,
    ShuangpinSegmenter, T9Segmenter, Touch,
};
use youmo_engine::session::{Action, Keys, PinyinParts, PinyinSession, Snapshot, UserSide};
use youmo_engine::text::{lossy, u16s};
use youmo_engine::user::{Entry, UserModel};

pub fn scheme(name: &str) -> &'static ShuangpinScheme {
    ShuangpinScheme::named(name).expect("a 双拼 scheme")
}

pub fn plain(s: impl Segmenter + 'static) -> Keys<'static> {
    Keys::Plain(Box::new(s))
}

pub fn keyed(s: impl Keyed + 'static) -> Keys<'static> {
    Keys::Keyed(Box::new(s))
}

/// Full pinyin's nine keys, 简拼 off.
pub fn nine() -> Keys<'static> {
    nine_on(NineKeyLetters::standard())
}

pub fn nine_on(letters: &NineKeyLetters) -> Keys<'static> {
    keyed(T9Segmenter::new(&[], false, letters, false))
}

/// 双拼 on [letters]' grouped keys, or on 26.
pub fn shuangpin(scheme_: &str, letters: Option<&NineKeyLetters>, fuzzy: &[Fuzzy]) -> Keys<'static> {
    match letters {
        None => plain(ShuangpinSegmenter::new(scheme(scheme_), fuzzy, true, true)),
        Some(l) => keyed(GroupedShuangpinSegmenter::new(scheme(scheme_), l, fuzzy, true)),
    }
}

/// Over the few words, on letter keys, [set] changing what a test is about.
pub fn letters(set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    on(few_words(), plain(PinyinSegmenter::new()), set)
}

pub fn on(lexicon: Lexicon, keys: Keys<'static>, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    let mut parts = PinyinParts::new(lexicon.data, lexicon.index, keys);
    set(&mut parts);
    Typist { s: PinyinSession::new(parts, None) }
}

/// The same with the words that are the user's, but no record of their habits.
pub fn with_words(lexicon: Lexicon, keys: Keys<'static>, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    let mut parts = PinyinParts::new(lexicon.data, lexicon.index, keys);
    set(&mut parts);
    let (dictionary, vocabulary) = (&lexicon.data.dictionary, &lexicon.data.vocabulary);
    let model = UserModel::new(dictionary, vocabulary, Some(lexicon.index), None, false);
    Typist { s: PinyinSession::new(parts, Some(UserSide::plain(model))) }
}

pub fn word(text: &str, reading: &str) -> Entry {
    Entry::new(u16s(text), ids(reading))
}

pub fn code(s: &Snapshot) -> String {
    lossy(&s.preedit)
}

/// [letters]' codes for the keys [typed] are on, `'` as itself; as typed on 26.
pub fn codes(letters: Option<&NineKeyLetters>, typed: &str) -> String {
    let Some(l) = letters else { return typed.to_string() };
    typed.chars().map(|c| if c == '\'' { c } else { char::from_u32(l.key(c as u16) as u32).unwrap() }).collect()
}

impl Typist {
    pub fn step(&mut self, by: i32) -> Snapshot {
        self.act(Action::Step(by))
    }

    pub fn home(&mut self) -> Snapshot {
        self.step(i32::MIN)
    }

    pub fn end(&mut self) -> Snapshot {
        self.step(i32::MAX)
    }

    /// A tap on the code line, before its character [at].
    pub fn cursor(&mut self, at: i32) -> Snapshot {
        self.act(Action::Cursor(at))
    }

    pub fn mark(&mut self, at: i32) -> Snapshot {
        self.act(Action::Tap(at))
    }

    pub fn backspace(&mut self) -> Snapshot {
        self.act(Action::Backspace)
    }

    /// Takes [offered] off the bar as [s] said it.
    #[track_caller]
    pub fn bar(&mut self, s: &Snapshot, offered: &str) -> Snapshot {
        let said = if s.syllables_said.is_empty() { &s.syllables } else { &s.syllables_said };
        let at = said.iter().position(|t| *t == u16s(offered));
        let index =
            at.unwrap_or_else(|| panic!("{offered} in {:?}", said.iter().map(|t| lossy(t)).collect::<Vec<_>>()));
        self.act(Action::Syllable { index: index as i32, of: s.syllables_id })
    }

    /// What the app's first page of 7 shows for [keys], nothing left typed.
    pub fn page(&mut self, keys: &str) -> Vec<String> {
        let mut all = self.all(keys);
        all.truncate(7);
        all
    }

    /// Every candidate the session's page shows for [keys], nothing left typed.
    pub fn all(&mut self, keys: &str) -> Vec<String> {
        let page = shown(&self.keys(keys));
        self.act(Action::Reset);
        page
    }

    /// Types [keys] and picks [text], nothing left typed.
    #[track_caller]
    pub fn picks(&mut self, keys: &str, text: &str) {
        let page = self.keys(keys);
        self.tap(&page, text);
        self.act(Action::Reset);
    }

    /// Types [keys], pins or ([on] false) unpins [text], nothing left typed.
    pub fn pins(&mut self, keys: &str, text: &str, on: bool) -> Vec<String> {
        self.keys(keys);
        let at = self.find(text);
        let page = self.act(if on { Action::Pin(at) } else { Action::Unpin(at) });
        self.act(Action::Reset);
        shown(&page)
    }

    /// Keys each tapped where [touches] say.
    pub fn touched(&mut self, keys: &str, touches: &[Touch]) -> Snapshot {
        let mut last = None;
        for (c, t) in keys.encode_utf16().zip(touches) {
            let key = Action::Key { char: c, glided: false, at: f32::NAN, touch: Some(t.clone()), caps_lock: false };
            last = Some(self.act(key));
        }
        last.expect("a key")
    }

    /// What is typed, put in as it is.
    pub fn raw(&mut self) -> String {
        lossy(&self.act(Action::CommitRaw).commit)
    }
}

#[track_caller]
pub fn first(s: &Snapshot) -> String {
    shown(s).into_iter().next().expect("a candidate")
}
