// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How a [TableSession] ranks what keys of several letters may be, and what it shows of them.

use super::grouped::{Layer, Lexicon, Rest, against, exact, shared_out};
use super::merged::{Found, Item, MergedOrder, entry_item};
use super::options::SHORT;
use super::ranking::{Ranking, Source};
use super::saved::{ByCode, is_saved};
use super::session::{Fixed, TableSession};
use crate::lattice::previous;
use crate::phrase::PhraseKeys;
use crate::session::table_habit_order as habit_order;
use crate::text::{Text, code_point_count, u16s};
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashSet};

/// The sentence model reads this many of the most frequent.
const READ_BY_MODEL: usize = 5;

/// Of more words than these under some keys, those the most frequent whatever goes before are alone weighed after it: six
/// keys' codes have a thousand.
const WEIGHED_AFTER: usize = 128;

/// At most this many are weighed at all: a wildcard's keys, or merged dictionaries' words, may be ten thousand.
const WEIGHED: usize = 1024;

/// A weight in `f32::total_cmp`'s order.
#[derive(Clone, Copy, PartialEq)]
struct Weight(f32);

impl Eq for Weight {}

impl PartialOrd for Weight {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Weight {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// The first of each of [queues], [WEIGHED] in all, and the others in their order.
fn most_likely(queues: Vec<Vec<usize>>) -> (Vec<Vec<usize>>, Vec<usize>) {
    let (each, every) = shared_out(&queues.iter().map(Vec::len).collect::<Vec<_>>(), WEIGHED);
    let mut left = Vec::new();
    let mut kept = queues;
    for (k, q) in kept.iter_mut().enumerate() {
        left.extend(q.split_off(if k % every == 0 { each.min(q.len()) } else { 0 }));
    }
    (kept, left)
}

impl<'d> TableSession<'d> {
    /// What [keys] may be.
    pub(super) fn read<T>(&self, keys: &[u16], f: impl FnOnce(&Layer) -> T) -> T {
        let saved = self.saved.by_code();
        let from = Lexicon {
            grouping: self.options.grouping.as_ref().expect("a grouping"),
            table: &self.table,
            wildcard: self.options.matching_key,
            saved: &saved,
            shared: &*self.shared,
        };
        f(self.search.borrow_mut().of(keys, &from))
    }

    /// Whether some code, word or custom phrase may start as [keys] do.
    pub(super) fn grouped_leads(&self, keys: &[u16]) -> bool {
        let letters = &self.options.grouping.as_ref().expect("a grouping").letters;
        let starts = |k: &str| {
            let k = u16s(k);
            let on = |(&key, &c): (&u16, &u16)| key == c || letters.letters(key).contains(&c);
            k.len() >= keys.len() && keys.iter().zip(&k).all(on)
        };
        self.read(keys, Layer::leads) || self.phrases.offered(false).leads_so(starts)
    }

    /// The first text of a code [keys] may be.
    pub(super) fn grouped_first(&self, keys: &[u16]) -> Option<Text> {
        let first = |l: &Layer| match l.wild {
            Some(_) => l.whole(&self.table, keys.len()).first().map(|r| r.start),
            None => l.coded.iter().find(|l| !l.range.is_empty()).map(|l| l.range.start),
        };
        self.read(keys, first).map(|i| self.table.text(i))
    }

    /// What [keys] not typed now list first after [prev] where nothing was learned.
    pub(super) fn grouped_own_first(&mut self, keys: &[u16], prev: &[u16]) -> Option<Text> {
        let blocked =
            self.language.as_ref().map(|l| (l.blocked_under)(&self.keyed(&self.filed(keys)))).unwrap_or_default();
        let saved = self.saved.by_code();
        let layer = self.read(keys, Layer::clone);
        let (found, queues) = self.shown_exactly(&layer, keys.len(), &saved, &layer.codes(), &blocked);
        let before = self.language.as_ref().map_or((-1, -1), |l| previous(&l.words.last_two(prev)));
        let taps = std::mem::take(&mut self.taps);
        let first = self.by_weight(keys, queues, &found, before, None).first().copied();
        self.taps = taps;
        first.map(|at| found.text(at, &self.table)).filter(|t| !t.is_empty())
    }

    // [found_exactly](Self::found_exactly) but for what is not to be shown
    fn shown_exactly(
        &mut self,
        layer: &Layer,
        length: usize,
        saved: &ByCode,
        codes: &[Text],
        blocked: &HashSet<Text>,
    ) -> (Found, Vec<Vec<usize>>) {
        let (found, queues) = self.found_exactly(layer, length, saved, codes);
        let table = &*self.table;
        let shown = |at: &usize| {
            let t = found.text(*at, table);
            !self.hidden(blocked, &t) && !self.shared.blocked(&t)
        };
        let queues = queues.into_iter().map(|q| q.into_iter().filter(shown).collect()).collect();
        (found, queues)
    }

    /// [rank](Self::rank) of the keys typed: all that are as long as they are, then the longer lazily.
    pub(super) fn rank_grouped(&mut self, keys: &[u16]) -> Ranking<'d> {
        let filed = if keys == self.input { self.filed(&self.keys_pressed()) } else { self.filed(keys) };
        let here = self.keyed(&filed);
        let blocked_here = self.language.as_ref().map(|l| (l.blocked_under)(&here)).unwrap_or_default();
        let saved = self.saved.by_code();
        let mut layer = self.read(keys, Layer::clone);
        let codes = if layer.wild.is_some() { Vec::new() } else { layer.codes() };
        let (mut found, queues) = self.shown_exactly(&layer, keys.len(), &saved, &codes, &blocked_here);
        let table = &*self.table.clone();
        let context = self.predictions.context(self.learning);
        let mut placed = self.by_weight(keys, queues, &found, self.words_before(), Some(&context));
        let spelt = (0..found.size()).filter(|&at| found.spelt(at));
        if found.guessed {
            placed = spelt.chain(placed).collect();
        } else {
            placed.extend(spelt);
        }
        let own = placed.iter().find(|&&at| !found.spelt(at)).map(|&at| found.text(at, table)).unwrap_or_default();
        let h = self.habits();
        let learns = h.learns() && !self.guesses();
        if learns {
            let whole: HashSet<Text> = placed.iter().map(|&at| found.text(at, table)).collect();
            let mut pulled = HashSet::new();
            for w in h.used(&here) {
                if whole.contains(&w.text) || self.hidden(&blocked_here, &w.text) || !pulled.insert(w.text.clone()) {
                    continue;
                }
                if let Some(item) = self.longer_word(&layer, keys.len(), &w.text, &saved) {
                    placed.push(found.add_tail(item));
                }
            }
        }
        let ranks = placed.len();
        let pinned = h.pinned(&here).map(|w| w.text);
        let custom = self.grouped_phrases(keys);
        let demoted = self.demoted_here(&filed);
        let aside = |s: &Self, t: &Text| {
            s.hidden(&blocked_here, t)
                || s.shared.blocked(t)
                || (pinned.as_ref() != Some(t) && !demoted.is_empty() && demoted.contains(&s.simplify(t)))
        };
        let own_at = |at: usize| !found.spelt(at) && found.item(at).is_none_or(Item::in_table);
        let by_habit = self.by_habit(&filed, &codes, placed, ranks, own_at, aside, |at| found.text(at, table));
        let shown = habit_order::pinned_first(by_habit, pinned.as_deref(), &|at| found.text(at, table));
        let front = pinned
            .as_ref()
            .filter(|p| !shown.iter().any(|&at| found.text(at, table) == **p))
            .and_then(|p| self.longer_word(&layer, keys.len(), p, &saved))
            .map(|item| found.add_tail(item));
        if layer.wild.is_some() {
            // its codes are whole ones alone, a pinyin entry spelt with that letter still goes on
            layer.coded.clear();
        }
        let mut rest = Rest::new(layer, self.pinyin_prefix(keys), self.shared.clone(), saved);
        rest.before = self.words_before();
        rest.keys = keys.to_vec();
        rest.taps = self.taps.clone();
        let order = MergedOrder::new(Vec::new(), Box::new(std::iter::empty()), true);
        let source = Source { found, order, front, shown, shown_at: 0, next: 0, rest: Some(rest) };
        Ranking::new(Some(source), blocked_here, own, custom).with_demoted(demoted, pinned, self.options.page_size)
    }

    // what is under the codes the keys may be, and each code's in its own order: the remembered, the table's, the rest
    fn found_exactly(&self, layer: &Layer, length: usize, saved: &ByCode, codes: &[Text]) -> (Found, Vec<Vec<usize>>) {
        let table = &*self.table;
        let kept: Vec<Item> = codes
            .iter()
            .flat_map(|c| saved.get(c).into_iter().flatten().map(|t| Item::outside((c.clone(), t.clone()))))
            .collect();
        let others: Vec<Item> =
            self.shared.under(codes).into_iter().filter(|(c, t)| !is_saved(saved, c, t)).map(Item::outside).collect();
        let mut entries = Vec::new();
        let mut ends = Vec::with_capacity(layer.coded.len());
        for whole in layer.whole(table, length) {
            entries.extend(whole);
            ends.push(entries.len());
        }
        let coded = entries.len();
        for live in &layer.spelt {
            entries.extend(exact(table, live, length + 1));
        }
        let mut found = Found::new(kept, entries, coded, others);
        found.guessed = layer.wild.is_some() && found.entries.len() > coded;
        let (tables, outside) = (found.saved.len(), found.saved.len() + found.entries.len());
        let mut start = 0;
        let mut queues: Vec<Vec<usize>> = Vec::with_capacity(ends.len());
        for end in ends {
            queues.push((tables + start..tables + end).collect());
            start = end;
        }
        let queue = |code: &Text| layer.coded.binary_search_by(|l| l.code.cmp(code)).ok();
        for (at, item) in found.saved.iter().enumerate().rev() {
            if let Some(q) = queue(&item.code) {
                queues[q].insert(0, at);
            }
        }
        for (at, item) in found.others.iter().enumerate() {
            if let Some(q) = queue(&item.code) {
                queues[q].push(outside + at);
            }
        }
        (found, queues)
    }

    // one or two keys' [queues] each in its own order, the most frequent first going first; more keys' all by frequency,
    // the sentence model choosing among the first after [context], unless None. A text of several codes once. [before]:
    // the two words before
    fn by_weight(
        &mut self,
        keys: &[u16],
        queues: Vec<Vec<usize>>,
        found: &Found,
        before: (i32, i32),
        context: Option<&[u16]>,
    ) -> Vec<usize> {
        let grouping = self.options.grouping.clone().expect("a grouping");
        let table = &*self.table.clone();
        let (queues, unweighed) = most_likely(queues);
        let all: Vec<usize> = queues.iter().flatten().copied().collect();
        let texts: Vec<Text> = all.iter().map(|&at| found.text(at, table)).collect();
        let tapped = self.taps.iter().any(|t| !t.is_empty());
        let by_place = |i: usize| match found.item(all[i]) {
            _ if !tapped => 0.0,
            Some(item) => against(&grouping.letters, keys, &self.taps, &item.code),
            None => against(&grouping.letters, keys, &self.taps, &table.code(found.entry(all[i]))),
        };
        let many = keys.len() > SHORT && all.len() > WEIGHED_AFTER;
        let mut weights: Vec<f32> = match &self.language {
            Some(l) if many => l.log_probs_alone(&texts),
            Some(l) => l.log_probs(&texts, before.0, before.1),
            None => vec![0.0; all.len()],
        };
        weights.iter_mut().enumerate().for_each(|(i, w)| *w -= by_place(i));
        let order: Vec<usize> = if keys.len() <= SHORT {
            let mut from = 0;
            let mut heads: BinaryHeap<(Weight, Reverse<usize>, usize)> = BinaryHeap::new();
            let starts: Vec<usize> = queues
                .iter()
                .map(|q| {
                    from += q.len();
                    from - q.len()
                })
                .collect();
            for (k, _) in queues.iter().enumerate().filter(|(_, q)| !q.is_empty()) {
                heads.push((Weight(weights[starts[k]]), Reverse(k), starts[k]));
            }
            let mut order = Vec::with_capacity(all.len());
            while let Some((_, Reverse(k), i)) = heads.pop() {
                order.push(i);
                if i + 1 < starts[k] + queues[k].len() {
                    heads.push((Weight(weights[i + 1]), Reverse(k), i + 1));
                }
            }
            order
        } else {
            let mut order: Vec<usize> = (0..all.len()).collect();
            order.sort_by(|&a, &b| weights[b].total_cmp(&weights[a]));
            if let Some(l) = self.language.as_ref().filter(|_| many) {
                let front = &mut order[..WEIGHED_AFTER];
                let of: Vec<Text> = front.iter().map(|&i| texts[i].clone()).collect();
                for (&i, w) in front.iter().zip(l.log_probs(&of, before.0, before.1)) {
                    weights[i] = w - by_place(i);
                }
                front.sort_by(|&a, &b| weights[b].total_cmp(&weights[a]));
            }
            order
        };
        let mut seen = HashSet::new();
        let mut order: Vec<usize> = order.into_iter().filter(|&i| seen.insert(&texts[i])).collect();
        let picks = grouping.picked_char.zip(context).filter(|_| keys.len() > SHORT && order.len() > 1);
        if let Some((bonus, context)) = picks {
            let read = &order[..order.len().min(READ_BY_MODEL)];
            let of: Vec<Text> = read.iter().map(|&i| texts[i].clone()).collect();
            let told: Vec<f32> =
                read.iter().map(|&i| weights[i] + bonus * code_point_count(&texts[i]) as f32).collect();
            let picker = self.language.as_mut().and_then(|l| l.reranker.as_mut());
            let first = picker.map_or(0, |r| r.pick(context, &of, &told));
            order[..=first].rotate_right(1);
        }
        let mut placed: Vec<usize> = order.into_iter().map(|i| all[i]).collect();
        if !unweighed.is_empty() {
            let mut seen: HashSet<Text> = texts.into_iter().collect();
            placed.extend(unweighed.into_iter().filter(|&at| seen.insert(found.text(at, table))));
        }
        placed
    }

    fn words_before(&self) -> (i32, i32) {
        self.language.as_ref().map_or((-1, -1), |l| previous(&l.words.last_two(&self.predictions.ranked_after())))
    }

    // [text] under a code the keys go on to: its own code, else the first found among them
    fn longer_word(&self, layer: &Layer, length: usize, text: &[u16], saved: &ByCode) -> Option<Item> {
        if layer.wild.is_some() {
            return None;
        }
        let table = &*self.table;
        let known = |code: &[u16]| {
            code.len() > length && layer.coded.binary_search_by(|l| l.code.as_slice().cmp(&code[..length])).is_ok()
        };
        for code in [table.code_of(text), table.encode(text)].into_iter().flatten().filter(|c| known(c)) {
            if let Some(i) = table.index_of(&code, text) {
                return Some(entry_item(table, i));
            }
            let mut words = self.shared.under(&[code]).into_iter();
            if let Some(w) = words.find(|(c, t)| t == text && !is_saved(saved, c, t)) {
                return Some(Item::outside(w));
            }
        }
        let texts = table.table();
        let longer = |&i: &usize| texts.code_length(i) > length && texts.text_is(i, text);
        layer.coded.iter().find_map(|l| l.range.clone().find(longer)).map(|i| entry_item(table, i))
    }

    fn grouped_phrases(&self, keys: &[u16]) -> Vec<(i32, Item)> {
        let custom = self.phrases.offered(false);
        let letters = &self.options.grouping.as_ref().expect("a grouping").letters;
        let Some(typed) = PhraseKeys::of_letters(keys, letters) else { return Vec::new() };
        custom
            .offered(&custom.keys_read(&typed), &self.calendar())
            .into_iter()
            .map(|o| (o.index, Item { phrase: Some(o.phrase), ..Item::outside((keys.to_vec(), u16s(&o.text))) }))
            .collect()
    }

    /// The code row's: the first candidate's code as far as typed, a wildcard as itself; with none, each key's first
    /// letter.
    pub(super) fn letters_shown(&self) -> Text {
        let Some(g) = &self.options.grouping else { return self.input.clone() };
        let first = (0..).map_while(|i| self.at(i)).find(|i| !i.as_text()).filter(|i| i.code.len() >= self.input.len());
        let typed = |(at, &key): (usize, &u16)| match (g.letters.letters(key).first(), &first) {
            (None, _) => key,
            (Some(_), Some(i)) => i.code[at],
            (Some(&c), None) => c,
        };
        self.input.iter().enumerate().map(typed).collect()
    }

    /// The first key that may still be several letters, by the codes, words and custom phrases the keys go on to, and
    /// those letters; [matching_key](super::TableOptions::matching_key) never, which told as a letter is the wildcard.
    pub fn open_key(&self) -> Option<(usize, Text)> {
        let letters = &self.options.grouping.as_ref()?.letters;
        let first = self.input.iter().position(|&k| letters.is_code(k))?;
        let may = RefCell::new(self.read(&self.input, |l| l.letters(&self.table, self.input.len())));
        let on = |key: u16, c: u16| key == c || letters.letters(key).contains(&c);
        self.phrases.offered(false).leads_so(|k| {
            let k = u16s(k);
            if k.len() >= self.input.len() && self.input.iter().zip(&k).all(|(&key, &c)| on(key, c)) {
                may.borrow_mut().iter_mut().zip(&k).for_each(|(m, &c)| m.extend([c]));
            }
            false
        });
        let may = may.into_inner();
        let open = |at: usize| -> Text {
            let of = letters.letters(self.input[at]).iter().copied();
            of.filter(|c| may[at].contains(c) && Some(*c) != self.options.matching_key).collect()
        };
        (first..self.input.len()).map(|at| (at, open(at))).find(|(_, of)| of.len() > 1)
    }

    /// Tells the [open key](Self::open_key) as [letter], one of those it may be.
    pub fn fix_letter(&mut self, letter: u16) -> bool {
        let Some(at) = self.open_key().filter(|(_, of)| of.contains(&letter)).map(|(at, _)| at) else { return false };
        let tap = std::mem::take(&mut self.taps[at]);
        self.fixed.push(Fixed { at, key: std::mem::replace(&mut self.input[at], letter), tap });
        self.update();
        true
    }
}
