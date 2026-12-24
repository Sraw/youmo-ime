// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::grouped::{Grouping, Rest, against};
use super::language::TableLanguage;
use super::merged::{Found, Item, MergedOrder};
use super::shared::SharedWords;
use crate::phrase::EmojiCandidates;
use crate::text::{Text, lossy, u16s};
use std::collections::{HashSet, VecDeque};

/// What a [Ranking] reads as it goes: the table, the shared words and the language (emoji, 生僻字屏蔽).
pub(crate) struct Env<'r, 'd> {
    pub table: &'r TableDictionary<'d>,
    pub shared: &'r dyn SharedWords,
    pub language: Option<&'r TableLanguage<'d>>,
    pub grouping: Option<&'r Grouping>,
}

impl Env<'_, '_> {
    fn held(&self, text: &[u16]) -> bool {
        self.language.is_some_and(|l| (l.held)(text))
    }

    fn next_of(&self, rest: &mut Rest) -> Option<Item> {
        let (keys, taps, before) = (rest.keys.clone(), rest.taps.clone(), rest.before);
        let weigh = |items: &[Item]| -> Vec<f32> {
            let texts: Vec<Text> = items.iter().map(|i| i.text.clone()).collect();
            let weights =
                self.language.map_or_else(|| vec![0.0; texts.len()], |l| l.log_probs(&texts, before.0, before.1));
            let letters = self.grouping.map(|g| &g.letters);
            let of = |(w, i): (f32, &Item)| w - letters.map_or(0.0, |l| against(l, &keys, &taps, &i.code));
            weights.into_iter().zip(items).map(of).collect()
        };
        rest.next(self.table, &weigh)
    }
}

/// Where a [Ranking]'s candidates come from (`Longer.read`): a pin put first, the head as placed, then the merged
/// order from [next].
pub(crate) struct Source<'d> {
    pub found: Found,
    pub order: MergedOrder<'d>,
    pub front: Option<usize>,
    pub shown: Vec<usize>,
    pub shown_at: usize,
    pub next: usize,
    /// On keys of several letters, the longer codes' words.
    pub rest: Option<Rest<'d>>,
}

impl Source<'_> {
    fn next_item(&mut self, env: &Env) -> Option<Item> {
        let at = if let Some(f) = self.front.take() {
            f
        } else if self.shown_at < self.shown.len() {
            self.shown_at += 1;
            self.shown[self.shown_at - 1]
        } else {
            let Some(at) = self.order.get(self.next, &mut self.found) else {
                return self.rest.as_mut().and_then(|r| env.next_of(r));
            };
            self.next += 1;
            at
        };
        Some(self.found.candidate(at, env.table))
    }
}

/// Ranked candidates made lazily (`TableSession.Ranking`): each text once at its shortest code, [blocked_here] and
/// held ones out, emoji of the first [EmojiCandidates::NAMES] after the first [EmojiCandidates::AFTER], custom phrases
/// at their order but never first.
pub(crate) struct Ranking<'d> {
    source: Option<Source<'d>>,
    blocked_here: HashSet<Text>,
    /// The table's own first before reranking.
    pub own: Text,
    custom: Vec<(i32, Item)>,
    items: Vec<Item>,
    seen: HashSet<Text>,
    done: bool,
    emoji_placed: bool,
    // emoji put in one at a time: a phrase goes between them where its order says
    aside: VecDeque<Item>,
    entries: usize,
    next_custom: usize,
    last_custom: i64,
    // 往后排 here (simplified texts), the pin never among them, and the page they go past
    demoted: HashSet<Text>,
    pinned: Option<Text>,
    page: usize,
    // demoted ones held till the first page is full: placed as read, so nothing handed out moves
    later: VecDeque<Item>,
    // read from the source for the emoji of entries not listed yet, listed from here first
    ahead: VecDeque<Item>,
    // a table's own entry was left out as blocked everywhere
    hid_own: bool,
}

impl<'d> Ranking<'d> {
    /// `Ranking.NONE`.
    pub fn none() -> Self {
        Self::new(None, HashSet::new(), Text::new(), Vec::new())
    }

    pub fn new(source: Option<Source<'d>>, blocked_here: HashSet<Text>, own: Text, custom: Vec<(i32, Item)>) -> Self {
        Ranking {
            source,
            blocked_here,
            own,
            custom,
            items: Vec::new(),
            seen: HashSet::new(),
            done: false,
            emoji_placed: false,
            aside: VecDeque::new(),
            entries: 0,
            next_custom: 0,
            last_custom: -1,
            demoted: HashSet::new(),
            pinned: None,
            page: 0,
            later: VecDeque::new(),
            ahead: VecDeque::new(),
            hid_own: false,
        }
    }

    /// [demoted] ones (by simplified text) read before the first [page] is full put after it; [pinned] never.
    pub fn with_demoted(mut self, demoted: HashSet<Text>, pinned: Option<Text>, page: usize) -> Self {
        self.demoted = demoted;
        self.pinned = pinned;
        self.page = page;
        self
    }

    fn demoted(&self, item: &Item, env: &Env) -> bool {
        if self.demoted.is_empty() || item.as_text() || self.pinned.as_ref() == Some(&item.text) {
            return false;
        }
        let text = env.language.map_or_else(|| item.text.clone(), |l| (l.simplify)(&item.text));
        self.demoted.contains(&text)
    }

    fn add(&mut self, item: Item) {
        self.items.push(item);
        self.entries += 1;
    }

    pub fn get(&mut self, i: usize, env: &Env) -> Option<&Item> {
        while self.items.len() <= i && !self.done {
            self.step(env);
        }
        self.items.get(i)
    }

    fn blocked(&self, item: &Item, env: &Env) -> bool {
        self.blocked_here.contains(&item.text) || env.held(&item.text) || env.shared.blocked(&item.text)
    }

    fn step(&mut self, env: &Env) {
        if self.place_custom(false) || self.place_aside() {
            return;
        }
        if !self.emoji_placed && self.entries == EmojiCandidates::AFTER {
            self.place_emoji(env);
            return;
        }
        if self.items.len() >= self.page
            && let Some(item) = self.later.pop_front()
        {
            self.add(item);
            return;
        }
        let next = match self.ahead.pop_front() {
            Some(item) => Some(item),
            None => self.source.as_mut().and_then(|s| s.next_item(env)),
        };
        match next {
            None => {
                self.done = true;
                while let Some(item) = self.later.pop_front() {
                    self.add(item);
                }
                if !self.emoji_placed {
                    self.place_emoji(env);
                }
                while self.place_custom(false) || self.place_aside() || self.place_custom(true) {}
            }
            Some(item) => {
                if self.blocked(&item, env) {
                    self.hid_own |= item.in_table() && !self.blocked_here.contains(&item.text) && !env.held(&item.text);
                } else if self.seen.insert(item.text.clone()) {
                    if self.items.len() < self.page && self.demoted(&item, env) {
                        self.later.push_back(item);
                    } else {
                        self.add(item);
                    }
                }
            }
        }
    }

    fn place_aside(&mut self) -> bool {
        match self.aside.pop_front() {
            Some(item) => {
                self.items.push(item);
                true
            }
            None => false,
        }
    }

    // the next phrase put in, if its place is next ([at_end]: last); one of a text listed already is that candidate
    fn place_custom(&mut self, at_end: bool) -> bool {
        let Some((order, item)) = self.custom.get(self.next_custom) else { return false };
        let at = (*order as i64).max(self.last_custom + 1).max(1);
        if !at_end && (self.items.len() as i64) < at {
            return false;
        }
        self.next_custom += 1;
        if self.seen.insert(item.text.clone()) {
            self.items.push(item.clone());
        }
        self.last_custom = self.items.len() as i64 - 1;
        true
    }

    fn place_emoji(&mut self, env: &Env) {
        self.emoji_placed = true;
        let Some(l) = env.language else { return };
        // the table's own entries alone: custom phrases name none and go in at their own order
        let mut names: Vec<Text> = self.items.iter().filter(|i| i.phrase.is_none()).map(|i| i.text.clone()).collect();
        let mut i = 0;
        while !self.done && names.len() < EmojiCandidates::NAMES {
            let item = match self.ahead.get(i) {
                Some(item) => item.clone(),
                None => match self.source.as_mut().and_then(|s| s.next_item(env)) {
                    Some(item) => {
                        self.ahead.push_back(item.clone());
                        item
                    }
                    None => break,
                },
            };
            i += 1;
            // as step lists it: a demoted one goes past the first page
            if !self.blocked(&item, env)
                && !self.seen.contains(&item.text)
                && !names.contains(&item.text)
                && !(self.items.len() < self.page && self.demoted(&item, env))
            {
                names.push(item.text);
            }
        }
        if names.is_empty() {
            return;
        }
        let names: Vec<String> = names.iter().map(|t| lossy(t)).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let seen = &self.seen;
        let picked = EmojiCandidates::pick(&names, &*l.emoji, &*l.phrases, &*l.symbols, |t| seen.contains(&u16s(t)));
        for e in picked {
            let text = u16s(&e);
            self.seen.insert(text.clone());
            self.aside.push_back(Item { emoji: true, ..Item::outside((Text::new(), text)) });
        }
    }

    /// `only`: the one candidate not put in as text, None where there are none or several; a word of the table's
    /// blocked everywhere still counts, so that a block made in another input method starts no code committing itself.
    pub fn only(&mut self, env: &Env) -> Option<Item> {
        let mut found: Option<Item> = None;
        let mut i = 0;
        while let Some(item) = self.get(i, env) {
            i += 1;
            // a phrase beside the lone entry stops nothing: it commits itself as without it
            if item.as_text() {
                continue;
            }
            if found.is_some() {
                return None;
            }
            found = Some(item.clone());
        }
        found.filter(|_| !self.hid_own)
    }

    /// `size`: -1 till all are made.
    pub fn size(&self) -> i32 {
        if self.done { self.items.len() as i32 } else { -1 }
    }

    pub fn page(&mut self, from: usize, size: usize, env: &Env) -> Vec<Item> {
        (from..from + size).map_while(|i| self.get(i, env).cloned()).collect()
    }
}
