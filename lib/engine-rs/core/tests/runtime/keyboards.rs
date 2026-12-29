// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! An input method's keyboards used in turn: the full one and those whose keys hold several
//! letters, each with its own session.

use crate::keys::{Told, said};
use crate::small::*;
use std::collections::HashMap;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::runtime::im::{PINYIN_KEYS, PINYIN_KEYS_OWN, SHUANGPIN, T9};
use youmo_engine::runtime::keyboard::{CUSTOM_BLOCK, GLIDE, Keyboard, PLACES, event, syllable_key, tap_key};
use youmo_engine::runtime::keyboard_pair::{Boards, KeyboardPair, merged, nothing};
use youmo_engine::runtime::settings::{EngineSettings, MS};
use youmo_engine::session::{Action, Context, GlidePath, Snapshot};
use youmo_engine::text::u16s;

fn nihao14() -> Vec<i32> {
    codes(NineKeyLetters::g14(), "nihao")
}

// theme groups of 17 keys, p over q on one and a letter on two; each key sent as its code or as where it was tapped
#[test]
fn a_layouts_own_keys_are_typed_by_their_groups_while_it_is_in_use() {
    let groups = "qw er ty ui op as df gh jk l zx cv bn m pq-rs abc xyz".split(' ').map(|g| g.replace('-', " "));
    let groups: Vec<String> = groups.collect();
    let own = NineKeyLetters::custom(&groups.iter().map(String::as_str).collect::<Vec<_>>());
    let plain: Vec<i32> = [12, 3, 7, 5, 4].map(|key| own.codes[key] as i32).into();
    let places = (PLACES.1 - PLACES.0) / (CUSTOM_BLOCK.1 - CUSTOM_BLOCK.0);
    // in its middle
    let tapped: Vec<i32> = plain.iter().map(|c| PLACES.0 + (c - CUSTOM_BLOCK.0) * places + places / 2).collect();
    World::new().run(|e| {
        for codes in [&plain, &tapped] {
            let s = e.codes(PINYIN, codes);
            assert!(s.handled && s.commit.is_empty() && s.preedit.is_empty(), "no layout of the kind in use");
        }
        e.set_settings(EngineSettings { own_keys: Some(groups), ..EngineSettings::default() });
        for codes in [&plain, &tapped] {
            e.reset(PINYIN);
            assert_eq!(listed(&e.codes(PINYIN, codes))[0], "你好");
            assert_eq!(e.shown_session(PINYIN), PINYIN_KEYS_OWN);
        }
    });
}

#[test]
fn the_fourteen_keys_and_full_pinyin_are_typed_in_turn() {
    World::new().run(|e| {
        assert_eq!(listed(&e.keys(PINYIN, "ni"))[0], "你");
        assert_eq!(e.shown_session(PINYIN), PINYIN);
        e.reset(PINYIN);
        assert_eq!(listed(&e.codes(PINYIN, &nihao14()))[0], "你好");
        assert_eq!(e.shown_session(PINYIN), PINYIN_KEYS);
        // a syllable of theirs
        e.reset(PINYIN);
        let s = e.codes(PINYIN, &nihao14()[..2]);
        let picked = e.press(PINYIN, event::CHAR, syllable_key(0, s.syllables_id) as i32);
        assert!(text(&picked.preedit).starts_with("ni"), "{}", text(&picked.preedit));
        assert_eq!(e.shown_session(PINYIN), PINYIN_KEYS);
    });
}

#[test]
fn with_nothing_typed_escape_and_digits_are_the_apps_after_the_fourteen_keys_too() {
    let mut w = World::new();
    w.settings.prediction = false;
    w.run(|e| {
        e.codes(PINYIN, &nihao14());
        assert_eq!(text(&e.keys(PINYIN, " ").commit), "你好");
        assert!(!e.press(PINYIN, event::ESCAPE, 0).handled);
        assert!(!e.keys(PINYIN, "1").handled);
        // what follows is still their commit's
        assert_eq!(e.shown_session(PINYIN), PINYIN_KEYS);
    });
}

// @Uat("HK-44")
#[test]
fn a_hardware_digit_picks_of_the_fourteen_keys_and_escape_drops_them() {
    World::new().run(|e| {
        for (event, digit) in [(event::CHAR, '1'), (event::KEYPAD, '1')] {
            e.codes(PINYIN, &nihao14());
            let s = e.press(PINYIN, event, digit as i32);
            assert_eq!((text(&s.commit).as_str(), s.handled), ("你好", true), "{event}");
            e.reset(PINYIN);
        }
        e.codes(PINYIN, &nihao14());
        let s = e.press(PINYIN, event::ESCAPE, 0);
        assert!(s.handled && s.preedit.is_empty() && s.commit.is_empty());
    });
}

#[test]
fn a_syllable_of_a_list_gone_is_swallowed_as_full_pinyin_types() {
    World::new().run(|e| {
        let s = e.codes(PINYIN, &nihao14()[..2]);
        e.keys(PINYIN, "n");
        let stale = e.press(PINYIN, event::CHAR, syllable_key(0, s.syllables_id) as i32);
        assert!(stale.handled && stale.commit.is_empty());
        assert_eq!(e.shown_session(PINYIN), PINYIN);
        assert!(text(&e.keys(PINYIN, "i").preedit).starts_with('n'));
    });
}

#[test]
fn turning_to_the_other_keyboard_puts_in_what_was_typed_as_typed() {
    World::new().run(|e| {
        e.codes(PINYIN, &nihao14());
        let w = e.keys(PINYIN, "w");
        assert_eq!((text(&w.commit).as_str(), text(&w.preedit).as_str(), w.handled), ("nihao", "w", true));
        assert_eq!(e.shown_session(PINYIN), PINYIN);
        let b = e.codes(PINYIN, &codes(NineKeyLetters::g14(), "b"));
        assert_eq!(text(&b.commit), "w");
        assert_eq!(e.shown_session(PINYIN), PINYIN_KEYS);
    });
}

// @Uat("HK-45")
#[test]
fn shuangpins_keyboards_are_typed_in_turn_too_and_a_key_its_scheme_types_is_the_full_ones() {
    let mut w = World::new();
    w.settings.shuangpin = MS.into();
    w.run(|e| {
        e.codes(SHUANGPIN, &codes(NineKeyLetters::g18(), "ni"));
        let on18 = e.shown_session(SHUANGPIN);
        let nine = e.codes(SHUANGPIN, &codes(NineKeyLetters::nine_sp(), "n"));
        assert_eq!(text(&nine.commit), "ni");
        let on9 = e.shown_session(SHUANGPIN);
        assert!(on18 != on9 && on18 != SHUANGPIN && on9 != SHUANGPIN, "{on18} {on9}");
        // ; is a final of 微软双拼's: typed while the nine keys type, it is the full keyboard's
        let s = e.press(SHUANGPIN, event::HARD_CHAR, ';' as i32);
        assert_eq!(e.shown_session(SHUANGPIN), SHUANGPIN);
        let kept = text(&s.commit);
        assert!(!kept.is_empty() && kept.is_ascii(), "{kept:?}");
    });
}

/// A pair's keyboards over sessions that say what they were told.
#[derive(Default)]
struct Boarded(HashMap<String, (Option<Keyboard>, Told)>);

impl Boards for Boarded {
    fn reads(&self, _: &str, _: u16) -> bool {
        false
    }

    fn written_after(&mut self, _: &str, _: &[u16]) {}

    fn event(&mut self, name: &str, event: i32, arg: i32, learning: bool, payload: Option<&Action>) -> Snapshot {
        let (board, session) = self.made(name);
        board.on_event(session, event, arg, learning, payload)
    }
    fn showing(&self, name: &str) -> Option<&Snapshot> {
        self.0.get(name)?.0.as_ref().map(Keyboard::showing)
    }
    fn context(&mut self, name: &str, c: &Context, learning: bool) -> bool {
        let (board, session) = self.made(name);
        board.context(session, c, learning)
    }
}

impl Boarded {
    fn made(&mut self, name: &str) -> (&mut Keyboard, &mut Told) {
        let (board, session) = self.0.entry(name.into()).or_default();
        (board.get_or_insert_with(|| Keyboard::new(name != PINYIN)), session)
    }

    /// What [name]'s session was told since last asked.
    fn told(&mut self, name: &str) -> Vec<String> {
        self.0.get_mut(name).map(|(_, s)| std::mem::take(&mut s.told)).unwrap_or_default()
    }
}

struct Pair {
    pair: KeyboardPair,
    boards: Boarded,
}

impl Pair {
    fn new() -> Pair {
        Pair { pair: KeyboardPair::pinyin(), boards: Boarded::default() }
    }

    fn event(&mut self, event: i32, arg: i32) -> Snapshot {
        self.pair.on_event(&mut self.boards, event, arg, true, None, None, false)
    }

    fn char(&mut self, c: char) -> Snapshot {
        self.event(event::CHAR, c as i32)
    }

    fn context(&mut self, before: &str) {
        self.pair.context(&mut self.boards, &Context::of(u16s(before)), true);
    }

    fn told(&mut self, name: &str) -> Vec<String> {
        self.boards.told(name)
    }

    /// What was told so far is done with.
    fn seen(&mut self) {
        self.told(PINYIN);
        self.told(PINYIN_KEYS);
    }
}

fn on14(letter: char) -> u16 {
    NineKeyLetters::g14().key(letter as u16)
}

fn key(c: char) -> String {
    said(&Action::key(c as u16))
}

/// The text before the cursor as a session is told it, what it may offer by it left to the keyboard typed on.
fn context(before: &str, offers: bool) -> String {
    said(&Action::Context(Context { host: true, offers, ..Context::of(u16s(before)) }))
}

#[test]
fn a_tap_goes_to_the_fourteen_keys_with_its_place() {
    let mut p = Pair::new();
    p.event(event::CHAR, tap_key(on14('b'), 0.75));
    let tapped = Action::Key { char: on14('b'), glided: false, at: 0.75, touch: None, caps_lock: false };
    assert_eq!(p.told(PINYIN_KEYS), [said(&tapped)]);
    assert!(p.pair.keyed_active() && p.told(PINYIN).is_empty());
}

// its session learned the commit, so it is the one to take it back from or to go on
#[test]
fn after_a_keyboards_commit_the_backspaces_and_marks_are_its() {
    let mut p = Pair::new();
    p.event(event::CHAR, tap_key(on14('n'), 0.5));
    p.char(' ');
    p.seen();
    for _ in 0..2 {
        assert!(!p.event(event::BACKSPACE, 0).handled);
    }
    p.char('，');
    let back = said(&Action::Backspace);
    assert_eq!(p.told(PINYIN_KEYS), [back.clone(), back.clone(), key('，')]);
    assert!(p.told(PINYIN).is_empty());

    p.char('n');
    p.char(' ');
    p.seen();
    p.event(event::BACKSPACE, 0);
    assert_eq!((p.told(PINYIN), p.told(PINYIN_KEYS)), (vec![back], vec![]));
}

// as for text another wrote
#[test]
fn a_keyboard_left_is_ended_and_reset_and_the_one_turned_to_reset_before_its_key() {
    let mut p = Pair::new();
    p.char('n');
    p.char(' ');
    p.event(event::CHAR, on14('n') as i32);
    p.seen();
    p.char('w');
    let reset = said(&Action::Reset);
    let left = p.told(PINYIN_KEYS);
    assert_eq!(left.last(), Some(&reset));
    assert_eq!(p.told(PINYIN), [reset, key('w')]);
}

#[test]
fn a_reset_and_the_text_before_the_cursor_reach_each_keyboard_those_made_later_too() {
    let mut p = Pair::new();
    p.context("我");
    p.event(event::CHAR, on14('n') as i32);
    assert_eq!(p.told(PINYIN_KEYS)[0], context("我", false));
    p.event(event::RESET, 0);
    let reset = said(&Action::Reset);
    assert_eq!((p.told(PINYIN), p.told(PINYIN_KEYS)), (vec![reset.clone()], vec![reset]));
    p.context("你");
    // what may follow is the keyboard typed on's to offer
    assert_eq!((p.told(PINYIN), p.told(PINYIN_KEYS)), (vec![context("你", false)], vec![context("你", true)]));
    p.char('n');
    p.event(event::RESET, 0);
    p.seen();
    p.context("他");
    assert_eq!((p.told(PINYIN), p.told(PINYIN_KEYS)), (vec![context("他", true)], vec![context("他", false)]));
}

#[test]
fn a_keyboard_dropped_alone_is_made_again_at_its_key_and_told_the_text_before_the_cursor() {
    let mut p = Pair::new();
    p.context("我");
    p.event(event::CHAR, on14('n') as i32);
    p.pair.drop_keyed(PINYIN_KEYS);
    p.boards.0.remove(PINYIN_KEYS);
    assert!(!p.pair.keyed_active());
    p.event(event::CHAR, on14('n') as i32);
    assert_eq!(p.told(PINYIN_KEYS), [context("我", false), said(&Action::key(on14('n')))]);
}

#[test]
fn a_keyboard_made_after_a_commit_is_not_told_the_text_before_it() {
    let mut p = Pair::new();
    p.context("今天");
    p.char('n');
    assert!(!p.char(' ').commit.is_empty());
    p.event(event::CHAR, on14('n') as i32);
    assert_eq!(p.told(PINYIN_KEYS), [said(&Action::key(on14('n')))]);
}

// the field told of is left with the reset: neither keyboard made later hears of it
#[test]
fn a_reset_forgets_the_text_before_the_cursor() {
    let mut p = Pair::new();
    p.pair.owe(Context::of(u16s("甲")), true);
    p.event(event::CHAR, on14('n') as i32);
    p.event(event::BACKSPACE, 0);
    p.event(event::RESET, 0);
    p.seen();
    p.char('n');
    assert!(!p.told(PINYIN).contains(&context("甲", true)));
    let mut p = Pair::new();
    p.context("甲");
    p.event(event::RESET, 0);
    p.event(event::CHAR, on14('n') as i32);
    assert_eq!(p.told(PINYIN_KEYS), [said(&Action::key(on14('n')))]);
}

#[test]
fn what_the_next_deletes_is_taken_off_what_the_last_put_in_first() {
    let of = |commit: &str, delete_before| Snapshot { commit: u16s(commit), delete_before, ..nothing() };
    assert_eq!(merged(&of("abc", 1), of("x", 1)), of("abx", 1));
    assert_eq!(merged(&of("ab", 1), of("x", 4)), of("x", 3));
}

#[test]
fn the_session_shown_is_the_one_that_took_the_last_key_till_all_are_dropped() {
    let mut p = Pair::new();
    p.event(event::CHAR, on14('n') as i32);
    p.event(event::RESET, 0);
    assert_eq!(p.pair.session_of(PINYIN), PINYIN_KEYS);
    assert_eq!(p.pair.session_of("other"), "other");
    p.pair.drop_all();
    assert_eq!(p.pair.session_of(PINYIN), PINYIN);
}

#[test]
fn a_glide_after_the_fourteen_keys_commit_is_full_pinyins() {
    let mut p = Pair::new();
    p.event(event::CHAR, on14('n') as i32);
    p.char(' ');
    assert!(p.pair.keyed_active());
    p.seen();
    p.event(event::CHAR, GLIDE);
    assert!(!p.pair.keyed_active());
    let glide = said(&Action::Glide { glide: None, readings: None });
    assert_eq!(p.told(PINYIN).last(), Some(&glide));
    assert!(!p.told(PINYIN_KEYS).contains(&glide));
}

// @Uat("HK-44")
#[test]
fn what_the_text_before_offers_on_the_fourteen_keys_is_closed_by_the_first_escape() {
    let mut p = Pair::new();
    p.event(event::CHAR, on14('n') as i32);
    p.event(event::RESET, 0);
    p.boards.made(PINYIN_KEYS).1.associates = true;
    assert!(p.pair.context(&mut p.boards, &Context::of(u16s("你")), true));
    let closed = p.event(event::ESCAPE, 0);
    assert!(closed.handled && closed.candidates.is_empty());
    assert!(!p.event(event::ESCAPE, 0).handled);
}

// a mark after the nine keys' commit is theirs: 中文标点 follows what they typed
// @Uat("HK-45")
#[test]
fn a_key_the_scheme_types_is_the_full_keyboards_only_while_something_is_typed() {
    let mut w = World::new();
    w.settings.shuangpin = MS.into();
    w.run(|e| {
        e.codes(SHUANGPIN, &codes(NineKeyLetters::nine_sp(), "ni"));
        e.press(SHUANGPIN, event::PICK, 0);
        let nine = e.shown_session(SHUANGPIN);
        assert_ne!(nine, SHUANGPIN);
        e.press(SHUANGPIN, event::HARD_CHAR, ';' as i32);
        assert_eq!(e.shown_session(SHUANGPIN), nine);
    });
}

#[test]
fn a_reset_answers_for_the_keyboard_typed_on() {
    let mut p = Pair::new();
    p.event(event::CHAR, on14('n') as i32);
    p.boards.made(PINYIN_KEYS).1.inked = true;
    assert_eq!(text(&p.event(event::RESET, 0).commit), "ink");
}

#[test]
fn a_glide_over_the_nine_keys_is_read_by_them() {
    World::new().run(|e| {
        let nine = NineKeyLetters::standard();
        let place = |i: usize| ((i % 3) as f32 * 100.0 + 50.0, (i / 3) as f32 * 100.0 + 50.0);
        let mut keys = Vec::new();
        for c in 'a'..='z' {
            let digit = text(&[nine.key(c as u16)]).parse::<usize>().expect("2 to 9");
            keys.push((c as u16, place(digit - 1)));
        }
        let path = "ni".chars().map(|c| keys.iter().find(|k| k.0 == c as u16).unwrap().1);
        let path = path.flat_map(|(x, y)| [x, y]).collect();
        let g = GlidePath { path, keys, shift: false, caps_lock: false };
        let read = e.glide(PINYIN, &g).expect("read");
        let s = e.sent(PINYIN, GLIDE, &read);
        assert_eq!(e.shown_session(PINYIN), T9);
        assert_eq!(listed(&s)[0], "你");
    });
}
