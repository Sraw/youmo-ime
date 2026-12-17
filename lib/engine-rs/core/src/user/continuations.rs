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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::u16s;

    const LEAST: i32 = 3;

    fn phrases(all: &[(&str, i32, i32)]) -> Continuations {
        let mut c = Continuations::default();
        for &(text, count, day) in all {
            c.set(&u16s(text), count, day, LEAST);
        }
        c
    }

    // (whole, rest) after [before], its words starting at [starts], [last] put in last
    fn found(c: &Continuations, before: &str, starts: &[i32], last: &str, limit: usize) -> Vec<(String, String)> {
        let text = |t: &[u16]| String::from_utf16_lossy(t);
        c.find(&u16s(before), starts, &u16s(last), limit, &|_| true)
            .iter()
            .map(|f| (text(&f.whole), text(&f.rest)))
            .collect()
    }

    fn rests(c: &Continuations, before: &str, starts: &[i32], last: &str, limit: usize) -> Vec<String> {
        found(c, before, starts, last, limit).into_iter().map(|f| f.1).collect()
    }

    #[test]
    fn a_phrases_rest_follows_its_start_from_a_words_start_on() {
        let c = phrases(&[("你好呀亲爱的", 3, 5)]);
        let rows: [(&str, &[i32], &str, &[&str]); 11] = [
            ("你", &[0], "你", &["好呀亲爱的"]),
            ("你好", &[0], "你好", &["呀亲爱的"]),
            ("你好", &[0, 1], "好", &["呀亲爱的"]),
            ("你好呀", &[0, 2], "呀", &["亲爱的"]),
            ("谢谢你", &[0, 2], "你", &["好呀亲爱的"]),
            // 你 is no word's start there
            ("迷你", &[0], "迷你", &[]),
            // a start inside the last word does not cover it
            ("迷你", &[0, 1], "迷你", &[]),
            // the last word's own start, where the split put it in another
            ("谢你", &[0], "你", &["好呀亲爱的"]),
            // one character left is a word's 联想's
            ("你好呀亲爱", &[0, 2, 3], "亲爱", &[]),
            ("你好呀亲爱的", &[0, 2, 3], "亲爱的", &[]),
            ("", &[0], "", &[]),
        ];
        for (before, starts, last, want) in rows {
            assert_eq!(rests(&c, before, starts, last, LIMIT), want, "{before} {starts:?} {last}");
        }
    }

    #[test]
    fn the_most_used_phrases_come_first_then_the_last_used_two_at_most() {
        let c = phrases(&[("你好呀亲爱的", 3, 5), ("你在哪里呀", 3, 9), ("你吃了吗", 5, 1)]);
        assert_eq!(rests(&c, "你", &[0], "你", LIMIT), ["吃了吗", "在哪里呀"]);
        assert_eq!(rests(&c, "你", &[0], "你", 3), ["吃了吗", "在哪里呀", "好呀亲爱的"]);
        assert_eq!(rests(&c, "你", &[0], "你", 1), ["吃了吗"]);
    }

    #[test]
    fn a_phrase_used_too_little_or_not_offered_is_not_gone_on_with() {
        let mut c = phrases(&[("你好呀亲爱的", 3, 5)]);
        let whole = u16s("你好呀亲爱的");
        assert!(c.find(&u16s("你"), &[0], &u16s("你"), LIMIT, &|w| w != whole).is_empty());
        c.set(&whole, 2, 5, LEAST);
        assert!(c.of(&whole).is_none() && c.is_empty());
        c.set(&whole, 3, 5, LEAST);
        c.clear();
        assert!(c.is_empty());
    }

    #[test]
    fn a_phrase_starting_twice_goes_on_from_its_longest_start() {
        let c = phrases(&[("好呀好呀好的", 3, 5)]);
        assert_eq!(found(&c, "好呀好呀", &[0, 2], "好呀", 2), [("好呀好呀好的".to_string(), "好的".to_string())]);
    }

    #[test]
    fn two_phrases_of_one_rest_are_one_candidate_the_one_used_most() {
        for (count, whole) in [(5, "好呀亲爱的"), (3, "你好呀亲爱的")] {
            let c = phrases(&[("你好呀亲爱的", 3, 5), ("好呀亲爱的", count, 1)]);
            assert_eq!(found(&c, "你好呀", &[0, 1, 2], "呀", 2), [(whole.to_string(), "亲爱的".to_string())]);
        }
    }

    #[test]
    fn the_tail_a_phrase_may_start_in_is_twelve_characters_none_cut_in_two() {
        let t = |s: &str| String::from_utf16_lossy(tail(&u16s(s)));
        assert_eq!(t("你好"), "你好");
        assert_eq!(t(&"一".repeat(20)), "一".repeat(12));
        let ext = format!("𠀀{}", "好".repeat(11));
        assert_eq!(t(&ext), ext);
        assert_eq!(t(&format!("𠀀{}", "好".repeat(12))), "好".repeat(12));
    }
}
