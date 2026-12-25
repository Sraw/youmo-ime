// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A clipboard entry cut into 「切词」's pieces (ime-core's `ClipboardChunks` and `SwipePick`): an email as name, `@`, domain;
//! a URL by scheme, host, `/` parts, query, fragment; Chinese as the pinyin model splits it; other words, numbers and marks
//! each a piece; spaces none. Nothing is cut inside a grapheme cluster (👨‍👩‍👧, 🇨🇳, 𬭚 whole).

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};
use youmo_engine::text::{Text, is_digit, is_letter, is_whitespace};

use crate::pieces::cluster_bounds;

/// Where each piece stands in the text.
pub type Chunk = Range<usize>;

// what a sentence puts after a URL or an email, not part of it; a ) only when the link opened none
const TRAILING: &str = ".,;:!?]}'\">";

// the scripts as Java 21 has them (Unicode 15.0)
const HAN: [(u32, u32); 21] = [
    (0x2E80, 0x2E99),
    (0x2E9B, 0x2EF3),
    (0x2F00, 0x2FD5),
    (0x3005, 0x3005),
    (0x3007, 0x3007),
    (0x3021, 0x3029),
    (0x3038, 0x303B),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9),
    (0x16FE2, 0x16FE3),
    (0x16FF0, 0x16FF1),
    (0x20000, 0x2A6DF),
    (0x2A700, 0x2B739),
    (0x2B740, 0x2B81D),
    (0x2B820, 0x2CEA1),
    (0x2CEB0, 0x2EBE0),
    (0x2F800, 0x2FA1D),
    (0x30000, 0x3134A),
    (0x31350, 0x323AF),
];
const LATIN_LETTERS: [(u32, u32); 39] = [
    (0x41, 0x5A),
    (0x61, 0x7A),
    (0xAA, 0xAA),
    (0xBA, 0xBA),
    (0xC0, 0xD6),
    (0xD8, 0xF6),
    (0xF8, 0x2B8),
    (0x2E0, 0x2E4),
    (0x1D00, 0x1D25),
    (0x1D2C, 0x1D5C),
    (0x1D62, 0x1D65),
    (0x1D6B, 0x1D77),
    (0x1D79, 0x1DBE),
    (0x1E00, 0x1EFF),
    (0x2071, 0x2071),
    (0x207F, 0x207F),
    (0x2090, 0x209C),
    (0x212A, 0x212B),
    (0x2132, 0x2132),
    (0x214E, 0x214E),
    (0x2183, 0x2184),
    (0x2C60, 0x2C7F),
    (0xA722, 0xA787),
    (0xA78B, 0xA7CA),
    (0xA7D0, 0xA7D1),
    (0xA7D3, 0xA7D3),
    (0xA7D5, 0xA7D9),
    (0xA7F2, 0xA7FF),
    (0xAB30, 0xAB5A),
    (0xAB5C, 0xAB64),
    (0xAB66, 0xAB69),
    (0xFB00, 0xFB06),
    (0xFF21, 0xFF3A),
    (0xFF41, 0xFF5A),
    (0x10780, 0x10785),
    (0x10787, 0x107B0),
    (0x107B2, 0x107BA),
    (0x1DF00, 0x1DF1E),
    (0x1DF25, 0x1DF2A),
];

fn among(ranges: &[(u32, u32)], cp: u32) -> bool {
    ranges.get(ranges.partition_point(|r| r.1 < cp)).is_some_and(|r| r.0 <= cp)
}

fn code_points(text: &[u16]) -> impl Iterator<Item = u32> {
    char::decode_utf16(text.iter().copied()).map(|c| c.map_or_else(|e| e.unpaired_surrogate().into(), u32::from))
}

fn is(category: GeneralCategory, cp: u32) -> bool {
    char::from_u32(cp).is_some_and(|c| c.general_category() == category)
}

fn is_format(c: u16) -> bool {
    is(GeneralCategory::Format, c.into())
}

fn one_of(set: &str, c: u16) -> bool {
    set.chars().any(|s| s as u32 == u32::from(c))
}

/// Each to be split by the model and passed back to [chunks].
pub fn han_runs(text: &[u16]) -> Vec<Text> {
    let mut out: Vec<Text> = Vec::new();
    let mut seen = HashSet::new();
    let mut at = 0;
    let links = links(text);
    for plain in links.iter().map(|l| std::mem::replace(&mut at, l.end)..l.start).collect::<Vec<_>>() {
        add_han(text, plain, &mut seen, &mut out);
    }
    add_han(text, at..text.len(), &mut seen, &mut out);
    out
}

fn add_han(text: &[u16], plain: Range<usize>, seen: &mut HashSet<Text>, out: &mut Vec<Text>) {
    for (_, at) in runs(text, plain).into_iter().filter(|r| r.0 == Kind::Han) {
        if seen.insert(text[at.clone()].to_vec()) {
            out.push(text[at].to_vec());
        }
    }
}

/// `words`: the model's boundaries per run, 0 and length included; a run missing goes cluster by cluster.
pub fn chunks(text: &[u16], words: &HashMap<Text, Vec<usize>>) -> Vec<Chunk> {
    let mut out = Vec::new();
    let mut at = 0;
    for link in links(text) {
        plain_pieces(text, at..link.start, words, &mut out);
        link_pieces(text, &link, &mut out);
        at = link.end;
    }
    plain_pieces(text, at..text.len(), words, &mut out);
    out
}

/// At most `max` units, ending between grapheme clusters.
pub fn cut(text: &[u16], max: usize) -> &[u16] {
    if text.len() <= max {
        return text;
    }
    // where a cluster ends is told by what is before it and the character after
    let bounds = cluster_bounds(&text[..text.len().min(max + 2)]);
    &text[..bounds[bounds.partition_point(|&b| b <= max) - 1]]
}

/// The pieces `picked` (indexes of `all`) in tap order: adjacent ones with their text between, else a space where a Latin word
/// or number would run together.
pub fn join(text: &[u16], all: &[Chunk], picked: &[usize]) -> Text {
    let mut out = Text::new();
    for (i, &piece) in picked.iter().enumerate() {
        let chunk = all[piece].clone();
        if let Some(&before) = i.checked_sub(1).and_then(|b| picked.get(b)) {
            if before + 1 == piece {
                // the text between, but for what is invisible (a zero-width space, a ZWJ)
                out.extend(text[all[before].end..chunk.start].iter().filter(|c| !is_format(**c)));
            } else if is_latin_word(last_base(&text[all[before].clone()])) && is_latin_word(first(&text[chunk.clone()]))
            {
                out.push(b' '.into());
            }
        }
        out.extend(&text[chunk]);
    }
    out
}

fn is_latin_word(cp: u32) -> bool {
    is_digit(cp) || among(&LATIN_LETTERS, cp)
}

/// A Latin word or a number, by what it begins and ends with.
pub(crate) fn is_latin_word_at_ends(piece: &[u16]) -> bool {
    is_latin_word(first(piece)) && is_latin_word(last_base(piece))
}

fn first(text: &[u16]) -> u32 {
    code_points(text).next().unwrap_or(0)
}

// a café spelled e and U+0301 ends in e
fn last_base(piece: &[u16]) -> u32 {
    code_points(piece).filter(|&cp| !is(GeneralCategory::NonspacingMark, cp)).last().unwrap_or_else(|| first(piece))
}

/// Not overlapping, trailing punctuation left out.
pub(crate) fn links(text: &[u16]) -> Vec<Range<usize>> {
    let mut found: Vec<_> = urls(text).into_iter().chain(emails(text)).map(|r| trimmed(text, r)).collect();
    found.sort_by_key(|r| (r.start, std::cmp::Reverse(r.end)));
    let mut end = 0;
    found.retain(|r| {
        let clear = r.start >= end;
        if clear {
            end = r.end;
        }
        clear
    });
    found
}

const SCHEMES: [&str; 14] =
    ["http", "https", "ftp", "ftps", "sftp", "ws", "wss", "file", "ssh", "git", "smb", "rtsp", "ed2k", "thunder"];

fn is_word(c: u16) -> bool {
    u8::try_from(c).is_ok_and(|c| c.is_ascii_alphanumeric())
}

/// How many from `at` on pass.
fn run(text: &[u16], at: usize, passes: impl Fn(u16) -> bool) -> usize {
    text[at..].iter().take_while(|c| passes(**c)).count()
}

// ASCII only after the scheme (a URL pasted into Chinese ends where the Chinese begins); none glued to a word before
fn urls(text: &[u16]) -> Vec<Range<usize>> {
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let word = run(text, at, is_word);
        let scheme = String::from_utf16_lossy(&text[at..at + word]).to_ascii_lowercase();
        let after = at + word;
        let mark = if SCHEMES.contains(&scheme.as_str()) && text[after..].starts_with(&[58, 47, 47]) {
            3
        } else {
            usize::from(scheme == "www" && text.get(after) == Some(&b'.'.into()))
        };
        let rest = if mark == 0 { 0 } else { run(text, after + mark, |c| (0x21..=0x7E).contains(&c)) };
        if rest > 0 {
            out.push(at..after + mark + rest);
            at = after + mark + rest;
        } else {
            at = after.max(at + 1);
        }
    }
    out
}

// from the name's first char only: else each char of a long token without @ starts a match (O(n²))
fn emails(text: &[u16]) -> Vec<Range<usize>> {
    let name = |c: u16| is_word(c) || one_of("._%+-", c);
    let label = |c: u16| is_word(c) || c == b'-'.into();
    let mut out = Vec::new();
    let mut at = 0;
    while at < text.len() {
        let start = at;
        at += run(text, at, name);
        if at == start {
            at += 1;
            continue;
        }
        if text.get(at) != Some(&b'@'.into()) {
            continue;
        }
        let mut end = at + 1 + run(text, at + 1, label);
        let first = end;
        while end > at + 1 && text.get(end) == Some(&b'.'.into()) {
            let next = run(text, end + 1, label);
            if next == 0 {
                break;
            }
            end += 1 + next;
        }
        if end > first {
            out.push(start..end);
            // a name starts after no name's char
            at = end + run(text, end, name);
        }
    }
    out
}

fn trimmed(text: &[u16], link: Range<usize>) -> Range<usize> {
    let count = |c: u8| text[link.start..link.end - 1].iter().filter(|u| **u == c.into()).count();
    // counted once as the end moves back: a link followed by thousands of dots is not counted again at each
    let (opened, mut closed) = (count(b'('), count(b')'));
    let mut last = link.end - 1;
    while last > link.start {
        // Foo_(bar) keeps its ), (see a.cn) does not
        let unopened = text[last] == b')'.into() && opened <= closed;
        if !one_of(TRAILING, text[last]) && !unopened {
            break;
        }
        // a ( ends it there: none opened is passed over
        last -= 1;
        closed -= usize::from(text[last] == b')'.into());
    }
    link.start..last + 1
}

fn link_pieces(text: &[u16], at: &Range<usize>, out: &mut Vec<Chunk>) {
    // ASCII: a byte a unit
    let link = String::from_utf16_lossy(&text[at.clone()]);
    let mut piece = |from: usize, to: usize| out.push(at.start + from..at.start + to);
    let scheme = link.find("://").map_or(0, |i| i + 3);
    let www = link.get(..4).is_some_and(|w| w.eq_ignore_ascii_case("www."));
    if let Some(name) = link.find('@').filter(|&i| i > 0 && scheme == 0 && !www) {
        piece(0, name);
        piece(name, name + 1);
        piece(name + 1, link.len());
        return;
    }
    if scheme > 0 {
        piece(0, scheme);
    }
    // the host ends at the first of / ? #, then a piece begins at each of them
    let mut from = scheme;
    let mut in_query = false;
    for (i, c) in link.char_indices().skip(scheme) {
        // a / in the query or the fragment is theirs
        let cuts = matches!(c, '?' | '#') || (c == '/' && !in_query);
        in_query |= matches!(c, '?' | '#');
        if cuts && i > from {
            piece(from, i);
            from = i;
        }
    }
    if from < link.len() {
        piece(from, link.len());
    }
}

// without the format chars a cluster took in at its ends (b‍), none of format chars only (a zero-width space): nothing
// invisible is committed
fn add_piece(text: &[u16], at: Range<usize>, out: &mut Vec<Chunk>) {
    let shown = |i: &usize| !is_format(text[*i]);
    if let (Some(from), Some(last)) = (at.clone().find(shown), at.clone().rfind(shown)) {
        out.push(from..last + 1);
    }
}

fn plain_pieces(text: &[u16], at: Range<usize>, words: &HashMap<Text, Vec<usize>>, out: &mut Vec<Chunk>) {
    for (kind, run) in runs(text, at) {
        let mut ends = match kind {
            Kind::Space => continue,
            Kind::Letter | Kind::Digit => vec![run.len()],
            Kind::Han | Kind::Mark => cluster_bounds(&text[run.clone()]),
        };
        let bounds = words.get(&text[run.clone()]).filter(|_| kind == Kind::Han);
        // the model's ends that fall between clusters (none inside 𬭚's two halves), else each cluster
        if let Some(b) = bounds.filter(|b| b.len() >= 2 && b[0] == 0 && b.last() == Some(&run.len())) {
            ends = b.iter().copied().filter(|e| ends.binary_search(e).is_ok()).collect();
        }
        let mut from = 0;
        for end in ends {
            add_piece(text, run.start + from..run.start + end, out);
            from = end;
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Han,
    Letter,
    Digit,
    Space,
    Mark,
}

impl Kind {
    fn of(cluster: &[u16]) -> Self {
        let cp = first(cluster);
        if u16::try_from(cp).is_ok_and(is_whitespace) {
            Self::Space
        } else if among(&HAN, cp) {
            Self::Han
        } else if is_digit(cp) {
            Self::Digit
        } else if is_letter(cp) {
            Self::Letter
        } else {
            Self::Mark
        }
    }

    /// The marks that keep a word or number whole between two of its kind: don't, 3.14, 1,000.
    fn joiners(self) -> &'static str {
        match self {
            Self::Letter => "'’-",
            Self::Digit => ".,:",
            _ => "",
        }
    }
}

fn runs(text: &[u16], at: Range<usize>) -> Vec<(Kind, Range<usize>)> {
    let bounds = cluster_bounds(&text[at.clone()]);
    let clusters: Vec<(Kind, Range<usize>)> =
        bounds.windows(2).map(|b| at.start + b[0]..at.start + b[1]).map(|c| (Kind::of(&text[c.clone()]), c)).collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some((kind, from)) = clusters.get(i).cloned() {
        let same = |j: usize| clusters.get(j).is_some_and(|c| c.0 == kind);
        let joins =
            |j: usize| same(j + 1) && clusters[j].1.len() == 1 && one_of(kind.joiners(), text[clusters[j].1.start]);
        i += 1;
        let grows = matches!(kind, Kind::Letter | Kind::Digit | Kind::Han);
        while grows && (same(i) || joins(i)) {
            i += if same(i) { 1 } else { 2 };
        }
        out.push((kind, from.start..clusters[i - 1].1.end));
    }
    out
}

/// A sweep over the pieces, by index: `anchor` to the finger is the range; from an unpicked piece it adds in text order
/// whichever way (picks are commit order), from a picked one it drops.
#[derive(Clone, Debug)]
pub struct SwipePick {
    count: usize,
    before: Vec<usize>,
    anchor: usize,
}

impl SwipePick {
    /// Over `count` pieces, `before` picked already.
    pub fn new(count: usize, before: Vec<usize>, anchor: usize) -> Self {
        Self { count, before, anchor }
    }

    /// `index` clamped to the pieces.
    pub fn to(&self, index: i32) -> Vec<usize> {
        let at = usize::try_from(index).unwrap_or(0).min(self.count - 1);
        let mut swept = self.anchor.min(at)..=self.anchor.max(at);
        if self.before.contains(&self.anchor) {
            return self.before.iter().copied().filter(|i| !swept.contains(i)).collect();
        }
        // looked up on every move, for every piece in the range
        let was: HashSet<usize> = self.before.iter().copied().collect();
        self.before.iter().copied().chain(swept.by_ref().filter(|i| !was.contains(i))).collect()
    }
}

/// None under `slop`; true sideways (a sweep), false vertical (a scroll).
pub fn starts_swipe(dx: f32, dy: f32, slop: f32) -> Option<bool> {
    (dx.abs() > slop || dy.abs() > slop).then(|| dx.abs() > dy.abs())
}

/// −1, 1, 0: only in the edge `band` and moved toward it past `slop` from the farthest the other way (`min_y`, `max_y`), so a
/// sweep along an edge row does not scroll.
pub fn scroll_direction(y: f32, (min_y, max_y): (f32, f32), height: i32, band: i32, slop: f32) -> i32 {
    if y < band as f32 && y < max_y - slop {
        -1
    } else if y > (height - band) as f32 && y > min_y + slop {
        1
    } else {
        0
    }
}
