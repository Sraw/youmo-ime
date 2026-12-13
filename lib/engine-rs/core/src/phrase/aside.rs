// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Chaizi, PartsLookup};
use crate::util::LinkedMap;

/// Where emoji go among pinyin and table candidates (`EmojiCandidates.kt`): the first candidate's
/// ([`EmojiData::of`](super::EmojiData::of)), at most [MAX](Self::MAX), after the first [AFTER](Self::AFTER); never
/// learned.
pub struct EmojiCandidates;

impl EmojiCandidates {
    pub const AFTER: usize = 2;
    pub const MAX: usize = 2;

    /// `place`: none if the first is not [whole] (a word from the input's start) or all are listed already.
    pub fn place<T: Clone>(
        candidates: &[T],
        emoji: &dyn Fn(&str) -> Vec<String>,
        text: impl Fn(&T) -> &str,
        whole: impl Fn(&T) -> bool,
        make: impl Fn(&str) -> T,
    ) -> Vec<T> {
        let none = |_: &str| Vec::new();
        Self::placed(candidates, candidates.first(), emoji, text, whole, &none, &none, |_| false, make).0
    }

    /// `placed`: [candidates] with [of]'s emoji after the first [AFTER](Self::AFTER), plus the emoji added. A word
    /// [lifted] to the emoji's place keeps it, the emoji right after: the user's habit beats an aside.
    #[allow(clippy::too_many_arguments)]
    pub fn placed<T: Clone>(
        candidates: &[T],
        of: Option<&T>,
        emoji: &dyn Fn(&str) -> Vec<String>,
        text: impl Fn(&T) -> &str,
        whole: impl Fn(&T) -> bool,
        phrases: &dyn Fn(&str) -> Vec<String>,
        symbols: &dyn Fn(&str) -> Vec<String>,
        lifted: impl Fn(&T) -> bool,
        make: impl Fn(&str) -> T,
    ) -> (Vec<T>, Vec<String>) {
        let Some(first) = of.filter(|f| whole(f)) else { return (candidates.to_vec(), Vec::new()) };
        let added = Self::pick(text(first), emoji, phrases, symbols, |e| candidates.iter().any(|c| text(c) == e));
        if added.is_empty() {
            return (candidates.to_vec(), added);
        }
        // the lifted words are one run (HabitRanker.raise): the emoji go after it, never inside
        let n = candidates.len();
        let mut at = (Self::AFTER..=(Self::AFTER + 1).min(n.saturating_sub(1)))
            .find(|&i| lifted(&candidates[i]))
            .unwrap_or(Self::AFTER.min(n));
        while at < n && lifted(&candidates[at]) {
            at += 1;
        }
        let mut out = candidates[..at].to_vec();
        out.extend(added.iter().map(|e| make(e)));
        out.extend_from_slice(&candidates[at..]);
        (out, added)
    }

    /// `pick`: [word]'s emoji to list (at most [MAX](Self::MAX), none [listed] already), preceded by the built-in
    /// phrases it stands for (日期's dates), so methods without `rq` get them too, then by the [symbols] it names.
    pub fn pick(
        word: &str,
        emoji: &dyn Fn(&str) -> Vec<String>,
        phrases: &dyn Fn(&str) -> Vec<String>,
        symbols: &dyn Fn(&str) -> Vec<String>,
        listed: impl Fn(&str) -> bool,
    ) -> Vec<String> {
        let mut out: Vec<String> = phrases(word).into_iter().filter(|p| !listed(p)).collect();
        let phrased = out.len();
        for s in symbols(word).into_iter().take(super::Symbols::MAX) {
            if !listed(&s) && !out.contains(&s) {
                out.push(s);
            }
        }
        let mut emoji: Vec<String> =
            emoji(word).into_iter().take(Self::MAX + Self::AFTER).filter(|e| !listed(e)).collect();
        // against the symbols only: with them off the list is the Kotlin engine's, which keeps an emoji a phrase repeats
        emoji.retain(|e| !out[phrased..].contains(e));
        out.extend(emoji.into_iter().take(Self::MAX));
        out
    }
}

/// `AsideCandidates.Placed`: [aside], the set-aside candidates by text, each with its hint (a character's reading).
pub struct Placed<T> {
    pub candidates: Vec<T>,
    pub aside: Vec<(String, String)>,
}

/// What pinyin lists beside the input's readings (`AsideCandidates.kt`): the first reading's emoji, and after
/// [`PartsLookup::key`] the characters spelled by their parts.
pub struct AsideCandidates;

const VOWELS: &str = "aeiou";

impl AsideCandidates {
    /// `place`: [read] with emoji and symbols (of [first], read's own first if None, after a word [lifted]) and
    /// part-spelled characters placed among them; [chaizi] None where none is looked up.
    #[allow(clippy::too_many_arguments)]
    pub fn place<T: Clone>(
        read: &[T],
        key: &str,
        emoji: &dyn Fn(&str) -> Vec<String>,
        symbols: &dyn Fn(&str) -> Vec<String>,
        chaizi: Option<&dyn PartsLookup>,
        text: impl Fn(&T) -> &str,
        whole: impl Fn(&T) -> bool,
        make: impl Fn(&str) -> T,
        phrases: &dyn Fn(&str) -> Vec<String>,
        first: Option<Option<&T>>,
        lifted: impl Fn(&T) -> bool,
    ) -> Placed<T> {
        let mut key16 = key.encode_utf16();
        let lead = key16.next();
        let second = key16.next();
        // ; is 微软双拼's ing
        let parts = match chaizi {
            Some(c) if lead == Some(c.key()) => c.of(&c.read(&key[key.chars().next().map_or(0, char::len_utf8)..])),
            _ => Vec::new(),
        };
        if parts.is_empty() {
            let of = first.unwrap_or_else(|| read.first());
            let (with_emoji, added) =
                EmojiCandidates::placed(read, of, emoji, text, whole, phrases, symbols, lifted, make);
            return Placed { candidates: with_emoji, aside: added.into_iter().map(|a| (a, String::new())).collect() };
        }
        // no emoji for u… readings (slips); but u before a vowel may be a slip for y (uao): reading first, then characters
        let others: Vec<&T> = read.iter().filter(|c| !parts.iter().any(|p| p.0 == text(c))).collect();
        let at = if chaizi.map(|c| c.key()) == Some(Chaizi::KEY)
            && second.is_some_and(|s| s < 128 && VOWELS.contains(s as u8 as char))
        {
            1.min(others.len())
        } else {
            0
        };
        let mut candidates: Vec<T> = others[..at].iter().map(|&c| c.clone()).collect();
        candidates.extend(parts.iter().map(|p| make(&p.0)));
        candidates.extend(others[at..].iter().map(|&c| c.clone()));
        let mut aside: LinkedMap<String, String> = LinkedMap::new();
        for (t, hint) in parts {
            aside.insert(t, hint);
        }
        Placed { candidates, aside: aside.iter().map(|(k, v)| (k.clone(), v.clone())).collect() }
    }
}

#[cfg(test)]
mod tests {
    use super::EmojiCandidates;

    fn of(map: &'static [(&'static str, &'static [&'static str])]) -> impl Fn(&str) -> Vec<String> {
        move |w: &str| {
            map.iter().find(|(k, _)| *k == w).map_or(Vec::new(), |(_, v)| v.iter().map(|s| s.to_string()).collect())
        }
    }

    #[test]
    fn symbols_go_after_the_phrases_and_before_the_emoji_at_most_three_and_none_twice() {
        let emoji = of(&[("加号", &["➕", "+", "🙂"])]);
        let symbols = of(&[("加号", &["+", "＋", "∔", "⊕"])]);
        let phrases = of(&[("加号", &["加號"])]);
        let picked = EmojiCandidates::pick("加号", &emoji, &phrases, &symbols, |t| t == "∔");
        assert_eq!(picked, ["加號", "+", "＋", "➕", "🙂"]);
        let none = |_: &str| Vec::new();
        assert_eq!(EmojiCandidates::pick("加号", &emoji, &none, &none, |_| false), ["➕", "+"]);
    }

    #[test]
    fn symbols_are_placed_as_emoji_after_the_first_two() {
        let words = ["加号", "家好", "加好"];
        let symbols = of(&[("加号", &["+"])]);
        let none = |_: &str| Vec::new();
        let (list, added) = EmojiCandidates::placed(
            &words,
            words.first(),
            &none,
            |w: &&str| *w,
            |_| true,
            &none,
            &symbols,
            |_| false,
            |t: &str| -> &str { if t == "+" { "+" } else { "?" } },
        );
        assert_eq!(list, ["加号", "家好", "+", "加好"]);
        assert_eq!(added, ["+"]);
    }
}
