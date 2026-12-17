// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `LongPlacing`: where the sentences of the user's dictionary go among a pinyin session's candidates.

use super::{ById, Cand, cand};
use crate::learn::habit_ranker::Tier;
use crate::pinyin::NineKeyLetters;
use crate::pinyin::ZhuyinKeys;
use crate::text::lossy;
use crate::user::Entry;
use crate::user::long_completions::Completion;
use crate::user::long_words;
use crate::util::LinkedMap;

/// `SHOWN`: a sentence or two; more would push the words typed off the first page.
pub const SHOWN: usize = 2;

// the keyed keyboards' keys stand for a score of readings each: an import's start must be typed further
const KEYED_IMPORTS: i32 = 4;

/// `importsTyped`.
pub fn imports_typed(letters: Option<&NineKeyLetters>) -> i32 {
    match letters {
        // by value: a session holds its own copy of the letters, where Kotlin's holds DACHEN itself
        Some(l) if l != ZhuyinKeys::dachen() => KEYED_IMPORTS,
        _ => long_words::TYPED,
    }
}

/// `LongPlacing.Shown`: a sentence shown whole, its [tier] if pinned or picked first.
#[derive(Clone, Debug)]
pub struct Shown {
    pub entry: Entry,
    pub tier: Option<Tier>,
}

/// `place`: [list] with [long] put in as candidates to [rest].
pub fn place(
    list: &[Cand],
    pin_first: bool,
    long: &[Completion],
    rest: usize,
    pinned: Option<&str>,
    first_here: Option<&str>,
) -> (Vec<Cand>, LinkedMap<ById, Shown>) {
    let mut shown = LinkedMap::new();
    if long.is_empty() {
        return (list.to_vec(), shown);
    }
    let score = list.first().map_or(0.0, |c| c.score);
    let mut keys = Vec::new();
    for l in long {
        let text = lossy(&l.entry.text);
        if list.iter().any(|c| c.text == text) {
            continue;
        }
        let tier = if Some(text.as_str()) == pinned {
            Some(Tier::Pinned)
        } else if Some(text.as_str()) == first_here {
            Some(Tier::FirstHere)
        } else {
            None
        };
        let c = cand(text, rest, score, vec![l.id], vec![rest]);
        keys.push(c.clone());
        shown.insert(ById(c), Shown { entry: l.entry.clone(), tier });
    }
    let (front, after): (Vec<Cand>, Vec<Cand>) =
        keys.into_iter().partition(|c| shown.get(&ById(c.clone())).is_some_and(|s| s.tier.is_some()));
    let first = if pin_first { list.len().min(1) } else { 0 };
    let second = list.len().min(1).max(first);
    let mut out = list[..first].to_vec();
    out.extend(front);
    out.extend_from_slice(&list[first..second]);
    out.extend(after);
    out.extend_from_slice(&list[second..]);
    (out, shown)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pinyin::syllables;
    use crate::text::u16s;

    #[test]
    fn dachen_types_imports_as_pinyin_does() {
        let copy = ZhuyinKeys::dachen().clone();
        assert_eq!(imports_typed(Some(&copy)), long_words::TYPED);
        assert_eq!(imports_typed(Some(ZhuyinKeys::nine())), KEYED_IMPORTS);
        assert_eq!(imports_typed(None), long_words::TYPED);
    }

    const REST: usize = 10;

    fn read(texts: &[&str]) -> Vec<Cand> {
        texts.iter().map(|t| cand(t.to_string(), REST, 0.0, vec![0], vec![REST])).collect()
    }

    // 你你你你你 and 呢呢呢呢呢 put in [list]: the texts, then those shown as the user's with their tier
    fn placed(list: &[&str], pin_first: bool, pinned: Option<&str>, here: Option<&str>) -> (String, Vec<String>) {
        let long: Vec<Completion> = ["你你你你你", "呢呢呢呢呢"]
            .iter()
            .enumerate()
            .map(|(id, t)| Completion {
                id: id as i32,
                entry: Entry::new(u16s(t), vec![syllables().id("ni"); 5]),
                mine: true,
                count: 1.0,
            })
            .collect();
        let (list, shown) = place(&read(list), pin_first, &long, REST, pinned, here);
        let texts: Vec<&str> = list.iter().map(|c| c.text.as_str()).collect();
        let shown = shown.iter().map(|(c, s)| format!("{} {:?}", c.0.text, s.tier)).collect();
        (texts.join(" "), shown)
    }

    #[test]
    fn a_sentence_goes_second_or_first_as_a_habit_would_put_a_word() {
        let (ni, ne) = (Some("你你你你你"), Some("呢呢呢呢呢"));
        let read = ["你", "尼"];
        let plain = ["你你你你你 None", "呢呢呢呢呢 None"];
        let rows: [(&str, _, &str, [&str; 2]); 5] = [
            ("none pinned", placed(&read, false, None, None), "你 你你你你你 呢呢呢呢呢 尼", plain),
            ("the first read pinned", placed(&read, true, None, None), "你 你你你你你 呢呢呢呢呢 尼", plain),
            (
                "a pinned sentence goes first",
                placed(&read, false, ne, None),
                "呢呢呢呢呢 你 你你你你你 尼",
                ["你你你你你 None", "呢呢呢呢呢 Some(Pinned)"],
            ),
            (
                "picked first under these keys: after a pinned word",
                placed(&read, true, None, ne),
                "你 呢呢呢呢呢 你你你你你 尼",
                ["你你你你你 None", "呢呢呢呢呢 Some(FirstHere)"],
            ),
            (
                "nothing read, a pin said",
                placed(&[], true, ni, None),
                "你你你你你 呢呢呢呢呢",
                ["你你你你你 Some(Pinned)", "呢呢呢呢呢 None"],
            ),
        ];
        for (why, (list, shown), want, tiers) in rows {
            assert_eq!((list.as_str(), shown), (want, tiers.map(str::to_string).to_vec()), "{why}");
        }
    }

    #[test]
    fn a_sentence_already_read_is_not_offered_twice() {
        let (list, shown) = placed(&["你", "你你你你你"], false, None, None);
        assert_eq!((list.as_str(), shown), ("你 呢呢呢呢呢 你你你你你", vec!["呢呢呢呢呢 None".to_string()]));
    }
}
