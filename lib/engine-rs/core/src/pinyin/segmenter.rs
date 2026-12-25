// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::corrections::{Corrections, FULL, Reads, corrected};
use super::graph::{GraphEdges, Kind, Matches, SEPARATOR, SyllableGraph};
use super::keys::{Slip, SlipCost, Slips, Touch, key_neighbours};
use super::latin::{LatinSource, letter_matches, marked};
use super::settings_memo::{SettingsMemo, fuzzy_set};
use super::spelling_index::{SpellingIndex, SyllableMatches};
use super::{Fuzzy, Segmenter, Typed, syllables};
use std::sync::Arc;

const VOWELS: &[u16] = &[b'a' as u16, b'e' as u16, b'i' as u16, b'o' as u16, b'u' as u16, b'v' as u16];

/// The loosest floor that turns no on-target sentence wrong; over -2 `deo` read 得.
pub const SLIP: SlipCost = SlipCost { sigma_dp: 10.0, floor: -1.75, legal: -2.0, fixed: -2.0 };

/// Full pinyin's segmenter (`engine/pinyin/PinyinSegmenter.kt`): per position an edge for every syllable spelt
/// there; with neighbours, syllables spelt with one letter slipped; an initial alone (简拼); syllables still being
/// typed at the end or before a separator; failing all, one unit as typed. With Latin words, their letters also
/// get [Kind::Letter] edges.
pub struct PinyinSegmenter<'l> {
    index: Arc<SpellingIndex>,
    latin: Vec<&'l dyn LatinSource>,
    slip_cost: SlipCost,
    corrections: Corrections,
    initials_alone: bool,
}

impl Default for PinyinSegmenter<'_> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'l> PinyinSegmenter<'l> {
    /// `PinyinSegmenter()`: typos read (zhagn as zhang).
    pub fn new() -> Self {
        Self::with(&[], true, false)
    }

    pub fn with_typos(typos: bool) -> Self {
        Self::with(&[], typos, false)
    }

    pub fn with(fuzzy: &[Fuzzy], typos: bool, neighbours: bool) -> Self {
        static MADE: SettingsMemo<(Vec<Fuzzy>, bool, bool), SpellingIndex> = SettingsMemo::new(SpellingIndex::MEMO);
        let key = (fuzzy_set(fuzzy), typos, neighbours);
        PinyinSegmenter {
            index: MADE.get(key, || SpellingIndex::new(fuzzy, typos, neighbours)),
            latin: Vec::new(),
            slip_cost: SLIP,
            corrections: Corrections::default(),
            initials_alone: true,
        }
    }

    /// Latin words found typed also read as their letters: the dictionary's, the user's.
    pub fn with_latin(mut self, latin: Vec<&'l dyn LatinSource>) -> Self {
        self.latin = latin;
        self
    }

    /// 简拼 off ([Segmenter::initials_alone]).
    pub fn with_initials_alone(mut self, on: bool) -> Self {
        self.initials_alone = on;
        self
    }

    pub fn with_slip_cost(mut self, cost: SlipCost) -> Self {
        self.slip_cost = cost;
        self
    }

    /// Keys pressed twice, left out or swapped read too.
    pub fn with_corrections(mut self, corrections: Corrections) -> Self {
        self.corrections = corrections;
        self
    }

    pub fn index(&self) -> &SpellingIndex {
        &self.index
    }

    fn corrected(&self, input: &[u16], at: usize, typed: &Typed, edges: &mut GraphEdges) {
        let index = &self.index;
        let exact = |keys: &[u16]| {
            let step = |node, c: &u16| Some(index.child(node, u8::try_from(*c).ok()?)).filter(|&n| n >= 0);
            let m = index.of(index.matches(keys.iter().try_fold(SpellingIndex::ROOT, step)?));
            m.any_whole().then_some(m)
        };
        let letter = |c: u16| (b'a' as u16..=b'z' as u16).contains(&c);
        let alone = |c: u16| b"aeo".iter().any(|&v| u16::from(v) == c);
        let reads = Reads {
            on: self.corrections,
            costs: FULL,
            key: &letter,
            exact: &exact,
            short: &|keys| index.short().get(keys),
            alone: &alone,
            pairs: false,
        };
        corrected(input, at, typed, &reads, edges);
    }

    fn read(&self, input: &[u16], typed: &Typed) -> SyllableGraph {
        // read as slips, 简拼 turns into anything: 我喜欢你 into 网讯
        let slips = input.iter().any(|c| VOWELS.contains(c));
        let letters = if self.latin.is_empty() { None } else { marked(input, &self.latin) };
        GraphEdges::build(input, &self.index.arena, true, self.initials_alone, |at, edges| {
            self.walk(input, at, edges, slips, typed.touches);
            if slips {
                self.corrected(input, at, typed, edges);
            }
            if let Some(l) = &letters
                && l[at]
            {
                edges.add(at, 1, Kind::Letter, Matches::Static(letter_matches(input[at])));
            }
        })
    }

    fn walk(&self, input: &[u16], at: usize, edges: &mut GraphEdges, slips: bool, touches: Option<&[Option<Touch>]>) {
        let index = &self.index;
        let mut node = SpellingIndex::ROOT;
        let mut longest_syllable = 0;
        let mut initial = 0;
        let mut initial_matches = 0u32;
        let mut shorter = 0u32;
        let mut shorter_length = 0;
        let mut length = 0;
        while at + length < input.len() {
            let c = input[at + length];
            node = if c < 0x80 { index.child(node, c as u8) } else { -1 };
            if node < 0 {
                break;
            }
            length += 1;
            let full = index.matches(node);
            if full != 0 {
                edges.add(at, length, Kind::Syllable, Matches::Shared(full));
                longest_syllable = length;
            }
            let alone = index.initial(node);
            let more = index.extensions(node);
            // no syllable for the rules below: an initial's reading goes beside a slip; nor where the text may
            // still become one (`zho` toward zhong is no zhi)
            if slips && !self.growing(input, at + length, node, alone != 0 || more != 0) {
                let slip = index.slip(node);
                if slip != 0 {
                    self.slipped(input, at, length, index.of(slip), full, touches, edges);
                }
            }
            if alone != 0 {
                shorter = initial_matches;
                shorter_length = initial;
                initial = length;
                initial_matches = alone;
            } else if more != 0 && may_go_on(input, at + length, full == 0) {
                let kind = if full != 0 && index.of(full).any_whole() { Kind::Extended } else { Kind::Partial };
                edges.add(at, length, kind, Matches::Shared(more));
            }
        }
        if initial_matches != 0 && (longest_syllable <= initial || before_consonant(input, at, initial)) {
            edges.add(at, initial, Kind::Initial, Matches::Shared(initial_matches));
            if shorter != 0 && longest_syllable <= initial && !starts_syllable(input, at + initial) {
                edges.add(at, shorter_length, Kind::Initial, Matches::Shared(shorter));
            }
        }
    }

    /// Adds an edge of [m]'s syllables the keys at [at] spell with one slipped that [full] lacks, priced by tap
    /// place; without a place, only QWERTY neighbours of keys that spell nothing.
    #[allow(clippy::too_many_arguments)]
    fn slipped(
        &self,
        input: &[u16],
        at: usize,
        length: usize,
        m: &SyllableMatches,
        full: u32,
        touches: Option<&[Option<Touch>]>,
        edges: &mut GraphEdges,
    ) {
        let full = (full != 0).then(|| self.index.of(full));
        let legal = full.is_some() || !(at..at + length).any(|i| VOWELS.contains(&input[i]));
        let mut out = SyllableMatches::default();
        let mut slips = Slips::default();
        for i in 0..m.len() {
            let s = m.syllables[i];
            if full.is_some_and(|f| f.index_of(s) >= 0)
                || !self.slip(input, at, length, syllables().spelling(s).as_bytes(), legal, touches, &mut slips)
            {
                continue;
            }
            out.syllables.push(s);
            out.flags.push(m.flags[i]);
        }
        if out.is_empty() {
            return;
        }
        edges.add_with(at, length, Kind::Syllable, Matches::Own(out), None, Some(slips));
    }

    // the likeliest slip of the keys at [at] onto [spelling], added to [slips]; false if none
    #[allow(clippy::too_many_arguments)]
    fn slip(
        &self,
        input: &[u16],
        at: usize,
        length: usize,
        spelling: &[u8],
        legal: bool,
        touches: Option<&[Option<Touch>]>,
        slips: &mut Slips,
    ) -> bool {
        let mut best = f32::NAN;
        let mut best_at = 0;
        let mut best_meant = 0u16;
        // lüe is spelt lve and lue alike
        let ways: &[bool] = if spelling.ends_with(b"ve") { &[false, true] } else { &[false] };
        for &ue in ways {
            let Some(k) = one_off(input, at, length, spelling, ue) else { continue };
            let meant = if ue && k == length - 2 { b'u' as u16 } else { spelling[k] as u16 };
            let touch = touches.and_then(|t| t.get(at + k)).and_then(Option::as_ref);
            let c = match touch {
                Some(t) => t.near(meant).map_or(f32::NAN, |n| self.slip_cost.of(t, n, legal)),
                None if legal || !key_neighbours(input[at + k]).contains(&(meant as u8)) => f32::NAN,
                None => self.slip_cost.fixed,
            };
            if !c.is_nan() && (best.is_nan() || c > best) {
                best = c;
                best_at = k;
                best_meant = meant;
            }
        }
        if !best.is_nan() {
            slips.add(best, best_at, Slip::Key(best_meant));
        }
        !best.is_nan()
    }

    fn growing(&self, input: &[u16], end: usize, node: i32, spells: bool) -> bool {
        if !spells {
            return false;
        }
        if may_go_on(input, end, true) {
            return true;
        }
        let c = input[end];
        let next = if c < 0x80 { self.index.child(node, c as u8) } else { -1 };
        next >= 0
            && (self.index.matches(next) != 0 || self.index.initial(next) != 0 || self.index.extensions(next) != 0)
    }
}

impl Segmenter for PinyinSegmenter<'_> {
    fn segment_typed(&self, input: &[u16], typed: &Typed) -> SyllableGraph {
        self.read(input, typed)
    }

    fn initials_alone(&self) -> bool {
        self.initials_alone
    }
}

/// The one place where the keys at [at] differ from [spelling] (ve as ue where [ue]); None if none or more.
fn one_off(input: &[u16], at: usize, length: usize, spelling: &[u8], ue: bool) -> Option<usize> {
    if spelling.len() != length {
        return None;
    }
    let mut diff = None;
    for k in 0..length {
        let want = if ue && k == length - 2 { b'u' } else { spelling[k] };
        if input[at + k] == want as u16 {
            continue;
        }
        if diff.is_some() {
            return None;
        }
        diff = Some(k);
    }
    diff
}

/// What precedes a vowel starts a syllable, not an initial alone.
fn starts_syllable(input: &[u16], at: usize) -> bool {
    at < input.len() && VOWELS.contains(&input[at])
}

fn before_consonant(input: &[u16], at: usize, length: usize) -> bool {
    !VOWELS.contains(&input[at]) && !VOWELS.contains(&input[at + length])
}

/// Text ending at [at] may still grow: at the input's end, or before a separator if [unfinished].
fn may_go_on(input: &[u16], at: usize, unfinished: bool) -> bool {
    at == input.len() || unfinished && input[at] == SEPARATOR
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::syllables;

    fn edges(g: &SyllableGraph, at: usize) -> Vec<String> {
        g.edges(at)
            .map(|e| {
                let m = g.matches(e);
                let first = m.syllables.first().map(|&s| syllables().spelling(s)).unwrap_or("-");
                format!("{:?}>{}:{}+{}", g.kind(e), g.to(e), first, m.len().saturating_sub(1))
            })
            .collect()
    }

    // @Uat("PY-179")
    #[test]
    fn without_initials_alone_only_the_last_key_reads_as_one() {
        let on = PinyinSegmenter::new();
        let off = PinyinSegmenter::new().with_initials_alone(false);
        assert!(edges(&on.segment("zhh"), 0).iter().any(|e| e.starts_with("Initial>2")));
        assert!(!edges(&off.segment("zhh"), 0).iter().any(|e| e.starts_with("Initial")));
        // the last syllable begun still reads
        assert!(!edges(&off.segment("nizh"), 2).is_empty());
    }

    #[test]
    fn reads_syllables_initials_and_partials() {
        let s = PinyinSegmenter::new();
        let g = s.segment("xian");
        assert!(edges(&g, 0).iter().any(|e| e.starts_with("Syllable>4:xian")));
        assert!(edges(&g, 0).iter().any(|e| e.starts_with("Syllable>2:xi")));
        assert!(edges(&g, 0).iter().any(|e| e.starts_with("Extended>4")));
        let g = s.segment("zh");
        assert!(edges(&g, 0).iter().any(|e| e.starts_with("Initial>2")));
        let g = s.segment("xi'an");
        assert_eq!(g.to(g.edges(0).start), 3);
        let g = s.segment("i1");
        assert_eq!(edges(&g, 0), ["Raw>1:-+0"]);
        assert_eq!(g.text(0, 1), [b'i' as u16]);
    }

    #[test]
    fn reads_slips_onto_neighbours() {
        let s = PinyinSegmenter::with(&[], true, true);
        let g = s.segment("nihap");
        let slipped: Vec<usize> = (0..g.edge_count()).filter(|&e| g.is_slip(e)).collect();
        assert!(slipped.iter().any(|&e| g.from(e) == 2 && g.matches(e).syllables.contains(&syllables().id("hao"))));
        assert!(g.has_slips());
        assert!(!g.without_slips().has_slips());
    }
}
