// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::pinyin::{NineKeyLetters, SEPARATOR};

/// Input typed on grouped keys, as the custom-phrase keys it may be (`PhraseKeys.kt`): each code is any letter of
/// its key, so one input reads as several keys, all offered. A letter typed as itself is that letter; a syllable
/// taken off the bar is what [of](Self::of)'s `taken` spells; separators are skipped.
pub struct PhraseKeys {
    // per input place: the letters (or runs) a key may have there, in UTF-16 as keys are compared
    slots: Vec<Vec<Vec<u16>>>,
    shortest: usize,
    longest: usize,
}

/// A character's own ways ([`PhraseKeys::of`]'s `ways`): None to read it as usual.
pub type Ways<'a> = &'a dyn Fn(u16) -> Option<Vec<String>>;
/// How a bar-taken syllable is spelt, each way.
pub type Taken<'a> = &'a dyn Fn(&str) -> Vec<String>;

impl PhraseKeys {
    /// `lengths`: only phrase keys of these lengths (UTF-16 units) are worth trying.
    pub fn lengths(&self) -> std::ops::RangeInclusive<usize> {
        self.shortest..=self.longest
    }

    pub fn fits(&self, length: usize) -> bool {
        self.lengths().contains(&length)
    }

    /// `reads`: each place in turn is one of its ways in [key], with nothing of [key] left.
    pub fn reads(&self, key: &str) -> bool {
        if self.slots.is_empty() {
            return false;
        }
        let key: Vec<u16> = key.encode_utf16().collect();
        let mut at = vec![false; key.len() + 1];
        at[0] = true;
        let mut next = vec![false; key.len() + 1];
        for slot in &self.slots {
            next.fill(false);
            let mut any = false;
            for p in 0..key.len() {
                if !at[p] {
                    continue;
                }
                for way in slot {
                    if key[p..].starts_with(way) {
                        next[p + way.len()] = true;
                        any = true;
                    }
                }
            }
            if !any {
                return false;
            }
            std::mem::swap(&mut at, &mut next);
        }
        at[key.len()]
    }

    /// `of`: [typed] on keys of [letters] as a phrase key may be; None if it can be none. [taken] spells a bar
    /// syllable each way; [ways] overrides a character's letters (zhuyin in pinyin; empty skips a tone).
    pub fn of(typed: &[u16], letters: Option<&NineKeyLetters>, ways: Ways, taken: Taken) -> Option<PhraseKeys> {
        let mut slots: Vec<Vec<String>> = Vec::with_capacity(typed.len());
        let mut i = 0;
        while i < typed.len() {
            let c = typed[i];
            if let Some(spelt) = ways(c) {
                if !spelt.is_empty() {
                    slots.push(spelt);
                }
                i += 1;
            } else if c == SEPARATOR {
                i += 1;
            } else if let Some(letters) = letters.filter(|l| l.is_code(c)) {
                let on = letters.letters(c);
                if on.is_empty() {
                    return None;
                }
                slots.push(on.iter().map(|&l| String::from_utf16_lossy(&[l])).collect());
                i += 1;
            } else if (b'A' as u16..=b'Z' as u16).contains(&c) {
                slots.push(vec![((c + 32) as u8 as char).to_string()]);
                i += 1;
            } else if (b'a' as u16..=b'z' as u16).contains(&c) {
                let mut end = i;
                while end < typed.len() && (b'a' as u16..=b'z' as u16).contains(&typed[end]) {
                    end += 1;
                }
                let spelt = taken(&String::from_utf16_lossy(&typed[i..end]));
                if spelt.is_empty() {
                    return None;
                }
                slots.push(spelt);
                i = end;
            } else {
                return None;
            }
        }
        if slots.is_empty() {
            return None;
        }
        let slots: Vec<Vec<Vec<u16>>> =
            slots.iter().map(|s| s.iter().map(|w| w.encode_utf16().collect()).collect()).collect();
        let shortest = slots.iter().map(|s| s.iter().map(Vec::len).min().unwrap_or(0)).sum();
        let longest = slots.iter().map(|s| s.iter().map(Vec::len).max().unwrap_or(0)).sum();
        Some(PhraseKeys { slots, shortest, longest })
    }

    /// `of` with no ways of its own, a bar syllable spelt as itself.
    pub fn of_letters(typed: &[u16], letters: &NineKeyLetters) -> Option<PhraseKeys> {
        Self::of(typed, Some(letters), &|_| None, &|s| vec![s.to_string()])
    }
}
