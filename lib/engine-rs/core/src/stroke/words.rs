// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::sentence::CharSet;
use super::{ModelWords, StrokeKeys, Strokes, float_to_int_bits, java_compare};
use crate::data::{NO_WORD, PinyinData, Vocabulary, WordIndex, java_max};
use crate::lattice::{ModelScores, TextWords, TextWordsScratch};
use crate::text::{code_point_count, code_points};
use std::cell::OnceCell;
use std::collections::HashSet;
use std::ops::Range;
use std::rc::Rc;

/// Words of 2 to 12 characters by a pattern a character each (笔画's 分词), `StrokeWords` of
/// `engine/stroke/StrokeIndex.kt`: each word of up to [`BUCKETED`] in the bucket of its characters' first strokes
/// (in several where a character's orders start differently), each bucket likeliest first; and each by its length
/// and first character, for a first part few characters start. Longer ones are one list, likeliest first.
/// [of](Self::of)'s are made at their first need or [build](Self::build) (the warm-up's), where the Kotlin one makes
/// them aside: seconds on a phone, which 笔画's first key must not wait.
pub struct StrokeWords<'s, 'a> {
    strokes: &'s Strokes<'a>,
    vocabulary: &'s Vocabulary<'a>,
    built: OnceCell<Built>,
    // what [of]'s are made by
    data: Option<(&'s PinyinData<'a>, &'s WordIndex<'s, 'a>)>,
    any: OnceCell<Rc<CharSet>>,
}

#[derive(Default)]
struct Built {
    start: Vec<i32>,
    ids: Vec<i32>,
    by_first: Vec<i32>,
    scores: Vec<f32>,
    long: Vec<i32>,
}

pub const MIN_LENGTH: usize = 2;
/// Words of up to 12 characters: past [`BUCKETED`] in one list, walked whole (6 588 words).
pub const MAX_LENGTH: usize = 12;
/// The longest words in the buckets by first strokes: past it, 5^n buckets would be mostly empty.
pub const BUCKETED: usize = 4;
/// Past this many words looked at, no more are found: a rare pattern in a big bucket.
pub const MAX_LOOKED: usize = 40_000;
/// As [`MAX_LOOKED`] where a part is empty or starts with `*`: five buckets for it.
pub const MAX_LOOKED_ANY: usize = 5_000;

// where each length's buckets start: 25 of two characters, 125 of three, 625 of four
const BASE: [usize; 5] = [0, 0, 0, 25, 150];
const BUCKETS: usize = 775;
const CHARS: usize = 0x10000;
// a word's buckets at most: each of four characters starting all five ways
const MOST_BUCKETS: usize = 625;
// a first part matching fewer table entries than this (a whole character, mostly) walks its characters' words
const FEW_ENTRIES: usize = 512;

impl<'s, 'a> StrokeWords<'s, 'a> {
    /// The buckets of [vocabulary]'s first [count] words, [score] the likeliest first (`made`).
    pub fn new(
        strokes: &'s Strokes<'a>,
        vocabulary: &'s Vocabulary<'a>,
        count: usize,
        score: impl FnMut(usize) -> f32,
    ) -> Self {
        let w = StrokeWords { strokes, vocabulary, built: OnceCell::new(), data: None, any: OnceCell::new() };
        let _ = w.built.set(w.made(count, score));
        w
    }

    fn made(&self, count: usize, mut score: impl FnMut(usize) -> f32) -> Built {
        let (w, vocabulary) = (self, self.vocabulary);
        let first = w.first_strokes();
        let mut counts = vec![0i32; BUCKETS + 1];
        let mut out = vec![0usize; MOST_BUCKETS * 2];
        let mut words = 0;
        let mut longs = 0;
        for id in 0..count {
            let made = w.buckets_of(id, &first, &mut out);
            if made > 0 {
                words += 1;
            } else if w.is_long(id, &first) {
                longs += 1;
            }
            for &b in &out[..made] {
                counts[b + 1] += 1;
            }
        }
        for b in 1..=BUCKETS {
            counts[b] += counts[b - 1];
        }
        let mut keys = vec![0i64; counts[BUCKETS] as usize];
        let mut next = counts.clone();
        let mut ranked = Vec::with_capacity(words);
        let mut long = Vec::with_capacity(longs);
        let mut scores = vec![0f32; count];
        for (id, slot) in scores.iter_mut().enumerate() {
            let made = w.buckets_of(id, &first, &mut out);
            if made == 0 && !w.is_long(id, &first) {
                continue;
            }
            *slot = score(id);
            // scores are log probabilities, at most 0: negated, their bits order as the values
            let key = ((float_to_int_bits(java_max(0.0, -*slot)) as i64) << 32) | id as i64;
            if made == 0 {
                long.push(key);
                continue;
            }
            for &b in &out[..made] {
                keys[next[b] as usize] = key;
                next[b] += 1;
            }
            ranked.push(key);
        }
        for b in 0..BUCKETS {
            keys[counts[b] as usize..counts[b + 1] as usize].sort();
        }
        ranked.sort();
        long.sort();
        // by length, then first character, each run likeliest first: counted, then placed in [ranked]'s order
        let mut runs = vec![0usize; (BUCKETED - MIN_LENGTH + 1) * CHARS + 1];
        let run = |id: usize| (vocabulary.length(id) - MIN_LENGTH) * CHARS + vocabulary.char_at(id, 0) as usize;
        for &key in &ranked {
            runs[run(key as i32 as usize) + 1] += 1;
        }
        for r in 1..runs.len() {
            runs[r] += runs[r - 1];
        }
        let mut by_first = vec![0i32; ranked.len()];
        for &key in &ranked {
            let r = run(key as i32 as usize);
            by_first[runs[r]] = key as i32;
            runs[r] += 1;
        }
        let long = long.into_iter().map(|k| k as i32).collect();
        Built { start: counts, ids: keys.into_iter().map(|k| k as i32).collect(), by_first, scores, long }
    }

    /// `StrokeWords.of`: [data]'s words by [`split_score`], as 笔画 ranks them; made at their first need.
    pub fn of(strokes: &'s Strokes<'a>, data: &'s PinyinData<'a>, index: &'s WordIndex<'s, 'a>) -> Self {
        let vocabulary = &data.vocabulary;
        StrokeWords { strokes, vocabulary, built: OnceCell::new(), data: Some((data, index)), any: OnceCell::new() }
    }

    fn built(&self) -> &Built {
        self.built.get_or_init(|| {
            let Some((data, index)) = self.data else { return Built::default() };
            let words = TextWords::new(&data.model, index, ModelScores(&data.model));
            let mut scratch = TextWordsScratch::default();
            self.made(data.vocabulary.size(), |id| split_score(&words, data, id, &mut scratch))
        })
    }

    /// `build`: the buckets made now, not at the first 分词.
    pub fn build(&self) {
        self.built();
    }

    pub fn is_built(&self) -> bool {
        self.built.get().is_some()
    }

    /// How many places the buckets hold (`build`'s answer).
    pub fn places(&self) -> usize {
        self.built().ids.len()
    }

    fn first_strokes(&self) -> Vec<u8> {
        let t = &self.strokes.table;
        let mut first = vec![0u8; CHARS];
        // words are held to their parts a UTF-16 unit each: a character past the BMP is in none
        for e in (0..t.size()).filter(|&e| self.strokes.code_point(e) <= 0xFFFF) {
            if let Some(k) = Strokes::KEYS.iter().position(|&s| s == t.code_key(e, 0)) {
                first[t.text_char(e, 0) as usize] |= 1 << k;
            }
        }
        first
    }

    // whether [id] is a word past the buckets' length every character of which has strokes
    fn is_long(&self, id: usize, first: &[u8]) -> bool {
        let n = self.vocabulary.length(id);
        n > BUCKETED && n <= MAX_LENGTH && (0..n).all(|i| first[self.vocabulary.char_at(id, i) as usize] != 0)
    }

    // into [out], [id]'s buckets: how many, none for a word out of length or of a character without strokes
    fn buckets_of(&self, id: usize, first: &[u8], out: &mut [usize]) -> usize {
        let n = self.vocabulary.length(id);
        if !(MIN_LENGTH..=BUCKETED).contains(&n) {
            return 0;
        }
        out[0] = BASE[n];
        let (mut made, mut unit) = (1, 1);
        for i in 0..n {
            let mask = first[self.vocabulary.char_at(id, i) as usize];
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
        let b = self.built();
        let ids = if found.on_first { &b.by_first } else { &b.ids };
        for r in ranges {
            if r.start < r.end {
                found.queue.offer([r.start, r.end - 1, b.scores[ids[r.start] as usize].to_bits() as usize]);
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
        let by_first = &self.built().by_first;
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
        let start = &self.built().start;
        Some(bucket_ids.into_iter().map(|b| start[b] as usize..start[b + 1] as usize).collect())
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
        self.built().scores[id]
    }

    /// `matches`: whether [word]'s characters start with [parts] in turn, as [find] has it: for the user's words.
    pub fn matches(&self, word: &[u16], parts: &[Vec<u16>]) -> bool {
        code_point_count(word) == parts.len()
            && code_points(word)
                .zip(parts)
                .all(|(c, p)| p.is_empty() || self.strokes.matches(c as i32, p, StrokeKeys::WILDCARD, false))
    }
}

/// `StrokeWords.splitScore`: a word the model mostly splits (是不是) scores low whole, so it scores as split if
/// likelier; whole too, as a word past the model's scores `<unk>` whole and may split worse.
pub fn split_score(words: &ModelWords, data: &PinyinData, id: usize, scratch: &mut TextWordsScratch) -> f32 {
    let text = data.vocabulary.utf16(id);
    java_max(data.model.score1(id as i32), words.log_prob_in(&text, NO_WORD, NO_WORD, scratch))
}

fn lowest(ids: &[i32], past: impl Fn(usize) -> bool) -> usize {
    let (mut lo, mut hi) = (0, ids.len());
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if past(ids[mid] as usize) { hi = mid } else { lo = mid + 1 }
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
        let b = self.words.built();
        if let Some(at) = self.long.as_mut() {
            while *at < b.long.len() && self.looked < self.looks {
                let word = b.long[*at] as usize;
                *at += 1;
                self.looked += 1;
                if fits(word) {
                    return Some(word);
                }
            }
            return None;
        }
        let ids = if self.on_first { &b.by_first } else { &b.ids };
        while self.looked < self.looks {
            // a cursor is its place, its last and its word's score's bits
            let mut cursor = self.queue.poll()?;
            let word = ids[cursor[0]] as usize;
            cursor[0] += 1;
            if cursor[0] <= cursor[1] {
                cursor[2] = b.scores[ids[cursor[0]] as usize].to_bits() as usize;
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
