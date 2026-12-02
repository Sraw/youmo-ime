// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::options::TableOptions;
use std::collections::HashSet;

/// A pair of code and text, as the Kotlin side's `Pair<String, String>`.
pub type Coded = (Vec<u16>, Vec<u16>);

/// What the ranking reads of the user (`TableSession`'s collaborators): the words the table remembered
/// (`SavedPhrases`), what one lexicon shares with it (`SharedWords`), and what a code hides (blocked under it,
/// or 生僻字屏蔽). Every default is nothing, as a user who learned nothing; [NoUser] is that.
pub trait UserState {
    /// Blocked under [code] (`blockedUnder`), or held back everywhere (`held`).
    fn hidden(&self, _code: &[u16], _text: &[u16]) -> bool {
        false
    }

    /// `SavedPhrases.saved`: those under [code] exactly.
    fn saved(&self, _code: &[u16]) -> Vec<Coded> {
        Vec::new()
    }

    /// `SavedPhrases.isSaved`.
    fn is_saved(&self, _code: &[u16], _text: &[u16]) -> bool {
        false
    }

    /// `SavedPhrases.leadsAnywhere`.
    fn saved_leads_anywhere(&self, _prefix: &[u16]) -> bool {
        false
    }

    /// `SharedWords.words`: the user's words under codes starting with [prefix].
    fn words(&self, _prefix: &[u16]) -> Vec<Coded> {
        Vec::new()
    }

    /// `SharedWords.mine`: of [words](Self::words), those under [code] itself that are the user's own.
    fn mine(&self, _code: &[u16]) -> Vec<Coded> {
        Vec::new()
    }

    /// `SharedWords.longer`: the merged dictionaries' words under codes longer than [prefix], lazily.
    fn longer<'s>(&'s self, _prefix: &[u16], _by_length: bool) -> Box<dyn Iterator<Item = Coded> + 's> {
        Box::new(std::iter::empty())
    }

    /// `SharedWords.leadsAnywhere`.
    fn shared_leads_anywhere(&self, _prefix: &[u16]) -> bool {
        false
    }

    /// `SharedWords.blocked`.
    fn shared_blocked(&self, _text: &[u16]) -> bool {
        false
    }
}

/// The user who learned nothing.
pub struct NoUser;

impl UserState for NoUser {}

/// What 调频 weighs a code's 重码 by (`TableLanguage`): [log_prob] is `words.logProb(text, prev2, prev)` after the
/// text before; [pick] the sentence models' choice among them (`reranker.pick`), None for the likeliest.
pub struct Weighing<'l> {
    pub log_prob: &'l dyn Fn(&[u16]) -> f32,
    pub pick: Option<Pick<'l>>,
}

/// `SentencePicker.pick` over a code's 重码, likeliest first, and their weights: the one to put first.
pub type Pick<'l> = &'l dyn Fn(&[Vec<u16>], &[f32]) -> Option<usize>;

/// A candidate (`TableSession.Item`): a table entry ([index]) or an outside word; a [pinyin] entry's [code] is its
/// pinyin without the marker.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub code: Vec<u16>,
    pub text: Vec<u16>,
    pub index: Option<usize>,
    pub pinyin: bool,
}

impl Item {
    fn outside((code, text): Coded) -> Self {
        Item { code, text, index: None, pinyin: false }
    }

    pub fn in_table(&self) -> bool {
        self.index.is_some()
    }
}

// a ranking key: group, code length, from outside the table, position
const GROUP_SHIFT: u32 = 62;
const LENGTH_SHIFT: u32 = 54;
const OUTSIDE_SHIFT: u32 = 32;
const MAX_LENGTH: i64 = 0xff;
const POSITION_MASK: i64 = 0xffff_ffff;

/// A code's candidates as ranking positions (`table/Found.kt`): saved phrases, the table's entries (first [coded]
/// by code, the rest by pinyin), the shared words, then what the merged order added.
struct Found {
    saved: Vec<Item>,
    entries: Vec<usize>,
    coded: usize,
    others: Vec<Item>,
    tail: Vec<Item>,
}

impl Found {
    fn shared_from(&self) -> usize {
        self.saved.len() + self.entries.len()
    }

    fn size(&self) -> usize {
        self.shared_from() + self.others.len()
    }

    fn add_tail(&mut self, item: Item) -> usize {
        self.tail.push(item);
        self.size() + self.tail.len() - 1
    }

    fn item(&self, at: usize) -> Option<&Item> {
        if at < self.saved.len() {
            Some(&self.saved[at])
        } else if at >= self.size() {
            Some(&self.tail[at - self.size()])
        } else if at >= self.shared_from() {
            Some(&self.others[at - self.shared_from()])
        } else {
            None
        }
    }

    fn spelt(&self, at: usize) -> bool {
        (self.saved.len() + self.coded..self.shared_from()).contains(&at)
    }

    fn entry(&self, at: usize) -> usize {
        self.entries[at - self.saved.len()]
    }
}

/// The table's candidates in sorted order with the merged dictionaries' longer-code words merged in lazily
/// (`table/MergedOrder.kt`).
struct MergedOrder<'s> {
    sorted: Vec<usize>,
    keys: Vec<i64>,
    tail: Box<dyn Iterator<Item = Item> + 's>,
    sort_by_code_length: bool,
    positions: Vec<usize>,
    sorted_at: usize,
    pending: Option<Item>,
}

impl MergedOrder<'_> {
    fn get(&mut self, k: usize, found: &mut Found) -> Option<usize> {
        while self.positions.len() <= k && self.step(found) {}
        self.positions.get(k).copied()
    }

    fn prefix(&mut self, count: usize, found: &mut Found) -> Vec<usize> {
        if count > 0 {
            self.get(count - 1, found);
        }
        self.positions[..count.min(self.positions.len())].to_vec()
    }

    fn index_of_first(&mut self, found: &mut Found, predicate: impl Fn(&Found, usize) -> bool) -> usize {
        let mut k = 0;
        loop {
            match self.get(k, found) {
                None => return k,
                Some(at) if predicate(found, at) => return k,
                _ => k += 1,
            }
        }
    }

    // a sorted key goes after a merged word whose code is shorter than its own
    fn before(&self, key: i64, item: &Item) -> bool {
        self.sort_by_code_length
            && (key >> GROUP_SHIFT) & 1 == 1
            && ((key >> LENGTH_SHIFT) & MAX_LENGTH) > (item.code.len() as i64).min(MAX_LENGTH)
    }

    fn step(&mut self, found: &mut Found) -> bool {
        if self.pending.is_none() {
            self.pending = self.tail.next();
        }
        let at = match &self.pending {
            t if self.sorted_at < self.sorted.len()
                && t.as_ref().is_none_or(|t| !self.before(self.keys[self.sorted_at], t)) =>
            {
                self.sorted_at += 1;
                self.sorted[self.sorted_at - 1]
            }
            Some(_) => found.add_tail(self.pending.take().unwrap()),
            None => return false,
        };
        self.positions.push(at);
        true
    }
}

/// A code's candidates ranked lazily, each text once (`TableSession.Ranking`), blocked ones out. Emoji and custom
/// phrases, which the session places among them, are not here.
pub struct Ranking<'s> {
    found: Found,
    order: MergedOrder<'s>,
    // the head the ranking placed, then the merged order from [next]
    shown: Vec<usize>,
    shown_at: usize,
    next: usize,
    code: Vec<u16>,
    user: &'s dyn UserState,
    table: &'s TableDictionary<'s>,
    items: Vec<Item>,
    seen: HashSet<Vec<u16>>,
    done: bool,
}

impl<'s> Ranking<'s> {
    /// `Ranking.get`.
    pub fn get(&mut self, i: usize) -> Option<&Item> {
        while self.items.len() <= i && !self.done {
            self.step();
        }
        self.items.get(i)
    }

    /// The first [count] candidates, fewer where there are not as many.
    pub fn page(&mut self, from: usize, count: usize) -> Vec<Item> {
        (from..from + count).map_while(|i| self.get(i).cloned()).collect()
    }

    fn source(&mut self) -> Option<Item> {
        let at = if self.shown_at < self.shown.len() {
            self.shown_at += 1;
            self.shown[self.shown_at - 1]
        } else {
            let at = self.order.get(self.next, &mut self.found)?;
            self.next += 1;
            at
        };
        Some(self.item(at))
    }

    // `Longer.item`
    fn item(&self, at: usize) -> Item {
        match self.found.item(at) {
            Some(item) => item.clone(),
            None => entry_item(self.table, self.found.entry(at)),
        }
    }

    fn step(&mut self) {
        let Some(item) = self.source() else {
            self.done = true;
            return;
        };
        let blocked =
            self.user.hidden(&self.code, &item.text) || (!item.in_table() && self.user.shared_blocked(&item.text));
        if !blocked && self.seen.insert(item.text.clone()) {
            self.items.push(item);
        }
    }
}

fn entry_item(table: &TableDictionary, index: usize) -> Item {
    let code = table.code(index);
    if table.is_pinyin(index) {
        Item { code: code[1..].to_vec(), text: table.text(index), index: Some(index), pinyin: true }
    } else {
        Item { code, text: table.text(index), index: Some(index), pinyin: false }
    }
}

/// How a table looks a code up (`TableSession`'s ranking): codes up to `noSortInputLength` first in table order,
/// then the others shorter first; at equal length the table's own before outside words; 重码 weighed by the
/// models with 调频. Ranked as with habits that learn nothing: picks, pins and the 调频 of use are not here.
pub struct TableLookup<'d, 'a> {
    pub table: &'d TableDictionary<'a>,
    pub options: TableOptions,
}

impl<'d, 'a> TableLookup<'d, 'a> {
    pub fn new(table: &'d TableDictionary<'a>, options: TableOptions) -> Self {
        TableLookup { table, options }
    }

    /// `isCode`.
    pub fn is_code(&self, c: u16) -> bool {
        self.table.keys.contains(c)
            || Some(c) == self.options.matching_key
            || (self.table.pinyin_marker.is_some() && (b'a' as u16..=b'z' as u16).contains(&c))
    }

    /// `leadsAnywhere`, custom phrases aside.
    pub fn leads_anywhere(&self, pattern: &[u16], user: &dyn UserState) -> bool {
        self.table.has_match(pattern, self.options.matching_key)
            || user.saved_leads_anywhere(pattern)
            || user.shared_leads_anywhere(pattern)
    }

    /// `wild`: whether [code] has the wildcard.
    pub fn wild(&self, code: &[u16]) -> bool {
        self.options.matching_key.is_some_and(|w| code.contains(&w))
    }

    /// `hint`: what is left of [item]'s code to type; all of it under a wildcard; for a pinyin entry its table code.
    pub fn hint(&self, item: &Item, typed: &[u16]) -> Vec<u16> {
        if item.pinyin {
            self.table.code_of(&item.text).unwrap_or_default()
        } else if self.wild(typed) {
            item.code.clone()
        } else {
            item.code[typed.len()..].to_vec()
        }
    }

    // `commitsWhole`, of a code typed as [input]
    fn commits_whole(&self, code: &[u16], input: &[u16]) -> bool {
        self.options.auto_select
            && code == input
            && input.len() <= self.table.max_length
            && TableOptions::reaches(self.options.auto_select_length, input.len())
    }

    // `pinyinPrefix`: libime's heuristic, from the second key with every preset
    fn pinyin_prefix(&self, code: &[u16]) -> bool {
        let n = code.len() as i64;
        let o = &self.options;
        n > 1
            && (n >= o.auto_select_length as i64
                || n > self.table.max_length as i64
                || n >= o.no_match_auto_select_length as i64)
    }

    // `alone`: whether [coded] is one text, not hidden, whose code commits itself
    fn alone(&self, coded: &[usize], code: &[u16], hidden: &dyn Fn(&[u16]) -> bool) -> bool {
        let mut text: Option<Vec<u16>> = None;
        for &e in coded {
            let t = self.table.text(e);
            if text.as_ref() == Some(&t) || hidden(&t) {
                continue;
            }
            if text.is_some() || !self.commits_whole(&self.table.code(e), code) {
                return false;
            }
            text = Some(t);
        }
        text.is_some()
    }

    fn key(&self, at: usize, length: usize, no_sort: i64, is_pinyin: bool, outside: bool) -> i64 {
        let sorted = length as i64 > no_sort || is_pinyin;
        let length = if sorted && self.options.sort_by_code_length { (length as i64).min(MAX_LENGTH) } else { 0 };
        (if sorted { 1i64 << GROUP_SHIFT } else { 0 })
            | (length << LENGTH_SHIFT)
            | (if outside { 1i64 << OUTSIDE_SHIFT } else { 0 })
            | at as i64
    }

    /// `rank`: [code]'s candidates ranked lazily, outside words after the table's own of equal length (only the
    /// user's own where a lone entry would commit itself), blocked ones out. [weighing] with 调频 orders the 重码.
    pub fn rank<'s>(&'s self, code: &[u16], user: &'s dyn UserState, weighing: Option<&Weighing>) -> Ranking<'s>
    where
        'd: 's,
    {
        let table = self.table;
        let o = &self.options;
        let coded = table.matches(code, o.matching_key);
        let spelt = table.match_pinyin(code, self.pinyin_prefix(code));
        let mut entries = coded.clone();
        entries.extend_from_slice(&spelt);
        let hidden = |t: &[u16]| user.hidden(code, t);
        let saved_here: Vec<Item> = user.saved(code).into_iter().filter(|c| !hidden(&c.1)).map(Item::outside).collect();
        let alone = spelt.is_empty() && self.alone(&coded, code, &hidden);
        let shared = if alone { user.mine(code) } else { user.words(code) };
        let others: Vec<Item> = shared.into_iter().filter(|(c, t)| !user.is_saved(c, t)).map(Item::outside).collect();
        let no_sort = (code.len() as i64).min(o.no_sort_input_length as i64);
        let mut found = Found { saved: saved_here, entries, coded: coded.len(), others, tail: Vec::new() };
        let mut keys: Vec<i64> = (0..found.size())
            .map(|at| match found.item(at) {
                Some(extra) => self.key(at, extra.code.len(), no_sort, false, true),
                None => {
                    let spelt = found.spelt(at);
                    let length = table.code_length(found.entry(at)) - usize::from(spelt);
                    self.key(at, length, no_sort, spelt, false)
                }
            })
            .collect();
        keys.sort();
        let words: Box<dyn Iterator<Item = Item> + 's> = if alone {
            Box::new(std::iter::empty())
        } else {
            Box::new(user.longer(code, o.sort_by_code_length).filter(|(c, t)| !user.is_saved(c, t)).map(Item::outside))
        };
        let mut order = MergedOrder {
            sorted: keys.iter().map(|k| (k & POSITION_MASK) as usize).collect(),
            keys: keys.clone(),
            tail: words,
            sort_by_code_length: o.sort_by_code_length,
            positions: Vec::new(),
            sorted_at: 0,
            pending: None,
        };
        // the 重码: whole-code candidates past those kept in order; none after the first longer code
        let longer = keys.iter().position(|&k| ((k >> LENGTH_SHIFT) & MAX_LENGTH) > code.len() as i64);
        let reach = if code.len() as i64 <= no_sort { 0 } else { longer.unwrap_or(keys.len()) };
        let count = if o.sort_by_code_length {
            reach.max(order.index_of_first(&mut found, |f, at| !f.spelt(at)) + 1)
        } else {
            usize::MAX
        };
        let mut head = order.prefix(count, &mut found);
        own_first(&mut head, |at| found.spelt(at));
        let next = head.len();
        if reach > 0
            && let Some(w) = weighing.filter(|_| o.order_by_use && !self.wild(code))
        {
            self.weigh(code, &mut head, reach, &found, &hidden, w);
        }
        Ranking {
            found,
            order,
            shown: head,
            shown_at: 0,
            next,
            code: code.to_vec(),
            user,
            table,
            items: Vec::new(),
            seen: HashSet::new(),
            done: false,
        }
    }

    // `weighed`: the 重码 placed by the models, hidden ones left in place
    fn weigh(
        &self,
        code: &[u16],
        order: &mut [usize],
        reach: usize,
        found: &Found,
        hidden: &dyn Fn(&[u16]) -> bool,
        w: &Weighing,
    ) {
        let table = self.table;
        // `kind`: a whole-code table entry, else none
        let kind = |at: usize| -> Option<usize> {
            if found.spelt(at) || found.item(at).is_some() {
                return None;
            }
            let e = found.entry(at);
            (table.code_length(e) == code.len()).then_some(e)
        };
        let kinds: Vec<Option<usize>> = order[..reach].iter().map(|&at| kind(at)).collect();
        let rankable: Vec<usize> = (0..reach).filter(|&k| kinds[k].is_some_and(|e| !hidden(&table.text(e)))).collect();
        if rankable.len() < 2 {
            return;
        }
        let texts: Vec<Vec<u16>> = rankable.iter().map(|&k| table.text(kinds[k].unwrap())).collect();
        let scores: Vec<f32> = texts.iter().map(|t| (w.log_prob)(t)).collect();
        let mut by_score: Vec<usize> = (0..rankable.len()).collect();
        // stable, and Float.compareTo's order, as sortedByDescending
        by_score.sort_by(|&a, &b| java_compare(scores[b], scores[a]));
        let entries: Vec<usize> = by_score.iter().map(|&i| order[rankable[i]]).collect();
        let sorted_texts: Vec<Vec<u16>> = by_score.iter().map(|&i| texts[i].clone()).collect();
        let sorted_scores: Vec<f32> = by_score.iter().map(|&i| scores[i]).collect();
        let first = w.pick.and_then(|p| p(&sorted_texts, &sorted_scores)).unwrap_or(0);
        // `Homographs.place`
        let mut k = 0;
        order[rankable[k]] = entries[first];
        k += 1;
        for (j, &e) in entries.iter().enumerate() {
            if j != first {
                order[rankable[k]] = e;
                k += 1;
            }
        }
    }
}

/// `ownFirst`: a code's own candidate first, if it has one (libime's rule), before what pinyin spelt.
fn own_first(order: &mut [usize], spelt: impl Fn(usize) -> bool) {
    if order.is_empty() || !spelt(order[0]) {
        return;
    }
    if let Some(own) = order.iter().position(|&at| !spelt(at))
        && own > 0
    {
        order[..=own].rotate_right(1);
    }
}

/// Java's `Float.compare`: -0 below +0, NaN above everything and equal to itself.
pub(crate) fn java_compare(a: f32, b: f32) -> std::cmp::Ordering {
    if a < b {
        std::cmp::Ordering::Less
    } else if a > b {
        std::cmp::Ordering::Greater
    } else {
        let bits = |x: f32| if x.is_nan() { 0x7fc0_0000 } else { x.to_bits() as i32 };
        bits(a).cmp(&bits(b))
    }
}
