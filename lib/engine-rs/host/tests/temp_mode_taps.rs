// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! TempModeTapsTest (ime-core): the 14 keys' codes in a temporary mode: the letter they stand for, a tap's half's;
//! no private use character typed.

mod rig;

use rig::Rig;
use youmo_engine::runtime::keyboard::{self as kb, G14_FIRST, INK, NINE_DIGITS, SYLLABLES};
use youmo_host::input_context::Capability;
use youmo_host::key::{InvokeAction, KeyStates, KeySyms};
use youmo_host::quickphrase::QuickPhraseHooks;
use youmo_host::temp_mode::{TempMode, temp_keys};

fn rig() -> Rig {
    Rig::new(rig::no_book(), Some(rig::unicode_data()), QuickPhraseHooks::default())
}

fn send(r: &mut Rig, code_point: i32) {
    r.press(KeySyms::from_unicode(code_point));
}

fn g14_code(first: char) -> u16 {
    (G14_FIRST + (first as i32 - 'a' as i32)) as u16
}

/// `Keyboard.nineKey`, lower case.
fn nine_key(digit: char) -> i32 {
    NINE_DIGITS.0 + (digit as i32 - '0' as i32)
}

#[test]
fn quick_input_types_the_letter_of_the_half_tapped_and_the_codes_first_letter() {
    let mut r = rig();
    r.press_with(temp_keys::GRAVE, KeyStates::SUPER);
    // BN tapped on its right half: n; BN with no place: b, its first (as the preedit shows it)
    send(&mut r, kb::tap_key(g14_code('b'), 0.75));
    send(&mut r, g14_code('b') as i32);
    // at the centre, the first letter
    send(&mut r, kb::tap_key(g14_code('q'), 0.5));
    assert_eq!("nbq", r.preedit());
}

#[test]
fn quick_input_types_no_private_use_character() {
    let mut r = rig();
    r.press_with(temp_keys::GRAVE, KeyStates::SUPER);
    r.type_text("a");
    send(&mut r, kb::letter_key(b'b' as u16, false));
    send(&mut r, nine_key('2'));
    send(&mut r, SYLLABLES.0);
    send(&mut r, INK);
    // a stroke drawn while quick input shows its code (笔画筛选): no mode's, swallowed
    send(&mut r, kb::stroke_key(b'h' as u16));
    // a letter typed as itself and the nine keys' digit are keys' (QuickPhraseKeys): typed as they read
    assert_eq!("ab2", r.preedit());
    assert!(r.commits().is_empty());
}

#[test]
fn a_rejected_code_leaves_quick_input_untouched() {
    let mut r = rig();
    // a key quick input does not take (a syllable tapped in the strip) types nothing and leaves the mode on
    let mut out = Vec::new();
    r.quick_phrase.start(&mut r.ic, &mut out);
    r.type_text("a");
    send(&mut r, SYLLABLES.0);
    assert!(r.quick_phrase.is_active(&r.ic));
    r.press(KeySyms::RETURN);
    assert_eq!(vec!["a".to_string()], r.commits());
}

#[test]
fn unicode_types_the_letters_and_their_hex_digits_now() {
    let mut r = rig();
    r.press_with('u' as i32, KeyStates::CTRL | KeyStates::SHIFT);
    // AS's a and DF's d are hex digits once letters: they typed nothing as codes
    send(&mut r, kb::tap_key(g14_code('a'), 0.25));
    send(&mut r, kb::tap_key(g14_code('d'), 0.1));
    send(&mut r, g14_code('e') as i32);
    assert_eq!("U+ade", r.preedit());
}

#[test]
fn unicode_search_types_no_private_use_character() {
    let mut r = rig();
    r.press_with('u' as i32, KeyStates::CTRL_ALT_SHIFT);
    r.type_text("x");
    send(&mut r, kb::letter_key(b'b' as u16, false));
    send(&mut r, kb::tap_key(g14_code('g'), 0.9));
    assert_eq!("xh", r.preedit());
}

#[test]
fn retype_clears_quick_input_and_leaves_it() {
    let mut r = rig();
    r.press_with(temp_keys::GRAVE, KeyStates::SUPER);
    r.type_text("g");
    // the nine keys' 重输 is the virtual Clear: as text U+000B, which quick input must not take
    r.press(KeySyms::CLEAR);
    assert_eq!("", r.preedit());
    assert!(!r.quick_phrase.is_active(&r.ic));
    r.press(KeySyms::RETURN);
    assert!(r.commits().is_empty());
}

// the code row shows the keyword whether or not the field takes a preedit: a tap there is to type in the middle of it
// @Uat("QU-302")
#[test]
fn a_tap_in_quick_inputs_code_moves_its_cursor_in_any_field() {
    for preedit in [false, true] {
        let mut r = rig();
        r.ic.capabilities = if preedit { Capability::PREEDIT } else { 0 };
        r.press_with(temp_keys::GRAVE, KeyStates::SUPER);
        r.type_text("gz");
        assert!(r.invoke_action(InvokeAction::LeftClick, 1).accepted());
        r.type_text("a");
        assert!(r.quick_phrase.is_active(&r.ic), "{preedit}");
        assert_eq!("gaz", if preedit { r.client_preedit() } else { r.preedit() }, "{preedit}");
        // any other action still leaves it
        r.invoke_action(InvokeAction::RightClick, 1);
        assert!(!r.quick_phrase.is_active(&r.ic), "{preedit}");
    }
}

#[test]
fn retype_clears_unicode_and_leaves_it() {
    for states in [KeyStates::CTRL | KeyStates::SHIFT, KeyStates::CTRL_ALT_SHIFT] {
        let mut r = rig();
        r.press_with('u' as i32, states);
        r.type_text("a");
        r.press(KeySyms::CLEAR);
        assert_eq!("", r.preedit());
        assert!(!r.unicode.is_active(&r.ic));
        assert!(r.commits().is_empty());
    }
}
