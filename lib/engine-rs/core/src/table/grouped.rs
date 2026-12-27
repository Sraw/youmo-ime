// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A table on keys of several letters: the codes the keys typed may be, those alone that go on to some entry.

use super::dictionary::{MAX_MATCHES, TableDictionary};
use super::merged::{Coded, Item, entry_item};
use super::saved::{ByCode, is_saved};
use super::shared::SharedWords;
use crate::pinyin::NineKeyLetters;
use crate::text::Text;
use std::collections::{BTreeSet, VecDeque};
use std::ops::Range;
use std::rc::Rc;

/// Unfinished words of one length are sorted by frequency this many at a time: a first key leads to thousands.
const SORTED_AT_ONCE: usize = 64;

/// The keys of several letters a table is typed on, each a code of [letters], and how what they may be is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Grouping {
    pub letters: NineKeyLetters,
    /// A tap's place in its key weighs the key's letters.
    pub by_place: bool,
    /// What the sentence model is told a character is worth (log10) beside the frequencies, so that a word of several is
    /// not put behind one; None: it places nothing.
    pub picked_char: Option<f32>,
}

impl Grouping {
    /// The letter of a key with no other, [c] itself for the rest: what `z` alone means depends on it.
    pub(super) fn plain(&self, c: u16) -> u16 {
        match self.letters.letters(c) {
            [one] => *one,
            _ => c,
        }
    }

    /// The keys [code] is typed on.
    pub(super) fn keys_of(&self, code: &[u16]) -> Text {
        code.iter().map(|&c| self.plain(self.letters.key(c))).collect()
    }

    /// [code] by the keys it is typed on, a letter fixed or not alike; one set of codes for the same keys on any keyboard.
    pub(super) fn filed(&self, code: &[u16], wildcard: Option<u16>) -> Text {
        let key =
            |&c: &u16| if Some(c) == wildcard { c } else { self.letters.filed_code(self.plain(self.letters.key(c))) };
        code.iter().map(key).collect()
    }

    // what [key] may be in a code, or ([spelt]) in a pinyin entry's; sorted
    fn read(&self, key: u16, table: &TableDictionary, wildcard: Option<u16>, spelt: bool) -> Text {
        if !self.letters.is_code(key) {
            return if Some(key) == wildcard && !spelt { table.sorted_keys().to_vec() } else { vec![key] };
        }
        let on = self.letters.letters(key).iter().copied();
        let mut read: Text = on.filter(|&c| spelt || table.keys.contains(c) && Some(c) != wildcard).collect();
        read.sort_unstable();
        read
    }
}

/// A code the keys may be, and the table's entries under it.
#[derive(Clone, Debug)]
pub(super) struct Live {
    pub code: Text,
    pub range: Range<usize>,
}

/// What the first keys may be: codes, and pinyin entries' spellings.
#[derive(Clone, Debug, Default)]
pub(super) struct Layer {
    pub coded: Vec<Live>,
    pub spelt: Vec<Live>,
    /// The keys from the first wildcard on: [coded] stays what it was before them.
    pub wild: Option<Wild>,
}

/// Keys after a wildcard, read against each entry as those of one letter are: the codes they may be are tens of
/// thousands.
#[derive(Clone, Debug)]
pub(super) struct Wild {
    from: usize,
    // by key, whether a byte of [Packed] may be under it
    keys: Vec<[bool; 256]>,
    leads: bool,
}

impl Wild {
    fn starts(&self, codes: &Packed, i: usize) -> bool {
        let code = codes.0[i].to_le_bytes();
        self.keys.iter().zip(&code[self.from..]).all(|(may, &c)| may[usize::from(c)])
    }
}

/// Each entry's code, a byte a key: its place among the table's keys from 1, 0 past the end, [NO_KEY] for another.
/// Read out of the table one by one they take 40 ns each, and a wildcard typed first reads them all.
#[derive(Debug)]
pub(super) struct Packed(Vec<u64>);

const NO_KEY: u8 = u8::MAX;
const PACKED: usize = size_of::<u64>();

impl Packed {
    fn of(table: &TableDictionary) -> Self {
        let codes = table.table().codes();
        let byte = |c: u16| table.sorted_keys().binary_search(&c).map_or(NO_KEY, |k| k as u8 + 1);
        let pack = |i: usize| {
            let code = codes.units(i);
            (0..code.len().min(PACKED)).fold(0, |p, at| p | u64::from(byte(code.at(at))) << (8 * at))
        };
        Packed((0..table.size()).map(pack).collect())
    }

    fn length(&self, i: usize) -> usize {
        PACKED - self.0[i].leading_zeros() as usize / 8
    }
}

/// How many of each of [sizes] queues are taken for [most] in all, the first of each before the second of any; and of
/// more queues than that, every how manieth: those first in code order are no likelier.
pub(super) fn shared_out(sizes: &[usize], most: usize) -> (usize, usize) {
    let of_each = |n: usize| sizes.iter().map(|&s| s.min(n)).sum::<usize>();
    let longest = sizes.iter().copied().max().unwrap_or(0);
    if of_each(longest) <= most {
        return (longest, 1);
    }
    let each = (1..longest).take_while(|&n| of_each(n) <= most).last().unwrap_or(1);
    (each, sizes.len().div_ceil(most))
}

impl Layer {
    pub fn leads(&self) -> bool {
        self.wild.as_ref().map_or(!self.coded.is_empty(), |w| w.leads) || !self.spelt.is_empty()
    }

    /// The table's entries under each code of [length] keys these may be; with a wildcard no more than [MAX_MATCHES].
    pub fn whole(&self, table: &TableDictionary, length: usize) -> Vec<Range<usize>> {
        let Some(wild) = &self.wild else {
            return self.coded.iter().map(|l| exact(table, l, length)).collect();
        };
        let codes = table.packed.get_or_init(|| Packed::of(table));
        let mut out: Vec<Range<usize>> = Vec::new();
        let all = self.coded.iter().flat_map(|l| l.range.clone());
        for i in all.filter(|&i| wild.starts(codes, i) && codes.length(i) == length) {
            match out.last_mut() {
                Some(r) if r.end == i && codes.0[r.start] == codes.0[i] => r.end += 1,
                _ => out.push(i..i + 1),
            }
        }
        let (each, every) = shared_out(&out.iter().map(Range::len).collect::<Vec<_>>(), MAX_MATCHES);
        out.into_iter().step_by(every).map(|r| r.start..r.end.min(r.start + each)).collect()
    }

    /// The letters each of the first [length] keys may be in some code or pinyin spelling these go on to.
    pub fn letters(&self, table: &TableDictionary, length: usize) -> Vec<BTreeSet<u16>> {
        let mut out = vec![BTreeSet::new(); length];
        let mut take = |code: &[u16]| out.iter_mut().zip(code).for_each(|(on, &c)| on.extend([c]));
        self.spelt.iter().for_each(|l| take(&l.code));
        let Some(wild) = &self.wild else {
            self.coded.iter().for_each(|l| take(&l.code));
            return out;
        };
        let codes = table.packed.get_or_init(|| Packed::of(table));
        let mut seen = [[false; 256]; PACKED];
        for i in self.coded.iter().flat_map(|l| l.range.clone()).filter(|&i| wild.starts(codes, i)) {
            let code = codes.0[i].to_le_bytes();
            seen.iter_mut().zip(code).for_each(|(at, byte)| at[usize::from(byte)] = true);
        }
        for (on, bytes) in out.iter_mut().zip(&seen) {
            let letters = table.sorted_keys().iter().enumerate().filter(|(k, _)| bytes[k + 1]);
            on.extend(letters.map(|(_, &c)| c));
        }
        out
    }

    pub fn codes(&self) -> Vec<Text> {
        self.coded.iter().map(|l| l.code.clone()).collect()
    }
}

/// What a [Search] reads: the table, and the words outside it.
pub(super) struct Lexicon<'s, 'd> {
    pub grouping: &'s Grouping,
    pub table: &'s TableDictionary<'d>,
    pub wildcard: Option<u16>,
    pub saved: &'s ByCode,
    pub shared: &'s dyn SharedWords,
}

/// The [Layer] of each key typed, one made from the one before: a key asks only what its letters add, a Backspace
/// nothing.
#[derive(Default)]
pub(super) struct Search {
    keys: Text,
    // the first of no key
    layers: Vec<Layer>,
    // the words outside the table they were made with
    shared: usize,
}

impl Search {
    pub fn clear(&mut self) {
        self.keys.clear();
        self.layers.clear();
    }

    /// Whether it holds what all of [keys] but the last may be.
    pub fn leads_to(&self, keys: &[u16]) -> bool {
        self.keys.starts_with(&keys[..keys.len() - 1])
    }

    /// The layer of [keys], those of the keys before kept.
    pub fn of(&mut self, keys: &[u16], from: &Lexicon) -> &Layer {
        let shared = from.shared.held();
        if shared != self.shared {
            self.clear();
            self.shared = shared;
        }
        if self.layers.is_empty() {
            self.layers.push(first(from.table));
        }
        let same = self.keys.iter().zip(keys).take_while(|(a, b)| a == b).count();
        self.keys.truncate(same);
        self.layers.truncate(same + 1);
        for &key in &keys[same..] {
            let next = after(&self.layers[self.keys.len()], self.keys.len(), key, from);
            self.keys.push(key);
            self.layers.push(next);
        }
        &self.layers[keys.len()]
    }
}

fn first(table: &TableDictionary) -> Layer {
    let spelt = table.pinyin_marker.map(|m| Live { code: Text::new(), range: table.prefix_range(&[m]) });
    Layer {
        coded: vec![Live { code: Text::new(), range: 0..table.size() }],
        spelt: spelt.into_iter().collect(),
        wild: None,
    }
}

// [layer], of [at] keys, a [key] on
fn after(layer: &Layer, at: usize, key: u16, from: &Lexicon) -> Layer {
    let (table, wildcard) = (from.table, from.wildcard);
    let codes = table.table();
    let on = |live: &[Live], letters: &[u16], at: usize| -> Vec<Live> {
        let next = |l: &Live, c: u16| {
            let mut code = l.code.clone();
            code.push(c);
            Live { range: codes.going_on(&l.range, at, c), code }
        };
        live.iter().flat_map(|l| letters.iter().map(move |&c| next(l, c))).collect()
    };
    // a pinyin entry's marker is before its spelling
    let mut spelt = on(&layer.spelt, &from.grouping.read(key, table, wildcard, true), at + 1);
    spelt.retain(|l| !l.range.is_empty());
    // no table has codes longer than are packed: of one that had, every code is tried
    let packs = table.max_length <= PACKED;
    if packs && (layer.wild.is_some() || Some(key) == wildcard) {
        let codes = table.packed.get_or_init(|| Packed::of(table));
        let mut wild = layer.wild.clone().unwrap_or(Wild { from: at, keys: Vec::new(), leads: false });
        let mut may = [false; 256];
        for c in from.grouping.read(key, table, wildcard, false) {
            table.sorted_keys().binary_search(&c).into_iter().for_each(|k| may[k + 1] = true);
        }
        if at < PACKED {
            wild.keys.push(may);
        }
        // the table's own alone answer a wildcard, as on keys of a letter
        let coded: Vec<Live> = layer.coded.iter().filter(|l| !l.range.is_empty()).cloned().collect();
        wild.leads = at < table.max_length && coded.iter().any(|l| l.range.clone().any(|i| wild.starts(codes, i)));
        return Layer { coded, spelt, wild: Some(wild) };
    }
    let wild = None;
    let mut coded = on(&layer.coded, &from.grouping.read(key, table, wildcard, false), at);
    let missing: Vec<Text> = coded.iter().filter(|l| l.range.is_empty()).map(|l| l.code.clone()).collect();
    let mut leads = from.shared.each_leads(&missing).into_iter();
    coded.retain(|l| !l.range.is_empty() || leads.next() == Some(true) || leads_in(from.saved, &l.code));
    Layer { coded, spelt, wild }
}

fn leads_in(saved: &ByCode, prefix: &[u16]) -> bool {
    saved.range(prefix.to_vec()..).next().is_some_and(|(c, _)| c.starts_with(prefix))
}

/// The entries under [live]'s code itself, [length] keys: the first of those it leads to.
pub(super) fn exact(table: &TableDictionary, live: &Live, length: usize) -> Range<usize> {
    let codes = table.table().codes();
    let r = live.range.clone();
    let end = r.clone().find(|&i| codes.length(i) != length).unwrap_or(r.end);
    r.start..end
}

/// How far each tap goes against each letter of its key; empty for a key that weighs none.
pub(super) type Taps = Vec<Vec<f32>>;

/// How far the [taps] on [keys] go against [code].
pub(super) fn against(letters: &NineKeyLetters, keys: &[u16], taps: &Taps, code: &[u16]) -> f32 {
    let of = |((key, tap), c): ((&u16, &Vec<f32>), &u16)| {
        letters.letters(*key).iter().zip(tap).find(|(l, _)| *l == c).map_or(0.0, |(_, w)| *w)
    };
    keys.iter().zip(taps).zip(code).map(of).sum()
}

/// What places an unfinished word: how much it weighs, by code and text.
pub(super) type Weigh<'w> = &'w dyn Fn(&[Item]) -> Vec<f32>;

/// The words under codes longer than the keys typed, read as the bar comes to them: the shortest first, those of one
/// length [SORTED_AT_ONCE] at a time in code order, the most frequent of them first.
pub(crate) struct Rest<'d> {
    pub(super) live: Vec<Live>,
    /// The pinyin entries going on, where those are shown.
    pub(super) spelt: Vec<Live>,
    shared: Rc<dyn SharedWords + 'd>,
    saved: Rc<ByCode>,
    // asked for once the bar comes to them
    outside: Option<Vec<std::iter::Peekable<Box<dyn Iterator<Item = Coded> + 'd>>>>,
    length: usize,
    // some word come to is longer than [length]
    longer: bool,
    // the entry come to at [length]: which of the live, and where in its range
    at: (usize, usize),
    ready: VecDeque<Item>,
    pub(super) keys: Text,
    pub(super) taps: Taps,
    pub(super) before: (i32, i32),
}

impl<'d> Rest<'d> {
    pub fn new(layer: Layer, spelt: bool, shared: Rc<dyn SharedWords + 'd>, saved: Rc<ByCode>) -> Self {
        let length = layer.coded.first().or(layer.spelt.first()).map_or(0, |l| l.code.len());
        Rest {
            live: layer.coded,
            spelt: if spelt { layer.spelt } else { Vec::new() },
            shared,
            saved,
            outside: None,
            length: length + 1,
            longer: true,
            at: (0, 0),
            ready: VecDeque::new(),
            keys: Text::new(),
            taps: Taps::new(),
            before: (-1, -1),
        }
    }

    pub fn next(&mut self, table: &TableDictionary, weigh: Weigh) -> Option<Item> {
        while self.ready.is_empty() {
            let mut chunk = self.chunk(table);
            if chunk.is_empty() {
                if !self.longer {
                    return None;
                }
                self.length += 1;
                self.longer = false;
                self.at = (0, 0);
                continue;
            }
            let weights = weigh(&chunk);
            let mut order: Vec<usize> = (0..chunk.len()).collect();
            order.sort_by(|&a, &b| weights[b].total_cmp(&weights[a]));
            let mut items: Vec<Option<Item>> = chunk.drain(..).map(Some).collect();
            self.ready.extend(order.into_iter().filter_map(|i| items[i].take()));
        }
        self.ready.pop_front()
    }

    // the next of [length], the table's own before those from outside it
    fn chunk(&mut self, table: &TableDictionary) -> Vec<Item> {
        let mut out = Vec::new();
        let codes = table.table().codes();
        let coded = self.live.len();
        while let Some(live) = self.live.iter().chain(&self.spelt).nth(self.at.0) {
            // the marker is of a pinyin entry's code
            let length = self.length + usize::from(self.at.0 >= coded);
            for i in live.range.start + self.at.1..live.range.end {
                let of = codes.length(i);
                self.longer |= of > length;
                if of == length {
                    out.push(entry_item(table, i));
                    if out.len() == SORTED_AT_ONCE {
                        self.at.1 = i + 1 - live.range.start;
                        return out;
                    }
                }
            }
            self.at = (self.at.0 + 1, 0);
        }
        let (live, shared) = (&self.live, &self.shared);
        let outside = self.outside.get_or_insert_with(|| {
            let codes: Vec<Text> = live.iter().map(|l| l.code.clone()).collect();
            shared.going_on(&codes).into_iter().map(Iterator::peekable).collect()
        });
        for words in outside {
            while out.len() < SORTED_AT_ONCE {
                let Some((code, text)) = words.next_if(|w| w.0.len() <= self.length) else { break };
                if !is_saved(&self.saved, &code, &text) {
                    out.push(Item::outside((code, text)));
                }
            }
            self.longer |= words.peek().is_some();
        }
        out
    }
}
