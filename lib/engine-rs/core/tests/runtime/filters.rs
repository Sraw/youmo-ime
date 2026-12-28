// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Strokes and tones over a table's candidates and 笔画's: a character no pinyin was typed for goes by its readings.

use crate::small::*;
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{CANGJIE, ERBI, PINYIN, STROKE, WUBI_PINYIN, ZIRANMA};
use youmo_engine::runtime::keyboard::{LOOKUP, event, filter_key, pinyin_nine_key, stroke_key, syllable_key};
use youmo_engine::runtime::settings::TableSettings;
use youmo_engine::session::Snapshot;
use youmo_engine::stroke::{FilterAct, StrokeMode};

/// k starts seven codes, in this order; 吒 has no reading listed.
const CODES: &[(&str, &str)] = &[
    ("ka", "叫"),
    ("kb", "员"),
    ("kc", "行"),
    ("kd", "的"),
    ("ke", "长"),
    ("kf", "银行"),
    ("kghi", "好"),
    ("kgho", "吒"),
    ("mmmm", "叫"),
    ("mmmm", "员"),
    ("n", "你"),
];

const TYPED: [&str; 5] = [WUBI, CANGJIE, ZIRANMA, ERBI, WUBI_PINYIN];

fn world() -> World {
    let mut data = pinyin();
    for (c, readings) in [
        ('你', &[("ni", 3)][..]),
        ('好', &[("hao", 3), ("hao", 4)]),
        ('叫', &[("jiao", 4)]),
        ('员', &[("yuan", 2)]),
        ('行', &[("xing", 2), ("hang", 2)]),
        ('的', &[("de", 5), ("di", 2), ("di", 4)]),
        ('长', &[("chang", 2), ("zhang", 3)]),
        ('银', &[("yin", 2)]),
    ] {
        data = readings.iter().fold(data, |d, &(syllable, tone)| d.listed(c, syllable, tone));
    }
    let data = data.word("长", -3.0, "chang").read("长", "zhang", 0.0).word("行", -3.0, "hang");
    let mut w = World::of(data);
    let orders = [("你", "ps"), ("好", "zp"), ("叫", "sz"), ("员", "sz"), ("行", "pp"), ("的", "ps"), ("长", "ph")];
    w.put(files::STROKE_DATA, strokes(&[&orders[..], &[("银", "ph"), ("吒", "sz")]].concat()));
    for file in ["wbx.data", "cj.data", "zrm.data", "erbi.data"] {
        w.put_table(file, wubi(CODES));
    }
    let spelt = [("@chang", "长"), ("@zhang", "长"), ("@hang", "行"), ("@zhanghao", "长好"), ("@xingang", "行好")];
    w.put_table("wbpy.data", wubi_pinyin(&[CODES, &spelt].concat()));
    w
}

fn stroke(e: &mut Engines<'_>, im: &str, c: char) -> Snapshot {
    e.press(im, event::CHAR, stroke_key(c as u16))
}

fn tone(e: &mut Engines<'_>, im: &str, t: i32) -> Snapshot {
    e.press(im, event::CHAR, filter_key(FilterAct::Tone(t)))
}

// @Uat("TBL-141")
#[test]
fn strokes_and_tones_filter_every_tables_candidates_and_backspace_takes_the_last_first() {
    let w = world();
    for im in TYPED {
        w.run(|e| {
            let all = e.afresh(im, "k");
            assert_eq!(all.len(), 8, "{im} {all:?}");
            assert_eq!(text(&stroke(e, im, 'p').preedit).split(' ').next_back(), Some("丿"), "{im}");
            assert_eq!(e.listed(im), ["行", "的", "长", "银行"], "{im}");
            let s = tone(e, im, 4);
            assert!(s.commit.is_empty() && text(&s.preedit).ends_with("丿ˋ"), "{im}: {}", text(&s.preedit));
            assert_eq!(e.listed(im), ["的"], "{im}: the one left waits to be picked");
            e.press(im, event::BACKSPACE, 0);
            assert_eq!(e.listed(im), ["行", "的", "长", "银行"], "{im}");
            e.press(im, event::BACKSPACE, 0);
            assert_eq!(e.listed(im), all, "{im}");
            assert!(e.press(im, event::BACKSPACE, 0).preedit.is_empty(), "{im}");
        });
    }
}

// @Uat("TBL-142")
#[test]
fn a_character_goes_by_any_of_its_readings_a_neutral_one_by_every_tone_one_without_by_none() {
    let w = world();
    w.run(|e| {
        for (t, kept) in [
            (1, &["的"][..]),
            (2, &["员", "行", "的", "长", "银行"]),
            (3, &["的", "长", "好"]),
            (4, &["叫", "的", "好"]),
        ] {
            e.afresh(WUBI, "k");
            tone(e, WUBI, t);
            assert_eq!(e.listed(WUBI), kept, "{t}");
        }
    });
}

// @Uat("TBL-142")
#[test]
fn each_way_reads_a_tables_words_by_character() {
    let mut w = world();
    for (way, tones, kept) in [
        (StrokeMode::Head, &[4, 2][..], &["员", "行", "的", "长", "银行"][..]),
        (StrokeMode::PerChar, &[2, 2], &["银行", "员", "行", "的", "长"]),
        (StrokeMode::PerChar, &[2, 3], &["员", "行", "的", "长"]),
        (StrokeMode::Any, &[2, 2], &["银行"]),
    ] {
        w.settings.tone_mode = way;
        w.run(|e| {
            e.afresh(WUBI, "k");
            tones.iter().for_each(|&t| drop(tone(e, WUBI, t)));
            assert_eq!(e.listed(WUBI), kept, "{way:?} {tones:?}");
        });
    }
    w.settings.tone_mode = StrokeMode::default();
    for (way, drawn, kept) in [
        (StrokeMode::Head, "ph", &["长", "银行"][..]),
        (StrokeMode::PerChar, "pp", &["银行", "行", "的", "长"]),
        (StrokeMode::Any, "pp", &["行", "银行"]),
    ] {
        w.settings.stroke_mode = way;
        w.run(|e| {
            e.afresh(WUBI, "k");
            drawn.chars().for_each(|c| drop(stroke(e, WUBI, c)));
            assert_eq!(e.listed(WUBI), kept, "{way:?} {drawn}");
        });
    }
}

// @Uat("TBL-141")
#[test]
fn space_and_the_key_past_a_full_code_put_in_the_first_left() {
    let mut w = world();
    let types_on = TableSettings { auto_select: Some(false), ..TableSettings::default() };
    w.settings.tables = [("Wubi".to_string(), types_on)].into();
    w.run(|e| {
        assert_eq!(e.afresh(WUBI, "mmmm"), ["叫", "员"]);
        tone(e, WUBI, 2);
        let s = e.press(WUBI, event::CHAR, 'n' as i32);
        assert_eq!((text(&s.commit), text(&s.preedit)), ("员".into(), "n".into()));
        assert_eq!(e.listed(WUBI), ["你"], "the tone went with it");
        e.afresh(WUBI, "k");
        tone(e, WUBI, 4);
        stroke(e, WUBI, 'p');
        let s = e.press(WUBI, event::CHAR, ' ' as i32);
        assert_eq!((text(&s.commit), s.preedit.len()), ("的".into(), 0));
        // a letter more of the code goes on without them, as in pinyin
        e.afresh(WUBI, "kg");
        tone(e, WUBI, 3);
        assert_eq!(e.listed(WUBI), ["好"]);
        e.keys(WUBI, "h");
        assert_eq!(e.listed(WUBI), ["好", "吒"]);
    });
}

// @Uat("TBL-141")
#[test]
fn nothing_left_stays_typed_until_the_filter_is_taken_back() {
    let w = world();
    w.run(|e| {
        let all = e.afresh(WUBI, "kg");
        let s = tone(e, WUBI, 1);
        assert!(s.candidates.is_empty() && s.commit.is_empty() && !s.preedit.is_empty());
        assert!(stroke(e, WUBI, 'h').commit.is_empty());
        e.press(WUBI, event::BACKSPACE, 0);
        e.press(WUBI, event::BACKSPACE, 0);
        assert_eq!(e.listed(WUBI), all);
        // the bar's × too
        tone(e, WUBI, 1);
        e.press(WUBI, event::CHAR, filter_key(FilterAct::Clear));
        assert_eq!(e.listed(WUBI), all);
    });
}

// nothing left of a full code of two characters: the next code commits nothing until the filter is taken back
fn next_code_waits(filter: fn(&mut Engines, &str) -> Snapshot) {
    for auto_select in [true, false] {
        let mut w = world();
        let set = TableSettings { auto_select: Some(auto_select), ..TableSettings::default() };
        w.settings.tables = ["Wubi", "Cangjie", "Ziranma", "Erbi"].map(|t| (t.to_string(), set.clone())).into();
        w.run(|e| {
            for im in [WUBI, CANGJIE, ZIRANMA, ERBI] {
                let all = e.afresh(im, "mmmm");
                let left = filter(e, im);
                assert!(!all.is_empty() && left.candidates.is_empty(), "{im}");
                for _ in 0..2 {
                    let s = e.press(im, event::CHAR, 'n' as i32);
                    assert!(s.handled && s.commit.is_empty(), "{im} {auto_select}: {}", text(&s.commit));
                    assert_eq!(text(&s.preedit), text(&left.preedit), "{im}");
                }
                e.press(im, event::BACKSPACE, 0);
                assert_eq!(e.listed(im), all, "{im}");
                let s = e.press(im, event::CHAR, 'n' as i32);
                assert!(text(&s.commit).starts_with(&all[0]), "{im}: {}", text(&s.commit));
            }
        });
    }
}

// @Uat("TBL-141")
#[test]
fn the_next_code_commits_nothing_the_strokes_turned_away() {
    next_code_waits(|e, im| stroke(e, im, 'h'));
}

// @Uat("TBL-141")
#[test]
fn the_next_code_commits_nothing_the_tone_turned_away() {
    next_code_waits(|e, im| tone(e, im, 1));
}

// @Uat("TBL-142")
#[test]
fn a_reading_typed_is_the_one_a_tone_is_of() {
    let w = world();
    w.run(|e| {
        // 五笔拼音: spelt in pinyin, its entries go by that; a code's by the character
        for (spelt, t, kept) in [("chang", 2, true), ("chang", 3, false), ("zhang", 3, true), ("zhang", 2, false)] {
            e.afresh(WUBI_PINYIN, spelt);
            tone(e, WUBI_PINYIN, t);
            assert_eq!(e.listed(WUBI_PINYIN).contains(&"长".to_string()), kept, "{spelt} {t}");
        }
        // a word by its own syllables, by its characters' readings where its code parts in two ways
        for (spelt, word, t, kept) in
            [("zhangh", "长好", 3, true), ("zhangh", "长好", 2, false), ("xingan", "行好", 2, true)]
        {
            e.afresh(WUBI_PINYIN, spelt);
            tone(e, WUBI_PINYIN, t);
            assert_eq!(e.listed(WUBI_PINYIN).contains(&word.to_string()), kept, "{spelt} {t}");
        }
        // 五笔's z, and 自然码's 拼 on
        for (im, key) in [(WUBI, 'z' as i32), (ZIRANMA, LOOKUP)] {
            e.reset(im);
            e.press(im, event::CHAR, key);
            assert!(e.keys(im, "chang").candidates.iter().any(|c| text(c) == "长"), "{im}");
            for (t, kept) in [(2, true), (3, false)] {
                assert!(tone(e, im, t).commit.is_empty());
                assert_eq!(e.listed(im).contains(&"长".to_string()), kept, "{im} {t}");
                e.press(im, event::BACKSPACE, 0);
            }
        }
    });
}

// @Uat("TBL-143")
#[test]
fn strokes_typed_are_filtered_by_tones_alone() {
    let w = world();
    w.run(|e| {
        let all = e.afresh(STROKE, "p");
        for c in ["行", "的", "长"] {
            assert!(all.contains(&c.to_string()), "{all:?}");
        }
        let s = tone(e, STROKE, 3);
        assert!(s.commit.is_empty());
        let mut kept = e.listed(STROKE);
        kept.sort();
        assert_eq!(kept, ["你", "的", "长"]);
        e.press(STROKE, event::BACKSPACE, 0);
        assert_eq!(e.listed(STROKE), all);
        e.press(STROKE, event::CHAR, filter_key(FilterAct::Stroke('h' as u16)));
        assert_eq!(e.press(STROKE, event::BACKSPACE, 0).preedit.len(), 0, "no stroke to filter by was taken");
    });
}

#[test]
fn what_is_picked_under_a_filter_is_learned_as_ever() {
    let mut w = world();
    w.settings.tables =
        [("Wubi".to_string(), TableSettings { auto_select: Some(false), ..TableSettings::default() })].into();
    w.run(|e| {
        assert_eq!(e.afresh(WUBI, "mmmm"), ["叫", "员"]);
        for _ in 0..2 {
            e.afresh(WUBI, "mmmm");
            tone(e, WUBI, 2);
            assert_eq!(e.pick(WUBI, "员"), "员");
        }
        assert_eq!(e.afresh(WUBI, "mmmm"), ["员", "叫"]);
    });
}

// @Uat("PY-437")
#[test]
fn a_syllable_tapped_on_the_nine_keys_is_filtered_over_every_reading_of_its_keys() {
    let (words, tones) =
        ([("高", "gao"), ("搞", "gao"), ("吗", "ma")], [('高', "gao", 1), ('搞', "gao", 3), ('吗', "ma", 5)]);
    let data = words.iter().fold(pinyin(), |d, (w, r)| d.word(w, -3.0, r));
    let mut w = World::of(tones.iter().fold(data, |d, &(c, s, t)| d.tone(c, s, t)));
    w.put(files::STROKE_DATA, strokes(&[("你", "ps"), ("好", "zp"), ("高", "nh"), ("搞", "hz"), ("吗", "sz")]));
    w.run(|e| {
        for c in "6442662".bytes() {
            e.press(PINYIN, event::CHAR, pinyin_nine_key(u16::from(c)));
        }
        let tapped = e.press(PINYIN, event::TAP, 4);
        assert_eq!((text(&tapped.preedit).as_str(), tapped.syllable_listed), ("ni hao ma", 1));
        let mut all = e.listed(PINYIN);
        all.sort();
        assert_eq!(all, ["好", "搞", "高"]);
        stroke(e, PINYIN, 'n');
        assert_eq!(e.listed(PINYIN), ["高"]);
        // a second stroke goes on from the first, a second tone is instead of it
        assert_eq!(
            (text(&stroke(e, PINYIN, 'h').preedit).as_str(), e.listed(PINYIN)),
            ("ni hao ma 丶一", vec!["高".into()])
        );
        e.press(PINYIN, event::BACKSPACE, 0);
        e.press(PINYIN, event::BACKSPACE, 0);
        tone(e, PINYIN, 1);
        assert_eq!(e.listed(PINYIN), ["高"]);
        let filtered = tone(e, PINYIN, 3);
        let mut third = e.listed(PINYIN);
        third.sort();
        assert_eq!(third, ["好", "搞"]);
        // its own reading at the left: still those of the third tone
        let own = e.press(PINYIN, event::CHAR, syllable_key(0, filtered.syllables_id) as i32);
        assert_eq!((e.listed(PINYIN), own.syllable_listed), (vec!["好".to_string()], 1));
        assert!(text(&own.preedit).starts_with("ni hao ma "), "{}", text(&own.preedit));
        e.press(PINYIN, event::BACKSPACE, 0);
        e.press(PINYIN, event::CURSOR, 9);
        e.press(PINYIN, event::TAP, 4);
        stroke(e, PINYIN, 'h');
        let picked = e.press(PINYIN, event::PICK, 0);
        assert_eq!((text(&picked.preedit).as_str(), picked.syllable_listed), ("ni 搞 ma", -1));
        assert_eq!(text(&e.press(PINYIN, event::BACKSPACE, 0).preedit), "ni hao ma");
    });
}

// @Uat("T9-121")
#[test]
fn a_reading_given_back_is_filtered_over_every_reading_again() {
    let (words, tones) =
        ([("高", "gao"), ("搞", "gao"), ("吗", "ma")], [('高', "gao", 1), ('搞', "gao", 3), ('吗', "ma", 5)]);
    let data = words.iter().fold(pinyin(), |d, (w, r)| d.word(w, -3.0, r));
    let mut w = World::of(tones.iter().fold(data, |d, &(c, s, t)| d.tone(c, s, t)));
    w.put(files::STROKE_DATA, strokes(&[("你", "ps"), ("好", "zp"), ("高", "nh"), ("搞", "hz"), ("吗", "sz")]));
    w.run(|e| {
        for c in "6442662".bytes() {
            e.press(PINYIN, event::CHAR, pinyin_nine_key(u16::from(c)));
        }
        let tapped = e.press(PINYIN, event::TAP, 4);
        let gao = tapped.syllables.iter().position(|s| text(s) == "gao").expect("gao") as i32;
        e.press(PINYIN, event::CHAR, syllable_key(gao, tapped.syllables_id) as i32);
        // tapped, it has the one reading's alone, and a stroke is taken back before the reading
        e.press(PINYIN, event::TAP, 7);
        e.press(PINYIN, event::TAP, 4);
        assert_eq!(tone_and_all(e), (vec!["搞".to_string()], vec!["搞".into(), "高".into()]));
        e.press(PINYIN, event::CURSOR, 7);
        assert_eq!(text(&e.press(PINYIN, event::BACKSPACE, 0).preedit), "ni hao ma");
        e.press(PINYIN, event::TAP, 4);
        assert_eq!(tone_and_all(e), (vec!["好".to_string(), "搞".into()], vec!["好".into(), "搞".into(), "高".into()]));
        stroke(e, PINYIN, 'n');
        assert_eq!(e.listed(PINYIN), ["高"]);
    });
}

// what is listed under the third tone, and with that taken back
fn tone_and_all(e: &mut Engines<'_>) -> (Vec<String>, Vec<String>) {
    tone(e, PINYIN, 3);
    let mut third = e.listed(PINYIN);
    e.press(PINYIN, event::BACKSPACE, 0);
    let mut all = e.listed(PINYIN);
    third.sort();
    all.sort();
    (third, all)
}
