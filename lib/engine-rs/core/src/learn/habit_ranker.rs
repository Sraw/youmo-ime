// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Orders one code's candidates by the user's habits (`HabitRanker`): values in, a list out, nothing kept. The
//! rules are the Kotlin object's comment's: the user's first or a word corrected to across previous words first,
//! then words used under the code, the user's own, the rest in decoder order and imported words; the pin in front;
//! 双拼's lone-key typed words up front; across the keyboard's spellings, a floor and a lift.

use super::habits::Spelled;
use super::spelled_form::SpelledForm;
use super::{Code, Words};

/// Why an item is where it is. The order of tiers is this one, except V (wherever [rank]'s first puts it) and
/// [Tier::Alone] (right before or after V, by how the code reads).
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
    Dictionary,
    Imported,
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

/// Imported words go after the last of this many of the dictionary's words spelt as the code, at most.
pub const IMPORTS_AFTER: usize = 16;

/// A candidate as ranking sees it (`HabitRanker.Item`): [single] one Han character; [letters] text kept as
/// letters; [imported] only an import has it; [injected] the session added it; [exact] its keys spell out the code;
/// [alone] under 双拼, a user-typed word read as whole syllables with two or more lone keys.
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
    let v = (0..items.len()).find(|&i| !items[i].injected && !items[i].imported);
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

// rule 4: used (by uses, then first use), the user's own, the rest; imports after the last word spelt as the code
fn order<T>(items: &[Item<T>], code: &Code, view: &dyn View, uses: &[i32], tiers: &[Tier]) -> Vec<usize> {
    let of = |tier: Tier| (0..items.len()).filter(move |&i| tiers[i] == tier);
    let mut used: Vec<(usize, i64)> = of(Tier::Used)
        .map(|i| (i, Some(view.first_use(code, &items[i].words)).filter(|&f| f > 0).unwrap_or(i64::MAX)))
        .collect();
    used.sort_by(|a, b| uses[b.0].cmp(&uses[a.0]).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));
    let mut mine: Vec<(usize, i64)> = of(Tier::Mine).map(|i| (i, view.mine_order(&items[i].words.text))).collect();
    mine.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    let dictionary: Vec<usize> = of(Tier::Dictionary).collect();
    let mut imported: Vec<(usize, i64)> =
        of(Tier::Imported).map(|i| (i, view.import_order(&items[i].words.text))).collect();
    imported.sort_by(|a, b| a.1.cmp(&b.1).then(a.0.cmp(&b.0)));
    // among the first IMPORTS_AFTER, so their place holds as more are read; none spelt as the code: after those
    let span = dictionary.len().min(IMPORTS_AFTER);
    let at = dictionary[..span].iter().rposition(|&i| items[i].exact).map_or(span, |i| i + 1);
    let mut out: Vec<usize> = used.into_iter().map(|p| p.0).collect();
    out.extend(mine.into_iter().map(|p| p.0));
    out.extend_from_slice(&dictionary[..at]);
    out.extend(imported.into_iter().map(|p| p.0));
    out.extend_from_slice(&dictionary[at..]);
    out
}

/// The same words, or the same text for a habit without a reading (a pin from an older build).
pub fn matches(item: &Words, habit: &Words) -> bool {
    item.text == habit.text && (habit.reading.is_empty() || item.reading == habit.reading)
}

#[cfg(test)]
mod tests {
    use super::*;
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

    // `HabitRankerTest`: an import goes after the last dictionary word spelt as the code among the first
    // IMPORTS_AFTER, so its place holds as more are read; with none spelt so, after those
    #[test]
    fn imports_go_after_the_last_word_spelt_as_the_code_among_the_first_sixteen() {
        let placed = |exact: &[usize]| {
            let mut items: Vec<Item<usize>> =
                (0..20).map(|i| Item::new(i, Words::of(u16s(&format!("w{i}")), Text::new()))).collect();
            for &i in exact {
                items[i].exact = true;
            }
            items.push(Item { imported: true, ..Item::new(99, Words::of(u16s("imported"), Text::new())) });
            let code = Code::new(u16s("qp"), u16s("shi"));
            let tiers = tiers(&items, &NoHabits, &[0; 21]);
            order(&items, &code, &NoHabits, &[0; 21], &tiers).iter().position(|&i| i == 20)
        };
        assert_eq!(placed(&[2, 5]), Some(6));
        assert_eq!(placed(&[15]), Some(16));
        // spelt as the code only at the 17th: as if none
        assert_eq!(placed(&[16, 18]), Some(IMPORTS_AFTER));
        assert_eq!(placed(&[]), Some(IMPORTS_AFTER));
    }
}
