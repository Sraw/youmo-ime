// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A long-press menu as the keyboard shows it (`LearningMenu`): rows from [Menu], their ops, and 为什么排在这's
//! reason.

use super::learning_op::{CandidateAct, LearningOp, Menu, MenuItem, OnCandidate, Why, WordKind};
use crate::learn::habit_ranker::Tier;
use crate::learn::record::{Code, kinds};
use crate::stroke::lookup::BLOCK_TABLE;
use crate::text::{Text, u16s};

/// A menu row (`LearningMenu.Row`); [Row::Delete] and [Row::Forget] are one item, named by the word's kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Row {
    /// 删除: the user's own word, added or imported.
    Delete,
    /// 忘掉学到的: the dictionary's.
    Forget,
    Block,
    Pin,
    Unpin,
    /// 往后排, and its undoing.
    Demote,
    Undemote,
    /// 从自定义词组中删除: a custom phrase or built-in date.
    DeletePhrase,
    /// 从常用词中删除: a common word's replacement.
    DeleteCommonWord,
    NoPredict,
    Why,
}

pub fn rows(menu: &Menu) -> Vec<Row> {
    menu.items
        .iter()
        .map(|item| match item {
            MenuItem::Delete => {
                if menu.kind == WordKind::Dictionary {
                    Row::Forget
                } else {
                    Row::Delete
                }
            }
            MenuItem::Block => Row::Block,
            MenuItem::Pin => Row::Pin,
            MenuItem::Unpin => Row::Unpin,
            MenuItem::Demote => Row::Demote,
            MenuItem::Undemote => Row::Undemote,
            MenuItem::DeletePhrase => Row::DeletePhrase,
            MenuItem::DeleteCommonWord => Row::DeleteCommonWord,
            MenuItem::NoPredict => Row::NoPredict,
            MenuItem::Why => Row::Why,
        })
        .collect()
}

/// The op [row] sends for candidate [text] at [index] (from the shown page if [paged]); None for [Row::Why], shown
/// from the menu itself.
pub fn op(row: Row, index: i32, text: Text, paged: bool) -> Option<LearningOp> {
    let act = match row {
        Row::Delete | Row::Forget => CandidateAct::Delete,
        Row::Block => CandidateAct::Block,
        Row::Pin => CandidateAct::Pin,
        Row::Unpin | Row::DeletePhrase | Row::DeleteCommonWord => CandidateAct::Unpin,
        Row::Demote => CandidateAct::Demote,
        Row::Undemote => CandidateAct::Undemote,
        Row::NoPredict => CandidateAct::NoPredict,
        Row::Why => return None,
    };
    Some(on_candidate(OnCandidate::new(act, index, text), paged))
}

pub fn on_candidate(op: OnCandidate, paged: bool) -> LearningOp {
    if paged { LearningOp::OnPage(op) } else { LearningOp::OnCandidate(op) }
}

/// A block reaches everywhere, so it asks first.
pub fn confirms(row: Row) -> bool {
    row == Row::Block
}

/// 为什么排在这's reason (`LearningMenu.Reason`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reason {
    Pinned,
    /// 往后排 by the user under these keys.
    Demoted,
    FirstHere,
    Across,
    /// 双拼: a user-typed word read by lone keys, put up front.
    Alone,
    /// 笔画: a user-typed word, by the strokes its characters start with.
    Strokes,
    Used,
    /// No lower than second: picked over the first under its 简拼.
    Floored,
    /// Up to third: used typed in full on this keyboard.
    Lifted,
    Mine,
    Imported,
    Dictionary,
    Prediction,
    /// The rest of a whole phrase, committed whole [Why::uses] times.
    Phrase,
    /// A table's word the user had it remember, used [Why::uses] times under the code.
    Remembered,
    /// A sentence of the user's dictionary, offered whole as its start is typed.
    Long,
    Unknown,
}

impl Reason {
    /// Kotlin's enum name.
    pub fn name(self) -> &'static str {
        match self {
            Reason::Pinned => "PINNED",
            Reason::Demoted => "DEMOTED",
            Reason::FirstHere => "FIRST_HERE",
            Reason::Across => "ACROSS",
            Reason::Alone => "ALONE",
            Reason::Strokes => "STROKES",
            Reason::Used => "USED",
            Reason::Floored => "FLOORED",
            Reason::Lifted => "LIFTED",
            Reason::Mine => "MINE",
            Reason::Imported => "IMPORTED",
            Reason::Dictionary => "DICTIONARY",
            Reason::Prediction => "PREDICTION",
            Reason::Phrase => "PHRASE",
            Reason::Remembered => "REMEMBERED",
            Reason::Long => "LONG",
            Reason::Unknown => "UNKNOWN",
        }
    }
}

pub fn reason(why: Option<&Why>) -> Reason {
    let Some(why) = why else { return Reason::Unknown };
    let reason = why.tier.map(tier_reason);
    if !why.whole.is_empty() {
        Reason::Phrase
    } else if why.demoted {
        Reason::Demoted
    } else if why.remembered && why.tier != Some(Tier::Pinned) {
        Reason::Remembered
    } else if why.long && why.tier != Some(Tier::Pinned) && why.tier != Some(Tier::FirstHere) {
        Reason::Long
    } else if why.code.as_ref().is_some_and(|c| kinds::is(&c.kind, kinds::PREDICTION)) {
        // a 联想's tier only tells what the user did after that word: the predictor's order is no dictionary's
        reason.filter(|r| matches!(r, Reason::Pinned | Reason::FirstHere | Reason::Used)).unwrap_or(Reason::Prediction)
    } else {
        let strokes = |c: &Code| c.kind == kinds::table(&u16s(BLOCK_TABLE));
        match reason {
            Some(Reason::Alone) if why.code.as_ref().is_some_and(strokes) => Reason::Strokes,
            _ => reason.unwrap_or(Reason::Unknown),
        }
    }
}

fn tier_reason(tier: Tier) -> Reason {
    match tier {
        Tier::Pinned => Reason::Pinned,
        Tier::FirstHere => Reason::FirstHere,
        Tier::Across => Reason::Across,
        Tier::Alone => Reason::Alone,
        Tier::Used => Reason::Used,
        Tier::Floored => Reason::Floored,
        Tier::Lifted => Reason::Lifted,
        Tier::Mine => Reason::Mine,
        Tier::Imported => Reason::Imported,
        Tier::Dictionary => Reason::Dictionary,
    }
}
