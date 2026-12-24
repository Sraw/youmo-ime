// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 双拼 on grouped keys (`GroupedShuangpinSegmenter.kt`): the 18 keys and 双拼 on nine keys.

use super::flags::{ABBREV, COMPLETION, FUZZY, NEIGHBOUR};
use super::graph::{GraphEdges, Kind, Matches, SEPARATOR, SyllableGraph};
use super::keyed::Keyed;
use super::keys::{SlipCost, Slips, Touch, pressed_twice};
use super::latin::{LatinSource, letter_syllable, marked_on_keys};
use super::nine_keys::{self, NineKeyLetters};
use super::spelling_index::{SyllableMatches, finals_after, keep_best, split, variants};
use super::t9::{added_chaizi, place_on};
use super::{Fuzzy, Segmenter, ShuangpinScheme, syllables};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn is_lower(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c)
}

/// [code] among the [known] with the fewest flags it is typed with.
fn know(known: &mut Vec<(String, i32)>, code: &str, flags: i32) {
    match known.iter_mut().find(|c| c.0 == code) {
        Some(c) => c.1 = c.1.min(flags),
        None => known.push((code.to_string(), flags)),
    }
}

// how a tap on a layout's own groups weighs a key's letters: nothing until this much farther (dp) from a letter's part of
// the key than the key's middle is, so one who aims at the middle is not misread; then so much (log10) a dp, up to
// [LEAN]
const DEAD_DP: f32 = 21.0;
const LEAN_PER_DP: f32 = 0.3;
const LEAN: f32 = 3.0;
/// Of that on a key slipped to: slight, as a slip lands by its near edge whichever letter was meant.
const SLIPPED: f32 = 0.1;
/// A slip onto a pair that reads as typed: on few keys nearly every slip does, and the usual -2 hides most of them.
const LEGAL: f32 = -1.0;
// a key of a tap told without its size
const KEY_DP: (f32, f32) = (60.0, 56.0);

fn single(syllable: i32) -> SyllableMatches {
    SyllableMatches { syllables: vec![syllable], flags: vec![0] }
}

struct Slip {
    cost: f32,
    at: usize,
    meant: u16,
    flags: i32,
    against: f32,
}

/// One way the scheme types a syllable on two keys: its letters' places on them, and the flags it reads with.
struct Way {
    first: usize,
    second: usize,
    flags: i32,
}

/// How far a tap goes against each letter of its key ([NineKeyLetters::against]); empty where no place weighs them.
type Weighed = Vec<f32>;

/// 双拼 on grouped keys: the scheme's two keys per syllable, each as its group's code, so each edge holds every
/// syllable the groups allow, for the decoder to weigh. Bar-taken syllables are as on the nine keys; a taken
/// initial binds the next key as its final. ü's own key (`jv`) is not read. With neighbours, a pair also reads
/// with one key slipped to an adjacent group, priced by tap place; with abbreviations, a lone key also reads as
/// an initial ([ABBREV]); Latin words typed on the keys get letter edges.
pub struct GroupedShuangpinSegmenter<'l> {
    scheme: &'l ShuangpinScheme,
    letters: NineKeyLetters,
    neighbours: bool,
    slip_cost: SlipCost,
    latin: Vec<&'l dyn LatinSource>,
    arena: Arc<[SyllableMatches]>,
    pairs: HashMap<[u16; 2], u32>,
    leads: HashMap<u16, u32>,
    abbrevs: HashMap<u16, u32>,
    vowels: HashMap<u16, u32>,
    // an initial taken off the bar (zh for 自然码's v): its syllables
    by_initial: HashMap<Vec<u16>, u32>,
    // an initial taken, then its final's key: that initial's syllables the group may end
    with_final: HashMap<Vec<u16>, u32>,
    // fuzzy pairs on: a bar-taken syllable's spelling, or a taken initial, to what it reads
    picked: Option<HashMap<Vec<u16>, u32>>,
    picked_initial: Option<HashMap<Vec<u16>, u32>>,
    // each key's a–z as letter syllables, for Latin words (the nine keys' `;` has none)
    key_letters: HashMap<u16, u32>,
    codes_of: HashMap<i32, Vec<(String, i32)>>,
    // of a set of [pairs], [leads] or [abbrevs], each match's ways
    typed: HashMap<u32, Vec<Vec<Way>>>,
    initials_alone: bool,
    unpaired_slips: bool,
}

impl<'l> GroupedShuangpinSegmenter<'l> {
    pub fn new(scheme: &'l ShuangpinScheme, letters: &NineKeyLetters, fuzzy: &[Fuzzy], abbreviations: bool) -> Self {
        let syl = syllables();
        let mut table: HashMap<Vec<u16>, BTreeMap<i32, i32>> = HashMap::new();
        let mut spelt: Vec<(String, i32, i32)> = Vec::new();
        let mut aliased: Vec<(String, i32, i32, String)> = Vec::new();
        let mut initial_ids: HashMap<String, BTreeMap<i32, i32>> = HashMap::new();
        let mut final_ids: HashMap<Vec<u16>, BTreeMap<i32, i32>> = HashMap::new();
        let mut picked_ids: HashMap<String, BTreeMap<i32, i32>> = HashMap::new();
        let ways = !fuzzy.is_empty();
        let initial_rules: Vec<Fuzzy> = fuzzy.iter().copied().filter(|f| f.on_initial()).collect();
        // a scheme's keys as group codes, each way a letter on several keys is typed; none if one is on no group
        let grouped = |code: &str| letters.typings(&utf16(code));
        // each syllable's codes in letters with their flags, fuzzy ones too, in the order found: what keys_shown picks
        // from, and which letters a tap goes against
        let mut codes_of: HashMap<i32, Vec<(String, i32)>> = HashMap::new();
        let keep = |table: &mut HashMap<Vec<u16>, BTreeMap<i32, i32>>,
                    final_ids: &mut HashMap<Vec<u16>, BTreeMap<i32, i32>>,
                    codes_of: &mut HashMap<i32, Vec<(String, i32)>>,
                    code: &str,
                    id: i32,
                    flags: i32,
                    init: &str| {
            for keys in grouped(code) {
                know(codes_of.entry(id).or_default(), code, flags);
                if !init.is_empty() {
                    let mut k = utf16(init);
                    k.push(keys[1]);
                    keep_best(final_ids.entry(k).or_default(), id, flags);
                }
                keep_best(table.entry(keys).or_default(), id, flags);
            }
        };
        for id in 0..syl.count() as i32 {
            let Some((init, fin)) = split(syl.spelling(id)) else { continue };
            if ways {
                keep_best(picked_ids.entry(format!("{init}{fin}")).or_default(), id, 0);
            }
            if !init.is_empty() {
                keep_best(initial_ids.entry(init.to_string()).or_default(), id, COMPLETION);
            }
            let final_rules: Vec<Fuzzy> =
                fuzzy.iter().copied().filter(|f| !f.on_initial() && f.applies_after(init)).collect();
            for (i, i_flags) in variants(init, &initial_rules) {
                for (f, f_flags) in finals_after(&i, fin, &final_rules) {
                    let flags = i_flags | f_flags;
                    if ways && flags != 0 && syl.id(&format!("{i}{f}")) >= 0 {
                        keep_best(picked_ids.entry(format!("{i}{f}")).or_default(), id, flags);
                    }
                    for code in scheme.codes(&i, &f) {
                        // as on 26 keys: lue for lve only where no other syllable is typed so
                        if f != fin && f_flags == 0 {
                            aliased.push((code, id, flags, i.clone()));
                        } else {
                            keep(&mut table, &mut final_ids, &mut codes_of, &code, id, flags, &i);
                        }
                    }
                    if i.is_empty() && f.len() == 2 {
                        spelt.push((f.clone(), id, flags));
                    }
                }
            }
        }
        // spelt only where the keys type nothing else exactly
        let taken: HashSet<Vec<u16>> =
            table.iter().filter(|(_, m)| m.values().any(|&f| f == 0)).map(|(k, _)| k.clone()).collect();
        for (code, id, flags, i) in &aliased {
            let ways = grouped(code);
            if !ways.is_empty() && ways.iter().all(|k| !taken.contains(k)) {
                keep(&mut table, &mut final_ids, &mut codes_of, code, *id, *flags, i);
            }
        }
        for (code, id, flags) in &spelt {
            for keys in grouped(code) {
                if scheme.lead_vowel || !taken.contains(&keys) {
                    keep_best(table.entry(keys).or_default(), *id, *flags);
                    know(codes_of.entry(*id).or_default(), code, *flags);
                }
            }
        }
        let mut arena = vec![SyllableMatches::default()];
        let mut add = |m: SyllableMatches| {
            arena.push(m);
            (arena.len() - 1) as u32
        };
        let mut typed: HashMap<u32, Vec<Vec<Way>>> = HashMap::new();
        let ways_of = |id: i32, first: u16, second: Option<u16>| -> Vec<Way> {
            let on = |key: u16, c: u16| letters.letters(key).iter().position(|&l| l == c);
            let way = |(code, flags): &(String, i32)| {
                let c = utf16(code);
                let second = second.map_or(Some(0), |k| on(k, c[1]))?;
                Some(Way { first: on(first, c[0])?, second, flags: *flags })
            };
            codes_of[&id].iter().filter_map(way).collect()
        };
        let mut pairs = HashMap::new();
        let mut by_lead: BTreeMap<u16, BTreeMap<i32, i32>> = BTreeMap::new();
        let mut codes: Vec<(&Vec<u16>, &BTreeMap<i32, i32>)> = table.iter().collect();
        codes.sort();
        for (code, m) in codes {
            let pair = add(SyllableMatches::of(m));
            pairs.insert([code[0], code[1]], pair);
            typed.insert(pair, m.keys().map(|&s| ways_of(s, code[0], Some(code[1]))).collect());
            let lead = by_lead.entry(code[0]).or_default();
            for (&s, &f) in m {
                keep_best(lead, s, f | COMPLETION);
            }
        }
        let mut leads = HashMap::new();
        let mut abbrevs = HashMap::new();
        for (key, m) in &by_lead {
            let started = || m.keys().map(|&s| ways_of(s, *key, None)).collect();
            let lead = add(SyllableMatches::of(m));
            leads.insert(*key, lead);
            typed.insert(lead, started());
            if abbreviations {
                let abbrev = add(SyllableMatches::of(m).with(ABBREV));
                abbrevs.insert(*key, abbrev);
                typed.insert(abbrev, started());
            }
        }
        // a layout's own key may hold several of them
        let mut alone: BTreeMap<u16, BTreeMap<i32, i32>> = BTreeMap::new();
        for vowel in ["a", "e", "o"] {
            for key in scheme.final_keys(vowel).chars() {
                if !scheme.types_initial(key) {
                    for k in letters.keys_of(key as u16) {
                        keep_best(alone.entry(k).or_default(), syl.id(vowel), 0);
                    }
                }
            }
        }
        let vowels = alone.iter().map(|(&k, m)| (k, add(SyllableMatches::of(m)))).collect();
        let by_initial = initial_ids.iter().map(|(k, m)| (utf16(k), add(SyllableMatches::of(m)))).collect();
        let with_final = final_ids.iter().map(|(k, m)| (k.clone(), add(SyllableMatches::of(m)))).collect();
        let picked = ways.then(|| picked_ids.iter().map(|(k, m)| (utf16(k), add(SyllableMatches::of(m)))).collect());
        // a taken initial reads its fuzzy partners' syllables too, as with_final does
        let picked_initial = ways.then(|| {
            initial_ids
                .iter()
                .map(|(init, m)| {
                    let mut all = m.clone();
                    for rule in &initial_rules {
                        if let Some(p) = rule.partner(init).and_then(|p| initial_ids.get(p)) {
                            for &s in p.keys() {
                                keep_best(&mut all, s, FUZZY | COMPLETION);
                            }
                        }
                    }
                    (utf16(init), add(SyllableMatches::of(&all)))
                })
                .collect()
        });
        let key_letters = letters
            .codes
            .iter()
            .map(|&code| {
                let mut ls: Vec<u16> = letters.letters(code).iter().copied().filter(|&c| is_lower(c)).collect();
                ls.sort_unstable();
                ls.dedup();
                let m = SyllableMatches {
                    syllables: ls.iter().map(|&c| letter_syllable(c)).collect(),
                    flags: vec![0; ls.len()],
                };
                (code, add(m))
            })
            .collect();
        // the nine keys read no slip past -3, the others none past -5
        let floor = if letters == NineKeyLetters::nine_sp() { -3.0 } else { -5.0 };
        GroupedShuangpinSegmenter {
            scheme,
            letters: letters.clone(),
            neighbours: false,
            slip_cost: SlipCost { floor, legal: LEGAL, ..SlipCost::default() },
            latin: Vec::new(),
            arena: arena.into(),
            pairs,
            leads,
            abbrevs,
            vowels,
            by_initial,
            with_final,
            picked,
            picked_initial,
            key_letters,
            codes_of,
            typed,
            initials_alone: true,
            unpaired_slips: false,
        }
    }

    /// 简拼 off and [unpaired_slips], as on [ShuangpinSegmenter](super::ShuangpinSegmenter); once, after [new].
    pub fn with_initials_alone(mut self, on: bool, unpaired_slips: bool) -> Self {
        self.initials_alone = on;
        self.unpaired_slips = unpaired_slips && !on;
        if !on {
            self.abbrevs.clear();
        }
        self
    }

    /// Pairs also read with one key slipped onto a tapped neighbouring group.
    pub fn with_neighbours(mut self, neighbours: bool) -> Self {
        self.neighbours = neighbours;
        self
    }

    /// Latin words typed on the keys also read as their letters.
    pub fn with_latin(mut self, latin: Vec<&'l dyn LatinSource>) -> Self {
        self.latin = latin;
        self
    }

    /// Whether [final_key] ends a syllable after [lead] (a key code, or a bar-taken initial's letters).
    pub fn ends_syllable(&self, lead: &[u16], final_key: u16) -> bool {
        if lead.len() == 1 && self.letters.is_code(lead[0]) {
            self.pairs.contains_key(&[lead[0], final_key])
        } else {
            let mut k = lead.to_vec();
            k.push(final_key);
            self.with_final.contains_key(&k)
        }
    }

    /// The bar-taken syllable or initial at [at]: its letters up to the separator.
    fn chosen(&self, input: &[u16], at: usize, edges: &mut GraphEdges) {
        let mut end = at;
        while end < input.len() && is_lower(input[end]) {
            end += 1;
        }
        let text = &input[at..end];
        let id = syllables().id(&String::from_utf16_lossy(text));
        if let Some(&m) = self.by_initial.get(text) {
            // a taken initial binds the next key as its final, by group, never a syllable alone; at the end, the
            // initial
            let bound = if input.get(end) == Some(&SEPARATOR) {
                input.get(end + 1).and_then(|&c| {
                    let mut k = text.to_vec();
                    k.push(c);
                    self.with_final.get(&k).copied()
                })
            } else {
                None
            };
            match bound {
                Some(b) => edges.add(at, end + 2 - at, Kind::Syllable, Matches::Shared(b)),
                None => {
                    let m = self.picked_initial.as_ref().and_then(|p| p.get(text)).copied().unwrap_or(m);
                    edges.add(at, end - at, Kind::Initial, Matches::Shared(m));
                }
            }
        } else if id >= 0 {
            match self.picked.as_ref().and_then(|p| p.get(text)) {
                Some(&m) => edges.add(at, end - at, Kind::Syllable, Matches::Shared(m)),
                None => edges.add(at, end - at, Kind::Syllable, Matches::Own(single(id))),
            }
        }
    }

    // how far a tap at [place] on [key], (width, height) dp in size, goes against each of its letters
    fn weighed(&self, key: u16, place: f32, (w, h): (f32, f32), stacked: bool) -> Weighed {
        if place.is_nan() || !self.letters.weighs(key) {
            return Vec::new();
        }
        // a place of one number runs along the letters: down a key a layout stacks
        let size = if stacked && nine_keys::place_y(place).is_nan() { (h, w) } else { (w, h) };
        let middle = self.letters.away(key, nine_keys::place(0.5, 0.5), size);
        let tapped = self.letters.away(key, place, size);
        tapped.iter().zip(&middle).map(|(t, m)| (LEAN_PER_DP * (t - m - DEAD_DP)).clamp(0.0, LEAN)).collect()
    }

    /// How far the taps go against match [i] of [set]: the way they go least against, of those with its fewest flags.
    fn against(&self, set: u32, i: usize, first: &Weighed, second: &Weighed) -> f32 {
        let ways = &self.typed[&set][i];
        let fewest = ways.iter().map(|w| w.flags).min().unwrap_or(0);
        let of = |on: &Weighed, letter: usize| on.get(letter).copied().unwrap_or(0.0);
        let each = ways.iter().filter(|w| w.flags == fewest).map(|w| of(first, w.first) + of(second, w.second));
        each.reduce(f32::min).unwrap_or(0.0)
    }

    fn all_against(&self, set: u32, first: &Weighed, second: &Weighed) -> Option<Box<[f32]>> {
        if first.is_empty() && second.is_empty() {
            return None;
        }
        let out: Box<[f32]> =
            (0..self.arena[set as usize].len()).map(|i| self.against(set, i, first, second)).collect();
        out.iter().any(|&a| a > 0.0).then_some(out)
    }

    fn walk(
        &self,
        input: &[u16],
        at: usize,
        edges: &mut GraphEdges,
        taps: Option<&[f32]>,
        touches: Option<&[Option<Touch>]>,
    ) {
        let key = input[at];
        if !self.letters.is_code(key) {
            return;
        }
        let next = input.get(at + 1).copied().filter(|&n| self.letters.is_code(n));
        let pair = next.and_then(|n| self.pairs.get(&[key, n]).copied());
        let tap = |at: usize| taps.and_then(|t| t.get(at).copied()).unwrap_or(f32::NAN);
        let size = |at: usize| {
            let touch = touches.and_then(|t| t.get(at)).and_then(Option::as_ref);
            touch.map_or((KEY_DP, false), |t| ((t.width_dp, t.height_dp), t.stacked))
        };
        let weighed = |key: u16, at: usize| {
            let (size, stacked) = size(at);
            self.weighed(key, tap(at), size, stacked)
        };
        let first = weighed(key, at);
        let second = next.map_or_else(Vec::new, |n| weighed(n, at + 1));
        if let (Some(t), Some(_)) = (touches.filter(|_| self.neighbours), next) {
            self.slipped(input, at, pair, [tap(at), tap(at + 1)], [&first, &second], t, edges);
        }
        if let Some(twice) = pressed_twice(input, at, touches.filter(|_| self.neighbours), |c| self.letters.is_code(c))
            && let Some(&p) = self.pairs.get(&[key, input[at + 2]])
        {
            let m = self.arena[p as usize].with(NEIGHBOUR);
            let against = self.all_against(p, &first, &weighed(input[at + 2], at + 2));
            let slips = Slips::twice(m.len(), twice - at);
            edges.add_with(at, 3, Kind::Syllable, Matches::Own(m), against, Some(slips));
        }
        if let Some(p) = pair {
            let against = self.all_against(p, &first, &second);
            edges.add_with(at, 2, Kind::Syllable, Matches::Shared(p), against, None);
            if let Some(&a) = self.abbrevs.get(&key) {
                let against = self.all_against(a, &first, &Vec::new());
                edges.add_with(at, 1, Kind::Initial, Matches::Shared(a), against, None);
            }
            return;
        }
        if let Some(&l) = self.leads.get(&key).filter(|_| self.initials_alone || at + 1 == input.len()) {
            let kind = if at + 1 == input.len() { Kind::Partial } else { Kind::Initial };
            edges.add_with(at, 1, kind, Matches::Shared(l), self.all_against(l, &first, &Vec::new()), None);
        }
        if let Some(&v) = self.vowels.get(&key) {
            edges.add(at, 1, Kind::Syllable, Matches::Shared(v));
        }
    }

    /// Adds an edge of the syllables the two keys at [at] make with one slipped to a neighbouring group, those
    /// [pair] lacks, each at its cheapest slip, the key slipped to weighed by where on it the tap lies.
    #[allow(clippy::too_many_arguments)]
    fn slipped(
        &self,
        input: &[u16],
        at: usize,
        pair: Option<u32>,
        taps: [f32; 2],
        weighed: [&Weighed; 2],
        touches: &[Option<Touch>],
        edges: &mut GraphEdges,
    ) {
        let legal = pair.is_some()
            || if self.unpaired_slips {
                self.vowels.contains_key(&input[at])
            } else {
                self.leads.contains_key(&input[at]) && self.leads.contains_key(&input[at + 1])
            };
        let pair = pair.map(|p| &self.arena[p as usize]);
        let mut best: BTreeMap<i32, Slip> = BTreeMap::new();
        for j in 0..2 {
            let Some(touch) = touches.get(at + j).and_then(Option::as_ref) else { continue };
            for near in &touch.near {
                // cost first: a tap mid-key reads none and looks nothing up
                let cost = self.slip_cost.of(touch, near, legal);
                if cost.is_nan() {
                    continue;
                }
                let d = near.char;
                if d == input[at + j] || !self.letters.is_code(d) {
                    continue;
                }
                let k = if j == 0 { [d, input[at + 1]] } else { [input[at], d] };
                let Some(&set) = self.pairs.get(&k) else { continue };
                let m = &self.arena[set as usize];
                // a key that says lean="off" has no place, so none on the neighbour
                let place = if taps[j].is_nan() { f32::NAN } else { place_on(touch, near, taps[j]) };
                let size = (near.nw * touch.width_dp, near.nh * touch.height_dp);
                let onto: Weighed = self.weighed(d, place, size, near.stacked).iter().map(|w| SLIPPED * w).collect();
                let (first, second) = if j == 0 { (&onto, weighed[1]) } else { (weighed[0], &onto) };
                for i in 0..m.len() {
                    let s = m.syllables[i];
                    if pair.is_some_and(|p| p.index_of(s) >= 0) {
                        continue;
                    }
                    let against = self.against(set, i, first, second);
                    if best.get(&s).is_none_or(|old| cost - against > old.cost - old.against) {
                        best.insert(s, Slip { cost, at: j, meant: d, flags: m.flags[i] | NEIGHBOUR, against });
                    }
                }
            }
        }
        if best.is_empty() {
            return;
        }
        let mut slips = Slips::default();
        let mut m = SyllableMatches::default();
        for (&s, slip) in &best {
            slips.add(slip.cost, slip.at, slip.meant);
            m.syllables.push(s);
            m.flags.push(slip.flags);
        }
        let against: Box<[f32]> = best.values().map(|s| s.against).collect();
        let against = against.iter().any(|&a| a > 0.0).then_some(against);
        edges.add_with(at, 2, Kind::Syllable, Matches::Own(m), against, Some(slips));
    }
}

impl Segmenter for GroupedShuangpinSegmenter<'_> {
    fn segment_touched(&self, input: &[u16], taps: Option<&[f32]>, touches: Option<&[Option<Touch>]>) -> SyllableGraph {
        // a bar-chosen syllable (lower case) is no key, so never a word's
        let words = if self.latin.is_empty() { None } else { marked_on_keys(input, &self.letters, &self.latin) };
        GraphEdges::build(input, &self.arena, false, true, |at, edges| {
            if added_chaizi(input, at, edges) {
                return;
            }
            if is_lower(input[at]) {
                self.chosen(input, at, edges);
            } else {
                self.walk(input, at, edges, taps, touches);
                if words.as_ref().is_some_and(|w| w[at]) {
                    if let Some(&m) = self.key_letters.get(&input[at]) {
                        edges.add(at, 1, Kind::Letter, Matches::Shared(m));
                    }
                }
            }
        })
    }

    fn initials_alone(&self) -> bool {
        self.initials_alone
    }

    fn reads(&self, c: u16) -> bool {
        self.letters.is_code(c)
    }

    fn types_letters(&self) -> bool {
        false
    }

    fn spells_full_pinyin(&self) -> bool {
        false
    }

    fn typed_as(&self, syllable: i32) -> Option<String> {
        self.scheme.encode(syllable)
    }

    fn first_key_letters(&self, keys: &[u16], shown: &[u16]) -> Option<usize> {
        self.scheme.first_key_letters(keys, shown)
    }

    fn as_typed(&self, text: &[u16]) -> Vec<u16> {
        self.letters.as_typed(text)
    }
}

impl Keyed for GroupedShuangpinSegmenter<'_> {
    fn letters(&self) -> &NineKeyLetters {
        &self.letters
    }

    fn is_key(&self, c: u16) -> bool {
        self.letters.is_code(c)
    }

    fn initials_of(&self, code: u16) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for &l in self.letters.letters(code) {
            let Some(key) = char::from_u32(l as u32) else { continue };
            for i in self.scheme.initials_on(key) {
                if !out.iter().any(|o| o == i) {
                    out.push(i.to_string());
                }
            }
        }
        out.retain(|i| self.by_initial.contains_key(&utf16(i)));
        out
    }

    fn started(&self, syllable: i32, _keys: usize) -> Vec<u16> {
        let spelling = syllables().spelling(syllable);
        match split(spelling) {
            Some((init, _)) if !init.is_empty() => utf16(init),
            _ => spelling.encode_utf16().take(1).collect(),
        }
    }

    // as a phrase key on 26 keys: an initial as its key, a syllable each way the scheme types it
    fn taken_as(&self, spelling: &str) -> Vec<String> {
        if self.by_initial.contains_key(&utf16(spelling)) {
            return self.scheme.initial_keys(spelling).chars().map(String::from).collect();
        }
        let id = syllables().id(spelling);
        if id < 0 {
            return Vec::new();
        }
        let Some((init, fin)) = split(spelling) else { return Vec::new() };
        let mut out: Vec<String> = Vec::new();
        for c in self.scheme.codes(init, fin).into_iter().chain(self.scheme.encode(id)) {
            if !out.contains(&c) {
                out.push(c);
            }
        }
        out
    }

    // what the code row shows once taken (an initial its taught key), so the bar and the row agree
    fn keys_offered(&self, offered: &[u16]) -> Option<Vec<u16>> {
        if self.by_initial.contains_key(offered) {
            let s = String::from_utf16_lossy(offered);
            return self.scheme.initial_keys(&s).chars().next().map(|c| utf16(&c.to_string()));
        }
        let id = syllables().id(&String::from_utf16_lossy(offered));
        if id >= 0 { self.keys_shown(offered, id) } else { None }
    }

    /// `keysShown`: the scheme's letters that read [syllable] off [text], as many as were pressed.
    fn keys_shown(&self, text: &[u16], syllable: i32) -> Option<Vec<u16>> {
        let codes = self.codes_of.get(&syllable)?;
        let mut taken = 0;
        while taken < text.len() && is_lower(text[taken]) {
            taken += 1;
        }
        let initial = &text[..taken];
        if taken > 0 && !self.by_initial.contains_key(initial) {
            let id = syllables().id(&String::from_utf16_lossy(initial));
            let code = self.scheme.encode(if id >= 0 { id } else { syllable }).unwrap_or_else(|| codes[0].0.clone());
            return Some(utf16(&code));
        }
        // what each place may be: a taken initial's keys, then each key's letters
        let mut places: Vec<Vec<u16>> = Vec::new();
        if !initial.is_empty() {
            places.push(utf16(&self.scheme.initial_keys(&String::from_utf16_lossy(initial))));
        }
        for &c in text.iter().filter(|&&c| self.letters.is_code(c)) {
            places.push(self.letters.letters(c).to_vec());
        }
        let fit =
            |code: &Vec<u16>| (0..places.len()).filter(|&j| j < code.len() && places[j].contains(&code[j])).count();
        // the first of the most fitting, as maxBy
        let mut best: Option<(Vec<u16>, usize)> = None;
        for code in codes.iter().map(|c| utf16(&c.0)) {
            let f = fit(&code);
            if best.as_ref().is_none_or(|(_, b)| f > *b) {
                best = Some((code, f));
            }
        }
        let mut best = best.expect("a code").0;
        best.truncate(places.len());
        Some(best)
    }

    fn ends_syllable_after(&self, lead: &[u16], final_key: u16) -> bool {
        self.ends_syllable(lead, final_key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_read_by_group() {
        let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
        let k = NineKeyLetters::nine_sp();
        let s = GroupedShuangpinSegmenter::new(scheme, k, &[], true);
        // 小鹤 ni hk on the nine keys: 6 4, 4 5
        let typed: Vec<u16> = "nihk".encode_utf16().map(|c| k.key(c)).collect();
        let g = s.segment_touched(&typed, None, None);
        let e = g.edges(0).find(|&e| g.to(e) == 2).expect("a pair");
        assert!(g.matches(e).index_of(syllables().id("ni")) >= 0);
        assert!(s.ends_syllable(&utf16("n"), k.key(b'i' as u16)));
    }

    // 小鹤 on 18 keys, FG Q is no pair (fiu, giu); Q tapped a
    // fifth off its middle reads as WE (fw fei), past the floor (-5) with the cost
    // @Uat("SP-92")
    #[test]
    fn unpaired_groups_read_a_mid_key_slip_too() {
        use crate::pinyin::keys::boxes::{tap, touches_at};
        let scheme = ShuangpinScheme::named("XIAOHE").unwrap();
        let l = NineKeyLetters::g18();
        let row =
            |keys: &str, offset: f32, width: f32| (keys.encode_utf16().map(|c| l.key(c)).collect(), offset, width);
        let board = [
            row("qwryuip", 0.0, 10.0 / 7.0),
            row("asfhjl", 0.0, 10.0 / 6.0),
            row("zxvbm", (10.0 - 5.0 * 10.0 / 7.0) / 2.0, 10.0 / 7.0),
        ];
        let typed: Vec<u16> = "fq".encode_utf16().map(|c| l.key(c)).collect();
        let q = touches_at(2, 1, tap(&board, l.key(b'q' as u16), 0.2, 0.0));
        let reads_fei = |unpaired: bool, alone: bool| {
            let s = GroupedShuangpinSegmenter::new(scheme, l, &[], true)
                .with_neighbours(true)
                .with_initials_alone(alone, unpaired);
            crate::pinyin::shuangpin::tests::slips_of(&s.segment_touched(&typed, None, Some(&q)), 0, 2)
                .contains_key("fei")
        };
        assert!(reads_fei(true, false));
        assert!(!reads_fei(false, false));
        assert!(!reads_fei(true, true));
    }
}
