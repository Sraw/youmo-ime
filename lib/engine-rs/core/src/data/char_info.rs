// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{BitPacked, DataFile, Result, ensure};
use crate::stroke::{StrokeKeys, StrokeShape, Strokes};

/// A character's radical, strokes, parts and stroke order (`engine/charinfo.data`), `CharInfo` of
/// `engine/phrase/CharInfo.kt`. Read here for its mainland stroke orders, which 笔画 ranks by; the card's
/// entry (`CharInfo.of`) is not ported yet.
pub struct CharInfo<'a> {
    chars: BitPacked<'a>,
    part_chars: BitPacked<'a>,
    order_chars: BitPacked<'a>,
    order_start: BitPacked<'a>,
    orders: BitPacked<'a>,
}

mod section {
    pub const CHARS: i32 = 1;
    pub const RADICALS: i32 = 2;
    pub const RADICAL: i32 = 3;
    pub const STROKES: i32 = 4;
    pub const PART_CHARS: i32 = 5;
    pub const PART_START: i32 = 6;
    pub const PARTS: i32 = 7;
    pub const ORDER_CHARS: i32 = 8;
    pub const ORDER_START: i32 = 9;
    pub const ORDERS: i32 = 10;
}

impl<'a> CharInfo<'a> {
    /// `DataFile.KIND_CHAR_INFO`.
    pub const KIND: u32 = 5;
    /// `CharInfo.VERSION`.
    pub const VERSION: u32 = 3;

    /// `CharInfo.load`, its constructor's checks included.
    pub fn open(buf: &'a [u8], verify: bool) -> Result<Self> {
        use section::*;
        let file = DataFile::open(buf, Self::KIND, Self::VERSION, verify)?;
        let chars = file.bit_packed(CHARS)?;
        let radicals = file.bit_packed(RADICALS)?;
        let radical = file.bit_packed(RADICAL)?;
        let strokes = file.bit_packed(STROKES)?;
        let part_chars = file.bit_packed(PART_CHARS)?;
        let part_start = file.bit_packed(PART_START)?;
        let parts = file.bit_packed(PARTS)?;
        let order_chars = file.bit_packed(ORDER_CHARS)?;
        let order_start = file.bit_packed(ORDER_START)?;
        let orders = file.bit_packed(ORDERS)?;
        ensure!(
            radical.size == chars.size && strokes.size == chars.size,
            "character info disagrees with its characters"
        );
        radical.check_below("radicals", radicals.size as i32)?;
        ensure!(part_start.size == part_chars.size + 1, "parts disagree with their characters");
        part_start.check_runs("parts", 0, parts.size as i32)?;
        ensure!(order_start.size == order_chars.size + 1, "stroke orders disagree with their characters");
        order_start.check_runs("stroke orders", 0, orders.size as i32)?;
        orders.check_below("strokes", StrokeShape::ALL.len() as i32)?;
        Ok(CharInfo { chars, part_chars, order_chars, order_start, orders })
    }

    fn find(table: &BitPacked, code_point: i32) -> Option<usize> {
        let i = table.lower_bound(0, table.size, code_point);
        (i < table.size && table.get(i) == code_point).then_some(i)
    }

    // a stroke's [Strokes::KEYS] letter
    #[inline]
    fn key(&self, at: usize) -> u16 {
        Strokes::KEYS[StrokeShape::ALL[self.orders.get(at) as usize].kind() as usize - 1]
    }

    // the run of [code_point]'s order in [orders]
    fn order(&self, code_point: i32) -> Option<(usize, usize)> {
        let o = Self::find(&self.order_chars, code_point)?;
        Some((self.order_start.get(o) as usize, self.order_start.get(o + 1) as usize))
    }

    /// `orderKeys`: the mainland stroke order in [`Strokes::KEYS`] letters (行 ppshhs); None if unknown.
    pub fn order_keys(&self, code_point: i32) -> Option<Vec<u16>> {
        let (from, to) = self.order(code_point)?;
        Some((from..to).map(|i| self.key(i)).collect())
    }

    /// `orderStartsWith`: whether the stroke order starts with [keys]; None if unknown.
    pub fn order_starts_with(&self, code_point: i32, keys: &[u16]) -> Option<bool> {
        let (from, to) = self.order(code_point)?;
        if to - from < keys.len() {
            return Some(false);
        }
        Some(keys.iter().enumerate().all(|(i, &k)| self.key(from + i) == k))
    }

    /// `orderMatches`: whether the mainland order starts with [pattern] ([whole]: is just [pattern]), [wildcard]
    /// standing for any one stroke; None where this has no order for it.
    pub fn order_matches(&self, code_point: i32, pattern: &[u16], wildcard: u16, whole: bool) -> Option<bool> {
        let (from, to) = self.order(code_point)?;
        let length = to - from;
        if if whole { length != pattern.len() } else { length < pattern.len() } {
            return Some(false);
        }
        Some(pattern.iter().enumerate().all(|(i, &p)| p == wildcard || self.key(from + i) == p))
    }

    pub fn size(&self) -> usize {
        self.chars.size
    }

    pub fn taken(&self) -> usize {
        self.part_chars.size
    }
}

impl crate::stroke::Mainland for CharInfo<'_> {
    fn order_matches(&self, code_point: i32, pattern: &[u16], whole: bool) -> Option<bool> {
        CharInfo::order_matches(self, code_point, pattern, StrokeKeys::WILDCARD, whole)
    }

    fn order_starts_with(&self, code_point: i32, keys: &[u16]) -> Option<bool> {
        CharInfo::order_starts_with(self, code_point, keys)
    }
}
