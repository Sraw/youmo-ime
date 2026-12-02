// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{DataFile, Result, Vocabulary, ensure};
use std::collections::HashMap;
use std::ops::Range;

/// A compiled code table (五笔, 仓颉, 笔画's `stroke.data`), `CodeTable` of `engine/data/CodeTable.kt`: entries
/// sorted by code, ties in source order. Codes and texts are UTF-16 string tables, as [`Vocabulary`] reads one.
pub struct CodeTable<'a> {
    pub header: HashMap<String, String>,
    pub rules: HashMap<String, String>,
    codes: Vocabulary<'a>,
    texts: Vocabulary<'a>,
}

mod section {
    pub const META: i32 = 1;
    pub const CODE_OFFSETS: i32 = 2;
    pub const CODE_CHARS: i32 = 3;
    pub const TEXT_OFFSETS: i32 = 4;
    pub const TEXT_CHARS: i32 = 5;
}

impl<'a> CodeTable<'a> {
    /// `DataFile.KIND_TABLE`.
    pub const KIND: u32 = 2;
    /// `CodeTable.VERSION`.
    pub const VERSION: u32 = 1;

    /// `CodeTable.load`: [verify] checks every section's checksum first.
    pub fn open(buf: &'a [u8], verify: bool) -> Result<Self> {
        use section::*;
        let file = DataFile::open(buf, Self::KIND, Self::VERSION, verify)?;
        let codes = Vocabulary::new(file.bit_packed(CODE_OFFSETS)?, file.section(CODE_CHARS)?)?;
        let texts = Vocabulary::new(file.bit_packed(TEXT_OFFSETS)?, file.section(TEXT_CHARS)?)?;
        let meta = file.meta(META)?;
        let part = |prefix: &str| -> HashMap<String, String> {
            meta.iter().filter_map(|(k, v)| k.strip_prefix(prefix).map(|k| (k.to_string(), v.clone()))).collect()
        };
        let (header, rules) = (part("header."), part("rule."));
        ensure!(codes.size() == texts.size(), "{} codes for {} texts", codes.size(), texts.size());
        Ok(CodeTable { header, rules, codes, texts })
    }

    pub fn size(&self) -> usize {
        self.codes.size()
    }

    pub fn code(&self, index: usize) -> Vec<u16> {
        self.codes.utf16(index)
    }

    pub fn text(&self, index: usize) -> Vec<u16> {
        self.texts.utf16(index)
    }

    pub fn text_length(&self, index: usize) -> usize {
        self.texts.length(index)
    }

    #[inline]
    pub fn text_char(&self, index: usize, at: usize) -> u16 {
        self.texts.char_at(index, at)
    }

    #[inline]
    pub fn code_length(&self, index: usize) -> usize {
        self.codes.length(index)
    }

    #[inline]
    pub fn code_key(&self, index: usize, at: usize) -> u16 {
        self.codes.char_at(index, at)
    }

    /// The entries whose code starts with [prefix].
    pub fn prefix_range(&self, prefix: &[u16]) -> Range<usize> {
        let from = self.lower_bound(prefix);
        let (mut lo, mut hi) = (from, self.size());
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if self.codes.starts_with(mid, prefix) { lo = mid + 1 } else { hi = mid }
        }
        from..lo
    }

    /// The entries whose code is just [code].
    pub fn exact_range(&self, code: &[u16]) -> Range<usize> {
        let range = self.prefix_range(code);
        let mut end = range.start;
        while end < range.end && self.codes.length(end) == code.len() {
            end += 1;
        }
        range.start..end
    }

    fn lower_bound(&self, key: &[u16]) -> usize {
        let (mut lo, mut hi) = (0, self.size());
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if self.compare(mid, key).is_lt() { lo = mid + 1 } else { hi = mid }
        }
        lo
    }

    // StringTable.compare: by UTF-16 unit, then length
    fn compare(&self, i: usize, key: &[u16]) -> std::cmp::Ordering {
        let n = self.codes.length(i);
        for (k, &c) in key.iter().enumerate().take(n) {
            let d = self.codes.char_at(i, k).cmp(&c);
            if d.is_ne() {
                return d;
            }
        }
        n.cmp(&key.len())
    }
}
