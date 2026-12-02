// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{ById, Cand, cand};
use crate::data::NO_WORD;
use crate::lattice::Predictor;
use crate::learn::habit_ranker::{self, Item, Tier, View};
use crate::learn::habits::rank_view;
use crate::learn::record::kinds;
use crate::learn::{Code, Habits, Row, Words};
use crate::text::{Text, all_han, code_point_count, lossy, u16s};
use crate::user::continuations::Found;
use crate::util::LinkedMap;
use std::collections::{HashMap, HashSet};

/// Two pages and more; one never in them is seldom picked.
pub const RANKED: usize = 30;

/// A candidate's place as habits ranked it (`HabitRanker.Ranked` without its item).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rank {
    pub tier: Tier,
    pub uses: i32,
    pub original: bool,
}

/// `PredictionOrder.Offer`: what is offered [after] a word, [candidates] in order with their [ranks]; [phrases]
/// those that are a whole phrase's rest.
#[derive(Clone, Default)]
pub struct Offer {
    pub after: Text,
    pub candidates: Vec<Cand>,
    pub ranks: HashMap<ById, Rank>,
    pub phrases: LinkedMap<ById, Found>,
}

/// `PredictionOrder.offer`: what may follow [prev], as [habits] rank it: whole phrases' rests first, then the
/// words, unless one is pinned or put first; after no model word, the phrases alone after [last].
#[allow(clippy::too_many_arguments)]
pub fn offer(
    predictor: &mut Predictor,
    id_of: &dyn Fn(&[u16]) -> i32,
    habits: &dyn Habits,
    prev2: i32,
    prev: i32,
    learned_after: i32,
    tail: &mut dyn FnMut() -> i32,
    continued: &[Found],
    last: &[u16],
) -> Offer {
    let mut phrases: LinkedMap<ById, Found> = LinkedMap::new();
    for f in continued {
        phrases.insert(ById(cand(lossy(&f.rest), 0, 0.0, Vec::new(), Vec::new())), f.clone());
    }
    if prev == NO_WORD {
        return if phrases.is_empty() || last.is_empty() {
            Offer::default()
        } else {
            phrases_alone(habits, last, phrases)
        };
    }
    let rests: HashSet<Text> = continued.iter().map(|f| f.rest.clone()).collect();
    let offered: Vec<Cand> = predictor
        .predict(prev2, prev, RANKED, learned_after, tail)
        .into_iter()
        .filter(|c| !rests.contains(&u16s(&c.text)))
        .map(std::rc::Rc::new)
        .collect();
    // the word as put in (你好, not its 好): the habits and turn-offs are filed under it
    let after = predictor.after.clone();
    let code = code(&after);
    let mut present: HashSet<Text> = offered.iter().map(|c| u16s(&c.text)).collect();
    present.extend(rests);
    // picked here once and gone from the best since: back among them
    let learned = if learned_after == NO_WORD { prev } else { learned_after };
    let mut back: Vec<Cand> = Vec::new();
    for w in habits.used(&code) {
        if !present.insert(w.text.clone()) {
            continue;
        }
        let id = id_of(&w.text);
        if id != NO_WORD
            && let Some(c) = predictor.candidate(learned, id)
        {
            back.push(std::rc::Rc::new(c));
        }
    }
    if offered.is_empty() && back.is_empty() && phrases.is_empty() {
        return Offer { after, ..Offer::default() };
    }
    let items: Vec<Item<Cand>> =
        offered.iter().map(|c| item(c, false)).chain(back.iter().map(|c| item(c, true))).collect();
    let view = rank_view(habits, true, true, false);
    let by_habit = habit_ranker::rank(&items, &code, &after, &view, false, false);
    let whole = ranked(&phrases, &code, &view);
    let ahead = by_habit.first().filter(|r| r.tier == Tier::Pinned || r.tier == Tier::FirstHere);
    let mut list: Vec<(Cand, Rank)> = Vec::new();
    if let Some(a) = ahead {
        list.push((a.value().clone(), Rank { tier: a.tier, uses: a.uses, original: a.original }));
    }
    list.extend(whole);
    for r in by_habit.iter().skip(usize::from(ahead.is_some())) {
        list.push((r.value().clone(), Rank { tier: r.tier, uses: r.uses, original: r.original }));
    }
    Offer {
        after,
        candidates: list.iter().map(|(c, _)| c.clone()).collect(),
        ranks: list.into_iter().map(|(c, r)| (ById(c), r)).collect(),
        phrases,
    }
}

fn phrases_alone(habits: &dyn Habits, after: &[u16], phrases: LinkedMap<ById, Found>) -> Offer {
    let view = rank_view(habits, true, true, false);
    let list = ranked(&phrases, &code(after), &view);
    Offer {
        after: after.to_vec(),
        candidates: list.iter().map(|(c, _)| c.clone()).collect(),
        ranks: list.into_iter().map(|(c, r)| (ById(c), r)).collect(),
        phrases,
    }
}

fn ranked(rests: &LinkedMap<ById, Found>, code: &Code, view: &dyn View) -> Vec<(Cand, Rank)> {
    rests
        .keys()
        .map(|c| {
            let uses = view.uses(code, &words(&u16s(&c.0.text)));
            (c.0.clone(), Rank { tier: Tier::Dictionary, uses, original: false })
        })
        .collect()
}

fn item(c: &Cand, injected: bool) -> Item<Cand> {
    let text = u16s(&c.text);
    let mut item = Item::new(c.clone(), words(&text));
    item.single = code_point_count(&text) == 1 && all_han(&text);
    item.injected = injected;
    item
}

/// `PredictionOrder.code`.
pub fn code(after: &[u16]) -> Code {
    Code::new(u16s(kinds::PREDICTION), after.to_vec())
}

/// `PredictionOrder.words`.
pub fn words(text: &[u16]) -> Words {
    Words::of(text.to_vec(), Text::new())
}

/// `PredictionOrder.row`: the record of [text] picked [after] the word it follows, [first] shown first.
pub fn row(text: &[u16], after: &[u16], first: &[u16]) -> Row {
    let corrected = if !first.is_empty() && first != text { Row::CORRECTED } else { 0 };
    // the model's word or the user's: never one to form
    Row {
        flags: Row::PICK | Row::WHOLE | corrected,
        code: code(after),
        prev: after.to_vec(),
        words: words(text),
        how: b'D' as u16,
        origin: Row::DICTIONARY,
        shown: first.to_vec(),
    }
}
