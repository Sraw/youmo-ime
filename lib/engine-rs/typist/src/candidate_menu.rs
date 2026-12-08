// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The board crate's `candidate_menu` (X4d step 3) as it is there, until that merges: then it is used from there.
//!
//! A held candidate's menu (ime-core's `CandidateMenu`): its lines, what each says and what a tap on it does.

use youmo_engine::learn::control::learning_menu::{self, Reason, Row};
use youmo_engine::learn::control::learning_op::{BlockScope, CandidateAct, Menu, OnCandidate, Why};
use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::learn::record::kinds;
use youmo_engine::text::Text;

/// The wording `key` (Android's string resource's name; `cancel` is its system's) with, in this order, the candidate's
/// `text`, the name of the input method `im` and `count`, which picks the plural.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub key: &'static str,
    pub text: Option<Text>,
    pub im: Option<Text>,
    pub count: Option<i32>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// `done` said with its undo; [NOT_DONE] where the list changed under the menu.
    Learn(LearningOp, Said),
    /// Its text copied and the wording said; nothing where there is none.
    Report(LearningOp, Said),
    Phrase(Phrase),
}

pub const NOT_DONE: &str = "learning_not_done";

/// Quick input's. [Restore](Phrase::Restore) undoes [Delete](Phrase::Delete).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phrase {
    Commit,
    Copy,
    Edit,
    Delete,
    Restore,
}

/// A tap does `act` and shows `then` in the lines' place, None closing the menu. Not `enabled`: a line to read.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub label: Said,
    pub act: Option<Act>,
    pub then: Option<Vec<Line>>,
    pub enabled: bool,
}

/// The engine's, None where it has none; `text`: the candidate as shown.
pub fn lines(menu: &LearningResult, index: i32, text: &Text, paged: bool) -> Option<Vec<Line>> {
    let LearningResult::Menu(menu) = menu else { return None };
    let line = |row| {
        let label = said(label(row));
        match learn(menu, row, index, text, paged) {
            None => Line { then: Some(why(menu.why.as_ref(), index, text, paged)), ..line(label, None) },
            // never where the finger that picked the row still is: a slow double tap blocked
            Some(act) if learning_menu::confirms(row) => {
                let reach = read_only(Said { text: Some(text.clone()), ..said(scope(menu.scope)) });
                let confirm = line(said("learning_block_confirm"), Some(act));
                Line { then: Some(vec![reach, line(said("cancel"), None), confirm]), ..line(label, None) }
            }
            act => line(label, act),
        }
    };
    let lines: Vec<Line> = learning_menu::rows(menu).into_iter().map(line).collect();
    (!lines.is_empty()).then_some(lines)
}

/// Forgotten without the menu, as its line does; None where it has none.
pub fn forget(menu: &LearningResult, index: i32, text: &Text, paged: bool) -> Option<Act> {
    let LearningResult::Menu(menu) = menu else { return None };
    let row = learning_menu::rows(menu).into_iter().find(|r| matches!(r, Row::Delete | Row::Forget))?;
    learn(menu, row, index, text, paged)
}

/// Quick input's; `mine`: not the app's.
pub fn phrase_lines(mine: bool) -> Vec<Line> {
    let act = |key, phrase| line(said(key), Some(Act::Phrase(phrase)));
    let mut lines = vec![act("quick_phrase_commit", Phrase::Commit), act("quick_phrase_copy", Phrase::Copy)];
    if mine {
        let deleted = vec![read_only(said("quick_phrase_deleted")), act("undo", Phrase::Restore)];
        lines.push(act("edit", Phrase::Edit));
        lines.push(Line { then: Some(deleted), ..act("delete", Phrase::Delete) });
    }
    lines
}

fn said(key: &'static str) -> Said {
    Said { key, ..Said::default() }
}

fn line(label: Said, act: Option<Act>) -> Line {
    Line { label, act, then: None, enabled: true }
}

fn read_only(label: Said) -> Line {
    Line { enabled: false, ..line(label, None) }
}

// the engine's text (國家 shown, 国家 its): what the act names, checked by the engine
fn learn(menu: &Menu, row: Row, index: i32, text: &Text, paged: bool) -> Option<Act> {
    let op = learning_menu::op(row, index, menu.text.clone(), paged)?;
    Some(Act::Learn(op, Said { text: Some(text.clone()), ..said(done(row)?) }))
}

fn why(why: Option<&Why>, index: i32, text: &Text, paged: bool) -> Vec<Line> {
    let report = learning_menu::on_candidate(OnCandidate::new(CandidateAct::Report, index, text.clone()), paged);
    let copy = Act::Report(report, said("learning_report_copied"));
    vec![read_only(reason(why)), line(said("learning_copy_report"), Some(copy))]
}

fn scope(scope: BlockScope) -> &'static str {
    match scope {
        BlockScope::Everywhere => "learning_block_everywhere",
        BlockScope::UnderCode => "learning_block_under_code",
    }
}

fn label(row: Row) -> &'static str {
    match row {
        Row::Delete => "learning_delete",
        Row::Forget => "learning_forget",
        Row::Block => "learning_block",
        Row::Pin => "learning_pin",
        Row::Unpin => "learning_unpin",
        Row::Demote => "learning_demote",
        Row::Undemote => "learning_undemote",
        Row::DeletePhrase => "learning_delete_phrase",
        Row::DeleteCommonWord => "learning_delete_common_word",
        Row::NoPredict => "learning_no_predict",
        Row::Why => "learning_why",
    }
}

/// None for 为什么, which explains and is never acted on.
fn done(row: Row) -> Option<&'static str> {
    Some(match row {
        Row::Delete => "learning_done_delete",
        Row::Forget => "learning_done_forget",
        Row::Block => "learning_done_block",
        Row::Pin => "learning_done_pin",
        Row::Unpin => "learning_done_unpin",
        Row::Demote => "learning_done_demote",
        Row::Undemote => "learning_done_undemote",
        Row::DeletePhrase => "learning_done_delete_phrase",
        Row::DeleteCommonWord => "learning_done_delete_common_word",
        Row::NoPredict => "learning_done_no_predict",
        Row::Why => return None,
    })
}

fn reason(why: Option<&Why>) -> Said {
    let reason = learning_menu::reason(why);
    let key = match reason {
        Reason::Pinned => "learning_why_pinned",
        Reason::Demoted => "learning_why_demoted",
        Reason::FirstHere => "learning_why_first_here",
        Reason::Across => "learning_why_across",
        Reason::Alone => "learning_why_alone",
        Reason::Floored => "learning_why_floored",
        Reason::Lifted => "learning_why_lifted",
        Reason::Mine => "learning_why_mine",
        Reason::Imported => "learning_why_imported",
        Reason::Dictionary => "learning_why_dictionary",
        Reason::Prediction => "learning_why_prediction",
        Reason::Long => "learning_why_long",
        Reason::Used => "learning_why_used",
        Reason::Phrase => "learning_why_phrase",
        Reason::Remembered => "learning_why_remembered",
        Reason::Unknown => "learning_why_unknown",
    };
    let counted = matches!(reason, Reason::Used | Reason::Phrase | Reason::Remembered);
    let im = || kinds::table_of(why.and_then(|w| w.code.as_ref()).map_or(&[], |c| &c.kind));
    Said { im: (reason == Reason::Remembered).then(im), count: counted.then(|| why.map_or(0, |w| w.uses)), ..said(key) }
}
