// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use crate::phrase::Phrase;
use crate::text::Text;

/// A pair of code and text, as the Kotlin side's `Pair<String, String>`.
pub type Coded = (Vec<u16>, Vec<u16>);

/// A candidate (`TableSession.Item`): a table entry ([index]), an outside word, an [emoji], or a custom [phrase]; a
/// [pinyin] entry's [code] is its pinyin without the marker.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub code: Vec<u16>,
    pub text: Vec<u16>,
    pub index: Option<usize>,
    pub pinyin: bool,
    pub emoji: bool,
    pub phrase: Option<Phrase>,
}

impl Item {
    /// An outside word under its code.
    pub fn outside((code, text): Coded) -> Self {
        Item { code, text, index: None, pinyin: false, emoji: false, phrase: None }
    }

    /// `asText`: put in as it reads, nothing learned of it.
    pub fn as_text(&self) -> bool {
        self.emoji || self.phrase.is_some()
    }

    pub fn in_table(&self) -> bool {
        self.index.is_some()
    }
}

/// `entryItem`: the table's entry [index] as a candidate.
pub fn entry_item(table: &TableDictionary, index: usize) -> Item {
    let code = table.code(index);
    let pinyin = table.is_pinyin(index);
    let code = if pinyin { code[1..].to_vec() } else { code };
    Item { code, text: table.text(index), index: Some(index), pinyin, emoji: false, phrase: None }
}

// a ranking key: group, code length, from outside the table, position
pub(crate) const GROUP_SHIFT: u32 = 62;
pub(crate) const LENGTH_SHIFT: u32 = 54;
pub(crate) const OUTSIDE_SHIFT: u32 = 32;
pub(crate) const MAX_LENGTH: i64 = 0xff;
pub(crate) const POSITION_MASK: i64 = 0xffff_ffff;

/// A code's candidates as ranking positions (`table/Found.kt`): saved phrases, the table's entries (first [coded]
/// by code, the rest by pinyin), the shared words, then what the merged order added.
pub(crate) struct Found {
    pub saved: Vec<Item>,
    pub entries: Vec<usize>,
    pub coded: usize,
    /// The coded ones are a wildcard's guesses at what is pinyin too (五笔拼音's zai): after the spelt, none the table's own.
    pub guessed: bool,
    pub others: Vec<Item>,
    pub tail: Vec<Item>,
}

impl Found {
    pub fn new(saved: Vec<Item>, entries: Vec<usize>, coded: usize, others: Vec<Item>) -> Self {
        Found { saved, entries, coded, guessed: false, others, tail: Vec::new() }
    }

    fn shared_from(&self) -> usize {
        self.saved.len() + self.entries.len()
    }

    pub fn size(&self) -> usize {
        self.shared_from() + self.others.len()
    }

    pub fn add_tail(&mut self, item: Item) -> usize {
        self.tail.push(item);
        self.size() + self.tail.len() - 1
    }

    pub fn item(&self, at: usize) -> Option<&Item> {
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

    pub fn spelt(&self, at: usize) -> bool {
        (self.saved.len() + self.coded..self.shared_from()).contains(&at)
    }

    pub fn guess(&self, at: usize) -> bool {
        self.guessed && (self.saved.len()..self.saved.len() + self.coded).contains(&at)
    }

    /// The table's own under the code itself.
    pub fn own(&self, at: usize) -> bool {
        self.item(at).is_none() && !self.spelt(at) && !self.guess(at)
    }

    pub fn entry(&self, at: usize) -> usize {
        self.entries[at - self.saved.len()]
    }

    pub fn text(&self, at: usize, table: &TableDictionary) -> Text {
        match self.item(at) {
            Some(i) => i.text.clone(),
            None => table.text(self.entry(at)),
        }
    }

    // the text at [at]: its length and first unit, read without copying it
    fn starts(&self, at: usize, table: &TableDictionary) -> (usize, Option<u16>) {
        match self.item(at) {
            Some(i) => (i.text.len(), i.text.first().copied()),
            None => {
                let (t, e) = (table.table(), self.entry(at));
                let n = t.text_length(e);
                (n, (n > 0).then(|| t.text_char(e, 0)))
            }
        }
    }

    fn text_is(&self, at: usize, text: &[u16], table: &TableDictionary) -> bool {
        match self.item(at) {
            Some(i) => i.text == text,
            None => table.table().text_is(self.entry(at), text),
        }
    }

    /// `Longer.item`: the candidate at [at].
    pub fn candidate(&self, at: usize, table: &TableDictionary) -> Item {
        match self.item(at) {
            Some(item) => item.clone(),
            None => entry_item(table, self.entry(at)),
        }
    }
}

/// The table's candidates in sorted order with the merged dictionaries' longer-code words merged in lazily
/// (`table/MergedOrder.kt`).
pub(crate) struct MergedOrder<'s> {
    sorted: Vec<usize>,
    keys: Vec<i64>,
    tail: Box<dyn Iterator<Item = Item> + 's>,
    sort_by_code_length: bool,
    positions: Vec<usize>,
    sorted_at: usize,
    pending: Option<Item>,
}

impl<'s> MergedOrder<'s> {
    /// [keys] sorted, their positions the order of the table's own.
    pub fn new(keys: Vec<i64>, tail: Box<dyn Iterator<Item = Item> + 's>, sort_by_code_length: bool) -> Self {
        MergedOrder {
            sorted: keys.iter().map(|k| (k & POSITION_MASK) as usize).collect(),
            keys,
            tail,
            sort_by_code_length,
            positions: Vec::new(),
            sorted_at: 0,
            pending: None,
        }
    }

    pub fn get(&mut self, k: usize, found: &mut Found) -> Option<usize> {
        while self.positions.len() <= k && self.step(found) {}
        self.positions.get(k).copied()
    }

    pub fn prefix(&mut self, count: usize, found: &mut Found) -> Vec<usize> {
        if count > 0 {
            self.get(count - 1, found);
        }
        self.positions[..count.min(self.positions.len())].to_vec()
    }

    pub fn index_of_first(&mut self, found: &mut Found, predicate: impl Fn(&Found, usize) -> bool) -> usize {
        let mut k = 0;
        loop {
            match self.get(k, found) {
                None => return k,
                Some(at) if predicate(found, at) => return k,
                _ => k += 1,
            }
        }
    }

    /// `first`: the first of the sorted [matching] takes, or [outside] if it sorts before that; None for neither.
    pub fn first(
        &self,
        found: &mut Found,
        matching: impl Fn(&Found, usize) -> bool,
        outside: Option<Item>,
    ) -> Option<usize> {
        let k = self.sorted.iter().position(|&at| matching(found, at));
        self.earlier(found, k, outside)
    }

    /// [first](Self::first) of each of [wanted] (a text, and its merged word), none of what pinyin spelt: the sorted
    /// read once for them all, as one key's are thousands.
    pub fn firsts(&self, found: &mut Found, table: &TableDictionary, wanted: Vec<(Text, Option<Item>)>) -> Vec<usize> {
        let mut places: Vec<Option<usize>> = vec![None; wanted.len()];
        let mut left = wanted.len();
        for (k, &at) in self.sorted.iter().enumerate().filter(|&(_, &at)| !found.spelt(at)) {
            if left == 0 {
                break;
            }
            let (length, first) = found.starts(at, table);
            for ((t, _), place) in wanted.iter().zip(&mut places) {
                if place.is_none() && t.len() == length && t.first().copied() == first && found.text_is(at, t, table) {
                    *place = Some(k);
                    left -= 1;
                }
            }
        }
        let wanted = wanted.into_iter().zip(places);
        wanted.filter_map(|((_, outside), k)| self.earlier(found, k, outside)).collect()
    }

    // the sorted's [k]th, or [outside] where that goes before it
    fn earlier(&self, found: &mut Found, k: Option<usize>, outside: Option<Item>) -> Option<usize> {
        match (k, outside) {
            (None, outside) => outside.map(|o| found.add_tail(o)),
            (Some(k), Some(o)) if self.before(self.keys[k], &o) => Some(found.add_tail(o)),
            (Some(k), _) => Some(self.sorted[k]),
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
            Some(_) => found.add_tail(self.pending.take().expect("a pending word")),
            None => return false,
        };
        self.positions.push(at);
        true
    }
}
