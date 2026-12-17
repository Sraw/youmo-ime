// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::bits::BitSet;
use crate::data::Vocabulary;
use crate::text::{Text, code_points};
use std::sync::{Arc, OnceLock};

const PLANE: u32 = 0x10000;

/// Asked past the BMP.
pub type Beyond = Arc<dyn Fn(u32) -> bool + Send + Sync>;

/// Which code points 生僻字屏蔽 holds back (`CharGate`; never by UTF-16 unit: 𤝰 is two): the BMP as a bitmap made
/// once, [beyond] asked past it.
#[derive(Clone)]
pub struct CharGate {
    plane0: BitSet,
    beyond: Option<Beyond>,
    pub none: bool,
}

impl CharGate {
    pub fn none() -> Self {
        CharGate { plane0: BitSet::new(), beyond: None, none: true }
    }

    pub fn of(holds: impl Fn(u32) -> bool + Send + Sync + 'static) -> Self {
        let mut plane0 = BitSet::new();
        for cp in 0..PLANE {
            if holds(cp) {
                plane0.set(cp as i32);
            }
        }
        Self::of_plane(plane0, Arc::new(holds))
    }

    pub(crate) fn of_plane(plane0: BitSet, beyond: Beyond) -> Self {
        CharGate { plane0, beyond: Some(beyond), none: false }
    }

    pub fn holds_code_point(&self, cp: u32) -> bool {
        if cp < PLANE { self.plane0.get(cp as i32) } else { self.beyond.as_ref().is_some_and(|b| b(cp)) }
    }

    pub fn holds(&self, text: &[u16]) -> bool {
        !self.none && code_points(text).any(|cp| self.holds_code_point(cp))
    }

    /// The characters of [text] held back, each once, in its order.
    pub fn held_in(&self, text: &[u16]) -> Vec<Text> {
        let mut out: Vec<Text> = Vec::new();
        if self.none {
            return out;
        }
        for cp in code_points(text) {
            if self.holds_code_point(cp) {
                let c = to_chars(cp);
                if !out.contains(&c) {
                    out.push(c);
                }
            }
        }
        out
    }
}

/// `Character.toChars`: a lone surrogate stays one unit.
pub fn to_chars(cp: u32) -> Text {
    if cp < PLANE {
        vec![cp as u16]
    } else {
        let v = cp - PLANE;
        vec![(0xD800 + (v >> 10)) as u16, (0xDC00 + (v & 0x3ff)) as u16]
    }
}

/// Which dictionary words a [gate] holds back, a bit per id (`HeldWords`); words past the dictionary are asked of
/// [gate] by text.
#[derive(Clone)]
pub struct HeldWords {
    pub gate: CharGate,
    words: BitSet,
}

impl HeldWords {
    /// One shared value, as Kotlin's `NONE`: setting it again is no change.
    pub fn none() -> Arc<HeldWords> {
        static NONE: OnceLock<Arc<HeldWords>> = OnceLock::new();
        NONE.get_or_init(|| Arc::new(HeldWords { gate: CharGate::none(), words: BitSet::new() })).clone()
    }

    pub fn of(gate: CharGate, vocabulary: &Vocabulary) -> Arc<HeldWords> {
        if gate.none {
            return Self::none();
        }
        let mut words = BitSet::new();
        for id in 0..vocabulary.size() {
            let n = vocabulary.length(id);
            let mut i = 0;
            while i < n {
                let c = vocabulary.char_at(id, i);
                // a surrogate pair is one character: asked as its code point
                let pair = (0xD800..0xDC00).contains(&c)
                    && i + 1 < n
                    && (0xDC00..0xE000).contains(&vocabulary.char_at(id, i + 1));
                let cp = if pair {
                    0x10000 + ((c as u32 - 0xD800) << 10) + (vocabulary.char_at(id, i + 1) as u32 - 0xDC00)
                } else {
                    c as u32
                };
                if gate.holds_code_point(cp) {
                    words.set(id as i32);
                    break;
                }
                i += if pair { 2 } else { 1 };
            }
        }
        Arc::new(HeldWords { gate, words })
    }

    pub fn has(&self, id: i32) -> bool {
        self.words.get(id)
    }

    pub fn count(&self) -> usize {
        self.words.cardinality()
    }

    pub fn is_none(&self) -> bool {
        self.gate.none
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("WD-56")
    #[test]
    fn the_characters_held_in_a_word() {
        let u = |s: &str| s.encode_utf16().collect::<Text>();
        let gate = CharGate::of(|cp| cp == '龘' as u32 || cp == '𤝰' as u32);
        // each once, in the word's order, one beyond the basic plane whole
        assert_eq!(gate.held_in(&u("大龘𤝰龘")), [u("龘"), u("𤝰")]);
        assert!(gate.held_in(&u("大家東")).is_empty());
        assert!(CharGate::none().held_in(&u("𤝰")).is_empty());
    }

    #[test]
    fn a_gate_asks_by_code_point_never_by_half_of_one() {
        let u = |s: &str| s.encode_utf16().collect::<Text>();
        let gate = CharGate::of(|cp| cp == '𤝰' as u32);
        assert!(gate.holds_code_point('𤝰' as u32) && gate.holds(&u("大𤝰")));
        assert!(!gate.holds_code_point(u("𤝰")[0] as u32) && !gate.holds(&u("大龘")));
        assert!(!CharGate::none().holds(&u("𤝰")));
    }

    #[test]
    fn the_dictionarys_words_with_a_character_held_are_held_each_once() {
        let vocabulary = &crate::user::fixture::words().data.vocabulary;
        let text = |id: usize| String::from_utf16_lossy(&vocabulary.utf16(id));
        let held = HeldWords::of(CharGate::of(|cp| cp == '好' as u32 || cp == '行' as u32), vocabulary);
        let of: std::collections::BTreeSet<String> =
            (0..vocabulary.size()).filter(|&id| held.has(id as i32)).map(text).collect();
        assert_eq!(of, ["你好", "好", "行"].map(str::to_string).into());
        assert_eq!(held.count(), 3);
        // no gate, no walk
        assert!(Arc::ptr_eq(&HeldWords::of(CharGate::none(), vocabulary), &HeldWords::none()));
    }
}
