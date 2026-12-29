// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{BitPacked, Bytes, DataError, DataFile, Result, ensure};
use std::collections::HashMap;
use std::ops::Range;

/// Strings as one run of UTF-16 units cut by offsets, read in place (`engine/data/StringTable.kt`).
#[derive(Clone, Copy)]
pub struct StringTable<'a> {
    offsets: BitPacked<'a>,
    chars: &'a [u8],
}

impl<'a> StringTable<'a> {
    pub fn new(offsets: BitPacked<'a>, chars: &'a [u8]) -> Result<Self> {
        ensure!(chars.len() % 2 == 0, "string table of {} bytes", chars.len());
        offsets.check_runs("string offsets", 0, (chars.len() / 2) as i32)?;
        Ok(StringTable { offsets, chars })
    }

    pub fn size(&self) -> usize {
        self.offsets.size - 1
    }

    #[inline]
    pub fn length(&self, i: usize) -> usize {
        (self.offsets.get(i + 1) - self.offsets.get(i)) as usize
    }

    #[inline]
    pub fn char(&self, i: usize, at: usize) -> u16 {
        let o = (self.offsets.get(i) as usize + at) * 2;
        u16::from_le_bytes([self.chars[o], self.chars[o + 1]])
    }

    /// String [i]'s UTF-16 as stored, little-endian: its offsets unpacked once for a walk of its units.
    #[inline]
    pub fn units(&self, i: usize) -> Units<'a> {
        let (start, end) = (self.offsets.get(i) as usize, self.offsets.get(i + 1) as usize);
        Units(&self.chars[start * 2..end * 2])
    }

    pub fn get(&self, i: usize) -> Vec<u16> {
        self.units(i).iter().collect()
    }

    /// `compare`: by UTF-16 unit, then length, as Kotlin's `String.compareTo`.
    pub fn compare(&self, i: usize, key: &[u16]) -> std::cmp::Ordering {
        let units = self.units(i);
        for (k, &c) in key.iter().enumerate().take(units.len()) {
            let d = units.at(k).cmp(&c);
            if d.is_ne() {
                return d;
            }
        }
        units.len().cmp(&key.len())
    }

    pub fn starts_with(&self, i: usize, prefix: &[u16]) -> bool {
        let units = self.units(i);
        units.len() >= prefix.len() && prefix.iter().enumerate().all(|(k, &c)| units.at(k) == c)
    }
}

/// One string of a [StringTable], read in place.
#[derive(Clone, Copy)]
pub struct Units<'a>(&'a [u8]);

impl Units<'_> {
    #[inline]
    pub fn len(&self) -> usize {
        self.0.len() / 2
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    #[inline]
    pub fn at(&self, k: usize) -> u16 {
        u16::from_le_bytes([self.0[2 * k], self.0[2 * k + 1]])
    }

    pub fn iter(&self) -> impl Iterator<Item = u16> + '_ {
        self.0.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]]))
    }
}

/// A compiled code table (五笔, 仓颉, ...), `engine/data/CodeTable.kt`: entries sorted by code, ties in source order.
pub struct CodeTable<'a> {
    /// In the meta section's order, as the Kotlin map keeps it: the 组词规则's order decides which applies.
    pub header: Vec<(String, String)>,
    pub rules: Vec<(String, String)>,
    // owned where dropping the table must free its file: a table cannot lend its own bytes, so it keeps places
    buf: Held<'a>,
    codes: Place,
    texts: Place,
}

// a [StringTable]'s sections in the file, and its offsets' form, read over them again at each use
struct Place {
    offsets: Range<usize>,
    form: BitPacked<'static>,
    chars: Range<usize>,
}

impl Place {
    #[inline]
    fn of(file: &DataFile, offsets: i32, chars: i32) -> Result<(Place, usize)> {
        let t = StringTable::new(file.bit_packed(offsets)?, file.section(chars)?)?;
        Ok((Place { offsets: file.span(offsets)?, form: t.offsets.over(&[]), chars: file.span(chars)? }, t.size()))
    }

    #[inline]
    fn over<'b>(&self, buf: &'b [u8]) -> StringTable<'b> {
        StringTable { offsets: self.form.over(&buf[self.offsets.clone()]), chars: &buf[self.chars.clone()] }
    }
}

pub mod section {
    pub const META: i32 = 1;
    pub const CODE_OFFSETS: i32 = 2;
    pub const CODE_CHARS: i32 = 3;
    pub const TEXT_OFFSETS: i32 = 4;
    pub const TEXT_CHARS: i32 = 5;
}

const HEADER: &str = "header.";
const RULE: &str = "rule.";
const MAX_META_BYTES: usize = 64 * 1024;

impl<'a> CodeTable<'a> {
    /// `CodeTable.VERSION`.
    pub const VERSION: u32 = 1;
    /// The kind of this `DataFile`, in its header.
    pub const KIND: u32 = 2;

    /// `CodeTable.load`.
    pub fn open(buf: &'a [u8], verify: bool) -> Result<Self> {
        Self::read(Held::Borrowed(buf), verify)
    }

    fn read(buf: Held<'a>, verify: bool) -> Result<Self> {
        use section::*;
        let file = DataFile::open(&buf, Self::KIND, Self::VERSION, verify)?;
        let (codes, code_count) = Place::of(&file, CODE_OFFSETS, CODE_CHARS)?;
        let (texts, text_count) = Place::of(&file, TEXT_OFFSETS, TEXT_CHARS)?;
        let meta = ordered_meta(file.section(META)?)?;
        let part = |prefix: &str| -> Vec<(String, String)> {
            meta.iter().filter_map(|(k, v)| k.strip_prefix(prefix).map(|k| (k.to_string(), v.clone()))).collect()
        };
        let (header, rules) = (part(HEADER), part(RULE));
        ensure!(code_count == text_count, "{code_count} codes for {text_count} texts");
        Ok(CodeTable { header, rules, buf, codes, texts })
    }

    /// What tells its file from any other.
    pub fn identity(&self) -> u32 {
        DataFile::identity(&self.buf)
    }

    /// For a loop over many entries: the view made once, not at each unit.
    #[inline]
    pub fn codes(&self) -> StringTable<'_> {
        self.codes.over(&self.buf)
    }

    #[inline]
    pub fn texts(&self) -> StringTable<'_> {
        self.texts.over(&self.buf)
    }

    pub fn header(&self, key: &str) -> Option<&str> {
        self.header.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }

    pub fn size(&self) -> usize {
        self.codes.form.size - 1
    }

    pub fn code(&self, i: usize) -> Vec<u16> {
        self.codes().get(i)
    }

    pub fn text(&self, i: usize) -> Vec<u16> {
        self.texts().get(i)
    }

    pub fn text_length(&self, i: usize) -> usize {
        self.texts().length(i)
    }

    pub fn text_char(&self, i: usize, at: usize) -> u16 {
        self.texts().char(i, at)
    }

    pub fn code_length(&self, i: usize) -> usize {
        self.codes().length(i)
    }

    pub fn code_key(&self, i: usize, at: usize) -> u16 {
        self.codes().char(i, at)
    }

    /// Whether entry [i]'s text is [text], without making it.
    pub fn text_is(&self, i: usize, text: &[u16]) -> bool {
        let texts = self.texts();
        texts.length(i) == text.len() && texts.starts_with(i, text)
    }

    /// `prefixRange`: the entries whose code starts with [prefix], as `[start, end)`.
    pub fn prefix_range(&self, prefix: &[u16]) -> Range<usize> {
        let codes = self.codes();
        let from = lower_bound(&codes, prefix);
        let (mut lo, mut hi) = (from, codes.size());
        while lo < hi {
            let mid = (lo + hi) >> 1;
            if codes.starts_with(mid, prefix) { lo = mid + 1 } else { hi = mid }
        }
        from..lo
    }

    /// Of [range], entries alike in their first [at] units, those whose next is [c].
    pub fn going_on(&self, range: &Range<usize>, at: usize, c: u16) -> Range<usize> {
        let codes = self.codes();
        let next = |i: usize| {
            let code = codes.units(i);
            (code.len() > at).then(|| code.at(at))
        };
        let first = |from: usize, before: &dyn Fn(Option<u16>) -> bool| {
            let (mut lo, mut hi) = (from, range.end);
            while lo < hi {
                let mid = (lo + hi) >> 1;
                if before(next(mid)) { lo = mid + 1 } else { hi = mid }
            }
            lo
        };
        let from = first(range.start, &|u| u < Some(c));
        from..first(from, &|u| u <= Some(c))
    }

    /// `exactRange`.
    pub fn exact_range(&self, code: &[u16]) -> Range<usize> {
        let range = self.prefix_range(code);
        let codes = self.codes();
        let mut end = range.start;
        while end < range.end && codes.length(end) == code.len() {
            end += 1;
        }
        range.start..end
    }
}

impl CodeTable<'_> {
    /// The table file's bytes, as read.
    pub fn bytes(&self) -> &[u8] {
        &self.buf
    }

    /// The bytes it keeps, to hand another thread; None where they are lent.
    pub fn kept(&self) -> Option<&Bytes> {
        match &self.buf {
            Held::Owned(b) => Some(b),
            Held::Borrowed(_) => None,
        }
    }
}

impl CodeTable<'static> {
    /// [CodeTable::open] over bytes it keeps: dropping the table frees them.
    pub fn owning(buf: impl Into<Bytes>, verify: bool) -> Result<Self> {
        Self::read(Held::Owned(buf.into()), verify)
    }
}

// a table's bytes, lent or its own
enum Held<'a> {
    Borrowed(&'a [u8]),
    Owned(Bytes),
}

impl std::ops::Deref for Held<'_> {
    type Target = [u8];

    fn deref(&self) -> &[u8] {
        match self {
            Held::Borrowed(b) => b,
            Held::Owned(b) => b,
        }
    }
}

fn lower_bound(codes: &StringTable, key: &[u16]) -> usize {
    let (mut lo, mut hi) = (0, codes.size());
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if codes.compare(mid, key).is_lt() { lo = mid + 1 } else { hi = mid }
    }
    lo
}

/// `DataFile.meta` in its lines' order: a key listed twice keeps its first place and its last value, as Kotlin's
/// `associate` does; bytes that are not UTF-8 read as U+FFFD, as `String(bytes, UTF_8)`.
fn ordered_meta(s: &[u8]) -> Result<Vec<(String, String)>> {
    ensure!(s.len() <= MAX_META_BYTES, "meta section of {} bytes", s.len());
    let text = String::from_utf8_lossy(s);
    let mut out: Vec<(String, String)> = Vec::new();
    // each key's place in out: a scan of out per line was quadratic in a long meta
    let mut at: HashMap<&str, usize> = HashMap::new();
    for line in text.split('\n').filter(|l| !l.is_empty()) {
        let Some(eq) = line.find('=') else {
            return Err(DataError(format!("bad meta line \"{line}\"")));
        };
        let (k, v) = (&line[..eq], &line[eq + 1..]);
        match at.get(k) {
            Some(&i) => out[i].1 = v.to_string(),
            None => {
                at.insert(k, out.len());
                out.push((k.to_string(), v.to_string()));
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::data::bits::tests::packed;
    use crate::data::file::tests::container;

    pub(crate) fn utf16(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// `CodeTable.Builder.build`'s bytes: entries sorted by code (stably), the meta in order.
    pub(crate) fn table(meta: &str, entries: &[(&str, &str)]) -> Vec<u8> {
        table_of_units(meta, entries.iter().map(|(c, t)| (utf16(c), utf16(t))).collect())
    }

    /// [table] of texts that may be no whole characters.
    pub(crate) fn table_of_units(meta: &str, mut sorted: Vec<(Vec<u16>, Vec<u16>)>) -> Vec<u8> {
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        let strings = |texts: bool| {
            let mut offsets = vec![0u32];
            let mut chars = Vec::new();
            for e in &sorted {
                let s = if texts { &e.1 } else { &e.0 };
                s.iter().for_each(|c| chars.extend_from_slice(&c.to_le_bytes()));
                offsets.push(offsets.last().unwrap() + s.len() as u32);
            }
            let width = 32 - offsets.last().unwrap().leading_zeros().min(31);
            (packed(width.max(1), &offsets), chars)
        };
        let (co, cc) = strings(false);
        let (to, tc) = strings(true);
        container(2, 1, &[(1, meta.as_bytes().to_vec()), (2, co), (3, cc), (4, to), (5, tc)])
    }

    #[test]
    fn reads_codes_in_order() {
        let buf = table(
            "header.键码=abc\nrule.e2=p11+p21\nheader.码长=3\n",
            &[("ab", "甲"), ("a", "乙"), ("abc", "丙"), ("ab", "丁"), ("b", "戊")],
        );
        let t = CodeTable::open(&buf, true).unwrap();
        assert_eq!(t.header, vec![("键码".into(), "abc".into()), ("码长".into(), "3".into())]);
        assert_eq!(t.rules, vec![("e2".into(), "p11+p21".into())]);
        assert_eq!(t.size(), 5);
        assert_eq!(t.prefix_range(&utf16("ab")), 1..4);
        assert_eq!(t.exact_range(&utf16("ab")), 1..3);
        assert_eq!(t.text(1), utf16("甲"));
        assert_eq!(t.text(2), utf16("丁"));
        assert!(t.prefix_range(&utf16("c")).is_empty());
        let owned = CodeTable::owning(buf.clone(), true).unwrap();
        assert_eq!(owned.exact_range(&utf16("ab")), 1..3);
        assert_eq!((0..5).map(|i| owned.text(i)).collect::<Vec<_>>(), (0..5).map(|i| t.text(i)).collect::<Vec<_>>());
    }

    #[test]
    fn a_key_listed_twice_keeps_its_first_place_and_last_value() {
        let meta = ordered_meta(b"b=1\na=2\nb=3\nc=\xff\n").unwrap();
        let kv = |k: &str, v: &str| (k.to_string(), v.to_string());
        assert_eq!(meta, [kv("b", "3"), kv("a", "2"), kv("c", "\u{fffd}")]);
    }
}
