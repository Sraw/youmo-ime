// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use crate::learn::habit_ranker::{self, Item, Ranked, Tier};
use crate::learn::habits::rank_view;
use crate::learn::{Code, Habits, Words};
use crate::session::Why;
use crate::text::{Text, code_point_count};
use std::collections::HashMap;

/// A text's place as ranked: its tier and uses.
pub type Rank = (Tier, i32);

/// `TableHabitOrder.order`: [original] positions reordered under [here], with each text's rank; None where nothing
/// is learned. Only the first [reach] (the 重码) move: with 调频 all of them by use, else the table's own ([own])
/// stay put and outside words go after among themselves.
pub fn order(
    h: &dyn Habits,
    order_by_use: bool,
    here: &Code,
    original: &[usize],
    reach: usize,
    own: impl Fn(usize) -> bool,
    text: impl Fn(usize) -> Text,
) -> Option<(Vec<usize>, HashMap<Text, Rank>)> {
    if !h.learns() {
        return None;
    }
    let item = |at: usize| {
        let t = text(at);
        let mut i = Item::new(at, Words::of(t.clone(), Text::new()));
        i.single = code_point_count(&t) == 1;
        i
    };
    let ours: Vec<usize> = original[..reach].iter().copied().filter(|&at| own(at)).collect();
    let mut outside: Vec<Item<usize>> = original[..reach].iter().copied().filter(|&at| !own(at)).map(item).collect();
    let mine = rank_view(h, false, true, true);
    if !order_by_use {
        // among themselves by the same rules, a word picked twice running first of them: none is the table's V
        outside.iter_mut().for_each(|i| i.injected = true);
    }
    let others: Vec<Ranked<usize>> = if order_by_use {
        habit_ranker::rest(&outside, here, &mine)
    } else {
        habit_ranker::rank(&outside, here, &[], &mine, false, false)
    };
    let mut placed = original.to_vec();
    let mut ranks = HashMap::new();
    if order_by_use {
        // the user's own words from pinyin are not first here for being theirs: by use here alone
        let mut items: Vec<Item<usize>> = ours.iter().map(|&at| item(at)).collect();
        items.extend(others.iter().map(|r| r.item.clone()));
        let all = habit_ranker::rank(&items, here, &[], &rank_view(h, false, false, true), false, false);
        for (k, r) in all.iter().enumerate() {
            placed[k] = *r.value();
            ranks.insert(r.item.words.text.clone(), (r.tier, r.uses));
        }
    } else {
        for &at in &ours {
            let t = text(at);
            let uses = h.uses(here, &Words::of(t.clone(), Text::new()));
            ranks.insert(t, (Tier::Dictionary, uses));
        }
        for r in &others {
            ranks.insert(r.item.words.text.clone(), (r.tier, r.uses));
        }
        let mut rest = others.iter();
        for k in 0..reach {
            if !own(original[k]) {
                placed[k] = *rest.next().expect("an outside word").value();
            }
        }
    }
    Some((placed, ranks))
}

/// `TableHabitOrder.why`: the pin first, else its tier; nothing unranked unless [remembered] there.
pub fn why(h: &dyn Habits, code: &Code, text: &[u16], r: Option<Rank>, remembered: bool) -> Option<Why> {
    let why = |tier: Option<Tier>, uses: i32| {
        Some(Why { tier, uses, code: Some(code.clone()), remembered, ..Why::default() })
    };
    if h.pinned(code).is_some_and(|p| p.text == text) {
        why(Some(Tier::Pinned), r.map_or(0, |r| r.1))
    } else if let Some((tier, uses)) = r {
        why(Some(tier), uses)
    } else if remembered {
        why(None, h.uses(code, &Words::of(text.to_vec(), Text::new())))
    } else {
        None
    }
}

/// `pinnedFirst`: [pinned] moved to the front of [order], where it is in it.
pub fn pinned_first(order: Vec<usize>, pinned: Option<&[u16]>, text: impl Fn(usize) -> Text) -> Vec<usize> {
    let Some(p) = pinned else { return order };
    match order.iter().position(|&at| text(at) == p) {
        Some(at) if at > 0 => {
            let mut moved = order;
            moved[..=at].rotate_right(1);
            moved
        }
        _ => order,
    }
}
