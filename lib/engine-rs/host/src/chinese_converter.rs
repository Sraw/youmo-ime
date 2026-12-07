// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `ChineseConverter`, `OpenCCDict` and `OpenCCData`: OpenCC 1.2.0's `s2tw.json` over `engine/opencc-s2tw.data`,
//! read in place. core's `learn::simplifier` reads OpenCC's text tables one character at a time and has no phrase
//! matching, so nothing of it is shared.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use youmo_engine::text::{Text, code_points, is_whitespace, u16s};

const MAGIC: &[u8] = b"OCS2TW01";

/// `OpenCCDict`: keys sorted by UTF-16 unit, each with its default value (`DictEntry::GetDefault`).
/// Holds its file's bytes, so the host keeps the converter as long as it likes and a new pack's file frees the old.
#[derive(Clone, Debug)]
pub struct OpenCcDict {
    buf: Arc<[u8]>,
    key_offsets: Range<usize>,
    key_chars: Range<usize>,
    value_offsets: Range<usize>,
    value_chars: Range<usize>,
    pub max_key_length: usize,
}

impl OpenCcDict {
    fn key_offsets(&self) -> &[u8] {
        &self.buf[self.key_offsets.clone()]
    }

    fn key_chars(&self) -> &[u8] {
        &self.buf[self.key_chars.clone()]
    }

    pub fn size(&self) -> usize {
        self.key_offsets().len() / 4 - 1
    }

    /// `matchPrefix`: `MarisaDict::MatchPrefix`'s longest key at [start], in one pass narrowing a unit at a time.
    pub fn match_prefix(&self, text: &[u16], start: usize, end: usize) -> Option<usize> {
        // a prefix's keys are a run, the bare prefix first, then by the next unit
        let mut low = 0;
        let mut high = self.size();
        let mut best = None;
        for length in 1..=self.max_key_length.min(end - start) {
            let c = text[start + length - 1];
            low = self.bound(low, high, length - 1, |k| k >= c);
            high = self.bound(low, high, length - 1, |k| k > c);
            if low >= high {
                break;
            }
            if self.key_length(low) == length {
                best = Some(low);
            }
        }
        best
    }

    // shorter keys (no unit at [at]) come first in the run
    fn bound(&self, low: usize, high: usize, at: usize, past: impl Fn(u16) -> bool) -> usize {
        let (mut lo, mut hi) = (low, high);
        while lo < hi {
            let mid = (lo + hi) / 2;
            if self.key_length(mid) > at && past(unit(self.key_chars(), offset(self.key_offsets(), mid) + at)) {
                hi = mid;
            } else {
                lo = mid + 1;
            }
        }
        lo
    }

    pub fn key_length(&self, index: usize) -> usize {
        offset(self.key_offsets(), index + 1) - offset(self.key_offsets(), index)
    }

    pub fn value(&self, index: usize) -> Text {
        let (offsets, chars) = (&self.buf[self.value_offsets.clone()], &self.buf[self.value_chars.clone()]);
        (offset(offsets, index)..offset(offsets, index + 1)).map(|i| unit(chars, i)).collect()
    }
}

fn offset(b: &[u8], i: usize) -> usize {
    u32::from_be_bytes([b[4 * i], b[4 * i + 1], b[4 * i + 2], b[4 * i + 3]]) as usize
}

fn unit(b: &[u8], i: usize) -> u16 {
    u16::from_be_bytes([b[2 * i], b[2 * i + 1]])
}

/// `ChineseConverter`: `MaxMatchSegmentation` on STPhrases (the text ends at the first NUL), then each chain step
/// converts each segment on its own; STPhrases/STCharacters is a group, the first dictionary with a match. A form
/// `withheld` names is not written: its source is kept.
#[derive(Clone, Debug)]
pub struct ChineseConverter {
    phrases: OpenCcDict,
    characters: OpenCcDict,
    variants: OpenCcDict,
}

/// `ChineseConverter.Page`: each form's answer, and the texts converted already (none of their forms held).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Page {
    pub forms: HashMap<Text, bool>,
    pub converted: HashMap<Text, Text>,
}

impl ChineseConverter {
    /// `S2TW`: [OpenCcData::read]'s order.
    pub const S2TW: [&'static str; 3] = ["STPhrases", "STCharacters", "TWVariants"];

    /// `s2tw`.
    pub fn s2tw(dicts: &[OpenCcDict]) -> Result<Self, String> {
        match dicts {
            [phrases, characters, variants] => {
                Ok(Self { phrases: phrases.clone(), characters: characters.clone(), variants: variants.clone() })
            }
            _ => Err(format!("s2tw takes 3 dictionaries, not {}", dicts.len())),
        }
    }

    /// `convert`: [withheld] is asked only of forms the conversion would write.
    pub fn convert(&self, text: &[u16], withheld: &mut dyn FnMut(&[u16]) -> bool) -> Text {
        let end = text.iter().position(|&c| c == 0).unwrap_or(text.len());
        let mut out = Text::with_capacity(end);
        for (from, to) in self.segment(text, end) {
            let first = convert_segment(&text[from..to], &[&self.phrases, &self.characters], withheld);
            out.extend(convert_segment(&first, &[&self.variants], withheld));
        }
        out
    }

    /// `forms`: the forms [convert] asks of [texts] with none held, answered by one [withheld_of].
    pub fn forms(&self, texts: &[Text], withheld_of: &mut dyn FnMut(&[Text]) -> Vec<bool>) -> HashMap<Text, bool> {
        self.page(texts, withheld_of).forms
    }

    /// `page`: [forms], and each text whose forms are none held as [convert] makes it, so a page converts once.
    pub fn page(&self, texts: &[Text], withheld_of: &mut dyn FnMut(&[Text]) -> Vec<bool>) -> Page {
        let mut forms: Vec<Text> = Vec::new();
        let mut seen: HashSet<Text> = HashSet::new();
        let mut made: Vec<(Text, Text, Vec<Text>)> = Vec::with_capacity(texts.len());
        for t in texts {
            let mut asked: Vec<Text> = Vec::new();
            let out = self.convert(t, &mut |form| {
                asked.push(form.to_vec());
                false
            });
            for f in &asked {
                if seen.insert(f.clone()) {
                    forms.push(f.clone());
                }
            }
            made.push((t.clone(), out, asked));
        }
        if forms.is_empty() {
            return Page { forms: HashMap::new(), converted: made.into_iter().map(|(t, out, _)| (t, out)).collect() };
        }
        let answers = withheld_of(&forms);
        let answered: HashMap<Text, bool> = forms.into_iter().zip(answers).collect();
        let converted = made
            .into_iter()
            .filter(|(_, _, asked)| asked.iter().all(|f| answered.get(f) != Some(&true)))
            .map(|(t, out, _)| (t, out))
            .collect();
        Page { forms: answered, converted }
    }

    fn segment(&self, text: &[u16], end: usize) -> Vec<(usize, usize)> {
        let mut segments = Vec::new();
        let (mut start, mut i) = (0, 0);
        while i < end {
            match self.phrases.match_prefix(text, i, end) {
                None => i += char_length(text, i, end),
                Some(m) => {
                    if i > start {
                        segments.push((start, i));
                    }
                    let length = self.phrases.key_length(m);
                    segments.push((i, i + length));
                    i += length;
                    start = i;
                }
            }
        }
        if i > start {
            segments.push((start, i));
        }
        segments
    }
}

fn convert_segment(segment: &[u16], dicts: &[&OpenCcDict], withheld: &mut dyn FnMut(&[u16]) -> bool) -> Text {
    let mut out = Text::with_capacity(segment.len());
    let mut i = 0;
    while i < segment.len() {
        let hit = dicts.iter().find_map(|d| d.match_prefix(segment, i, segment.len()).map(|m| (d, m)));
        match hit {
            Some((dict, m)) => {
                let length = dict.key_length(m);
                out.extend(kept(&segment[i..i + length], &dict.value(m), withheld));
                i += length;
            }
            None => {
                let n = char_length(segment, i, segment.len());
                out.extend_from_slice(&segment[i..i + n]);
                i += n;
            }
        }
    }
    out
}

/// `kept`: [value] for [key], each withheld form back to its source; a value of another length cannot be lined up, so
/// a withheld form in it keeps the whole key.
fn kept(key: &[u16], value: &[u16], withheld: &mut dyn FnMut(&[u16]) -> bool) -> Text {
    if key == value {
        return value.to_vec();
    }
    let keys: Vec<u32> = code_points(key).collect();
    let values: Vec<u32> = code_points(value).collect();
    let mut held = |cp: u32| withheld(&unit_of(cp));
    if keys.len() != values.len() {
        return if values.iter().any(|v| !keys.contains(v) && held(*v)) { key.to_vec() } else { value.to_vec() };
    }
    let mut out = Text::with_capacity(value.len());
    for (k, v) in keys.iter().zip(&values) {
        out.extend(unit_of(if v != k && held(*v) { *k } else { *v }));
    }
    out
}

// `Character.toChars`: a lone surrogate is one unit
fn unit_of(cp: u32) -> Text {
    match char::from_u32(cp) {
        Some(c) => c.encode_utf16(&mut [0; 2]).to_vec(),
        None => vec![cp as u16],
    }
}

fn char_length(text: &[u16], i: usize, end: usize) -> usize {
    if (0xD800..0xDC00).contains(&text[i]) && i + 1 < end && (0xDC00..0xE000).contains(&text[i + 1]) { 2 } else { 1 }
}

/// `OpenCCData`: `engine/opencc-s2tw.data` (ime-dict-tool's `opencc`). Big-endian: `OCS2TW01`, the dictionary
/// count, then each: key count n, longest key, key and value char lengths, n+1 key offsets, n+1 value offsets, key
/// chars, value chars (UTF-16).
pub struct OpenCcData;

impl OpenCcData {
    /// `parse`: `key\tvalue[ value...]`, `#` lines and lines with no tab skipped, as 1.2.0's `Lexicon`.
    pub fn parse(text: &str) -> Vec<(Text, Text)> {
        lines(text)
            .filter(|l| !l.is_empty() && !l.starts_with('#') && l.contains('\t'))
            .map(|line| {
                let (key, rest) = line.split_once('\t').unwrap_or_default();
                let rest = u16s(rest);
                let from = rest.iter().position(|&c| !is_whitespace(c)).unwrap_or(rest.len());
                let to = rest.iter().rposition(|&c| !is_whitespace(c)).map_or(from, |i| i + 1);
                let value = &rest[from..to];
                let first = value.iter().position(|&c| c == u16::from(b' ')).unwrap_or(value.len());
                (u16s(key), value[..first].to_vec())
            })
            .collect()
    }

    /// `write`: each dictionary sorted by UTF-16 unit; a key twice is an error.
    pub fn write(dicts: &[Vec<(Text, Text)>]) -> Result<Vec<u8>, String> {
        let mut b = MAGIC.to_vec();
        b.extend((dicts.len() as u32).to_be_bytes());
        for d in dicts {
            let mut s = d.clone();
            s.sort_by(|a, b| a.0.cmp(&b.0));
            if s.windows(2).any(|w| w[0].0 == w[1].0) {
                return Err("a key twice".into());
            }
            let put = |b: &mut Vec<u8>, n: usize| b.extend((n as u32).to_be_bytes());
            put(&mut b, s.len());
            put(&mut b, s.iter().map(|e| e.0.len()).max().unwrap_or(0));
            put(&mut b, s.iter().map(|e| e.0.len()).sum());
            put(&mut b, s.iter().map(|e| e.1.len()).sum());
            for side in [0, 1] {
                let mut off = 0;
                put(&mut b, 0);
                for e in &s {
                    off += if side == 0 { e.0.len() } else { e.1.len() };
                    put(&mut b, off);
                }
            }
            for side in [0, 1] {
                for e in &s {
                    for c in if side == 0 { &e.0 } else { &e.1 } {
                        b.extend(c.to_be_bytes());
                    }
                }
            }
        }
        Ok(b)
    }

    /// `read`, in place. Offsets that do not run up to their chars are an error, so a lookup never reads past them.
    pub fn read(buf: impl Into<Arc<[u8]>>) -> Result<Vec<OpenCcDict>, String> {
        let buf: Arc<[u8]> = buf.into();
        if buf.len() < MAGIC.len() + 4 || &buf[..MAGIC.len()] != MAGIC {
            return Err("not an OpenCC data file".into());
        }
        let mut at = MAGIC.len();
        let mut take = |n: usize| -> Result<Range<usize>, String> {
            let end = at.checked_add(n).ok_or("too long")?;
            if end > buf.len() {
                return Err("the OpenCC data file is cut short".into());
            }
            let r = at..end;
            at = end;
            Ok(r)
        };
        let int = |r: Range<usize>| {
            u32::from_be_bytes([buf[r.start], buf[r.start + 1], buf[r.start + 2], buf[r.start + 3]]) as usize
        };
        let count = int(take(4)?);
        let mut dicts = Vec::with_capacity(count.min(16));
        for _ in 0..count {
            let n = int(take(4)?);
            let max_key_length = int(take(4)?);
            let key_chars = int(take(4)?);
            let value_chars = int(take(4)?);
            let offsets = n.checked_add(1).and_then(|m| m.checked_mul(4)).ok_or("too long")?;
            let dict = OpenCcDict {
                key_offsets: take(offsets)?,
                value_offsets: take(offsets)?,
                key_chars: take(key_chars.checked_mul(2).ok_or("too long")?)?,
                value_chars: take(value_chars.checked_mul(2).ok_or("too long")?)?,
                max_key_length,
                buf: buf.clone(),
            };
            for (offsets, chars) in
                [(&buf[dict.key_offsets.clone()], key_chars), (&buf[dict.value_offsets.clone()], value_chars)]
            {
                let ok = offset(offsets, 0) == 0
                    && (0..n).all(|i| offset(offsets, i) <= offset(offsets, i + 1))
                    && offset(offsets, n) == chars;
                if !ok {
                    return Err("OpenCC offsets out of order".into());
                }
            }
            dicts.push(dict);
        }
        Ok(dicts)
    }
}

// `lineSequence`: lines end at \n, \r\n or \r
fn lines(text: &str) -> impl Iterator<Item = &str> {
    text.split('\n').flat_map(|l| l.strip_suffix('\r').unwrap_or(l).split('\r'))
}
