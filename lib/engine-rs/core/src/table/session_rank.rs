// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How a [TableSession] ranks a code (`TableSession.rank` and its helpers).

use super::merged::{Coded, Found, GROUP_SHIFT, Item, LENGTH_SHIFT, MAX_LENGTH, MergedOrder, OUTSIDE_SHIFT};
use super::options::SHORT;
use super::ranking::{Ranking, Source};
use super::saved::{ByCode, is_saved};
use super::session::TableSession;
use crate::lattice::previous;
use crate::learn::Code;
use crate::session::table_habit_order as habit_order;
use crate::text::{Text, lossy, u16s};
use crate::util::java_compare;
use std::collections::HashSet;
use std::rc::Rc;

/// On keys of several letters, how many of the user's own words go before the table's second.
const MINE: usize = 2;

/// The head of a code's order and the parts it is read from, before habits and models place it.
struct Head<'d> {
    found: Found,
    order: MergedOrder<'d>,
    head: Vec<usize>,
    reach: usize,
    alone: bool,
}

impl<'d> TableSession<'d> {
    /// `rank`: [code]'s candidates ranked lazily: outside words after the table's own of equal length (only the
    /// user's own where a lone entry would commit itself), blocked ones out, the pin first.
    pub(super) fn rank(&mut self, code: &[u16]) -> Ranking<'d> {
        if self.options.grouping.is_some() {
            return self.rank_grouped(code);
        }
        let here = self.keyed(code);
        let blocked_here: HashSet<Text> = self.language.as_ref().map(|l| (l.blocked_under)(&here)).unwrap_or_default();
        let saved = self.saved.by_code();
        let no_sort = code.len().min(SHORT) as i64;
        let Head { mut found, mut order, mut head, reach, alone } = self.head(code, &blocked_here, &saved, no_sort);
        let hidden = |t: &[u16]| self.hidden(&blocked_here, t);
        let (to_rank, ranks) = if alone {
            (head.clone(), reach)
        } else {
            self.with_pulled(&here, &head, reach, &mut order, &mut found, &saved, code, &hidden)
        };
        let pinned = self.habits().pinned(&here).map(|w| w.text);
        let pinned_text = pinned.clone();
        // a self-committing code is typed blind: no phrase stops it
        let custom = if alone { Vec::new() } else { self.phrases_under(code) };
        let own = self.own(&mut head, &mut order, &mut found, &blocked_here);
        let placed = if ranks == 0 { to_rank } else { self.weighed(code, to_rank, ranks, &found, &blocked_here) };
        // apart from [self], which placing by habit changes
        let table = &*self.table.clone();
        let text = |at: usize| found.text(at, table);
        let demoted = self.demoted_here(code);
        let aside = |s: &Self, t: &Text| {
            s.hidden(&blocked_here, t)
                || s.shared.blocked(t)
                || (pinned.as_ref() != Some(t) && !demoted.is_empty() && demoted.contains(&s.simplify(t)))
        };
        let own_at = |at: usize| found.own(at);
        let by_habit = self.by_habit(code, &[code.to_vec()], placed, ranks, own_at, aside, text);
        let shown = habit_order::pinned_first(by_habit, pinned.as_deref(), &|at| found.text(at, table));
        // one pinned past what is shown put first, its later place skipped
        let front = pinned.filter(|p| !shown.iter().any(|&at| found.text(at, table) == *p)).and_then(|p| {
            let word = self.word(code, &p, &saved);
            order.first(&mut found, |f, at| f.text(at, table) == p, word)
        });
        let next = head.len();
        let source = Source { found, order, front, shown, shown_at: 0, next, rest: None };
        Ranking::new(Some(source), blocked_here, own, custom).with_demoted(demoted, pinned_text, self.options.page_size)
    }

    // `hidden`: blocked under the code, or 生僻字屏蔽
    pub(super) fn hidden(&self, blocked_here: &HashSet<Text>, t: &[u16]) -> bool {
        blocked_here.contains(t) || self.language.as_ref().is_some_and(|l| (l.held)(t))
    }

    fn head(&self, code: &[u16], blocked_here: &HashSet<Text>, saved: &Rc<ByCode>, no_sort: i64) -> Head<'d> {
        let (table, o) = (&*self.table, &self.options);
        let coded = table.matches(code, o.matching_key);
        let spelt = table.match_pinyin(code, self.pinyin_prefix(code));
        let hidden = |t: &[u16]| self.hidden(blocked_here, t);
        let saved_here: Vec<Item> =
            self.saved.saved(code).into_iter().filter(|(_, t)| !hidden(t)).map(Item::outside).collect();
        let shared = &*self.shared;
        // one blocked everywhere keeps nothing from outside out; [Ranking::only] still lets nothing commit itself there
        let lone = self.alone(&coded, &hidden).filter(|_| spelt.is_empty());
        let alone = lone.is_some_and(|t| !shared.blocked(&t));
        let (others, longer) = if alone {
            (shared.mine(code), Box::new(std::iter::empty()) as Box<dyn Iterator<Item = Coded> + 'd>)
        } else if o.sort_by_code_length {
            shared.by_length(code)
        } else {
            (shared.words(code), shared.longer(code, false))
        };
        let others: Vec<Item> = others.into_iter().filter(|(c, t)| !is_saved(saved, c, t)).map(Item::outside).collect();
        let coded_count = coded.len();
        let mut entries = coded;
        entries.extend_from_slice(&spelt);
        let mut found = Found::new(saved_here, entries, coded_count, others);
        found.guessed = !spelt.is_empty() && o.matching_key.is_some_and(|w| code.contains(&w));
        let mut keys: Vec<i64> = (0..found.size())
            .map(|at| match found.item(at) {
                Some(extra) => self.key(at, extra.code.len(), no_sort, false, true),
                None => {
                    let (spelt, guess) = (found.spelt(at), found.guess(at));
                    let length = table.code_length(found.entry(at)) - usize::from(spelt);
                    self.key(at, length, no_sort, spelt || guess, guess)
                }
            })
            .collect();
        keys.sort();
        let saved = saved.clone();
        let tail = Box::new(longer.filter(move |(c, t)| !is_saved(&saved, c, t)).map(Item::outside));
        let mut order = MergedOrder::new(keys.clone(), tail, o.sort_by_code_length);
        // the 重码: whole-code candidates past those kept in order; none after the first longer code
        let longer = keys.iter().position(|&k| ((k >> LENGTH_SHIFT) & MAX_LENGTH) > code.len() as i64);
        let reach = longer.unwrap_or(keys.len());
        // unsorted, every merged word under a longer code would be read at each key; all presets sort
        let count = if found.guessed {
            reach
        } else if o.sort_by_code_length {
            reach.max(order.index_of_first(&mut found, |f, at| !f.spelt(at) && !f.guess(at)) + 1)
        } else {
            usize::MAX
        };
        let mut head = order.prefix(count, &mut found);
        own_first(&mut head, |at| found.spelt(at) || found.guess(at));
        Head { found, order, head, reach, alone }
    }

    fn key(&self, at: usize, length: usize, no_sort: i64, is_pinyin: bool, outside: bool) -> i64 {
        let sorted = length as i64 > no_sort || is_pinyin;
        let length = if sorted && self.options.sort_by_code_length { (length as i64).min(MAX_LENGTH) } else { 0 };
        (if sorted { 1i64 << GROUP_SHIFT } else { 0 })
            | (length << LENGTH_SHIFT)
            | (if outside { 1i64 << OUTSIDE_SHIFT } else { 0 })
            | at as i64
    }

    // `alone`: the one text [coded] is, not hidden, whose code commits itself (a row twice is one text)
    fn alone(&self, coded: &[usize], hidden: &dyn Fn(&[u16]) -> bool) -> Option<Text> {
        let mut text: Option<Text> = None;
        for &e in coded {
            let t = self.table.text(e);
            if text.as_ref() == Some(&t) || hidden(&t) {
                continue;
            }
            if text.is_some() || !self.commits_whole(&self.table.code(e)) {
                return None;
            }
            text = Some(t);
        }
        text
    }

    // `pinyinPrefix`: libime's heuristic, from the second key with every preset
    pub(super) fn pinyin_prefix(&self, code: &[u16]) -> bool {
        let n = code.len() as i64;
        let o = &self.options;
        n > 1
            && (n >= o.auto_select_length as i64
                || n > self.table.max_length as i64
                || n >= o.no_match_auto_select_length as i64)
    }

    // the table's own first before reranking: picked over another shown first is a use of it
    fn own(
        &self,
        head: &mut [usize],
        order: &mut MergedOrder<'d>,
        found: &mut Found,
        blocked_here: &HashSet<Text>,
    ) -> Text {
        let blocked = |item: &Item| self.hidden(blocked_here, &item.text) || self.shared.blocked(&item.text);
        for &at in head.iter() {
            let item = found.candidate(at, &self.table);
            if !blocked(&item) {
                return item.text;
            }
        }
        let mut k = head.len();
        while let Some(at) = order.get(k, found) {
            let item = found.candidate(at, &self.table);
            if !blocked(&item) {
                return item.text;
            }
            k += 1;
        }
        Text::new()
    }

    /// `withPulled`: the longer-code candidates picked under [here] (at their first place) right after
    /// the [reach] whole-code ones; pinyin's spelt ones never.
    #[allow(clippy::too_many_arguments)]
    fn with_pulled(
        &self,
        here: &Code,
        order: &[usize],
        reach: usize,
        merged: &mut MergedOrder<'d>,
        found: &mut Found,
        saved: &ByCode,
        code: &[u16],
        hidden: &dyn Fn(&[u16]) -> bool,
    ) -> (Vec<usize>, usize) {
        let h = self.habits();
        if !h.learns() || self.guesses() {
            return (order.to_vec(), reach);
        }
        let used = h.used(here);
        if used.is_empty() {
            return (order.to_vec(), reach);
        }
        // with no whole-code one the first shown not spelt is ranked too
        let kept = if reach > 0 { reach } else { order.iter().position(|&at| !found.spelt(at)).map_or(0, |k| k + 1) };
        if kept == 0 {
            return (order.to_vec(), reach);
        }
        let table = &*self.table;
        let whole: HashSet<Text> = order[..kept].iter().map(|&at| found.text(at, table)).collect();
        let mut texts: Vec<Text> = Vec::new();
        for w in used {
            if !texts.contains(&w.text) {
                texts.push(w.text);
            }
        }
        let wanted = texts.into_iter().filter(|t| !whole.contains(t) && !hidden(t));
        let wanted: Vec<_> = wanted
            .map(|t| {
                let word = self.word(code, &t, saved);
                (t, word)
            })
            .collect();
        let pulled = merged.firsts(found, table, wanted);
        if pulled.is_empty() {
            return (order.to_vec(), reach);
        }
        let n = pulled.len();
        let mut out = order[..kept].to_vec();
        out.extend(pulled);
        out.extend_from_slice(&order[kept..]);
        (out, kept + n)
    }

    // `Longer.word`: a merged word for [text] under a longer code of [code], made for it
    fn word(&self, code: &[u16], text: &[u16], saved: &ByCode) -> Option<Item> {
        let c = self.table.encode(text)?;
        if c.len() <= code.len() || !c.starts_with(code) || is_saved(saved, &c, text) {
            return None;
        }
        self.shared.words(&c).into_iter().find(|(wc, wt)| *wc == c && wt == text).map(Item::outside)
    }

    // [codes]: those [code], what was typed, is
    #[allow(clippy::too_many_arguments)]
    pub(super) fn by_habit(
        &mut self,
        code: &[u16],
        codes: &[Text],
        original: Vec<usize>,
        reach: usize,
        own: impl Fn(usize) -> bool,
        aside: impl Fn(&Self, &Text) -> bool,
        text: impl Fn(usize) -> Text,
    ) -> Vec<usize> {
        let h = self.habits();
        let ordered = if reach == 0 || self.guesses() || !h.learns() {
            None
        } else {
            let prev = self.word_before();
            let mut mine: Vec<Text> = self.shared.mine_under(codes).into_iter().map(|(_, t)| t).collect();
            // what the table has itself too, as a learned one is found
            let mut added: Vec<(usize, Text)> = original[..reach]
                .iter()
                .map(|&at| text(at))
                .filter(|t| !mine.contains(t))
                .filter_map(|t| Some((self.shared.added_at(&t)?, t)))
                .collect();
            added.sort_unstable();
            mine.extend(added.into_iter().map(|(_, t)| t));
            // the user's of 0.7.3 that could not be converted
            mine.extend(codes.iter().flat_map(|c| self.saved.saved(c)).map(|(_, t)| t));
            let grouped = self.options.grouping.is_some();
            if grouped {
                // under one code they are a few, under hundreds a page
                let theirs: HashSet<Text> = mine.into_iter().collect();
                mine = original[..reach].iter().map(|&at| text(at)).filter(|t| theirs.contains(t)).take(MINE).collect();
            }
            let aside = |at: usize| aside(self, &text(at));
            habit_order::order(
                &*h,
                &self.keyed(code),
                &prev,
                Some(&mine),
                grouped,
                &original,
                reach,
                &own,
                &aside,
                &text,
            )
        };
        match ordered {
            Some((placed, ranked)) => {
                self.ranked = ranked;
                placed
            }
            None => {
                self.ranked.clear();
                original
            }
        }
    }

    /// `weighed`: [code]'s 重码 placed by the models, hidden ones left in place; table order for 一、二码 or a
    /// wildcard typed.
    fn weighed(
        &mut self,
        code: &[u16],
        order: Vec<usize>,
        reach: usize,
        found: &Found,
        blocked_here: &HashSet<Text>,
    ) -> Vec<usize> {
        if code.len() <= SHORT
            || self.language.is_none()
            || self.options.matching_key.is_some_and(|w| code.contains(&w))
        {
            return order;
        }
        let table = &*self.table;
        // a whole-code table entry, else none
        let kind = |at: usize| -> Option<usize> {
            if found.spelt(at) || found.item(at).is_some() {
                return None;
            }
            let e = found.entry(at);
            (table.code_length(e) == code.len()).then_some(e)
        };
        let kinds: Vec<Option<usize>> = order[..reach].iter().map(|&at| kind(at)).collect();
        let rankable: Vec<usize> =
            (0..reach).filter(|&k| kinds[k].is_some_and(|e| !self.hidden(blocked_here, &table.text(e)))).collect();
        if rankable.len() < 2 {
            return order;
        }
        let context = self.predictions.context(self.learning);
        let l = self.language.as_mut().expect("a language");
        let (prev2, prev) = previous(&l.words.last_two(&self.predictions.ranked_after()));
        let texts: Vec<Text> = rankable.iter().map(|&k| table.text(kinds[k].expect("a kind"))).collect();
        let scores = l.log_probs(&texts, prev2, prev);
        let mut by_score: Vec<usize> = (0..rankable.len()).collect();
        // stable, and Float.compareTo's order, as sortedByDescending
        by_score.sort_by(|&a, &b| java_compare(scores[b], scores[a]));
        let entries: Vec<usize> = by_score.iter().map(|&i| order[rankable[i]]).collect();
        let sorted_texts: Vec<Text> = by_score.iter().map(|&i| texts[i].clone()).collect();
        let sorted_scores: Vec<f32> = by_score.iter().map(|&i| scores[i]).collect();
        let first = l.reranker.as_mut().map_or(0, |r| r.pick(&context, &sorted_texts, &sorted_scores));
        // `Homographs.place`
        let mut placed = order;
        let mut k = 0;
        placed[rankable[k]] = entries[first];
        k += 1;
        for (j, &e) in entries.iter().enumerate() {
            if j != first {
                placed[rankable[k]] = e;
                k += 1;
            }
        }
        placed
    }

    /// `phrasesUnder`: the custom phrases under [code] with their places.
    pub(super) fn phrases_under(&self, code: &[u16]) -> Vec<(i32, Item)> {
        let custom = self.phrases.offered(false);
        let key = lossy(code);
        if !custom.contains(&key) {
            return Vec::new();
        }
        custom
            .offered_one(&key, &self.calendar())
            .into_iter()
            .map(|o| (o.index, Item { phrase: Some(o.phrase), ..Item::outside((code.to_vec(), u16s(&o.text))) }))
            .collect()
    }
}

// `ownFirst`: a code's own candidate first, if it has one (libime's rule), before what pinyin spelt.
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
