// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `CharSelectData` and `CharNames`: fcitx's `charselectdata.cpp` on its `charselectdata` file, what Unicode input
//! searches and names characters with.

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::sync::OnceLock;

/// `CharNames`: the names of ranges the file does not list one by one; `{}` takes the code point (hex, upper case)
/// or the Hangul syllable's jamo.
#[derive(Clone, Debug)]
pub struct CharNames {
    pub cjk_ideograph: String,
    pub hangul_syllable: String,
    pub non_private_high_surrogate: String,
    pub private_high_surrogate: String,
    pub low_surrogate: String,
    pub private_use: String,
    pub tangut_ideograph: String,
    pub plane15_private_use: String,
    pub plane16_private_use: String,
    pub not_assigned: String,
}

impl Default for CharNames {
    fn default() -> Self {
        Self {
            cjk_ideograph: "CJK UNIFIED IDEOGRAPH-{}".into(),
            hangul_syllable: "HANGUL SYLLABLE {}".into(),
            non_private_high_surrogate: "<Non Private Use High Surrogate>".into(),
            private_high_surrogate: "<Private Use High Surrogate>".into(),
            low_surrogate: "<Low Surrogate>".into(),
            private_use: "<Private Use>".into(),
            tangut_ideograph: "TANGUT IDEOGRAPH-{}".into(),
            plane15_private_use: "<Plane 15 Private Use>".into(),
            plane16_private_use: "<Plane 16 Private Use>".into(),
            not_assigned: "<not assigned>".into(),
        }
    }
}

// flat, as a map of vectors cost the iOS keyboard some 20 MB: each word once, ordered ignoring ASCII case, as where it
// starts (past the data's end: in `extra`) and its length; word i's code points are chars[ends[i - 1]..ends[i]]
struct Index {
    words: Vec<(u32, u32)>,
    ends: Vec<u32>,
    chars: Vec<u32>,
    extra: Vec<u8>,
}

// a word's place, as Index's words, and a code point it names
type Posting = (u32, u32, u32);

impl Index {
    fn word<'a>(&'a self, data: &'a [u8], i: usize) -> &'a [u8] {
        word_in(data, &self.extra, self.words[i])
    }

    fn chars(&self, i: usize) -> &[u32] {
        let from = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.chars[from..self.ends[i] as usize]
    }
}

fn word_in<'a>(data: &'a [u8], extra: &'a [u8], (at, len): (u32, u32)) -> &'a [u8] {
    let (at, len) = (at as usize, len as usize);
    match at.checked_sub(data.len()) {
        Some(e) => &extra[e..e + len],
        None => &data[at..at + len],
    }
}

/// `CharSelectData`.
pub struct CharSelectData {
    data: Vec<u8>,
    names: CharNames,
    // OnceLock: prepare() on a background thread, a find() meanwhile waits for it
    index: OnceLock<Index>,
}

const DETAIL_LISTS: [(usize, usize); 4] = [(8, 4), (13, 9), (18, 14), (23, 19)];

const JAMO_L: [&str; 19] =
    ["G", "GG", "N", "D", "DD", "R", "M", "B", "BB", "S", "SS", "", "J", "JJ", "C", "K", "T", "P", "H"];
const JAMO_V: [&str; 21] = [
    "A", "AE", "YA", "YAE", "EO", "E", "YEO", "YE", "O", "WA", "WAE", "OE", "YO", "U", "WEO", "WE", "WI", "YU", "EU",
    "YI", "I",
];
const JAMO_T: [&str; 28] = [
    "", "G", "GG", "GS", "N", "NJ", "NH", "D", "L", "LG", "LM", "LB", "LS", "LT", "LP", "LH", "M", "B", "BS", "S",
    "SS", "NG", "J", "C", "K", "T", "P", "H",
];

fn is_whitespace(c: u8) -> bool {
    c == b' ' || (b'\t'..=b'\r').contains(&c)
}

/// `strcasecmp` on UTF-8: bytes with ASCII folded, which orders as code points do.
fn case_insensitive(a: &[u8], b: &[u8]) -> Ordering {
    a.iter().map(u8::to_ascii_lowercase).cmp(b.iter().map(u8::to_ascii_lowercase))
}

/// `stringutils::split(s, FCITX_WHITESPACE)`: empty words skipped.
fn split_whitespace(s: &[u8]) -> impl Iterator<Item = &[u8]> {
    s.split(|&c| is_whitespace(c)).filter(|w| !w.is_empty())
}

/// `Simplified`: each whitespace run becomes one space; nothing trimmed.
fn simplify(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    for &c in s.as_bytes() {
        if !is_whitespace(c) {
            out.push(c);
        } else if out.last() != Some(&b' ') {
            out.push(b' ');
        }
    }
    out
}

/// `IsHexString`: `0x`, `0X`, `u+` or `U+`, then hex digits, six characters at least.
fn is_hex_string(s: &[u8]) -> bool {
    s.len() >= 6 && matches!(&s[..2], b"0x" | b"0X" | b"u+" | b"U+") && s[2..].iter().all(u8::is_ascii_hexdigit)
}

/// `std::stoul` with `end == s.size()`, cast to `uint32_t` (a minus wraps); None where fcitx catches or `end` falls
/// short.
fn stoul(s: &[u8], base: u32) -> Option<u32> {
    let mut i = 0;
    let negative = s.first() == Some(&b'-');
    if matches!(s.first(), Some(b'+' | b'-')) {
        i = 1;
    }
    if base == 16
        && i + 2 < s.len()
        && s[i] == b'0'
        && s[i + 1].eq_ignore_ascii_case(&b'x')
        && s[i + 2].is_ascii_hexdigit()
    {
        i += 2;
    }
    let digits = &s[i..];
    if digits.is_empty() {
        return None;
    }
    let mut value: u64 = 0;
    for &c in digits {
        let d = (c as char).to_digit(base)?;
        value = value.checked_mul(base as u64)?.checked_add(d as u64)?;
    }
    Some(if negative { value.wrapping_neg() } else { value } as u32)
}

/// A `charselectdata` whose header does not fit it.
#[derive(Debug, PartialEq, Eq)]
pub struct BadCharSelectData;

const HEADER: usize = 40;

impl CharSelectData {
    /// The text pack's `charselectdata`; one whose header points past its end is refused. Past the header every
    /// read is bounded, so a corrupt body reads as missing names rather than a panic.
    pub fn new(data: Vec<u8>, names: CharNames) -> Result<Self, BadCharSelectData> {
        let d = Self { data, names, index: OnceLock::new() };
        let len = d.data.len();
        let sections = [(d.u32(4), d.u32(8)), (d.u32(12), d.u32(16)), (d.u32(36), len)];
        if len >= HEADER && sections.iter().all(|&(begin, end)| begin <= end && end <= len) {
            Ok(d)
        } else {
            Err(BadCharSelectData)
        }
    }

    /// So that the first [`find`](Self::find) does not wait for it.
    pub fn prepare(&self) {
        self.index();
    }

    fn u32(&self, at: usize) -> usize {
        self.data.get(at..at.saturating_add(4)).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize)
    }

    fn byte(&self, at: usize) -> u8 {
        self.data.get(at).copied().unwrap_or(0)
    }

    fn c_string(&self, at: usize) -> &[u8] {
        // past the end, the empty slice there: it still has a place in the data
        let rest = &self.data[at.min(self.data.len())..];
        &rest[..rest.iter().position(|&b| b == 0).unwrap_or(rest.len())]
    }

    fn index(&self) -> &Index {
        self.index.get_or_init(|| {
            let (mut postings, extra) = self.create_index();
            let word = |p: &Posting| word_in(&self.data, &extra, (p.0, p.1));
            postings.sort_unstable_by(|a, b| {
                case_insensitive(word(a), word(b)).then_with(|| word(a).cmp(word(b))).then(a.2.cmp(&b.2))
            });
            let (mut words, mut ends, mut chars) = (Vec::new(), Vec::new(), Vec::with_capacity(postings.len()));
            for (i, p) in postings.iter().enumerate() {
                let new = i == 0 || word(&postings[i - 1]) != word(p);
                if new {
                    if i > 0 {
                        ends.push(chars.len() as u32);
                    }
                    words.push((p.0, p.1));
                }
                if new || chars.last() != Some(&p.2) {
                    chars.push(p.2);
                }
            }
            if !postings.is_empty() {
                ends.push(chars.len() as u32);
            }
            drop(postings);
            words.shrink_to_fit();
            ends.shrink_to_fit();
            chars.shrink_to_fit();
            Index { words, ends, chars, extra }
        })
    }

    // [text]'s words as postings of [unicode]; [at]: where [text] starts, as Index's words
    fn append_words(postings: &mut Vec<Posting>, unicode: u32, text: &[u8], at: usize) {
        for w in split_whitespace(text) {
            let start = at + (w.as_ptr() as usize - text.as_ptr() as usize);
            postings.push((start as u32, w.len() as u32, unicode));
        }
    }

    // where [text], a slice of the data, starts in it
    fn at(&self, text: &[u8]) -> usize {
        text.as_ptr() as usize - self.data.as_ptr() as usize
    }

    /// `createIndex`.
    fn create_index(&self) -> (Vec<Posting>, Vec<u8>) {
        let (mut postings, mut extra) = (Vec::new(), Vec::new());
        let (name_begin, name_end) = (self.u32(4), self.u32(8));
        for pos in 0..name_end.saturating_sub(name_begin) / 8 {
            let r = name_begin + pos * 8;
            let name = self.c_string(self.u32(r + 4) + 1);
            Self::append_words(&mut postings, self.u32(r) as u32, name, self.at(name));
        }
        let (details_begin, details_end) = (self.u32(12), self.u32(16));
        for pos in 0..details_end.saturating_sub(details_begin) / 29 {
            let r = details_begin + pos * 29;
            // fcitx reads the record's code point as 32 bits here and as 16 elsewhere
            let unicode = self.u32(r) as u32;
            // aliases, notes, approximate equivalents, equivalents: (count byte, offset) pairs
            for (count_at, offset_at) in DETAIL_LISTS {
                let mut offset = self.u32(r + offset_at);
                for _ in 0..self.byte(r + count_at) {
                    let s = self.c_string(offset);
                    Self::append_words(&mut postings, unicode, s, self.at(s));
                    offset += s.len() + 1;
                }
            }
            // "see also": fcitx advances the equivalents' offset instead, so every entry indexes the first code point
            let see_also = self.u32(r + 24);
            let c = u16::from_le_bytes([self.byte(see_also), self.byte(see_also + 1)]);
            for _ in 0..self.byte(r + 28) {
                let at = self.data.len() + extra.len();
                let hex = format!("{c:04x}");
                Self::append_words(&mut postings, unicode, hex.as_bytes(), at);
                extra.extend_from_slice(hex.as_bytes());
            }
        }
        let unihan_begin = self.u32(36);
        for pos in 0..self.data.len().saturating_sub(unihan_begin) / 32 {
            let r = unihan_begin + pos * 32;
            let unicode = self.u32(r) as u32;
            for j in 0..7 {
                let offset = self.u32(r + 4 + j * 4);
                if offset != 0 {
                    let s = self.c_string(offset);
                    Self::append_words(&mut postings, unicode, s, self.at(s));
                }
            }
        }
        (postings, extra)
    }

    /// `name`.
    pub fn name(&self, unicode: u32) -> String {
        let n = &self.names;
        let result = match unicode {
            0x3400..=0x4DBF
            | 0x4E00..=0x9FFF
            | 0x20000..=0x2A6DF
            | 0x2A700..=0x2B739
            | 0x2B740..=0x2B81D
            | 0x2B820..=0x2CEA1
            | 0x2CEB0..=0x2EBE0
            | 0x2EBF0..=0x2EE5D
            | 0x30000..=0x3134A
            | 0x31350..=0x323AF => n.cjk_ideograph.replacen("{}", &format!("{unicode:X}"), 1),
            0xAC00..=0xD7AF => self.hangul(unicode),
            0xD800..=0xDB7F => n.non_private_high_surrogate.clone(),
            0xDB80..=0xDBFF => n.private_high_surrogate.clone(),
            0xDC00..=0xDFFF => n.low_surrogate.clone(),
            0xE000..=0xF8FF => n.private_use.clone(),
            0x17000..=0x187F7 | 0x18D00..=0x18D08 => n.tangut_ideograph.replacen("{}", &format!("{unicode:X}"), 1),
            0xF0000..=0xFFFFD => n.plane15_private_use.clone(),
            0x100000..=0x10FFFD => n.plane16_private_use.clone(),
            _ => self.listed_name(unicode),
        };
        if result.is_empty() { n.not_assigned.clone() } else { result }
    }

    /// UAX #15's syllable name; past the last syllable, none.
    fn hangul(&self, unicode: u32) -> String {
        let s = (unicode - 0xAC00) as usize;
        if s >= 19 * 21 * 28 {
            return String::new();
        }
        let jamo = [JAMO_L[s / (21 * 28)], JAMO_V[s % (21 * 28) / 28], JAMO_T[s % 28]].concat();
        self.names.hangul_syllable.replacen("{}", &jamo, 1)
    }

    fn listed_name(&self, unicode: u32) -> String {
        let begin = self.u32(4);
        let (mut min, mut max) = (0, (self.u32(8).saturating_sub(begin)) / 8);
        while min < max {
            let mid = (min + max) / 2;
            match (self.u32(begin + mid * 8) as u32).cmp(&unicode) {
                Ordering::Less => min = mid + 1,
                Ordering::Greater => max = mid,
                Ordering::Equal => {
                    return String::from_utf8_lossy(self.c_string(self.u32(begin + mid * 8 + 4) + 1)).into_owned();
                }
            }
        }
        String::new()
    }

    /// `find`: a one-byte needle is searched as `U+` and four hex digits. A word that is a number puts that code
    /// point first (in word order, repeats kept); then the code points every word prefixes a word of, ascending.
    /// Values are fcitx's `uint32_t`s: a number may be no character, which the caller drops.
    pub fn find(&self, needle: &str) -> Vec<u32> {
        let mut simplified = simplify(needle);
        if simplified.len() == 1 {
            simplified = format!("U+{:04x}", simplified[0]).into_bytes();
        }
        let words: Vec<&[u8]> = split_whitespace(&simplified).collect();
        if words.is_empty() {
            return Vec::new();
        }
        let mut numbers = Vec::new();
        for s in &words {
            if is_hex_string(s) {
                numbers.extend(stoul(&s[2..], 16));
                numbers.extend(stoul(&s[2..], 10));
            } else {
                numbers.extend(stoul(s, 10));
            }
        }
        let mut result: Option<BTreeSet<u32>> = None;
        for s in &words {
            let part = self.matching_chars(s);
            result = Some(match result {
                Some(r) if !r.is_empty() => r.intersection(&part).copied().collect(),
                _ => part,
            });
            if result.as_ref().is_some_and(BTreeSet::is_empty) {
                break;
            }
        }
        let rest = result.unwrap_or_default().into_iter().filter(|c| !numbers.contains(c));
        numbers.iter().copied().chain(rest).collect()
    }

    /// `matchingChars`: ignoring ASCII case.
    fn matching_chars(&self, s: &[u8]) -> BTreeSet<u32> {
        let index = self.index();
        let from = partition(index.words.len(), |i| case_insensitive(index.word(&self.data, i), s) == Ordering::Less);
        let mut result = BTreeSet::new();
        for i in from..index.words.len() {
            let word = index.word(&self.data, i);
            if !(word.len() >= s.len() && word[..s.len()].eq_ignore_ascii_case(s)) {
                break;
            }
            result.extend(index.chars(i));
        }
        result
    }
}

// the first of 0..n for which [before] is false, as slice::partition_point
fn partition(n: usize, before: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, n);
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if before(mid) { lo = mid + 1 } else { hi = mid }
    }
    lo
}
