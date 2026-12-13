// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! English's 自动加空格 (`EnglishAutoSpace`) over the made-up `english.data`: off, a pick and a word before
//! punctuation go in with no space after; the space key types its space either way.

use std::path::PathBuf;
use std::rc::Rc;
use youmo_engine::english::{EnglishData, EnglishParts, EnglishSession, EnglishUser};
use youmo_engine::session::{Action, Session};

fn key(c: char) -> Action {
    Action::Key { char: c as u16, glided: false, at: 0.0, touch: None, caps_lock: false }
}

fn typed(auto_space: bool, keys: &str, then: &Action) -> (String, bool) {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/english/fixture.data");
    let buf = std::fs::read(path).expect("parity/english/fixture.data");
    let data = EnglishData::open(&buf, true).expect("the fixture opens");
    let mut parts = EnglishParts::new(Rc::new(EnglishUser::off()));
    parts.auto_space = auto_space;
    let mut s = EnglishSession::new(Some(&data), parts);
    for c in keys.chars() {
        s.apply(&key(c));
    }
    let r = s.apply(then);
    (String::from_utf16(&r.commit).expect("text"), r.handled)
}

#[test]
fn a_pick_takes_a_space_only_with_auto_space_on() {
    assert_eq!(("te ".into(), true), typed(true, "te", &Action::Pick(0)));
    assert_eq!(("te".into(), true), typed(false, "te", &Action::Pick(0)));
}

#[test]
fn a_word_before_punctuation_takes_a_space_after_the_mark_only_with_auto_space_on() {
    assert_eq!(("te, ".into(), true), typed(true, "te", &key(',')));
    // the mark left to the app, as after any word not corrected
    assert_eq!(("te".into(), false), typed(false, "te", &key(',')));
}

#[test]
fn the_space_key_types_its_space_either_way() {
    for on in [true, false] {
        assert_eq!(("te ".into(), true), typed(on, "te", &key(' ')), "{on}");
    }
}
