// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! QuickPhraseKeysTest (ime-core), and QuickPhraseBookTest's nine-key find.

use std::collections::HashMap;

use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::keyboard::{
    self as kb, G14_FIRST, G18_FIRST, INK, NINE_DIGITS, NINE_LETTERS, PINYIN_18, STROKE_ZERO, SYLLABLES, TAP_STEPS,
    TAPS_18,
};
use youmo_host::quickphrase_book::{QuickPhraseBook, QuickPhraseEntry as E};
use youmo_host::quickphrase_keys::{self as keys, QuickPhraseKey};
use youmo_host::quickphrase_table::{PkgDataDir, QuickPhraseTable};

fn of(c: i32) -> QuickPhraseKey {
    keys::of(c, NineKeyLetters::standard(), None).unwrap()
}

fn chars(k: &QuickPhraseKey) -> String {
    let mut v: Vec<char> = k.can.iter().map(|&c| char::from_u32(c).unwrap()).collect();
    v.sort();
    v.into_iter().collect()
}

fn nine(d: char) -> i32 {
    kb::pinyin_nine_key(d as u16)
}

fn pinyin18_tap(code: u16, at: f32) -> i32 {
    TAPS_18.0 + (code as i32 - G18_FIRST) * TAP_STEPS + (at * (TAP_STEPS - 1) as f32).round() as i32
}

#[test]
fn the_nine_keys_digit_is_its_letters_and_itself() {
    let four = of(nine('4'));
    assert_eq!(four.shown, '4' as u32);
    assert_eq!(chars(&four), "4GHIghi");
    let mine = NineKeyLetters::of(&["abc", "def", "gh", "ijkl", "mno", "pqrs", "tuv", "wxyz"]);
    assert_eq!(chars(&keys::of(nine('4'), &mine, None).unwrap()), "4GHgh");
    // English's nine keys' upper 4
    assert_eq!(chars(&keys::of(NINE_DIGITS.0 + 10 + 4, &mine, None).unwrap()), "4GHgh");
    assert_eq!(chars(&of(STROKE_ZERO)), chars(&of(nine('0'))));
    assert_eq!(of(STROKE_ZERO).shown, '0' as u32);
    assert_eq!(chars(&of(nine('0'))), "0");
    let sp = NineKeyLetters::nine_sp();
    let five = of(sp.codes[3] as i32);
    assert_eq!(five.shown, '5' as u32);
    assert_eq!(chars(&five), "5JKLjkl");
    assert_eq!(of(kb::SHUANGPIN_TAPS_NINE.0 + 4 * kb::TAP_STEPS - 1), five);
    let semicolon = of(sp.key(b';' as u16) as i32);
    assert_eq!(semicolon.shown, '\'' as u32);
    assert_eq!(chars(&semicolon), "';");
}

#[test]
fn a_grouped_key_is_its_whole_key_shown_as_the_half_tapped() {
    let g = (G14_FIRST + ('g' as i32 - 'a' as i32)) as u16;
    let tapped = of(kb::tap_key(g, 0.9));
    assert_eq!(tapped.shown, 'h' as u32);
    assert_eq!(chars(&tapped), "GHgh");
    assert_eq!(chars(&of(g as i32)), "GHgh");
    let fg = NineKeyLetters::g18().codes[9];
    assert_eq!(chars(&of(fg as i32)), "FGfg");
    assert_eq!(chars(&of(PINYIN_18.0 + (fg as i32 - G18_FIRST))), "FGfg");
    let tap = of(pinyin18_tap(fg, 0.9));
    assert_eq!(tap.shown, 'g' as u32);
    assert_eq!(chars(&tap), "FGfg");
}

#[test]
fn letters_as_themselves_and_plain_characters() {
    assert_eq!(chars(&of(kb::letter_key(b'b' as u16, true))), "b");
    assert_eq!(chars(&of(NINE_LETTERS.0 + 26 + 1)), "B");
    assert_eq!(chars(&of(':' as i32)), ":");
    assert_eq!(keys::of(SYLLABLES.0, NineKeyLetters::standard(), None), None);
    assert_eq!(keys::of(INK, NineKeyLetters::standard(), None), None);
}

struct Mem(&'static str);

impl PkgDataDir for Mem {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        (path == "data/quickphrase.d/t.mb").then(|| self.0.as_bytes().to_vec())
    }
    fn list(&self, _: &str) -> Vec<String> {
        vec!["t.mb".into()]
    }
}

// QuickPhraseBookTest.findMatchesKeysStartCaseAsideMineFirst: the nine keys' 44 reads gh, hi, ig (the built-in ones
// in code point order: capitals first)
#[test]
fn the_nine_keys_find_by_their_letters() {
    let (gh, addr, hi) = (
        E::new("gh", "https://github.com/Sraw/youmo-ime"),
        E::new("addr", "北京市海淀区\n3 号楼 502"),
        E::new("Hi", "你好"),
    );
    let built_in = QuickPhraseTable::load(&[&Mem("ghost 👻\nHi hello\nhi lower\n")]);
    let book = QuickPhraseBook::new(built_in, vec![gh.clone(), addr, hi.clone()], HashMap::new());
    let typed: Vec<_> = "44".chars().map(|d| of(nine(d)).can).collect();
    let found: Vec<E> = book.find(&typed, true).iter().map(|f| f.entry()).collect();
    assert_eq!(found, vec![gh, hi, E::new("Hi", "hello"), E::new("ghost", "👻"), E::new("hi", "lower")]);
}
