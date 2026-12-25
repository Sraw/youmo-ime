// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::sentence::CharSet;
use super::word_file::{BASE, Listed, Making, WordFile};
use super::{ModelWords, StrokeKeys, Strokes, java_compare};
use crate::data::{NO_WORD, PinyinData, Vocabulary, WordIndex, java_max};
use crate::lattice::{ModelScores, TextWords, TextWordsScratch};
use crate::text::{code_point_count, code_points};
use std::cell::{OnceCell, RefCell};
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

/// Words of 2 to 12 characters by a pattern a character each (笔画's 分词), `StrokeWords` of
/// `engine/stroke/StrokeIndex.kt`: each word of up to [`BUCKETED`] in the bucket of its characters' first strokes
/// (in several where a character's orders start differently), each bucket likeliest first; and each by its length
/// and first character, for a first part few characters start. Longer ones are one list, likeliest first. A
/// [`WordFile`] of them, the text pack's or the cache's ([`WordFiles`]), or one made here at the first need, a piece at
/// a time where [warm_up](Self::warm_up) comes first.
pub struct StrokeWords<'s, 'a> {
    strokes: &'s Strokes<'a>,
    vocabulary: &'s Vocabulary<'a>,
    file: OnceCell<Rc<WordFile>>,
    making: RefCell<Option<Making>>,
    // what [of]'s are made by
    data: Option<(&'s PinyinData<'a>, &'s WordIndex<'s, 'a>)>,
    files: Option<Rc<dyn WordFiles + 's>>,
    any: OnceCell<Rc<CharSet>>,
}

/// Where [`StrokeWords`]' file is found ready made, and one made for want of it is kept.
pub trait WordFiles {
    /// The file made for [key], of [words] words.
    fn ready(&self, key: &str, words: usize) -> Option<Rc<WordFile>>;
    /// [made] kept for the next time, and opened from there; None where it cannot be.
    fn keep(&self, key: &str, words: usize, made: &[u8]) -> Option<Rc<WordFile>>;
}

// words scored at a time as the keyboard idles: some milliseconds on a phone
const SCORED_AT_ONCE: usize = 1024;

pub const MIN_LENGTH: usize = 2;
/// Words of up to 12 characters: past [`BUCKETED`] in one list, walked whole (6 588 words).
pub const MAX_LENGTH: usize = 12;
/// The longest words in the buckets by first strokes: past it, 5^n buckets would be mostly empty.
pub const BUCKETED: usize = 4;
/// Past this many words looked at, no more are found: a rare pattern in a big bucket.
pub const MAX_LOOKED: usize = 40_000;
/// As [`MAX_LOOKED`] where a part is empty or starts with `*`: five buckets for it.
pub const MAX_LOOKED_ANY: usize = 5_000;

// a first part matching fewer table entries than this (a whole character, mostly) walks its characters' words
const FEW_ENTRIES: usize = 512;

impl<'s, 'a> StrokeWords<'s, 'a> {
    /// The buckets of [vocabulary]'s words, [score] the likeliest first (`made`).
    pub fn new(strokes: &'s Strokes<'a>, vocabulary: &'s Vocabulary<'a>, mut score: impl FnMut(usize) -> f32) -> Self {
        let w = StrokeWords::over(strokes, vocabulary, None);
        let mut making = Making::new(strokes, vocabulary.size());
        while !making.is_done() {
            making.work(vocabulary, usize::MAX, &mut score);
        }
        let _ = w.file.set(w.opened(making.file(vocabulary, "")));
        w
    }

    /// `StrokeWords.of`: [data]'s words by [`split_score`], as 笔画 ranks them.
    pub fn of(strokes: &'s Strokes<'a>, data: &'s PinyinData<'a>, index: &'s WordIndex<'s, 'a>) -> Self {
        StrokeWords::over(strokes, &data.vocabulary, Some((data, index)))
    }

    /// Looked for in [files] before any are made.
    pub fn with_files(mut self, files: Rc<dyn WordFiles + 's>) -> Self {
        self.files = Some(files);
        self
    }

    fn over(
        strokes: &'s Strokes<'a>,
        vocabulary: &'s Vocabulary<'a>,
        data: Option<(&'s PinyinData<'a>, &'s WordIndex<'s, 'a>)>,
    ) -> Self {
        StrokeWords {
            strokes,
            vocabulary,
            file: OnceCell::new(),
            making: RefCell::new(None),
            data,
            files: None,
            any: OnceCell::new(),
        }
    }

    fn file(&self) -> &WordFile {
        while self.warm_up(usize::MAX) {}
        self.file.get().expect("made just now")
    }

    /// `build`: the buckets ready now, not at the first 分词.
    pub fn build(&self) {
        self.file();
    }

    /// One piece of [build](Self::build), by default some milliseconds' work on a phone; whether some is left.
    pub fn warm_up_some(&self) -> bool {
        self.warm_up(SCORED_AT_ONCE)
    }

    fn warm_up(&self, scored: usize) -> bool {
        let Some((data, index)) = self.data.filter(|_| self.file.get().is_none()) else { return false };
        let (key, size) = (word_file_key(self.strokes, data), data.vocabulary.size());
        let mut making = self.making.borrow_mut();
        let Some(m) = making.as_mut() else {
            match self.files.as_ref().and_then(|f| f.ready(&key, size)) {
                Some(file) => _ = self.file.set(file),
                None => *making = Some(Making::new(self.strokes, size)),
            }
            return self.file.get().is_none();
        };
        if m.is_done() {
            let made = making.take().expect("being made").file(&data.vocabulary, &key);
            let kept = self.files.as_ref().and_then(|f| f.keep(&key, size, &made));
            let _ = self.file.set(kept.unwrap_or_else(|| self.opened(made)));
            return false;
        }
        work_on(m, data, index, scored);
        true
    }

    fn opened(&self, made: Vec<u8>) -> Rc<WordFile> {
        let key = self.data.map_or_else(String::new, |(data, _)| word_file_key(self.strokes, data));
        Rc::new(WordFile::open(made.into(), &key, self.vocabulary.size(), false).expect("made just now"))
    }

    pub fn is_built(&self) -> bool {
        self.file.get().is_some()
    }

    /// How many places the buckets hold (`build`'s answer).
    pub fn places(&self) -> usize {
        self.file().ids().len()
    }

    /// `find`: the words whose i-th character starts with the i-th of [parts] (empty: any), likeliest first,
    /// each once; looks at no more than [`MAX_LOOKED`] words ([`MAX_LOOKED_ANY`] where a part is empty or starts
    /// with `*`), nor [most].
    pub fn find(&self, parts: &[Vec<u16>], most: usize) -> impl Iterator<Item = Vec<u16>> {
        let sets: Vec<_> = parts.iter().map(|p| Rc::new(CharSet::of(self.strokes, p))).collect();
        self.find_ids(parts, &sets, most).map(|id| self.text(id))
    }

    /// [find](Self::find)'s words by id, [sets] the characters each part starts.
    pub fn find_ids(&self, parts: &[Vec<u16>], sets: &[Rc<CharSet>], most: usize) -> Found<'_, 's, 'a> {
        let n = parts.len();
        let mut found = Found {
            words: self,
            sets: sets.to_vec(),
            on_first: false,
            long: None,
            queue: JavaHeap::default(),
            seen: HashSet::new(),
            looked: 0,
            looks: 0,
        };
        if !(MIN_LENGTH..=MAX_LENGTH).contains(&n) {
            return found;
        }
        // few enough to walk whole, likeliest first
        if n > BUCKETED {
            found.long = Some(0);
            found.looks = most;
            return found;
        }
        let few = self.few_first(&parts[0]);
        let ranges = match &few {
            Some(chars) => chars.iter().map(|&c| self.first_range(n, c)).collect(),
            None => match self.bucket_ranges(parts) {
                Some(r) => r,
                None => return found,
            },
        };
        found.on_first = few.is_some();
        let any = parts.iter().any(|p| p.first().is_none_or(|&f| f == StrokeKeys::WILDCARD));
        found.looks = most.min(if few.is_none() && any { MAX_LOOKED_ANY } else { MAX_LOOKED });
        let b = self.file();
        let ids = if found.on_first { b.by_first() } else { b.ids() };
        for r in ranges {
            if r.start < r.end {
                found.queue.offer([r.start, r.end - 1, b.score(ids.get(r.start)).to_bits() as usize]);
            }
        }
        found
    }

    // the characters [part] starts where few: each a run of its words, walked alone
    fn few_first(&self, part: &[u16]) -> Option<Vec<u16>> {
        if part.is_empty() || part.contains(&StrokeKeys::WILDCARD) {
            return None;
        }
        let t = &self.strokes.table;
        let range = t.prefix_range(part);
        if range.is_empty() || range.len() > FEW_ENTRIES {
            return None;
        }
        let mut seen = HashSet::new();
        Some(
            range
                .filter(|&e| self.strokes.code_point(e) <= 0xFFFF)
                .map(|e| t.text_char(e, 0))
                .filter(|&c| seen.insert(c))
                .collect(),
        )
    }

    // the words of [n] characters, the first [c]: by_first sorts by length, then first character
    fn first_range(&self, n: usize, c: u16) -> Range<usize> {
        let v = self.vocabulary;
        let before = |id: usize| v.length(id) < n || v.length(id) == n && v.char_at(id, 0) < c;
        let at_or_before = |id: usize| v.length(id) < n || v.length(id) == n && v.char_at(id, 0) <= c;
        let by_first = self.file().by_first();
        lowest(by_first, |id| !before(id))..lowest(by_first, |id| !at_or_before(id))
    }

    fn bucket_ranges(&self, parts: &[Vec<u16>]) -> Option<Vec<Range<usize>>> {
        let mut bucket_ids = vec![BASE[parts.len()]];
        let mut unit = 1;
        for p in parts {
            let strokes: Vec<usize> = match p.first() {
                None => (0..Strokes::KEYS.len()).collect(),
                Some(&f) if f == StrokeKeys::WILDCARD => (0..Strokes::KEYS.len()).collect(),
                Some(&f) => vec![Strokes::KEYS.iter().position(|&k| k == f)?],
            };
            bucket_ids = bucket_ids.iter().flat_map(|&id| strokes.iter().map(move |&s| id + s * unit)).collect();
            unit *= Strokes::KEYS.len();
        }
        let file = self.file();
        Some(bucket_ids.into_iter().map(|b| file.bucket(b)).collect())
    }

    // what an empty part starts
    pub(super) fn any(&self) -> Rc<CharSet> {
        self.any.get_or_init(|| Rc::new(CharSet::of(self.strokes, &[]))).clone()
    }

    pub fn strokes(&self) -> &'s Strokes<'a> {
        self.strokes
    }

    pub fn text(&self, id: usize) -> Vec<u16> {
        self.vocabulary.utf16(id)
    }

    /// What the buckets rank the word [id] by ([split_score]).
    pub fn score(&self, id: usize) -> f32 {
        self.file().score(id)
    }

    /// `matches`: whether [word]'s characters start with [parts] in turn, as [find] has it: for the user's words.
    pub fn matches(&self, word: &[u16], parts: &[Vec<u16>]) -> bool {
        code_point_count(word) == parts.len()
            && code_points(word)
                .zip(parts)
                .all(|(c, p)| p.is_empty() || self.strokes.matches(c as i32, p, StrokeKeys::WILDCARD, false))
    }
}

/// What a [`WordFile`] of [data]'s words is told apart by: the pack's two files it is made of.
fn word_file_key(strokes: &Strokes, data: &PinyinData) -> String {
    format!("{:08x}-{:08x}", data.identity, strokes.table.identity())
}

/// The [`WordFile`] of [data]'s words, as the text pack carries it.
pub fn rank_words<'a>(strokes: &Strokes<'a>, data: &PinyinData<'a>, index: &WordIndex<'_, 'a>) -> Vec<u8> {
    let mut making = Making::new(strokes, data.vocabulary.size());
    while !making.is_done() {
        work_on(&mut making, data, index, usize::MAX);
    }
    making.file(&data.vocabulary, &word_file_key(strokes, data))
}

fn work_on<'a>(making: &mut Making, data: &PinyinData<'a>, index: &WordIndex<'_, 'a>, most: usize) {
    let words = TextWords::new(&data.model, index, ModelScores(&data.model));
    let mut scratch = TextWordsScratch::default();
    making.work(&data.vocabulary, most, |id| split_score(&words, data, id, &mut scratch));
}

/// `StrokeWords.splitScore`: a word the model mostly splits (是不是) scores low whole, so it scores as split if
/// likelier; whole too, as a word past the model's scores `<unk>` whole and may split worse.
pub fn split_score(words: &ModelWords, data: &PinyinData, id: usize, scratch: &mut TextWordsScratch) -> f32 {
    let text = data.vocabulary.utf16(id);
    java_max(data.model.score1(id as i32), words.log_prob_in(&text, NO_WORD, NO_WORD, scratch))
}

fn lowest(ids: Listed, past: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, ids.len());
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if past(ids.get(mid)) { hi = mid } else { lo = mid + 1 }
    }
    lo
}

/// [`StrokeWords::find`]'s words by id, as the Kotlin sequence yields them.
pub struct Found<'w, 's, 'a> {
    words: &'w StrokeWords<'s, 'a>,
    // the characters each part starts
    sets: Vec<Rc<CharSet>>,
    on_first: bool,
    // the place in the long words' list, walking it instead of the buckets
    long: Option<usize>,
    queue: JavaHeap,
    seen: HashSet<usize>,
    looked: usize,
    looks: usize,
}

impl Iterator for Found<'_, '_, '_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        let v = self.words.vocabulary;
        let sets = &self.sets;
        let fits = |id: usize| v.length(id) == sets.len() && (0..).zip(sets).all(|(i, s)| s.has(v.char_at(id, i)));
        let b = self.words.file();
        if let Some(at) = self.long.as_mut() {
            while *at < b.long().len() && self.looked < self.looks {
                let word = b.long().get(*at);
                *at += 1;
                self.looked += 1;
                if fits(word) {
                    return Some(word);
                }
            }
            return None;
        }
        let ids = if self.on_first { b.by_first() } else { b.ids() };
        while self.looked < self.looks {
            // a cursor is its place, its last and its word's score's bits
            let mut cursor = self.queue.poll()?;
            let word = ids.get(cursor[0]);
            cursor[0] += 1;
            if cursor[0] <= cursor[1] {
                cursor[2] = b.score(ids.get(cursor[0])).to_bits() as usize;
                self.queue.offer(cursor);
            }
            self.looked += 1;
            if fits(word) && self.seen.insert(word) {
                return Some(word);
            }
        }
        None
    }
}

/// java.util.PriorityQueue's binary heap with `find`'s comparator (the likeliest score first): its sift order
/// decides between cursors of equal scores, so it is copied, not replaced by std's heap.
#[derive(Default)]
struct JavaHeap {
    es: Vec<[usize; 3]>,
}

impl JavaHeap {
    // `Float.fromBits(b[2]).compareTo(Float.fromBits(a[2]))`
    fn compare(a: &[usize; 3], b: &[usize; 3]) -> std::cmp::Ordering {
        java_compare(f32::from_bits(b[2] as u32), f32::from_bits(a[2] as u32))
    }

    fn offer(&mut self, x: [usize; 3]) {
        let mut k = self.es.len();
        self.es.push(x);
        while k > 0 {
            let parent = (k - 1) >> 1;
            if Self::compare(&x, &self.es[parent]).is_ge() {
                break;
            }
            self.es[k] = self.es[parent];
            k = parent;
        }
        self.es[k] = x;
    }

    fn poll(&mut self) -> Option<[usize; 3]> {
        if self.es.is_empty() {
            return None;
        }
        let result = self.es[0];
        let x = self.es.pop().unwrap();
        let n = self.es.len();
        if n > 0 {
            let mut k = 0;
            let half = n >> 1;
            while k < half {
                let mut child = (k << 1) + 1;
                let right = child + 1;
                if right < n && Self::compare(&self.es[child], &self.es[right]).is_gt() {
                    child = right;
                }
                if Self::compare(&x, &self.es[child]).is_le() {
                    break;
                }
                self.es[k] = self.es[child];
                k = child;
            }
            self.es[k] = x;
        }
        Some(result)
    }
}
