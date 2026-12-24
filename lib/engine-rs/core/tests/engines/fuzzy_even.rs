// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 模糊音和精确的一起排 (`EngineSettings::fuzzy_even`).

use crate::fixture::{Files, With, World, ids, run, shown, strings, strokes, words};
use crate::keyboards::{eighteen, shuangpin14};
use youmo_engine::pinyin::Fuzzy;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{PINYIN, SHUANGPIN, T9};
use youmo_engine::runtime::keyboard::{event, filter_key, syllable_key};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::stroke::FilterAct;

// 金 between 经 and 京, 斤 as likely as 精; 尽 is read both ways
fn chars() -> Files {
    let mut b = words(&[
        ("经", -2.0, "jing"),
        ("金", -2.6, "jin"),
        ("京", -2.9, "jing"),
        ("斤", -3.5, "jin"),
        ("精", -3.5, "jing"),
        ("尽", -4.0, "jing"),
    ]);
    b.entry("尽", ids("jin"), 0.0, 0).unwrap();
    let mut f = Files::default();
    f.pinyin(b);
    f.put(
        files::STROKE_DATA,
        strokes(&[("经", "zz"), ("金", "pn"), ("京", "nh"), ("斤", "pp"), ("精", "nq"), ("尽", "zh")]),
    );
    f
}

fn with(even: bool, scheme: &str) -> With<'static> {
    With::settings(EngineSettings { fuzzy: vec![Fuzzy::InIng], fuzzy_even: even, shuangpin: scheme.into(), ..shown() })
}

const APART: [&str; 6] = ["经", "京", "精", "金", "尽", "斤"];
const EVEN: [&str; 6] = ["经", "金", "京", "精", "斤", "尽"];

// @Uat("PY-435")
#[test]
fn a_fuzzy_reading_ranks_among_the_exact_and_an_equal_one_after_it() {
    for (even, order) in [(false, APART), (true, EVEN)] {
        run(&chars(), with(even, "Xiaohe"), |w| {
            assert_eq!(w.offered(PINYIN, "jing"), order, "{even}");
            assert_eq!(w.offered(SHUANGPIN, "jk"), order, "{even}");
        });
    }
}

// @Uat("PY-435")
#[test]
fn a_reading_taken_and_a_stroke_filter_keep_the_order() {
    for (even, order) in [(false, APART), (true, EVEN)] {
        run(&chars(), with(even, "Xiaohe"), |w| {
            let s = w.keys(T9, "5464");
            let at = strings(&s.syllables).iter().position(|t| t == "jing").unwrap();
            w.event(T9, event::CHAR, i32::from(syllable_key(at as i32, s.syllables_id)));
            assert_eq!(w.all(T9), order, "{even}");
            w.reset(T9);
            w.keys(PINYIN, "jing");
            w.event(PINYIN, event::CHAR, filter_key(FilterAct::Stroke('p' as u16)));
            assert_eq!(w.all(PINYIN), order.into_iter().filter(|c| "金斤".contains(c)).collect::<Vec<_>>(), "{even}");
        });
    }
}

// @Uat("PY-435")
#[test]
fn the_keys_that_hold_two_letters_keep_the_order() {
    for (even, order) in [(false, APART), (true, EVEN)] {
        run(&chars(), with(even, "Xiaohe"), |w| {
            assert_eq!(w.coded(PINYIN, &eighteen("jing")), order, "{even}");
            assert_eq!(w.coded(SHUANGPIN, &shuangpin14("jk")), order, "{even}");
        });
    }
}

// 精 picked: first on either, ahead of the likelier 金 the option lifts
// @Uat("PY-435")
#[test]
fn what_was_picked_comes_first_either_way() {
    for even in [false, true] {
        run(&chars(), with(even, "Xiaohe"), |w| {
            (0..2).for_each(|_| w.picked(PINYIN, "jing", "精"));
            w.afresh(PINYIN);
            assert_eq!(w.offered(PINYIN, "jing")[0], "精", "{even}");
        });
    }
}

// @Uat("PY-435")
#[test]
fn it_changes_nothing_with_no_pair_on() {
    let read = |even| {
        let s = EngineSettings { fuzzy_even: even, ..shown() };
        run(&chars(), With::settings(s), |w: &mut World| [w.offered(PINYIN, "jing"), w.offered(PINYIN, "jin")])
    };
    assert_eq!(read(false), read(true));
}
