// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
pub use super::merged::Coded;
use super::merged::{Found, GROUP_SHIFT, Item, LENGTH_SHIFT, MAX_LENGTH, MergedOrder, OUTSIDE_SHIFT};
use super::options::{SHORT, TableOptions};
use std::collections::HashSet;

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

/// What weighs a code's 重码 (`TableLanguage`): [log_prob] is `words.logProb(text, prev2, prev)` after the
/// text before; [pick] the sentence models' choice among them (`reranker.pick`), None for the likeliest.
pub struct Weighing<'l> {
    pub log_prob: &'l dyn Fn(&[u16]) -> f32,
    pub pick: Option<Pick<'l>>,
}

/// `SentencePicker.pick` over a code's 重码, likeliest first, and their weights: the one to put first.
pub type Pick<'l> = &'l dyn Fn(&[Vec<u16>], &[f32]) -> Option<usize>;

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
        self.found.candidate(at, self.table)
    }

    fn step(&mut self) {
        let Some(item) = self.source() else {
            self.done = true;
            return;
        };
        let blocked = self.user.hidden(&self.code, &item.text) || self.user.shared_blocked(&item.text);
        if !blocked && self.seen.insert(item.text.clone()) {
            self.items.push(item);
        }
    }
}

/// How a table looks a code up (`TableSession`'s ranking): codes up to [SHORT] first in table order, then the others
/// shorter first; at equal length the table's own before outside words; 重码 weighed by the
/// models. Ranked as with habits that learn nothing: picks and pins are not here.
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

    // `alone`: the one text [coded] is, not hidden, whose code commits itself
    fn alone(&self, coded: &[usize], code: &[u16], hidden: &dyn Fn(&[u16]) -> bool) -> Option<Vec<u16>> {
        let mut text: Option<Vec<u16>> = None;
        for &e in coded {
            let t = self.table.text(e);
            if text.as_ref() == Some(&t) || hidden(&t) {
                continue;
            }
            if text.is_some() || !self.commits_whole(&self.table.code(e), code) {
                return None;
            }
            text = Some(t);
        }
        text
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
    /// user's own where a lone entry would commit itself), blocked ones out. [weighing] orders the 重码.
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
        // one blocked everywhere keeps nothing from outside out
        let lone = self.alone(&coded, code, &hidden).filter(|_| spelt.is_empty());
        let alone = lone.is_some_and(|t| !user.shared_blocked(&t));
        let shared = if alone { user.mine(code) } else { user.words(code) };
        let others: Vec<Item> = shared.into_iter().filter(|(c, t)| !user.is_saved(c, t)).map(Item::outside).collect();
        let no_sort = (code.len() as i64).min(SHORT as i64);
        let mut found = Found::new(saved_here, entries, coded.len(), others);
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
        let mut order = MergedOrder::new(keys.clone(), words, o.sort_by_code_length);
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
            && let Some(w) = weighing.filter(|_| !self.wild(code))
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
pub(crate) fn own_first(order: &mut [usize], spelt: impl Fn(usize) -> bool) {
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
