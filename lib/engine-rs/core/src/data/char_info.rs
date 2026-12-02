// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{BitPacked, DataFile, Result, ensure};
use crate::stroke::{StrokeKeys, StrokeShape, Strokes};

/// A character's radical, strokes, parts and stroke order (`engine/charinfo.data`), `CharInfo` of
/// `engine/phrase/CharInfo.kt`: its card's [entry](Self::of), and the mainland stroke orders 笔画 ranks by. The
/// writer (`CharInfoBuilder`) stays Kotlin: the pack is built on the JVM.
pub struct CharInfo<'a> {
    chars: BitPacked<'a>,
    radicals: BitPacked<'a>,
    radical: BitPacked<'a>,
    strokes: BitPacked<'a>,
    part_chars: BitPacked<'a>,
    part_start: BitPacked<'a>,
    parts: BitPacked<'a>,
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

/// `CharInfo.Entry`: [radical] as the mainland writes it (江 氵); [strokes] 0 if unknown; [parts] None if not
/// decomposed; [order] stroke shapes, None if unknown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CharEntry {
    pub radical: String,
    pub strokes: i32,
    pub parts: Option<Vec<String>>,
    pub order: Option<Vec<StrokeShape>>,
}

// `String(Character.toChars(cp))`; a surrogate or a number past Unicode, which no file built has, as U+FFFD
fn char_string(cp: i32) -> String {
    char::from_u32(cp as u32).unwrap_or(char::REPLACEMENT_CHARACTER).to_string()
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
        Ok(CharInfo {
            chars,
            radicals,
            radical,
            strokes,
            part_chars,
            part_start,
            parts,
            order_chars,
            order_start,
            orders,
        })
    }

    fn find(table: &BitPacked, code_point: i32) -> Option<usize> {
        let i = table.lower_bound(0, table.size, code_point);
        (i < table.size && table.get(i) == code_point).then_some(i)
    }

    /// `of`: None for one without a Unihan radical (not Han).
    pub fn of(&self, code_point: i32) -> Option<CharEntry> {
        let i = Self::find(&self.chars, code_point)?;
        let parts = Self::find(&self.part_chars, code_point).map(|p| {
            (self.part_start.get(p) as usize..self.part_start.get(p + 1) as usize)
                .map(|at| char_string(self.parts.get(at)))
                .collect()
        });
        let order = self
            .order(code_point)
            .map(|(from, to)| (from..to).map(|at| StrokeShape::ALL[self.orders.get(at) as usize]).collect());
        Some(CharEntry {
            radical: char_string(self.radicals.get(self.radical.get(i) as usize)),
            strokes: self.strokes.get(i),
            parts,
            order,
        })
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
