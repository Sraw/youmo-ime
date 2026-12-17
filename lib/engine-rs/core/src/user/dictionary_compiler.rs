// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The dictionaries the user merged, compiled into one [DictionaryFile](super::DictionaryFile)'s bytes
//! (`DictionaryCompiler`). Words come out in the trie's breadth-first order, a node's words by score; those the base
//! dictionary has (`in_base`) are kept past the trie's words, found by text only, so a second arc cannot bring back
//! one the user blocked. It runs in the keyboard's process, so what it holds is bounded whatever the words ([BUDGET]):
//! they are sorted in runs on the disk, merged, and the file is written a section at a time.

use super::Entry;
use super::dictionary_file::{self as file, CODE_MASK, KIND_USER_DICTIONARY, SCORES_BOOK, SCORES_LINEAR, VERSION};
use super::imports::word_text;
use super::source_text::{is_blank, java_float, split_values};
use crate::data::write::{BitWriter, Container, EliasFanoWriter, Sink, meta_bytes, width_for};
use crate::data::{DataFile, PinyinData, PinyinDictionary};
use crate::english::chars::is_digit;
use crate::pinyin::syllables;
use std::cmp::Ordering;
use std::collections::binary_heap::PeekMut;
use std::collections::{BinaryHeap, HashSet};
use std::fmt;
use std::fs::File;
use std::io::{self, BufReader, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, OnceLock};

pub const MAX_WORDS: usize = 4_000_000;
/// More lines than this is no source of [MAX_WORDS]; twice, so a file listed with itself still compiles.
pub const MAX_LINES: usize = MAX_WORDS * 2;
pub const MAX_SYLLABLES: usize = 32;
const MAX_TEXT: usize = MAX_SYLLABLES * 2;
/// More words than this of one reading are left out, the least ranked first.
pub const MAX_PER_READING: usize = 16_384;
const SOURCES: &str = "sources";
const MAX_CODES: usize = 1 << 16;
// a node's syllable, words and children
const NODE_BYTES: u64 = 12;
// how many words are merged between two tellings of the share
const WORDS_A_TELL: usize = 1 << 14;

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

impl From<io::Error> for CompileError {
    fn from(e: io::Error) -> Self {
        CompileError(e.to_string())
    }
}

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
/// All of it in memory: [Compiler::beside] for one a user made.
pub fn compile(
    sources: &[&[&str]],
    stamp: &str,
    base: &str,
    in_base: &dyn Fn(&[u16], &[i32]) -> bool,
    names: &[&str],
) -> Result<Compiled> {
    in_memory(Compiler::new(names, None, BUDGET), sources, stamp, base, in_base)
}

fn in_memory(
    mut c: Compiler,
    sources: &[&[&str]],
    stamp: &str,
    base: &str,
    in_base: &dyn Fn(&[u16], &[i32]) -> bool,
) -> Result<Compiled> {
    for (i, source) in sources.iter().enumerate() {
        source.iter().try_for_each(|line| c.line(i, line))?;
    }
    let mut out = Cursor::new(Vec::new());
    let made = c.write(&mut out, stamp, base, in_base, &mut |_| true)?;
    Ok(Compiled { bytes: out.into_inner(), words: made.words, in_base: made.in_base, unread: made.unread })
}

/// What a compile holds in memory before it goes to files.
#[derive(Clone, Copy)]
struct Budget {
    /// Of the words read and not yet sorted.
    units: usize,
    words: usize,
    /// Of each of the sorted words' streams, some 140 at most.
    stream: usize,
}

// 16, 8 and 9 MB; with fewer units the most words of the longest would be more runs than iOS lets a process open files
const BUDGET: Budget = Budget { units: 8 << 20, words: 512 << 10, stream: 64 << 10 };

/// [compile] a line at a time into a file, its memory bounded whatever the words: they are sorted in runs and kept by
/// depth in files of `.<dest>.build`, gone when it ends; one a killed compile left goes at the next that needs it.
pub struct Compiler {
    names: Vec<String>,
    words: Words,
    runs: Vec<Stream>,
    lines: usize,
    kinds: Vec<Kind>,
    counts: Vec<i32>,
    unread: i32,
    dest: PathBuf,
    /// Puts the written file in its place; Windows' retries while a scanner holds it.
    pub rename: fn(&Path, &Path) -> io::Result<()>,
    work: Option<Arc<WorkDir>>,
    budget: Budget,
}

impl Compiler {
    pub fn beside(names: &[&str], dest: &Path) -> Self {
        let name = dest.file_name().unwrap_or_default().to_string_lossy();
        let work = WorkDir::at(dest.with_file_name(format!(".{name}.build")));
        Compiler { dest: dest.to_path_buf(), ..Self::new(names, Some(work), BUDGET) }
    }

    fn new(names: &[&str], work: Option<WorkDir>, budget: Budget) -> Self {
        Compiler {
            counts: vec![0; names.len()],
            kinds: names.iter().map(|_| Kind::default()).collect(),
            names: names.iter().map(|n| n.to_string()).collect(),
            words: Words::default(),
            runs: Vec::new(),
            lines: 0,
            unread: 0,
            dest: PathBuf::new(),
            rename: |from, to| std::fs::rename(from, to),
            work: work.map(Arc::new),
            budget,
        }
    }

    /// A line of the source of that place among the names.
    pub fn line(&mut self, source: usize, line: &str) -> Result<()> {
        if is_blank(line) || line.starts_with('#') {
            return Ok(());
        }
        let Some((entry, weight)) = read(line) else {
            self.unread += 1;
            return Ok(());
        };
        self.lines += 1;
        if self.lines > MAX_LINES {
            return Err(CompileError(format!("more than {MAX_LINES} lines")));
        }
        if self.work.is_some() && self.words.full(&entry, &self.budget) {
            self.spill()?;
        }
        self.kinds[source].see(weight);
        self.words.add(&entry, source, weight);
        self.counts[source] += 1;
        Ok(())
    }

    fn spill(&mut self) -> Result<()> {
        self.words.sort();
        let mut run = Stream::new(&self.work, self.budget.stream);
        let mut record = Vec::new();
        for w in &self.words.words {
            record.clear();
            record.extend_from_slice(&[w.syllables, w.text]);
            record.extend_from_slice(&w.source.to_le_bytes());
            record.extend_from_slice(&w.weight.to_bits().to_le_bytes());
            record.extend(self.words.units(w).iter().flat_map(|u| u.to_le_bytes()));
            run.write(&record)?;
        }
        run.spill()?;
        run.held = Vec::new();
        self.runs.push(run);
        self.words.units.clear();
        self.words.words.clear();
        Ok(())
    }

    /// The file at its place, whole or not at all; [went] is told the share of the words merged, 0 to 1, then 1 to 2
    /// of the file written, and cancels with false, up to the moment the file takes its place.
    pub fn finish(
        self,
        stamp: &str,
        base: &str,
        in_base: &dyn Fn(&[u16], &[i32]) -> bool,
        went: &mut dyn FnMut(f32) -> bool,
    ) -> Result<Made> {
        let (dest, rename) = (self.dest.clone(), self.rename);
        let mut temp = dest.clone().into_os_string();
        temp.push(".tmp");
        let temp = PathBuf::from(temp);
        let made = File::create(&temp).map_err(CompileError::from).and_then(|mut file| {
            let made = self.write(&mut file, stamp, base, in_base, went)?;
            file.sync_all()?;
            if !went(WRITTEN) {
                return Err(CompileError(CANCELLED.into()));
            }
            drop(file);
            rename(&temp, &dest)?;
            Ok(made)
        });
        if made.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        made
    }

    fn write(
        mut self,
        to: &mut dyn Sink,
        stamp: &str,
        base: &str,
        in_base: &dyn Fn(&[u16], &[i32]) -> bool,
        went: &mut dyn FnMut(f32) -> bool,
    ) -> Result<Made> {
        if self.runs.is_empty() {
            self.words.sort();
        } else {
            self.spill()?;
            self.words = Words::default();
        }
        let Compiler { names, words, runs, lines, kinds, counts, mut unread, work, budget, .. } = self;
        // a word no weight ranks gets the least any source ranks: below every weighted word, whatever the source
        let floor = kinds.iter().map(Kind::worst).fold(None, |m: Option<f32>, w| Some(m.map_or(w, |m| java_min(m, w))));
        let floor = floor.filter(|f| f.is_finite()).unwrap_or(0.0);
        let score = |w: &Word| {
            let s = kinds[w.source as usize].score(w.weight);
            if s.is_nan() { floor } else { s }
        };
        let mut out = Output::new(in_base, &work, budget.stream);
        let mut taken = 0;
        // the word last come, held till another does: the same one again keeps the better score
        let mut last: Option<(Spelled, f32)> = None;
        let mut each = |spelled: &[u16], text: &[u16], w: &Word| {
            if taken % WORDS_A_TELL == 0 && !went(taken as f32 / lines as f32) {
                return Err(CompileError(CANCELLED.into()));
            }
            taken += 1;
            let s = score(w);
            match &mut last {
                Some((l, best)) if l.syllables == spelled && l.text == text => {
                    if s > *best {
                        *best = s;
                    }
                }
                Some((l, best)) => {
                    out.add(&l.syllables, &l.text, *best)?;
                    l.set(spelled, text);
                    *best = s;
                }
                None => last = Some((Spelled { syllables: spelled.to_vec(), text: text.to_vec() }, s)),
            }
            Ok(())
        };
        if runs.is_empty() {
            words.words.iter().try_for_each(|w| {
                let (syllables, text) = words.units(w).split_at(w.syllables as usize);
                each(syllables, text, w)
            })?;
        } else {
            merge(&runs, each)?;
        }
        if let Some((l, best)) = last {
            out.add(&l.syllables, &l.text, best)?;
        }
        drop((runs, words));
        out.finish()?;
        unread += out.dropped;
        let sources: Vec<(&str, i32)> = names.iter().map(String::as_str).zip(counts).collect();
        out.write(to, stamp, base, &sources, went)?;
        let size = out.trie_words + out.base.size;
        Ok(Made { words: size as i32, in_base: out.base.size as i32, unread })
    }
}

/// What a compile made: its words, those apart from the trie (the base has them), and the lines not read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Made {
    pub words: i32,
    pub in_base: i32,
    pub unread: i32,
}

// the share told once all is written
const WRITTEN: f32 = 2.0;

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

fn read(line: &str) -> Option<(Entry, f32)> {
    let fields = split_values(line);
    if !(2..=3).contains(&fields.len()) {
        return None;
    }
    let entry = word_text::entry(&fields[0], &fields[1])?;
    let weight = if fields.len() == 3 { java_float(&fields[2])? } else { 0.0 };
    let fits = weight.is_finite() && entry.syllables.len() <= MAX_SYLLABLES && entry.text.len() <= MAX_TEXT;
    fits.then_some((entry, weight))
}

/// The words read since the last run: their syllables, then their text, in [units].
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
    fn full(&self, entry: &Entry, budget: &Budget) -> bool {
        self.words.len() == budget.words
            || self.units.len() + entry.syllables.len() + entry.text.len() > budget.units && !self.words.is_empty()
    }

    fn add(&mut self, entry: &Entry, source: usize, weight: f32) {
        let (at, syllables, text) = (self.units.len() as u32, entry.syllables.len() as u8, entry.text.len() as u8);
        self.words.push(Word { at, syllables, text, source: source as u16, weight });
        self.units.extend(entry.syllables.iter().map(|&s| s as u16));
        self.units.extend_from_slice(&entry.text);
    }

    fn units(&self, w: &Word) -> &[u16] {
        &self.units[w.at as usize..][..w.syllables as usize + w.text as usize]
    }

    fn sort(&mut self) {
        let mut words = std::mem::take(&mut self.words);
        words.sort_by(|a, b| in_order(self.units(a), a, self.units(b), b));
        self.words = words;
    }
}

// syllables, then their count, then the text by UTF-16 units
fn in_order(a: &[u16], wa: &Word, b: &[u16], wb: &Word) -> Ordering {
    let ((sa, ta), (sb, tb)) = (a.split_at(wa.syllables as usize), b.split_at(wb.syllables as usize));
    sa.cmp(sb).then_with(|| ta.cmp(tb))
}

struct Spelled {
    syllables: Vec<u16>,
    text: Vec<u16>,
}

impl Spelled {
    fn set(&mut self, syllables: &[u16], text: &[u16]) {
        self.syllables.clear();
        self.syllables.extend_from_slice(syllables);
        self.text.clear();
        self.text.extend_from_slice(text);
    }
}

/// The directory of a compile's files, made with the first of them and deleted with the last.
struct WorkDir {
    path: PathBuf,
    made: OnceLock<bool>,
    files: AtomicU32,
}

impl WorkDir {
    fn at(path: PathBuf) -> Self {
        WorkDir { path, made: OnceLock::new(), files: AtomicU32::new(0) }
    }

    fn file(&self) -> io::Result<File> {
        if self.made.get().is_none() {
            let _ = std::fs::remove_dir_all(&self.path);
            std::fs::create_dir(&self.path)?;
            let _ = self.made.set(true);
        }
        let name = self.files.fetch_add(1, Relaxed).to_string();
        File::options().read(true).write(true).create_new(true).open(self.path.join(name))
    }
}

impl Drop for WorkDir {
    fn drop(&mut self) {
        if self.made.get().is_some() {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

/// Bytes written, then read back in order: past [room] in a file of the work directory; with no directory all in
/// memory.
struct Stream {
    held: Vec<u8>,
    room: usize,
    file: Option<File>,
    work: Option<Arc<WorkDir>>,
    bytes: u64,
}

impl Stream {
    fn new(work: &Option<Arc<WorkDir>>, room: usize) -> Self {
        Stream { held: Vec::new(), room, file: None, work: work.clone(), bytes: 0 }
    }

    fn write(&mut self, bytes: &[u8]) -> io::Result<()> {
        if self.work.is_some() && self.held.len() + bytes.len() > self.room {
            self.spill()?;
        }
        self.held.extend_from_slice(bytes);
        self.bytes += bytes.len() as u64;
        Ok(())
    }

    fn spill(&mut self) -> io::Result<()> {
        let Some(work) = &self.work else { return Ok(()) };
        let file = match &mut self.file {
            Some(f) => f,
            None => self.file.insert(work.file()?),
        };
        file.write_all(&self.held)?;
        self.held.clear();
        Ok(())
    }

    // no more than a text's
    fn units(&mut self, units: &[u16]) -> io::Result<()> {
        let mut bytes = [0; 2 * MAX_TEXT];
        for (to, u) in bytes.chunks_exact_mut(2).zip(units) {
            to.copy_from_slice(&u.to_le_bytes());
        }
        self.write(&bytes[..2 * units.len()])
    }

    fn read(&self) -> io::Result<Box<dyn Read + '_>> {
        Ok(match &self.file {
            Some(file) => {
                let mut file: &File = file;
                file.seek(SeekFrom::Start(0))?;
                Box::new(BufReader::with_capacity(BUFFER, file).chain(&self.held[..]))
            }
            None => Box::new(&self.held[..]),
        })
    }

    fn u16s(&self, mut each: impl FnMut(u16) -> Result<()>) -> Result<()> {
        let mut input = self.read()?;
        (0..self.bytes / 2).try_for_each(|_| each(u16::from_le_bytes(take(&mut input)?)))
    }

    fn copy(&self, to: &mut dyn Write) -> Result<()> {
        io::copy(&mut self.read()?, to)?;
        Ok(())
    }
}

const BUFFER: usize = 64 << 10;

fn take<const N: usize>(input: &mut dyn Read) -> io::Result<[u8; N]> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes)?;
    Ok(bytes)
}

// a run's next word
struct Head<'r> {
    input: Box<dyn Read + 'r>,
    left: u64,
    word: Word,
    units: Vec<u16>,
}

impl Head<'_> {
    // false at the run's end
    fn next(&mut self) -> io::Result<bool> {
        if self.left == 0 {
            return Ok(false);
        }
        let [syllables, text, s0, s1, w0, w1, w2, w3] = take(&mut self.input)?;
        let (source, weight) = (u16::from_le_bytes([s0, s1]), f32::from_bits(u32::from_le_bytes([w0, w1, w2, w3])));
        self.word = Word { at: 0, syllables, text, source, weight };
        let n = syllables as usize + text as usize;
        let mut bytes = [0; 2 * (MAX_SYLLABLES + MAX_TEXT)];
        self.input.read_exact(&mut bytes[..2 * n])?;
        self.units.clear();
        self.units.extend(bytes[..2 * n].chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])));
        self.left -= 8 + 2 * n as u64;
        Ok(true)
    }
}

// turned round: the heap's head is the first in order
impl Ord for Head<'_> {
    fn cmp(&self, other: &Self) -> Ordering {
        in_order(&other.units, &other.word, &self.units, &self.word)
    }
}

impl PartialOrd for Head<'_> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl PartialEq for Head<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Head<'_> {}

// the words of [runs] in order, the same one as often as it came
fn merge(runs: &[Stream], mut each: impl FnMut(&[u16], &[u16], &Word) -> Result<()>) -> Result<()> {
    let mut heads = BinaryHeap::with_capacity(runs.len());
    for run in runs {
        let word = Word { at: 0, syllables: 0, text: 0, source: 0, weight: 0.0 };
        let mut head = Head { input: run.read()?, left: run.bytes, word, units: Vec::new() };
        if head.next()? {
            heads.push(head);
        }
    }
    while let Some(mut head) = heads.peek_mut() {
        let (syllables, text) = head.units.split_at(head.word.syllables as usize);
        each(syllables, text, &head.word)?;
        if !head.next()? {
            PeekMut::pop(head);
        }
    }
    Ok(())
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
struct Part {
    lengths: Stream,
    chars: Stream,
    scores: Stream,
    syl_lengths: Stream,
    syls: Stream,
    size: usize,
}

impl Part {
    fn new(work: &Option<Arc<WorkDir>>, room: usize) -> Self {
        let stream = || Stream::new(work, room);
        Part { lengths: stream(), chars: stream(), scores: stream(), syl_lengths: stream(), syls: stream(), size: 0 }
    }

    fn add(&mut self, text: &[u16], score: f32) -> io::Result<()> {
        self.size += 1;
        self.chars.units(text)?;
        self.lengths.write(&(text.len() as u16).to_le_bytes())?;
        self.scores.write(&score.to_bits().to_le_bytes())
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

struct Output<'b> {
    in_base: &'b dyn Fn(&[u16], &[i32]) -> bool,
    work: Option<Arc<WorkDir>>,
    room: usize,
    depth_words: Vec<Part>,
    base: Part,
    score_set: ScoreSet,
    trie_words: usize,
    // the reading being gathered and its words' texts, and java.util.PriorityQueue's heap of them (index, score) as
    // its array: base words are kept in the array's order
    reading: Vec<u16>,
    texts: Texts,
    heap: Vec<(usize, f32)>,
    dropped: i32,
    path_syl: [i32; MAX_SYLLABLES + 1],
    path_words: [i32; MAX_SYLLABLES + 1],
    path_children: [i32; MAX_SYLLABLES + 1],
    path_length: usize,
    last_reading: Vec<i32>,
    depths: Vec<Stream>,
}

/// A reading's texts, each in a place as long as the longest: one dropped leaves its place to the next.
#[derive(Default)]
struct Texts {
    units: Vec<u16>,
    lengths: Vec<u8>,
    free: Option<usize>,
}

impl Texts {
    fn add(&mut self, text: &[u16]) -> usize {
        let at = self.free.take().unwrap_or_else(|| {
            self.units.resize(self.units.len() + MAX_TEXT, 0);
            self.lengths.push(0);
            self.lengths.len() - 1
        });
        self.units[at * MAX_TEXT..][..text.len()].copy_from_slice(text);
        self.lengths[at] = text.len() as u8;
        at
    }

    fn get(&self, at: usize) -> &[u16] {
        &self.units[at * MAX_TEXT..][..self.lengths[at] as usize]
    }

    fn clear(&mut self) {
        self.units.clear();
        self.lengths.clear();
        self.free = None;
    }
}

impl<'b> Output<'b> {
    fn new(in_base: &'b dyn Fn(&[u16], &[i32]) -> bool, work: &Option<Arc<WorkDir>>, room: usize) -> Self {
        Output {
            in_base,
            work: work.clone(),
            room,
            depth_words: Vec::new(),
            base: Part::new(work, room),
            score_set: ScoreSet { bits: HashSet::new(), overflow: false, least: 0.0 },
            trie_words: 0,
            reading: Vec::new(),
            texts: Texts::default(),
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
    fn order(texts: &Texts, a: &(usize, f32), b: &(usize, f32)) -> Ordering {
        a.1.total_cmp(&b.1).then_with(|| texts.get(b.0).cmp(texts.get(a.0)))
    }

    fn heap_offer(&mut self, at: usize, score: f32) {
        let (texts, q) = (&self.texts, &mut self.heap);
        q.push((at, score));
        let mut k = q.len() - 1;
        while k > 0 {
            let parent = (k - 1) >> 1;
            if Self::order(texts, &q[k], &q[parent]) != Ordering::Less {
                break;
            }
            q.swap(k, parent);
            k = parent;
        }
    }

    fn heap_poll(&mut self) {
        let (texts, q) = (&self.texts, &mut self.heap);
        let last = q.len() - 1;
        q.swap(0, last);
        let least = q.pop();
        let n = q.len();
        let mut k = 0;
        while k < n >> 1 {
            let mut child = 2 * k + 1;
            if child + 1 < n && Self::order(texts, &q[child], &q[child + 1]) == Ordering::Greater {
                child += 1;
            }
            if Self::order(texts, &q[k], &q[child]) != Ordering::Greater {
                break;
            }
            q.swap(k, child);
            k = child;
        }
        self.texts.free = least.map(|(at, _)| at);
    }

    fn add(&mut self, syllables: &[u16], text: &[u16], score: f32) -> Result<()> {
        if !self.heap.is_empty() && self.reading != syllables {
            self.flush_group()?;
        }
        if self.heap.is_empty() {
            self.reading.clear();
            self.reading.extend_from_slice(syllables);
        }
        let at = self.texts.add(text);
        // -0 as 0: one code for both
        self.heap_offer(at, score + 0.0);
        // past the cap the least ranked goes, not the latest
        if self.heap.len() > MAX_PER_READING {
            self.heap_poll();
            self.dropped += 1;
        }
        Ok(())
    }

    fn flush_group(&mut self) -> Result<()> {
        let reading: Vec<i32> = self.reading.iter().map(|&s| s as i32).collect();
        let mut mine: Vec<(usize, f32)> = Vec::with_capacity(self.heap.len());
        for &(at, score) in &self.heap {
            let text = self.texts.get(at);
            if (self.in_base)(text, &reading) {
                self.base.add(text, score)?;
                self.base.syl_lengths.write(&(reading.len() as u16).to_le_bytes())?;
                self.base.syls.units(&self.reading)?;
                self.score_set.add(score);
            } else {
                mine.push((at, score));
            }
        }
        self.heap.clear();
        self.capped()?;
        if !mine.is_empty() {
            // best first; then by text, so a compile is deterministic
            let texts = &self.texts;
            mine.sort_by(|a, b| (-a.1).total_cmp(&-b.1).then_with(|| texts.get(a.0).cmp(texts.get(b.0))));
            self.enter(&reading, mine.len() as i32)?;
            while self.depth_words.len() <= reading.len() {
                self.depth_words.push(Part::new(&self.work, self.room));
            }
            for &(at, score) in &mine {
                self.depth_words[reading.len()].add(self.texts.get(at), score)?;
                self.score_set.add(score);
            }
            self.trie_words += mine.len();
        }
        self.texts.clear();
        self.capped()
    }

    fn capped(&self) -> Result<()> {
        if self.trie_words + self.base.size > MAX_WORDS {
            return Err(CompileError(format!("more than {MAX_WORDS} words")));
        }
        Ok(())
    }

    fn enter(&mut self, reading: &[i32], count: i32) -> io::Result<()> {
        let common = reading.iter().zip(&self.last_reading).take_while(|(a, b)| a == b).count();
        self.close(common)?;
        for d in common + 1..=reading.len() {
            self.path_children[d - 1] += 1;
            self.path_syl[d] = reading[d - 1];
            self.path_words[d] = 0;
            self.path_children[d] = 0;
        }
        self.path_length = reading.len();
        self.path_words[self.path_length] = count;
        self.last_reading = reading.to_vec();
        Ok(())
    }

    fn close(&mut self, depth: usize) -> io::Result<()> {
        (depth + 1..=self.path_length).rev().try_for_each(|d| self.write_node(d))?;
        self.path_length = depth;
        Ok(())
    }

    fn write_node(&mut self, d: usize) -> io::Result<()> {
        while self.depths.len() <= d {
            self.depths.push(Stream::new(&self.work, self.room));
        }
        let mut row = [0; NODE_BYTES as usize];
        for (to, v) in row.chunks_exact_mut(4).zip([self.path_syl[d], self.path_words[d], self.path_children[d]]) {
            to.copy_from_slice(&v.to_le_bytes());
        }
        self.depths[d].write(&row)
    }

    fn finish(&mut self) -> Result<()> {
        if !self.heap.is_empty() {
            self.flush_group()?;
        }
        self.close(0)?;
        self.write_node(0)?;
        self.texts = Texts::default();
        Ok(())
    }

    fn parts(&self) -> impl Iterator<Item = &Part> {
        self.depth_words.iter().chain(std::iter::once(&self.base))
    }

    fn write(
        &self,
        to: &mut dyn Sink,
        stamp: &str,
        base_of: &str,
        sources: &[(&str, i32)],
        went: &mut dyn FnMut(f32) -> bool,
    ) -> Result<()> {
        let size = self.trie_words + self.base.size;
        let hash_size = highest_one_bit((size.max(1) * 2 - 1) as i32);
        let book = if self.score_set.overflow { vec![self.score_set.least] } else { self.score_set.book() };
        let nodes = (self.depths.iter().map(|d| d.bytes).sum::<u64>() / NODE_BYTES) as usize;
        let chars = (self.parts().map(|p| p.chars.bytes).sum::<u64>() / 2) as usize;
        let header = meta_bytes(&self.meta(stamp, base_of, hash_size, sources, book.len(), nodes, chars))
            .map_err(|e| CompileError(format!("dictionary header: {e}")))?;
        // the text index first: its arrays, the most the write holds, let go before the rest
        let mut buckets = Vec::new();
        let mut file = Container::new(to, KIND_USER_DICTIONARY, VERSION, SECTIONS.len())?;
        for (n, &id) in SECTIONS.iter().enumerate() {
            if !went(1.0 + n as f32 / SECTIONS.len() as f32) {
                return Err(CompileError(CANCELLED.into()));
            }
            file.section(id, |out: &mut dyn Write| match id {
                file::META => Ok(out.write_all(&header)?),
                file::TEXT_PLACES => {
                    buckets = self.text_places(out, hash_size, size)?;
                    Ok(())
                }
                file::TEXT_BUCKETS => {
                    let mut ends = EliasFanoWriter::new(out, hash_size as usize + 1, size as i32)?;
                    ends.add(0)?;
                    std::mem::take(&mut buckets).iter().try_for_each(|&e| ends.add(e))?;
                    Ok(ends.finish()?)
                }
                file::TEXT_START => starts(out, chars, size, self.parts().map(|p| &p.lengths)),
                file::CHARS => self.parts().try_for_each(|p| p.chars.copy(out)),
                file::SYL_START => {
                    let syllables = (self.base.syls.bytes / 2) as usize;
                    starts(out, syllables, self.base.size, std::iter::once(&self.base.syl_lengths))
                }
                file::SYLLABLES => self.base.syls.copy(out),
                file::SCORE_BOOK => Ok(book.iter().try_for_each(|f| out.write_all(&f.to_bits().to_le_bytes()))?),
                file::SCORES => self.parts().try_for_each(|p| {
                    let mut input = p.scores.read()?;
                    (0..p.size).try_for_each(|_| {
                        let score = f32::from_bits(u32::from_le_bytes(take(&mut input)?));
                        Ok(out.write_all(&(self.code(score, &book)? as u16).to_le_bytes())?)
                    })
                }),
                _ => self.trie(out, id, nodes),
            })?;
        }
        Ok(file.finish()?)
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
            ("syllables", (self.base.syls.bytes / 2).to_string()),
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

    // the places by text-hash slot written to [out]; each slot's end
    fn text_places(&self, out: &mut dyn Write, hash_size: i32, size: usize) -> Result<Vec<i32>> {
        let mut next = vec![0i32; hash_size as usize];
        self.hashes(|_, h| next[file::slot(h, hash_size) as usize] += 1)?;
        let mut start = 0;
        for n in next.iter_mut() {
            let count = *n;
            *n = start;
            start += count;
        }
        let mut places = vec![0i32; size];
        self.hashes(|p, h| {
            let s = file::slot(h, hash_size) as usize;
            places[next[s] as usize] = p;
            next[s] += 1;
        })?;
        let mut packed = BitWriter::new(out, width_for(size.saturating_sub(1) as i32), size)?;
        places.iter().try_for_each(|&p| packed.add(p))?;
        packed.finish()?;
        Ok(next)
    }

    fn hashes(&self, mut each: impl FnMut(i32, i32)) -> Result<()> {
        let mut place = 0;
        for part in self.parts() {
            let mut chars = part.chars.read()?;
            part.lengths.u16s(|n| {
                let mut bytes = [0; 2 * MAX_TEXT];
                chars.read_exact(&mut bytes[..2 * n as usize])?;
                let mut text = [0; MAX_TEXT];
                for (c, b) in text.iter_mut().zip(bytes[..2 * n as usize].chunks_exact(2)) {
                    *c = u16::from_le_bytes([b[0], b[1]]);
                }
                each(place, file::java_hash(&text[..n as usize]));
                place += 1;
                Ok(())
            })?;
        }
        Ok(())
    }

    fn trie(&self, out: &mut dyn Write, id: i32, nodes: usize) -> Result<()> {
        let trie_words = self.trie_words as i32;
        let (width, count) = match id {
            file::FIRST_CHILD => (width_for(nodes as i32), nodes + 1),
            file::NODE_SYLLABLE => (width_for(syllables().count() as i32 - 1), nodes),
            _ => (width_for(trie_words), nodes + 1),
        };
        let mut w = BitWriter::new(out, width, count)?;
        let (mut children, mut words) = (1, 0);
        for depth in &self.depths {
            let mut input = depth.read()?;
            for _ in 0..depth.bytes / NODE_BYTES {
                let mut row = [0; 3];
                for v in &mut row {
                    *v = i32::from_le_bytes(take(&mut input)?);
                }
                match id {
                    file::FIRST_CHILD => {
                        w.add(children)?;
                        children += row[2];
                    }
                    file::NODE_SYLLABLE => w.add(row[0])?,
                    _ => {
                        w.add(words)?;
                        words += row[1];
                    }
                }
            }
        }
        match id {
            file::FIRST_CHILD => w.add(nodes as i32)?,
            file::WORD_START => w.add(words)?,
            _ => {}
        }
        Ok(w.finish()?)
    }
}

// a file's sections in the order written
const SECTIONS: [i32; 12] = [
    file::META,
    file::TEXT_PLACES,
    file::TEXT_BUCKETS,
    file::TEXT_START,
    file::CHARS,
    file::SYL_START,
    file::SYLLABLES,
    file::SCORE_BOOK,
    file::SCORES,
    file::FIRST_CHILD,
    file::NODE_SYLLABLE,
    file::WORD_START,
];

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

fn starts<'s>(out: &mut dyn Write, end: usize, count: usize, lengths: impl Iterator<Item = &'s Stream>) -> Result<()> {
    let mut w = BitWriter::new(out, width_for(end as i32), count + 1)?;
    let mut at = 0;
    w.add(at)?;
    for l in lengths {
        l.u16s(|n| {
            at += n as i32;
            Ok(w.add(at)?)
        })?;
    }
    Ok(w.finish()?)
}

#[cfg(test)]
mod tests;
