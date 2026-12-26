// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::chars::lower;
use super::data::{EnglishData, key};
use super::text::{MAX_WORD, START};
use super::{java_min, kotlin_insertion};
use crate::data::{NO_WORD, NgramModel};
use crate::pinyin::{NineKeyLetters, SlipCost, Touch, key_neighbours};
use crate::util::java_compare;
use std::cmp::Ordering;

/// Typing error costs in model log10 (`TypingCosts`): near/far key, missed, extra, swapped, doubled letter
/// ([repeated]); past [limit] no match. Completions cost [complete] more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypingCosts {
    pub near: f32,
    pub far: f32,
    pub missed: f32,
    pub extra: f32,
    pub swapped: f32,
    pub repeated: f32,
    pub limit: f32,
    pub complete: f32,
    pub complete_limit: f32,
    pub complete_from: usize,
}

impl Default for TypingCosts {
    fn default() -> Self {
        TypingCosts {
            near: 1.0,
            far: 3.0,
            missed: 2.0,
            extra: 2.0,
            swapped: 1.5,
            repeated: 1.0,
            limit: 4.0,
            complete: 0.0,
            complete_limit: 1.5,
            complete_from: 3,
        }
    }
}

const NEVER: f32 = 1000.0;

/// `EnglishDecoder.NINE_KEY_COSTS`: any letter on the key typed, or the letter itself; nothing missed, extra or
/// swapped.
pub const NINE_KEY_COSTS: TypingCosts = TypingCosts {
    near: NEVER,
    far: NEVER,
    missed: NEVER,
    extra: NEVER,
    swapped: NEVER,
    repeated: NEVER,
    limit: 0.0,
    complete: 0.0,
    complete_limit: 0.0,
    complete_from: 1,
};

/// `EnglishDecoder.MAX_KEYS`.
pub const MAX_KEYS: usize = MAX_WORD;
const MAX_SCAN: usize = 4000;
const FREQUENT: i32 = 30_000;

/// `EnglishDecoder.LIKE_CONTRACTIONS`: real words spelt like a contraction without its apostrophe (wed, we'd);
/// not cant or wont, meant as can't and won't.
pub const LIKE_CONTRACTIONS: [&str; 10] = ["hell", "id", "ill", "its", "lets", "shed", "shell", "wed", "well", "were"];

const APOSTROPHE: u16 = b'\'' as u16;
const A: u16 = b'a' as u16;
const LETTERS: usize = 26;

/// A word's score after a context: the decoder's `score` function, which the session makes the model's with the
/// user's counts mixed in.
pub trait EnglishScorer {
    fn score(&self, context: i64, word: i32) -> f32;
}

/// `data.model::scoreAfter`, the decoders' default.
impl EnglishScorer for NgramModel<'_> {
    #[inline]
    fn score(&self, context: i64, word: i32) -> f32 {
        self.score_after_context(context, word)
    }
}

impl<T: EnglishScorer + ?Sized> EnglishScorer for &T {
    #[inline]
    fn score(&self, context: i64, word: i32) -> f32 {
        (**self).score(context, word)
    }
}

/// `EnglishDecoder.Suggestion`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Suggestion {
    pub word: i32,
    pub lm: f32,
    pub cost: f32,
    pub completes: bool,
}

impl Suggestion {
    #[inline]
    pub fn score(&self) -> f32 {
        self.lm - self.cost
    }
}

/// Cost of reading [typed] as [meant]: `keyCost(meant, typed)`.
pub type KeyCost = Box<dyn Fn(u16, u16) -> f32>;
/// Cost of reading [typed] tapped at [touch] as [meant]: `tapCost(touch, typed, meant)`.
pub type TapCost = Box<dyn Fn(&Touch, u16, u16) -> f32>;

/// The words the keys spell, start, or spell within a few slips, scored by the model less the typing cost
/// (`EnglishDecoder`). Walks [EnglishData]'s key order as a trie with a Damerau cost row, pruning past the
/// limit; a prefix the keys spell whole offers its words and is not searched deeper.
pub struct EnglishDecoder<'d, 'a, S> {
    data: &'d EnglishData<'a>,
    costs: TypingCosts,
    key_cost: Option<KeyCost>,
    tap_cost: Option<TapCost>,
    // extra cost of a slip reading when the keys as typed spell a word as long (as SlipCost.legal)
    legal_slip: f32,
    score: S,
}

impl<'d, 'a> EnglishDecoder<'d, 'a, &'d NgramModel<'a>> {
    /// With the default costs and the model's scores.
    pub fn plain(data: &'d EnglishData<'a>) -> Self {
        EnglishDecoder::new(data, TypingCosts::default(), None, None, 0.0, &data.model)
    }
}

impl<'d, 'a, S: EnglishScorer> EnglishDecoder<'d, 'a, S> {
    pub fn new(
        data: &'d EnglishData<'a>,
        costs: TypingCosts,
        key_cost: Option<KeyCost>,
        tap_cost: Option<TapCost>,
        legal_slip: f32,
        score: S,
    ) -> Self {
        EnglishDecoder { data, costs, key_cost, tap_cost, legal_slip, score }
    }

    pub fn costs(&self) -> &TypingCosts {
        &self.costs
    }

    /// `context(words)`: the model context of the words before, nearest last ([START] at a sentence start).
    pub fn context(&self, words: &[String]) -> i64 {
        let from = words.len().saturating_sub(2);
        let ids: Vec<i32> =
            (from..words.len()).map(|i| self.word_id(&words[i], i > 0 && words[i - 1] == START)).collect();
        let prev = ids.last().copied().unwrap_or(NO_WORD);
        // after a word the data lacks, start afresh, as such words broke the pages' runs
        let prev2 = if ids.len() == 2 && prev != NO_WORD { ids[0] } else { NO_WORD };
        self.data.model.context(prev2, prev)
    }

    // as EnglishVocabulary counted it: a sentence's first word as the commoner of it and its lower case; an
    // unknown spelling as its letters' commonest
    fn word_id(&self, word: &str, first: bool) -> i32 {
        let word: Vec<u16> = word.encode_utf16().collect();
        let exact = self.data.id(&word);
        if first {
            let mut lowered = word.clone();
            if let Some(c) = lowered.first_mut() {
                *c = lower(*c);
            }
            let lower = self.data.id(&lowered);
            if lower != NO_WORD {
                return if exact == NO_WORD { lower } else { exact.min(lower) };
            }
        }
        if exact != NO_WORD {
            return exact;
        }
        let key = key(&word);
        let apostrophe = word.contains(&APOSTROPHE);
        let like = LIKE_CONTRACTIONS.iter().any(|w| w.encode_utf16().eq(key.iter().copied()));
        let held = if apostrophe || like { self.commonest_of(&key, Some(apostrophe)) } else { NO_WORD };
        if held != NO_WORD { held } else { self.commonest_of(&key, None) }
    }

    fn commonest_of(&self, key: &[u16], apostrophe: Option<bool>) -> i32 {
        let (mut at, mut hi) = (0, self.data.keyed());
        while at < hi {
            let mid = (at + hi) >> 1;
            if self.compare_key(mid, key).is_lt() {
                at = mid + 1;
            } else {
                hi = mid;
            }
        }
        let mut best = i32::MAX;
        while at < self.data.keyed() && self.compare_key(at, key).is_eq() {
            let word = self.data.keyed_word(at);
            at += 1;
            if apostrophe.is_none_or(|a| self.data.word_utf16(word).contains(&APOSTROPHE) == a) {
                best = best.min(word);
            }
        }
        if best == i32::MAX { NO_WORD } else { best }
    }

    fn compare_key(&self, rank: usize, key: &[u16]) -> Ordering {
        let length = self.data.key_length(rank);
        for (i, &k) in key.iter().enumerate().take(length) {
            let d = self.data.key_char(rank, i).cmp(&k);
            if d.is_ne() {
                return d;
            }
        }
        length.cmp(&key.len())
    }

    /// `suggest`: the [limit] best words for [keys] after [context]; [exact_first] (nine keys) puts words as long
    /// as the keys first; [touches] cost neighbours by tap distance.
    pub fn suggest(
        &self,
        keys: &[u16],
        context: i64,
        limit: usize,
        exact_first: bool,
        touches: Option<&[Option<Touch>]>,
    ) -> Vec<Suggestion> {
        self.suggest_of(keys, context, limit, exact_first, touches, &|_| true)
    }

    /// [suggest](Self::suggest) of the words [offered] takes alone, asked only for one that would be among them.
    pub fn suggest_of(
        &self,
        keys: &[u16],
        context: i64,
        limit: usize,
        exact_first: bool,
        touches: Option<&[Option<Touch>]>,
        offered: &dyn Fn(i32) -> bool,
    ) -> Vec<Suggestion> {
        if limit == 0 || keys.is_empty() || keys.len() > MAX_KEYS {
            return Vec::new();
        }
        let tapped = touches.filter(|t| t.len() == keys.len());
        let mut found = Search::new(self, keys, context, limit, tapped, offered).run();
        if tapped.is_some() && self.legal_slip < 0.0 {
            found = self.legal(found);
        }
        let best = |a: &Suggestion, b: &Suggestion| java_compare(b.score(), a.score()).then(a.word.cmp(&b.word));
        if exact_first {
            found.sort_by(|a, b| a.completes.cmp(&b.completes).then_with(|| best(a, b)));
        } else {
            found.sort_by(best);
        }
        // a completion was asked about as it was kept; whether the keys spell a word [legal] goes by one held back too
        found.into_iter().filter(|s| s.completes || offered(s.word)).take(limit).collect()
    }

    fn legal(&self, found: Vec<Suggestion>) -> Vec<Suggestion> {
        if !found.iter().any(|s| !s.completes && s.cost == 0.0) {
            return found;
        }
        found
            .into_iter()
            .filter_map(|s| {
                if s.cost == 0.0 {
                    return Some(s);
                }
                let cost = s.cost - self.legal_slip;
                (cost <= self.costs.limit).then_some(Suggestion { cost, ..s })
            })
            .collect()
    }

    /// `predict`: the [limit] likeliest words after [context], by the model alone.
    pub fn predict(&self, context: i64, limit: usize) -> Vec<Suggestion> {
        let mut best: Vec<Suggestion> = Vec::new();
        if limit == 0 {
            return best;
        }
        let (start, unknown) = (self.data.start, self.data.unknown);
        self.data.model.for_each_after(context, |word, score| {
            if word == start || word == unknown {
                return;
            }
            if best.len() == limit && score <= best[best.len() - 1].lm {
                return;
            }
            let at = kotlin_insertion(best.len(), |i| if best[i].lm > score { -1 } else { 1 });
            best.insert(at, Suggestion { word, lm: score, cost: 0.0, completes: true });
            if best.len() > limit {
                best.pop();
            }
        });
        best
    }

    /// `nearTap`: 0 for itself, a neighbour by [SlipCost] capped at far, far for any other.
    fn near_tap(&self, touch: &Touch, typed: u16, meant: u16) -> f32 {
        if meant == typed {
            return 0.0;
        }
        let Some(near) = touch.near(meant) else { return self.costs.far };
        let cost = -SlipCost::default().of(touch, near, false);
        if cost.is_nan() { self.costs.far } else { java_min(self.costs.far, cost) }
    }

    fn substitution(&self, meant: u16, typed: u16, touch: Option<&Touch>) -> f32 {
        match (touch, &self.key_cost) {
            (Some(touch), _) => match &self.tap_cost {
                Some(tap) => tap(touch, typed, meant),
                None => self.near_tap(touch, typed, meant),
            },
            (None, Some(key_cost)) => key_cost(meant, typed),
            (None, None) => {
                if meant == typed {
                    0.0
                } else if typed < 0x80 && key_neighbours(meant).contains(&(typed as u8)) {
                    self.costs.near
                } else {
                    self.costs.far
                }
            }
        }
    }
}

/// `nineKeyCost`: a letter on the digit typed, or a key typed as itself, costs nothing; anything else never.
pub fn nine_key_cost(letters: NineKeyLetters) -> impl Fn(u16, u16) -> f32 + Clone {
    move |meant, typed| {
        let fits = if is_nine_digit(typed) { letters.letters(typed).contains(&meant) } else { meant == typed };
        if fits { 0.0 } else { NEVER }
    }
}

/// `nineKeyTap`: as [nine_key_cost], and a letter on a neighbouring digit by [slip]'s cost of the tap.
pub fn nine_key_tap(letters: NineKeyLetters, slip: SlipCost) -> impl Fn(&Touch, u16, u16) -> f32 {
    let fits = nine_key_cost(letters.clone());
    move |touch, typed, meant| {
        let own = fits(meant, typed);
        if own == 0.0 || !is_nine_digit(typed) {
            return own;
        }
        let mut least = f32::NAN;
        for near in &touch.near {
            if !is_nine_digit(near.char) || !letters.letters(near.char).contains(&meant) {
                continue;
            }
            let cost = -slip.of(touch, near, false);
            if !cost.is_nan() && (least.is_nan() || cost < least) {
                least = cost;
            }
        }
        if least.is_nan() { NEVER } else { least }
    }
}

pub(super) fn is_nine_digit(c: u16) -> bool {
    (b'2' as u16..=b'9' as u16).contains(&c)
}

/// `EnglishDecoder.Search`: one suggest's walk.
struct Search<'s, 'd, 'a, S> {
    decoder: &'s EnglishDecoder<'d, 'a, S>,
    keys: &'s [u16],
    context: i64,
    limit: usize,
    touches: Option<&'s [Option<Touch>]>,
    n: usize,
    // rows of n + 1, a row per depth
    rows: Vec<f32>,
    // what each letter meant costs for each key: the same few asked for thousands of words' letters
    substitutions: Vec<f32>,
    path: Vec<u16>,
    // each word once: it has one key, and the walk ends where it offers a run's words
    found: Vec<Suggestion>,
    offered: &'s dyn Fn(i32) -> bool,
    complete_limit: f32,
}

impl<'s, 'd, 'a, S: EnglishScorer> Search<'s, 'd, 'a, S> {
    fn new(
        decoder: &'s EnglishDecoder<'d, 'a, S>,
        keys: &'s [u16],
        context: i64,
        limit: usize,
        touches: Option<&'s [Option<Touch>]>,
        offered: &'s dyn Fn(i32) -> bool,
    ) -> Self {
        let n = keys.len();
        let depths = MAX_KEYS + n + 2;
        let costs = &decoder.costs;
        Search {
            decoder,
            keys,
            context,
            limit,
            touches,
            n,
            rows: vec![0.0; depths * (n + 1)],
            substitutions: Vec::new(),
            path: vec![0; depths],
            found: Vec::new(),
            offered,
            complete_limit: if n < costs.complete_from { 0.0 } else { costs.complete_limit },
        }
    }

    fn run(mut self) -> Vec<Suggestion> {
        self.substitutions = (0..LETTERS)
            .flat_map(|i| (0..self.n).map(move |j| (i, j)))
            .map(|(i, j)| self.cost(A + i as u16, j))
            .collect();
        self.rows[0] = 0.0;
        for j in 1..=self.n {
            self.rows[j] = self.rows[j - 1] + self.decoder.costs.extra;
        }
        self.visit(0, 0, self.decoder.data.keyed());
        self.found
    }

    #[inline]
    fn at(&self, depth: usize, j: usize) -> f32 {
        self.rows[depth * (self.n + 1) + j]
    }

    fn visit(&mut self, depth: usize, from: usize, to: usize) {
        let data = self.decoder.data;
        let costs = self.decoder.costs;
        let n = self.n;
        let last = self.at(depth, n);
        let mut pos = from;
        while pos < to && data.key_length(pos) == depth {
            if last <= costs.limit {
                self.add(data.keyed_word(pos), last, false);
            }
            pos += 1;
        }
        if depth > 0 && self.completes_here(depth) {
            self.complete(pos, to, last + costs.complete);
            return;
        }
        if depth >= self.path.len() - 1 {
            return;
        }
        // nearly every short prefix is within the slips of any keys, so their runs are not looked for anew at each
        if let Some(runs) = data.first_runs(depth) {
            for run in &runs[runs.partition_point(|r| r.end as usize <= pos)..] {
                if pos >= to {
                    break;
                }
                if self.step(depth, run.char) {
                    self.visit(depth + 1, pos, run.end as usize);
                }
                pos = run.end as usize;
            }
            return;
        }
        while pos < to {
            let c = data.key_char(pos, depth);
            let end = run_end(pos, to, c, |i| data.key_char(i, depth));
            if self.step(depth, c) {
                self.visit(depth + 1, pos, end);
            }
            pos = end;
        }
    }

    // offered here only if spelt more cheaply than by its parent, not where a shorter prefix is spelt fairly (se
    // for see)
    fn completes_here(&self, depth: usize) -> bool {
        let n = self.n;
        let row = &self.rows[depth * (n + 1)..(depth + 1) * (n + 1)];
        let least = row[1..].iter().fold(row[0], |m, &e| java_min(m, e));
        row[n] <= self.complete_limit && self.at(depth - 1, n) > row[n] && row[n] <= least
    }

    // of typing key [j] for [c]
    fn cost(&self, c: u16, j: usize) -> f32 {
        self.decoder.substitution(c, self.keys[j], self.touches.and_then(|t| t[j].as_ref()))
    }

    fn step(&mut self, depth: usize, c: u16) -> bool {
        let costs = self.decoder.costs;
        let (n, w) = (self.n, self.n + 1);
        self.path[depth] = c;
        let (prev, next) = (depth * w, (depth + 1) * w);
        // c after the same letter: missed, it is one of a doubled letter
        let missed = if depth >= 1 && self.path[depth - 1] == c { costs.repeated } else { costs.missed };
        self.rows[next] = self.rows[prev] + missed;
        let mut least = self.rows[next];
        for j in 1..=n {
            let t = self.keys[j - 1];
            let extra = if j >= 2 && self.keys[j - 2] == t { costs.repeated } else { costs.extra };
            let letter = c.wrapping_sub(A) as usize;
            let substitution = match self.substitutions.get(letter * n + j - 1) {
                Some(&cost) if letter < LETTERS => cost,
                _ => self.cost(c, j - 1),
            };
            let mut v = self.rows[prev + j - 1] + substitution;
            v = java_min(v, java_min(self.rows[prev + j] + missed, self.rows[next + j - 1] + extra));
            if self.swapped(depth, j, c) {
                v = java_min(v, self.at(depth - 1, j - 2) + costs.swapped);
            }
            self.rows[next + j] = v;
            if v < least {
                least = v;
            }
        }
        least <= costs.limit
    }

    fn swapped(&self, depth: usize, j: usize, c: u16) -> bool {
        depth >= 1 && j >= 2 && c == self.keys[j - 2] && self.path[depth - 1] == self.keys[j - 1]
    }

    fn complete(&mut self, from: usize, to: usize, cost: f32) {
        let data = self.decoder.data;
        // a long run: only its common words, as ids go by frequency
        let frequent_only = to - from > MAX_SCAN;
        let mut best = Vec::with_capacity(self.limit + 1);
        for pos in from..to {
            let word = data.keyed_word(pos);
            if frequent_only && word >= FREQUENT {
                continue;
            }
            self.keep_if_among_best(&mut best, word, cost);
        }
        self.found.append(&mut best);
    }

    fn keep_if_among_best(&self, best: &mut Vec<Suggestion>, word: i32, cost: f32) {
        let lm = self.decoder.score.score(self.context, word);
        if best.len() == self.limit && !outranks(lm, word, &best[best.len() - 1]) {
            return;
        }
        if !(self.offered)(word) {
            return;
        }
        let at = kotlin_insertion(best.len(), |i| if outranks(lm, word, &best[i]) { 1 } else { -1 });
        best.insert(at, Suggestion { word, lm, cost, completes: true });
        if best.len() > self.limit {
            best.pop();
        }
    }

    fn add(&mut self, word: i32, cost: f32, completes: bool) {
        let lm = self.decoder.score.score(self.context, word);
        self.found.push(Suggestion { word, lm, cost, completes });
    }
}

fn outranks(lm: f32, word: i32, s: &Suggestion) -> bool {
    lm > s.lm || lm == s.lm && word < s.word
}

/// `runEnd`: the end of the run in [from, to) whose keys have [c] at [key_char]; keys sorted and long enough.
#[inline]
pub(crate) fn run_end(from: usize, to: usize, c: u16, key_char: impl Fn(usize) -> u16) -> usize {
    // most runs are short in a long range: doubling steps first, as a halving of the whole reads keys far apart
    let (mut lo, mut step) = (from, 1);
    while lo + step < to && key_char(lo + step) <= c {
        lo += step;
        step *= 2;
    }
    let mut hi = (lo + step).min(to);
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if key_char(mid) <= c {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

#[cfg(test)]
mod tests {
    use super::super::NineKeyWords;
    use super::*;

    // [limit] of those [offered] takes, more asked for till they are enough
    fn asking_for_more(
        limit: usize,
        offered: impl Fn(i32) -> bool,
        find: impl Fn(usize) -> Vec<Suggestion>,
    ) -> Vec<Suggestion> {
        let mut asked = limit;
        loop {
            let found = find(asked);
            let n = found.len();
            let kept: Vec<Suggestion> = found.into_iter().filter(|s| offered(s.word)).take(limit).collect();
            if kept.len() == limit || n < asked {
                return kept;
            }
            asked *= 2;
        }
    }

    #[test]
    fn words_held_back_leave_the_places_a_search_for_more_gives() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/english/fixture.data");
        let bytes = std::fs::read(file).expect("the fixture");
        let data = EnglishData::open(&bytes, true).expect("it opens");
        let plain = EnglishDecoder::plain(&data);
        let slip = NineKeyWords::<&NgramModel>::SLIP;
        let nine = NineKeyWords::new(&data, NineKeyLetters::standard(), slip, &data.model);
        let mut seed = 5u32;
        let mut below = |n: usize| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as usize % n
        };
        let context = data.model.context(NO_WORD, NO_WORD);
        // each key tapped at its edge, by the digits beside it
        let tapped = |digit: u16| {
            let at = f32::from(digit - u16::from(b'1'));
            let beside = |c: char| {
                format!(
                    "|{c},{},{},1,1",
                    (c as u8 - b'1') as f32 % 3.0 - at % 3.0,
                    (at / 3.0).floor() - ((c as u8 - b'1') / 3) as f32
                )
            };
            Touch::parse(&('2'..='9').map(beside).fold("0.45,0.4,40,40".to_string(), |t, k| t + &k))
        };
        let mut held_back = 0;
        for _ in 0..800 {
            let mut keys = data.key_at(below(data.keyed()));
            keys.truncate(1 + below(6));
            if below(3) == 0 {
                let at = below(keys.len());
                keys[at] = u16::from(b'a') + below(26) as u16;
            }
            let digits = below(2) == 0;
            if digits {
                keys = keys.iter().map(|&c| NineKeyLetters::standard().key(c)).collect();
            }
            let touches: Option<Vec<_>> =
                (digits && below(3) > 0).then(|| keys.iter().map(|&k| is_nine_digit(k).then(|| tapped(k))?).collect());
            let touches = touches.as_deref();
            let decoder = |n: usize, offered: &dyn Fn(i32) -> bool| match digits {
                true => nine.decoder.suggest_of(&keys, context, n, true, touches, offered),
                false => plain.suggest_of(&keys, context, n, false, None, offered),
            };
            let (limit, held) = (1 + below(8), 2 + below(4) as i32);
            // the commonest go most often, as those a user blocks
            let offered = |w: i32| w % held != 0;
            let once = decoder(limit, &offered);
            assert_eq!(once, asking_for_more(limit, offered, |n| decoder(n, &|_| true)), "{keys:?} {limit}");
            held_back += usize::from(once != decoder(limit, &|_| true));
        }
        assert!(held_back > 100, "{held_back} searches had one held back");
    }
}
