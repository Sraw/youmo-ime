// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Orders one code's candidates by the user's habits (`HabitRanker`): values in, a list out, nothing kept. The
//! rules are the Kotlin object's comment's: the user's first or a word corrected to across previous words first,
//! then words used under the code, the user's own, the rest in decoder order with imported words ahead of those as
//! long; the pin in front;
//! 双拼's lone-key typed words up front; across the keyboard's spellings, a floor and a lift.

use super::habits::Spelled;
use super::spelled_form::SpelledForm;
use super::{Code, Words};

/// Why an item is where it is. The order of tiers is this one, except V (wherever [rank]'s first puts it) and
/// [Tier::Alone] (right before or after V, by how the code reads); an import goes ahead only of words as long.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    Pinned,
    FirstHere,
    Across,
    Alone,
    Used,
    Floored,
    Lifted,
    Mine,
    Imported,
    Dictionary,
}

impl Tier {
    /// Kotlin's enum name.
    pub fn name(self) -> &'static str {
        match self {
            Tier::Pinned => "PINNED",
            Tier::FirstHere => "FIRST_HERE",
            Tier::Across => "ACROSS",
            Tier::Alone => "ALONE",
            Tier::Used => "USED",
            Tier::Floored => "FLOORED",
            Tier::Lifted => "LIFTED",
            Tier::Mine => "MINE",
            Tier::Dictionary => "DICTIONARY",
            Tier::Imported => "IMPORTED",
        }
    }
}

/// Corrected to this often under a code, a word used there more than V goes first after any previous word.
pub const CORRECTIONS: i32 = 2;
/// Used this often spelt in full, a word rises under its 简拼.
pub const FULL_USES: i32 = 2;
/// The highest place (from 0) a word used spelt in full rises to under its 简拼.
pub const LIFTED_TO: usize = 2;
/// The lowest place (from 0) of a word corrected to under its 简拼, spelt in full or in part.
pub const FLOOR: usize = 1;
/// The most lone-key typed words put up front under a code.
pub const ALONE_WORDS: usize = 3;

/// Imported words read by lone keys or otherwise than typed go after the last of this many of the dictionary's words
/// spelt as the code, at most: a short code reads hundreds.
pub const IMPORTS_AFTER: usize = 16;

/// A candidate as ranking sees it (`HabitRanker.Item`): [single] one Han character; [letters] text kept as
/// letters; [imported] only an import has it; [injected] the session added it; [exact] its keys spell out the code;
/// [alone] under 双拼, a user-typed word read as whole syllables with two or more lone keys; [spelt_out] an
/// import's keys spell every syllable whole, as typed; [length] its characters, an import going ahead of words as long
/// alone, 0 where it does of all (tables); [aside] hidden or put back by the user, so never V.
#[derive(Clone, Debug)]
pub struct Item<T> {
    pub value: T,
    pub words: Words,
    pub single: bool,
    pub letters: bool,
    pub imported: bool,
    pub injected: bool,
    pub exact: bool,
    pub alone: bool,
    pub spelt_out: bool,
    pub length: usize,
    pub aside: bool,
}

impl<T> Item<T> {
    pub fn new(value: T, words: Words) -> Self {
        Item {
            value,
            words,
            single: false,
            letters: false,
            imported: false,
            injected: false,
            exact: false,
            alone: false,
            spelt_out: false,
            length: 0,
            aside: false,
        }
    }
}

/// An item as ranked (`HabitRanker.Ranked`); [original]: V, the decoder's own first, wherever it was ranked.
#[derive(Debug)]
pub struct Ranked<'a, T> {
    /// The item's place in what was ranked: Kotlin compares the ranked by identity, one per item.
    pub index: usize,
    pub item: &'a Item<T>,
    pub tier: Tier,
    pub uses: i32,
    pub original: bool,
}

impl<T> Clone for Ranked<'_, T> {
    fn clone(&self) -> Self {
        Ranked { index: self.index, item: self.item, tier: self.tier, uses: self.uses, original: self.original }
    }
}

impl<'a, T> Ranked<'a, T> {
    pub fn value(&self) -> &'a T {
        &self.item.value
    }

    fn with(&self, tier: Tier) -> Self {
        Ranked { tier, ..self.clone() }
    }
}

/// What ranking reads of the habits (`HabitRanker.View`).
pub trait View {
    fn pinned(&self, code: &Code) -> Option<Words>;
    fn first(&self, code: &Code, prev: &[u16]) -> Option<Words>;
    fn uses(&self, code: &Code, words: &Words) -> i32;
    fn corrections(&self, code: &Code, words: &Words) -> i32;
    fn first_use(&self, code: &Code, words: &Words) -> i64;
    /// -1 if none of the user's.
    fn mine_order(&self, text: &[u16]) -> i64;
    /// By batch, then place there; -1 for none.
    fn import_order(&self, _text: &[u16]) -> i64 {
        -1
    }
    fn spelled(&self, _kind: &[u16], _words: &Words) -> Spelled {
        Spelled::NONE
    }
}

/// [items] of [code] after [prev], as shown. [reads_whole]: the code reads as whole syllables as typed, so lone-key
/// typed words go after V; else before it unless [gate].
pub fn rank<'a, T>(
    items: &'a [Item<T>],
    code: &Code,
    prev: &[u16],
    view: &dyn View,
    reads_whole: bool,
    gate: bool,
) -> Vec<Ranked<'a, T>> {
    if items.is_empty() {
        return Vec::new();
    }
    let uses = uses(items, code, view);
    let tiers = tiers(items, view, &uses);
    let order = order(items, code, view, &uses, &tiers);
    let v = (0..items.len()).find(|&i| !items[i].injected && !items[i].imported && !items[i].aside);
    let first = first(items, code, prev, view, &uses, &order, v);
    let ranked_at =
        |i: usize, tier: Tier| Ranked { index: i, item: &items[i], tier, uses: uses[i], original: Some(i) == v };
    let mut ranked = Vec::with_capacity(items.len());
    if let Some((f, tier)) = first {
        ranked.push(ranked_at(f, tier.unwrap_or(tiers[f])));
    }
    for &i in &order {
        if Some(i) != first.map(|f| f.0) {
            ranked.push(ranked_at(i, tiers[i]));
        }
    }
    // the pin in front, the rest as they are
    if let Some(p) = view.pinned(code)
        && let Some(pin) = ranked.iter().position(|r| matches(&r.item.words, &p))
    {
        let pinned = ranked.remove(pin);
        ranked.insert(0, pinned.with(Tier::Pinned));
    }
    alone(&mut ranked, reads_whole || gate);
    spellings(&mut ranked, code, view);
    ranked
}

// lone-key typed words, up to ALONE_WORDS, right after the pin and a rule 1/2 first: before the next ([after] false)
// or after it, in order. If V is one of them it stays put and the rest follow it
fn alone<T>(ranked: &mut Vec<Ranked<'_, T>>, after: bool) {
    let heads = ranked.iter().position(|r| r.tier > Tier::Across).unwrap_or(ranked.len());
    let alone: Vec<Ranked<'_, T>> =
        ranked[heads..].iter().filter(|r| r.item.alone).take(ALONE_WORDS).map(|r| r.with(Tier::Alone)).collect();
    if alone.is_empty() {
        return;
    }
    // V at heads (no rule 1/2 first before it) and one of them
    let v_alone = alone[0].index == ranked[heads].index && ranked[heads].original;
    ranked.retain(|r| !alone.iter().any(|a| a.index == r.index));
    // where the code does not read whole only the first goes before the next, the rest after it
    if !after && heads < ranked.len() {
        let mut words = alone.into_iter();
        ranked.insert(heads, words.next().unwrap());
        ranked.splice(heads + 2..heads + 2, words);
    } else {
        let at = if v_alone { heads } else { (heads + 1).min(ranked.len()) };
        ranked.splice(at..at, alone);
    }
}

// across the keyboard's spellings: those corrected to under a 简拼 to FLOOR (right after a pin), then those used spelt
// in full to LIFTED_TO and on, never ahead of a floored one; each only up, by counts
fn spellings<T>(ranked: &mut Vec<Ranked<'_, T>>, code: &Code, view: &dyn View) {
    if ranked.len() <= FLOOR {
        return;
    }
    let mut floor = Vec::new();
    let mut lift = Vec::new();
    for r in ranked.iter().filter(|r| !r.item.letters && r.tier != Tier::Pinned) {
        let Some(form) = SpelledForm::of(&code.kind, &code.keys, &r.item.words.reading) else { continue };
        let s = view.spelled(&code.kind, &r.item.words);
        // a lone-key typed word is ranked as one: up front, or past ALONE_WORDS where it was
        let up_front = r.tier == Tier::Used || r.item.alone;
        if form != SpelledForm::Initials && s.initials_corrections > 0 {
            floor.push((r.index, s.initials_corrections));
        } else if form != SpelledForm::Full && !up_front && s.full_uses >= FULL_USES {
            lift.push((r.index, s.full_uses));
        }
    }
    let floored = raise(ranked, &floor, FLOOR, Tier::Floored);
    let pinned = if ranked[0].tier == Tier::Pinned { 1 } else { 0 };
    raise(ranked, &lift, (LIFTED_TO + pinned).max(floored), Tier::Lifted);
}

// moves [words] (item, count) to [to] and on, returning the place after the last. One already at [to] or ahead stays
// and the moved go after it, most counts first; moved ones, and ones already at their place below the user's own
// tiers, take [tier]
fn raise<T>(ranked: &mut Vec<Ranked<'_, T>>, words: &[(usize, i32)], to: usize, tier: Tier) -> usize {
    let mut at = to;
    let place = |ranked: &[Ranked<'_, T>], index: usize| ranked.iter().position(|r| r.index == index).unwrap();
    let placed: Vec<(usize, i32, usize)> = words.iter().map(|&(i, n)| (i, n, place(ranked, i))).collect();
    let mut ahead: Vec<&(usize, i32, usize)> = placed.iter().filter(|p| p.2 <= to).collect();
    ahead.sort_by_key(|p| p.2);
    for p in ahead {
        if p.2 == at {
            // a user's word (used here, their own) has a truer reason, already in kept
            if ranked[at].tier > Tier::Mine {
                ranked[at] = ranked[at].with(tier);
            }
            at += 1;
        }
    }
    let mut below: Vec<&(usize, i32, usize)> = placed.iter().filter(|p| p.2 > to).collect();
    below.sort_by_key(|p| std::cmp::Reverse(p.1));
    for p in below {
        let i = place(ranked, p.0);
        if i < at {
            continue;
        }
        let r = ranked.remove(i);
        ranked.insert(at, r.with(tier));
        at += 1;
    }
    at
}

/// [items] in rule 4's order alone, nothing put first or pinned: words from outside a table among themselves.
pub fn rest<'a, T>(items: &'a [Item<T>], code: &Code, view: &dyn View) -> Vec<Ranked<'a, T>> {
    let uses = uses(items, code, view);
    let tiers = tiers(items, view, &uses);
    order(items, code, view, &uses, &tiers)
        .into_iter()
        .map(|i| Ranked { index: i, item: &items[i], tier: tiers[i], uses: uses[i], original: false })
        .collect()
}

fn uses<T>(items: &[Item<T>], code: &Code, view: &dyn View) -> Vec<i32> {
    items.iter().map(|it| view.uses(code, &it.words)).collect()
}

fn tiers<T>(items: &[Item<T>], view: &dyn View, uses: &[i32]) -> Vec<Tier> {
    items
        .iter()
        .zip(uses)
        .map(|(it, &u)| {
            if u > 0 {
                Tier::Used
            } else if view.mine_order(&it.words.text) >= 0 {
                Tier::Mine
            } else if it.imported {
                Tier::Imported
            } else {
                Tier::Dictionary
            }
        })
        .collect()
}

// the rule 1-3 first, with the tier it shows if not its own; None for none
fn first<T>(
    items: &[Item<T>],
    code: &Code,
    prev: &[u16],
    view: &dyn View,
    uses: &[i32],
    order: &[usize],
    v: Option<usize>,
) -> Option<(usize, Option<Tier>)> {
    if let Some(f) = view.first(code, prev)
        && let Some(i) = items.iter().position(|it| !it.letters && matches(&it.words, &f))
    {
        return Some((i, Some(Tier::FirstHere)));
    }
    // V kept as letters stays first except for the user's first here: the order typed
    if let Some(v) = v
        && !items[v].single
        && !items[v].letters
    {
        let across = order.iter().copied().find(|&w| {
            let item = &items[w];
            !item.single && !item.letters && uses[w] > uses[v] && view.corrections(code, &item.words) >= CORRECTIONS
        });
        if let Some(a) = across {
            return Some((a, Some(Tier::Across)));
        }
    }
    v.map(|v| (v, None))
}

// rule 4: used (by uses, then first use), the user's own, the rest in the decoder's order: imports spelt out ahead of
// the first word as long (`xian` reads both 现 and an imported 溪岸, which goes before 西安; where 西安 was if that is
// used or the user's), others after the last word spelt as the code
fn order<T>(items: &[Item<T>], code: &Code, view: &dyn View, uses: &[i32], tiers: &[Tier]) -> Vec<usize> {
    let of = |tier: Tier| (0..items.len()).filter(move |&i| tiers[i] == tier);
    let mut used: Vec<(usize, i64)> = of(Tier::Used)
        .map(|i| (i, Some(view.first_use(code, &items[i].words)).filter(|&f| f > 0).unwrap_or(i64::MAX)))
        .collect();
    used.sort_by(|a, b| uses[b.0].cmp(&uses[a.0]).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));
    let mut mine: Vec<(usize, i64)> = of(Tier::Mine).map(|i| (i, view.mine_order(&items[i].words.text))).collect();
    mine.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut imported: Vec<(usize, i64)> =
        of(Tier::Imported).map(|i| (i, view.import_order(&items[i].words.text))).collect();
    imported.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let mut rest: Vec<usize> = of(Tier::Dictionary).collect();
    // among the first IMPORTS_AFTER, so their place holds as more are read; none spelt as the code: after those
    let span = rest.len().min(IMPORTS_AFTER);
    let at = rest[..span].iter().rposition(|&i| items[i].exact).map_or(span, |i| i + 1);
    let (ahead, after): (Vec<usize>, Vec<usize>) = imported
        .into_iter()
        .map(|p| p.0)
        .partition(|&i| items[i].spelt_out && items.iter().any(|d| !d.imported && d.length == items[i].length));
    // each length's first left, else where its first was
    let before = |a: usize| {
        let as_long = |d: &usize| !items[*d].imported && items[*d].length == items[a].length;
        rest.iter().copied().find(as_long).or_else(|| (0..items.len()).find(as_long))
    };
    let mut ahead: Vec<(usize, Option<usize>)> = ahead.into_iter().map(|a| (a, before(a))).collect();
    rest.splice(at..at, after);
    let mut out: Vec<usize> = used.into_iter().map(|p| p.0).collect();
    out.extend(mine.into_iter().map(|p| p.0));
    for i in rest {
        // those after the dictionary's first IMPORTS_AFTER are no place of its own
        if tiers[i] == Tier::Dictionary {
            ahead.retain(|&(a, place)| {
                let here = place <= Some(i);
                if here {
                    out.push(a);
                }
                !here
            });
        }
        out.push(i);
    }
    out.extend(ahead.into_iter().map(|a| a.0));
    out
}

/// The same words, or the same text for a habit without a reading (a pin from an older build).
pub fn matches(item: &Words, habit: &Words) -> bool {
    item.text == habit.text && (habit.reading.is_empty() || item.reading == habit.reading)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::learn::record::words;
    use crate::text::{Text, u16s};

    struct NoHabits;

    impl View for NoHabits {
        fn pinned(&self, _: &Code) -> Option<Words> {
            None
        }
        fn first(&self, _: &Code, _: &[u16]) -> Option<Words> {
            None
        }
        fn uses(&self, _: &Code, _: &Words) -> i32 {
            0
        }
        fn corrections(&self, _: &Code, _: &Words) -> i32 {
            0
        }
        fn first_use(&self, _: &Code, _: &Words) -> i64 {
            0
        }
        fn mine_order(&self, _: &[u16]) -> i64 {
            -1
        }
    }

    // `HabitRankerTest`: an import not spelt out whole goes after the last dictionary word spelt as the code among the
    // first IMPORTS_AFTER, so its place holds as more are read; with none spelt so, after those. One spelt out goes
    // ahead of them all
    #[test]
    fn imports_not_spelt_out_go_after_the_last_word_spelt_as_the_code_among_the_first_sixteen() {
        let placed = |exact: &[usize], spelt_out: bool| {
            let mut items: Vec<Item<usize>> =
                (0..20).map(|i| Item::new(i, Words::of(u16s(&format!("w{i}")), Text::new()))).collect();
            for &i in exact {
                items[i].exact = true;
            }
            items.push(Item { imported: true, spelt_out, ..Item::new(99, Words::of(u16s("imported"), Text::new())) });
            let code = Code::new(u16s("qp"), u16s("shi"));
            let tiers = tiers(&items, &NoHabits, &[0; 21]);
            order(&items, &code, &NoHabits, &[0; 21], &tiers).iter().position(|&i| i == 20)
        };
        assert_eq!(placed(&[2, 5], false), Some(6));
        assert_eq!(placed(&[15], false), Some(16));
        // spelt as the code only at the 17th: as if none
        assert_eq!(placed(&[16, 18], false), Some(IMPORTS_AFTER));
        assert_eq!(placed(&[], false), Some(IMPORTS_AFTER));
        assert_eq!(placed(&[2, 5], true), Some(0));
    }

    // the decoder's first stays; then used here, the user's own, imported, the dictionary's
    #[test]
    fn the_lexicons_go_in_the_users_order_after_the_first() {
        let item = |t: &'static str| Item { spelt_out: true, ..Item::new(t, words(t, "")) };
        let imported = |t: &'static str| Item { imported: true, ..item(t) };
        let items =
            [item("石阶"), item("世界"), item("视界"), imported("拾捡"), item("是解"), item("使节"), imported("诗界")];
        let view = Learned { uses: vec![("使节", 1, 1)], mine: vec!["是解"], ..Learned::default() };
        let order = rank(&items, &Code::new(u16s("qp"), u16s("shijie")), &[], &view, false, false);
        let expected = [
            ("石阶", Tier::Dictionary),
            ("使节", Tier::Used),
            ("是解", Tier::Mine),
            ("拾捡", Tier::Imported),
            ("诗界", Tier::Imported),
            ("世界", Tier::Dictionary),
            ("视界", Tier::Dictionary),
        ];
        assert_eq!(order.iter().map(|r| (*r.value(), r.tier)).collect::<Vec<_>>(), expected);
    }

    // xian: an import read xi'an goes before 西安, not before the characters read xian; one as long as no word after
    // them
    #[test]
    fn an_import_goes_ahead_of_words_as_long_alone() {
        let item = |t: &'static str| Item { spelt_out: true, length: t.chars().count(), ..Item::new(t, words(t, "")) };
        let imported = |t: &'static str| Item { imported: true, ..item(t) };
        let mut items = vec![item("先"), item("现"), item("西安"), item("县"), imported("溪岸"), imported("息案")];
        let order = |items: &[Item<&'static str>]| {
            let ranked = rank(items, &Code::new(u16s("qp"), u16s("xian")), &[], &NoHabits, false, false);
            ranked.iter().map(|r| *r.value()).collect::<Vec<_>>()
        };
        assert_eq!(order(&items), ["先", "现", "溪岸", "息案", "西安", "县"]);
        // the one as long used already: where it was
        let used = Learned { uses: vec![("西安", 1, 1)], ..Learned::default() };
        let ranked = rank(&items, &Code::new(u16s("qp"), u16s("xian")), &[], &used, false, false);
        let ranked: Vec<_> = ranked.iter().map(|r| *r.value()).collect();
        assert_eq!(ranked, ["先", "西安", "现", "溪岸", "息案", "县"]);
        items.remove(2);
        assert_eq!(order(&items), ["先", "现", "县", "溪岸", "息案"]);
    }

    /// Uses and first uses, corrections and [Spelled] counts by text.
    #[derive(Default)]
    struct Learned {
        pinned: Option<Words>,
        first: Option<Words>,
        uses: Vec<(&'static str, i32, i64)>,
        corrections: Vec<(&'static str, i32)>,
        spelled: Vec<(&'static str, i32, i32)>,
        mine: Vec<&'static str>,
    }

    impl View for Learned {
        fn pinned(&self, _: &Code) -> Option<Words> {
            self.pinned.clone()
        }
        fn first(&self, _: &Code, _: &[u16]) -> Option<Words> {
            self.first.clone()
        }
        fn uses(&self, _: &Code, words: &Words) -> i32 {
            self.uses.iter().find(|(t, ..)| u16s(t) == words.text).map_or(0, |u| u.1)
        }
        fn corrections(&self, _: &Code, words: &Words) -> i32 {
            self.corrections.iter().find(|(t, _)| u16s(t) == words.text).map_or(0, |c| c.1)
        }
        fn first_use(&self, _: &Code, words: &Words) -> i64 {
            self.uses.iter().find(|(t, ..)| u16s(t) == words.text).map_or(0, |u| u.2)
        }
        fn mine_order(&self, text: &[u16]) -> i64 {
            self.mine.iter().position(|t| u16s(t) == text).map_or(-1, |i| i as i64)
        }
        fn spelled(&self, _: &[u16], words: &Words) -> Spelled {
            let of = self.spelled.iter().find(|(t, ..)| u16s(t) == words.text);
            of.map_or(Spelled::NONE, |s| Spelled { full_uses: s.1, initials_corrections: s.2 })
        }
    }

    fn ranked(keys: &str, items: &[(&'static str, &str)], view: &Learned) -> Vec<(&'static str, Tier)> {
        let items: Vec<Item<&str>> =
            items.iter().map(|&(t, reading)| Item::new(t, Words::of(u16s(t), u16s(reading)))).collect();
        let code = Code::new(u16s("qp"), u16s(keys));
        rank(&items, &code, &[], view, false, false).iter().map(|r| (*r.value(), r.tier)).collect()
    }

    #[test]
    fn a_word_corrected_to_is_first_after_any_word_only_if_used_more_and_neither_is_one_character() {
        let item = |t: &'static str| Item { single: t.chars().count() == 1, ..Item::new(t, words(t, "")) };
        let rows = [
            // (the decoder's first, its uses), (the corrected one, its uses, its corrections), the first
            (("知道", 0), ("指导", 2, 2), "指导"),
            (("知道", 1), ("指导", 2, 2), "指导"),
            (("知道", 2), ("指导", 2, 2), "知道"),
            (("知道", 10), ("指导", 2, 2), "知道"),
            (("知道", 0), ("指导", 2, 1), "知道"),
            (("的", 0), ("地", 5, 3), "的"),
            (("先", 0), ("西安", 5, 3), "先"),
            (("西安", 0), ("先", 5, 3), "西安"),
        ];
        for ((v, v_uses), (w, uses, corrections), first) in rows {
            let view = Learned {
                uses: vec![(v, v_uses, 1), (w, uses, 2)],
                corrections: vec![(w, corrections)],
                ..Learned::default()
            };
            let items = [item(v), item(w)];
            let order = rank(&items, &Code::new(u16s("qp"), u16s("k")), &[], &view, false, false);
            assert_eq!(*order[0].value(), first, "{w} used {uses}, corrected to {corrections}; {v} used {v_uses}");
            assert_eq!(order[0].tier == Tier::Across, first == w, "{w}");
        }
    }

    #[test]
    fn a_pin_or_first_is_the_word_of_its_reading_or_of_its_text_where_it_has_none() {
        let items = [("航行", "hang xing"), ("行长", "xing zhang"), ("行长", "hang zhang")];
        let items = items.map(|(t, r)| Item::new(r, words(t, r)));
        let rows =
            [("行长", "hang zhang", "hang zhang"), ("行长", "", "xing zhang"), ("航星", "hang xing", "hang xing")];
        for (text, reading, first) in rows {
            let habit = Some(words(text, reading));
            let pinned = Learned { pinned: habit.clone(), ..Learned::default() };
            let picked = Learned { first: habit, ..Learned::default() };
            for (view, tier) in [(pinned, Tier::Pinned), (picked, Tier::FirstHere)] {
                let order = rank(&items, &Code::new(u16s("qp"), u16s("hz")), &[], &view, false, false);
                assert_eq!(*order[0].value(), first, "{text} {reading}");
                assert_eq!(order[0].tier == tier, text == "行长", "{text} {reading}");
            }
        }
    }

    #[test]
    fn words_used_as_often_go_by_first_use_one_whose_is_unknown_last() {
        let view = Learned { uses: vec![("得", 2, 9), ("地", 2, 4), ("德", 2, 0)], ..Learned::default() };
        let mut items =
            [("的", "de"), ("德", "de"), ("得", "de"), ("地", "de")].map(|(t, r)| Item::new(t, words(t, r)));
        items.iter_mut().for_each(|i| i.single = true);
        let order = rank(&items, &Code::new(u16s("qp"), u16s("de")), &[], &view, false, false);
        assert_eq!(order.iter().map(|r| *r.value()).collect::<Vec<_>>(), ["的", "地", "得", "德"]);
    }

    // dianl: 点了 and 电力 corrected to under 简拼, 店里 used spelt out
    #[test]
    fn a_word_used_spelt_out_goes_after_every_one_corrected_to_under_its_initials() {
        let items = [
            ("电量", "dian liang"),
            ("点亮", "dian liang"),
            ("店里", "dian li"),
            ("点了", "dian le"),
            ("电力", "dian li"),
        ];
        let view =
            Learned { spelled: vec![("点了", 2, 1), ("电力", 0, 1), ("店里", 3, 0)], ..Learned::default() };
        let expected = [
            ("电量", Tier::Dictionary),
            ("点了", Tier::Floored),
            ("电力", Tier::Floored),
            ("店里", Tier::Lifted),
            ("点亮", Tier::Dictionary),
        ];
        assert_eq!(ranked("dianl", &items, &view), expected);
    }
}
