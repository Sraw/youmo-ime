// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Pinyin or zhuyin typed on grouped keys (`T9Segmenter.kt`, `KeySpelling.kt`): nine-key digits, the 14 and 18
//! keys, custom groups, 注音九键 and 大千.

use super::corrections::{Corrections, Costs, FULL, Reads, Shorts, corrected, one_short};
use super::flags::{COMPLETION, FUZZY, NEIGHBOUR};
use super::graph::{GraphEdges, Kind, Matches, SEPARATOR, SyllableGraph, is_separator};
use super::keyed::{Keyed, pinyin_ways};
use super::keys::{Near, Slip as Read, SlipCost, Slips, Touch};
use super::latin::{LatinSource, letter_matches, letter_syllable, marked_on_keys};
use super::nine_keys::{CHAIZI, NineKeyLetters, place, place_y, unit};
use super::settings_memo::{SettingsMemo, fuzzy_set};
use super::spelling_index::{SpellingIndex, SyllableMatches, finals_after, keep_best, split, variants, z_reads_zh};
use super::zhuyin::{Zhuyin, ZhuyinKeys};
use super::{Fuzzy, Segmenter, Typed, syllables};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, OnceLock};

const MAX_SYLLABLE: usize = 6;
// a letter's index in its group (up to 5): three bits a key, a syllable at most six
const LETTER_BITS: i32 = 3;
const LETTER_MASK: i32 = 7;
const HALF: f32 = 0.5;

// per match: how far its letters go against the tap places
type Against = Option<Box<[f32]>>;

fn utf16(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn is_lower(c: u16) -> bool {
    (b'a' as u16..=b'z' as u16).contains(&c)
}

/// A letter typed as itself, as it stands in the input.
pub fn is_fixed_letter(c: u16) -> bool {
    (b'A' as u16..=b'Z' as u16).contains(&c)
}

/// How the keys spell a syllable: pinyin letters, or zhuyin symbols with tones as codes; syllables, fuzzy rules
/// and bar input stay pinyin's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySpelling {
    Pinyin,
    Bopomofo,
}

const ZHUYIN_INITIALS: [&str; 21] =
    ["b", "p", "m", "f", "d", "t", "n", "l", "g", "k", "h", "j", "q", "x", "zh", "ch", "sh", "r", "z", "c", "s"];

impl KeySpelling {
    pub fn of_keys(letters: &NineKeyLetters) -> Self {
        if letters.is_zhuyin() { KeySpelling::Bopomofo } else { KeySpelling::Pinyin }
    }

    /// None if not spelt so.
    fn of(self, pinyin: &str) -> Option<Vec<u16>> {
        match self {
            KeySpelling::Pinyin => Some(utf16(pinyin)),
            KeySpelling::Bopomofo => Zhuyin::of_spelling(pinyin).map(<[u16]>::to_vec),
        }
    }

    /// None if not spelt so (y, w in zhuyin).
    fn initial(self, pinyin: &str) -> Option<Vec<u16>> {
        match self {
            KeySpelling::Pinyin => Some(utf16(pinyin)),
            // zh as ㄓ: the initial of its syllable with u, which every initial has (zhu ㄓㄨ, ju ㄐㄩ)
            KeySpelling::Bopomofo if ZHUYIN_INITIALS.contains(&pinyin) => {
                Zhuyin::of_spelling(&format!("{pinyin}u")).map(|z| z[..1].to_vec())
            }
            KeySpelling::Bopomofo => None,
        }
    }

    fn of_id(self, id: i32) -> Vec<u16> {
        match self {
            KeySpelling::Bopomofo => Zhuyin::of(id).map_or_else(|| utf16(syllables().spelling(id)), <[u16]>::to_vec),
            KeySpelling::Pinyin => utf16(syllables().spelling(id)),
        }
    }

    fn is_fixed(self, c: u16) -> bool {
        match self {
            KeySpelling::Pinyin => is_fixed_letter(c),
            KeySpelling::Bopomofo => ZhuyinKeys::symbol_of(c).is_some(),
        }
    }

    fn letter_of(self, c: u16) -> u16 {
        match self {
            KeySpelling::Pinyin if is_fixed_letter(c) => c + 32,
            KeySpelling::Pinyin => c,
            KeySpelling::Bopomofo => ZhuyinKeys::symbol_of(c).unwrap_or(c),
        }
    }

    /// None for one [NineKeyLetters::as_typed] shows.
    fn shown(self, c: u16) -> Option<Vec<u16>> {
        match self {
            KeySpelling::Pinyin => None,
            KeySpelling::Bopomofo => ZhuyinKeys::symbol_of(c).map(|s| vec![s]).or_else(|| {
                let t = ZhuyinKeys::tone_of(c);
                (t > 0).then(|| vec![ZhuyinKeys::mark(t)])
            }),
        }
    }

    fn separates(self, c: u16) -> bool {
        match self {
            KeySpelling::Pinyin => c == SEPARATOR,
            KeySpelling::Bopomofo => is_separator(c),
        }
    }

    /// Read though not a key code: a typed symbol or tone; the separator is a key code.
    fn reads_own(self, c: u16) -> bool {
        match self {
            KeySpelling::Pinyin => false,
            KeySpelling::Bopomofo => self.is_fixed(c) || self.separates(c) && c != SEPARATOR,
        }
    }

    /// None to show it as a syllable.
    fn offered_initial(self, offered: &str) -> Option<Vec<u16>> {
        match self {
            KeySpelling::Pinyin => None,
            // m, n and r (ㄇ ㄋ ㄖ) as initials only, never as 呣 嗯 儿's syllables
            KeySpelling::Bopomofo => self.initial(offered),
        }
    }
}

/// Per match of a table's keys, in match order: the spellings typing those keys and the flags each reads with.
struct Ways {
    spelt: Vec<Vec<Vec<u16>>>,
    flags: Vec<Vec<i32>>,
}

/// One keys' reading: its matches, on grouped keyboards each match's letters (LETTER_BITS a key), with fuzzy
/// pairs the spellings typing them.
struct Entry {
    m: u32,
    letters: Option<Box<[i32]>>,
    ways: Option<Ways>,
}

type Spelt = BTreeMap<i32, Vec<(Vec<u16>, i32)>>;

#[derive(Default)]
struct Building {
    ids: HashMap<Vec<u16>, BTreeMap<i32, i32>>,
    choices: HashMap<Vec<u16>, BTreeMap<i32, i32>>,
    spelt: HashMap<Vec<u16>, Spelt>,
}

/// What a segmenter reads the keys by under its fuzzy pairs.
struct Tables {
    short: OnceLock<Shorts>,
    arena: Arc<[SyllableMatches]>,
    whole: HashMap<Vec<u16>, Entry>,
    starts: HashMap<Vec<u16>, Entry>,
    initials: HashMap<Vec<u16>, Entry>,
    // a chosen letter, as an initial: its syllables
    by_initial: HashMap<Vec<u16>, u32>,
    // keys typing a syllable of two+ letters: 啊, 呃, 哦, 呣, 嗯, 儿 alone would keep 简拼 off every 2, 3, 6, 7
    regular: HashSet<Vec<u16>>,
    // fuzzy pairs on: a bar-taken syllable's spelling, or a taken initial, to what it reads
    picked: Option<HashMap<Vec<u16>, u32>>,
    picked_initial: Option<HashMap<Vec<u16>, u32>>,
    // each key's a–z as letter syllables, for Latin words
    key_letters: HashMap<u16, u32>,
    letter_ties: usize,
}

impl Tables {
    fn new(fuzzy: &[Fuzzy], letters: &NineKeyLetters) -> Self {
        let spelling = KeySpelling::of_keys(letters);
        let grouped = letters.is_grouped;
        let ways = !fuzzy.is_empty();
        let mut whole = Building::default();
        let mut starts = Building::default();
        let mut initials = Building::default();
        let mut letter_ids: HashMap<String, BTreeMap<i32, i32>> = HashMap::new();
        let mut picked_ids: HashMap<String, BTreeMap<i32, i32>> = HashMap::new();
        let mut regular = HashSet::new();
        let mut letter_ties = 0;
        // which letter of its key each of [typed] is
        let choice_of = |keys: &[u16], typed: &[u16]| -> i32 {
            let mut choice = 0;
            for k in 0..keys.len() {
                let at = letters.letters(keys[k]).iter().position(|&c| c == typed[k]).map_or(0, |i| i.min(7) as i32);
                choice |= at << (LETTER_BITS * k as i32);
            }
            choice
        };
        // keepBest, plus on grouped keyboards the kept spelling's letters, and with fuzzy pairs every spelling
        let mut keep = |b: &mut Building, keys: Vec<u16>, id: i32, flags: i32, typed: &[u16]| {
            let into = b.ids.entry(keys.clone()).or_default();
            let old = into.get(&id).copied();
            keep_best(into, id, flags);
            if ways {
                let s = b.spelt.entry(keys.clone()).or_default().entry(id).or_default();
                match s.iter_mut().find(|(t, _)| t == typed) {
                    Some((_, f)) => *f = (*f).min(flags),
                    None => s.push((typed.to_vec(), flags)),
                }
            }
            if !grouped {
                return;
            }
            let choice = choice_of(&keys, typed);
            let kept = b.choices.entry(keys).or_default();
            match old {
                Some(o) if flags >= o => {
                    if flags == o && kept.get(&id) != Some(&choice) {
                        letter_ties += 1;
                    }
                }
                _ => {
                    kept.insert(id, choice);
                }
            }
        };
        let syl = syllables();
        let initial_rules: Vec<Fuzzy> = fuzzy.iter().copied().filter(|f| f.on_initial()).collect();
        for id in 0..syl.count() as i32 {
            let sp = syl.spelling(id);
            if sp.as_bytes()[0].is_ascii_uppercase() {
                continue;
            }
            let parts = split(sp);
            let spellings: Vec<(String, i32)> = match parts {
                None => vec![(sp.to_string(), 0)],
                Some((init, fin)) => {
                    let final_rules: Vec<Fuzzy> =
                        fuzzy.iter().copied().filter(|f| !f.on_initial() && f.applies_after(init)).collect();
                    if !init.is_empty() {
                        keep_best(letter_ids.entry(init.to_string()).or_default(), id, COMPLETION);
                    }
                    let mut out = Vec::new();
                    for (i, i_flags) in variants(init, &initial_rules) {
                        if !i.is_empty() {
                            if let Some(spelt) = spelling.initial(&i) {
                                for keys in letters.typings(&spelt) {
                                    keep(&mut initials, keys, id, i_flags | COMPLETION, &spelt);
                                }
                                // as an initial, z also stands for zh (zg 中国), but s not on a key that types a too (the
                                // 14 keys' as): 对啊心疼 would read 对手心疼
                                if let [z, 0x68] = spelt[..] {
                                    let a =
                                        if z == u16::from(b's') { letters.typings(&[u16::from(b'a')]) } else { vec![] };
                                    for keys in letters.typings(&[z]).into_iter().filter(|k| !a.contains(k)) {
                                        keep(&mut initials, keys, id, i_flags | COMPLETION, &[z]);
                                    }
                                }
                            }
                        }
                        // with no initial the final is the syllable: ou's partner u is none, as in 双拼
                        for (f, f_flags) in finals_after(&i, fin, &final_rules) {
                            out.push((format!("{i}{f}"), i_flags | f_flags));
                        }
                    }
                    out
                }
            };
            if ways {
                keep_best(picked_ids.entry(sp.to_string()).or_default(), id, 0);
                for (s, flags) in &spellings {
                    if *flags != 0 && syl.id(s) >= 0 {
                        keep_best(picked_ids.entry(s.clone()).or_default(), id, *flags);
                    }
                }
            }
            for (s, flags) in &spellings {
                // üe is typed ue too (略 lue): u and v may be on different keys
                let typed: Vec<Vec<u16>> = if spelling != KeySpelling::Pinyin {
                    spelling.of(s).into_iter().collect()
                } else if s.contains("ve") {
                    vec![utf16(s), utf16(&s.replace("ve", "ue"))]
                } else {
                    vec![utf16(s)]
                };
                let mut seen = HashSet::new();
                for t in &typed {
                    for keys in letters.typings(t) {
                        if !seen.insert(keys.clone()) {
                            continue;
                        }
                        if parts.is_some() && t.len() > 1 {
                            regular.insert(keys.clone());
                        }
                        for n in 1..keys.len() {
                            keep(&mut starts, keys[..n].to_vec(), id, flags | COMPLETION, t);
                        }
                        keep(&mut whole, keys, id, *flags, t);
                    }
                }
            }
        }
        let mut arena = vec![SyllableMatches::default()];
        let mut add = |m: SyllableMatches| {
            arena.push(m);
            (arena.len() - 1) as u32
        };
        fn entries(b: Building, add: &mut dyn FnMut(SyllableMatches) -> u32) -> HashMap<Vec<u16>, Entry> {
            let Building { ids, mut choices, mut spelt } = b;
            ids.into_iter()
                .map(|(k, m)| {
                    let letters = choices.remove(&k).map(|c| c.into_values().collect());
                    let ways = spelt.remove(&k).map(|s| Ways {
                        spelt: s.values().map(|w| w.iter().map(|(t, _)| t.clone()).collect()).collect(),
                        flags: s.values().map(|w| w.iter().map(|&(_, f)| f).collect()).collect(),
                    });
                    (k, Entry { m: add(SyllableMatches::of(&m)), letters, ways })
                })
                .collect()
        }
        let whole = entries(whole, &mut add);
        let starts = entries(starts, &mut add);
        let initials = entries(initials, &mut add);
        // zhuyin's ㄗ is no part of ㄓ
        if spelling == KeySpelling::Pinyin {
            z_reads_zh(&mut letter_ids);
        }
        let by_initial = letter_ids.iter().map(|(k, m)| (utf16(k), add(SyllableMatches::of(m)))).collect();
        let picked = ways.then(|| picked_ids.iter().map(|(k, m)| (utf16(k), add(SyllableMatches::of(m)))).collect());
        // a taken initial reads its fuzzy partners' syllables too
        let picked_initial = ways.then(|| {
            letter_ids
                .iter()
                .map(|(init, m)| {
                    let mut all = m.clone();
                    for rule in &initial_rules {
                        if let Some(p) = rule.partner(init).and_then(|p| letter_ids.get(p)) {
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
        Tables {
            short: OnceLock::new(),
            arena: arena.into(),
            whole,
            starts,
            initials,
            by_initial,
            regular,
            picked,
            picked_initial,
            key_letters,
            letter_ties,
        }
    }
}

/// What an edge reads: one of the tables' sets, or those of them that fit letters typed as themselves.
enum Fit {
    Same(u32),
    Own(SyllableMatches),
}

// a slip candidate: the tap, the key, its illegal cost
struct Passing<'t> {
    touch: &'t Touch,
    near: &'t Near,
    cost: f32,
}

struct Slip<'t> {
    cost: f32,
    at: usize,
    meant: u16,
    flags: i32,
    touch: &'t Touch,
    near: &'t Near,
}

/// Cuts pinyin typed on grouped keys into a [SyllableGraph]: each key stands for its letters, so `64426` is
/// ni'hao, mi'gao and more, all left for the decoder. Per key run: every syllable typed there (with fuzzy
/// partners); at the end or before a separator, every syllable it may become; before another key, initials
/// (简拼) where no longer syllable is read. A letter typed as itself (upper case; a zhuyin symbol) keeps only
/// syllables spelt with it there; a bar-chosen syllable is in the input as its letters. On grouped keyboards a
/// tap place is weighed per syllable; with neighbours, whole syllables with one key slipped are read too.
pub struct T9Segmenter<'l> {
    tables: Arc<Tables>,
    letters: NineKeyLetters,
    spelling: KeySpelling,
    abbreviations: bool,
    slips: bool,
    slip_cost: SlipCost,
    corrections: Corrections,
    costs: Costs,
    latin: Vec<&'l dyn LatinSource>,
    initials_alone: bool,
}

impl<'l> T9Segmenter<'l> {
    pub fn new(fuzzy: &[Fuzzy], abbreviations: bool, letters: &NineKeyLetters, neighbours: bool) -> Self {
        // slip floors per keyboard: nine-key digits -3 (lower costs too much time on a phone); the rest the loosest
        // that turns no on-target sentence wrong: 注音九键 -2, 大千 -1.75, 14 keys -6, 18 keys and custom -4
        let floor = if letters == ZhuyinKeys::nine() {
            Some(-2.0)
        } else if letters == ZhuyinKeys::dachen() {
            Some(-1.75)
        } else if letters == NineKeyLetters::g14() {
            Some(-6.0)
        } else if letters.is_grouped {
            None
        } else {
            Some(-3.0)
        };
        let mut slip_cost = SlipCost::default();
        if let Some(f) = floor {
            slip_cost.floor = f;
        }
        T9Segmenter {
            tables: {
                static MADE: SettingsMemo<(Vec<Fuzzy>, NineKeyLetters), Tables> =
                    SettingsMemo::new(SpellingIndex::MEMO);
                MADE.get((fuzzy_set(fuzzy), letters.clone()), || Tables::new(fuzzy, letters))
            },
            letters: letters.clone(),
            spelling: KeySpelling::of_keys(letters),
            abbreviations,
            slips: neighbours,
            slip_cost,
            corrections: Corrections::default(),
            // -4 turned a clean sentence or two wrong with the sentence model
            costs: if letters == NineKeyLetters::g14() {
                Costs { twice: -4.5, missed: -4.5, ..FULL }
            } else if letters == ZhuyinKeys::nine() {
                Costs { missed: -4.5, ..FULL }
            } else if letters.is_grouped {
                FULL
            } else {
                Costs { twice: -4.5, ..FULL }
            },
            latin: Vec::new(),
            initials_alone: true,
        }
    }

    /// Keys pressed twice, left out or swapped read too.
    pub fn with_corrections(mut self, corrections: Corrections) -> Self {
        self.corrections = corrections;
        self
    }

    /// 简拼 off: no initial alone short of the end.
    pub fn with_initials_alone(mut self, on: bool) -> Self {
        self.initials_alone = on;
        self
    }

    /// Latin words typed on the keys get letter edges (pinyin only).
    pub fn with_latin(mut self, latin: Vec<&'l dyn LatinSource>) -> Self {
        self.latin = latin;
        self
    }

    /// Ties of two spellings with the same keys and flags but different letters: should be 0, else tap places
    /// weigh by read order.
    pub fn letter_ties(&self) -> usize {
        self.tables.letter_ties
    }

    pub fn is_key(&self, c: u16) -> bool {
        self.letters.is_code(c) || self.spelling.is_fixed(c)
    }

    fn arena(&self, i: u32) -> &SyllableMatches {
        &self.tables.arena[i as usize]
    }

    fn fit<'a>(&'a self, fit: &'a Fit) -> &'a SyllableMatches {
        match fit {
            Fit::Same(i) => self.arena(*i),
            Fit::Own(m) => m,
        }
    }

    fn matches(fit: Fit) -> Matches {
        match fit {
            Fit::Same(i) => Matches::Shared(i),
            Fit::Own(m) => Matches::Own(m),
        }
    }

    // a letter typed as itself as any key typing it: every way to type a syllable is indexed
    fn keys_of(&self, typed: &[u16]) -> Vec<u16> {
        typed
            .iter()
            .map(|&c| {
                if self.letters.is_code(c) {
                    c
                } else {
                    let l = self.spelling.letter_of(c);
                    self.letters.keys_of(l).first().copied().unwrap_or(l)
                }
            })
            .collect()
    }

    // the input's end, or a syllable's end the user marked (separator or tone)
    fn ends_at(&self, input: &[u16], at: usize) -> bool {
        at == input.len() || self.spelling.separates(input[at])
    }

    // üe is spelt lve here and typed lue as well (略, 虐)
    fn spells(spelling: &[u16], k: usize, c: u16) -> bool {
        spelling.get(k) == Some(&c)
            || c == b'u' as u16
                && spelling.get(k) == Some(&(b'v' as u16))
                && spelling.get(k + 1) == Some(&(b'e' as u16))
    }

    // each letter of [typed] typed as itself where [spelt] has it
    fn fits(&self, spelt: &[u16], typed: &[u16]) -> bool {
        typed
            .iter()
            .enumerate()
            .all(|(k, &c)| !self.spelling.is_fixed(c) || Self::spells(spelt, k, self.spelling.letter_of(c)))
    }

    /// Those of [entry]'s matches with each letter typed as itself in place; None if none. With ways, by the
    /// spellings that typed the keys, each at the fewest flags of those that fit.
    fn fitting(&self, entry: &Entry, typed: &[u16]) -> Option<Fit> {
        if !typed.iter().any(|&c| self.spelling.is_fixed(c)) {
            return Some(Fit::Same(entry.m));
        }
        let matches = self.arena(entry.m);
        let mut out = SyllableMatches::default();
        match &entry.ways {
            Some(ways) => {
                for i in 0..matches.len() {
                    let mut best = -1;
                    for (w, spelt) in ways.spelt[i].iter().enumerate() {
                        let f = ways.flags[i][w];
                        if (best < 0 || f < best) && self.fits(spelt, typed) {
                            best = f;
                        }
                    }
                    if best >= 0 {
                        out.syllables.push(matches.syllables[i]);
                        out.flags.push(best);
                    }
                }
            }
            None => {
                for i in 0..matches.len() {
                    let spelt = self.spelling.of_id(matches.syllables[i]);
                    if self.fits(&spelt, typed) {
                        out.syllables.push(matches.syllables[i]);
                        out.flags.push(matches.flags[i]);
                    }
                }
            }
        }
        (!out.is_empty()).then_some(Fit::Own(out))
    }

    fn is_regular(&self, keys: &[u16], full: Option<&Fit>) -> bool {
        let Some(full) = full else { return false };
        if !self.tables.regular.contains(keys) {
            return false;
        }
        match full {
            Fit::Same(_) => true,
            // as regular: initial plus final, or a final alone, of two+ letters
            Fit::Own(m) => m.syllables.iter().any(|&s| {
                let sp = syllables().spelling(s);
                sp.len() > 1 && split(sp).is_some()
            }),
        }
    }

    /// Per match of [m], how far its letters go against [typed]'s tap places from [at]; None when no two-letter
    /// key has a place.
    fn against(
        &self,
        m: &SyllableMatches,
        entry: &Entry,
        typed: &[u16],
        at: usize,
        taps: &[f32],
    ) -> Option<Box<[f32]>> {
        let choices = entry.letters.as_ref()?;
        let all = self.arena(entry.m);
        let mut any = false;
        let out: Box<[f32]> = (0..m.len())
            .map(|i| {
                let choice = choices[all.index_of(m.syllables[i]) as usize];
                let mut sum = 0f32;
                for (k, &c) in typed.iter().enumerate() {
                    let tap = taps.get(at + k).copied().unwrap_or(f32::NAN);
                    // a letter typed as itself, or a one-letter key: nothing to weigh
                    if tap.is_nan() || !self.letters.is_code(c) || !self.letters.weighs(c) {
                        continue;
                    }
                    let index = (choice >> (LETTER_BITS * k as i32)) & LETTER_MASK;
                    sum += self.letters.against(c, index as usize, tap);
                }
                if sum > 0.0 {
                    any = true;
                }
                sum
            })
            .collect();
        any.then_some(out)
    }

    /// The bar-chosen syllable or initial at [at]: its letters up to the separator.
    fn chosen(&self, input: &[u16], at: usize, edges: &mut GraphEdges) {
        let mut end = at;
        while end < input.len() && is_lower(input[end]) {
            end += 1;
        }
        let text = &input[at..end];
        let t = &self.tables;
        let text_s = String::from_utf16_lossy(text);
        let id = syllables().id(&text_s);
        if text.len() == 1 && t.by_initial.contains_key(text) {
            // a letter is taken as the initial it is offered as: m for ma, mi …, not 呣
            let m = t.picked_initial.as_ref().and_then(|p| p.get(text)).copied().unwrap_or(t.by_initial[text]);
            edges.add(at, 1, Kind::Initial, Matches::Shared(m));
        } else if id >= 0 {
            match t.picked.as_ref().and_then(|p| p.get(text)) {
                Some(&m) => edges.add(at, end - at, Kind::Syllable, Matches::Shared(m)),
                None => edges.add(
                    at,
                    end - at,
                    Kind::Syllable,
                    Matches::Own(SyllableMatches { syllables: vec![id], flags: vec![0] }),
                ),
            }
        }
    }

    fn walk(&self, input: &[u16], at: usize, edges: &mut GraphEdges, taps: Option<&[f32]>) {
        let mut longest = 0;
        let mut length = 0;
        let mut initial_edges: Vec<(usize, Fit, Against)> = Vec::new();
        while at + length < input.len() && self.is_key(input[at + length]) && length < MAX_SYLLABLE {
            length += 1;
            let typed = &input[at..at + length];
            let keys = self.keys_of(typed);
            if self.read(input, at, typed, &keys, edges, taps) {
                longest = length;
            }
            if let Some(e) = self.tables.initials.get(&keys) {
                if let Some(fit) = self.fitting(e, typed) {
                    let against = taps.and_then(|t| self.against(self.fit(&fit), e, typed, at, t));
                    initial_edges.push((length, fit, against));
                }
            }
            // no syllable goes on from here: nor from a longer one
            if !self.tables.starts.contains_key(&keys) {
                break;
            }
        }
        // 简拼 off: none, each short of the end
        if !self.initials_alone {
            return;
        }
        for (n, fit, against) in initial_edges {
            // at the end a syllable's start is read already, as partial
            if self.ends_at(input, at + n) {
                continue;
            }
            if longest == 0 || self.abbreviations && longest <= n {
                edges.add_with(at, n, Kind::Initial, Self::matches(fit), against, None);
            }
        }
    }

    // adds what [typed] (keys [keys] from [at]) is, whole or started; returns whether a regular one is whole
    fn read(
        &self,
        input: &[u16],
        at: usize,
        typed: &[u16],
        keys: &[u16],
        edges: &mut GraphEdges,
        taps: Option<&[f32]>,
    ) -> bool {
        let t = &self.tables;
        let whole = t.whole.get(keys);
        let full = whole.and_then(|e| self.fitting(e, typed));
        let regular = self.is_regular(keys, full.as_ref());
        let has_full = full.is_some();
        if let (Some(fit), Some(e)) = (full, whole) {
            let against = taps.and_then(|tp| self.against(self.fit(&fit), e, typed, at, tp));
            edges.add_with(at, typed.len(), Kind::Syllable, Self::matches(fit), against, None);
        }
        if self.ends_at(input, at + typed.len()) {
            if let Some(e) = t.starts.get(keys) {
                if let Some(fit) = self.fitting(e, typed) {
                    let against = taps.and_then(|tp| self.against(self.fit(&fit), e, typed, at, tp));
                    let kind = if has_full { Kind::Extended } else { Kind::Partial };
                    edges.add_with(at, typed.len(), kind, Self::matches(fit), against, None);
                }
            }
        }
        regular
    }

    /// Each key's slip candidates above the floor; None when none anywhere, so on-target typing reads no slips.
    fn passing<'t>(&self, input: &[u16], touches: &'t [Option<Touch>]) -> Option<Vec<Option<Vec<Passing<'t>>>>> {
        let mut out: Option<Vec<Option<Vec<Passing<'t>>>>> = None;
        for i in 0..input.len() {
            let Some(Some(touch)) = touches.get(i) else { continue };
            if !self.letters.is_code(input[i]) {
                continue;
            }
            let mut here: Option<Vec<Passing>> = None;
            for near in &touch.near {
                let cost =
                    if self.reads_as(input[i], near.char) { self.slip_cost.of(touch, near, false) } else { f32::NAN };
                if !cost.is_nan() {
                    here.get_or_insert_with(Vec::new).push(Passing { touch, near, cost });
                }
            }
            if let Some(h) = here {
                out.get_or_insert_with(|| (0..input.len()).map(|_| None).collect())[i] = Some(h);
            }
        }
        out
    }

    // whether key [typed] may be read as neighbour [d]: another key with letters
    fn reads_as(&self, typed: u16, d: u16) -> bool {
        d != typed && self.letters.is_code(d) && !self.letters.letters(d).is_empty()
    }

    /// Adds, per key run from [at], whole syllables spelt with one key slipped to a neighbour, those spelt as
    /// typed left out, each at its cheapest.
    fn corrected(&self, input: &[u16], at: usize, typed: &Typed, edges: &mut GraphEdges) {
        let t = &self.tables;
        let exact = |keys: &[u16]| t.whole.get(keys).filter(|_| keys.len() > 1).map(|e| &t.arena[e.m as usize]);
        let short = |keys: &[u16]| {
            let all = || {
                let whole = t.whole.iter().filter(|(k, _)| k.len() > 1);
                one_short(whole.map(|(k, e)| (k.clone(), &t.arena[e.m as usize])))
            };
            t.short.get_or_init(all).get(keys)
        };
        let reads = Reads {
            on: self.corrections,
            costs: self.costs,
            key: &|c| self.is_key(c) && !is_fixed_letter(c),
            exact: &exact,
            short: &short,
            alone: &|c| t.whole.contains_key(&[c][..]),
            pairs: false,
        };
        corrected(input, at, typed, &reads, edges);
    }

    fn slipped(
        &self,
        input: &[u16],
        at: usize,
        edges: &mut GraphEdges,
        taps: Option<&[f32]>,
        passing: &[Option<Vec<Passing>>],
    ) {
        let mut length = 0;
        let mut any = false;
        while at + length < input.len() && self.is_key(input[at + length]) && length < MAX_SYLLABLE {
            if passing[at + length].is_some() {
                any = true;
            }
            length += 1;
            if any {
                self.slipped_run(input, at, length, edges, taps, passing);
            }
        }
    }

    fn slipped_run(
        &self,
        input: &[u16],
        at: usize,
        length: usize,
        edges: &mut GraphEdges,
        taps: Option<&[f32]>,
        passing: &[Option<Vec<Passing>>],
    ) {
        let typed = &input[at..at + length];
        let keys = self.keys_of(typed);
        let full = self.tables.whole.get(&keys).and_then(|e| self.fitting(e, typed));
        let full = full.as_ref().map(|f| self.fit(f));
        let mut best: Option<BTreeMap<i32, Slip>> = None;
        for j in 0..length {
            if let Some(list) = &passing[at + j] {
                for p in list {
                    self.slip_onto(typed, &keys, j, p, full, &mut best);
                }
            }
        }
        let Some(found) = best.filter(|b| !b.is_empty()) else { return };
        let mut slips = Slips::default();
        for s in found.values() {
            slips.add(s.cost, s.at, Read::Key(s.meant));
        }
        let m = SyllableMatches {
            syllables: found.keys().copied().collect(),
            flags: found.values().map(|s| s.flags).collect(),
        };
        let found: Vec<&Slip> = found.values().collect();
        let against = taps.and_then(|t| self.slip_against(&m, &found, typed, at, t));
        edges.add_with(at, length, Kind::Syllable, Matches::Own(m), against, Some(slips));
    }

    // [best] plus the syllables [typed] spells with key [j] read as [p]'s, those [full] lacks
    fn slip_onto<'t>(
        &self,
        typed: &[u16],
        keys: &[u16],
        j: usize,
        p: &Passing<'t>,
        full: Option<&SyllableMatches>,
        best: &mut Option<BTreeMap<i32, Slip<'t>>>,
    ) {
        let d = p.near.char;
        let cost = if full.is_some() { self.slip_cost.legal(p.cost) } else { p.cost };
        if cost.is_nan() {
            return;
        }
        let slipped = replaced(keys, j, d);
        let Some(e) = self.tables.whole.get(&slipped) else { return };
        let Some(fit) = self.fitting(e, &replaced(typed, j, d)) else { return };
        let m = self.fit(&fit);
        let out = best.get_or_insert_with(BTreeMap::new);
        for i in 0..m.len() {
            let syllable = m.syllables[i];
            if full.is_some_and(|f| f.index_of(syllable) >= 0) {
                continue;
            }
            let better = out.get(&syllable).is_none_or(|old| cost > old.cost);
            if better {
                out.insert(
                    syllable,
                    Slip { cost, at: j, meant: d, flags: m.flags[i] | NEIGHBOUR, touch: p.touch, near: p.near },
                );
            }
        }
    }

    /// Tap places for [m]'s slips: the key slipped to weighed by where the tap lies on it, in the keyboard's own
    /// place dimensions; a tap without place weighs none.
    fn slip_against(
        &self,
        m: &SyllableMatches,
        found: &[&Slip],
        typed: &[u16],
        at: usize,
        taps: &[f32],
    ) -> Option<Box<[f32]>> {
        let mut any = false;
        let typed_keys = self.keys_of(typed);
        let out: Box<[f32]> = (0..m.len())
            .map(|i| {
                let slip = found[i];
                let keys = replaced(&typed_keys, slip.at, slip.meant);
                let Some(e) = self.tables.whole.get(&keys) else { return 0.0 };
                let Some(choices) = &e.letters else { return 0.0 };
                let all = self.arena(e.m);
                let choice = choices[all.index_of(m.syllables[i]) as usize];
                let mut sum = 0f32;
                for (k, &key) in typed.iter().enumerate() {
                    let tap = taps.get(at + k).copied().unwrap_or(f32::NAN);
                    let code = if k == slip.at { slip.meant } else { key };
                    // a tap without place (NaN) is never weighed, as in against
                    if tap.is_nan() || !self.letters.is_code(code) || !self.letters.weighs(code) {
                        continue;
                    }
                    let place = if k == slip.at { place_on(slip.touch, slip.near, tap) } else { tap };
                    let index = (choice >> (LETTER_BITS * k as i32)) & LETTER_MASK;
                    sum += self.letters.against(code, index as usize, place);
                }
                if sum > 0.0 {
                    any = true;
                }
                sum
            })
            .collect();
        any.then_some(out)
    }

    // a key's letters as letter syllables; a letter typed as itself is that one
    fn letter_edge(&self, c: u16) -> Matches {
        if is_fixed_letter(c) {
            Matches::Static(letter_matches(c + 32))
        } else {
            Matches::Shared(self.tables.key_letters[&c])
        }
    }

    // an initial first, where the spelling shows one
    fn shown_offered(&self, offered: &[u16]) -> Vec<u16> {
        let s = String::from_utf16_lossy(offered);
        if let Some(i) = self.spelling.offered_initial(&s) {
            return i;
        }
        let id = syllables().id(&s);
        if id >= 0 { self.spelling.of_id(id) } else { offered.to_vec() }
    }
}

fn replaced(s: &[u16], k: usize, c: u16) -> Vec<u16> {
    let mut out = s.to_vec();
    out[k] = c;
    out
}

/// Where [touch] lies on neighbour [near], clamped onto it, in [own]'s dimensions; 1-D is along the letters
/// (down for a stacked key).
pub fn place_on(touch: &Touch, near: &Near, own: f32) -> f32 {
    let x = unit((touch.dx - near.nx) / near.nw + HALF);
    let y = unit((touch.dy - near.ny) / near.nh + HALF);
    if place_y(own).is_nan() {
        return if near.stacked { y } else { x };
    }
    place(x, y)
}

const INITIAL_LETTERS: &str = "bcdfghjklmnpqrstwxyz";

impl KeySpelling {
    /// `initialsOf`: initials [code] may start a syllable with.
    fn initials_of(self, letters: &NineKeyLetters, code: u16) -> Vec<String> {
        match self {
            KeySpelling::Pinyin => {
                let ls: Vec<u16> = if is_fixed_letter(code) { vec![code + 32] } else { letters.letters(code).to_vec() };
                ls.iter()
                    .filter(|&&c| INITIAL_LETTERS.encode_utf16().any(|i| i == c))
                    .map(|&c| String::from_utf16_lossy(&[c]))
                    .collect()
            }
            KeySpelling::Bopomofo => {
                let ls: Vec<u16> = match ZhuyinKeys::symbol_of(code) {
                    Some(s) => vec![s],
                    None => letters.letters(code).to_vec(),
                };
                ls.iter().filter_map(|&c| Self::initial_of(c)).map(str::to_string).collect()
            }
        }
    }

    // the pinyin initial a zhuyin symbol stands for, if one
    fn initial_of(symbol: u16) -> Option<&'static str> {
        ZHUYIN_INITIALS.iter().copied().find(|i| KeySpelling::Bopomofo.initial(i).is_some_and(|z| z == [symbol]))
    }

    /// `keyOf`: zhuyin's symbol for an initial.
    fn key_of(self, offered: &str) -> Option<u16> {
        match self {
            KeySpelling::Pinyin => None,
            KeySpelling::Bopomofo => {
                let i = self.initial(offered)?;
                if i.len() == 1 { ZhuyinKeys::symbol_code(i[0]) } else { None }
            }
        }
    }

    /// `phraseWays`.
    fn phrase_ways(self, letters: &NineKeyLetters, c: u16) -> Option<Vec<String>> {
        match self {
            KeySpelling::Pinyin => None,
            KeySpelling::Bopomofo if ZhuyinKeys::tone_of(c) > 0 => Some(Vec::new()),
            KeySpelling::Bopomofo => {
                let symbols: Vec<u16> = match ZhuyinKeys::symbol_of(c) {
                    Some(s) => vec![s],
                    None if letters.is_code(c) => letters.letters(c).to_vec(),
                    None => return None,
                };
                let mut out: Vec<String> = Vec::new();
                for s in symbols {
                    for w in pinyin_ways(s) {
                        if !out.iter().any(|o| o == w) {
                            out.push(w.to_string());
                        }
                    }
                }
                Some(out)
            }
        }
    }
}

impl Keyed for T9Segmenter<'_> {
    fn letters(&self) -> &NineKeyLetters {
        &self.letters
    }

    fn is_key(&self, c: u16) -> bool {
        T9Segmenter::is_key(self, c)
    }

    fn initials_of(&self, code: u16) -> Vec<String> {
        self.spelling.initials_of(&self.letters, code)
    }

    // digits say nothing: as many letters as were typed
    fn started(&self, syllable: i32, keys: usize) -> Vec<u16> {
        let mut s = self.spelling.of_id(syllable);
        s.truncate(keys);
        s
    }

    fn spelt(&self, syllable: i32) -> Vec<u16> {
        self.spelling.of_id(syllable)
    }

    fn shown_offered(&self, offered: &[u16]) -> Vec<u16> {
        T9Segmenter::shown_offered(self, offered)
    }

    fn key_of(&self, offered: &[u16]) -> Option<u16> {
        self.spelling.key_of(&String::from_utf16_lossy(offered))
    }

    fn separates(&self, c: u16) -> bool {
        self.spelling.separates(c)
    }

    fn space_tone(&self) -> Option<u16> {
        (self.letters == *ZhuyinKeys::dachen()).then(|| ZhuyinKeys::tone_code(1))
    }
}

/// 拆字's U at the start, the one edge there (`GraphEdges.addedChaizi`).
pub(crate) fn added_chaizi(input: &[u16], at: usize, edges: &mut GraphEdges) -> bool {
    static U: OnceLock<SyllableMatches> = OnceLock::new();
    if at != 0 || input.first() != Some(&CHAIZI) {
        return false;
    }
    let u = U.get_or_init(|| SyllableMatches { syllables: vec![syllables().id("U")], flags: vec![0] });
    edges.add(0, 1, Kind::Syllable, Matches::Static(u));
    true
}

impl Segmenter for T9Segmenter<'_> {
    fn phrase_ways(&self, c: u16) -> Option<Vec<String>> {
        self.spelling.phrase_ways(&self.letters, c)
    }

    fn segment_typed(&self, input: &[u16], typed: &Typed) -> SyllableGraph {
        let (taps, touches) = (typed.taps, typed.touches);
        let placed = taps.filter(|t| self.letters.is_grouped && t.iter().any(|a| !a.is_nan()));
        let touched = touches.filter(|_| self.slips).and_then(|t| self.passing(input, t));
        // a bar-chosen syllable (lower case) is no key, so never a word's
        let words = if self.latin.is_empty() { None } else { marked_on_keys(input, &self.letters, &self.latin) };
        GraphEdges::build(input, &self.tables.arena, true, true, |at, edges| {
            if added_chaizi(input, at, edges) {
                return;
            }
            if is_lower(input[at]) {
                self.chosen(input, at, edges);
            } else {
                self.walk(input, at, edges, placed);
                self.corrected(input, at, typed, edges);
                if let Some(p) = &touched {
                    self.slipped(input, at, edges, placed, p);
                }
                if words.as_ref().is_some_and(|w| w[at]) {
                    edges.add(at, 1, Kind::Letter, self.letter_edge(input[at]));
                }
            }
        })
    }

    fn initials_alone(&self) -> bool {
        self.initials_alone
    }

    // bar-taken letters are the session's to put in; zhuyin symbols and tones are keys sent as codes
    fn reads(&self, c: u16) -> bool {
        self.letters.is_code(c) && !self.letters.letters(c).is_empty() || self.spelling.reads_own(c)
    }

    fn types_letters(&self) -> bool {
        false
    }

    /// As shown or committed: fixed letters lower case, grouped codes as first letters; in zhuyin, symbols and
    /// tones as themselves and bar syllables in symbols (ㄇㄧ).
    fn as_typed(&self, text: &[u16]) -> Vec<u16> {
        if self.spelling == KeySpelling::Pinyin {
            return self.letters.as_typed(text);
        }
        let mut out = Vec::new();
        let mut at = 0;
        while at < text.len() {
            let c = text[at];
            if is_lower(c) {
                let mut end = at;
                while end < text.len() && is_lower(text[end]) {
                    end += 1;
                }
                out.extend(self.shown_offered(&text[at..end]));
                at = end;
            } else {
                out.extend(self.spelling.shown(c).unwrap_or_else(|| self.letters.as_typed(&[c])));
                at += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u(s: &str) -> Vec<u16> {
        utf16(s)
    }

    #[test]
    fn reads_nine_key_digits() {
        let s = T9Segmenter::new(&[], true, NineKeyLetters::standard(), false);
        assert_eq!(s.letter_ties(), 0);
        let g = s.segment("64426");
        let nihao: Vec<i32> = ["ni", "hao"].iter().map(|x| syllables().id(x)).collect();
        let first = g.edges(0).find(|&e| g.to(e) == 2 && g.kind(e) == Kind::Syllable).expect("64 read");
        assert!(g.matches(first).index_of(nihao[0]) >= 0);
        let second = g.edges(2).find(|&e| g.to(e) == 5 && g.kind(e) == Kind::Syllable).expect("426 read");
        assert!(g.matches(second).index_of(nihao[1]) >= 0);
        assert_eq!(s.as_typed(&u("64'N")), u("64'n"));
    }

    // @Uat("T9-120")
    #[test]
    fn a_chosen_z_c_or_s_reads_its_h_too_as_plainly_as_a_typed_one() {
        let read = |s: &T9Segmenter, typed: &str| -> Vec<(String, i32)> {
            let g = s.segment(typed);
            let e = g.edges(0).find(|&e| g.kind(e) == Kind::Initial).expect("an initial");
            let m = g.matches(e);
            m.syllables.iter().zip(m.flags.iter()).map(|(&x, &f)| (syllables().spelling(x).to_string(), f)).collect()
        };
        for l in [NineKeyLetters::standard(), NineKeyLetters::g14(), NineKeyLetters::g18()] {
            for fuzzy in [&[][..], &[Fuzzy::InIng][..]] {
                let s = T9Segmenter::new(fuzzy, false, l, false);
                for z in ["z", "c", "s"] {
                    let both = read(&s, &format!("{z}'"));
                    assert!(both.iter().all(|(x, f)| x.starts_with(z) && *f == COMPLETION), "{z} {both:?}");
                    for i in ["a", "ha"] {
                        assert!(both.iter().any(|(x, _)| *x == format!("{z}{i}")), "{} {z} {both:?}", l.tag());
                    }
                }
                assert!(read(&s, "l'").iter().all(|(x, _)| x.starts_with('l')));
            }
        }
    }

    // @Uat("PY-179")
    #[test]
    fn without_initials_alone_the_grouped_keys_read_one_only_at_the_end() {
        let codes = |l: &NineKeyLetters, s: &str| l.typings(&u(s)).remove(0);
        let (nine, g14) = (NineKeyLetters::standard(), NineKeyLetters::g14());
        let initials = |g: &SyllableGraph| {
            (0..g.edge_count()).filter(|&e| g.kind(e) == Kind::Initial && g.to(e) < g.end()).count()
        };
        for (l, alone, whole, begun) in [
            // 2 5 spells no syllable: read as initials (北京) only with 简拼 on
            (nine, u("25"), u("64426"), u("6442")),
            (g14, codes(g14, "bj"), codes(g14, "nihao"), codes(g14, "nih")),
        ] {
            let s = |on| T9Segmenter::new(&[], false, l, false).with_initials_alone(on);
            let read = |on, typed: &[u16]| s(on).segment_touched(typed, None, None);
            assert!(initials(&read(true, &alone)) > 0, "{}", l.tag());
            assert_eq!(initials(&read(false, &alone)), 0, "{}", l.tag());
            let whole_read = read(false, &whole);
            assert_eq!(initials(&whole_read), 0);
            assert!((0..whole_read.edge_count()).any(|e| whole_read.to(e) == whole_read.end()));
            let last = read(false, &begun);
            let begins = |e: &usize| matches!(last.kind(*e), Kind::Initial | Kind::Partial | Kind::Extended);
            assert!((0..last.edge_count()).filter(|&e| last.to(e) == last.end()).any(|e| begins(&e)), "{}", l.tag());
        }
    }

    #[test]
    fn fixed_letters_keep_their_syllables() {
        let s = T9Segmenter::new(&[], true, NineKeyLetters::standard(), false);
        let g = s.segment("6I");
        let e = g.edges(0).find(|&e| g.to(e) == 2 && g.kind(e) == Kind::Syllable).expect("6I read");
        let spelt: Vec<&str> = g.matches(e).syllables.iter().map(|&x| syllables().spelling(x)).collect();
        assert!(spelt.iter().all(|x| x.as_bytes()[1] == b'i'), "{spelt:?}");
    }

    #[test]
    fn fourteen_keys_tie_no_letters() {
        for fuzzy in [&[][..], &Fuzzy::ALL[..]] {
            assert_eq!(T9Segmenter::new(fuzzy, true, NineKeyLetters::g14(), false).letter_ties(), 0);
        }
    }
}
