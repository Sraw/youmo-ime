//! Backspace top, animated picture, letter case rule, zhuyin groups.
mod common;
use common::*;
use std::collections::BTreeSet;
use youmo_scene::engine::env::{Input, LetterCase, Shift, letter_case};
use youmo_scene::scene::{Op, States};
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::writer;

// 展开候选's ⌫ goes where the keyboard it opens over has its own (the symbols' panel has no ⌄)
const TYPING: [&str; 9] = ["qwerty", "nine", "k14", "k18", "luan17", "zhuyin", "zhuyin-nine", "stroke", "number"];

// @Uat("KB-132", "KB-137", "KB-133")
#[test]
fn the_boards_of_backspace_on_top_are_the_nine_keys_the_strokes_and_the_numbers_in_every_form() {
    for (name, form) in forms::all() {
        let top: Vec<&str> =
            TYPING.into_iter().filter(|b| forms::scene(b, &forms::env(b, &form)).backspace_on_top()).collect();
        assert_eq!(vec!["nine", "zhuyin-nine", "stroke", "number"], top, "{name}");
    }
}

#[test]
fn a_board_of_no_backspace_has_it_nowhere_on_top() {
    assert!(!forms::scene("number-row", &forms::env("number-row", &forms::block())).backspace_on_top());
}

// @Uat("KB-132")
#[test]
fn the_column_has_backspace_first_over_such_a_board_the_others_in_their_order_below() {
    for (name, form) in forms::all() {
        let order = |top: bool| {
            let mut env = forms::env("expanded-side", &form);
            env.input = Input { under_backspace_on_top: top, ..env.input.clone() };
            let mut keys = forms::scene("expanded-side", &env).keys;
            keys.sort_by(|a, b| a.bounds.top.total_cmp(&b.bounds.top));
            keys.into_iter().map(|k| k.id).collect::<Vec<_>>()
        };
        assert_eq!(vec!["page-up", "page-down", "backspace", "enter"], order(false), "{name}");
        assert_eq!(vec!["backspace", "page-up", "page-down", "enter"], order(true), "{name}");
    }
}

// 060-render-p3 A4: an animated picture read, written back; its blur warned of (not drawn), none without it
fn with(attrs: &str) -> String {
    material_light_source().replace(
        "</colors>",
        &format!(
            "</colors>\n<picture src=\"bg.webp\" {attrs}><cut orientation=\"portrait\" file=\"p.png\"/></picture>"
        ),
    )
}

fn animated(s: &str) -> bool {
    ok(theme_plain(s)).picture.expect("a picture").animated
}

#[test]
fn an_animated_picture_reads() {
    let read = ok(theme_plain(&with("animated=\"true\" brightness=\"80%\"")));
    assert!(read.picture.as_ref().unwrap().animated);
    assert!(warnings(&with("animated=\"true\"")).is_empty());
    assert!(!animated(&with("animated=\"false\"")));
    assert!(!animated(&with("")));
    let w = warnings(&with("animated=\"true\" blur=\"4dp\""));
    assert_eq!(1, w.len());
    assert!(w[0].contains("not blurred"), "{w:?}");
    assert!(warnings(&with("blur=\"4dp\"")).is_empty());
    assert!(animated(&writer::write(&read).unwrap()));
}

// over an animated picture a key showing it is see-through: its blur not drawn, never lighter than the board
#[test]
fn a_keys_picture_over_an_animated_one_is_warned_of() {
    let keys = |fill: &str, animated: bool| {
        warnings(&with(&format!("animated=\"{animated}\" brightness=\"60%\"")).replacen(
            "<style ",
            &format!("<style select=\"key\" fill=\"{fill}\"/>\n<style "),
            1,
        ))
    };
    let one = |w: Vec<String>, what: &str| {
        assert_eq!(1, w.len(), "{w:?}");
        assert!(w[0].contains(what), "{w:?}");
    };
    one(keys("picture(4dp, 50%)", true), "blur");
    one(keys("picture(0dp, 90%)", true), "no lighter");
    assert!(keys("picture(0dp, 50%)", true).is_empty());
    assert!(keys("picture(4dp, 90%)", false).is_empty());
}

const CASES: [LetterCase; 3] = [LetterCase::Lower, LetterCase::Shift, LetterCase::Upper];
const SHIFTS: [Shift; 3] = [Shift::None, Shift::Once, Shift::Lock];

#[test]
fn english_always_follows_shift() {
    for c in CASES {
        assert_eq!(LetterCase::Shift, letter_case::for_ime(c, true));
        assert_eq!(c, letter_case::for_ime(c, false));
    }
}

#[test]
fn always_lower_even_with_shift_on() {
    for s in SHIFTS {
        assert!(!letter_case::upper(LetterCase::Lower, s, false, false));
        assert!(!letter_case::upper(LetterCase::Lower, s, true, true));
    }
}

#[test]
fn always_upper_even_with_shift_off() {
    for s in SHIFTS {
        assert!(letter_case::upper(LetterCase::Upper, s, false, false));
    }
}

#[test]
fn following_shift() {
    assert!(!letter_case::upper(LetterCase::Shift, Shift::None, false, false));
    assert!(letter_case::upper(LetterCase::Shift, Shift::Once, false, false));
    assert!(letter_case::upper(LetterCase::Shift, Shift::Lock, false, false));
    // no Shift to follow (九键, 14/18 键 pinyin): capitals, as ever; the hidden keep-uppercase too
    assert!(letter_case::upper(LetterCase::Shift, Shift::None, true, false));
    assert!(letter_case::upper(LetterCase::Shift, Shift::None, false, true));
}

#[test]
fn shown_keeps_semicolon() {
    assert_eq!("L;", letter_case::shown("l;", true));
    assert_eq!("qw", letter_case::shown("QW", false));
}

// The zhuyin boards' key classes: a theme colours one group of symbols with one rule, as `zhuyin/<any>.initial`.
const INITIALS: &str = "ㄅㄆㄇㄈㄉㄊㄋㄌㄍㄎㄏㄐㄑㄒㄓㄔㄕㄖㄗㄘㄙ";
const MEDIALS: &str = "ㄧㄨㄩ";
const FINALS: &str = "ㄚㄛㄜㄝㄞㄟㄠㄡㄢㄣㄤㄥㄦ";
const TONES: &str = "ˇˋˊ˙";

// the keys whose resting face is #123456
fn marked(board: &str, select: &str) -> BTreeSet<String> {
    let mark = Argb(0xff123456_u32 as i32);
    let t = theme(&[&format!("<style select=\"{select}\" fill=\"#123456\"/>")]);
    let scene = forms::scene_in(board, &forms::env(board, &forms::block()), &t);
    scene
        .keys
        .into_iter()
        .filter(|k| k.faces[&States::new()].iter().any(|o| matches!(o, Op::Fill { color, .. } if *color == mark)))
        .map(|k| k.id)
        .collect()
}

// the full board's keys by what their label is, not by their class
fn labelled(board: &str, symbols: &str) -> BTreeSet<String> {
    forms::scene(board, &forms::env(board, &forms::block()))
        .keys
        .into_iter()
        .filter(|k| k.label.as_ref().is_some_and(|l| l.chars().count() == 1 && symbols.contains(l.as_str())))
        .map(|k| k.id)
        .collect()
}

fn ids(s: &[&str]) -> BTreeSet<String> {
    s.iter().map(|x| x.to_string()).collect()
}

// @Uat("ST-260")
#[test]
fn each_class_of_the_full_board_is_its_group_alone() {
    let groups = [("initial", INITIALS), ("medial", MEDIALS), ("final", FINALS), ("tone", TONES)];
    for (group, symbols) in groups {
        let keys = labelled("zhuyin", symbols);
        assert_eq!(symbols.chars().count(), keys.len(), "{group}");
        assert_eq!(keys, marked("zhuyin", &format!("zhuyin/*.{group}")), "{group}");
    }
    let all: usize = groups.iter().map(|(g, _)| marked("zhuyin", &format!("key.{g}")).len()).sum();
    assert_eq!(41, all, "every symbol key in one group");
}

// @Uat("ST-260")
#[test]
fn the_nine_keys_tones_are_a_class_their_mixed_groups_none() {
    assert_eq!(ids(&["r1c1", "r2c1", "r3c1", "r4c1"]), marked("zhuyin-nine", "zhuyin-nine/*.tone"));
    for group in ["initial", "medial", "final"] {
        assert!(marked("zhuyin-nine", &format!("zhuyin-nine/*.{group}")).is_empty(), "{group}");
    }
    // the classes are the zhuyin boards' alone
    assert!(marked("qwerty", "key.initial").is_empty());
}
