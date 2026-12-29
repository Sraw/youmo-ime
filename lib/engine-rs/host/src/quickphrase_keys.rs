// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `QuickPhraseKeys.kt`: what a key of the keyboard in use types into quick input.

use std::collections::HashSet;

use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::keyboard::{
    self as kb, LETTERS, NINE_DIGITS, NINE_LETTERS, NINE_SP_FIRST, PINYIN_NINE, SHUANGPIN_TAPS_NINE, STROKE_ZERO,
};

use crate::key::KeySyms;

const ALPHABET: i32 = 26;
const DIGITS: i32 = 10;
const NINE_SP_KEYS: i32 = 9;

/// A key of several letters is any of them, as custom phrases read letter groups (the nine keys' 4 finds `gh`);
/// `shown` is the code row's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuickPhraseKey {
    pub shown: u32,
    pub can: HashSet<u32>,
}

/// Digit keys stand for their letters and the digit, shown as the digit; a 14/18 key's code or tap its letters,
/// shown as `typed_letter`; None: types nothing here. `nine` gives the digits' letters, `own` is the layout's own
/// grouped keyboard in use (`NineKeyLetters.current`).
pub fn of(code_point: i32, nine: &NineKeyLetters, own: Option<&NineKeyLetters>) -> Option<QuickPhraseKey> {
    if let Some(d) = digit_of(code_point) {
        return Some(digit(d, nine.letters(d)));
    }
    if NINE_LETTERS.has(code_point) {
        let n = code_point - NINE_LETTERS.0;
        return Some(letter((if n >= ALPHABET { 'A' } else { 'a' }) as u32 + (n % ALPHABET) as u32));
    }
    if LETTERS.has(code_point) {
        return Some(letter('a' as u32 + ((code_point - LETTERS.0) % ALPHABET) as u32));
    }
    // a digit whichever side of it was tapped
    let code_point =
        if SHUANGPIN_TAPS_NINE.has(code_point) { i32::from(kb::untapped(code_point).0) } else { code_point };
    if (NINE_SP_FIRST..NINE_SP_FIRST + NINE_SP_KEYS).contains(&code_point) {
        let sp = NineKeyLetters::nine_sp();
        let c = code_point as u16;
        // 微软's ; is 1's while typing: shown as the separator, as 1 is on the other schemes' keys; a phrase's ; matches it too
        if c == sp.key(b';' as u16) {
            return Some(QuickPhraseKey { shown: '\'' as u32, can: HashSet::from(['\'' as u32, ';' as u32]) });
        }
        let index = sp.codes.iter().position(|&x| x == c).unwrap_or(0) as u16;
        return Some(digit(b'2' as u16 + index, sp.letters(c)));
    }
    if let Some(shown) = kb::typed_letter(code_point, own) {
        // a tap's code, its place on the key dropped: the whole key's letters
        let code = kb::tapped_code(code_point).or_else(|| kb::keyed_char(code_point)).map_or(code_point, i32::from);
        let group = kb::keyboard_of_code(code, own).map(|k| k.letters(code as u16)).filter(|g| !g.is_empty());
        return Some(QuickPhraseKey {
            shown: shown as u32,
            can: group.map_or_else(|| HashSet::from([shown as u32]), either),
        });
    }
    if KeySyms::is_private_use(code_point) {
        return None;
    }
    Some(QuickPhraseKey { shown: code_point as u32, can: HashSet::from([code_point as u32]) })
}

// the pinyin and English nine keys' digit keys, and 笔画's 0
fn digit_of(code_point: i32) -> Option<u16> {
    let d = match code_point {
        _ if PINYIN_NINE.has(code_point) => code_point - PINYIN_NINE.0,
        STROKE_ZERO => 0,
        _ if kb::TABLE_TAPS_NINE.has(code_point) => return kb::tapped_code(code_point),
        _ if NINE_DIGITS.has(code_point) => (code_point - NINE_DIGITS.0) % DIGITS,
        _ => return None,
    };
    Some(b'0' as u16 + d as u16)
}

fn digit(d: u16, letters: &[u16]) -> QuickPhraseKey {
    let mut can = either(letters);
    can.insert(d as u32);
    QuickPhraseKey { shown: d as u32, can }
}

// a key's letters have no case: either reads, a built-in key's capitals (fcitx's case kept) too
fn either(letters: &[u16]) -> HashSet<u32> {
    let text = String::from_utf16_lossy(letters);
    text.to_lowercase().chars().chain(text.to_uppercase().chars()).map(|c| c as u32).collect()
}

fn letter(c: u32) -> QuickPhraseKey {
    QuickPhraseKey { shown: c, can: HashSet::from([c]) }
}
