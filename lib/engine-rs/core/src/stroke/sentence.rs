// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Words and sentences along a 分词 pattern's parts: for every run of parts the words that fit it, joined by the word
//! model in a beam. What a key costs is bounded: [LOOKED] words looked at a run, [BEAM] sequences a part.

use super::words::{BUCKETED, MIN_LENGTH};
use super::{StrokeFinder, StrokeKeys, Strokes};
use crate::data::{NO_WORD, Trigrams};
use crate::lattice::{CoarseWords, WordScorer};
use crate::text::{code_point_count, code_points};
use crate::util::java_compare;
use std::collections::HashSet;
use std::rc::Rc;

// word sequences kept a part
const BEAM: usize = 48;
// a run's likeliest dictionary words, and those looked at for them; the few of more than [BUCKETED] all are
const WORDS: usize = 64;
const LOOKED: usize = 3_000;
// a part's likeliest characters, and of those written in just its strokes
const CHARS: usize = 48;
const WHOLE_CHARS: usize = 4;
// the user's own words of a run, most typed first
const OWN: usize = 32;
// a character written in just the strokes typed, against one they only start
const WHOLE: f32 = 0.7;
// a character the word model lacks: only where nothing else fits. Its `<unk>` is likelier than most words
const UNKNOWN: f32 = -10.0;
// the best sentences' first words before the likeliest
const BEGUN: usize = 3;
// among a pattern's first words, what each character more is worth: pinyin lists the longer first
const LONGER: f32 = 2.0;

const UNITS: usize = 1 << 16;

/// The characters of one UTF-16 unit a part starts, all for an empty one.
pub struct CharSet {
    starts: Vec<u64>,
    // of those, the ones written in just its strokes
    whole: Vec<u64>,
}

impl CharSet {
    pub fn of(strokes: &Strokes, part: &[u16]) -> Self {
        let mut set = CharSet { starts: vec![0; UNITS / 64], whole: vec![0; UNITS / 64] };
        let table = &strokes.table;
        let known = part.iter().position(|&s| s == StrokeKeys::WILDCARD).unwrap_or(part.len());
        let entries = if known == 0 { 0..table.size() } else { table.prefix_range(&part[..known]) };
        for e in entries {
            let matches = known == part.len() || strokes.entry_matches(e, part, StrokeKeys::WILDCARD, false);
            if matches && strokes.code_point(e) < UNITS as i32 {
                let c = table.text_char(e, 0) as usize;
                set.starts[c / 64] |= 1 << (c % 64);
                if table.code_length(e) == part.len() {
                    set.whole[c / 64] |= 1 << (c % 64);
                }
            }
        }
        set
    }

    #[inline]
    pub fn has(&self, c: u16) -> bool {
        self.starts[c as usize / 64] >> (c % 64) & 1 != 0
    }

    fn has_whole(&self, c: u16) -> bool {
        self.whole[c as usize / 64] >> (c % 64) & 1 != 0
    }
}

/// A word that fits a run of parts; [extra]: what it scores past the word model's score of [id].
struct Fit {
    id: i32,
    text: Vec<u16>,
    extra: f32,
}

/// A word sequence up to a part: its last two words, the last the [fit]th of the run from [from], after the [back]th
/// sequence up to there.
#[derive(Clone)]
struct Sequence {
    score: f32,
    words: (i32, i32),
    from: usize,
    back: usize,
    fit: usize,
}

/// The end of a part, or the start before any.
struct Position {
    // the words of the run from each part before to here
    fits: Vec<Vec<Fit>>,
    // best first, and the scorer's context after each
    sequences: Vec<Sequence>,
    contexts: Vec<(i64, Trigrams)>,
    // the best of two words or more: a dictionary's many words of all the parts would leave [sequences] none
    joined: Vec<Sequence>,
}

/// What was made of a pattern's parts, kept from key to key: a key changes one part alone, a pick takes the first.
#[derive(Default)]
pub struct Spans {
    parts: Vec<Vec<u16>>,
    pub(super) sets: Vec<Rc<CharSet>>,
    positions: Vec<Position>,
    // the user's words and the words before, as [positions] have them
    user: (i64, i64),
    previous: (i32, i32),
}

impl Spans {
    // the words of the sequence [last] up to [to]
    fn words<'p>(&'p self, mut to: usize, last: &'p Sequence) -> Vec<&'p Fit> {
        let mut words = Vec::new();
        let mut s = last;
        while to > 0 {
            words.push(&self.positions[to].fits[s.from][s.fit]);
            to = s.from;
            s = &self.positions[to].sequences[s.back];
        }
        words.reverse();
        words
    }

    fn end(&self) -> &Position {
        &self.positions[self.parts.len()]
    }

    /// How much likelier all the parts are the best sentence than the best one word.
    pub(super) fn joined_over_word(&self) -> f32 {
        let end = self.end();
        let word = end.sequences.iter().find(|s| s.from == 0).map_or(f32::NEG_INFINITY, |s| s.score);
        end.joined.first().map_or(f32::NEG_INFINITY, |s| s.score - word)
    }

    /// Up to [limit] sentences of two words or more reading all the parts that [take] accepts, best first.
    pub(super) fn sentences(&self, limit: usize, take: impl Fn(&[u16]) -> bool) -> Vec<Vec<u16>> {
        let mut seen = HashSet::new();
        let mut found: Vec<Vec<u16>> = Vec::new();
        for s in &self.end().joined {
            let text: Vec<u16> = self.words(self.parts.len(), s).iter().flat_map(|f| &f.text).copied().collect();
            if take(&text) && seen.insert(text.clone()) {
                found.push(text);
            }
            if found.len() == limit {
                break;
            }
        }
        found
    }
}

impl<S: WordScorer> StrokeFinder<'_, '_, '_, S> {
    /// Reads [parts], none empty, after the [previous] two words into [spans].
    pub(super) fn read(&self, spans: &mut Spans, parts: &[Vec<u16>], previous: (i32, i32)) {
        let user = self.user.stamp();
        if spans.user != user {
            spans.positions.clear();
        }
        let same = spans.parts.iter().zip(parts).take_while(|(was, now)| was == now).count();
        let after = spans.parts[same..].iter().rev().zip(parts[same..].iter().rev());
        let after = after.take_while(|(was, now)| was == now).count();
        let (changed, was_changed) = (parts.len() - after, spans.parts.len() - after);
        let strokes = self.words.strokes();
        let sets = parts[same..changed].iter().map(|p| Rc::new(CharSet::of(strokes, p)));
        spans.sets.splice(same..was_changed, sets);
        // a run's words hang on its parts and the user's words alone, the sequences on all before them
        let kept = if spans.previous == previous { same + 1 } else { 0 }.min(spans.positions.len());
        let mut was = spans.positions.split_off(kept);
        let mut read_before = |from: usize, to: usize| {
            let moved =
                |at: usize| if to <= same { Some(at) } else { (from >= changed).then(|| at - changed + was_changed) };
            Some(std::mem::take(&mut was.get_mut(moved(to)? - kept)?.fits[moved(from)?]))
        };
        (spans.user, spans.previous, spans.parts) = (user, previous, parts.to_vec());
        for to in kept..=parts.len() {
            let fits = (0..to).map(|from| {
                read_before(from, to).unwrap_or_else(|| self.fits(&parts[from..to], &spans.sets[from..to]))
            });
            let fits: Vec<_> = fits.collect();
            let joined = self.join(&spans.positions, &fits, 1, Vec::new());
            let sequences = if to == 0 {
                vec![Sequence { score: 0.0, words: previous, from: 0, back: 0, fit: 0 }]
            } else {
                self.join(&spans.positions[..1], &fits, 0, joined.clone())
            };
            let scorer = self.text_words.scorer();
            let after = |s: &Sequence| {
                let context = scorer.context(s.words.0, s.words.1);
                (context, scorer.trigrams(context))
            };
            let contexts = sequences.iter().map(after).collect();
            spans.positions.push(Position { fits, sequences, contexts, joined });
        }
    }

    // [best] and the sequences ending in the words of [fits], the runs from each of the positions [before], those from
    // [first] on; the best [BEAM]
    fn join(&self, before: &[Position], fits: &[Vec<Fit>], first: usize, mut best: Vec<Sequence>) -> Vec<Sequence> {
        let scorer = self.text_words.scorer();
        for (from, (position, fits)) in before.iter().zip(fits).enumerate().skip(first) {
            for (back, (s, &(context, trigrams))) in position.sequences.iter().zip(&position.contexts).enumerate() {
                for (fit, f) in fits.iter().enumerate() {
                    let score = s.score + scorer.score_after(context, trigrams, f.id) + f.extra;
                    if best.len() == BEAM && score <= best[BEAM - 1].score {
                        continue;
                    }
                    // what follows depends on the last two words alone: of two sequences ending in the same, the better
                    let words = (s.words.1, f.id);
                    if let Some(at) = best.iter().position(|b| b.words == words && f.id != NO_WORD) {
                        if score <= best[at].score {
                            continue;
                        }
                        best.remove(at);
                    }
                    let at = best.partition_point(|b| b.score >= score);
                    best.insert(at, Sequence { score, words, from, back, fit });
                    best.truncate(BEAM);
                }
            }
        }
        best
    }

    // the words that fit just [parts]: the user's own, then the dictionary's; the characters of one part
    fn fits(&self, parts: &[Vec<u16>], sets: &[Rc<CharSet>]) -> Vec<Fit> {
        let model = self.text_words.model();
        let shown = |text: &[u16]| !self.user.held(text) && !self.user.blocks_text(text);
        let mut fits: Vec<Fit> = Vec::new();
        let mut seen = HashSet::new();
        let mut add = |id: i32, text: Vec<u16>, mut extra: f32| {
            if !shown(&text) || !seen.insert(text.clone()) {
                return;
            }
            let whole = code_points(&text).zip(sets).filter(|&(c, s)| c < UNITS as u32 && s.has_whole(c as u16));
            extra += whole.count() as f32 * WHOLE;
            if self.user.unasked(id) {
                extra += CoarseWords::PENALTY;
            }
            fits.push(Fit { id, text, extra });
        };
        if let [part] = parts {
            let whole = self.index.whole(part, WHOLE_CHARS);
            for text in whole.into_iter().chain(self.index.chars(part).take(CHARS)) {
                let id = self.text_words.id(&text);
                add(id, text, if id == NO_WORD { UNKNOWN - model.score1(NO_WORD) } else { 0.0 });
            }
            return fits;
        }
        let strokes = self.words.strokes();
        let own = self.user.own_ids(parts.len(), OWN, &mut |text| {
            let fits = |(i, c): (usize, u32)| match u16::try_from(c) {
                Ok(c) => sets[i].has(c),
                Err(_) => strokes.matches(c as i32, &parts[i], StrokeKeys::WILDCARD, false),
            };
            code_points(text).take(parts.len()).enumerate().all(fits) && code_point_count(text) == parts.len()
        });
        own.into_iter().for_each(|(text, id)| add(id, text, 0.0));
        let looked = if parts.len() > BUCKETED { usize::MAX } else { LOOKED };
        for id in self.words.find_ids(parts, sets, looked).take(WORDS) {
            // one the word model lacks is no `<unk>` there but as likely as its characters
            let known = (id as i32) < model.vocabulary_size;
            let extra = if known { 0.0 } else { self.words.score(id) - model.score1(NO_WORD) };
            add(id as i32, self.words.text(id), extra);
        }
        fits
    }

    /// The words of the first 2 to [most] of [spans]' parts: those its best sentences begin with, then the likeliest,
    /// longer ones first unless much rarer.
    pub(super) fn first_words(&self, spans: &Spans, most: usize, previous: (i32, i32)) -> Vec<Vec<u16>> {
        let end = spans.end();
        // the parts' own word is listed already where [most] leaves the last part out
        let best = if most < spans.parts.len() { &end.joined } else { &end.sequences };
        let begin = best.iter().map(|s| &spans.words(spans.parts.len(), s)[0].text);
        let mut seen: HashSet<&Vec<u16>> = HashSet::new();
        let mut listed: Vec<&Vec<u16>> = begin
            .filter(|w| (MIN_LENGTH..=most).contains(&code_point_count(w)) && seen.insert(w))
            .take(BEGUN)
            .collect();
        let runs = (MIN_LENGTH..=most).rev().flat_map(|n| spans.positions[n].fits[0].iter().map(move |f| (n, f)));
        let scorer = self.text_words.scorer();
        let mut rest: Vec<(f32, &Vec<u16>)> = runs
            .map(|(n, f)| (scorer.score(previous.0, previous.1, f.id) + f.extra + LONGER * n as f32, &f.text))
            .collect();
        rest.sort_by(|a, b| java_compare(b.0, a.0));
        listed.extend(rest.into_iter().map(|(_, w)| w).filter(|w| !seen.contains(w)));
        listed.into_iter().cloned().collect()
    }
}
