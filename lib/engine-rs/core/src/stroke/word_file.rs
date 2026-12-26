// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! [`StrokeWords`](super::StrokeWords)' buckets as a file: in the text pack, or a cache beside the user's where the
//! pack has none. Scoring every word takes seconds on a phone, which no key may wait for.

use super::Strokes;
use super::words::{BUCKETED, MAX_LENGTH, MIN_LENGTH};
use crate::data::write::{BitWriter, Container, Sink, meta_bytes, packed, width_for};
use crate::data::{BitPacked, Bytes, DataError, DataFile, Result, Vocabulary};
use crate::platform::LogFile;
use crate::user::dictionary_file::DictionaryFile;
use crate::util::{float_to_int_bits, java_max};
use std::io::{self, Write};
use std::ops::Range;
use std::sync::atomic::{AtomicU32, Ordering};

// where each length's buckets start: 25 of two characters, 125 of three, 625 of four
pub(super) const BASE: [usize; 5] = [0, 0, 0, 25, 150];
const BUCKETS: usize = 775;
const CHARS: usize = 0x10000;
// a word's buckets at most: each of four characters starting all five ways
const MOST_BUCKETS: usize = 625;

const META: i32 = 1;
const START: i32 = 2;
const IDS: i32 = 3;
const BY_FIRST: i32 = 4;
const LONG: i32 = 5;
const SCORES: i32 = 6;
const SECTIONS: usize = 6;

/// The words a file is of: their texts by id.
pub trait Texts {
    fn size(&self) -> usize;
    fn length(&self, id: usize) -> usize;
    fn char_at(&self, id: usize, at: usize) -> u16;
}

impl Texts for Vocabulary<'_> {
    fn size(&self) -> usize {
        Vocabulary::size(self)
    }

    fn length(&self, id: usize) -> usize {
        Vocabulary::length(self, id)
    }

    fn char_at(&self, id: usize, at: usize) -> u16 {
        Vocabulary::char_at(self, id, at)
    }
}

/// A merged dictionary's, by place.
impl Texts for DictionaryFile<'_> {
    fn size(&self) -> usize {
        self.size as usize
    }

    fn length(&self, place: usize) -> usize {
        self.units(place as i32)
    }

    fn char_at(&self, place: usize, at: usize) -> u16 {
        self.unit(place as i32, at)
    }
}

/// A [DataFile]: `meta` (its key), where each bucket starts, the buckets' ids likeliest first, the same words by
/// length, first character and likelihood, the longer ones likeliest first, then every word's score (f32).
pub struct WordFile {
    bytes: Bytes,
    start: Vec<usize>,
    ids: Ids,
    by_first: Ids,
    long: Ids,
    scores: Range<usize>,
    words: usize,
}

// a packed list's place in the file, read over its bytes at each use
struct Ids {
    span: Range<usize>,
    form: BitPacked<'static>,
}

impl Ids {
    fn of(file: &DataFile, section: i32) -> Result<Self> {
        Ok(Ids { span: file.span(section)?, form: file.bit_packed(section)?.over(&[]) })
    }
}

/// One of a [WordFile]'s lists of ids.
#[derive(Clone, Copy)]
pub struct Listed<'f> {
    ids: BitPacked<'f>,
    words: usize,
}

impl Listed<'_> {
    pub fn len(&self) -> usize {
        self.ids.size
    }

    pub fn is_empty(&self) -> bool {
        self.ids.size == 0
    }

    // held to the words there are, not every id checked as the file opens
    #[inline]
    pub fn get(&self, at: usize) -> usize {
        (self.ids.get(at) as usize).min(self.words - 1)
    }
}

impl WordFile {
    pub const KIND: u32 = 5;
    /// Raised with the format, and with how a word is scored or ordered: a file of another is not read.
    pub const VERSION: u32 = 1;

    /// The file in [bytes] made for [key] and [words] words; [verify] also checks it is whole.
    pub fn open(bytes: Bytes, key: &str, words: usize, verify: bool) -> Result<Self> {
        let file = DataFile::open(&bytes, Self::KIND, Self::VERSION, verify)?;
        let refuse = |why: String| Err(DataError(format!("stroke words: {why}")));
        let of = file.meta(META)?.remove("key").unwrap_or_default();
        if of != key {
            return refuse(format!("made for {of}, not {key}"));
        }
        let start = file.bit_packed(START)?;
        let (ids, by_first, long) = (Ids::of(&file, IDS)?, Ids::of(&file, BY_FIRST)?, Ids::of(&file, LONG)?);
        let scores = file.span(SCORES)?;
        if start.size != BUCKETS + 1
            || scores.len() != words * 4
            || words == 0 && ids.form.size + by_first.form.size + long.form.size > 0
        {
            return refuse(format!("{} buckets and {} bytes of scores for {words} words", start.size, scores.len()));
        }
        start.check_runs("stroke buckets", 0, ids.form.size as i32)?;
        let start = (0..start.size).map(|b| start.get(b) as usize).collect();
        Ok(WordFile { start, ids, by_first, long, scores, words, bytes })
    }

    /// Where bucket [b]'s words are in [ids](Self::ids).
    pub fn bucket(&self, b: usize) -> Range<usize> {
        self.start[b]..self.start[b + 1]
    }

    pub fn ids(&self) -> Listed<'_> {
        self.listed(&self.ids)
    }

    pub fn by_first(&self) -> Listed<'_> {
        self.listed(&self.by_first)
    }

    pub fn long(&self) -> Listed<'_> {
        self.listed(&self.long)
    }

    fn listed(&self, ids: &Ids) -> Listed<'_> {
        Listed { ids: ids.form.over(&self.bytes[ids.span.clone()]), words: self.words }
    }

    #[inline]
    pub fn score(&self, id: usize) -> f32 {
        let at = self.scores.start + id * 4;
        f32::from_le_bytes(self.bytes[at..at + 4].try_into().expect("four bytes"))
    }

    /// Whether the system pages it in and out: kept between uses at no cost of memory.
    pub fn is_mapped(&self) -> bool {
        matches!(self.bytes, Bytes::Shared(_))
    }

    /// The cache at [file], if whole and made for [key]; else None, to be made again.
    pub fn cached(file: &dyn LogFile, key: &str, words: usize) -> Option<Self> {
        if !file.exists() {
            return None;
        }
        Self::open(file.map().ok()?, key, words, true).ok()
    }

    /// [made] kept at [dest] and opened: written beside it and renamed, under a name no other build has, so one read
    /// meanwhile is always whole, the old one or the new.
    pub fn keep(dest: &dyn LogFile, key: &str, words: usize, made: &[u8]) -> io::Result<Self> {
        static BUILDS: AtomicU32 = AtomicU32::new(0);
        let build = BUILDS.fetch_add(1, Ordering::Relaxed);
        // ends as the merged dictionary's work files do, which backups leave out
        let temp = dest.beside(&format!(".{}-{build}{UNFINISHED}", std::process::id()));
        dest.mkdirs();
        let written = temp.create().and_then(|mut out| {
            out.write_all(made)?;
            out.flush()?;
            out.sync()
        });
        // not renamed: another build of the same may have been first, and swept this one's file as left behind
        let kept = written.and_then(|()| {
            temp.rename_to(dest);
            Self::cached(dest, key, words).ok_or_else(|| io::Error::other(format!("{} did not read back", dest.path())))
        });
        temp.delete();
        if kept.is_ok() {
            // those of builds killed on the way
            dest.delete_beside(UNFINISHED);
        }
        kept
    }
}

const UNFINISHED: &str = ".ymc.tmp";

fn run_of(texts: &impl Texts, id: usize) -> usize {
    (texts.length(id) - MIN_LENGTH) * CHARS + usize::from(texts.char_at(id, 0))
}

// runs of one length and first character among the words in buckets
const RUNS: usize = (BUCKETED - MIN_LENGTH + 1) * CHARS;
// what is sorted by itself: each bucket, each run, the longer words
const LISTS: usize = BUCKETS + RUNS + 1;
// words put in their lists, or sorted there, in the time one is scored
const LISTED_FOR_ONE_SCORED: usize = 8;

/// A file being made, in pieces short enough for a key to wait for one: every word scored and counted, then put in its
/// lists, then each list sorted.
pub struct Making {
    // a bit for each stroke a character starts by
    first: Vec<u8>,
    scores: Vec<f32>,
    // while words are counted how many each bucket and run has, one place on; then where it starts
    start: Vec<i32>,
    runs: Vec<u32>,
    // where the next word goes, once all are counted; a run's own place moves instead
    next: Vec<i32>,
    ids: Vec<u32>,
    by_first: Vec<u32>,
    long: Vec<u32>,
    filled: usize,
    sorted: usize,
}

impl Making {
    pub fn new(strokes: &Strokes, words: usize) -> Self {
        let t = &strokes.table;
        let mut first = vec![0u8; CHARS];
        // words are held to their parts a UTF-16 unit each: a character past the BMP is in none
        for e in (0..t.size()).filter(|&e| strokes.code_point(e) <= 0xFFFF) {
            if let Some(k) = Strokes::KEYS.iter().position(|&s| s == t.code_key(e, 0)) {
                first[t.text_char(e, 0) as usize] |= 1 << k;
            }
        }
        Making {
            first,
            scores: Vec::with_capacity(words),
            start: vec![0; BUCKETS + 1],
            runs: vec![0; RUNS + 1],
            next: Vec::new(),
            ids: Vec::new(),
            by_first: Vec::new(),
            long: Vec::new(),
            filled: 0,
            sorted: 0,
        }
    }

    /// The next piece of the work, [most] words scored by [score] or as long on the rest, until [is_done](Self::is_done).
    pub fn work(&mut self, texts: &impl Texts, most: usize, score: impl FnMut(usize) -> f32) {
        if self.scores.len() < texts.size() {
            self.score(texts, most, score);
        } else if self.next.is_empty() {
            (1..self.start.len()).for_each(|b| self.start[b] += self.start[b - 1]);
            (1..self.runs.len()).for_each(|r| self.runs[r] += self.runs[r - 1]);
            self.next = self.start.clone();
            self.ids = vec![0; self.start[BUCKETS] as usize];
            self.by_first = vec![0; self.runs[RUNS] as usize];
        } else if self.filled < texts.size() {
            self.fill(texts, most.saturating_mul(LISTED_FOR_ONE_SCORED));
        } else {
            self.sort(most.saturating_mul(LISTED_FOR_ONE_SCORED));
        }
    }

    /// Whether [file](Self::file) is ready to be written.
    pub fn is_done(&self) -> bool {
        self.sorted == LISTS
    }

    fn score(&mut self, texts: &impl Texts, most: usize, mut score: impl FnMut(usize) -> f32) {
        let mut out = [0; MOST_BUCKETS * 2];
        let from = self.scores.len();
        for id in from..texts.size().min(from.saturating_add(most)) {
            let listed = self.is_listed(texts, id);
            self.scores.push(if listed { score(id) } else { 0.0 });
            if listed && texts.length(id) > BUCKETED {
                self.long.push(id as u32);
            } else if listed {
                self.runs[run_of(texts, id) + 1] += 1;
                let made = self.buckets_of(texts, id, &mut out);
                out[..made].iter().for_each(|&b| self.start[b + 1] += 1);
            }
        }
    }

    fn fill(&mut self, texts: &impl Texts, most: usize) {
        let mut out = [0; MOST_BUCKETS * 2];
        let to = texts.size().min(self.filled.saturating_add(most));
        for id in self.filled..to {
            if texts.length(id) > BUCKETED || !self.is_listed(texts, id) {
                continue;
            }
            let at = &mut self.runs[run_of(texts, id)];
            self.by_first[*at as usize] = id as u32;
            *at += 1;
            let made = self.buckets_of(texts, id, &mut out);
            for &b in &out[..made] {
                self.ids[self.next[b] as usize] = id as u32;
                self.next[b] += 1;
            }
        }
        self.filled = to;
    }

    fn sort(&mut self, most: usize) {
        let Making { start, runs, ids, by_first, long, scores, sorted, .. } = self;
        // log probabilities, at most 0: negated, their bits order as the values
        let rank = |&id: &u32| (float_to_int_bits(java_max(0.0, -scores[id as usize])), id);
        let mut left = most;
        while left > 0 && *sorted < LISTS {
            let list = match *sorted {
                b if b < BUCKETS => &mut ids[start[b] as usize..start[b + 1] as usize],
                // filled, each run's place is its end
                r if r < BUCKETS + RUNS => {
                    let r = r - BUCKETS;
                    let from = if r == 0 { 0 } else { runs[r - 1] as usize };
                    &mut by_first[from..runs[r] as usize]
                }
                _ => &mut long[..],
            };
            list.sort_unstable_by_key(rank);
            left = left.saturating_sub(list.len());
            *sorted += 1;
        }
    }

    /// The file's bytes for [key], once [done](Self::is_done).
    pub fn file(self, texts: &impl Texts, key: &str) -> Vec<u8> {
        let words = texts.size();
        assert!(self.is_done(), "every list is sorted");
        let Making { start, ids, by_first, long, scores, .. } = self;
        let width = width_for(words.saturating_sub(1) as i32);
        let listed = ids.len() + by_first.len() + long.len();
        let mut to = io::Cursor::new(Vec::with_capacity(words * 4 + listed * width as usize / 8 + (4 << 10)));
        let write = |to: &mut dyn Sink| -> io::Result<()> {
            let mut file = Container::new(to, WordFile::KIND, WordFile::VERSION, SECTIONS)?;
            let meta = meta_bytes(&[("key".into(), key.into())]).map_err(io::Error::other)?;
            file.section(META, |out| out.write_all(&meta))?;
            file.section(START, |out| out.write_all(&packed(&start)))?;
            for (section, ids) in [(IDS, ids), (BY_FIRST, by_first), (LONG, long)] {
                file.section(section, |out| {
                    let mut packed = BitWriter::new(out, width, ids.len())?;
                    ids.iter().try_for_each(|&id| packed.add(id as i32))?;
                    packed.finish()
                })?;
            }
            file.section(SCORES, |out| scores.iter().try_for_each(|s| out.write_all(&s.to_le_bytes())))?;
            file.finish()
        };
        write(&mut to).expect("written to memory, its key one line");
        to.into_inner()
    }

    // whether [id] is a word of the lengths typed, every character of which has strokes
    fn is_listed(&self, texts: &impl Texts, id: usize) -> bool {
        let n = texts.length(id);
        (MIN_LENGTH..=MAX_LENGTH).contains(&n) && (0..n).all(|i| self.first[texts.char_at(id, i) as usize] != 0)
    }

    // into [out], [id]'s buckets: how many, none for a word out of length or of a character without strokes
    fn buckets_of(&self, texts: &impl Texts, id: usize, out: &mut [usize]) -> usize {
        let n = texts.length(id);
        if !(MIN_LENGTH..=BUCKETED).contains(&n) {
            return 0;
        }
        out[0] = BASE[n];
        let (mut made, mut unit) = (1, 1);
        for i in 0..n {
            let mask = self.first[texts.char_at(id, i) as usize];
            if mask == 0 {
                return 0;
            }
            let was = made;
            for k in 0..Strokes::KEYS.len() {
                if mask & (1 << k) != 0 {
                    for j in 0..was {
                        out[made] = out[j] + k * unit;
                        made += 1;
                    }
                }
            }
            out.copy_within(was..made, 0);
            made -= was;
            unit *= Strokes::KEYS.len();
        }
        made
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::CodeTable;
    use crate::data::code_table::tests::table_of_units;
    use std::collections::BTreeMap;

    #[test]
    fn a_merged_dictionarys_texts_are_read_a_unit_at_a_time() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/user/merged.ymd")).unwrap();
        let file = DictionaryFile::open(&bytes, true).unwrap();
        assert!(file.size > 0);
        for place in 0..file.size {
            let text: Vec<u16> =
                (0..Texts::length(&file, place as usize)).map(|i| Texts::char_at(&file, place as usize, i)).collect();
            assert_eq!(text, file.text(place));
        }
    }

    struct Words(Vec<Vec<u16>>);

    impl Texts for Words {
        fn size(&self) -> usize {
            self.0.len()
        }

        fn length(&self, id: usize) -> usize {
            self.0[id].len()
        }

        fn char_at(&self, id: usize, at: usize) -> u16 {
            self.0[id][at]
        }
    }

    #[test]
    fn the_lists_are_every_word_sorted_from_scratch() {
        let mut seed = 11u32;
        let mut below = |n: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as usize % n
        };
        for round in 0..12 {
            // characters of one order or several, one in ten without any
            let mut orders: BTreeMap<u16, Vec<usize>> = BTreeMap::new();
            for c in 0x4e00..0x4e28 {
                if below(10) > 0 {
                    orders.entry(c).or_default().extend((0..1 + below(3)).map(|_| below(5)));
                }
            }
            let mut entries: Vec<(Vec<u16>, Vec<u16>)> = orders
                .iter()
                .flat_map(|(&c, firsts)| {
                    firsts.iter().map(move |&k| (vec![Strokes::KEYS[k], Strokes::KEYS[0]], vec![c]))
                })
                .collect();
            entries.sort();
            let bytes = table_of_units("", entries);
            let strokes = Strokes::new(CodeTable::open(&bytes, true).unwrap(), Box::new(|_| 0.0)).unwrap();
            let words: Vec<Vec<u16>> =
                (0..below(700)).map(|_| (0..1 + below(14)).map(|_| 0x4e00 + below(42) as u16).collect()).collect();
            // a few scores only, so that many words tie
            let scores: Vec<f32> = words.iter().map(|_| below(9) as f32 * -0.5).collect();
            let texts = Words(words.clone());

            let mut making = Making::new(&strokes, words.len());
            while !making.is_done() {
                making.work(&texts, 1 + below(200), |id| scores[id]);
            }
            let file = WordFile::open(making.file(&texts, "k").into(), "k", words.len(), true).unwrap();

            let listed = |list: Listed| (0..list.len()).map(|i| list.get(i)).collect::<Vec<_>>();
            let sorted = |mut ids: Vec<usize>| {
                ids.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
                ids
            };
            let has_strokes = |id: &usize| words[*id].iter().all(|c| orders.contains_key(c));
            let of_length =
                |n: Range<usize>| (0..words.len()).filter(|&id| n.contains(&words[id].len())).collect::<Vec<_>>();
            assert_eq!(
                listed(file.long()),
                sorted(of_length(5..13).into_iter().filter(has_strokes).collect()),
                "round {round}"
            );
            let short = sorted(of_length(2..5).into_iter().filter(has_strokes).collect());
            let mut by_first = short.clone();
            by_first.sort_by_key(|&id| (words[id].len(), words[id][0]));
            assert_eq!(listed(file.by_first()), by_first, "round {round}");
            let ids = listed(file.ids());
            for n in 2..5usize {
                for b in 0..5usize.pow(n as u32) {
                    let starts = |at: usize| b / 5usize.pow(at as u32) % 5;
                    let in_it = |id: &usize| (0..n).all(|i| orders[&words[*id][i]].contains(&starts(i)));
                    let here: Vec<usize> =
                        short.iter().copied().filter(|&id| words[id].len() == n).filter(in_it).collect();
                    assert_eq!(ids[file.bucket(BASE[n] + b)], here, "round {round}, bucket {b} of {n}");
                }
            }
            for id in short {
                assert_eq!(file.score(id), scores[id]);
            }
        }
    }
}
