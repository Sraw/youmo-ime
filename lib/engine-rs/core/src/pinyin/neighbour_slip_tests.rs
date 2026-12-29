// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A key tapped towards the one beside it, on every keyboard: which syllables are read through the slip, and at
//! what cost.

use super::keys::boxes::{qwerty, tap, touches_at};
use super::shuangpin::tests::slips_of;
use super::*;
use std::collections::HashMap;

type Rows = Vec<(Vec<u16>, f32, f32)>;

const NAN: f32 = f32::NAN;
// 双拼's schemes of the cases, and 微软, which has no 14 keys
const SCHEMES: [&str; 3] = ["XIAOHE", "ZIRANMA", "MICROSOFT"];

fn scheme(name: &str) -> &'static ShuangpinScheme {
    ShuangpinScheme::named(name).unwrap()
}

// [text]'s letters as [l]'s keys; a blank is left out
fn on(l: &NineKeyLetters, text: &str) -> Vec<u16> {
    text.encode_utf16().filter(|&c| c != b' ' as u16).map(|c| l.key(c)).collect()
}

fn nine() -> Rows {
    let row = |t: &str, offset| (t.encode_utf16().collect(), offset, 2.2);
    vec![row("23", 3.8), row("456", 1.6), row("789", 1.6)]
}

fn g14() -> Rows {
    let row = |t, offset| (on(NineKeyLetters::g14(), t), offset, 2.0);
    vec![row("qetuo", 0.0), row("adgjl", 0.0), row("zcbm", 1.0)]
}

fn g18() -> Rows {
    let row = |t, offset, n: f32| (on(NineKeyLetters::g18(), t), offset, 10.0 / n);
    vec![row("qwryuip", 0.0, 7.0), row("asfhjl", 0.0, 6.0), row("zxvbm", (10.0 - 50.0 / 7.0) / 2.0, 7.0)]
}

// 双拼's nine keys: the digits' places, each its code
fn nine_sp() -> Rows {
    let code = |c: u16| NineKeyLetters::nine_sp().key(b"adgjmptw"[(c - b'2' as u16) as usize] as u16);
    nine().into_iter().map(|(keys, offset, w)| (keys.into_iter().map(code).collect(), offset, w)).collect()
}

fn dachen() -> Rows {
    let row = |t: &str, w| {
        let key = |c| ZhuyinKeys::symbol_code(c).unwrap_or(b' ' as u16);
        (t.encode_utf16().map(key).collect(), 0.0, w)
    };
    vec![
        row("ㄅㄉˇˋㄓˊ˙ㄚㄞㄢㄦ", 10.0 / 11.0),
        row("ㄆㄊㄍㄐㄔㄗㄧㄛㄟㄣ", 1.0),
        row("ㄇㄋㄎㄑㄕㄘㄨㄜㄠㄤ", 1.0),
        row("ㄈㄌㄏㄒㄖㄙㄩㄝㄡㄥ", 0.85),
    ]
}

fn zhuyin_nine() -> Rows {
    [0..3, 3..6, 6..9, 9..11].map(|g| (g.map(ZhuyinKeys::group_code).collect(), 1.4, 2.4)).into()
}

// zhuyin's keyboards have five rows in the height of the others' four
fn low(touch: Touch) -> Touch {
    Touch { height_dp: touch.height_dp * 0.8, ..touch }
}

fn read(s: &dyn Segmenter, typed: &[u16], taps: Option<&[f32]>, at: usize, touch: Touch) -> SyllableGraph {
    s.segment_touched(typed, taps, Some(&touches_at(typed.len(), at, touch)))
}

fn any_slip(g: &SyllableGraph) -> bool {
    (0..g.edge_count()).any(|e| g.is_slip(e))
}

// how far each reading from [at] to [to], slip or not, goes against where the taps fell
fn against_of(g: &SyllableGraph, at: usize, to: usize) -> HashMap<String, f32> {
    let mut out = HashMap::new();
    for e in g.edges(at).filter(|&e| g.to(e) == to) {
        for (i, &s) in g.matches(e).syllables.iter().enumerate() {
            out.insert(syllables().spelling(s).to_string(), g.against(e, i));
        }
    }
    out
}

fn q(c: u8, dx: f32, dy: f32) -> Touch {
    tap(&qwerty(), c as u16, dx, dy)
}

fn u(t: &str) -> Vec<u16> {
    t.encode_utf16().collect()
}

// @Uat("PY-137")
#[test]
fn full_pinyin_reads_a_key_as_the_one_it_was_tapped_towards() {
    let s = PinyinSegmenter::with(&[], true, true);
    let hao = |s: &PinyinSegmenter, dx: f32| {
        slips_of(&read(s, &u("nihso"), None, 3, q(b's', dx, 0.0)), 2, 5).get("hao").copied()
    };
    assert!(hao(&s, -0.45).is_some());
    // tapped toward d it is no hao, though as typed hso spells nothing
    assert!(hao(&s, 0.45).is_none());
    // in the middle it is past 全拼's floor, the loosest that turns no on-target sentence wrong
    assert!(hao(&s, 0.0).is_none());
    let loose = PinyinSegmenter::with(&[], true, true).with_slip_cost(SlipCost::default());
    let middle = hao(&loose, 0.0).unwrap();
    assert!((-4.0..-3.0).contains(&middle), "{middle}");
}

// @Uat("PY-137")
#[test]
fn a_legal_slip_is_read_only_near_the_key_meant() {
    let tade = |s: &PinyinSegmenter, dx: f32| read(s, &u("tade"), None, 0, q(b't', dx, 0.0));
    // 全拼 reads none: a legal slip costs 2 more, past its floor wherever the tap fell
    let full = PinyinSegmenter::with(&[], true, true);
    assert!(!any_slip(&tade(&full, 0.49)));
    let loose = PinyinSegmenter::with(&[], true, true).with_slip_cost(SlipCost::default());
    assert!(!any_slip(&tade(&loose, 0.0)));
    let near = slips_of(&tade(&loose, 0.35), 0, 2);
    assert!(near["ya"] < -2.0 && near.len() == 1, "{near:?}");
}

// @Uat("SP-38", "SP-39", "SP-40")
#[test]
fn a_slip_costs_by_how_far_the_tap_is_from_the_key_meant() {
    let cost = |dx: f32, dy: f32, to: u8, legal: bool| {
        let g = q(b'g', dx, dy);
        SlipCost::default().of(&g, g.near(to as u16).unwrap(), legal)
    };
    // in the middle the key next to it costs more than the floor lets through; at its edge, little
    assert!((-4.0..-3.0).contains(&cost(0.0, 0.0, b'h', false)));
    assert!(cost(0.45, 0.0, b'h', false) > -0.5);
    assert!(cost(0.0, 0.0, b'h', true).is_nan());
    assert!((cost(0.45, 0.0, b'h', false) - 2.0 - cost(0.45, 0.0, b'h', true)).abs() < 1e-4);
    // a key above or below, a key height away, is read only near that edge
    assert!(cost(0.0, 0.0, b't', false).is_nan());
    assert!(!cost(-0.2, -0.45, b't', false).is_nan());
    // and never likelier than the key hit
    assert_eq!(cost(0.9, 0.0, b'h', false), 0.0);
}

// @Uat("PY-138", "SP-41")
#[test]
fn consonants_alone_read_as_typed_where_tapped_in_the_middle() {
    let s = PinyinSegmenter::with(&[], true, true);
    // 你看完了: kw is 简拼, no ke where k and w were tapped in the middle
    let touches: Vec<Option<Touch>> = b"nikwl".iter().map(|&c| Some(q(c, 0.0, 0.0))).collect();
    assert!(slips_of(&s.segment_touched(&u("nikwl"), None, Some(&touches)), 2, 4).is_empty());
    // with no place, every slip but for consonants alone: nihso is nihao, kw is no ke
    assert!(slips_of(&s.segment("nihso"), 2, 5).contains_key("hao"));
    assert!(slips_of(&s.segment("nikwl"), 2, 4).is_empty());
}

// @Uat("PY-139")
#[test]
fn with_no_place_a_legal_slip_is_not_read() {
    let s = PinyinSegmenter::with(&[], true, true);
    assert!(!any_slip(&s.segment("ta")));
    // not at the end, where a syllable still growing reads no slip anyway: ta spells, so no ya nor ra
    assert!(slips_of(&s.segment("tade"), 0, 2).is_empty());
    assert_eq!(slips_of(&s.segment("nihap"), 2, 5)["hao"], -2.0);
}

// @Uat("ST-136", "T9-66")
#[test]
fn the_nine_keys_read_a_digit_as_the_one_it_was_tapped_towards() {
    let s = T9Segmenter::new(&[], false, NineKeyLetters::standard(), true);
    // 99 spells nothing; the second 9 tapped near 6 above it is 96: wo, yo
    let at = |dy| slips_of(&read(&s, &u("99"), None, 1, tap(&nine(), b'9' as u16, 0.0, dy)), 0, 2);
    assert!(at(-0.4).contains_key("wo"));
    assert!(at(0.0).is_empty());
    assert!(!any_slip(&s.segment("99")));
}

// @Uat("PY-141")
#[test]
fn the_fourteen_keys_read_a_key_as_the_one_next_to_it_and_weigh_its_letters() {
    let l = NineKeyLetters::g14();
    let s = T9Segmenter::new(&[], false, l, true);
    let (typed, b) = (on(l, "beb"), l.key(b'b' as u16));
    let taps = [0.95, NAN, NAN];
    // BN tapped at its right edge, toward M: men, though ben spells as typed
    assert!(slips_of(&read(&s, &typed, Some(&taps), 0, tap(&g14(), b, 0.45, 0.0)), 0, 3).contains_key("men"));
    assert!(!any_slip(&read(&s, &typed, Some(&taps), 0, tap(&g14(), b, 0.0, 0.0))));
}

// @Uat("PY-142")
#[test]
fn the_eighteen_keys_read_a_key_as_the_one_next_to_it() {
    let l = NineKeyLetters::g18();
    let s = T9Segmenter::new(&[], false, l, true);
    let (typed, b) = (on(l, "beb"), l.key(b'b' as u16));
    assert!(slips_of(&read(&s, &typed, None, 0, tap(&g18(), b, 0.45, 0.0)), 0, 3).contains_key("men"));
    assert!(!any_slip(&read(&s, &typed, None, 0, tap(&g18(), b, 0.0, 0.0))));
    // FG is wider than RT above it
    let fg = tap(&g18(), l.key(b'f' as u16), -0.45, 0.0);
    assert!((fg.near(l.key(b'r' as u16)).unwrap().nw - 6.0 / 7.0).abs() < 0.01);
    assert!(slips_of(&read(&s, &on(l, "fa"), None, 0, fg), 0, 2).contains_key("sa"));
}

// FG tapped toward SD is put onto SD's right edge: sa goes nearly a whole against s, da none
// @Uat("PY-152")
#[test]
fn the_eighteen_keys_weigh_the_letters_of_the_key_slipped_to_by_where_the_tap_fell() {
    let l = NineKeyLetters::g18();
    let s = T9Segmenter::new(&[], false, l, true);
    let against = |taps: Option<&[f32]>| {
        against_of(&read(&s, &on(l, "fa"), taps, 0, tap(&g18(), l.key(b'f' as u16), -0.45, 0.0)), 0, 2)
    };
    let placed = against(Some(&[0.05, NAN]));
    assert!(placed["sa"] > 0.8, "{placed:?}");
    for (syllable, cost) in [("da", 0.0), ("fa", 0.0), ("ga", 0.9)] {
        assert!((placed[syllable] - cost).abs() < 1e-4, "{syllable} {placed:?}");
    }
    let none = against(None);
    assert!(["sa", "da", "fa", "ga"].iter().all(|&s| none[s] == 0.0), "{none:?}");
}

// each slip reads the letter of the key slipped to nearest the tap, the other well against it
fn prefers(l: &NineKeyLetters, board: &Rows, typed: &str, at: usize, (dx, dy): (f32, f32), near: &str, far: &str) {
    let s = T9Segmenter::new(&[], false, l, true);
    let keys = on(l, typed);
    let mut taps = [0.5; 2];
    taps[at] = 0.5 + dx;
    let against = against_of(&read(&s, &keys, Some(&taps), at, tap(board, keys[at], dx, dy)), 0, 2);
    assert!(against[near].abs() < 1e-4 && against[far] > 0.3, "{typed} {dx} {dy}: {near} over {far} in {against:?}");
}

// @Uat("PY-152")
#[test]
fn a_slip_reads_the_half_of_the_key_slipped_to_nearest_the_tap() {
    let (right, left) = ((0.45, 0.0), (-0.45, 0.0));
    for (typed, at, towards, near, far) in [
        // UI by its I, toward OP: o, not p; by its U, toward TY: y, not t
        ("uu", 0, right, "ou", "pu"),
        ("uu", 0, left, "yu", "tu"),
        // OP by its O, toward UI: i, not u; TY by its Y, toward UI: u, not i
        ("jo", 1, left, "ji", "ju"),
        ("jo", 1, left, "ji", "ku"),
        ("jt", 1, right, "ju", "ji"),
        ("lu", 0, left, "ku", "ju"),
    ] {
        prefers(NineKeyLetters::g14(), &g14(), typed, at, towards, near, far);
    }
    for (typed, at, towards, near, far) in [
        // RT by its R, toward WE: e, not w; WE by its E, toward RT: r, not t; SD by its D, toward FG: f, not g
        ("ri", 0, left, "ei", "wo"),
        ("wu", 0, right, "ru", "tu"),
        ("su", 0, right, "fu", "gu"),
        // from keys of one letter: P by its left, toward IO, o, not i; U by its right, toward IO, i, not o
        ("yp", 1, left, "yo", "yi"),
        ("pu", 1, right, "pi", "po"),
    ] {
        prefers(NineKeyLetters::g18(), &g18(), typed, at, towards, near, far);
    }
}

// @Uat("PY-152", "PY-142")
#[test]
fn a_slip_up_or_down_goes_by_where_across_the_key_the_tap_fell() {
    let l = NineKeyLetters::g14();
    // UI tapped at its bottom, onto JK right under it: by its right, k; by its left, j; in the middle neither
    prefers(l, &g14(), "uu", 0, (0.3, 0.45), "ku", "ju");
    prefers(l, &g14(), "uu", 0, (-0.3, 0.45), "ju", "ku");
    let s = T9Segmenter::new(&[], false, l, true);
    let keys = on(l, "uu");
    let middle = against_of(&read(&s, &keys, Some(&[0.5, 0.5]), 0, tap(&g14(), keys[0], 0.0, 0.45)), 0, 2);
    assert!(middle["ju"].abs() < 1e-4 && middle["ku"].abs() < 1e-4, "{middle:?}");
    // 18 keys: JK tapped at its top, under IO (the rows' keys of other widths): over O, o; over I, i
    prefers(NineKeyLetters::g18(), &g18(), "yj", 1, (0.4, -0.45), "yo", "yi");
    prefers(NineKeyLetters::g18(), &g18(), "yj", 1, (-0.05, -0.45), "yi", "yo");
}

// a one-letter key's place puts a slip onto the near half of the key beside; its own place weighs nothing
// @Uat("PY-152")
#[test]
fn a_key_of_one_letter_has_its_place_for_a_slip_from_it_alone() {
    let l = NineKeyLetters::g18();
    let s = T9Segmenter::new(&[], false, l, true);
    let a = tap(&g18(), l.key(b'a' as u16), 0.45, 0.0);
    let slipped = against_of(&read(&s, &on(l, "aa"), Some(&[0.95, 0.5]), 0, a), 0, 2);
    assert!(slipped["da"] > 0.8 && slipped["sa"].abs() < 1e-4, "{slipped:?}");
    let own = against_of(&s.segment_touched(&on(l, "la"), Some(&[1.0, 0.5]), None), 0, 2);
    assert!(own["la"].abs() < 1e-4, "{own:?}");
}

// @Uat("SP-38")
#[test]
fn shuangpin_reads_two_keys_with_one_slipped_where_tapped() {
    let s = |neighbours| ShuangpinSegmenter::new(scheme("XIAOHE"), &[], true, true).with_neighbours(neighbours);
    let ta = u("ta");
    assert!(slips_of(&read(&s(true), &ta, None, 0, q(b't', 0.35, 0.0)), 0, 2).contains_key("ya"));
    assert!(!any_slip(&read(&s(true), &ta, None, 0, q(b't', 0.0, 0.0))));
    assert!(!any_slip(&s(true).segment("ta")));
    assert!(!any_slip(&read(&s(false), &ta, None, 0, q(b't', 0.35, 0.0))));
}

// q is iu, s is ong in each scheme
// @Uat("SP-39", "SP-40", "SP-38")
#[test]
fn each_shuangpin_scheme_reads_the_key_tapped_towards() {
    for name in SCHEMES {
        let s = ShuangpinSegmenter::new(scheme(name), &[], true, true).with_neighbours(true);
        for (typed, c, dx, dy) in [("tq", b'q', 0.1, 0.42), ("ts", b's', -0.4, 0.0)] {
            let towards = read(&s, &u(typed), None, 1, q(c, dx, dy));
            assert!(slips_of(&towards, 0, 2).contains_key("ta"), "{name} {typed}");
            assert!(!any_slip(&read(&s, &u(typed), None, 1, q(c, 0.0, 0.0))), "{name} {typed}");
        }
    }
}

// @Uat("SP-48", "SP-49")
#[test]
fn shuangpins_eighteen_and_fourteen_keys_read_a_group_as_the_one_next_to_it() {
    for (l, board) in [(NineKeyLetters::g18(), g18()), (NineKeyLetters::g14(), g14())] {
        for name in &SCHEMES[..if l == NineKeyLetters::g18() { 3 } else { 2 }] {
            let what = format!("{name} {}", l.tag());
            let s = |neighbours| GroupedShuangpinSegmenter::new(scheme(name), l, &[], true).with_neighbours(neighbours);
            let typed = on(l, "bf");
            let b = |dx| tap(&board, l.key(b'b' as u16), dx, 0.0);
            assert!(slips_of(&read(&s(true), &typed, None, 0, b(0.45)), 0, 2).contains_key("men"), "{what}");
            assert!(!any_slip(&read(&s(true), &typed, None, 0, b(0.0))), "{what}");
            assert!(!any_slip(&s(true).segment_touched(&typed, None, None)), "{what}");
            assert!(!any_slip(&read(&s(false), &typed, None, 0, b(0.45))), "{what}");
        }
    }
}

// no slip costing under -3, as on pinyin's nine keys: in from the edge by a seventh of the key (-0.35) is past it
// @Uat("SP-50")
#[test]
fn shuangpins_nine_keys_read_a_digit_as_the_one_it_was_tapped_towards() {
    let l = NineKeyLetters::nine_sp();
    let s = GroupedShuangpinSegmenter::new(scheme("XIAOHE"), l, &[], true).with_neighbours(true);
    let typed = on(l, "ww");
    let at = |dy| read(&s, &typed, None, 1, tap(&nine_sp(), l.key(b'w' as u16), 0.0, dy));
    assert!(slips_of(&at(-0.45), 0, 2).contains_key("wo"));
    assert!(!slips_of(&at(-0.35), 0, 2).contains_key("wo"));
    assert!(!any_slip(&at(0.0)));
    assert!(!any_slip(&s.segment_touched(&typed, None, None)));
}

const ALL: Corrections = Corrections { twice: true, missed: true, swapped: true };

fn by_hand(s: &dyn Segmenter, typed: &[u16], by_hand: &[bool]) -> SyllableGraph {
    s.segment_typed(typed, &Typed { by_hand: Some(by_hand), ..Typed::default() })
}

// @Uat("SP-127")
#[test]
fn shuangpin_keys_pressed_twice_left_out_and_swapped_are_read_as_meant() {
    let xiaohe = scheme("XIAOHE");
    let own = seventeen();
    type Reading<'a> = Box<dyn Fn(Corrections) -> Box<dyn Segmenter + 'a> + 'a>;
    type Keys<'a> = Box<dyn Fn(&str) -> Vec<u16> + 'a>;
    let mut boards: Vec<(Reading, Keys)> = vec![(
        Box::new(move |c| Box::new(ShuangpinSegmenter::new(xiaohe, &[], true, true).with_corrections(c))),
        Box::new(u),
    )];
    for l in [NineKeyLetters::g18(), NineKeyLetters::g14(), NineKeyLetters::nine_sp(), &own.letters] {
        boards.push((
            Box::new(move |c| Box::new(GroupedShuangpinSegmenter::new(xiaohe, l, &[], true).with_corrections(c))),
            Box::new(move |t| on(l, t)),
        ));
    }
    for (segmenter, keys) in &boards {
        let hao = syllables().id("hao");
        let twice = Corrections { twice: true, ..Corrections::default() };
        let missed = Corrections { missed: true, ..Corrections::default() };
        let swapped = Corrections { swapped: true, ..Corrections::default() };
        // hao after ni, its keys other than as meant
        for (typed, to, one, meant) in [
            ("nihhcni", 5, twice, vec![(3, "")]),
            ("nihccni", 5, twice, vec![(4, "")]),
            ("nihni", 3, missed, vec![(2, "hc")]),
            ("nicni", 3, missed, vec![(2, "hc")]),
            ("nichni", 4, swapped, vec![(2, "h"), (3, "c")]),
        ] {
            let typed = keys(typed);
            let hand = vec![true; typed.len()];
            let read = |c: Corrections, hand: &[bool]| {
                let g = by_hand(&*segmenter(c), &typed, hand);
                let e = g.edges(2).find(|&e| g.to(e) == to && g.fix(e, hao).is_some());
                e.map(|e| g.meant(e, hao))
            };
            let meant = meant.into_iter().map(|(at, k)| (at, keys(k))).collect();
            for on in [one, ALL] {
                assert_eq!(read(on, &hand).as_ref(), Some(&meant), "{typed:x?}");
                // a key not typed by hand
                for i in 2..to {
                    let glided: Vec<bool> = (0..typed.len()).map(|k| k != i).collect();
                    assert_eq!(read(on, &glided), None, "{typed:x?} {i}");
                }
            }
            let off = Corrections { twice: !one.twice, missed: !one.missed, swapped: !one.swapped };
            assert_eq!(read(off, &hand), None, "{typed:x?}");
            assert!(!any_slip(&segmenter(ALL).segment_touched(&typed, None, None)));
        }
        // only after whole pairs, and the syllable still being typed is not one short
        for (typed, from) in [("nhihcc", 3), ("nih", 2)] {
            let typed = keys(typed);
            let g = by_hand(&*segmenter(ALL), &typed, &vec![true; typed.len()]);
            assert!(g.edges(from).all(|e| g.fix(e, hao).is_none()), "{typed:x?}");
        }
        // a syllable of one key twice, and two alike, are read as typed too
        for typed in ["aa", "dada", "uuuu"] {
            let typed = keys(typed);
            let g = by_hand(&*segmenter(ALL), &typed, &vec![true; typed.len()]);
            let whole = |at: usize| g.edges(at).any(|e| g.to(e) == at + 2 && !g.is_slip(e));
            assert!((0..typed.len()).step_by(2).all(whole), "{typed:x?}");
        }
    }
}

// @Uat("PY-150")
#[test]
fn dachen_reads_a_symbol_as_the_one_next_to_it() {
    let s = |neighbours| T9Segmenter::new(&[], false, ZhuyinKeys::dachen(), neighbours);
    let code = |c: char| ZhuyinKeys::symbol_code(c as u16).unwrap();
    let at = |c: char, dx| low(tap(&dachen(), code(c), dx, 0.0));
    let typed = [code('ㄈ'), code('ㄧ')];
    assert!(slips_of(&read(&s(true), &typed, None, 0, at('ㄈ', 0.45)), 0, 2).contains_key("li"));
    assert!(!any_slip(&read(&s(true), &typed, None, 0, at('ㄈ', 0.0))));
    assert!(!any_slip(&s(true).segment_touched(&typed, None, None)));
    assert!(!any_slip(&read(&s(false), &typed, None, 0, at('ㄈ', 0.45))));
    // ㄇㄚ spells ma, so na (2 more) is past 大千's floor
    assert!(!any_slip(&read(&s(true), &[code('ㄇ'), code('ㄚ')], None, 0, at('ㄇ', 0.49))));
}

// a little in (-0.45) is past the floor
// @Uat("PY-151")
#[test]
fn zhuyins_nine_keys_read_a_group_as_the_one_next_to_it() {
    let s = T9Segmenter::new(&[], false, ZhuyinKeys::nine(), true);
    let typed = [ZhuyinKeys::group_code(10), ZhuyinKeys::group_code(0)];
    let at = |dx| read(&s, &typed, None, 0, low(tap(&zhuyin_nine(), typed[0], dx, 0.0)));
    let slips = slips_of(&at(-0.49), 0, 2);
    assert!(slips.contains_key("fa") && slips.contains_key("la"), "{slips:?}");
    assert!(!any_slip(&at(-0.45)));
    assert!(!any_slip(&at(0.0)));
    assert!(!any_slip(&s.segment_touched(&typed, None, None)));
}

// a layout's own groups, each row's keys sharing its width
struct Own {
    letters: NineKeyLetters,
    board: Rows,
}

impl Own {
    fn of(rows: &[&str]) -> Own {
        let groups: Vec<Vec<&str>> = rows.iter().map(|r| r.split(',').collect()).collect();
        let letters = NineKeyLetters::custom(&groups.concat());
        let mut codes = letters.codes.clone().into_iter();
        let board = groups.iter().map(|r| (codes.by_ref().take(r.len()).collect(), 0.0, 10.0 / r.len() as f32));
        Own { board: board.collect(), letters }
    }

    // how far each reading of [typed]'s two keys goes against the taps, key [at] tapped at ([dx], [dy])
    fn against(&self, typed: &str, at: usize, (dx, dy): (f32, f32)) -> HashMap<String, f32> {
        let mut taps = [place(0.5, 0.5); 2];
        taps[at] = place(0.5 + dx, 0.5 + dy);
        self.placed(typed, at, (dx, dy), Some(&taps))
    }

    fn placed(&self, typed: &str, at: usize, (dx, dy): (f32, f32), taps: Option<&[f32]>) -> HashMap<String, f32> {
        let s = GroupedShuangpinSegmenter::new(scheme("XIAOHE"), &self.letters, &[], true).with_neighbours(true);
        let keys = on(&self.letters, typed);
        against_of(&read(&s, &keys, taps, at, tap(&self.board, keys[at], dx, dy)), 0, 2)
    }
}

fn seventeen() -> Own {
    Own::of(&["qw,er,ty,ui,op", "as,d,fg,hjk,l", "z,xc,vb,n,m"])
}

// @Uat("SP-126")
#[test]
fn shuangpin_on_a_layouts_own_groups_weighs_the_letters_of_a_key_by_where_it_was_tapped() {
    let own = seventeen();
    // UI: tu by its U, ti by its I; a tap in the middle, or in the middle of a letter's own half, weighs neither
    for dx in [0.0, 0.2, -0.2] {
        let read = own.against("tu", 1, (dx, 0.0));
        assert!(read["tu"] == 0.0 && read["ti"] == 0.0, "{dx} {read:?}");
    }
    let (left, right) = (own.against("tu", 1, (-0.45, 0.0)), own.against("tu", 1, (0.45, 0.0)));
    assert!(left["tu"] == 0.0 && left["ti"] > 1.0, "{left:?}");
    assert!(right["ti"] == 0.0 && right["tu"] > 1.0, "{right:?}");
    // the initial's key the same, a key of three by thirds: HJK in its middle weighs none, though J is nearest
    let middle = own.against("hu", 0, (0.0, 0.0));
    assert!(["hu", "ju", "ku"].iter().all(|&s| middle[s] == 0.0), "{middle:?}");
    let edge = own.against("hu", 0, (0.48, 0.0));
    assert!(edge["ku"] == 0.0 && edge["hu"] > edge["ju"], "{edge:?}");
    // a key that says lean="off" sends no place
    let none = own.placed("tu", 1, (0.45, 0.0), Some(&[place(0.5, 0.5), NAN]));
    assert!(none.values().all(|&a| a == 0.0), "{none:?}");
}

// @Uat("SP-126")
#[test]
fn shuangpin_on_a_layouts_own_groups_weighs_the_key_slipped_to_a_little() {
    let own = seventeen();
    // TY by its right edge, onto UI (小鹤's sh and ch): against i, not u
    let slipped = own.against("tl", 0, (0.48, 0.0));
    let (near, far) = (slipped["shuang"], slipped["chuang"]);
    assert!(near == 0.0 && far > 0.0 && far < 0.31, "at most a tenth of the key hit's 3: {slipped:?}");
}

// @Uat("SP-126")
#[test]
fn a_letter_on_two_keys_or_under_another_is_weighed_on_the_key_tapped() {
    let own = Own::of(&["qw,er,ty,ui,op", "as,df,gh,jk,l", "zx,cb,vb,bn,m"]);
    let by_vb = own.against("va", 0, (0.48, 0.0));
    assert!(by_vb["ba"] == 0.0 && by_vb["zha"] > 1.0, "{by_vb:?}");
    let keys = |c: u8| own.letters.keys_of(u16::from(c));
    assert_eq!(keys(b'b').len(), 3);
    let stacked = Own::of(&["q a,w s,e d,r f,t g,y h,u j,i k,o l,p", "zx,cv,b,n,m"]);
    let (top, bottom) = (stacked.against("ta", 0, (0.0, -0.45)), stacked.against("ta", 0, (0.0, 0.45)));
    assert!(top["ta"] == 0.0 && top["ga"] > 1.0, "{top:?}");
    assert!(bottom["ga"] == 0.0 && bottom["ta"] > 1.0, "{bottom:?}");
}

// @Uat("SP-126")
#[test]
fn a_built_in_group_a_layout_stacks_is_weighed_by_its_height() {
    let l = NineKeyLetters::g14();
    let s = GroupedShuangpinSegmenter::new(scheme("XIAOHE"), l, &[], true).with_neighbours(true);
    // UI three quarters down, and at its foot
    let on_ui = |down: f32, height_dp: f32| {
        let keys = on(l, "tu");
        let hit = Touch { stacked: true, width_dp: 130.0, height_dp, ..tap(&g14(), keys[1], 0.0, down - 0.5) };
        against_of(&read(&s, &keys, Some(&[0.5, down]), 1, hit), 0, 2)
    };
    let (flat, tall) = (on_ui(0.75, 40.0), on_ui(1.0, 100.0));
    assert!(flat["tu"] == 0.0 && flat["ti"] == 0.0, "{flat:?}");
    assert!(tall["tu"] > 1.0 && tall["ti"] == 0.0, "{tall:?}");
    // TY by its right edge, near its foot, onto UI
    let slipped = |height_dp: f32| {
        let keys = on(l, "tl");
        let mut hit = Touch { width_dp: 130.0, height_dp, ..tap(&g14(), keys[0], 0.49, 0.45) };
        hit.near.iter_mut().for_each(|n| n.stacked = true);
        against_of(&read(&s, &keys, Some(&[0.99, 0.5]), 0, hit), 0, 2)
    };
    let (flat, tall) = (slipped(40.0), slipped(100.0));
    assert!(flat["shuang"] == 0.0 && flat["chuang"] == 0.0, "{flat:?}");
    assert!(tall["shuang"] > 0.0 && tall["chuang"] == 0.0, "{tall:?}");
}

// na is typed N A, and L A with l=n: a tap on the L goes against it still
// @Uat("SP-126")
#[test]
fn a_fuzzy_way_to_type_a_syllable_excuses_no_tap() {
    let own = Own::of(&["qw,er,ty,ui,op", "as,df,gh,jk", "zx,cv,b,nl,m"]);
    let s = GroupedShuangpinSegmenter::new(scheme("XIAOHE"), &own.letters, &[Fuzzy::LN], true);
    let keys = on(&own.letters, "na");
    let taps = [place(0.98, 0.5), place(0.5, 0.5)];
    let read = against_of(&read(&s, &keys, Some(&taps), 0, tap(&own.board, keys[0], 0.48, 0.0)), 0, 2);
    assert!(read["la"] == 0.0 && read["na"] > 1.0, "{read:?}");
}

// fewer keys, more pairs that read as typed: with the usual -2 a slip onto one of 双拼's groups hides behind them
// @Uat("SP-126")
#[test]
fn a_slip_costs_as_little_on_the_apps_grouped_keys_as_on_a_layouts_own() {
    let cost = |l: &NineKeyLetters, board: &Rows| {
        let s = GroupedShuangpinSegmenter::new(scheme("XIAOHE"), l, &[], true).with_neighbours(true);
        let keys = on(l, "lu");
        slips_of(&read(&s, &keys, None, 1, tap(board, keys[1], 0.45, 0.0)), 0, 2)
    };
    let own = Own::of(&["qw,er,ty,ui,op", "as,df,gh,jk,l", "zx,cv,bn,m"]);
    assert!(own.letters == *NineKeyLetters::g14());
    let mut groups =
        own.letters.codes.iter().map(|&c| String::from_utf16_lossy(own.letters.letters(c))).collect::<Vec<_>>();
    groups.push("m".into());
    let twice = NineKeyLetters::custom(&groups.iter().map(String::as_str).collect::<Vec<_>>());
    assert!(twice.is_own());
    let row = |t, offset| (on(&twice, t), offset, 2.0);
    let board = vec![row("qetuo", 0.0), row("adgjl", 0.0), row("zcbm", 1.0)];
    let (apps, layouts) = (cost(NineKeyLetters::g14(), &g14()), cost(&twice, &board));
    assert!(apps["luo"] > -3.0 && (layouts["luo"] - apps["luo"]).abs() < 1e-4, "{apps:?} {layouts:?}");
}

// @Uat("SP-126")
#[test]
fn a_function_key_or_a_gap_beside_a_key_is_no_neighbour() {
    let own = seventeen();
    // Z's left is ⇧ and L's right ⌫: neither is told as a key, so a tap by that edge reads the key hit alone
    let s = GroupedShuangpinSegmenter::new(scheme("XIAOHE"), &own.letters, &[], true).with_neighbours(true);
    let keys = on(&own.letters, "la");
    assert!(!any_slip(&read(&s, &keys, None, 0, tap(&own.board, keys[0], 0.49, 0.0))));
}
