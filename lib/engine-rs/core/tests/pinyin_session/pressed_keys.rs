// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The keys pressed for each place of the input, kept through every edit: what a word is learned under.

use crate::touch::Board;
use std::collections::BTreeMap;
use youmo_engine::pinyin::{NineKeyLetters, Touch, ZhuyinKeys};
use youmo_engine::session::PressedKeys;
use youmo_engine::text::{Text, lossy, u16s};

fn typed(text: &str) -> PressedKeys {
    let mut keys = PressedKeys::default();
    put(&mut keys, 0, text);
    keys
}

fn put(keys: &mut PressedKeys, at: usize, text: &str) {
    keys.insert(at, &u16s(text), false, f32::NAN, None, None, None);
}

fn tapped(keys: &mut PressedKeys, at: usize, key: u16, place: f32, input: &[u16]) {
    keys.insert(at, &[key], false, place, Some(input), Some(NineKeyLetters::g14()), None);
}

fn read(keys: &PressedKeys, from: usize, to: usize) -> String {
    lossy(&keys.keys(from, to, &BTreeMap::new()))
}

// as [read], the places in [slips] as the key meant
fn meant(keys: &PressedKeys, from: usize, to: usize, slips: &[(usize, char)]) -> String {
    lossy(&keys.keys(from, to, &slips.iter().map(|&(at, c)| (at, vec![c as u16])).collect()))
}

#[test]
fn each_place_typed_is_its_key_and_separators_tones_and_case_are_none() {
    let keys = typed("64426");
    assert_eq!((read(&keys, 0, 5), read(&keys, 1, 3), keys.length()), ("64426".into(), "44".into(), 5));
    assert_eq!(read(&typed("Ni'hao"), 0, 6), "nihao");
    let toned = typed(&format!("a{}b'c", lossy(&[ZhuyinKeys::tone_code(3)])));
    assert_eq!(read(&toned, 0, 5), "abc");
}

/// 9 2 6 taken as zhan: four letters for three digits, then a separator.
#[test]
fn a_syllable_taken_is_its_digits_however_long_its_spelling() {
    let mut keys = typed("926");
    let was = keys.runs(0, 3);
    keys.replace(0, 3, 4, u16s("926"), 1);
    assert_eq!((keys.length(), read(&keys, 0, 5), read(&keys, 0, 4)), (5, "926".into(), "926".into()));
    put(&mut keys, 5, "4");
    assert_eq!(read(&keys, 0, 6), "9264");
    keys.put_back(0, 5, was);
    assert_eq!((keys.length(), read(&keys, 0, 4)), (4, "9264".into()));
}

#[test]
fn an_edit_within_a_syllable_taken_leaves_its_other_letters_on_their_keys() {
    let standard = Some(NineKeyLetters::standard());
    let mut keys = typed("64");
    keys.replace(0, 2, 2, u16s("64"), 1);
    keys.delete(1, &u16s("ni'"), standard);
    assert_eq!((keys.length(), read(&keys, 0, 2)), (2, "6".into()));
    let mut keys = typed("9264");
    keys.replace(0, 3, 4, u16s("926"), 1);
    keys.insert(2, &u16s("3"), false, f32::NAN, Some(&u16s("zhan'4")), standard, None);
    assert_eq!((keys.length(), read(&keys, 0, 7), read(&keys, 0, 3)), (7, "943264".into(), "943".into()));
}

#[test]
fn a_letter_pressed_for_and_a_glide_are_marked() {
    let mut keys = typed("6");
    keys.set(0, u16s("n"), true);
    put(&mut keys, 1, "4");
    assert!(keys.multi_tap(0, 2) && !keys.multi_tap(1, 2));
    keys.insert(2, &u16s("hao"), true, f32::NAN, None, None, None);
    assert!(keys.glided(2, 5) && !keys.glided(0, 2));
    // a syllable taken over them is marked as they were, and so is what an edit leaves of it
    let mut taken = keys.clone();
    taken.replace(0, 2, 2, u16s("n4"), 0);
    taken.delete(1, &u16s("nihao"), None);
    assert!(taken.multi_tap(0, 1) && !taken.glided(0, 1));
    keys.delete(0, &u16s("N4hao"), None);
    assert_eq!(read(&keys, 0, 4), "4hao");
    keys.clear();
    assert_eq!(keys.length(), 0);
}

// @Uat("SP-127")
#[test]
fn only_a_key_pressed_for_itself_alone_is_typed_by_hand() {
    let by_hand = |change: &dyn Fn(&mut PressedKeys)| {
        let mut keys = typed("6442");
        change(&mut keys);
        keys.by_hand(0, 4)
    };
    assert_eq!(by_hand(&|_| ()), [true; 4]);
    let but_the_second = [true, false, true, true];
    assert_eq!(by_hand(&|k| k.set(1, u16s("i"), true)), but_the_second, "pressed for a letter of its");
    assert_eq!(by_hand(&|k| k.set_column(1, u16s("i"))), but_the_second, "a letter off the bar");
    assert_eq!(by_hand(&|k| k.pin(1, 2, u16s("yi"), u16s("4"))), but_the_second, "a syllable off the bar");
    assert_eq!(by_hand(&|k| k.replace(1, 3, 2, u16s("44"), 0)), [true, false, false, true], "one for two places");
    let glided = |k: &mut PressedKeys| {
        k.delete(1, &u16s("6442"), None);
        k.insert(1, &u16s("4"), true, f32::NAN, None, None, None);
    };
    assert_eq!(by_hand(&glided), but_the_second, "glided");
    let separated = |k: &mut PressedKeys| k.insert(1, &u16s("'"), false, f32::NAN, None, None, None);
    assert_eq!(by_hand(&separated), but_the_second, "a separator");
}

const X: f32 = f32::NAN;

// equal, NaN as itself
fn places(keys: &PressedKeys, from: usize, to: usize, expected: &[f32]) {
    let got = keys.taps(from, to).expect("places");
    assert_eq!(
        got.iter().map(|f| f.to_bits()).collect::<Vec<_>>(),
        expected.iter().map(|f| f.to_bits()).collect::<Vec<_>>()
    );
}

#[test]
fn where_each_key_was_tapped_follows_the_edits() {
    let g14 = NineKeyLetters::g14();
    let mut input: Text = g14.typings(&u16s("nihao"))[0].clone();
    let mut keys = PressedKeys::default();
    for (i, at) in [0.75, 0.75, 0.75, 0.25, 0.75].into_iter().enumerate() {
        tapped(&mut keys, i, input[i], at, &input[..i]);
    }
    places(&keys, 0, 5, &[0.75, 0.75, 0.75, 0.25, 0.75]);
    places(&keys, 2, 4, &[0.75, 0.25]);
    assert!(typed("nihao").taps(0, 5).is_none());

    keys.delete(1, &input, Some(g14));
    let ui = input.remove(1);
    places(&keys, 0, 4, &[0.75, 0.75, 0.25, 0.75]);
    tapped(&mut keys, 1, ui, 0.25, &input);
    places(&keys, 0, 5, &[0.75, 0.25, 0.75, 0.25, 0.75]);
    // ni taken: letters and a separator, no place; given back with its own
    let was = keys.runs(0, 2);
    keys.replace(0, 2, 2, u16s("bnui"), 1);
    places(&keys, 0, 6, &[X, X, X, 0.75, 0.25, 0.75]);
    keys.put_back(0, 3, was);
    places(&keys, 0, 5, &[0.75, 0.25, 0.75, 0.25, 0.75]);
    // a letter of a syllable taken deleted: the one left has no place
    keys.replace(0, 2, 2, u16s("bnui"), 1);
    keys.delete(1, &u16s("ni'"), Some(g14));
    places(&keys, 0, 5, &[X, X, 0.75, 0.25, 0.75]);
}

#[test]
fn several_keys_at_once_and_a_letter_pressed_for_have_no_place() {
    let mut keys = PressedKeys::default();
    keys.insert(0, &u16s("bu"), false, 0.75, None, None, None);
    assert!(keys.taps(0, 2).is_none());
    keys.insert(2, &u16s("g"), false, 0.25, None, None, None);
    places(&keys, 0, 3, &[X, X, 0.25]);
    keys.set(2, u16s("h"), true);
    assert!(keys.taps(0, 3).is_none());
}

#[test]
fn a_slip_is_learned_as_the_key_meant_at_its_place() {
    let mut keys = typed("nih");
    let touch: Touch = Board::letters().tap('s' as u16, -0.4, 0.0);
    keys.insert(3, &u16s("s"), false, X, None, None, Some(&touch));
    put(&mut keys, 4, "o");
    assert!(keys.touches(0, 3).is_none());
    assert_eq!(keys.touches(2, 5), Some(vec![None, Some(touch), None]));
    assert_eq!(read(&keys, 0, 5), "nihso");
    assert_eq!(meant(&keys, 0, 5, &[(3, 'a')]), "nihao");
    assert_eq!(meant(&keys, 2, 5, &[(3, 'a')]), "hao");
    // a separator is a place with no key; a syllable taken one run of places, none of them a slip's
    let keys = typed("ni'hso");
    assert_eq!(meant(&keys, 0, 6, &[(4, 'a')]), "nihao");
    assert_eq!(meant(&keys, 0, 6, &[(3, 'j')]), "nijso");
    let mut keys = typed("64426");
    keys.replace(0, 2, 2, u16s("64"), 0);
    assert_eq!(meant(&keys, 0, 5, &[(0, '5')]), "64426");
    assert_eq!(meant(&keys, 0, 5, &[(3, '5')]), "64456");
}
