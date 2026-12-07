// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! UnicodeInputTest (ime-core): Unicode input's temp mode, as fcitx's `UnicodeTempMode`.

mod rig;

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rig::Rig;
use youmo_engine::text::{lossy, u16s};
use youmo_host::charselect::{CharNames, CharSelectData};
use youmo_host::formatted_text::TextFormatFlag;
use youmo_host::input_context::Capability;
use youmo_host::key::{InvokeAction, KeyEvent, KeyStates, KeySyms};
use youmo_host::panel::LayoutHint;
use youmo_host::quickphrase::QuickPhraseHooks;
use youmo_host::temp_mode::{TempMode, temp_keys};
use youmo_host::unicode_input::{bare_code_of, code_of, is_valid};

const CTRL_SHIFT: i32 = KeyStates::CTRL | KeyStates::SHIFT;

fn rig_with(clipboard: &str) -> Rig {
    Rig::new(rig::no_book(), Some(rig::unicode_data()), clipboard, QuickPhraseHooks::default())
}

fn rig() -> Rig {
    rig_with("a中a😀")
}

fn search(r: &mut Rig) -> KeyEvent {
    r.press_with('u' as i32, KeyStates::CTRL_ALT_SHIFT)
}

fn direct(r: &mut Rig) -> KeyEvent {
    r.press_with('u' as i32, CTRL_SHIFT)
}

fn v(s: &[&str]) -> Vec<String> {
    s.iter().map(|x| x.to_string()).collect()
}

fn data() -> CharSelectData {
    CharSelectData::new(rig::unicode_data(), CharNames::default()).unwrap()
}

#[test]
fn the_data_is_read_at_the_first_trigger_only_and_once() {
    let loads = Arc::new(AtomicUsize::new(0));
    let counted = loads.clone();
    let bytes = rig::unicode_data();
    let mut r = Rig::with_data(
        rig::no_book(),
        Box::new(move || {
            counted.fetch_add(1, Ordering::SeqCst);
            Some(bytes.clone())
        }),
        "",
        QuickPhraseHooks::default(),
    );
    // nothing held until Unicode is used, as fcitx's CharSelectData::load
    assert_eq!(0, loads.load(Ordering::SeqCst));
    assert!(search(&mut r).accepted());
    assert_eq!(1, loads.load(Ordering::SeqCst));
    r.press(KeySyms::ESCAPE);
    assert!(search(&mut r).accepted());
    assert_eq!(1, loads.load(Ordering::SeqCst));
}

#[test]
fn a_search_alongside_the_index_built_elsewhere_finds_the_same() {
    // the two may or may not overlap: this checks they agree, not that the search waits
    let d = Arc::new(data());
    let p = d.clone();
    let builder = std::thread::spawn(move || p.prepare());
    let found = d.find("latin small letter a");
    builder.join().unwrap();
    assert_eq!(found, d.find("latin small letter a"));
    assert!(found.contains(&0x61));
}

#[test]
fn search_opens_on_the_clipboards_characters() {
    let mut r = rig();
    assert!(search(&mut r).accepted());
    assert!(r.unicode.is_active(&r.ic));
    assert_eq!("Unicode: (Type to search unicode by code or description)", r.aux());
    assert_eq!(v(&["a", "中", "😀"]), r.page());
    let c = r.comments();
    assert_eq!("U+0061 LATIN SMALL LETTER A", c[0]);
    assert_eq!("U+4E2D CJK UNIFIED IDEOGRAPH-4E2D", c[1]);
    let list = r.list().unwrap();
    assert_eq!(LayoutHint::Vertical, list.layout_hint);
    assert!(list.label(0).is_empty());
    // display only: Return and Alt+1 do nothing (DisplayOnlyCandidateWord)
    r.press(KeySyms::RETURN);
    r.press_with('1' as i32, KeyStates::ALT);
    assert!(r.unicode.is_active(&r.ic));
    assert!(r.commits().is_empty());
}

#[test]
fn a_lone_surrogate_in_the_clipboard_is_not_listed() {
    // fcitx skips text that is not valid UTF-8; an unassigned one is listed by the data's name for it
    let mut odd = Rig::new(rig::no_book(), Some(rig::unicode_data()), "", QuickPhraseHooks::default());
    let clip = vec![0xD800u16, b'x' as u16, 0x0378];
    odd.unicode = youmo_host::unicode_input::UnicodeInput::new(
        Box::new(|| Some(rig::unicode_data())),
        Box::new(move || clip.clone()),
        Default::default(),
        Box::new(|job| job()),
    );
    assert!(odd.press_with('u' as i32, KeyStates::CTRL_ALT_SHIFT).accepted());
    assert_eq!(vec!["x".to_string(), "\u{0378}".to_string()], odd.page());
    assert_eq!("U+0378 <not assigned>", odd.comments()[1]);
}

#[test]
fn search_by_name_and_pick() {
    let mut r = rig();
    search(&mut r);
    r.type_text("snowman");
    assert_eq!("snowman", r.preedit());
    assert_eq!("Unicode: ", r.aux());
    assert_eq!(v(&["☃", "⛄", "⛇"]), r.page());
    assert_eq!(u16s("A-1. "), r.list().unwrap().label(0));
    assert_eq!("SNOWMAN", r.comments()[0]);
    r.press_with('2' as i32, KeyStates::ALT);
    assert_eq!(v(&["⛄"]), r.commits());
    assert!(!r.unicode.is_active(&r.ic));
}

#[test]
fn space_is_typed_return_picks_the_cursor() {
    let mut r = rig();
    search(&mut r);
    r.type_text("red heart");
    assert_eq!(v(&["❤"]), r.page());
    r.press(KeySyms::RETURN);
    assert_eq!(v(&["❤"]), r.commits());
}

// the 14 and 18 keys have no "+": a code typed bare is found too, ahead of the rest
#[test]
fn a_bare_code_lists_its_character_first() {
    let mut r = rig();
    search(&mut r);
    r.type_text("4e2d");
    assert_eq!("中", r.page()[0]);
    search(&mut r);
    r.press(KeySyms::ESCAPE);
    search(&mut r);
    r.type_text("1F600");
    assert_eq!("😀", r.page()[0]);
}

#[test]
fn what_is_no_bare_code_is_searched_as_before() {
    let b = |s: &str| bare_code_of(&u16s(s));
    assert_eq!(Some(0x4F60), b("4f60"));
    assert_eq!(Some(0x6211), b("6211"));
    for none in ["face", "4", "4e2dx", "1234567", "d800", "00", "1b", "85", "４e２d"] {
        assert_eq!(None, b(none), "{none}");
    }
}

#[test]
fn a_code_lists_its_character_first() {
    let mut r = rig();
    // U+4E2D, then 0x4E2D read as decimal is not a number
    search(&mut r);
    r.type_text("U+4E2D");
    assert_eq!("中", r.page()[0]);
    search(&mut r);
    r.press(KeySyms::ESCAPE);
    search(&mut r);
    // past Unicode: no character; listed as fcitx's find does (hex and decimal), dropped, so 110000 = U+1ADB0 is first
    assert!(data().find("U+110000").contains(&0x110000));
    assert!(!is_valid(0x110000));
    r.type_text("U+110000");
    assert_eq!(char::from_u32(110000).unwrap().to_string(), r.page()[0]);
}

#[test]
fn paging_and_cursor_in_the_list() {
    let mut r = rig();
    search(&mut r);
    r.type_text("arrow");
    assert!(r.list().unwrap().total_size() > 10);
    r.press(temp_keys::DOWN);
    assert_eq!(1, r.list().unwrap().current_page());
    assert_eq!(-1, r.list().unwrap().cursor_index()); // DonotChange: the cursor stays on page 0
    r.press(temp_keys::UP);
    r.press(temp_keys::UP); // first page after Down: used
    assert_eq!(0, r.list().unwrap().current_page());
    r.press(KeySyms::TAB);
    r.press(KeySyms::TAB);
    assert_eq!(2, r.list().unwrap().cursor_index());
    r.press_with(KeySyms::TAB, KeyStates::SHIFT);
    let chosen = lossy(&r.list().unwrap().candidate(1).text);
    r.press(KeySyms::KP_ENTER);
    assert_eq!(vec![chosen], r.commits());
}

#[test]
fn backspace_and_escape() {
    let mut r = rig();
    search(&mut r);
    r.type_text("ab");
    r.press(KeySyms::BACKSPACE);
    assert_eq!("a", r.preedit());
    assert_eq!(1, r.panel.preedit.cursor);
    r.press(KeySyms::BACKSPACE);
    assert!(!r.unicode.is_active(&r.ic));
    search(&mut r);
    r.press(KeySyms::BACKSPACE);
    assert!(!r.unicode.is_active(&r.ic));
    search(&mut r);
    assert_eq!(-1, r.panel.preedit.cursor);
    r.press(temp_keys::LEFT); // types nothing: the list goes, the hint too (updateUI without trigger)
    assert!(r.panel.candidates.is_none());
    assert_eq!("Unicode: ", r.aux());
    let e = r.press_with('c' as i32, KeyStates::CTRL);
    assert!(!e.accepted());
    r.press(KeySyms::ESCAPE);
    assert!(!r.unicode.is_active(&r.ic));
}

#[test]
fn direct_types_a_hex_code() {
    let mut r = rig();
    assert!(direct(&mut r).accepted());
    assert_eq!("U+", r.preedit());
    assert_eq!(TextFormatFlag::DONT_COMMIT, r.panel.preedit.flags[0]);
    r.type_text("4e");
    r.press(KeySyms::KP_0 + 2);
    r.press('D' as i32);
    r.press('g' as i32); // not hex: ignored
    assert_eq!("U+4e2D", r.preedit());
    assert_eq!(6, r.panel.preedit.cursor);
    assert!(r.press_with('x' as i32, KeyStates::CTRL).accepted()); // every key is used
    r.press(KeySyms::SPACE);
    assert_eq!(v(&["中"]), r.commits());
    assert!(!r.unicode.is_active(&r.ic));
}

#[test]
fn direct_refuses_what_is_no_character() {
    let mut r = rig();
    direct(&mut r);
    r.type_text("110000"); // the last 0 would pass 10FFFF: dropped
    assert_eq!("U+11000", r.preedit());
    for _ in 0..5 {
        r.press(KeySyms::BACKSPACE);
    }
    r.press(KeySyms::RETURN); // empty: stays
    assert!(r.unicode.is_active(&r.ic));
    r.type_text("d8");
    r.type_text("00"); // a surrogate: the second 0 dropped
    assert_eq!("U+d80", r.preedit());
    for _ in 0..3 {
        r.press(KeySyms::BACKSPACE);
    }
    r.type_text("0");
    r.press(KeySyms::RETURN); // U+0000: nothing committed
    assert!(r.commits().is_empty());
    direct(&mut r);
    r.press(KeySyms::BACKSPACE);
    assert!(!r.unicode.is_active(&r.ic));
    direct(&mut r);
    r.press(KeySyms::ESCAPE);
    assert!(!r.unicode.is_active(&r.ic));
}

#[test]
fn direct_with_client_preedit() {
    let mut r = rig();
    r.ic.capabilities = Capability::PREEDIT;
    direct(&mut r);
    assert_eq!(TextFormatFlag::DONT_COMMIT | TextFormatFlag::UNDERLINE, r.panel.client_preedit.flags[0]);
    assert!(r.invoke_action(InvokeAction::LeftClick, 0).accepted());
}

#[test]
fn no_data_no_mode() {
    let mut none = Rig::new(rig::no_book(), None, "", QuickPhraseHooks::default());
    let e = none.press_with('u' as i32, KeyStates::CTRL_ALT_SHIFT);
    assert!(!e.filtered());
    let mut out = Vec::new();
    assert!(!none.unicode.start(&mut none.ic, &mut out));
    assert!(!none.unicode.is_active(&none.ic));
}

#[test]
fn the_keyboard_button_and_taps() {
    let mut r = rig();
    let mut out = Vec::new();
    assert!(r.unicode.start(&mut r.ic, &mut out));
    r.type_text("snowman");
    assert!(r.tap(2));
    assert_eq!(v(&["⛇"]), r.commits());
    assert!(!r.tap(0));
}

#[test]
fn code_of_reads_as_stoi() {
    assert_eq!(Some(0x41), code_of(&u16s(&("0".repeat(25) + "41"))));
    assert_eq!(None, code_of(&u16s("80000000")));
    assert_eq!(None, code_of(&u16s("dfff")));
    assert_eq!(Some(0x10FFFF), code_of(&u16s("10ffff")));
}
