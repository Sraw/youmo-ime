// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! fcitx's keys: the Kotlin host's `Key.kt` (`KeyStates`, `KeySyms`, `Key`, `KeyCodes`) and `KeyEvent.kt`
//! (`KeyEvent`, `ForwardKeyEvent`, `InvokeActionEvent`).

mod name_table;
mod unicode_table;

use std::ops::RangeInclusive;
use std::sync::OnceLock;

use youmo_engine::runtime::keyboard::{G14_FIRST, G18_FIRST, NINE_SP_FIRST};
use youmo_engine::session::Action;

/// `core.UNICODE`: fcitx's key for a Unicode character is this plus its code point.
pub const UNICODE: i32 = 0x0100_0000;

/// `KeyStates`: fcitx's modifier bits (`fcitx-utils/keysym.h`).
pub struct KeyStates;

impl KeyStates {
    pub const SHIFT: i32 = 1;
    pub const CAPS_LOCK: i32 = 1 << 1;
    pub const CTRL: i32 = 1 << 2;
    pub const ALT: i32 = 1 << 3;
    pub const NUM_LOCK: i32 = 1 << 4;
    pub const MOD3: i32 = 1 << 5;
    /// The same bit as Mod3.
    pub const HYPER: i32 = Self::MOD3;
    pub const SUPER: i32 = 1 << 6;
    pub const SUPER2: i32 = 1 << 26;
    pub const META: i32 = 1 << 28;
    pub const VIRTUAL: i32 = 1 << 29;
    /// A screen key's swipe or long press chose the character ([`KeyEvent::picked`]); fcitx has no such bit.
    pub const PICKED: i32 = 1 << 30;
    pub const CTRL_ALT_SHIFT: i32 = Self::CTRL | Self::ALT | Self::SHIFT;
    /// What [`Key::has_modifier`] looks at.
    pub const SIMPLE_MASK: i32 = Self::CTRL_ALT_SHIFT | Self::SUPER | Self::SUPER2 | Self::MOD3 | Self::META;
}

/// `KeySyms`: the keysyms the host's own logic names (`fcitx-utils/keysymgen.h`) and fcitx's keysym conversions.
pub struct KeySyms;

const UNICODE_LAST: i32 = 0x0110_ffff;

impl KeySyms {
    pub const SPACE: i32 = 0x0020;
    pub const ASCII_TILDE: i32 = 0x007e;
    pub const DIGIT_0: i32 = 0x0030;
    pub const DIGIT_9: i32 = 0x0039;
    pub const UPPER_A: i32 = 0x0041;
    pub const UPPER_Z: i32 = 0x005a;
    pub const LOWER_A: i32 = 0x0061;
    pub const LOWER_Z: i32 = 0x007a;
    pub const ISO_LEFT_TAB: i32 = 0xfe20;
    pub const BACKSPACE: i32 = 0xff08;
    pub const TAB: i32 = 0xff09;
    pub const CLEAR: i32 = 0xff0b;
    pub const RETURN: i32 = 0xff0d;
    pub const ESCAPE: i32 = 0xff1b;
    pub const KP_SPACE: i32 = 0xff80;
    pub const KP_TAB: i32 = 0xff89;
    pub const KP_ENTER: i32 = 0xff8d;
    pub const KP_MULTIPLY: i32 = 0xffaa;
    pub const KP_0: i32 = 0xffb0;
    pub const KP_9: i32 = 0xffb9;
    pub const KP_EQUAL: i32 = 0xffbd;
    pub const DELETE: i32 = 0xffff;
    pub const MINUS: i32 = 0x002d;
    pub const EQUAL: i32 = 0x003d;
    pub const LEFT: i32 = 0xff51;
    pub const RIGHT: i32 = 0xff53;
    pub const PAGE_UP: i32 = 0xff55;
    pub const PAGE_DOWN: i32 = 0xff56;
    pub const KP_F1: i32 = 0xff91;
    pub const KP_DELETE: i32 = 0xff9f;

    /// `MODIFIERS`: Shift_L … Hyper_R but the locks, `Key::isModifier`'s.
    pub const MODIFIERS: [i32; 12] =
        [0xffe1, 0xffe2, 0xffe3, 0xffe4, 0xffe7, 0xffe8, 0xffe9, 0xffea, 0xffeb, 0xffec, 0xffed, 0xffee];

    /// `isPrivateUse`: a keyboard's or the host's own character (a 14-key tap, a syllable picked, INK), no text a
    /// temp mode should type. Java's `Character.PRIVATE_USE`, the general category Co, which Unicode never changes.
    pub fn is_private_use(code_point: i32) -> bool {
        matches!(code_point, 0xe000..=0xf8ff | 0xf_0000..=0xf_fffd | 0x10_0000..=0x10_fffd)
    }

    /// `toUnicode`: `Key::keySymToUnicode`, fcitx's check order; 0 for none.
    pub fn to_unicode(sym: i32) -> i32 {
        if (0x0020..=0x007e).contains(&sym) || (0x00a0..=0x00ff).contains(&sym) {
            return sym;
        }
        if sym == Self::KP_SPACE {
            return Self::SPACE;
        }
        if (Self::BACKSPACE..=Self::CLEAR).contains(&sym)
            || (Self::KP_MULTIPLY..=Self::KP_9).contains(&sym)
            || [Self::RETURN, Self::ESCAPE, Self::DELETE, Self::KP_TAB, Self::KP_ENTER, Self::KP_EQUAL].contains(&sym)
        {
            return sym & 0x7f;
        }
        if (0x0100_d800..=0x0100_dfff).contains(&sym) {
            return 0;
        }
        if (UNICODE..=UNICODE_LAST).contains(&sym) {
            return sym - UNICODE;
        }
        unicode_table::PAIRS.binary_search_by_key(&sym, |&(s, _)| s).map_or(0, |i| unicode_table::PAIRS[i].1)
    }

    /// `fromUnicode`: `Key::keySymFromUnicode`; surrogates, noncharacters and past U+10FFFF have none (0).
    pub fn from_unicode(code: i32) -> i32 {
        if (0x0020..=0x007e).contains(&code) || (0x00a0..=0x00ff).contains(&code) {
            return code;
        }
        if ((Self::BACKSPACE & 0x7f)..=(Self::CLEAR & 0x7f)).contains(&code)
            || code == Self::RETURN & 0x7f
            || code == Self::ESCAPE & 0x7f
        {
            return code | 0xff00;
        }
        if code == Self::DELETE & 0x7f {
            return Self::DELETE;
        }
        if (0xd800..=0xdfff).contains(&code)
            || (0xfdd0..=0xfdef).contains(&code)
            || !(0..=0x10ffff).contains(&code)
            || code & 0xfffe == 0xfffe
        {
            return 0;
        }
        search_unicode(code).unwrap_or(code | UNICODE)
    }

    /// `fromString`: `Key::keySymFromString`, a `keynametable.h` name, else a fcitx 4 name, else a single
    /// character; 0 otherwise.
    pub fn from_string(name: &str) -> i32 {
        if let Ok(i) = name_table::NAMES.binary_search_by(|&(n, _)| n.cmp(name)) {
            return name_table::NAMES[i].1;
        }
        if let Ok(j) = name_table::COMPAT.binary_search_by(|&(n, _)| n.cmp(name)) {
            return name_table::COMPAT[j].1;
        }
        let mut chars = name.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) if (c as i32) < 0x80 => c as i32,
            (Some(c), None) => Self::from_unicode(c as i32),
            _ => 0,
        }
    }
}

/// `byUnicode`: (code point, keysym) stable-sorted by code point, searched as fcitx does so a code point with
/// several keysyms gets fcitx's (U+2500: 0x9f1).
fn by_unicode() -> &'static [(i32, i32)] {
    static TABLE: OnceLock<Vec<(i32, i32)>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t: Vec<(i32, i32)> = unicode_table::PAIRS.iter().map(|&(s, u)| (u, s)).collect();
        t.sort_by_key(|&(u, _)| u);
        t
    })
}

/// `searchUnicode`: fcitx's own midpoint search, not `binary_search`, which may land on another of equal keys.
fn search_unicode(code: i32) -> Option<i32> {
    let tab = by_unicode();
    let (mut min, mut max) = (0i32, tab.len() as i32 - 1);
    while max >= min {
        let mid = (min + max) / 2;
        let (at, sym) = tab[mid as usize];
        match at.cmp(&code) {
            std::cmp::Ordering::Less => min = mid + 1,
            std::cmp::Ordering::Greater => max = mid - 1,
            std::cmp::Ordering::Equal => return Some(sym),
        }
    }
    None
}

/// `Key`: fcitx's, only what the pipeline's own logic needs; names are [`KeySyms::from_string`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Key {
    pub sym: i32,
    pub states: i32,
}

impl Key {
    pub const fn new(sym: i32, states: i32) -> Self {
        Self { sym, states }
    }

    /// `Key(sym)`: no modifier.
    pub const fn of(sym: i32) -> Self {
        Self { sym, states: 0 }
    }

    /// `isUAZ`: `Key::isUAZ`.
    pub fn is_uaz(self) -> bool {
        self.states == 0 && (KeySyms::UPPER_A..=KeySyms::UPPER_Z).contains(&self.sym)
    }

    /// `isLAZ`: `Key::isLAZ`.
    pub fn is_laz(self) -> bool {
        self.states == 0 && (KeySyms::LOWER_A..=KeySyms::LOWER_Z).contains(&self.sym)
    }

    /// `isDigit`: `Key::isDigit`, a keypad digit too, with no modifier.
    pub fn is_digit(self) -> bool {
        self.states == 0
            && ((KeySyms::DIGIT_0..=KeySyms::DIGIT_9).contains(&self.sym)
                || (KeySyms::KP_0..=KeySyms::KP_9).contains(&self.sym))
    }

    /// `isSimple`: `Key::isSimple`, printable ASCII with no modifier.
    pub fn is_simple(self) -> bool {
        self.states == 0 && (KeySyms::SPACE..=KeySyms::ASCII_TILDE).contains(&self.sym)
    }

    /// `isModifier`: `Key::isModifier`.
    pub fn is_modifier(self) -> bool {
        KeySyms::MODIFIERS.contains(&self.sym)
    }

    /// `isKeyPad`: `Key::isKeyPad`.
    pub fn is_key_pad(self) -> bool {
        let s = self.sym;
        (KeySyms::KP_MULTIPLY..=KeySyms::KP_9).contains(&s)
            || (KeySyms::KP_F1..=KeySyms::KP_DELETE).contains(&s)
            || [KeySyms::KP_SPACE, KeySyms::KP_TAB, KeySyms::KP_ENTER, KeySyms::KP_EQUAL].contains(&s)
    }

    /// `hasModifier`: `Key::hasModifier`.
    pub fn has_modifier(self) -> bool {
        self.states & KeyStates::SIMPLE_MASK != 0
    }

    /// `normalize`: `Key::normalize`, run on every key before any handler. `ISO_Left_Tab` is `Tab`; CapsLock and
    /// NumLock dropped; Super2 is Super; with a modifier other than Shift a lowercase letter goes upper (Ctrl+a is
    /// Ctrl+A); Shift alone is dropped from a letter, a printable key or a keypad digit, but not from space, Return
    /// or Tab.
    pub fn normalize(self) -> Key {
        let mut sym = if self.sym == KeySyms::ISO_LEFT_TAB { KeySyms::TAB } else { self.sym };
        let mut states =
            self.states & (KeyStates::CTRL_ALT_SHIFT | KeyStates::SUPER | KeyStates::MOD3 | KeyStates::SUPER2);
        if states & KeyStates::SUPER2 != 0 {
            states = (states & !KeyStates::SUPER2) | KeyStates::SUPER;
        }
        if states != 0 {
            if states != KeyStates::SHIFT && Key::of(sym).is_laz() {
                sym += KeySyms::UPPER_A - KeySyms::LOWER_A;
            }
            if Key::of(sym).is_laz() || Key::of(sym).is_uaz() {
                if states == KeyStates::SHIFT {
                    states = 0;
                }
            } else if states & KeyStates::SHIFT != 0
                && ((Key::of(sym).is_simple() || KeySyms::to_unicode(sym) != 0)
                    && sym != KeySyms::SPACE
                    && sym != KeySyms::RETURN
                    && sym != KeySyms::TAB
                    || (KeySyms::KP_0..=KeySyms::KP_9).contains(&sym))
            {
                states ^= KeyStates::SHIFT;
            }
        }
        Key::new(sym, states)
    }
}

/// `KeyCodes`: the keyboards' own code blocks as the host sees them.
pub struct KeyCodes;

const LAST_LETTER: i32 = b'z' as i32 - b'a' as i32;

impl KeyCodes {
    /// `GROUPED`: a 14-key grouped key as one character (`NineKeyLetters.G14_BLOCK`).
    pub const GROUPED: RangeInclusive<i32> = G14_FIRST..=G14_FIRST + LAST_LETTER;
    /// `G18`: 双拼's 18 keys' (`NineKeyLetters.G18_BLOCK`).
    pub const G18: RangeInclusive<i32> = G18_FIRST..=G18_FIRST + LAST_LETTER;
    /// `NINE_SHUANGPIN`: 九键双拼's digit keys and its `;` (`NineKeyLetters.NINE_SP_BLOCK`).
    pub const NINE_SHUANGPIN: RangeInclusive<i32> = NINE_SP_FIRST..=NINE_SP_FIRST + 8;

    /// `isInternal`: any private use character; the app drops such a key coming back unhandled rather than
    /// commit it.
    pub fn is_internal(code_point: i32) -> bool {
        KeySyms::is_private_use(code_point)
    }
}

/// `KeyEvent`: fcitx's. Handlers match on [`key`](Self::key) (`orig_key` normalized); the hand-back carries
/// `orig_key`. Filtered: no later handler sees it; accepted: not handed back. A temp mode filters every key but
/// accepts only those it uses; fullwidth accepts without filtering, so the key still reaches ReservedLast.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyEvent {
    orig_key: Key,
    key: Key,
    pub release: bool,
    /// `virtual`.
    pub is_virtual: bool,
    /// -1 when there is none.
    pub timestamp: i32,
    /// The handwriting pad's reading or a glide, carried in the key so it cannot come apart from it.
    pub payload: Option<Action>,
    /// Chosen by a swipe or a long press: a Chinese input method types it as it is, no key of its code.
    pub picked: bool,
    filtered: bool,
    accepted: bool,
}

impl KeyEvent {
    pub fn new(orig_key: Key, release: bool, is_virtual: bool, timestamp: i32, payload: Option<Action>) -> Self {
        Self {
            orig_key,
            key: orig_key.normalize(),
            release,
            is_virtual,
            timestamp,
            payload,
            picked: false,
            filtered: false,
            accepted: false,
        }
    }

    pub fn orig_key(&self) -> Key {
        self.orig_key
    }

    pub fn key(&self) -> Key {
        self.key
    }

    pub fn filtered(&self) -> bool {
        self.filtered
    }

    pub fn accepted(&self) -> bool {
        self.accepted
    }

    pub fn filter(&mut self) {
        self.filtered = true;
    }

    pub fn accept(&mut self) {
        self.accepted = true;
    }

    pub fn filter_and_accept(&mut self) {
        self.filter();
        self.accept();
    }
}

/// `ForwardKeyEvent`: `InputContext::forwardKey`, e.g. a cursor move.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ForwardKeyEvent {
    pub key: Key,
    pub release: bool,
}

/// `InvokeActionEvent.Action`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvokeAction {
    LeftClick,
    RightClick,
}

/// `InvokeActionEvent`: a tap at `cursor` on the code row / preedit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvokeActionEvent {
    pub action: InvokeAction,
    pub cursor: i32,
    /// Lists the syllable there too.
    pub lists: bool,
    filtered: bool,
    accepted: bool,
}

impl InvokeActionEvent {
    pub fn new(action: InvokeAction, cursor: i32) -> Self {
        Self { action, cursor, lists: false, filtered: false, accepted: false }
    }

    pub fn filtered(&self) -> bool {
        self.filtered
    }

    pub fn accepted(&self) -> bool {
        self.accepted
    }

    pub fn filter(&mut self) {
        self.filtered = true;
    }

    pub fn accept(&mut self) {
        self.accepted = true;
    }
}
