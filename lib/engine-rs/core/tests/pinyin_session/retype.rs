// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Text deleted and put in again: what was written or typed again in what was deleted, learned under its keys.

use crate::typist::ids;
use youmo_engine::learn::keyed_rows::{self, HANDWRITING_KEYS, Pick};
use youmo_engine::learn::{Code, Commit, Row, Word, Words};
use youmo_engine::pinyin::{GroupedShuangpinSegmenter, NineKeyLetters, Segmenter, ShuangpinScheme, ShuangpinSegmenter};
use youmo_engine::session::Retype;
use youmo_engine::session::retype::{Keyed, Units};
use youmo_engine::text::{Text, lossy, u16s};

fn texts(all: &[&str]) -> Vec<Text> {
    all.iter().map(|t| u16s(t)).collect()
}

fn keys(read: &[&str]) -> Text {
    keyed_rows::handwriting(&texts(read), HANDWRITING_KEYS)
}

fn code(read: &[&str]) -> Code {
    Code::new(u16s("hw"), keys(read))
}

// a character written: what its ink read as and what was put in
type Written<'a> = (&'a [&'a str], &'a str);

// a handwriting commit, its last character picked where [first] was shown first
fn commit(chars: &[Written], first: &str) -> Commit {
    let last = chars.len() - 1;
    let picks: Vec<Pick> = chars
        .iter()
        .enumerate()
        .map(|(i, (read, text))| {
            let shown = if i == last { first } else { text };
            let how = if shown == *text { b'A' } else { b'B' };
            Pick {
                keys: keys(read),
                text: u16s(text),
                how: how as u16,
                shown: u16s(shown),
                own: false,
                prev: Vec::new(),
            }
        })
        .collect();
    let whole: String = chars.iter().map(|(_, t)| *t).collect();
    let words = [Word::new(u16s(&whole), Text::new())];
    let rows = keyed_rows::of(&u16s("hw"), &picks, &words, &[], Row::NONE);
    Commit { seq: 1, minute: 0, day: 0, local_day: 0, flags: 0, rows, takes: Vec::new(), continued: Text::new() }
}

// [written] again after [deleted] went, the next in first: its ink is asked what it read as
fn again(deleted: &[&[Written]], firsts: &[&str], skip: usize, written: &[&str], own: &[Row]) -> Keyed {
    let commits: Vec<Commit> =
        deleted.iter().zip(firsts).enumerate().map(|(i, (c, f))| Commit { seq: i as i64, ..commit(c, f) }).collect();
    let read = |c: &Commit, k: usize, text: &[u16]| {
        deleted[c.seq as usize].get(k).is_some_and(|(read, _)| read.iter().any(|r| u16s(r) == text))
    };
    Retype::match_keyed(&commits, skip, &texts(written), own, &read, &|_| usize::MAX)
}

const REN: &[&str] = &["入", "人", "八"];
const TIAN: &[&str] = &["天", "夫"];

#[test]
fn a_character_written_again_in_the_deleted_ones_readings_is_a_correction_of_it() {
    let m = again(&[&[(REN, "入")]], &["入"], 0, &["人"], &[]).matched;
    let [row] = &m.rows[..] else { panic!("{:?}", m.rows) };
    assert_eq!(m.typed_again, 1);
    assert_eq!((&row.code, lossy(&row.words.text), lossy(&row.shown)), (&code(REN), "人".into(), "入".into()));
    assert_eq!((row.flags, row.prev.len()), (Row::PICK | Row::CORRECTED, 0));
    // the first shown then, written again: no correction
    let m = again(&[&[(REN, "八")]], &["入"], 0, &["入"], &[]).matched;
    assert_eq!(m.rows[0].flags, Row::PICK);
    // the commit's own pick under that code and text is all there is
    let own = Row { words: Words::of(u16s("人"), Text::new()), ..m.rows[0].clone() };
    let m = again(&[&[(REN, "入")]], &["入"], 0, &["人"], &[own]).matched;
    assert_eq!((m.typed_again, m.rows.len()), (1, 0));
}

#[test]
fn writing_again_ends_at_a_character_the_ink_did_not_read_as() {
    let m = again(&[&[(REN, "入")], &[(TIAN, "天")]], &["入", "天"], 0, &["人", "山"], &[]).matched;
    assert_eq!((m.typed_again, m.goes_on, m.rows.len()), (1, false, 1));
}

#[test]
fn what_is_not_written_again_yet_waits_for_the_next() {
    let first = again(&[&[(REN, "入")], &[(TIAN, "夫")]], &["入", "夫"], 0, &["人"], &[]);
    assert_eq!((first.matched.typed_again, first.matched.goes_on, first.skip), (1, true, 0));
    // one commit of two characters, a character at a time
    let (ni, hao): (&[&str], &[&str]) = (&["你", "妳"], &["好", "奴"]);
    let deleted: &[&[Written]] = &[&[(ni, "妳"), (hao, "奴")]];
    let first = again(deleted, &["好"], 0, &["你"], &[]);
    assert_eq!((first.matched.typed_again, first.matched.goes_on, first.skip), (0, true, 1));
    assert_eq!(first.matched.rows[0].code, code(ni));
    let second = again(deleted, &["好"], first.skip, &["好"], &[]);
    assert_eq!((second.matched.typed_again, second.skip), (1, 0));
    assert_eq!((&second.matched.rows[0].code, second.matched.rows[0].flags), (&code(hao), Row::PICK));
    // and the commit after it from its first character
    let two: &[&[Written]] = &[deleted[0], &[(TIAN, "夫"), (REN, "入")]];
    let on = again(two, &["好", "夫"], first.skip, &["好", "天"], &[]);
    assert_eq!((on.matched.typed_again, on.skip), (1, 1));
    assert_eq!(on.matched.rows.iter().map(|r| r.code.clone()).collect::<Vec<_>>(), [code(hao), code(TIAN)]);
}

#[test]
fn a_prediction_picked_ends_the_run() {
    let mut prediction = commit(&[(&["山"], "山")], "山");
    prediction.rows = vec![Row {
        flags: Row::PICK | Row::WHOLE,
        code: Code::new(u16s("pred"), u16s("高")),
        prev: u16s("高"),
        ..prediction.rows[0].clone()
    }];
    let m = Retype::match_keyed(&[prediction], 0, &texts(&["山"]), &[], &|_, _, _| true, &|_| usize::MAX).matched;
    assert_eq!((m.typed_again, m.rows.len()), (0, 0));
}

/// The nine keys' uh reads shi whole first.
#[test]
fn shuangpin_keys_that_read_whole_take_no_word_their_keys_alone_spell() {
    let ziranma = ShuangpinScheme::named("ZIRANMA").unwrap();
    let letters = [None, Some(NineKeyLetters::g18()), Some(NineKeyLetters::g14()), Some(NineKeyLetters::nine_sp())];
    for (n, letters) in letters.into_iter().enumerate() {
        for (keys, typed, taken) in [
            // 下面 after xm (先) deleted
            ("xm", "xia mian", None),
            ("xm", "xian", Some(1)),
            ("xwmm", "xia mian", Some(2)),
            // 什么时候: h begun, m alone in the middle
            ("ufmuh", "shen me shi hou", Some(if n == 3 { 3 } else { 4 })),
            ("x'm", "xia mian", Some(2)),
        ] {
            let graph = match letters {
                None => ShuangpinSegmenter::new(ziranma, &[], true, true).segment(keys),
                Some(l) => {
                    let codes: Text =
                        keys.chars().map(|c| if c == '\'' { c as u16 } else { l.key(c as u16) }).collect();
                    GroupedShuangpinSegmenter::new(ziranma, l, &[], true).segment(&lossy(&codes))
                }
            };
            let syllables = ids(typed);
            let units = Units { texts: vec![u16s("字"); syllables.len()], syllables, whole: true, ..Units::default() };
            assert_eq!(Retype::by_reading(graph)(&units, 0), taken, "{n}: {keys} {typed}");
        }
    }
}
