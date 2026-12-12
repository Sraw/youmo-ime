//! A HarmonyOS hardware key (`@ohos.multimodalInput.keyCode`, a US layout) as fcitx's key, Android's
//! `KeySym.fromKeyEvent` and `KeyStates.fromKeyEvent`: the system's `unicodeChar` is the key's capital whatever the
//! Shift, so the character comes from the code. And the key the shortcuts see, the keys held down and the ones taken.

use std::collections::HashMap;
use youmo_board::hardware_keys::HardwareKeys;
use youmo_board::hardware_shortcuts::{Action, Key, Press};
use youmo_host::key::KeyStates;

// what ArkTS says of a key's modifiers
pub const CTRL: u32 = 1;
pub const SHIFT: u32 = 1 << 1;
pub const ALT: u32 = 1 << 2;
pub const META: u32 = 1 << 3;
pub const CAPS: u32 = 1 << 4;
pub const NUM: u32 = 1 << 5;
pub const UP: u32 = 1 << 6;

const DIGIT_0: i32 = 2000;
const A: i32 = 2017;
const Z: i32 = 2042;
const SHIFT_LEFT: i32 = 2047;
const SHIFT_RIGHT: i32 = 2048;
const CTRL_LEFT: i32 = 2072;
const CTRL_RIGHT: i32 = 2073;
const SPACE: i32 = 2050;
const NUMPAD_0: i32 = 2103;

// a mark key's character and its shifted one
const MARKS: [(i32, char, char); 22] = [
    (2043, ',', '<'),
    (2044, '.', '>'),
    (2056, '`', '~'),
    (2057, '-', '_'),
    (2058, '=', '+'),
    (2059, '[', '{'),
    (2060, ']', '}'),
    (2061, '\\', '|'),
    (2062, ';', ':'),
    (2063, '\'', '"'),
    (2064, '/', '?'),
    (2065, '@', '@'),
    (2066, '+', '+'),
    // the number pad's, as Android's unicodeChar has them
    (2113, '/', '/'),
    (2114, '*', '*'),
    (2115, '-', '-'),
    (2116, '+', '+'),
    (2117, '.', '.'),
    (2118, ',', ','),
    (2120, '=', '='),
    (2121, '(', '('),
    (2122, ')', ')'),
];

// keys with no character: fcitx's sym, and the state bit a modifier holds
const NAMED: [(i32, i32, i32); 22] = [
    (2054, 0xff0d, 0),
    (2119, 0xff8d, 0),
    (2055, 0xff08, 0),
    (2071, 0xffff, 0),
    (2049, 0xff09, 0),
    (2070, 0xff1b, 0),
    (2012, 0xff52, 0),
    (2013, 0xff54, 0),
    (2014, 0xff51, 0),
    (2015, 0xff53, 0),
    (2068, 0xff55, 0),
    (2069, 0xff56, 0),
    (2081, 0xff50, 0),
    (2082, 0xff57, 0),
    (SHIFT_LEFT, 0xffe1, KeyStates::SHIFT),
    (SHIFT_RIGHT, 0xffe2, KeyStates::SHIFT),
    (CTRL_LEFT, 0xffe3, KeyStates::CTRL),
    (CTRL_RIGHT, 0xffe4, KeyStates::CTRL),
    (2045, 0xffe9, KeyStates::ALT),
    (2046, 0xffea, KeyStates::ALT),
    (2076, 0xffeb, KeyStates::SUPER),
    (2077, 0xffec, KeyStates::SUPER),
];

/// fcitx's sym for [code] with [mods]; None for a key it has none for (a function or media key), which goes on to the
/// app.
pub fn sym(code: i32, mods: u32) -> Option<i32> {
    let shift = mods & SHIFT != 0;
    if (A..=Z).contains(&code) {
        let letter = b'a' + (code - A) as u8;
        let capital = shift != (mods & CAPS != 0);
        return Some(if capital { letter.to_ascii_uppercase() } else { letter } as i32);
    }
    if (DIGIT_0..DIGIT_0 + 10).contains(&code) {
        let at = (code - DIGIT_0) as usize;
        return Some(if shift { b")!@#$%^&*("[at] } else { b'0' + at as u8 } as i32);
    }
    if (NUMPAD_0..NUMPAD_0 + 10).contains(&code) {
        // fcitx's KP_0…KP_9, a digit or a candidate's number as its own digits are
        return Some(0xffb0 + code - NUMPAD_0);
    }
    if code == SPACE {
        return Some(' ' as i32);
    }
    if let Some(&(_, plain, shifted)) = MARKS.iter().find(|m| m.0 == code) {
        return Some(if shift { shifted } else { plain } as i32);
    }
    NAMED.iter().find(|n| n.0 == code).map(|n| n.1)
}

/// fcitx's states: a modifier's own bit as X11 has it (off as it goes down, on as it comes up), the system the other
/// way round; else a lone Shift's release never matches its press.
pub fn states(code: i32, mods: u32) -> i32 {
    let bits = [
        (CTRL, KeyStates::CTRL),
        (SHIFT, KeyStates::SHIFT),
        (ALT, KeyStates::ALT),
        (META, KeyStates::SUPER),
        (CAPS, KeyStates::CAPS_LOCK),
        (NUM, KeyStates::NUM_LOCK),
    ];
    let mut states = bits.iter().filter(|(m, _)| mods & m != 0).fold(0, |s, (_, k)| s | k);
    if let Some(&(_, _, own)) = NAMED.iter().find(|n| n.0 == code && n.2 != 0) {
        states = if mods & UP != 0 { states | own } else { states & !own };
    }
    states
}

fn shortcut_key(code: i32) -> Key {
    match code {
        SHIFT_LEFT | SHIFT_RIGHT => Key::Shift,
        CTRL_LEFT | CTRL_RIGHT => Key::Ctrl,
        SPACE => Key::Space,
        _ => Key::Other,
    }
}

/// What a key decided, for [Keyboard::press].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pressed {
    pub action: Option<Action>,
    /// It goes no further: neither to the engine nor to the app.
    pub consumed: bool,
    /// A held key's repeat.
    pub repeat: bool,
}

/// The keyboard's keys as they come, on one thread: the shortcuts, the keys down (the system says no repeat), and
/// which the engine took, whose release is then not the app's either.
#[derive(Default)]
pub struct Keyboard {
    pub shortcuts: HardwareKeys,
    // each key down, and whether the engine took it
    down: HashMap<i32, bool>,
    // the key just released, as it was down: a release the shortcuts take is not told to [Keyboard::engine_took]
    released: Option<(i32, bool)>,
}

impl Keyboard {
    /// [applies]: the shortcuts are on.
    pub fn press(&mut self, code: i32, mods: u32, time_ms: i64, applies: bool) -> Pressed {
        let key = shortcut_key(code);
        if mods & UP != 0 {
            self.released = self.down.remove(&code).map(|taken| (code, taken));
            let d = self.shortcuts.up(key, time_ms, applies);
            return Pressed { action: d.action, consumed: d.consumed, repeat: false };
        }
        let repeat = self.down.contains_key(&code);
        // the key itself is not held before it: the system says Shift is down as Shift goes down
        let own = |bit: u32, k: Key| mods & bit != 0 && key != k;
        let press = Press {
            key,
            ctrl: own(CTRL, Key::Ctrl),
            shift: own(SHIFT, Key::Shift),
            others: mods & (ALT | META) != 0,
            repeat,
            time_ms,
        };
        let d = self.shortcuts.down(press, applies);
        if !repeat {
            self.down.insert(code, false);
        }
        Pressed { action: d.action, consumed: d.consumed, repeat }
    }

    /// What the engine answered for a key down ([took]) or up: whether it goes no further. A release goes where its
    /// press went; a repeat where the press did, or the engine took it now.
    pub fn engine_took(&mut self, code: i32, up: bool, took: bool) -> bool {
        if up {
            return match self.released.take() {
                Some((released, taken)) if released == code => taken,
                _ => took,
            };
        }
        let taken = self.down.entry(code).or_insert(false);
        *taken |= took;
        *taken
    }

    /// Focus gone: a key's release may never come.
    pub fn forget(&mut self) {
        self.down.clear();
        self.released = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_follow_shift_and_caps_lock_and_digits_shift_to_marks() {
        assert_eq!(sym(2030, 0), Some('n' as i32));
        assert_eq!(sym(2030, SHIFT), Some('N' as i32));
        assert_eq!(sym(2030, CAPS), Some('N' as i32));
        assert_eq!(sym(2030, CAPS | SHIFT), Some('n' as i32));
        assert_eq!(sym(2003, 0), Some('3' as i32));
        assert_eq!(sym(2003, SHIFT), Some('#' as i32));
        assert_eq!(sym(2057, 0), Some('-' as i32));
        assert_eq!(sym(2058, SHIFT), Some('+' as i32));
        assert_eq!(sym(2050, CTRL), Some(' ' as i32));
        assert_eq!(sym(2054, 0), Some(0xff0d));
        assert_eq!(sym(2105, 0), Some(0xffb2));
        assert_eq!(sym(2116, 0), Some('+' as i32), "the number pad's +");
        assert_eq!(sym(2113, SHIFT), Some('/' as i32));
        assert_eq!(sym(2122, 0), Some(')' as i32));
        assert_eq!(sym(2065, 0), Some('@' as i32));
        assert_eq!(sym(2090, 0), None, "F1");
    }

    #[test]
    fn a_modifiers_own_bit_is_off_going_down_and_on_coming_up() {
        assert_eq!(states(SHIFT_LEFT, SHIFT), 0);
        assert_eq!(states(SHIFT_LEFT, UP), KeyStates::SHIFT);
        assert_eq!(states(CTRL_LEFT, CTRL | SHIFT), KeyStates::SHIFT);
        assert_eq!(states(2017, CTRL | ALT), KeyStates::CTRL | KeyStates::ALT);
        assert_eq!(states(2017, META | CAPS), KeyStates::SUPER | KeyStates::CAPS_LOCK);
    }

    #[test]
    fn a_shift_tap_toggles_and_its_press_is_not_ctrl_shift() {
        let mut k = Keyboard::default();
        assert_eq!(k.press(SHIFT_LEFT, SHIFT, 0, true), Pressed::default());
        let up = k.press(SHIFT_LEFT, UP, 100, true);
        assert_eq!((up.action, up.consumed), (Some(Action::Toggle), false));
        // held past the tap: nothing
        k.press(SHIFT_LEFT, SHIFT, 1000, true);
        assert_eq!(k.press(SHIFT_LEFT, UP, 1400, true).action, None);
        // Shift with a letter between: capitals, nothing switched
        k.press(SHIFT_LEFT, SHIFT, 2000, true);
        k.press(2017, SHIFT, 2010, true);
        k.press(2017, SHIFT | UP, 2020, true);
        assert_eq!(k.press(SHIFT_LEFT, UP, 2030, true).action, None);
    }

    #[test]
    fn ctrl_space_toggles_and_takes_the_space_and_ctrl_shift_goes_on() {
        let mut k = Keyboard::default();
        k.press(CTRL_LEFT, CTRL, 0, true);
        let space = k.press(SPACE, CTRL, 10, true);
        assert_eq!((space.action, space.consumed), (Some(Action::Toggle), true));
        assert!(k.press(SPACE, UP, 20, true).consumed, "its release too");
        k.press(CTRL_LEFT, UP, 30, true);
        k.press(CTRL_LEFT, CTRL, 100, true);
        k.press(SHIFT_LEFT, CTRL | SHIFT, 110, true);
        assert_eq!(k.press(SHIFT_LEFT, CTRL | UP, 150, true).action, Some(Action::Next));
        // off: no shortcut at all
        k.press(CTRL_LEFT, UP, 160, true);
        k.press(SHIFT_LEFT, SHIFT, 200, false);
        assert_eq!(k.press(SHIFT_LEFT, UP, 220, false).action, None);
    }

    #[test]
    fn a_held_key_repeats_and_its_release_goes_where_its_press_went() {
        let mut k = Keyboard::default();
        assert!(!k.press(2055, 0, 0, true).repeat);
        assert!(k.engine_took(2055, false, true));
        assert!(k.press(2055, 0, 500, true).repeat);
        assert!(k.engine_took(2055, false, false), "a repeat of one taken");
        k.press(2055, UP, 510, true);
        assert!(k.engine_took(2055, true, false), "its release");
        k.press(2030, 0, 600, true);
        assert!(!k.engine_took(2030, false, false));
        k.press(2030, UP, 610, true);
        assert!(!k.engine_took(2030, true, true), "the app had its press");
        // a release taken by the shortcuts leaves the key up: its next press is no repeat
        k.press(CTRL_LEFT, CTRL, 700, true);
        k.press(SPACE, CTRL, 710, true);
        k.press(SPACE, UP, 720, true);
        assert!(!k.press(SPACE, 0, 800, true).repeat);
    }
}
