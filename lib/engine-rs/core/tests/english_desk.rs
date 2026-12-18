// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A computer's English (`EnglishParts::desk`) over the made-up `english.data`: what was typed is first and goes in as
//! it is by any key that ends it, the key then the app's; a digit or Tab picks; nothing is added or offered after.

use std::path::PathBuf;
use std::rc::Rc;
use youmo_engine::english::{EnglishData, EnglishParts, EnglishSession, EnglishUser};
use youmo_engine::session::{Action, Session};

fn key(c: char) -> Action {
    Action::Key { char: c as u16, glided: false, at: 0.0, touch: None, caps_lock: false }
}

fn session(desk: bool, autocorrect: bool) -> EnglishSession<'static> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../parity/english/fixture.data");
    // leaked: a session borrows its data, and a test's sessions outlive this function
    let buf: &'static [u8] = Box::leak(std::fs::read(path).expect("parity/english/fixture.data").into_boxed_slice());
    let data: &'static EnglishData = Box::leak(Box::new(EnglishData::open(buf, true).expect("the fixture opens")));
    let mut parts = EnglishParts::new(Rc::new(EnglishUser::off()));
    parts.desk = desk;
    parts.autocorrect = autocorrect;
    parts.auto_space = !desk;
    EnglishSession::new(Some(data), parts)
}

fn typed(s: &mut EnglishSession<'static>, keys: &str) {
    for c in keys.chars() {
        s.apply(&key(c));
    }
}

fn words(s: &mut EnglishSession<'static>) -> Vec<String> {
    s.candidates(0, 20).iter().map(|c| String::from_utf16(&c.text).expect("text")).collect()
}

fn then(s: &mut EnglishSession<'static>, a: &Action) -> (String, bool) {
    let r = s.apply(a);
    (String::from_utf16(&r.commit).expect("text"), r.handled)
}

#[test]
fn what_was_typed_stays_first_and_a_word_not_known_is_not_corrected() {
    let mut phone = session(false, true);
    typed(&mut phone, "becuase");
    assert_eq!(words(&mut phone)[0], "because", "a phone corrects");
    let mut desk = session(true, false);
    typed(&mut desk, "becuase");
    assert_eq!(words(&mut desk), ["becuase", "because"]);
    assert_eq!(then(&mut desk, &key(' ')), ("becuase".into(), false));
}

#[test]
fn space_and_punctuation_put_in_what_was_typed_and_are_the_apps() {
    for end in [' ', ',', '.', '!', ')', ';'] {
        let mut s = session(true, false);
        typed(&mut s, "teh");
        assert_eq!(then(&mut s, &key(end)), ("teh".into(), false), "{end:?}");
        assert!(words(&mut s).is_empty(), "nothing offered after {end:?}");
    }
    let mut s = session(true, false);
    typed(&mut s, "teh");
    let r = s.apply(&Action::CommitRaw);
    assert_eq!((String::from_utf16(&r.commit).unwrap(), r.handled), ("teh".into(), false), "Return");
}

#[test]
fn a_second_space_is_a_space_and_a_mark_after_one_stays_after_it() {
    let mut s = session(true, false);
    typed(&mut s, "te");
    then(&mut s, &key(' '));
    assert_eq!(then(&mut s, &key(' ')), (String::new(), false), "no full stop");
    let mut s = session(true, false);
    typed(&mut s, "te");
    then(&mut s, &key(' '));
    assert_eq!(then(&mut s, &key(',')), (String::new(), false), "the space not moved");
}

#[test]
fn a_digit_picks_with_no_space_and_nothing_is_offered_after() {
    let mut s = session(true, false);
    typed(&mut s, "teh");
    let second = words(&mut s)[1].clone();
    assert_eq!(then(&mut s, &key('2')), (second, true));
    assert!(words(&mut s).is_empty());
    assert_eq!(then(&mut s, &key('1')), (String::new(), false), "a digit after it is a digit");
}

#[test]
fn a_digit_past_the_list_puts_in_what_was_typed_and_is_the_apps() {
    let mut s = session(true, false);
    typed(&mut s, "qzxv");
    let n = words(&mut s).len();
    assert!(n < 9, "{n}");
    assert_eq!(then(&mut s, &key('9')), ("qzxv".to_owned(), false));
    assert!(words(&mut s).is_empty());
}

#[test]
fn tab_picks_the_best_word_other_than_what_was_typed_else_puts_it_in() {
    let mut s = session(true, false);
    typed(&mut s, "becuase");
    assert_eq!(then(&mut s, &key('\t')), ("because".into(), true));
    let mut corrected = session(true, true);
    typed(&mut corrected, "becuase");
    assert_eq!(words(&mut corrected)[0], "because", "corrected with 自动纠错 on");
    assert_eq!(then(&mut corrected, &key('\t')), ("because".into(), true));
}

#[test]
fn with_autocorrect_on_space_puts_in_the_correction_and_nothing_after() {
    let mut s = session(true, true);
    typed(&mut s, "becuase");
    assert_eq!(then(&mut s, &key(' ')), ("because".into(), false));
    assert!(words(&mut s).is_empty());
}
