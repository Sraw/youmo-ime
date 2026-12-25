// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::pinyin::flags::{ABBREV, FIXED, NEIGHBOUR, SWAP_OUT};

// counts: lone-key count above this bit
const ALONE_SHIFT: u32 = 15;
// and [fixed]'s two flags on top
const FIXED_SHIFT: u32 = 30;
const _: () = assert!(FIXED | SWAP_OUT == 3 * FIXED);

/// The path collecting is on (`Path`): syllables and the tones typed after them, and how many a lone 双拼 key
/// read as an initial or a key read as its neighbour; [alone] counts the first kind only. [fixed]: its
/// [`goes_on`](crate::pinyin::flags::goes_on).
#[derive(Default)]
pub(super) struct Path {
    pub syllables: Vec<i32>,
    pub tones: Vec<i32>,
    pub toned: i32,
    pub abbreviated: i32,
    pub alone: i32,
    pub fixed: i32,
}

impl Path {
    pub fn clear(&mut self) {
        self.syllables.clear();
        self.tones.clear();
        self.toned = 0;
        self.counted(0);
    }

    /// The counts and [fixed] as one number, for [counted] to restore.
    pub fn counts(&self) -> i32 {
        self.abbreviated | (self.alone << ALONE_SHIFT) | (self.fixed / FIXED) << FIXED_SHIFT
    }

    pub fn counted(&mut self, counts: i32) {
        self.abbreviated = counts & ((1 << ALONE_SHIFT) - 1);
        let counts = counts as u32;
        self.alone = ((counts & ((1 << FIXED_SHIFT) - 1)) >> ALONE_SHIFT) as i32;
        self.fixed = (counts >> FIXED_SHIFT) as i32 * FIXED;
    }

    pub fn enter(&mut self, syllable: i32, tone: i32, flags: i32) {
        self.syllables.push(syllable);
        self.tones.push(tone);
        if tone > 0 {
            self.toned += 1;
        }
        self.count(flags, 1);
    }

    pub fn leave(&mut self, tone: i32, flags: i32) {
        self.syllables.pop();
        self.tones.pop();
        if tone > 0 {
            self.toned -= 1;
        }
        self.count(flags, -1);
    }

    pub fn count(&mut self, flags: i32, by: i32) {
        if flags & (ABBREV | NEIGHBOUR) != 0 {
            self.abbreviated += by;
        }
        if flags & ABBREV != 0 {
            self.alone += by;
        }
    }

    /// [penalty] where a tone typed on the path is one a character of the word ([text]) lacks by [allows].
    pub fn tone_cost(&self, text: &[u16], allows: &dyn Fn(u32, i32, i32) -> bool, penalty: f32) -> f32 {
        let chars = text.len();
        let high = |c: u16| (0xD800..0xDC00).contains(&c);
        let low = |c: u16| (0xDC00..0xE000).contains(&c);
        // one code point per syllable, or no telling which character a tone is of
        let mut count = 0;
        let mut at = 0;
        while at < chars {
            at += if high(text[at]) && at + 1 < chars && low(text[at + 1]) { 2 } else { 1 };
            count += 1;
        }
        if count != self.syllables.len() {
            return 0.0;
        }
        at = 0;
        for k in 0..self.syllables.len() {
            let c = text[at];
            let pair = high(c) && at + 1 < chars && low(text[at + 1]);
            let cp =
                if pair { 0x10000 + (((c as u32) - 0xD800) << 10) + (text[at + 1] as u32 - 0xDC00) } else { c as u32 };
            if self.tones[k] > 0 && !allows(cp, self.syllables[k], self.tones[k]) {
                return penalty;
            }
            at += if pair { 2 } else { 1 };
        }
        0.0
    }
}
