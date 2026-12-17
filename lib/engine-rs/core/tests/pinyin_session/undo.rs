// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A commit deleted as soon as written is taken back, and one retyped for it is a correction there.

use crate::typist::{Learner, Typist, before, lexicon, shown};
use std::sync::Arc;
use youmo_engine::learn::habits::Habits;
use youmo_engine::learn::log::UNDOABLE;
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::{Code, Row, Words};
use youmo_engine::session::{Action, Context};
use youmo_engine::text::{Text, lossy, u16s};

// dl reads 带来 first; 打了 and 点了 are picked over it
fn learner() -> Learner {
    Learner::new(lexicon(
        &[
            ("给", -2.0, "gei"),
            ("带来", -1.0, "dai lai"),
            ("打了", -2.2, "da le"),
            ("点了", -2.3, "dian le"),
            ("吗", -2.4, "ma"),
            ("吧", -2.5, "ba"),
            ("点", -2.6, "dian"),
            ("了", -2.7, "le"),
            ("打", -2.8, "da"),
            ("大乐", -2.9, "da le"),
        ],
        &[],
    ))
}

fn full() -> (Learner, Typist) {
    let l = learner();
    let s = l.letters(|_| {});
    (l, s)
}

fn uses(l: &Learner, keys: &str, text: &str, reading: &str) -> i32 {
    l.uses(kinds::FULL, keys, text, reading)
}

fn corrections(l: &Learner, keys: &str, text: &str, reading: &str) -> i32 {
    l.corrections(kinds::FULL, keys, text, reading)
}

fn after(text: &str, after: &str) -> Context {
    Context { after: Some(u16s(after)), ..before(text) }
}

#[test]
fn commits_deleted_are_taken_back_and_the_retype_is_a_correction() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    s.pick("ma", "吗");
    assert_eq!(uses(&l, "dl", "打了", "da le"), 1);
    s.delete(3);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 0);
    assert_eq!(uses(&l, "ma", "吗", "ma"), 0);
    assert_eq!(s.pick("dianlema", "点了吗"), "点了吗");
    assert_eq!(corrections(&l, "dl", "点了", "dian le"), 1);
    s.context(before("给"));
    let all = shown(&s.keys("dl"));
    let at = |t: &str| all.iter().position(|c| c == t).unwrap();
    assert!(at("点了") < at("打了"), "{all:?}");
    s.act(Action::Select(at("点了") as i32));
    s.context(before("给"));
    assert_eq!(shown(&s.keys("dl"))[0], "点了");
}

/// Only this commit's own pick, no second row.
#[test]
fn the_same_keys_typed_again_are_that_commit_alone() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    s.delete(2);
    s.pick("dl", "点了");
    assert_eq!(uses(&l, "dl", "点了", "dian le"), 1);
    assert_eq!(corrections(&l, "dl", "点了", "dian le"), 1);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 0);
}

#[test]
fn a_retype_under_other_keys_is_a_correction_under_the_first() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    s.delete(2);
    s.pick("dianle", "点了");
    assert_eq!(corrections(&l, "dl", "点了", "dian le"), 1);
}

#[test]
fn a_commit_deleted_in_part_stays_learned() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    s.delete(1);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 1);
    s.pick("dian", "点");
    assert_eq!(uses(&l, "dl", "点", "dian"), 0);
}

/// What the field started again shows is no longer this session's commits.
#[test]
fn a_field_started_again_takes_nothing_back() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    s.context(Context { started: true, ..before("给打了") });
    s.delete(2);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 1);
}

#[test]
fn a_commit_deleted_among_others_is_taken_back() {
    let (l, mut s) = full();
    s.context(after("给", ""));
    s.pick("dl", "打了");
    s.pick("ma", "吗");
    s.context(after("给打了", "吗"));
    s.delete(2);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 0);
    assert_eq!(uses(&l, "ma", "吗", "ma"), 1);
}

/// Written yesterday and over an hour ago.
#[test]
fn a_commit_of_another_day_is_not_taken_back() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    l.clock.minutes(15 * 60);
    s.delete(2);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 1);
}

/// 吗 now follows 点了, so it is no retype of the 吗 after 打了.
#[test]
fn a_retype_after_another_word_is_no_correction_there() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    s.pick("m", "吗");
    s.delete(3);
    s.pick("dianlema", "点了吗");
    assert_eq!(corrections(&l, "dl", "点了", "dian le"), 1);
    assert_eq!(uses(&l, "m", "吗", "ma"), 0);
    assert_eq!(corrections(&l, "m", "吗", "ma"), 0);
}

/// 繁体 output: the editor shows 点了 as the app converted it, and the commits are compared so.
#[test]
fn traditional_text_is_compared_simplified() {
    let l = learner();
    let mut s = l.letters(|p| {
        p.learn_to.simplify =
            Arc::new(|t| t.iter().map(|&c| if c == '點' as u16 { '点' as u16 } else { c }).collect::<Text>());
    });
    s.context(after("给", ""));
    s.pick("dianle", "点了");
    s.act(Action::Backspace);
    s.context(after("给點", ""));
    s.act(Action::Backspace);
    s.context(after("给", ""));
    s.settle();
    assert_eq!(uses(&l, "dianle", "点了", "dian le"), 0);
}

/// A Backspace may then delete what this session did not write.
#[test]
fn a_backspace_after_text_not_written_here_takes_nothing_back() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    assert!(!s.key(',').handled);
    s.delete(3);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 1);
    s.context(before("给"));
    s.pick("dl", "打了");
    // the input method left or a panel wrote: the field is not known till a context comes
    s.act(Action::Reset);
    s.delete(2);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 2);
}

#[test]
fn what_the_field_shows_after_each_backspace_is_checked() {
    let (l, mut s) = full();
    s.context(after("给", ""));
    s.pick("dl", "打了");
    s.pick("ma", "吗");
    s.act(Action::Backspace);
    s.context(after("给打了吗", ""));
    assert_eq!(uses(&l, "ma", "吗", "ma"), 1);
    s.pick("ba", "吧");
    s.act(Action::Backspace);
    s.context(after("给打了吗", ""));
    s.settle();
    assert_eq!(uses(&l, "ba", "吧", "ba"), 0);
}

#[test]
fn a_commit_the_record_no_longer_takes_back_stays_learned() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    for _ in 0..UNDOABLE {
        let words = Words::of(u16s("你"), u16s("ni"));
        l.habits.record(
            vec![Row {
                flags: Row::PICK | Row::WHOLE,
                code: Code::new(u16s(kinds::FULL), u16s("ni")),
                prev: Text::new(),
                words,
                how: Row::HOW_FIRST,
                origin: 0,
                shown: Text::new(),
            }],
            &[],
        );
    }
    s.delete(2);
    assert_eq!(uses(&l, "dl", "打了", "da le"), 1);
    s.pick("dianle", "点了");
    assert_eq!(corrections(&l, "dl", "点了", "dian le"), 0);
}

/// 清除 or a restore: what was committed before it is no longer in the record it left.
#[test]
fn a_rewrite_of_the_record_forgets_the_commits_before_it() {
    let (l, mut s) = full();
    s.context(before("给"));
    s.pick("dl", "打了");
    s.delete(2);
    l.log.lock().unwrap().rewritten();
    s.pick("dianle", "点了");
    assert_eq!(corrections(&l, "dl", "点了", "dian le"), 0);
}

#[test]
fn a_character_looked_up_ends_the_run() {
    let (l, mut s) = full();
    s.context(after("给", ""));
    s.pick("dl", "打了");
    for _ in 0..2 {
        assert!(!s.act(Action::Backspace).handled);
    }
    s.s.follow(&u16s("字"));
    assert_eq!(uses(&l, "dl", "打了", "da le"), 0);
    s.pick("dianle", "点了");
    assert_eq!(corrections(&l, "dl", "点了", "dian le"), 0);
}

#[test]
fn a_retype_on_the_nine_keys_is_a_correction_there() {
    let l = learner();
    let mut s = l.nine_keys(|_| {});
    let nine = l.nine_kind();
    s.context(after("给", ""));
    s.pick("3253", "打了");
    assert_eq!(l.uses(&nine, "3253", "打了", "da le"), 1);
    s.delete(2);
    assert_eq!(l.uses(&nine, "3253", "打了", "da le"), 0);
    s.pick("3253", "大乐");
    assert_eq!(l.corrections(&nine, "3253", "大乐", "da le"), 1);
    // and its letters typed as themselves are one under the keys first typed
    let l = learner();
    let mut s = l.nine_keys(|_| {});
    s.context(after("给", ""));
    s.pick("3253", "打了");
    s.delete(2);
    for c in "dale".chars() {
        s.act(Action::Letter { letter: c as u16, again: false, glided: false });
    }
    assert_eq!(lossy(&s.take("大乐").commit), "大乐");
    assert_eq!(l.corrections(&nine, "3253", "大乐", "da le"), 1);
}

/// Text another keyboard committed is no deletion of this one's commits.
#[test]
fn another_keyboards_commits_are_no_deletion() {
    let l = learner();
    let (mut s, mut t9) = (l.letters(|_| {}), l.nine_keys(|_| {}));
    for t in [&mut s, &mut t9] {
        t.context(Context { started: true, ..after("", "") });
    }
    s.pick("dl", "打了");
    s.pick("ma", "吗");
    t9.pick("22", "吧");
    for t in [&mut s, &mut t9] {
        t.context(after("打了吗吧", ""));
    }
    s.settle();
    assert_eq!(uses(&l, "dl", "打了", "da le"), 1);
    assert_eq!(uses(&l, "ma", "吗", "ma"), 1);
}

#[test]
fn traditional_text_after_the_cursor_is_compared_simplified() {
    let l = learner();
    let mut s = l.letters(|p| {
        p.learn_to.simplify =
            Arc::new(|t| t.iter().map(|&c| if c == '點' as u16 { '点' as u16 } else { c }).collect::<Text>());
    });
    s.context(after("给", ""));
    s.pick("ma", "吗");
    s.pick("dianle", "点了");
    s.context(after("给吗", "點了"));
    s.delete(1);
    assert_eq!(uses(&l, "ma", "吗", "ma"), 0);
    assert_eq!(uses(&l, "dianle", "点了", "dian le"), 1);
}

#[test]
fn a_word_glided_on_the_nine_keys_and_typed_again_is_a_correction_there() {
    let l = learner();
    let mut s = l.nine_keys(|_| {});
    s.context(after("给", ""));
    for c in "dale".chars() {
        s.act(Action::Letter { letter: c as u16, again: false, glided: true });
    }
    s.take("打了");
    assert_eq!(uses(&l, "dale", "打了", "da le"), 1);
    s.delete(2);
    s.pick("3253", "大乐");
    assert_eq!(corrections(&l, "dale", "大乐", "da le"), 1);
}
