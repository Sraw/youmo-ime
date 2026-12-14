// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::float_to_int_bits;
use crate::data::{CodeTable, PinyinData, WordIndex, java_max};
use std::cell::OnceCell;
use std::collections::HashSet;

/// A character's score by its text, as `EngineAssets.strokes` hands it: the model's unigram, -inf for none.
pub type CharScore<'a> = Box<dyn Fn(&[u16]) -> f32 + 'a>;

/// Characters by their strokes typed `h s p n z` (点 is 捺), one order each, `Strokes` of `engine/stroke/Strokes.kt`: those
/// starting so, commonest first by [score], unknown ones after by fewest strokes. The likeliest-first order and
/// the index by character are made at their first need, as the Kotlin one makes them at the first stroke.
pub struct Strokes<'a> {
    pub table: CodeTable<'a>,
    score: CharScore<'a>,
    order: OnceCell<Vec<i32>>,
    by_char: OnceCell<Vec<i32>>,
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
        Ok(Strokes { table, score, order: OnceCell::new(), by_char: OnceCell::new() })
    }

    /// Whether the order and the index by character are made.
    pub fn is_made(&self) -> bool {
        self.order.get().is_some() && self.by_char.get().is_some()
    }

    /// Makes the order and the index by character now rather than at the first stroke.
    pub fn warm_up(&self) {
        self.order();
        self.by_char();
    }

    fn by_char(&self) -> &[i32] {
        self.by_char.get_or_init(|| {
            let mut keys: Vec<i64> =
                (0..self.table.size()).map(|i| ((self.code_point(i) as i64) << INDEX_BITS) | i as i64).collect();
            keys.sort();
            keys.iter().map(|k| (k & INDEX_MASK) as i32).collect()
        })
    }

    /// `order`: every entry, its character's likeliest first ([find]'s order).
    pub fn order(&self) -> &[i32] {
        self.order.get_or_init(|| self.make_order())
    }

    fn make_order(&self) -> Vec<i32> {
        let (table, score) = (&self.table, &self.score);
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
        keys.iter().map(|k| (k & INDEX_MASK) as i32).collect()
    }

    #[inline]
    fn char_at(&self, i: usize) -> i32 {
        self.code_point(self.by_char()[i] as usize)
    }

    /// Entry [e]'s character as a code point: a character past the BMP is two units.
    pub fn code_point(&self, e: usize) -> i32 {
        let c = self.table.text_char(e, 0);
        if (0xD800..0xDC00).contains(&c) && self.table.text_length(e) > 1 {
            let low = self.table.text_char(e, 1);
            if (0xDC00..0xE000).contains(&low) {
                return 0x10000 + ((c as i32 - 0xD800) << 10) + (low as i32 - 0xDC00);
            }
        }
        c as i32
    }

    /// `codePoints`: each entry's character as a code point, as the table has them.
    pub fn code_points(&self) -> impl Iterator<Item = i32> + '_ {
        (0..self.table.size()).map(|e| self.code_point(e))
    }

    fn first_of(&self, c: i32) -> usize {
        let (mut lo, mut hi) = (0, self.by_char().len());
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if self.char_at(mid) < c { lo = mid + 1 } else { hi = mid }
        }
        lo
    }

    // [c]'s entries
    fn entries_of(&self, c: i32) -> impl Iterator<Item = usize> + '_ {
        (self.first_of(c)..self.by_char().len())
            .take_while(move |&i| self.char_at(i) == c)
            .map(|i| self.by_char()[i] as usize)
    }

    /// `startsWith`: whether code point [c] is written in an order starting with [strokes]; false if unknown or
    /// none drawn.
    pub fn starts_with(&self, c: i32, strokes: &[u16]) -> bool {
        if strokes.is_empty() {
            return false;
        }
        let codes = self.table.codes();
        self.entries_of(c).any(|e| codes.starts_with(e, strokes))
    }

    /// `matches`: as [starts_with], [wildcard] standing for any one stroke; [whole]: an order of just as many.
    pub fn matches(&self, c: i32, pattern: &[u16], wildcard: u16, whole: bool) -> bool {
        if pattern.is_empty() {
            let at = self.first_of(c);
            return !whole && at < self.by_char().len() && self.char_at(at) == c;
        }
        self.entries_of(c).any(|e| self.entry_matches(e, pattern, wildcard, whole))
    }

    /// `entryMatches`.
    #[inline]
    pub fn entry_matches(&self, entry: usize, pattern: &[u16], wildcard: u16, whole: bool) -> bool {
        let code = self.table.codes().units(entry);
        if if whole { code.len() != pattern.len() } else { code.len() < pattern.len() } {
            return false;
        }
        pattern.iter().enumerate().all(|(k, &p)| p == wildcard || code.at(k) == p)
    }

    /// `scoreOf`.
    pub fn score_of(&self, text: &[u16]) -> f32 {
        (self.score)(text)
    }

    /// `ordersOf`: [c]'s orders as the table has them.
    pub fn orders_of(&self, c: i32) -> Vec<Vec<u16>> {
        self.entries_of(c).map(|e| self.table.code(e)).collect()
    }

    /// `find`: the characters whose strokes start with [strokes], likeliest first, each once; made as taken, as
    /// Kotlin's sequence: the first stroke alone spans most of the table, of which a page is shown.
    pub fn find(&self, strokes: &[u16]) -> impl Iterator<Item = Vec<u16>> + '_ {
        let (range, order) =
            if strokes.is_empty() { (0..0, &[][..]) } else { (self.table.prefix_range(strokes), self.order()) };
        let in_range = range.len();
        let mut seen = HashSet::new();
        order
            .iter()
            .map(|&i| i as usize)
            .filter(move |i| range.contains(i))
            .take(in_range)
            .map(|i| self.table.text(i))
            .filter(move |t| seen.insert(t.clone()))
    }

    /// `Strokes.shown`: strokes as the preedit draws them (一丨).
    pub fn shown(strokes: &[u16]) -> String {
        strokes.iter().filter_map(|&k| Self::KEYS.iter().position(|&x| x == k).map(|i| Self::SHOWN[i])).collect()
    }
}

/// A character's score as `EngineAssets.strokes` gives the table: its unigram, -inf for one the model lacks.
pub fn char_score<'p, 'a>(data: &'p PinyinData<'a>, index: &'p WordIndex<'p, 'a>) -> CharScore<'p> {
    Box::new(move |text: &[u16]| {
        let id = index.find(text);
        if id < 0 { f32::NEG_INFINITY } else { data.model.score1(id) }
    })
}

/// What `StrokeLookup` (pinyin's 笔画查字) lists for the strokes typed after its key: [`Strokes::find`]'s
/// characters, less those [blocked] (held back, or blocked under these strokes).
pub fn lookup_found(strokes: &Strokes, input: &[u16], blocked: impl Fn(&[u16]) -> bool) -> Vec<Vec<u16>> {
    strokes.find(input).filter(|t| !blocked(t)).collect()
}
