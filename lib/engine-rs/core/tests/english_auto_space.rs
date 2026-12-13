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

fn session(auto_space: bool) -> EnglishSession<'static> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/english/fixture.data");
    // leaked: a session borrows its data, and a test's sessions outlive this function
    let buf: &'static [u8] = Box::leak(std::fs::read(path).expect("parity/english/fixture.data").into_boxed_slice());
    let data: &'static EnglishData = Box::leak(Box::new(EnglishData::open(buf, true).expect("the fixture opens")));
    let mut parts = EnglishParts::new(Rc::new(EnglishUser::off()));
    parts.auto_space = auto_space;
    EnglishSession::new(Some(data), parts)
}

fn typed(auto_space: bool, keys: &str, then: &Action) -> (String, bool) {
    let mut s = session(auto_space);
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

#[test]
fn off_the_users_space_after_a_pick_is_the_sessions_own() {
    let (mut on, mut off) = (session(true), session(false));
    for c in "te".chars() {
        on.apply(&key(c));
        off.apply(&key(c));
    }
    let picked = on.apply(&Action::Pick(0));
    // the next word offered after the bare pick too
    assert!(!off.apply(&Action::Pick(0)).candidates.is_empty());
    let spaced = off.apply(&key(' '));
    assert_eq!((u16s(" "), true, 0), (spaced.commit.clone(), spaced.handled, spaced.delete_before));
    // the words offered next, as after the space a pick puts with auto-space on
    assert!(!picked.candidates.is_empty());
    assert_eq!(picked.candidates, spaced.candidates);
    assert_eq!(picked.predicting, spaced.predicting);
    let stop = off.apply(&key(' '));
    assert_eq!((u16s(". "), 1), (stop.commit, stop.delete_before));
}

#[test]
fn off_a_word_offered_after_a_pick_goes_in_after_a_space() {
    let mut off = session(false);
    for c in "te".chars() {
        off.apply(&key(c));
    }
    off.apply(&Action::Pick(0));
    let next = off.apply(&Action::Pick(0));
    assert_eq!(Some(&(b' ' as u16)), next.commit.first(), "{:?}", String::from_utf16_lossy(&next.commit));
    assert!(next.commit.len() > 1);
}

fn u16s(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}
