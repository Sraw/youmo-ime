// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::float_to_int_bits;
use crate::data::{CodeTable, java_max};
use std::collections::HashSet;

/// A character's score by its text, as `EngineAssets.strokes` hands it: the model's unigram, -inf for none.
pub type CharScore<'a> = Box<dyn Fn(&[u16]) -> f32 + 'a>;

/// Characters by their strokes typed `h s p n z` (点 is 捺), `Strokes` of `engine/stroke/Strokes.kt`: those
/// starting so, commonest first by [score], unknown ones after by fewest strokes. The likeliest-first order and
/// the index by character are made as the table opens, where the Kotlin one makes them at the first stroke.
pub struct Strokes<'a> {
    pub table: CodeTable<'a>,
    score: CharScore<'a>,
    order: Vec<i32>,
    by_char: Vec<i32>,
}

const INDEX_BITS: u32 = 24;
const LENGTH_BITS: u32 = 8;
const INDEX_MASK: i64 = (1 << INDEX_BITS) - 1;

impl<'a> Strokes<'a> {
    pub const KEYS: [u16; 5] = [b'h' as u16, b's' as u16, b'p' as u16, b'n' as u16, b'z' as u16];

    pub const SHOWN: [char; 5] = ['一', '丨', '丿', '丶', '乛'];

    /// Err for a table too big for the order's packed keys, as the Kotlin `require` has it.
    pub fn new(table: CodeTable<'a>, score: CharScore<'a>) -> Result<Self, String> {
        if table.size() >= 1 << INDEX_BITS {
            return Err(format!("{} entries", table.size()));
        }
        // a sort of plain longs: score negated (non-negative, so bits order as values), strokes, table order
        let mut keys: Vec<i64> = (0..table.size())
            .map(|i| {
                let s = score(&table.text(i));
                let s = if s.is_finite() { s } else { f32::NEG_INFINITY };
                let length = table.code_length(i).min((1 << LENGTH_BITS) - 1) as i64;
                ((float_to_int_bits(java_max(0.0, -s)) as i64) << 32) | (length << INDEX_BITS) | i as i64
            })
            .collect();
        keys.sort();
        let order = keys.iter().map(|k| (k & INDEX_MASK) as i32).collect();
        let mut keys: Vec<i64> =
            (0..table.size()).map(|i| ((table.text_char(i, 0) as i64) << INDEX_BITS) | i as i64).collect();
        keys.sort();
        let by_char = keys.iter().map(|k| (k & INDEX_MASK) as i32).collect();
        Ok(Strokes { table, score, order, by_char })
    }

    /// `order`: every entry, its character's likeliest first ([find]'s order).
    pub fn order(&self) -> &[i32] {
        &self.order
    }

    #[inline]
    fn char_at(&self, i: usize) -> u16 {
        self.table.text_char(self.by_char[i] as usize, 0)
    }

    /// `codePoints`: each entry's character as a code point, repeats as the table has them.
    pub fn code_points(&self) -> impl Iterator<Item = i32> + '_ {
        (0..self.table.size()).map(|e| {
            let c = self.table.text_char(e, 0);
            if (0xD800..0xDC00).contains(&c) && self.table.text_length(e) > 1 {
                let low = self.table.text_char(e, 1);
                if (0xDC00..0xE000).contains(&low) {
                    return 0x10000 + ((c as i32 - 0xD800) << 10) + (low as i32 - 0xDC00);
                }
            }
            c as i32
        })
    }

    fn first_of(&self, c: u16) -> usize {
        let (mut lo, mut hi) = (0, self.by_char.len());
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if self.char_at(mid) < c { lo = mid + 1 } else { hi = mid }
        }
        lo
    }

    // [c]'s entries
    fn entries_of(&self, c: u16) -> impl Iterator<Item = usize> + '_ {
        (self.first_of(c)..self.by_char.len())
            .take_while(move |&i| self.char_at(i) == c)
            .map(|i| self.by_char[i] as usize)
    }

    /// `startsWith`: whether [c] is written in an order starting with [strokes]; false if unknown or none drawn.
    pub fn starts_with(&self, c: u16, strokes: &[u16]) -> bool {
        if strokes.is_empty() {
            return false;
        }
        self.entries_of(c).any(|e| {
            self.table.code_length(e) >= strokes.len()
                && strokes.iter().enumerate().all(|(k, &s)| self.table.code_key(e, k) == s)
        })
    }

    /// `matches`: as [starts_with], [wildcard] standing for any one stroke; [whole]: an order of just as many.
    pub fn matches(&self, c: u16, pattern: &[u16], wildcard: u16, whole: bool) -> bool {
        if pattern.is_empty() {
            let at = self.first_of(c);
            return !whole && at < self.by_char.len() && self.char_at(at) == c;
        }
        self.entries_of(c).any(|e| self.entry_matches(e, pattern, wildcard, whole))
    }

    /// `entryMatches`.
    #[inline]
    pub fn entry_matches(&self, entry: usize, pattern: &[u16], wildcard: u16, whole: bool) -> bool {
        let length = self.table.code_length(entry);
        if if whole { length != pattern.len() } else { length < pattern.len() } {
            return false;
        }
        pattern.iter().enumerate().all(|(k, &p)| p == wildcard || self.table.code_key(entry, k) == p)
    }

    /// `scoreOf`.
    pub fn score_of(&self, text: &[u16]) -> f32 {
        (self.score)(text)
    }

    /// `ordersOf`: [c]'s orders as the table has them.
    pub fn orders_of(&self, c: u16) -> Vec<Vec<u16>> {
        self.entries_of(c).map(|e| self.table.code(e)).collect()
    }

    /// `find`: the characters whose strokes start with [strokes], likeliest first, each once.
    pub fn find(&self, strokes: &[u16]) -> Vec<Vec<u16>> {
        if strokes.is_empty() {
            return Vec::new();
        }
        let range = self.table.prefix_range(strokes);
        let mut left = range.len();
        let (mut seen, mut out) = (HashSet::new(), Vec::new());
        for &i in &self.order {
            if left == 0 {
                break;
            }
            if !range.contains(&(i as usize)) {
                continue;
            }
            left -= 1;
            let text = self.table.text(i as usize);
            if seen.insert(text.clone()) {
                out.push(text);
            }
        }
        out
    }

    /// `Strokes.shown`: strokes as the preedit draws them (一丨).
    pub fn shown(strokes: &[u16]) -> String {
        strokes.iter().filter_map(|&k| Self::KEYS.iter().position(|&x| x == k).map(|i| Self::SHOWN[i])).collect()
    }
}

/// What `StrokeLookup` (pinyin's 笔画查字) lists for the strokes typed after its key: [`Strokes::find`]'s
/// characters, less those [blocked] (held back, or blocked under these strokes).
pub fn lookup_found(strokes: &Strokes, input: &[u16], blocked: impl Fn(&[u16]) -> bool) -> Vec<Vec<u16>> {
    strokes.find(input).into_iter().filter(|t| !blocked(t)).collect()
}
