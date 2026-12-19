// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `TableHabitOrder`: a table's candidates reordered by habits under their keys after the word before; the pin
//! goes first after this.

use super::Why;
use crate::learn::habit_ranker::{self, Item, Tier};
use crate::learn::habits::rank_view;
use crate::learn::{Code, Habits, Words};
use crate::text::{Text, code_point_count};
use crate::util::LinkedMap;

/// What ranking said of a text (`HabitRanker.Ranked`'s tier and uses).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rank {
    pub tier: Tier,
    pub uses: i32,
}

/// The ranks by text (`associateBy { it.item.words.text }`).
pub type Ranks = LinkedMap<Text, Rank>;

fn item(at: usize, text: &[u16]) -> Item<usize> {
    let mut i = Item::new(at, Words::of(text.to_vec(), Text::new()));
    i.single = code_point_count(text) == 1;
    i
}

/// `order`: [original] positions reordered under [here] after [prev], the user's own words next after those used
/// there where [mine]; None where nothing is learned. Only the first [reach] (the 重码) may move.
pub fn order(
    h: &dyn Habits,
    here: &Code,
    prev: &[u16],
    mine: bool,
    original: &[usize],
    reach: usize,
    own: &dyn Fn(usize) -> bool,
    text: &dyn Fn(usize) -> Text,
) -> Option<(Vec<usize>, Ranks)> {
    if !h.learns() {
        return None;
    }
    let ours = original[..reach].iter().copied().filter(|&at| own(at));
    let outside: Vec<Item<usize>> =
        original[..reach].iter().copied().filter(|&at| !own(at)).map(|at| item(at, &text(at))).collect();
    let view = rank_view(h, false, mine, true);
    // the outside words among themselves first, then all: used here, then the user's own, then the table's
    let mut items: Vec<Item<usize>> = ours.map(|at| item(at, &text(at))).collect();
    items.extend(habit_ranker::rest(&outside, here, &view).iter().map(|r| item(*r.value(), &text(*r.value()))));
    let all: Vec<(usize, Tier, i32)> = habit_ranker::rank(&items, here, prev, &view, false, false)
        .iter()
        .map(|r| (*r.value(), r.tier, r.uses))
        .collect();
    let mut placed = original.to_vec();
    for (k, r) in all.iter().enumerate() {
        placed[k] = r.0;
    }
    let mut ranks = Ranks::new();
    for &(at, tier, uses) in &all {
        ranks.insert(text(at), Rank { tier, uses });
    }
    Some((placed, ranks))
}

/// `why`: what 为什么排在这 says of [text]: the pin first, else its tier; nothing unranked unless [remembered] or [demoted] there.
pub fn why(
    h: &dyn Habits,
    code: &Code,
    text: &[u16],
    r: Option<&Rank>,
    remembered: bool,
    demoted: bool,
) -> Option<Why> {
    let at = |tier: Option<Tier>, uses: i32, demoted: bool| {
        Some(Why { tier, uses, code: Some(code.clone()), remembered, demoted, ..Why::default() })
    };
    if h.pinned(code).is_some_and(|p| p.text == text) {
        return at(Some(Tier::Pinned), r.map_or(0, |r| r.uses), false);
    }
    match r {
        Some(r) => at(Some(r.tier), r.uses, demoted),
        None if remembered || demoted => at(None, h.uses(code, &Words::of(text.to_vec(), Text::new())), demoted),
        None => None,
    }
}

/// `pinnedFirst`: the one [pinned] moved to the front.
pub fn pinned_first(order: Vec<usize>, pinned: Option<&[u16]>, text: &dyn Fn(usize) -> Text) -> Vec<usize> {
    let Some(pinned) = pinned else { return order };
    let Some(at) = order.iter().position(|&i| text(i) == pinned) else { return order };
    if at == 0 {
        return order;
    }
    let mut moved = order.clone();
    moved[1..=at].copy_from_slice(&order[..at]);
    moved[0] = order[at];
    moved
}
