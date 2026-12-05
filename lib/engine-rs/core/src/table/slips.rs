// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::dictionary::TableDictionary;
use super::options::TableOptions;
use crate::data::java_max;
use crate::pinyin::{Near, SlipCost, Touch};

/// What reading a tap as another key costs (`TableSlips.Costs`): [cost] where the key leads nowhere,
/// [topping_floor] where it would commit something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SlipCosts {
    pub cost: SlipCost,
    pub topping_floor: f32,
}

/// `TableSlips.SLIPS`: a tap in a key's middle reads as typed; where the key would commit, -1.
pub const SLIPS: SlipCosts =
    SlipCosts { cost: SlipCost { sigma_dp: 10.0, floor: -1.5, legal: -2.0, fixed: -2.0 }, topping_floor: -1.0 };

/// What [TableSlips::read] asks of the session: the lambdas `TableSlips` is made with, and its word model.
pub struct SlipHooks<'h> {
    /// `isCode`: a key the table types.
    pub is_code: &'h dyn Fn(u16) -> bool,
    /// `leadsAnywhere`: some code, or saved or shared word, starts with it.
    pub leads_anywhere: &'h dyn Fn(&[u16]) -> bool,
    /// `topped`: what the key would commit (顶字), None where it commits nothing.
    pub topped: &'h dyn Fn() -> Option<Vec<u16>>,
    /// `language.words.logProb(text)`: None without a language, every text 0 then.
    pub score: Option<Score<'h>>,
}

/// A text's weight by the word model.
pub type Score<'h> = &'h dyn Fn(&[u16]) -> f32;

/// A table key tapped off-centre read as a neighbour only where the typed key would lead nowhere (空码, or 顶字
/// committing the first shown) and the neighbour leads on (`table/TableSlips.kt`): the nearest, then the one whose
/// first candidate the word model weighs more. Marks the code places so read.
pub struct TableSlips {
    costs: SlipCosts,
    options: TableOptions,
    // a bit per code place read as a neighbour; a bit pushed past 64 is dropped
    at: u64,
}

impl TableSlips {
    pub fn new(costs: SlipCosts, options: TableOptions) -> Self {
        TableSlips { costs, options, at: 0 }
    }

    /// `read`: the key [c] tapped at [touch] after [code] of [table], as meant.
    pub fn read(&mut self, table: &TableDictionary, c: u16, touch: &Touch, code: &[u16], hooks: &SlipHooks) -> u16 {
        let cost = self.costs.cost;
        // a tap near no other key, most of them: nothing to look up
        if !self.readable(c, hooks) || touch.near.iter().all(|n| n.char == c || cost.of(touch, n, false).is_nan()) {
            return c;
        }
        let with = |k: u16| {
            let mut s = code.to_vec();
            s.push(k);
            s
        };
        if (hooks.leads_anywhere)(&with(c)) || !(hooks.leads_anywhere)(code) {
            return c;
        }
        let whole = (hooks.topped)();
        let floor = if whole.is_some() { self.costs.topping_floor } else { cost.floor };
        let score = |text: &[u16]| hooks.score.map_or(0.0, |s| s(text));
        let mut least: Option<f32> = None;
        let mut meant = c;
        let (mut best, mut best_score) = (f32::NEG_INFINITY, f32::NEG_INFINITY);
        for near in &touch.near {
            let near_cost = self.cost_of(c, touch, near, hooks);
            // NaN (too far, or no key to read) fails the comparison
            let first = if near_cost >= java_max(floor, best) {
                self.first_of(table, &with(near.char), &whole, hooks)
            } else {
                None
            };
            let Some(first) = first else { continue };
            let s = score(&first);
            let least = *least.get_or_insert_with(|| whole.as_deref().map_or(f32::NEG_INFINITY, score));
            if s >= least && (near_cost > best || s > best_score) {
                meant = near.char;
                best = near_cost;
                best_score = s;
            }
        }
        if meant != c && code.len() < 64 {
            self.at |= 1 << code.len();
        }
        meant
    }

    /// `places`: the places of a [length]-key code read as a neighbour, one range each: the code row draws them dimmer.
    pub fn places(&self, length: usize) -> Vec<(i32, i32)> {
        (0..length.min(64)).filter(|&i| self.at & (1 << i) != 0).map(|i| (i as i32, i as i32)).collect()
    }

    /// `marks`: whether a key of the code was read as another.
    pub fn marks(&self) -> bool {
        self.at != 0
    }

    /// `inserted`: a key put in at [cursor].
    pub fn inserted(&mut self, cursor: usize, length: usize) {
        if cursor >= length || cursor >= 64 {
            return;
        }
        let before = (1u64 << cursor) - 1;
        self.at = (self.at & before) | ((self.at & !before) << 1);
    }

    /// `deleted`.
    pub fn deleted(&mut self, cursor: usize) {
        if cursor >= 64 {
            return;
        }
        let before = (1u64 << cursor) - 1;
        self.at = (self.at & before) | ((self.at >> 1) & !before);
    }

    pub fn clear(&mut self) {
        self.at = 0;
    }

    fn cost_of(&self, c: u16, touch: &Touch, near: &Near, hooks: &SlipHooks) -> f32 {
        if near.char == c || !self.readable(near.char, hooks) || self.options.end_keys.contains(&near.char) {
            f32::NAN
        } else {
            self.costs.cost.of(touch, near, false)
        }
    }

    // the table's first text of [code]; none where it leads nowhere, to pinyin alone, or to [whole]
    fn first_of(
        &self,
        table: &TableDictionary,
        code: &[u16],
        whole: &Option<Vec<u16>>,
        hooks: &SlipHooks,
    ) -> Option<Vec<u16>> {
        if !(hooks.leads_anywhere)(code) {
            return None;
        }
        let text = table.text(table.first_of(code)?);
        if whole.as_ref() == Some(&text) { None } else { Some(text) }
    }

    fn readable(&self, c: u16, hooks: &SlipHooks) -> bool {
        let o = &self.options;
        (hooks.is_code)(c) && Some(c) != o.matching_key && Some(c) != o.pinyin_key && !o.selection_keys.contains(&c)
    }
}
