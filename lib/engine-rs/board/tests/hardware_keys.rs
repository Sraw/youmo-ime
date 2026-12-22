// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A hardware keyboard's Shift, Ctrl+Shift and Ctrl+Space, from the keys to the input method switched to.

use youmo_board::hardware_keys::{HardwareKeys, Switching, TakenKey};
use youmo_board::hardware_shortcuts::{Decision, Key, Press};

const PINYIN: &str = "pinyin";
const ENGLISH: &str = youmo_engine::runtime::im::ENGLISH;
const WUBI: &str = "wubi";

/// The keyboard and the input method it is on, each press half a second after the last.
struct Hardware {
    keys: HardwareKeys,
    switching: Switching,
    enabled: Vec<String>,
    im: String,
    now: i64,
    ctrl: bool,
    shift: bool,
}

fn on(im: &str, enabled: &[&str]) -> Hardware {
    let keys = HardwareKeys::default();
    let switching = keys.switching();
    let enabled: Vec<String> = enabled.iter().map(|e| e.to_string()).collect();
    let mut h = Hardware { keys, switching, enabled, im: im.into(), now: 0, ctrl: false, shift: false };
    h.told(im);
    h
}

impl Hardware {
    fn told(&mut self, im: &str) {
        self.im = im.into();
        self.switching.input_method_changed(im, im, &self.enabled);
    }

    fn does(&mut self, d: Decision) -> bool {
        let to = d.action.and_then(|a| self.switching.switch(a, &self.im, &self.enabled)).map(String::from);
        if let Some(to) = to {
            self.told(&to);
        }
        d.consumed
    }

    fn hold(&mut self, key: Key, down: bool) {
        match key {
            Key::Ctrl => self.ctrl = down,
            Key::Shift => self.shift = down,
            _ => {}
        }
    }

    /// True: the key goes no further than the keyboard.
    fn down(&mut self, key: Key) -> bool {
        self.now += 20;
        let press = Press { key, ctrl: self.ctrl, shift: self.shift, others: false, repeat: false, time_ms: self.now };
        let d = self.keys.down(press, true);
        self.hold(key, true);
        self.does(d)
    }

    fn up(&mut self, key: Key) -> bool {
        self.now += 20;
        self.hold(key, false);
        let d = self.keys.up(key, self.now, true);
        self.does(d)
    }

    fn tap(&mut self, key: Key) -> bool {
        let (down, up) = (self.down(key), self.up(key));
        self.now += 500;
        down || up
    }
}

// @Uat("HK-09", "HK-10")
#[test]
fn a_shift_tapped_alone_goes_to_english_and_back_the_letters_the_engines() {
    let mut h = on(PINYIN, &[PINYIN, ENGLISH]);
    h.tap(Key::Shift);
    assert_eq!(ENGLISH, h.im);
    assert!(!h.tap(Key::Other), "a letter goes on");
    h.tap(Key::Shift);
    assert_eq!(PINYIN, h.im);
    // with letters typed the tap is as ever: they were keys of their own
    assert!(!h.tap(Key::Other));
    h.tap(Key::Shift);
    assert_eq!(ENGLISH, h.im);
}

// @Uat("HK-11")
#[test]
fn a_shift_held_for_a_capital_switches_nothing() {
    let mut h = on(ENGLISH, &[PINYIN, ENGLISH]);
    h.down(Key::Shift);
    assert!(!h.tap(Key::Other), "the letter goes on");
    h.up(Key::Shift);
    assert!(!h.tap(Key::Other));
    assert_eq!(ENGLISH, h.im);
}

// @Uat("HK-12")
#[test]
fn ctrl_space_goes_to_english_and_back_and_types_no_space() {
    let mut h = on(PINYIN, &[PINYIN, ENGLISH]);
    for im in [ENGLISH, PINYIN] {
        h.down(Key::Ctrl);
        assert!(h.down(Key::Space) && h.up(Key::Space), "neither its press nor its release goes on");
        h.up(Key::Ctrl);
        assert_eq!(im, h.im);
    }
}

// @Uat("HK-13")
#[test]
fn shift_back_from_english_is_the_one_left_not_the_first() {
    let mut h = on(WUBI, &[PINYIN, WUBI, ENGLISH]);
    h.tap(Key::Shift);
    assert_eq!(ENGLISH, h.im);
    h.tap(Key::Shift);
    assert_eq!(WUBI, h.im);
}

// @Uat("HK-15")
#[test]
fn shift_then_ctrl_goes_to_the_next_as_ctrl_then_shift_does() {
    for (first, second) in [(Key::Shift, Key::Ctrl), (Key::Ctrl, Key::Shift)] {
        let mut h = on(PINYIN, &[PINYIN, ENGLISH, WUBI]);
        h.down(first);
        h.down(second);
        h.up(second);
        h.up(first);
        assert_eq!(ENGLISH, h.im, "{first:?} first");
    }
}

// @Uat("HK-31")
#[test]
fn a_shift_delete_held_forgets_once() {
    const DELETE: i32 = 112;
    let mut taken = TakenKey::default();
    let mut forgotten = 0;
    let mut forget = || {
        forgotten += 1;
        true
    };
    assert!(taken.down(DELETE, false, &mut forget));
    for _ in 0..20 {
        assert!(taken.down(DELETE, true, &mut forget), "a repeat goes no further");
    }
    assert!(taken.up(DELETE), "nor its release");
    assert_eq!(1, forgotten);
}

// @Uat("HK-32")
#[test]
fn a_quick_shift_delete_is_no_shift_tap() {
    let mut h = on(PINYIN, &[PINYIN, ENGLISH]);
    h.down(Key::Shift);
    h.down(Key::Other);
    h.up(Key::Other);
    h.up(Key::Shift);
    assert!(h.now < youmo_board::hardware_shortcuts::TAP_MS);
    assert_eq!(PINYIN, h.im);
}
