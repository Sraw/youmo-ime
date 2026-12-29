// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `Enforced`: what the user's sentences keep (pins, firsts after the word before, sole hand-added words over a
//! stretch replace the decoder's words there); scores stay the decoder's.

use super::{Cand, cand};
use crate::data::NO_WORD;
use crate::text::{Text, lossy, u16s};
use crate::util::LinkedMap;
use std::collections::{HashMap, HashSet};

/// `Enforced.Kind`, in the order that wins for the same stretch.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Pin,
    First,
    Added,
}

/// `Enforced.Item`: [words] over the graph from [from] to [to]; a first after [prev], or anywhere (None).
#[derive(Clone, Debug)]
pub struct Item {
    pub from: usize,
    pub to: usize,
    pub words: Vec<i32>,
    pub ends: Vec<usize>,
    pub text: Text,
    pub prev: Option<Text>,
    pub kind: Kind,
}

type TextOf<'a> = &'a dyn Fn(i32) -> Text;

/// `apply`: [sentences] with [items] put in where both ends are word boundaries, texts deduplicated.
pub fn apply(sentences: &[Cand], items: &[Item], prev: &[u16], text: TextOf, start: usize) -> Vec<Cand> {
    if items.is_empty() {
        return sentences.to_vec();
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for s in sentences {
        let mut c = s.clone();
        for item in applying(s, items, prev, text, start) {
            c = put(&c, &item, text, start);
        }
        if seen.insert(c.text.clone()) {
            out.push(c);
        }
    }
    out
}

/// `holding`: [s] with [items] put in, if one applying to it is now in place, put in or there already: a sentence
/// with the user's word. Else None.
pub fn holding(s: &Cand, items: &[Item], prev: &[u16], text: TextOf, start: usize) -> Option<Cand> {
    let applying = applying(s, items, prev, text, start);
    let mut c = s.clone();
    for item in &applying {
        c = put(&c, item, text, start);
    }
    applying.iter().any(|it| in_place(&c, it, text, start)).then_some(c)
}

/// `inPlace`: whether [c] has [item]'s words over its stretch.
pub fn in_place(c: &Cand, item: &Item, text: TextOf, start: usize) -> bool {
    span(c, item, text, start).is_some_and(|(i, j)| c.words[i..=j] == item.words[..])
}

/// `othersGoIn`: whether of [more] one takes in an item not in place in the decoder's [first]: one there already
/// leaves the list as read only if none would go in elsewhere.
pub fn others_go_in(first: &Cand, more: &[Cand], items: &[Item], prev: &[u16], text: TextOf, start: usize) -> bool {
    more.iter().any(|m| applying(m, items, prev, text, start).iter().any(|it| !in_place(first, it, text, start)))
}

/// `inBlocks`: [list] with those of [with] texts ahead of those of [without] texts, each in its own order, in the
/// places the two held; the rest stay where they are.
pub fn in_blocks(list: &mut [Cand], with: &HashSet<String>, without: &HashSet<String>) {
    let at: Vec<usize> =
        (0..list.len()).filter(|&i| with.contains(&list[i].text) || without.contains(&list[i].text)).collect();
    let mut moved: Vec<Cand> = at.iter().map(|&i| list[i].clone()).filter(|c| with.contains(&c.text)).collect();
    moved.extend(at.iter().map(|&i| list[i].clone()).filter(|c| !with.contains(&c.text)));
    for (&i, c) in at.iter().zip(moved) {
        list[i] = c;
    }
}

fn word_text(word: i32, text: TextOf) -> Option<Text> {
    if word == NO_WORD { None } else { Some(text(word)) }
}

// the items applying to [s], left to right, settled among those alone
fn applying(s: &Cand, items: &[Item], prev: &[u16], text: TextOf, start: usize) -> Vec<Item> {
    let bounded: Vec<&Item> =
        items.iter().filter(|it| (it.from == start || s.ends.contains(&it.from)) && s.ends.contains(&it.to)).collect();
    // the word before each place: the sentence's, or the last of an item ending there
    let mut before: HashMap<usize, HashSet<Text>> = HashMap::new();
    let mut saw = |at: usize, word: Option<Text>| {
        if let Some(w) = word {
            before.entry(at).or_default().insert(w);
        }
    };
    saw(start, Some(prev.to_vec()));
    for i in 0..s.ends.len() {
        saw(s.ends[i], word_text(s.words[i], text));
    }
    // a first after a pin or added word: only one that stands
    let anywhere = settle(bounded.iter().filter(|it| it.prev.is_none()).map(|it| (*it).clone()).collect());
    for item in &anywhere {
        saw(item.to, word_text(*item.words.last().expect("a word"), text));
    }
    let mut all = anywhere;
    for it in &bounded {
        if let Some(p) = &it.prev
            && before.get(&it.from).is_some_and(|b| b.contains(p))
        {
            all.push((*it).clone());
        }
    }
    let mut out = settle(all);
    out.sort_by_key(|it| it.from);
    out
}

/// `settle`: overlapping stretches drop both; one stretch keeps the stronger kind.
pub fn settle(items: Vec<Item>) -> Vec<Item> {
    if items.len() < 2 {
        return items;
    }
    let mut by_span: LinkedMap<(usize, usize), Vec<Item>> = LinkedMap::new();
    for it in items {
        by_span.entry_or((it.from, it.to), Vec::new).push(it);
    }
    let spans: Vec<(usize, usize)> = by_span.keys().copied().collect();
    let mut out = Vec::new();
    for (span, here) in by_span.iter() {
        if spans.iter().any(|it| it != span && it.0 < span.1 && span.0 < it.1) {
            continue;
        }
        let best = here.iter().map(|it| it.kind).min().expect("an item");
        out.push(here.iter().find(|it| it.kind == best).expect("the best").clone());
    }
    out
}

// [c]'s words over [item]'s stretch, first and last, if both ends are boundaries and, for a first, its prev matches
fn span(c: &Cand, item: &Item, text: TextOf, start: usize) -> Option<(usize, usize)> {
    let i = if item.from == start { 0 } else { c.ends.iter().position(|&e| e == item.from).map_or(0, |p| p + 1) };
    let j = c.ends.iter().position(|&e| e == item.to).map_or(-1, |p| p as i64);
    if i == 0 && item.from != start || j < i as i64 {
        return None;
    }
    if let Some(p) = &item.prev
        && i > 0
        && Some(p) != word_text(c.words[i - 1], text).as_ref()
    {
        return None;
    }
    Some((i, j as usize))
}

// [item] in place of [c]'s words over its stretch, if both ends are boundaries and, for a first, its prev matches
fn put(c: &Cand, item: &Item, text: TextOf, start: usize) -> Cand {
    let Some((i, j)) = span(c, item, text, start) else { return c.clone() };
    if c.words[i..=j] == item.words[..] {
        return c.clone();
    }
    let ctext = u16s(&c.text);
    let Some(text_start) = text_offset(c, &ctext, i, text) else { return c.clone() };
    let Some(text_end) = text_offset(c, &ctext, j + 1, text) else { return c.clone() };
    let mut t = ctext[..text_start].to_vec();
    t.extend_from_slice(&item.text);
    t.extend_from_slice(&ctext[text_end..]);
    let mut words = c.words[..i].to_vec();
    words.extend_from_slice(&item.words);
    words.extend_from_slice(&c.words[j + 1..]);
    let mut ends = c.ends[..i].to_vec();
    ends.extend_from_slice(&item.ends);
    ends.extend_from_slice(&c.ends[j + 1..]);
    cand(lossy(&t), c.end, c.score, words, ends)
}

// where [c]'s word [k] starts in its text, counted from whichever side has no as-typed text
fn text_offset(c: &Cand, ctext: &[u16], k: usize, text: TextOf) -> Option<usize> {
    let mut before = 0;
    for w in 0..k {
        match word_text(c.words[w], text) {
            Some(t) => before += t.len(),
            None => return from_end(c, ctext, k, text),
        }
    }
    Some(before)
}

fn from_end(c: &Cand, ctext: &[u16], k: usize, text: TextOf) -> Option<usize> {
    let mut after = 0;
    for &w in &c.words[k..] {
        after += word_text(w, text)?.len();
    }
    Some(ctext.len() - after)
}

#[cfg(test)]
mod tests {
    use super::*;

    // word ids by text, as EnforcedTest's; wozhidaole is wo(0..2) zhi dao(2..8) le(8..10)
    const WORDS: [&str; 7] = ["我", "知道", "指导", "了", "知道了", "老师", "喔"];

    fn id(t: &str) -> i32 {
        WORDS.iter().position(|w| *w == t).map_or(NO_WORD, |i| i as i32)
    }

    fn text(w: i32) -> Text {
        u16s(WORDS[w as usize])
    }

    fn sentence(parts: &[(&str, usize)]) -> Cand {
        let t: String = parts.iter().map(|p| p.0).collect();
        cand(
            t,
            parts.last().expect("a part").1,
            -1.0,
            parts.iter().map(|p| id(p.0)).collect(),
            parts.iter().map(|p| p.1).collect(),
        )
    }

    fn item(t: &str, from: usize, to: usize, prev: Option<&str>, kind: Kind) -> Item {
        Item { from, to, words: vec![id(t)], ends: vec![to], text: u16s(t), prev: prev.map(u16s), kind }
    }

    fn pin(t: &str, from: usize, to: usize) -> Item {
        item(t, from, to, None, Kind::Pin)
    }

    // the sentences' texts with [items] put in, the graph read from [start]
    fn put_in_from(start: usize, sentences: &[Cand], items: &[Item], prev: &str) -> Vec<String> {
        apply(sentences, items, &u16s(prev), &text, start).iter().map(|c| c.text.clone()).collect()
    }

    fn put_in(sentences: &[Cand], items: &[Item], prev: &str) -> Vec<String> {
        put_in_from(0, sentences, items, prev)
    }

    #[test]
    fn a_first_after_its_word_is_put_in_the_score_the_decoders() {
        let mut lower = sentence(&[("我", 2), ("知道", 8)]);
        std::rc::Rc::make_mut(&mut lower).score = -3.0;
        let s = [lower, sentence(&[("喔", 2), ("知道", 8)])];
        let out = apply(&s, &[item("指导", 2, 8, Some("我"), Kind::First)], &[], &text, 0);
        assert_eq!(out.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(), ["我指导", "喔知道"]);
        assert_eq!((out[0].score, &out[0].words[..]), (-3.0, &[id("我"), id("指导")][..]));
    }

    // 我指导 as read holds the first already, as much as 我知道 with it put in; 喔知道 holds none
    #[test]
    fn a_sentence_holds_an_item_put_in_or_there_already() {
        let first = [item("指导", 2, 8, Some("我"), Kind::First)];
        let held = |s: &[(&str, usize)]| holding(&sentence(s), &first, &[], &text, 0).map(|c| c.text.clone());
        assert_eq!(held(&[("我", 2), ("指导", 8)]).as_deref(), Some("我指导"));
        assert_eq!(held(&[("我", 2), ("知道", 8)]).as_deref(), Some("我指导"));
        assert_eq!(held(&[("喔", 2), ("知道", 8)]), None);
        // 知道了 one word over the stretch's end: nothing applies
        assert_eq!(held(&[("我", 2), ("知道了", 10)]), None);
    }

    // 'zhidao: typed after a separator, the sentence starts at 1
    #[test]
    fn a_first_at_the_start_follows_the_word_before_the_input() {
        for start in [0, 1] {
            let s = [sentence(&[("知道", start + 6)])];
            let first = [item("指导", start, start + 6, Some("我"), Kind::First)];
            assert_eq!(put_in_from(start, &s, &first, "我"), ["指导"], "from {start}");
            assert_eq!(put_in_from(start, &s, &first, ""), ["知道"], "from {start}");
        }
    }

    #[test]
    fn a_longer_word_over_a_pins_end_keeps_the_sentence() {
        let s = [sentence(&[("老师", 6), ("知道了", 14)])];
        assert_eq!(put_in(&s, &[pin("指导", 6, 12)], ""), ["老师知道了"]);
    }

    // its place is counted from the side that has no such text
    #[test]
    fn text_kept_as_typed_stays_round_a_pin() {
        assert_eq!(put_in(&[sentence(&[("x", 1), ("知道", 7)])], &[pin("指导", 1, 7)], ""), ["x指导"]);
        assert_eq!(put_in(&[sentence(&[("知道", 6), ("x", 7)])], &[pin("指导", 0, 6)], ""), ["指导x"]);
    }

    // 老师 and 喔 overlap, so neither fits: the word added by hand keeps its place
    #[test]
    fn a_first_fits_only_after_an_item_that_stands() {
        let s = [sentence(&[("我", 2), ("知道", 8), ("了", 10)])];
        let items = [
            pin("老师", 0, 8),
            pin("喔", 0, 2),
            item("知道了", 8, 10, Some("老师"), Kind::First),
            item("喔", 8, 10, None, Kind::Added),
        ];
        assert_eq!(put_in(&s, &items, ""), ["我知道喔"]);
    }

    #[test]
    fn a_pin_applies_after_anything() {
        let s = [sentence(&[("我", 2), ("知道", 8), ("了", 10)])];
        assert_eq!(put_in(&s, &[pin("指导", 2, 8)], ""), ["我指导了"]);
    }

    #[test]
    fn sentences_the_same_once_put_in_are_shown_once() {
        let s = [sentence(&[("我", 2), ("知道", 8)]), sentence(&[("我", 2), ("指导", 8)])];
        assert_eq!(put_in(&s, &[pin("指导", 2, 8)], ""), ["我指导"]);
    }

    fn settled(items: &[&Item]) -> Vec<String> {
        settle(items.iter().map(|i| (*i).clone()).collect())
            .iter()
            .map(|i| format!("{} {:?}", lossy(&i.text), i.kind))
            .collect()
    }

    #[test]
    fn of_overlapping_stretches_neither_applies() {
        let (zhidao, over, wo) = (pin("指导", 2, 8), pin("知道了", 4, 10), pin("我", 0, 2));
        assert!(settled(&[&zhidao, &over]).is_empty());
        assert_eq!(settled(&[&zhidao, &wo]), ["指导 Pin", "我 Pin"]);
    }

    #[test]
    fn a_first_whose_word_before_is_not_there_leaves_the_pin_it_overlaps() {
        let s = [sentence(&[("我", 2), ("知道", 8), ("了", 10)])];
        let items = [pin("指导", 2, 8), item("知道了", 2, 10, Some("喔"), Kind::First)];
        assert_eq!(put_in(&s, &items, ""), ["我指导了"]);
    }

    #[test]
    fn on_one_stretch_a_pin_beats_a_first_beats_a_word_added() {
        let first = item("知道", 2, 8, Some("我"), Kind::First);
        let added = item("喔", 2, 8, None, Kind::Added);
        assert_eq!(settled(&[&added, &first, &pin("指导", 2, 8)]), ["指导 Pin"]);
        assert_eq!(settled(&[&added, &first]), ["知道 First"]);
    }

    // 我 pinned is in the decoder's 我|知道了, 指导 pinned is not: it goes first only where another sentence takes it in
    // @Uat("PY-345")
    #[test]
    fn an_item_not_in_the_first_goes_in_where_another_sentence_takes_it() {
        let first = sentence(&[("我", 2), ("知道了", 10)]);
        let items = [pin("我", 0, 2), pin("指导", 2, 8)];
        let goes = |more: &[Cand], items: &[Item]| others_go_in(&first, more, items, &[], &text, 0);
        // 我|知道|了 has a boundary at 8: 指导 goes in there
        assert!(goes(&[first.clone(), sentence(&[("我", 2), ("知道", 8), ("了", 10)])], &items));
        // every sentence reads 知道了 whole: 指导 goes nowhere, the list stands
        assert!(!goes(&[first.clone(), sentence(&[("喔", 2), ("知道了", 10)])], &items));
        // 我 in place in the first is no reason to change it, wherever else it goes
        assert!(!goes(&[first.clone(), sentence(&[("我", 2), ("知道了", 10)])], &items[..1]));
    }

    // with the user's words ahead of without, each in its own order, in the places the two held: what is neither (a
    // word or emoji between) stays put
    #[test]
    fn in_blocks_puts_those_with_ahead_in_their_places() {
        let mut list: Vec<Cand> = ["a", "x", "b", "c", "y", "d"].iter().map(|t| sentence(&[(t, 1)])).collect();
        let set = |ts: &[&str]| ts.iter().map(|t| t.to_string()).collect::<HashSet<String>>();
        in_blocks(&mut list, &set(&["c", "d"]), &set(&["a", "b"]));
        assert_eq!(["c", "x", "d", "a", "y", "b"], list.iter().map(|c| c.text.as_str()).collect::<Vec<_>>()[..]);
    }
}
