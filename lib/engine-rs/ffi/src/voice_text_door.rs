// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Voice's text outside a talk for Android: the polish tagger's ids and labels around the model the app runs
//! (`VoicePolisher`), and 语音写法's file and checks (`VoiceWriting`, its page and `VoiceWritingManager`).

use crate::text::{Utf16, texts, units};
use crate::voice_door::{RsWritingRule, Samples};
use std::sync::Arc;
use youmo_voice::polish::VoicePolishVocab;
use youmo_voice::writing::{self, Problem, Rule, VoiceWriting};

/// The tagger's vocabulary: `[CLS] text [SEP]`'s ids for a text's code points.
#[derive(uniffi::Object)]
pub struct RsPolishVocab(VoicePolishVocab);

#[uniffi::export]
impl RsPolishVocab {
    #[uniffi::constructor]
    pub fn new(vocab: Vec<Utf16>, cls: i64, sep: i64, unk: i64) -> Arc<Self> {
        Arc::new(RsPolishVocab(VoicePolishVocab::new(&units(vocab), cls, sep, unk)))
    }

    pub fn encode(&self, text: Vec<i32>) -> Vec<i64> {
        self.0.encode(&text.into_iter().map(|c| c as u32).collect::<Vec<_>>())
    }
}

/// Each of [n] rows' best label of [logits]; none for logits not [n] rows of [width].
#[uniffi::export]
pub fn voice_polish_best(logits: Samples, n: u32, width: u32) -> Option<Vec<i32>> {
    let (n, width) = (n as usize, width as usize);
    (logits.0.len() == n * width).then(|| VoicePolishVocab::best(&logits.0, n, width))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum RsWritingProblem {
    NoSaid,
    SaidTooLong,
    MarkInSaid,
    NoWritten,
    WrittenTooLong,
    TabInWritten,
    BadFlag,
    TooMany,
    Newer,
}

impl From<Problem> for RsWritingProblem {
    fn from(p: Problem) -> Self {
        match p {
            Problem::NoSaid => RsWritingProblem::NoSaid,
            Problem::SaidTooLong => RsWritingProblem::SaidTooLong,
            Problem::MarkInSaid => RsWritingProblem::MarkInSaid,
            Problem::NoWritten => RsWritingProblem::NoWritten,
            Problem::WrittenTooLong => RsWritingProblem::WrittenTooLong,
            Problem::TabInWritten => RsWritingProblem::TabInWritten,
            Problem::BadFlag => RsWritingProblem::BadFlag,
            Problem::TooMany => RsWritingProblem::TooMany,
            Problem::Newer => RsWritingProblem::Newer,
        }
    }
}

/// [line] is 1-based.
#[derive(Clone, Debug, uniffi::Record)]
pub struct RsWritingSkipped {
    pub line: u32,
    pub text: Utf16,
    pub problem: RsWritingProblem,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct RsWritingRead {
    pub rules: Vec<RsWritingRule>,
    pub unread: Vec<Utf16>,
    pub skipped: Vec<RsWritingSkipped>,
    pub newer: bool,
}

#[derive(Clone, Debug, uniffi::Record)]
pub struct RsWritingImported {
    pub rules: Vec<RsWritingRule>,
    pub added: i32,
    pub updated: i32,
    pub full: Vec<RsWritingRule>,
}

fn told(r: Rule) -> RsWritingRule {
    RsWritingRule { said: Utf16(r.said), written: Utf16(r.written), after_number: r.after_number }
}

fn rules(v: Vec<RsWritingRule>) -> Vec<Rule> {
    v.into_iter().map(|r| Rule { said: r.said.0, written: r.written.0, after_number: r.after_number }).collect()
}

/// What keeps [said] → [written] from being a rule, none if nothing.
#[uniffi::export]
pub fn voice_writing_problem(said: Utf16, written: Utf16) -> Option<RsWritingProblem> {
    writing::problem(&said.0, &written.0).map(Into::into)
}

#[uniffi::export]
pub fn voice_writing_parse(text: Utf16) -> RsWritingRead {
    let r = writing::parse(&text.0);
    RsWritingRead {
        rules: r.rules.into_iter().map(told).collect(),
        unread: texts(r.unread),
        skipped: r
            .skipped
            .into_iter()
            .map(|s| RsWritingSkipped {
                line: u32::try_from(s.line).unwrap_or(u32::MAX),
                text: Utf16(s.text),
                problem: s.problem.into(),
            })
            .collect(),
        newer: r.newer,
    }
}

#[uniffi::export]
pub fn voice_writing_format(rules: Vec<RsWritingRule>, unread: Vec<Utf16>) -> Utf16 {
    Utf16(writing::format(&self::rules(rules), &units(unread)))
}

/// [rules] read from a file laid over [file], the page's.
#[uniffi::export]
pub fn voice_writing_importing(rules: Vec<RsWritingRule>, file: Vec<RsWritingRule>) -> RsWritingImported {
    let i = writing::importing(&self::rules(rules), &self::rules(file));
    RsWritingImported {
        rules: i.rules.into_iter().map(told).collect(),
        added: i.added,
        updated: i.updated,
        full: i.full.into_iter().map(told).collect(),
    }
}

/// What a talk writes of [text] after [before] with [units] (单位写成符号) and the user's [own] rules.
#[uniffi::export]
pub fn voice_writing_write(units: bool, own: Vec<RsWritingRule>, text: Utf16, before: Utf16) -> Utf16 {
    Utf16(VoiceWriting::new(units, &rules(own)).write(&text.0, &before.0))
}
