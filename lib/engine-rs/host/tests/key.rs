// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `KeySymsGoldenTest` (the golden files of tools/keysyms-gen.py, from fcitx's key.cpp, the Kotlin test's own),
//! `KeyNormalizeTest` and `KeyCodesTest`, case for case.

use std::collections::HashMap;
use std::path::PathBuf;

use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::keyboard::{
    Codes, INK, LETTERS, LOOKUP, NINE_DIGITS, NINE_LETTERS, SHUANGPIN_TAPS, SHUANGPIN_TAPS_18, SHUANGPIN_TAPS_NINE,
    STROKES, SYLLABLES, TABLE_AS_ITSELF, TABLE_LOOKUP, TABLE_PLACES, TABLE_TAPS_14, TABLE_TAPS_18, TABLE_TAPS_NINE,
    TAPS, TAPS_18,
};
use youmo_host::key::{
    ForwardKeyEvent, InvokeAction, InvokeActionEvent, Key, KeyCodes, KeyEvent, KeyStates, KeySyms, UNICODE,
};

const SHIFT: i32 = KeyStates::SHIFT;
const CTRL: i32 = KeyStates::CTRL;
const ALT: i32 = KeyStates::ALT;
const CAPS_LOCK: i32 = KeyStates::CAPS_LOCK;
const NUM_LOCK: i32 = KeyStates::NUM_LOCK;
const SUPER: i32 = KeyStates::SUPER;
const SUPER2: i32 = KeyStates::SUPER2;

fn rows(name: &str) -> Vec<(String, String)> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ime-core/src/test/resources/keysyms").join(name);
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let (a, b) = l.split_once('\t').unwrap();
            (a.to_string(), b.to_string())
        })
        .collect()
}

fn hex(s: &str) -> i32 {
    i32::from_str_radix(s, 16).unwrap()
}

fn hex_map(name: &str) -> HashMap<i32, i32> {
    rows(name).iter().map(|(a, b)| (hex(a), hex(b))).collect()
}

fn is_latin1(c: i32) -> bool {
    (0x20..=0x7e).contains(&c) || (0xa0..=0xff).contains(&c)
}

#[test]
fn every_name_gives_its_sym() {
    let g = rows("name-to-sym.tsv");
    assert_eq!(2910, g.len());
    for (name, sym) in &g {
        assert_eq!(hex(sym), KeySyms::from_string(name), "{name}");
    }
}

#[test]
fn single_characters_and_unknown_names() {
    assert_eq!(0x61, KeySyms::from_string("a"));
    assert_eq!(0x0100_4e2d, KeySyms::from_string("中"));
    assert_eq!(0x01f600 | UNICODE, KeySyms::from_string("😀"));
    assert_eq!(0, KeySyms::from_string(""));
    assert_eq!(0, KeySyms::from_string("NoSuchKey"));
    assert_eq!(0x09, KeySyms::from_string("\t"));
}

#[test]
fn every_code_point_gives_fcitx_sym_and_back() {
    let g = hex_map("unicode-to-sym.tsv");
    for u in 0..=0x1100ff {
        let sym = KeySyms::from_unicode(u);
        let want = g.get(&u).copied().unwrap_or(if is_latin1(u) { u } else { u | UNICODE });
        assert_eq!(want, sym, "{u:x}");
        // unicode -> sym -> unicode: every code point with a keysym comes back
        if sym != 0 {
            assert_eq!(u, KeySyms::to_unicode(sym), "{u:x}");
        }
    }
    assert_eq!(0, KeySyms::from_unicode(-1));
}

#[test]
fn every_sym_gives_fcitx_code_point() {
    let g = hex_map("sym-to-unicode.tsv");
    let syms = (0..=0xffff).chain(0x0100_d7f0..0x0100_e010).chain(0x0110_fff0..0x0111_0010);
    for s in syms {
        let plain = if is_latin1(s) {
            s
        } else if (0x0100_0000..=0x0110_ffff).contains(&s) {
            s - 0x0100_0000
        } else {
            0
        };
        assert_eq!(g.get(&s).copied().unwrap_or(plain), KeySyms::to_unicode(s), "{s:x}");
    }
}

fn norm(sym: i32, states: i32) -> Key {
    Key::new(sym, states).normalize()
}

fn c(ch: char) -> i32 {
    ch as i32
}

#[test]
fn normalize_one_row_per_branch() {
    // shift with a letter drops the shift and keeps the sym (key.cpp:517-520)
    assert_eq!(Key::of(c('a')), norm(c('a'), SHIFT));
    assert_eq!(Key::of(c('A')), norm(c('A'), SHIFT));
    // another modifier makes a lowercase letter uppercase (key.cpp:509-511)
    assert_eq!(Key::new(c('A'), CTRL), norm(c('a'), CTRL));
    // not Shift alone, so the Shift stays as well
    assert_eq!(Key::new(c('A'), CTRL | SHIFT), norm(c('a'), CTRL | SHIFT));
    // shift with a printable symbol or a keypad digit drops the shift (key.cpp:521-529)
    assert_eq!(Key::of(c('1')), norm(c('1'), SHIFT));
    assert_eq!(Key::of(c('!')), norm(c('!'), SHIFT));
    assert_eq!(Key::new(c('!'), ALT), norm(c('!'), ALT | SHIFT));
    assert_eq!(Key::of(KeySyms::KP_0 + 1), norm(KeySyms::KP_0 + 1, SHIFT));
    // a non-ASCII character with a keysym of its own (keydata.h): Shift goes too
    assert_eq!(Key::of(0x01a1), norm(0x01a1, SHIFT));
    // shift stays with space, return and tab (key.cpp:524-525)
    assert_eq!(Key::new(KeySyms::SPACE, SHIFT), norm(KeySyms::SPACE, SHIFT));
    assert_eq!(Key::new(KeySyms::RETURN, SHIFT), norm(KeySyms::RETURN, SHIFT));
    assert_eq!(Key::new(KeySyms::TAB, SHIFT), norm(KeySyms::TAB, SHIFT));
    // a key that types nothing keeps it too: Shift+Left
    assert_eq!(Key::new(KeySyms::LEFT, SHIFT), norm(KeySyms::LEFT, SHIFT));
    // caps lock and num lock are masked off (key.cpp:501-503)
    assert_eq!(Key::of(c('a')), norm(c('a'), CAPS_LOCK));
    assert_eq!(Key::of(c('A')), norm(c('A'), CAPS_LOCK | SHIFT));
    assert_eq!(Key::of(KeySyms::KP_0), norm(KeySyms::KP_0, NUM_LOCK));
    assert_eq!(Key::new(c('A'), CTRL), norm(c('a'), CTRL | CAPS_LOCK | KeyStates::VIRTUAL));
    // iso left tab is tab (key.cpp:496-498)
    assert_eq!(Key::of(KeySyms::TAB), norm(KeySyms::ISO_LEFT_TAB, 0));
    assert_eq!(Key::new(KeySyms::TAB, SHIFT), norm(KeySyms::ISO_LEFT_TAB, SHIFT));
    // super2 is super (key.cpp:504-507)
    assert_eq!(Key::new(c('A'), SUPER), norm(c('a'), SUPER2));
    // no modifier leaves the key alone
    assert_eq!(Key::of(c('a')), norm(c('a'), 0));
    assert_eq!(Key::of(KeySyms::BACKSPACE), norm(KeySyms::BACKSPACE, 0));
}

#[test]
fn key_predicates() {
    assert!(Key::of(c('a')).is_laz());
    assert!(!Key::new(c('a'), SHIFT).is_laz());
    assert!(Key::of(c('Z')).is_uaz());
    assert!(Key::of(c('5')).is_digit());
    assert!(Key::of(KeySyms::KP_9).is_digit());
    assert!(Key::of(c('~')).is_simple());
    assert!(!Key::of(KeySyms::BACKSPACE).is_simple());
    assert!(Key::new(c('a'), CTRL).has_modifier());
    assert!(!Key::new(c('a'), CAPS_LOCK).has_modifier());
    assert!(Key::of(0xffe1).is_modifier());
    assert!(!Key::of(0xffe5).is_modifier()); // Caps_Lock
    assert!(Key::of(KeySyms::KP_ENTER).is_key_pad());
    assert!(Key::of(KeySyms::KP_DELETE).is_key_pad());
    assert!(!Key::of(KeySyms::RETURN).is_key_pad());
}

#[test]
fn keysym_to_unicode() {
    // keySymToUnicode, in the order of its checks
    assert_eq!(c('a'), KeySyms::to_unicode(c('a')));
    assert_eq!(0xe9, KeySyms::to_unicode(0xe9));
    assert_eq!(c(' '), KeySyms::to_unicode(KeySyms::KP_SPACE));
    assert_eq!(8, KeySyms::to_unicode(KeySyms::BACKSPACE));
    assert_eq!(13, KeySyms::to_unicode(KeySyms::KP_ENTER));
    assert_eq!(c('5'), KeySyms::to_unicode(KeySyms::KP_0 + 5));
    assert_eq!(0x7f, KeySyms::to_unicode(KeySyms::DELETE));
    assert_eq!(0, KeySyms::to_unicode(0x0100_d800));
    assert_eq!(0x4e2d, KeySyms::to_unicode(UNICODE + 0x4e2d));
    assert_eq!(0x1f600, KeySyms::to_unicode(UNICODE + 0x1f600));
    // keydata.h: first, last and a middle entry of keysym_to_unicode_tab
    assert_eq!(0x0104, KeySyms::to_unicode(0x01a1));
    assert_eq!(0x20ac, KeySyms::to_unicode(0x20ac));
    assert_eq!(0x3002, KeySyms::to_unicode(0x04a1));
    assert_eq!(0, KeySyms::to_unicode(0xff51));
    assert_eq!(0, KeySyms::to_unicode(0x0019));
}

#[test]
fn every_keyboard_code_is_internal() {
    let blocks: Vec<Codes> = vec![
        TAPS,
        TAPS_18,
        SHUANGPIN_TAPS,
        SHUANGPIN_TAPS_18,
        SHUANGPIN_TAPS_NINE,
        TABLE_TAPS_18,
        TABLE_TAPS_14,
        TABLE_TAPS_NINE,
        TABLE_PLACES,
        TABLE_AS_ITSELF,
        TABLE_LOOKUP,
        LETTERS,
        NINE_DIGITS,
        NINE_LETTERS,
        Codes(INK, LOOKUP + 1),
        STROKES,
        SYLLABLES,
    ];
    for b in blocks {
        for code in b.0..b.1 {
            assert!(KeyCodes::is_internal(code), "U+{code:X}");
        }
    }
    for range in [KeyCodes::GROUPED, KeyCodes::G18, KeyCodes::NINE_SHUANGPIN] {
        for code in range {
            assert!(KeyCodes::is_internal(code), "U+{code:X}");
        }
    }
    // every grouped keyboard's code, the 18 keys' and the nine keys' 双拼's too, each inside its block
    for (keys, block) in [
        (NineKeyLetters::g14(), KeyCodes::GROUPED),
        (NineKeyLetters::g18(), KeyCodes::G18),
        (NineKeyLetters::nine_sp(), KeyCodes::NINE_SHUANGPIN),
    ] {
        for &code in &keys.codes {
            assert!(block.contains(&(code as i32)) && KeyCodes::is_internal(code as i32), "U+{code:X}");
        }
    }
}

#[test]
fn text_is_not_internal() {
    for ch in "an好⒈⒑①Ⓐ 😀".chars() {
        assert!(!KeyCodes::is_internal(ch as i32), "U+{:X}", ch as i32);
    }
    assert!(!KeyCodes::is_internal(0x249b));
    assert!(!KeyCodes::is_internal(0x24b6));
    // Co's edges: the noncharacters past each plane's private use are not private use
    for (code, private) in [
        (0xdfff, false),
        (0xe000, true),
        (0xf8ff, true),
        (0xf900, false),
        (0xeffff, false),
        (0xf0000, true),
        (0xffffd, true),
        (0xffffe, false),
        (0x100000, true),
        (0x10fffd, true),
        (0x10fffe, false),
    ] {
        assert_eq!(private, KeyCodes::is_internal(code), "U+{code:X}");
    }
}

#[test]
fn key_event_normalizes_and_keeps_the_original() {
    let mut e = KeyEvent::new(Key::new(c('a'), SHIFT | CAPS_LOCK), false, false, -1, None);
    assert_eq!(Key::of(c('a')), e.key());
    assert_eq!(Key::new(c('a'), SHIFT | CAPS_LOCK), e.orig_key());
    assert!(!e.filtered() && !e.accepted());
    e.accept();
    assert!(!e.filtered() && e.accepted());
    e.filter_and_accept();
    assert!(e.filtered() && e.accepted());

    let mut i = InvokeActionEvent::new(InvokeAction::LeftClick, 3);
    i.filter();
    assert!(i.filtered() && !i.accepted());
    i.accept();
    assert!(i.accepted());
    assert_eq!(ForwardKeyEvent { key: Key::of(KeySyms::LEFT), release: false }.key.sym, KeySyms::LEFT);
}
