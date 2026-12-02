// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::learn::phrases;
use crate::text::{Text, code_point_count, code_points};
use std::collections::{HashMap, HashSet};

/// One character left is a word's 联想's, not a phrase's.
pub const MIN_REST: usize = 2;
/// Phrases offered in one place at most, so the first page keeps the words.
pub const LIMIT: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Phrase {
    pub text: Text,
    pub count: i32,
    pub last_day: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub whole: Text,
    pub rest: Text,
    pub count: i32,
}

fn is_low_surrogate(c: u16) -> bool {
    (0xDC00..0xE000).contains(&c)
}

fn is_high_surrogate(c: u16) -> bool {
    (0xD800..0xDC00).contains(&c)
}

fn first_code_point(text: &[u16]) -> u32 {
    code_points(text).next().unwrap_or(0)
}

/// The whole phrases committed often enough to go on with, by their first character (`Continuations`): after text
/// ending with a phrase's start from a word's start on, its rest (two characters or more) is offered first.
#[derive(Clone, Debug, Default)]
pub struct Continuations {
    by_first: HashMap<u32, HashMap<Text, Phrase>>,
}

impl Continuations {
    pub fn is_empty(&self) -> bool {
        self.by_first.is_empty()
    }

    pub fn clear(&mut self) {
        self.by_first.clear();
    }

    /// [text] used whole [count] times, last on [last_day]; offered while [count] is at least [least].
    pub fn set(&mut self, text: &[u16], count: i32, last_day: i32, least: i32) {
        if text.is_empty() {
            return;
        }
        let first = first_code_point(text);
        if count >= least {
            self.by_first
                .entry(first)
                .or_default()
                .insert(text.to_vec(), Phrase { text: text.to_vec(), count, last_day });
        } else if let Some(those) = self.by_first.get_mut(&first) {
            those.remove(text);
            if those.is_empty() {
                self.by_first.remove(&first);
            }
        }
    }

    pub fn of(&self, text: &[u16]) -> Option<&Phrase> {
        if text.is_empty() { None } else { self.by_first.get(&first_code_point(text))?.get(text) }
    }

    /// What may follow [before] with words at [starts] (ascending), [last] the word put in last: at most [limit]
    /// phrases, most used then latest, each [offered], from its longest start.
    pub fn find(
        &self,
        before: &[u16],
        starts: &[i32],
        last: &[u16],
        limit: usize,
        offered: &dyn Fn(&[u16]) -> bool,
    ) -> Vec<Found> {
        if self.by_first.is_empty() || before.is_empty() || limit == 0 {
            return Vec::new();
        }
        let latest = before.len() as i32 - last.len() as i32;
        let mut found: HashMap<Text, Found> = HashMap::new();
        // the last word's own start too, where the split put it in another
        let mut starting = starts.to_vec();
        if !last.is_empty() && before.ends_with(last) {
            starting.push(latest);
        }
        let mut froms: Vec<i32> = starting
            .into_iter()
            .filter(|&at| {
                at >= 0 && at <= latest && (at as usize) < before.len() && !is_low_surrogate(before[at as usize])
            })
            .collect::<HashSet<_>>()
            .into_iter()
            .collect();
        froms.sort_unstable();
        for at in froms {
            let from = &before[at as usize..];
            if code_point_count(from) > phrases::MAX - MIN_REST {
                continue;
            }
            let Some(those) = self.by_first.get(&first_code_point(from)) else { continue };
            for p in those.values() {
                let rest: &[u16] = if p.text.starts_with(from) { &p.text[from.len()..] } else { &[] };
                if !found.contains_key(&p.text) && code_point_count(rest) >= MIN_REST && offered(&p.text) {
                    found.insert(p.text.clone(), Found { whole: p.text.clone(), rest: rest.to_vec(), count: p.count });
                }
            }
        }
        let mut all: Vec<Found> = found.into_values().collect();
        // two phrases of the same rest are one candidate: the one used most
        all.sort_by(|a, b| {
            b.count
                .cmp(&a.count)
                .then_with(|| self.last_day_of(&b.whole).cmp(&self.last_day_of(&a.whole)))
                .then_with(|| a.whole.cmp(&b.whole))
        });
        let mut rests = HashSet::new();
        all.retain(|f| rests.insert(f.rest.clone()));
        all.truncate(limit);
        all
    }

    fn last_day_of(&self, whole: &[u16]) -> i32 {
        self.of(whole).map_or(0, |p| p.last_day)
    }
}

/// The end of [text] a phrase's start may be in: no longer than a phrase in code points, no character cut in two.
pub fn tail(text: &[u16]) -> &[u16] {
    let mut start = text.len();
    let mut taken = 0;
    while start > 0 && taken < phrases::MAX {
        let pair = start >= 2 && is_low_surrogate(text[start - 1]) && is_high_surrogate(text[start - 2]);
        start -= if pair { 2 } else { 1 };
        taken += 1;
    }
    &text[start..]
}
