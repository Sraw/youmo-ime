// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a text file to import is, told from all of it before a word is imported (`DictionaryFormat`): charset,
//! column order, pinyin spelling, number kind. Anything unsure is refused with a [Reason], never imported half right.
//! [analyse] writes lines as `text pin'yin weight`.

use super::Entry;
use super::dictionary_compiler::MAX_WORDS;
use super::imports::word_text;
use super::source_text::{escape_value, java_double, java_double_string, split_values, trim};
use super::word_list_files::Open;
use super::word_lists::{self, bom_charset, is_number, is_percent, is_pinyin_token, split_spaces};
use crate::text::charset::{Charset, StrictLines, StrictReader};
use crate::text::{code_points, is_ideographic, java_encoded, u16s};
use crate::util::{JavaRandom, LinkedMap};
use std::collections::HashMap;
use std::fmt;
use std::io;

pub const SAMPLE: usize = 2000;

/// `GUESS_BATCH`: words alone per guess: a list of a million read without holding it.
pub const GUESS_BATCH: usize = 4096;

const AGREE: f64 = 0.9;
const PROGRESS_BYTES: u64 = 1 << 20;
const SEED: i64 = 20261022;
/// `MAX_LINE`: UTF-16 units of a line.
pub const MAX_LINE: usize = 4096;
/// UTF-8 of a kept dictionary's line at most, whichever platform reads it: a longer one no import wrote is skipped.
pub const MAX_KEPT_LINE: usize = 3 * MAX_LINE;
/// A kept dictionary's text at most, inflated: no file an import takes makes this much, a restored gzip bomb does.
pub const MAX_KEPT_TEXT: usize = 1 << 30;
const INITIALS: &str = "bpmfdtnlgkhjqxzcsryw";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    Rime,
    Plain,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Order {
    TextFirst,
    PinyinFirst,
}

/// `Reading`: how the pinyin is written: `ni'hao`, `ni hao`, `nihao` (split one way only), or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reading {
    Apostrophes,
    Spaces,
    RunTogether,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Probability,
    Count,
    Log,
    None,
}

/// `Reason`: why a file is refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    /// neither UTF-8 (or UTF-16 by BOM) nor GBK/GB18030 through the whole file
    Encoding,
    /// a NUL in it: a binary file, whatever it decodes as
    Binary,
    NoWords,
    /// more than 2% of the sample in a second layout
    Mixed,
    /// the pinyin is initials only (`nh 你好`)
    Initials,
    Unreadable,
    MixedWeights,
    TooMany,
    /// no pinyin on most lines: only the user dictionary takes words without it
    NoPinyin,
    /// the characters lack the readings given: another encoding read as GBK, or another romanisation
    Mismatch,
    /// too large for its import type or the memory converting it needs (the app's check)
    TooLarge,
}

impl Reason {
    /// Its Kotlin name.
    pub fn name(self) -> &'static str {
        match self {
            Reason::Encoding => "ENCODING",
            Reason::Binary => "BINARY",
            Reason::NoWords => "NO_WORDS",
            Reason::Mixed => "MIXED",
            Reason::Initials => "INITIALS",
            Reason::Unreadable => "UNREADABLE",
            Reason::MixedWeights => "MIXED_WEIGHTS",
            Reason::TooMany => "TOO_MANY",
            Reason::NoPinyin => "NO_PINYIN",
            Reason::Mismatch => "MISMATCH",
            Reason::TooLarge => "TOO_LARGE",
        }
    }
}

/// `Analysis`.
#[derive(Clone, Debug, PartialEq)]
pub enum Analysis {
    Refused(Reason),
    Detected(Detected),
}

/// `Detected`: a file read as [charset]: [words] with pinyin, [text_only] words alone or blocked (`!`), [unread]
/// neither; [guessed]/[unguessed] of the words alone given or denied a guessed reading.
#[derive(Clone, Debug, PartialEq)]
pub struct Detected {
    pub charset: Charset,
    pub source: Source,
    pub order: Option<Order>,
    pub reading: Reading,
    pub weight: Weight,
    pub words: i32,
    pub text_only: i32,
    pub unread: i32,
    pub guessed: i32,
    pub unguessed: i32,
}

impl Detected {
    /// `refusedForBase`: why the base dictionary refuses it (it has no reading to guess from); None if it takes it.
    pub fn refused_for_base(&self) -> Option<Reason> {
        let alone = self.text_only.wrapping_sub(self.unguessed);
        if self.words == 0 {
            Some(if self.text_only > 0 { Reason::NoPinyin } else { Reason::NoWords })
        } else if too_many(alone.wrapping_add(self.unread), self.words.wrapping_add(alone).wrapping_add(self.unread)) {
            Some(if alone > self.unread { Reason::NoPinyin } else { Reason::Unreadable })
        } else {
            None
        }
    }
}

/// A throw from the progress or the guess: the user cancelled (`CancellationException`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cancelled;

impl fmt::Display for Cancelled {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("cancelled")
    }
}

impl std::error::Error for Cancelled {}

/// What stops an analysis: the file did not read, or a cancel.
#[derive(Debug)]
pub enum AnalyseError {
    Io(io::Error),
    Cancelled,
}

impl From<io::Error> for AnalyseError {
    fn from(e: io::Error) -> Self {
        if e.get_ref().is_some_and(|r| r.is::<Cancelled>()) { AnalyseError::Cancelled } else { AnalyseError::Io(e) }
    }
}

impl From<Cancelled> for AnalyseError {
    fn from(_: Cancelled) -> Self {
        AnalyseError::Cancelled
    }
}

/// A guess's failure: a cancel goes on up; any other skips its batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuessFailure {
    Failed,
    Cancelled,
}

pub type Write<'a> = dyn FnMut(&str) + 'a;
pub type Knows<'a> = dyn FnMut(&str, &[i32]) -> bool + 'a;
pub type Guess<'a> = dyn FnMut(&[String]) -> Result<HashMap<String, Option<String>>, GuessFailure> + 'a;
pub type Progress<'a> = dyn FnMut(f32) -> Result<(), Cancelled> + 'a;

/// `analyse`'s arguments past the file: its [size] for [progress]; [write] takes the words in the second pass;
/// [knows] holds a GB18030 file's characters to their readings; [guess] gives a word alone its reading.
#[derive(Default)]
pub struct Options<'a> {
    pub size: u64,
    pub write: Option<&'a mut Write<'a>>,
    pub knows: Option<&'a mut Knows<'a>>,
    pub guess: Option<&'a mut Guess<'a>>,
    pub progress: Option<&'a mut Progress<'a>>,
}

fn no_progress(_: f32) -> Result<(), Cancelled> {
    Ok(())
}

/// `analyse`: what the file [open] reads is, or why refused. Up to three passes, holding no more than a line and
/// the sample; words go to the writer in the second pass, dropped by the caller if refused then. A GB18030 file whose
/// words alone the guess reads under [AGREE] is refused ([Reason::Mismatch]): Big5 decoded as GBK.
pub fn analyse(open: &mut Open, options: Options) -> Result<Analysis, AnalyseError> {
    let Options { size, mut write, knows, guess, progress } = options;
    let mut none = no_progress;
    let progress: &mut Progress = match progress {
        Some(p) => p,
        None => &mut none,
    };
    // pass 1: the charset, decoded strictly, with a spread sample; a late UTF-8 failure never moves the bar back
    let mut shown = 0f32;
    let scan = {
        let mut told = |p: f32| {
            shown = shown.max(p / 2.0);
            progress(shown)
        };
        scanned(open, size, &mut told)?
    };
    let Some(scan) = scan else { return Ok(Analysis::Refused(Reason::Encoding)) };
    if scan.binary {
        return Ok(Analysis::Refused(Reason::Binary));
    }
    // linked: a tie between layouts goes to the one met first
    let mut sample: LinkedMap<Layout, i32> = LinkedMap::new();
    for line in &scan.sample {
        if let Some(read) = classify(line) {
            *sample.entry_or(read.layout(), || 0) += 1;
        }
    }
    let sampled = sample.values().fold(0i32, |a, &b| a.wrapping_add(b));
    if sampled == 0 {
        return Ok(Analysis::Refused(Reason::NoWords));
    }
    let layout = match decide(&sample, sampled, guess.is_some()) {
        Err(reason) => return Ok(Analysis::Refused(reason)),
        Ok(layout) => layout,
    };
    let gbk = scan.charset == Charset::Gb18030;
    // only a GB18030 read can be another encoding (Big5); a UTF-8 file's characters are what they are
    if let Some(knows) = knows
        && gbk
        && !readings_hold(&scan.sample, &layout, knows)
    {
        return Ok(Analysis::Refused(Reason::Mismatch));
    }
    let mut lines = 0i32;
    let mut words = 0i32;
    let mut text_only = 0i32;
    let mut alone = Alone { guess, gbk, guessed: 0, unguessed: 0, failed: 0, waiting: Vec::new() };
    {
        let mut told = |p: f32| progress(0.5 + p / 2.0);
        let done = counted(open, size, &mut told, scan.charset, &mut |line_of| {
            let mut headers = Headers::default();
            while let Some(raw) = line_of()? {
                let Some(raw) = headers.next(&raw, &mut || {}) else { continue };
                let Some(read) = classify(&raw) else { continue };
                lines = lines.wrapping_add(1);
                if !layout.takes_read(&read) {
                    continue;
                }
                match &read.entry {
                    None => {
                        text_only = text_only.wrapping_add(1);
                        alone.add(read.alone.as_deref(), layout.weigh(&read), &mut write)?;
                    }
                    Some(entry) => {
                        words = words.wrapping_add(1);
                        if let Some(w) = write.as_mut() {
                            w(&written(entry, layout.weigh(&read)));
                        }
                    }
                }
            }
            alone.flush(&mut write)?;
            Ok(Done::Read)
        })?;
        // the first pass read it whole: only a file changed since fails here
        if done == Done::Malformed {
            return Err(AnalyseError::Io(io::Error::new(io::ErrorKind::InvalidData, "malformed input")));
        }
    }
    if !alone.agrees(words) {
        return Ok(Analysis::Refused(Reason::Mismatch));
    }
    words = words.wrapping_add(alone.guessed);
    text_only = text_only.wrapping_sub(alone.guessed);
    let unread = lines.wrapping_sub(words).wrapping_sub(text_only);
    if too_many(unread, lines) {
        return Ok(Analysis::Refused(Reason::Unreadable));
    }
    if words as i64 > MAX_WORDS as i64 {
        return Ok(Analysis::Refused(Reason::TooMany));
    }
    Ok(Analysis::Detected(Detected {
        charset: scan.charset,
        source: scan.source,
        order: layout.order,
        reading: layout.reading.unwrap_or(Reading::None),
        weight: layout.weight,
        words,
        text_only,
        unread,
        guessed: alone.guessed,
        unguessed: alone.unguessed,
    }))
}

fn written(entry: &Entry, weight: f64) -> String {
    format!(
        "{} {} {}",
        escape_value(&java_encoded(&entry.text)),
        String::from_utf16_lossy(&entry.apostrophed()),
        java_double_string(weight)
    )
}

// words alone and weights waiting for the guess, written a batch at a time; [gbk]: held to [AGREE]
struct Alone<'g, 'a> {
    guess: Option<&'g mut Guess<'a>>,
    gbk: bool,
    guessed: i32,
    unguessed: i32,
    failed: i32,
    waiting: Vec<(String, f64)>,
}

impl Alone<'_, '_> {
    // whether the guesses bear the encoding out, judged only where words alone are most of the file
    fn agrees(&self, read: i32) -> bool {
        let asked = self.guessed.wrapping_add(self.unguessed).wrapping_sub(self.failed);
        !self.gbk || asked == 0 || asked <= read || self.guessed as f64 >= asked as f64 * AGREE
    }

    fn add(&mut self, text: Option<&str>, weight: f64, write: &mut Option<&mut Write>) -> Result<(), AnalyseError> {
        let Some(text) = text.filter(|_| self.guess.is_some()) else { return Ok(()) };
        self.waiting.push((text.to_string(), weight));
        if self.waiting.len() >= GUESS_BATCH {
            self.flush(write)?;
        }
        Ok(())
    }

    fn flush(&mut self, write: &mut Option<&mut Write>) -> Result<(), AnalyseError> {
        let Some(guess) = self.guess.as_mut() else { return Ok(()) };
        if self.waiting.is_empty() {
            return Ok(());
        }
        let mut texts: LinkedMap<String, ()> = LinkedMap::new();
        for (t, _) in &self.waiting {
            texts.insert(t.clone(), ());
        }
        let texts: Vec<String> = texts.keys().cloned().collect();
        // a failed guess (engine gone, a bug) skips the batch, not the whole file; a cancel goes on up
        let readings = match guess(&texts) {
            Ok(r) => r,
            Err(GuessFailure::Cancelled) => return Err(AnalyseError::Cancelled),
            Err(GuessFailure::Failed) => {
                self.failed = self.failed.wrapping_add(self.waiting.len() as i32);
                HashMap::new()
            }
        };
        for (text, weight) in self.waiting.drain(..) {
            let entry = readings.get(&text).cloned().flatten().and_then(|p| word_lists::entry(&text, &p));
            match entry {
                None => self.unguessed = self.unguessed.wrapping_add(1),
                Some(e) => {
                    self.guessed = self.guessed.wrapping_add(1);
                    if let Some(w) = write.as_mut() {
                        w(&written(&e, weight));
                    }
                }
            }
        }
        Ok(())
    }
}

// Big5 read as GBK decodes without error and the pinyin beside it is right; only the characters' readings tell
fn readings_hold(sample: &[String], layout: &Layout, knows: &mut Knows) -> bool {
    let mut chars = 0i32;
    let mut hold = 0i32;
    for read in sample.iter().filter_map(|l| classify(l)) {
        let Some(entry) = read.entry.as_ref().filter(|_| layout.takes_read(&read)) else { continue };
        let points: Vec<u32> = code_points(&entry.text).collect();
        if points.len() != entry.syllables.len() {
            continue;
        }
        for (i, &syllable) in entry.syllables.iter().enumerate() {
            chars += 1;
            let c = char::from_u32(points[i]).map_or_else(|| "\u{FFFD}".to_string(), String::from);
            if knows(&c, &[syllable]) {
                hold += 1;
            }
        }
    }
    chars == 0 || hold as f64 >= chars as f64 * AGREE
}

struct Scan {
    charset: Charset,
    source: Source,
    binary: bool,
    sample: Vec<String>,
}

// BOM first, else UTF-8 if all decodes, else GB18030; None for none
fn scanned(open: &mut Open, size: u64, progress: &mut Progress) -> Result<Option<Scan>, AnalyseError> {
    let mut head = [0u8; 3];
    let n = {
        let mut input = open()?;
        let mut n = 0;
        while n < head.len() {
            match input.read(&mut head[n..]) {
                Ok(0) => break,
                Ok(k) => n += k,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e.into()),
            }
        }
        n
    };
    if let Some(c) = bom_charset(&head, n) {
        return scan(open, c, size, progress);
    }
    let utf8_bom = n == 3 && head == [0xEF, 0xBB, 0xBF];
    if let Some(s) = scan(open, Charset::Utf8, size, progress)? {
        return Ok(Some(s));
    }
    if utf8_bom {
        return Ok(None);
    }
    scan(open, Charset::Gb18030, size, progress)
}

// one strict pass: Rime's header, a NUL, and [SAMPLE] lines by reservoir (deterministic)
fn scan(open: &mut Open, charset: Charset, size: u64, progress: &mut Progress) -> Result<Option<Scan>, AnalyseError> {
    let mut source = Source::Plain;
    let mut binary = false;
    let mut sample: Vec<String> = Vec::with_capacity(SAMPLE);
    let mut random = JavaRandom::new(SEED);
    let done = counted(open, size, progress, charset, &mut |line_of| {
        let mut headers = Headers::default();
        let mut seen = 0i64;
        while let Some(raw) = line_of()? {
            let Some(line) = headers.next(&raw, &mut || source = Source::Rime) else { continue };
            if line.contains('\0') {
                binary = true;
                break;
            }
            let bare = trim(&line);
            if !bare.is_empty() && !bare.starts_with('#') {
                seen += 1;
                if sample.len() < SAMPLE {
                    sample.push(line);
                } else {
                    let at = (random.next_double() * seen as f64) as i64;
                    if at < SAMPLE as i64 {
                        sample[at as usize] = line;
                    }
                }
            }
        }
        Ok(Done::Read)
    })?;
    Ok((done == Done::Read).then_some(Scan { charset, source, binary, sample }))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Done {
    Read,
    Malformed,
}

type LineOf<'l> = dyn FnMut() -> Result<Option<String>, AnalyseError> + 'l;

// the lines of [open] read strictly as [charset] through a counting stream telling [progress] each MiB and at the end;
// Done::Malformed for a malformed sequence met (CharacterCodingException), which tells nothing more
fn counted(
    open: &mut Open,
    size: u64,
    progress: &mut Progress,
    charset: Charset,
    block: &mut dyn FnMut(&mut LineOf) -> Result<Done, AnalyseError>,
) -> Result<Done, AnalyseError> {
    let mut input = open()?;
    let (mut read, mut told) = (0u64, 0u64);
    let done = {
        let mut on_read = |n: usize| -> io::Result<()> {
            read += n as u64;
            if size > 0 && read - told >= PROGRESS_BYTES {
                told = read;
                progress((read as f32 / size as f32).min(1.0)).map_err(io::Error::other)?;
            }
            Ok(())
        };
        let mut reader = StrictReader::new(&mut *input, charset);
        reader.on_read = Some(&mut on_read);
        let mut lines = StrictLines::new(reader, MAX_LINE);
        let mut malformed = false;
        let mut line_of = || match lines.next_line() {
            Ok(l) => Ok(l.map(|l| String::from_utf16_lossy(&l))),
            Err(Ok(_)) => {
                malformed = true;
                Err(AnalyseError::Io(io::Error::new(io::ErrorKind::InvalidData, "malformed input")))
            }
            Err(Err(e)) => Err(e.into()),
        };
        let r = block(&mut line_of);
        if malformed { Done::Malformed } else { r? }
    };
    if done == Done::Malformed {
        return Ok(done);
    }
    if size > 0 {
        progress(1.0)?;
    }
    Ok(done)
}

// Rime's header (`---` to `...`) skipped, told to [rime]
#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Headers {
    #[default]
    Before,
    Header,
    Body,
}

impl Headers {
    fn next(&mut self, raw: &str, rime: &mut dyn FnMut()) -> Option<String> {
        let line = trim(raw.strip_prefix('\u{FEFF}').unwrap_or(raw));
        if *self == Headers::Before && !line.is_empty() && !line.starts_with('#') {
            *self = if line == "---" {
                rime();
                Headers::Header
            } else {
                Headers::Body
            };
        } else if *self == Headers::Header && line == "..." {
            *self = Headers::Body;
            return None;
        }
        (*self != Headers::Header).then(|| raw.to_string())
    }
}

// [guessing]: words alone get a reading, so lines of no word are what is wrong, not missing pinyin
fn decide(sample: &LinkedMap<Layout, i32>, sampled: i32, guessing: bool) -> Result<Layout, Reason> {
    let read: Vec<(Layout, i32)> = sample.iter().filter(|(k, _)| k.reads()).map(|(k, v)| (*k, *v)).collect();
    let order = most(read.iter().filter(|(k, _)| k.order.is_some()).map(|(k, v)| (k.order, *v)));
    let spelt = |r: Option<Reading>| matches!(r, Some(Reading::Apostrophes | Reading::Spaces | Reading::RunTogether));
    let reading = most(read.iter().filter(|(k, _)| spelt(k.reading)).map(|(k, v)| (k.reading, *v))).flatten().or(Some(
        // one syllable a word all through, or no pinyin at all
        if read.iter().any(|(k, _)| k.line == Some(LineReading::Any)) { Reading::Apostrophes } else { Reading::None },
    ));
    let order = order.flatten();
    let shape = Layout { order, reading, weight: Weight::None, line: None };
    let fits: Vec<(Layout, i32)> = sample.iter().filter(|(k, _)| shape.takes(k)).map(|(k, v)| (*k, *v)).collect();
    let fitting = sum(fits.iter().map(|(_, v)| *v));
    if too_many(sampled.wrapping_sub(fitting), sampled) {
        let initials = sum(sample.iter().filter(|(k, _)| k.line == Some(LineReading::Initials)).map(|(_, v)| *v));
        let other_layout = sum(read.iter().filter(|(k, _)| !shape.takes(k)).map(|(_, v)| *v));
        return Err(if initials >= other_layout && too_many(initials, sampled) {
            Reason::Initials
        } else if too_many(other_layout, sampled) {
            Reason::Mixed
        } else if !guessing && fitting > 0 && fits.iter().all(|(k, _)| k.reading == Some(Reading::None)) {
            Reason::NoPinyin
        } else {
            Reason::Unreadable
        });
    }
    let by_weight = grouped(fits.iter().filter(|(k, _)| k.weight != Weight::None).map(|(k, v)| (k.weight, *v)));
    let weight = by_weight.iter().fold(None, |best: Option<(Weight, i32)>, &(w, n)| match best {
        Some((_, m)) if m >= n => best,
        _ => Some((w, n)),
    });
    let weight = weight.map_or(Weight::None, |(w, _)| w);
    let some = sum(by_weight.iter().map(|(_, n)| *n));
    // the numbers one kind on 99% of the lines that have one
    let of_weight = by_weight.iter().find(|(w, _)| *w == weight).map_or(0, |(_, n)| *n);
    if some > 0 && some.wrapping_sub(of_weight).wrapping_mul(100) > some {
        return Err(Reason::MixedWeights);
    }
    Ok(Layout { order, reading, weight, line: None })
}

fn sum(values: impl Iterator<Item = i32>) -> i32 {
    values.fold(0, i32::wrapping_add)
}

// groupBy then sum: keys in the order first met
fn grouped<K: PartialEq + Copy>(pairs: impl Iterator<Item = (K, i32)>) -> Vec<(K, i32)> {
    let mut out: Vec<(K, i32)> = Vec::new();
    for (k, v) in pairs {
        match out.iter_mut().find(|(g, _)| *g == k) {
            Some((_, n)) => *n = n.wrapping_add(v),
            None => out.push((k, v)),
        }
    }
    out
}

// groupBy then maxByOrNull of the sums: the first of the greatest; None for no pairs
fn most<K: PartialEq + Copy>(pairs: impl Iterator<Item = (K, i32)>) -> Option<K> {
    let mut best: Option<(K, i32)> = None;
    for (k, n) in grouped(pairs) {
        if best.is_none_or(|(_, m)| m < n) {
            best = Some((k, n));
        }
    }
    best.map(|(k, _)| k)
}

fn too_many(n: i32, of: i32) -> bool {
    n.wrapping_mul(50) > of
}

// Any for one syllable (any spelling reads so); Initials and Bad for none
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum LineReading {
    Apostrophes,
    Spaces,
    RunTogether,
    None,
    Any,
    Initials,
    Bad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Layout {
    order: Option<Order>,
    reading: Option<Reading>,
    weight: Weight,
    line: Option<LineReading>,
}

impl Layout {
    fn reads(&self) -> bool {
        self.line != Some(LineReading::Initials) && self.line != Some(LineReading::Bad)
    }

    fn takes(&self, other: &Layout) -> bool {
        if !other.reads() {
            return false;
        }
        if other.order.is_some() && self.order.is_some() && other.order != self.order {
            return false;
        }
        match other.line {
            Some(LineReading::Any | LineReading::None) => true,
            _ => other.reading == self.reading,
        }
    }

    fn takes_read(&self, read: &Read) -> bool {
        self.takes(&read.layout())
    }

    // a 1 (or 0) is of any kind but log10's, where 1 is none; a 0 in a log file goes as none
    fn weigh(&self, read: &Read) -> f64 {
        if self.weight == Weight::None {
            0.0
        } else if read.weight == self.weight
            || read.weight == Weight::None && !(self.weight == Weight::Log && read.value > 0.0)
        {
            read.value
        } else {
            0.0
        }
    }
}

struct Read {
    order: Option<Order>,
    line: LineReading,
    weight: Weight,
    value: f64,
    entry: Option<Entry>,
    alone: Option<String>,
}

impl Read {
    fn of(order: Option<Order>, line: LineReading, weight: Weight, value: f64, entry: Option<Entry>) -> Read {
        Read { order, line, weight, value, entry, alone: None }
    }

    fn bad() -> Read {
        Read::of(None, LineReading::Bad, Weight::None, 0.0, None)
    }

    fn blocked() -> Read {
        Read::of(None, LineReading::None, Weight::None, 0.0, None)
    }

    fn layout(&self) -> Layout {
        let reading = match self.line {
            LineReading::Apostrophes => Some(Reading::Apostrophes),
            LineReading::Spaces => Some(Reading::Spaces),
            LineReading::RunTogether => Some(Reading::RunTogether),
            LineReading::None => Some(Reading::None),
            _ => None,
        };
        Layout { order: self.order, reading, weight: self.weight, line: Some(self.line) }
    }
}

fn bare(raw: &str) -> &str {
    trim(raw.strip_prefix('\u{FEFF}').unwrap_or(raw))
}

fn classify(raw: &str) -> Option<Read> {
    let line = bare(raw);
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    if !line.starts_with('!') {
        return Some(word(line));
    }
    // a blocked word: the user dictionary's alone; the marks stripped in a loop, thousands of them one call each
    let mut line = line;
    loop {
        let inner = bare(line.trim_start_matches('!'));
        if inner.is_empty() || inner.starts_with('#') {
            return Some(Read::bad());
        }
        if !inner.starts_with('!') {
            return Some(if word(inner).layout().reads() { Read::blocked() } else { Read::bad() });
        }
        line = inner;
    }
}

fn word(line: &str) -> Read {
    libime_line(line).unwrap_or_else(|| word_list_line(line))
}

// libime's text, as the engine wrote it (a value in quotes if escaped)
fn libime_line(line: &str) -> Option<Read> {
    let fields = split_values(line);
    if !(2..=3).contains(&fields.len()) {
        return None;
    }
    let value = if fields.len() == 3 { java_double(&fields[2])? } else { 0.0 };
    let entry = word_text::entry(&fields[0], &fields[1])?;
    let reading = if entry.syllables.len() <= 1 { LineReading::Any } else { LineReading::Apostrophes };
    Some(Read::of(Some(Order::TextFirst), reading, weight_of(value), value, Some(entry)))
}

struct Tokens<'l> {
    text: &'l str,
    pinyin: Vec<&'l str>,
    pinyin_first: bool,
    value: Option<f64>,
}

fn tokens(line: &str) -> Option<Tokens<'_>> {
    let mut text: Option<&str> = None;
    let mut text_at: i64 = -1;
    let mut pinyin_at: i64 = -1;
    let mut pinyin = Vec::new();
    let mut value = None;
    for (i, token) in split_spaces(line).into_iter().enumerate() {
        let after = text.is_some() || !pinyin.is_empty();
        // never the first: a word of digits is no number of itself
        if is_number(token, true) && after {
            value = token.parse::<f64>().ok();
        } else if is_percent(token) && after {
        } else if is_pinyin_token(token) {
            if pinyin_at < 0 {
                pinyin_at = i as i64;
            }
            pinyin.push(token);
        } else if text.is_none() {
            text = Some(token);
            text_at = i as i64;
        } else {
            return None;
        }
    }
    text.map(|text| Tokens { text, pinyin, pinyin_first: 0 <= pinyin_at && pinyin_at < text_at, value })
}

fn word_list_line(line: &str) -> Read {
    let Some(t) = tokens(line) else { return Read::bad() };
    let weight = t.value.map_or(Weight::None, weight_of);
    let w = t.value.unwrap_or(0.0);
    if t.pinyin.is_empty() {
        // Han only, or it is no word (Baidu's `词(ci)`)
        let han = code_points(&u16s(t.text)).all(is_ideographic);
        let mut read = Read::of(None, if han { LineReading::None } else { LineReading::Bad }, weight, w, None);
        read.alone = han.then(|| t.text.to_string());
        return read;
    }
    let order = Some(if t.pinyin_first { Order::PinyinFirst } else { Order::TextFirst });
    let spelt = t.pinyin.join(" ");
    let Some(entry) = word_lists::entry(t.text, &spelt) else {
        return Read::of(order, unread_reading(t.text, &spelt), weight, w, None);
    };
    let reading = if entry.syllables.len() <= 1 {
        LineReading::Any
    } else if spelt.contains('\'') {
        LineReading::Apostrophes
    } else if t.pinyin.len() > 1 {
        LineReading::Spaces
    } else {
        LineReading::RunTogether
    };
    Read::of(order, reading, weight, w, Some(entry))
}

fn unread_reading(text: &str, spelt: &str) -> LineReading {
    let letters: String =
        spelt.chars().filter(|c| crate::text::is_letter(*c as u32)).collect::<String>().to_lowercase();
    let initials = !letters.is_empty()
        && letters.chars().all(|c| INITIALS.contains(c))
        && letters.encode_utf16().count() == code_points(&u16s(text)).count();
    if initials { LineReading::Initials } else { LineReading::Bad }
}

// 1 is a probability and a count alike, 0 none: neither tells the kind
fn weight_of(v: f64) -> Weight {
    if v == 0.0 || v == 1.0 {
        Weight::None
    } else if v < 0.0 {
        Weight::Log
    } else if v < 1.0 {
        Weight::Probability
    } else {
        Weight::Count
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    fn analysed(bytes: &[u8], out: &mut Vec<String>, knows: &[(&str, &str)]) -> Analysis {
        let mut guess = |texts: &[String]| -> Result<HashMap<String, Option<String>>, GuessFailure> {
            let read = |t: &String| knows.iter().find(|(w, _)| w == t).map(|(_, p)| p.to_string());
            Ok(texts.iter().map(|t| (t.clone(), read(t))).collect())
        };
        let mut write = |line: &str| out.push(line.into());
        let options = Options { write: Some(&mut write), guess: Some(&mut guess), ..Default::default() };
        analyse(&mut || Ok(Box::new(bytes) as Box<dyn std::io::Read>), options).expect("read")
    }

    const KNOWN: [(&str, &str); 2] = [("你好", "ni'hao"), ("幽默", "you'mo")];

    // @Uat("WD-14q")
    #[test]
    fn a_guess_fills_in_among_words_with_pinyin_and_leaves_the_blocked_alone() {
        let mut out = Vec::new();
        let text = "测试 ce'shi\n".repeat(100) + "你好\n你好\n!幽默\n";
        let Analysis::Detected(d) = analysed(text.as_bytes(), &mut out, &KNOWN) else { panic!("refused") };
        assert_eq!((d.words, d.guessed, d.text_only, d.unguessed), (102, 2, 1, 0));
        assert_eq!(out.iter().filter(|l| *l == "你好 ni'hao 0.0").count(), 2);
        assert!(!out.iter().any(|l| l.starts_with("幽默")));
        out.clear();
        analysed("你好 12\n幽默 3\n".as_bytes(), &mut out, &KNOWN);
        assert_eq!(out, ["你好 ni'hao 12.0", "幽默 you'mo 3.0"]);
    }

    // a line the dictionary cannot read refuses nothing; words without pinyin are held to the guess
    // @Uat("WD-38")
    #[test]
    fn a_few_words_alone_in_a_gbk_file_with_pinyin_refuse_nothing() {
        // 幽默输入 in GBK
        const ALONE: &[u8] = b"\xd3\xc4\xc4\xac\xca\xe4\xc8\xeb\n";
        let words: [(&[u8], &str); 5] = [
            (b"\xc4\xe3\xba\xc3", "ni'hao"),
            (b"\xd3\xc4\xc4\xac", "you'mo"),
            (b"\xca\xe4\xc8\xeb\xb7\xa8", "shu'ru'fa"),
            (b"\xb4\xca\xbf\xe2", "ci'ku"),
            (b"\xc6\xb4\xd2\xf4", "pin'yin"),
        ];
        let line = |(text, pinyin): &(&[u8], &str)| [text, b" ".as_slice(), pinyin.as_bytes(), b"\n"].concat();
        let few = [words.iter().map(line).collect::<Vec<_>>().concat().repeat(20), ALONE.to_vec()].concat();
        match analysed(&few, &mut Vec::new(), &[]) {
            Analysis::Detected(d) => assert_eq!((d.words, d.unguessed), (100, 1)),
            Analysis::Refused(r) => panic!("{r:?}"),
        }
        // the words alone the file's most, though a line has pinyin: held to the guess as before
        let most = [ALONE.repeat(30), line(&words[0])].concat();
        assert_eq!(analysed(&most, &mut Vec::new(), &[]), Analysis::Refused(Reason::Mismatch));
    }

    // a guess that fails says nothing of a GBK file's encoding
    #[test]
    fn a_guess_that_fails_skips_its_words_and_is_no_mismatch() {
        let mut guess = |_: &[String]| Err(GuessFailure::Failed);
        // 你好 and 幽默 in GBK
        let mut open = || Ok(Box::new(&b"\xc4\xe3\xba\xc3\n\xd3\xc4\xc4\xac\n"[..]) as Box<dyn io::Read>);
        let options = Options { guess: Some(&mut guess), ..Default::default() };
        let Analysis::Detected(d) = analyse(&mut open, options).expect("read") else { panic!("refused") };
        assert_eq!((d.charset, d.words, d.unguessed), (Charset::Gb18030, 0, 2));
    }

    #[test]
    fn a_cancel_stops_a_file_read_again_as_gbk_while_the_bar_stands_still() {
        let mut bytes = ("# ".to_string() + &"-".repeat(1000) + "\n").repeat(3 << 10).into_bytes();
        bytes.extend([0xC4, 0xE3, b' ', b'n', b'i', b'\n']); // 你, no UTF-8
        let (opens, left) = (Cell::new(0), Cell::new(0));
        struct Counted<'a>(&'a [u8], &'a Cell<usize>);
        impl io::Read for Counted<'_> {
            fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
                let n = io::Read::read(&mut self.0, to)?;
                self.1.set(self.0.len());
                Ok(n)
            }
        }
        let mut told = Vec::new();
        let mut open = || -> io::Result<Box<dyn io::Read + '_>> {
            opens.set(opens.get() + 1);
            Ok(Box::new(Counted(&bytes, &left)))
        };
        // cancelled once the second reading is heard of, where the first left the bar
        let mut first = None;
        let mut progress = |p: f32| {
            let reading = *first.get_or_insert(opens.get());
            told.push(p);
            if opens.get() == reading { Ok(()) } else { Err(Cancelled) }
        };
        let options = Options { size: bytes.len() as u64, progress: Some(&mut progress), ..Options::default() };
        assert!(matches!(analyse(&mut open, options), Err(AnalyseError::Cancelled)));
        assert!(left.get() > bytes.len() / 2, "{} left", left.get());
        assert!(told.len() > 2 && told.is_sorted(), "{told:?}");
    }

    // in a small stack, where a call per mark would overflow
    #[test]
    fn many_block_marks_are_read_in_a_small_stack() {
        let text = "你好 ni'hao\n".repeat(5) + &"! ".repeat(2000) + "你好 ni'hao\n";
        let read = std::thread::Builder::new().stack_size(64 << 10).spawn(move || {
            let mut open = || Ok(Box::new(text.as_bytes()) as Box<dyn io::Read>);
            analyse(&mut open, Options::default()).expect("read")
        });
        let d = match read.unwrap().join().unwrap() {
            Analysis::Detected(d) => d,
            Analysis::Refused(r) => panic!("{r:?}"),
        };
        assert_eq!((d.words, d.text_only), (5, 1));
    }
}
