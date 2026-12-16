// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The dictionaries the user merged, compiled into one [DictionaryFile](super::DictionaryFile)'s bytes
//! (`DictionaryCompiler`). Words come out in the trie's breadth-first order, a node's words by score; those the base
//! dictionary has (`in_base`) are kept past the trie's words, found by text only, so a second arc cannot bring back
//! one the user blocked. It sorts in memory, a word its characters and syllables in one buffer and 16 bytes beside.

use super::dictionary_file::{self as file, CODE_MASK, KIND_USER_DICTIONARY, SCORES_BOOK, SCORES_LINEAR, VERSION};
use super::imports::word_text;
use super::source_text::{is_blank, java_float, split_values};
use crate::data::{DataFile, PinyinData, PinyinDictionary, crc32};
use crate::english::chars::is_digit;
use crate::pinyin::syllables;
use std::cmp::Ordering;
use std::collections::HashSet;
use std::fmt;

pub const MAX_WORDS: usize = 4_000_000;
/// More lines than this is no source of [MAX_WORDS]; twice, so a file listed with itself still compiles.
pub const MAX_LINES: usize = MAX_WORDS * 2;
pub const MAX_SYLLABLES: usize = 32;
/// More words than this of one reading are left out, the least ranked first.
pub const MAX_PER_READING: usize = 16_384;
const SOURCES: &str = "sources";
const MAX_CODES: usize = 1 << 16;
const NODE_INTS: usize = 3;
// how many words are merged between two tellings of the share
const WORDS_A_TELL: usize = 1 << 14;
const MAX_META_BYTES: usize = 64 * 1024;

/// What a compile made: the file's bytes, its words, those apart from the trie (the base has them), and the lines
/// not read.
pub struct Compiled {
    pub bytes: Vec<u8>,
    pub words: i32,
    pub in_base: i32,
    pub unread: i32,
}

/// Why a compile failed, in Kotlin's `IOException` messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileError(pub String);

impl fmt::Display for CompileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for CompileError {}

type Result<T> = std::result::Result<T, CompileError>;

/// Whether the base [data] has a word of these text and syllables.
pub fn in_base<'d>(data: &'d PinyinData<'d>) -> impl Fn(&[u16], &[i32]) -> bool + 'd {
    move |text, path| {
        let d = &data.dictionary;
        let node = path.iter().fold(PinyinDictionary::ROOT, |n, &s| if n < 0 { -1 } else { d.child(n, s) });
        node >= 0 && (0..d.word_count(node)).any(|i| data.vocabulary.utf16(d.word(node, i) as usize) == text)
    }
}

/// How many words each source of a compiled file read, by name, from its unchecked header; none if unreadable.
pub fn source_words(bytes: &[u8]) -> Vec<(String, i32)> {
    let Ok(f) = DataFile::open(bytes, KIND_USER_DICTIONARY, VERSION, false) else { return Vec::new() };
    let Ok(meta) = f.meta(file::META) else { return Vec::new() };
    let value = meta.get(SOURCES).map(String::as_str).unwrap_or("");
    let parts: Vec<&str> = value.split('/').collect();
    let mut out: Vec<(String, i32)> = Vec::new();
    for pair in parts.chunks_exact(2) {
        let count = kotlin_int(pair[1]).unwrap_or(0);
        match out.iter_mut().find(|(name, _)| name == pair[0]) {
            Some(seen) => seen.1 = count,
            None => out.push((pair[0].to_string(), count)),
        }
    }
    out
}

// String.toIntOrNull: a sign, then decimal digits of any script
pub(crate) fn kotlin_int(s: &str) -> Option<i32> {
    let (negative, digits) = match s.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, s.strip_prefix('+').unwrap_or(s)),
    };
    if digits.is_empty() {
        return None;
    }
    let mut n: i64 = 0;
    for c in digits.chars() {
        let d = digit(c)?;
        n = n * 10 + d as i64;
        if n > i32::MAX as i64 + 1 {
            return None;
        }
    }
    let n = if negative { -n } else { n };
    i32::try_from(n).ok()
}

// Character.digit(char, 10): a BMP decimal digit's distance from its block's zero (no two blocks touch)
fn digit(c: char) -> Option<u32> {
    let u = c as u32;
    if u > 0xFFFF || !is_digit(u as u16) {
        return None;
    }
    Some((1..10).take_while(|k| is_digit((u - k) as u16)).count() as u32)
}

/// The words of [sources] (libime's text format) as a dictionary file. A source's weights are read as one kind over
/// the whole source: all in (0, 1] probabilities, all > 1 counts, all < 0 log10; 0 is none, mixed signs are none.
/// Each source's best word scores 0; a word in two sources keeps its best. [names] are kept with their word counts.
pub fn compile(
    sources: &[&[&str]],
    stamp: &str,
    base: &str,
    in_base: &dyn Fn(&[u16], &[i32]) -> bool,
    names: &[&str],
) -> Result<Compiled> {
    let mut c = Compiler::new(names);
    for (i, source) in sources.iter().enumerate() {
        source.iter().try_for_each(|line| c.line(i, line))?;
    }
    c.finish(stamp, base, in_base, &mut |_| true)
}

/// [compile] a line at a time, so its sources are never held whole.
pub struct Compiler {
    names: Vec<String>,
    words: Words,
    kinds: Vec<Kind>,
    counts: Vec<i32>,
    unread: i32,
}

impl Compiler {
    pub fn new(names: &[&str]) -> Self {
        let kinds = names.iter().map(|_| Kind::default()).collect();
        let names: Vec<String> = names.iter().map(|n| n.to_string()).collect();
        Compiler { counts: vec![0; names.len()], names, words: Words::default(), kinds, unread: 0 }
    }

    /// A line of the source of that place among the names.
    pub fn line(&mut self, source: usize, line: &str) -> Result<()> {
        if is_blank(line) || line.starts_with('#') {
            return Ok(());
        }
        if self.words.read(line, source, &mut self.kinds[source])? {
            self.counts[source] += 1;
        } else {
            self.unread += 1;
        }
        Ok(())
    }

    /// The file; [went] is told the share of the words merged, 1 once they are
    /// to be written, and cancels with false.
    pub fn finish(
        self,
        stamp: &str,
        base: &str,
        in_base: &dyn Fn(&[u16], &[i32]) -> bool,
        went: &mut dyn FnMut(f32) -> bool,
    ) -> Result<Compiled> {
        let Compiler { names, mut words, kinds, counts, mut unread } = self;
        words.sort();
        // a word no weight ranks gets the least any source ranks: below every weighted word, whatever the source
        let floor = kinds.iter().map(Kind::worst).fold(None, |m: Option<f32>, w| Some(m.map_or(w, |m| java_min(m, w))));
        let floor = floor.filter(|f| f.is_finite()).unwrap_or(0.0);
        let score = |w: &Word| {
            let s = kinds[w.source as usize].score(w.weight);
            if s.is_nan() { floor } else { s }
        };
        let all = &words.words;
        let mut out = Output::new(&words, in_base);
        let mut at = 0;
        let mut told = 0;
        while at < all.len() {
            let mut best = score(&all[at]);
            let mut next = at + 1;
            while next < all.len() && words.compare(&all[next], &all[at]) == Ordering::Equal {
                let s = score(&all[next]);
                if s > best {
                    best = s;
                }
                next += 1;
            }
            out.add(all[at], best)?;
            at = next;
            if at >= told {
                told = at + WORDS_A_TELL;
                if !went(at as f32 / all.len() as f32) {
                    return Err(CompileError(CANCELLED.into()));
                }
            }
        }
        out.finish()?;
        unread += out.dropped;
        if !went(1.0) {
            return Err(CompileError(CANCELLED.into()));
        }
        let sources: Vec<(&str, i32)> = names.iter().map(String::as_str).zip(counts).collect();
        let bytes = out.write(stamp, base, &sources)?;
        let size = out.trie_words + out.base.size;
        Ok(Compiled { bytes, words: size as i32, in_base: out.base.size as i32, unread })
    }
}

/// A [CompileError] of one stopped by what it tells.
pub const CANCELLED: &str = "cancelled";

// Math.min: -0 below 0
fn java_min(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else {
        a.min(b)
    }
}

/// Every word read: its syllables, then its text, in [units].
#[derive(Default)]
struct Words {
    units: Vec<u16>,
    words: Vec<Word>,
}

#[derive(Clone, Copy)]
struct Word {
    at: u32,
    syllables: u8,
    text: u8,
    source: u16,
    weight: f32,
}

impl Words {
    fn read(&mut self, line: &str, source: usize, kind: &mut Kind) -> Result<bool> {
        let fields = split_values(line);
        if !(2..=3).contains(&fields.len()) {
            return Ok(false);
        }
        let Some(entry) = word_text::entry(&fields[0], &fields[1]) else { return Ok(false) };
        let weight = if fields.len() == 3 { java_float(&fields[2]) } else { Some(0.0) };
        let Some(weight) = weight.filter(|w| w.is_finite()) else { return Ok(false) };
        if entry.syllables.len() > MAX_SYLLABLES || entry.text.len() > MAX_SYLLABLES * 2 {
            return Ok(false);
        }
        if self.words.len() + 1 > MAX_LINES {
            return Err(CompileError(format!("more than {MAX_LINES} lines")));
        }
        kind.see(weight);
        let (at, syllables, text) = (self.units.len() as u32, entry.syllables.len() as u8, entry.text.len() as u8);
        self.words.push(Word { at, syllables, text, source: source as u16, weight });
        self.units.extend(entry.syllables.iter().map(|&s| s as u16));
        self.units.extend_from_slice(&entry.text);
        Ok(true)
    }

    fn syllables(&self, w: &Word) -> &[u16] {
        &self.units[w.at as usize..][..w.syllables as usize]
    }

    fn text(&self, w: &Word) -> &[u16] {
        &self.units[w.at as usize + w.syllables as usize..][..w.text as usize]
    }

    fn sort(&mut self) {
        let mut words = std::mem::take(&mut self.words);
        words.sort_by(|a, b| self.compare(a, b));
        self.words = words;
    }

    // syllables, then their count, then the text by UTF-16 units
    fn compare(&self, a: &Word, b: &Word) -> Ordering {
        self.syllables(a).cmp(self.syllables(b)).then_with(|| self.text(a).cmp(self.text(b)))
    }
}

struct Kind {
    some: i32,
    logs: i32,
    best: f32,
    least: f32,
}

impl Default for Kind {
    fn default() -> Self {
        Kind { some: 0, logs: 0, best: f32::NEG_INFINITY, least: f32::INFINITY }
    }
}

impl Kind {
    fn see(&mut self, w: f32) {
        if w == 0.0 {
            return;
        }
        self.some += 1;
        if w < 0.0 {
            self.logs += 1;
        }
        if w > self.best {
            self.best = w;
        }
        if w < self.least {
            self.least = w;
        }
    }

    fn worst(&self) -> f32 {
        if self.some == 0 {
            return f32::INFINITY;
        }
        let s = self.score(self.least);
        if s.is_nan() { f32::INFINITY } else { s }
    }

    fn score(&self, w: f32) -> f32 {
        if w == 0.0 || self.some == 0 {
            f32::NAN
        } else if self.logs == self.some {
            w - self.best
        } else if self.logs == 0 {
            ((w / self.best) as f64).log10() as f32
        } else {
            f32::NAN
        }
    }
}

// a part's words place by place: text length, characters, score; the base's syllables too
#[derive(Default)]
struct Part {
    lengths: Vec<u16>,
    chars: Vec<u16>,
    scores: Vec<f32>,
    syl_lengths: Vec<u16>,
    syls: Vec<u16>,
    size: usize,
}

impl Part {
    fn add(&mut self, text: &[u16], score: f32) {
        self.size += 1;
        self.chars.extend_from_slice(text);
        self.lengths.push(text.len() as u16);
        self.scores.push(score);
    }
}

// the distinct scores, up to what a u16 code tells apart; past that the codes go linear
struct ScoreSet {
    bits: HashSet<u32>,
    overflow: bool,
    least: f32,
}

impl ScoreSet {
    fn add(&mut self, score: f32) {
        if score < self.least {
            self.least = score;
        }
        if self.overflow || self.bits.contains(&score.to_bits()) {
            return;
        }
        if self.bits.len() == MAX_CODES {
            self.overflow = true;
            return;
        }
        self.bits.insert(score.to_bits());
    }

    fn book(&self) -> Vec<f32> {
        let mut out: Vec<f32> = self.bits.iter().map(|&b| f32::from_bits(b)).collect();
        out.sort_by(f32::total_cmp);
        out
    }
}

struct Output<'w> {
    words: &'w Words,
    in_base: &'w dyn Fn(&[u16], &[i32]) -> bool,
    depth_words: Vec<Part>,
    base: Part,
    score_set: ScoreSet,
    trie_words: usize,
    // a reading's words, and java.util.PriorityQueue's heap of them (index, score) as its array: base words are kept
    // in the array's order
    group: Vec<Word>,
    heap: Vec<(usize, f32)>,
    dropped: i32,
    path_syl: [i32; MAX_SYLLABLES + 1],
    path_words: [i32; MAX_SYLLABLES + 1],
    path_children: [i32; MAX_SYLLABLES + 1],
    path_length: usize,
    last_reading: Vec<i32>,
    depths: Vec<Vec<i32>>,
}

impl<'w> Output<'w> {
    fn new(words: &'w Words, in_base: &'w dyn Fn(&[u16], &[i32]) -> bool) -> Self {
        Output {
            words,
            in_base,
            depth_words: Vec::new(),
            base: Part::default(),
            score_set: ScoreSet { bits: HashSet::new(), overflow: false, least: 0.0 },
            trie_words: 0,
            group: Vec::new(),
            heap: Vec::new(),
            dropped: 0,
            path_syl: [0; MAX_SYLLABLES + 1],
            path_words: [0; MAX_SYLLABLES + 1],
            path_children: [0; MAX_SYLLABLES + 1],
            path_length: 0,
            last_reading: Vec::new(),
            depths: Vec::new(),
        }
    }

    // by score, then text descending: the head is the least ranked
    fn order(words: &Words, group: &[Word], a: &(usize, f32), b: &(usize, f32)) -> Ordering {
        a.1.total_cmp(&b.1).then_with(|| words.text(&group[b.0]).cmp(words.text(&group[a.0])))
    }

    fn heap_offer(&mut self, at: usize, score: f32) {
        let (words, group, q) = (self.words, &self.group, &mut self.heap);
        let cmp = |a: &(usize, f32), b: &(usize, f32)| Self::order(words, group, a, b);
        q.push((at, score));
        let mut k = q.len() - 1;
        while k > 0 {
            let parent = (k - 1) >> 1;
            if cmp(&q[k], &q[parent]) != Ordering::Less {
                break;
            }
            q.swap(k, parent);
            k = parent;
        }
    }

    fn heap_poll(&mut self) {
        let (words, group, q) = (self.words, &self.group, &mut self.heap);
        let cmp = |a: &(usize, f32), b: &(usize, f32)| Self::order(words, group, a, b);
        let last = q.len() - 1;
        q.swap(0, last);
        q.pop();
        let n = q.len();
        let mut k = 0;
        while k < n >> 1 {
            let mut child = 2 * k + 1;
            if child + 1 < n && cmp(&q[child], &q[child + 1]) == Ordering::Greater {
                child += 1;
            }
            if cmp(&q[k], &q[child]) != Ordering::Greater {
                break;
            }
            q.swap(k, child);
            k = child;
        }
    }

    fn add(&mut self, w: Word, score: f32) -> Result<()> {
        if let Some(&(head, _)) = self.heap.first()
            && self.words.syllables(&self.group[head]) != self.words.syllables(&w)
        {
            self.flush_group()?;
        }
        // -0 as 0: one code for both
        let score = score + 0.0;
        self.group.push(w);
        self.heap_offer(self.group.len() - 1, score);
        // past the cap the least ranked goes, not the latest
        if self.heap.len() > MAX_PER_READING {
            self.heap_poll();
            self.dropped += 1;
        }
        Ok(())
    }

    fn flush_group(&mut self) -> Result<()> {
        let words = self.words;
        let spelled = words.syllables(&self.group[self.heap[0].0]);
        let reading: Vec<i32> = spelled.iter().map(|&s| s as i32).collect();
        let mut mine: Vec<(usize, f32)> = Vec::with_capacity(self.heap.len());
        for &(at, score) in &self.heap {
            let text = words.text(&self.group[at]);
            if (self.in_base)(text, &reading) {
                self.base.add(text, score);
                self.base.syl_lengths.push(spelled.len() as u16);
                self.base.syls.extend_from_slice(spelled);
                self.score_set.add(score);
            } else {
                mine.push((at, score));
            }
        }
        let group = std::mem::take(&mut self.group);
        self.heap.clear();
        self.capped()?;
        if mine.is_empty() {
            return Ok(());
        }
        // best first; then by text, so a compile is deterministic
        mine.sort_by(|a, b| (-a.1).total_cmp(&-b.1).then_with(|| words.text(&group[a.0]).cmp(words.text(&group[b.0]))));
        self.enter(&reading, mine.len() as i32);
        while self.depth_words.len() <= reading.len() {
            self.depth_words.push(Part::default());
        }
        for &(at, score) in &mine {
            self.depth_words[reading.len()].add(words.text(&group[at]), score);
            self.score_set.add(score);
        }
        self.trie_words += mine.len();
        self.capped()
    }

    fn capped(&self) -> Result<()> {
        if self.trie_words + self.base.size > MAX_WORDS {
            return Err(CompileError(format!("more than {MAX_WORDS} words")));
        }
        Ok(())
    }

    fn enter(&mut self, reading: &[i32], count: i32) {
        let common = reading.iter().zip(&self.last_reading).take_while(|(a, b)| a == b).count();
        self.close(common);
        for d in common + 1..=reading.len() {
            self.path_children[d - 1] += 1;
            self.path_syl[d] = reading[d - 1];
            self.path_words[d] = 0;
            self.path_children[d] = 0;
        }
        self.path_length = reading.len();
        self.path_words[self.path_length] = count;
        self.last_reading = reading.to_vec();
    }

    fn close(&mut self, depth: usize) {
        for d in (depth + 1..=self.path_length).rev() {
            self.write_node(d);
        }
        self.path_length = depth;
    }

    fn write_node(&mut self, d: usize) {
        while self.depths.len() <= d {
            self.depths.push(Vec::new());
        }
        self.depths[d].extend_from_slice(&[self.path_syl[d], self.path_words[d], self.path_children[d]]);
    }

    fn finish(&mut self) -> Result<()> {
        if !self.heap.is_empty() {
            self.flush_group()?;
        }
        self.close(0);
        self.write_node(0);
        Ok(())
    }

    fn parts(&self) -> impl Iterator<Item = &Part> {
        self.depth_words.iter().chain(std::iter::once(&self.base))
    }

    fn write(&self, stamp: &str, base_of: &str, sources: &[(&str, i32)]) -> Result<Vec<u8>> {
        let size = self.trie_words + self.base.size;
        let hash_size = highest_one_bit((size.max(1) * 2 - 1) as i32);
        let book = if self.score_set.overflow { vec![self.score_set.least] } else { self.score_set.book() };
        let nodes = self.depths.iter().map(|d| d.len() / NODE_INTS).sum::<usize>();
        let chars: usize = self.parts().map(|p| p.chars.len()).sum();
        let header = meta_bytes(&self.meta(stamp, base_of, hash_size, sources, book.len(), nodes, chars))
            .map_err(|e| CompileError(format!("dictionary header: {e}")))?;
        let mut sections: Vec<(i32, Vec<u8>)> = Vec::new();
        let (places, buckets) = self.text_places(hash_size, size);
        sections.push((file::META, header));
        sections.push((file::TEXT_PLACES, places));
        sections.push((file::TEXT_BUCKETS, buckets));
        let lengths = self.parts().flat_map(|p| p.lengths.iter().copied());
        sections.push((file::TEXT_START, starts(chars, size, lengths)));
        sections.push((file::CHARS, self.parts().flat_map(|p| p.chars.iter().flat_map(|c| c.to_le_bytes())).collect()));
        let base_syls = self.base.syls.len();
        sections.push((file::SYL_START, starts(base_syls, self.base.size, self.base.syl_lengths.iter().copied())));
        sections.push((file::SYLLABLES, self.base.syls.iter().flat_map(|&s| s.to_le_bytes()).collect()));
        sections.push((file::SCORE_BOOK, book.iter().flat_map(|f| f.to_bits().to_le_bytes()).collect()));
        let mut scores = Vec::with_capacity(size * 2);
        for s in self.parts().flat_map(|p| p.scores.iter()) {
            scores.extend_from_slice(&(self.code(*s, &book)? as u16).to_le_bytes());
        }
        sections.push((file::SCORES, scores));
        for id in [file::FIRST_CHILD, file::NODE_SYLLABLE, file::WORD_START] {
            sections.push((id, self.trie(id, nodes)));
        }
        Ok(container(KIND_USER_DICTIONARY, VERSION, &sections))
    }

    #[allow(clippy::too_many_arguments)]
    fn meta(
        &self,
        stamp: &str,
        base_of: &str,
        hash_size: i32,
        sources: &[(&str, i32)],
        codes: usize,
        nodes: usize,
        chars: usize,
    ) -> Vec<(String, String)> {
        let one_line = |s: &str| s.replace(['\n', '\r'], " ");
        let all = syllables();
        let named: Vec<String> = sources.iter().map(|(n, c)| format!("{}/{c}", one_line(n))).collect();
        let scores = if self.score_set.overflow { SCORES_LINEAR } else { SCORES_BOOK };
        [
            ("words", (self.trie_words + self.base.size).to_string()),
            ("trieWords", self.trie_words.to_string()),
            ("nodes", nodes.to_string()),
            ("hashSize", hash_size.to_string()),
            ("chars", chars.to_string()),
            ("syllables", self.base.syls.len().to_string()),
            ("scores", scores.to_string()),
            ("scoreCodes", codes.to_string()),
            ("syllableCount", all.count().to_string()),
            ("syllableChecksum", all.checksum(all.count()).to_string()),
            ("stamp", one_line(stamp)),
            ("base", one_line(base_of)),
            (SOURCES, named.join("/")),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect()
    }

    // a score's u16 code: its book index, or its step from the floor up to 0
    fn code(&self, score: f32, book: &[f32]) -> Result<i32> {
        if !self.score_set.overflow {
            return book
                .binary_search_by(|b| b.total_cmp(&score))
                .map(|i| i as i32)
                .map_err(|_| CompileError(format!("score {score} not in the book")));
        }
        let x = (1.0 - score / book[0]) * CODE_MASK as f32;
        Ok(java_round(x).clamp(0, CODE_MASK))
    }

    // the places by text-hash slot, and each slot's end
    fn text_places(&self, hash_size: i32, size: usize) -> (Vec<u8>, Vec<u8>) {
        let mut hashes = Vec::with_capacity(size);
        for part in self.parts() {
            let mut at = 0;
            for &n in &part.lengths {
                hashes.push(file::java_hash(&part.chars[at..at + n as usize]));
                at += n as usize;
            }
        }
        let mut next = vec![0i32; hash_size as usize];
        for &h in &hashes {
            next[file::slot(h, hash_size) as usize] += 1;
        }
        let mut start = 0;
        for n in next.iter_mut() {
            let count = *n;
            *n = start;
            start += count;
        }
        let mut places = vec![0i32; size];
        for (p, &h) in hashes.iter().enumerate() {
            let s = file::slot(h, hash_size) as usize;
            places[next[s] as usize] = p as i32;
            next[s] += 1;
        }
        let mut packed = BitWriter::new(width_for(size.saturating_sub(1) as i32), size);
        places.iter().for_each(|&p| packed.add(p));
        let mut ends = EliasFanoWriter::new(hash_size as usize + 1, size as i32);
        ends.add(0);
        next.iter().for_each(|&e| ends.add(e));
        (packed.finish(), ends.finish())
    }

    fn trie(&self, id: i32, nodes: usize) -> Vec<u8> {
        let trie_words = self.trie_words as i32;
        let (width, count) = match id {
            file::FIRST_CHILD => (width_for(nodes as i32), nodes + 1),
            file::NODE_SYLLABLE => (width_for(syllables().count() as i32 - 1), nodes),
            _ => (width_for(trie_words), nodes + 1),
        };
        let mut w = BitWriter::new(width, count);
        let (mut children, mut words) = (1, 0);
        for row in self.depths.iter().flat_map(|d| d.chunks_exact(NODE_INTS)) {
            match id {
                file::FIRST_CHILD => {
                    w.add(children);
                    children += row[2];
                }
                file::NODE_SYLLABLE => w.add(row[0]),
                _ => {
                    w.add(words);
                    words += row[1];
                }
            }
        }
        match id {
            file::FIRST_CHILD => w.add(nodes as i32),
            file::WORD_START => w.add(words),
            _ => {}
        }
        w.finish()
    }
}

// Math.round(float): the nearest int, halves up
pub(crate) fn java_round(x: f32) -> i32 {
    if x.is_nan() {
        return 0;
    }
    ((x as f64) + 0.5).floor().clamp(i32::MIN as f64, i32::MAX as f64) as i32
}

fn highest_one_bit(n: i32) -> i32 {
    if n <= 0 { 0 } else { 1 << (31 - n.leading_zeros()) }
}

/// `BitPacked.widthFor`.
pub fn width_for(max: i32) -> u32 {
    (32 - max.leading_zeros()).max(1)
}

fn starts(end: usize, count: usize, lengths: impl Iterator<Item = u16>) -> Vec<u8> {
    let mut w = BitWriter::new(width_for(end as i32), count + 1);
    let mut at = 0;
    w.add(at);
    for l in lengths {
        at += l as i32;
        w.add(at);
    }
    w.finish()
}

/// `BitPacked.Writer`: `u32 width, u32 size`, then the values [width] bits each, in 64-bit words.
pub struct BitWriter {
    out: Vec<u8>,
    width: u32,
    bits: u64,
    used: u32,
}

impl BitWriter {
    pub fn new(width: u32, size: usize) -> Self {
        let mut out = Vec::with_capacity(8 + (size * width as usize).div_ceil(64) * 8);
        out.extend_from_slice(&width.to_le_bytes());
        out.extend_from_slice(&(size as u32).to_le_bytes());
        BitWriter { out, width, bits: 0, used: 0 }
    }

    pub fn add(&mut self, value: i32) {
        let v = value as u64;
        self.bits |= v << self.used;
        self.used += self.width;
        if self.used >= 64 {
            self.out.extend_from_slice(&self.bits.to_le_bytes());
            self.used -= 64;
            self.bits = if self.used == 0 { 0 } else { v >> (self.width - self.used) };
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        if self.used > 0 {
            self.out.extend_from_slice(&self.bits.to_le_bytes());
        }
        self.out
    }
}

const SAMPLE: usize = 64;

/// `EliasFano.Writer`: `u32 lowWidth, u32 size, u32 upperWords, u32 sampleCount`, low bits, upper bits in unary,
/// then every 64th set bit's position.
pub struct EliasFanoWriter {
    out: Vec<u8>,
    low_width: u32,
    upper: Vec<u64>,
    samples: Vec<u32>,
    count: usize,
    low_used: u32,
    low_word: u64,
}

impl EliasFanoWriter {
    pub fn new(size: usize, max: i32) -> Self {
        let low_width = if size == 0 { 0 } else { 63 - ((max as i64 + 1) / size as i64).max(1).leading_zeros() };
        let upper_bits = size as u64 + ((max as u64) >> low_width) + 1;
        let upper = vec![0u64; upper_bits.div_ceil(64) as usize];
        let samples = vec![0u32; size.div_ceil(SAMPLE)];
        let mut out = Vec::new();
        for v in [low_width, size as u32, upper.len() as u32, samples.len() as u32] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        EliasFanoWriter { out, low_width, upper, samples, count: 0, low_used: 0, low_word: 0 }
    }

    pub fn add(&mut self, value: i32) {
        let v = value as u64;
        if self.low_width > 0 {
            let bits = v & ((1u64 << self.low_width) - 1);
            self.low_word |= bits << self.low_used;
            self.low_used += self.low_width;
            if self.low_used >= 64 {
                self.out.extend_from_slice(&self.low_word.to_le_bytes());
                self.low_used -= 64;
                self.low_word = if self.low_used == 0 { 0 } else { bits >> (self.low_width - self.low_used) };
            }
        }
        let bit = (v >> self.low_width) + self.count as u64;
        self.upper[(bit >> 6) as usize] |= 1u64 << (bit & 63);
        if self.count % SAMPLE == 0 {
            self.samples[self.count / SAMPLE] = bit as u32;
        }
        self.count += 1;
    }

    pub fn finish(mut self) -> Vec<u8> {
        if self.low_used > 0 {
            self.out.extend_from_slice(&self.low_word.to_le_bytes());
        }
        for w in &self.upper {
            self.out.extend_from_slice(&w.to_le_bytes());
        }
        for s in &self.samples {
            self.out.extend_from_slice(&s.to_le_bytes());
        }
        self.out
    }
}

/// `DataFile.metaBytes`: `key=value` lines, refused for a key with `=` or a line break, or too many bytes.
pub fn meta_bytes(meta: &[(String, String)]) -> std::result::Result<Vec<u8>, String> {
    let mut out = String::new();
    for (k, v) in meta {
        if k.contains(['=', '\n', '\r']) || v.contains(['\n', '\r']) {
            return Err(format!("bad meta entry {k}={v}"));
        }
        out.push_str(&format!("{k}={v}\n"));
    }
    if out.len() > MAX_META_BYTES {
        return Err(format!("meta section of {} bytes, over {MAX_META_BYTES}", out.len()));
    }
    Ok(out.into_bytes())
}

/// `DataFile.stream`'s layout: the header, then the sections in the order given, each 8-byte aligned.
pub fn container(kind: u32, kind_version: u32, sections: &[(i32, Vec<u8>)]) -> Vec<u8> {
    let align = |n: usize| (n + 7) & !7;
    let mut out = Vec::new();
    out.extend_from_slice(b"FCITXIME");
    for v in [DataFile::VERSION, kind, sections.len() as u32, kind_version] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    let mut body = vec![0u8; align(24 + sections.len() * 24)];
    for (id, bytes) in sections {
        body.resize(align(body.len()), 0);
        out.extend_from_slice(&id.to_le_bytes());
        out.extend_from_slice(&crc32(bytes).to_le_bytes());
        out.extend_from_slice(&(body.len() as u64).to_le_bytes());
        out.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        body.extend_from_slice(bytes);
    }
    body[..out.len()].copy_from_slice(&out);
    body
}
