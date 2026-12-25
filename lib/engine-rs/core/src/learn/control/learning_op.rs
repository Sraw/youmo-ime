// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the user asks of the learning, through one call (`LearningOp`, `LearningResult`) so the door and its fakes
//! stay small; the session acts are the runtime's to do.

use super::backup_ops::{BackupOp, BackupResult};
use super::learning_control::Span;
use crate::learn::habit_ranker::Tier;
use crate::learn::record::Code;
use crate::runtime::UserWord;
use crate::text::Text;

/// What a long press on a candidate does (`LearningOp.OnCandidate`'s kinds).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum CandidateAct {
    Menu,
    /// 删除 (the user's own words) or 忘掉学到的 (the dictionary's): forgets everything learned of the text.
    Delete,
    /// 屏蔽, after confirming [Menu::scope].
    Block,
    /// 固定首位 under the typed keys, replacing any pin.
    Pin,
    /// 取消固定, also 从自定义词组中删除: the candidate's kind tells the engine which.
    Unpin,
    /// 往后排 under the typed keys (`LearningOp.Demote`).
    Demote,
    /// 取消往后排 (`LearningOp.Demote` off).
    Undemote,
    /// 不再联想.
    NoPredict,
    /// 复制给开发者: the candidates of these keys with tiers and uses, no preceding text.
    Report,
}

impl CandidateAct {
    /// Kotlin's class name.
    pub fn name(self) -> &'static str {
        match self {
            CandidateAct::Menu => "Menu",
            CandidateAct::Delete => "Delete",
            CandidateAct::Block => "Block",
            CandidateAct::Pin => "Pin",
            CandidateAct::Unpin => "Unpin",
            CandidateAct::Demote | CandidateAct::Undemote => "Demote",
            CandidateAct::NoPredict => "NoPredict",
            CandidateAct::Report => "Report",
        }
    }
}

/// A long press on candidate [index]; [text] as shown: if the list changed, the op does nothing
/// ([LearningResult::Unavailable]) (`LearningOp.OnCandidate`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OnCandidate {
    pub act: CandidateAct,
    pub index: i32,
    pub text: Text,
}

impl OnCandidate {
    pub fn new(act: CandidateAct, index: i32, text: Text) -> Self {
        OnCandidate { act, index, text }
    }

    /// Another [index], or [text] too (the engine's text of one the host shows converted: 繁體) (`at`).
    pub fn at(&self, index: i32, text: Option<Text>) -> OnCandidate {
        OnCandidate { act: self.act, index, text: text.unwrap_or_else(|| self.text.clone()) }
    }
}

/// Which lexicon page list (`LearningOp.Listed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Listed {
    Pins,
    NoPredict,
    TableBlocks,
    Demoted,
}

/// What the user asks of the learning (`LearningOp`).
#[derive(Clone, Debug, PartialEq)]
pub enum LearningOp {
    OnCandidate(OnCandidate),
    /// Its index counted from the shown page's first candidate (a hardware keyboard's paged list).
    OnPage(OnCandidate),
    /// The chip's 撤销 of [LearningResult::Done]'s undo.
    Undo(i64),
    /// That undo is no longer offered: what it would take back need not be held.
    UndoGone(i64),
    /// 「用我的输入习惯」 on or off: sessions are rebuilt.
    UseHabits(bool),
    /// 清掉最近.
    ClearRecent(Span),
    /// 清空学到的; true: 「全部清空」, back to as installed, added and blocked words too.
    ClearLearned(bool),
    /// The counts the clear confirmation and lexicon page show.
    Overview,
    /// Whether learning is saving to disk now (no counting), asked each time the ⋯ panel opens.
    Saving,
    /// A lexicon page list: pins, predictions off, a table's per-code blocks.
    ListItems(Listed),
    /// 一起删掉 on the lexicon page: added words deleted, learned ones forgotten, blocked ones shown again; undoable.
    RemoveWords(Vec<UserWord>),
    /// English words forgotten: uses, pairs, whether added or never corrected; undoable.
    ForgetEnglish(Vec<Text>),
    /// 编辑 of a listed word: [LearningResult::Unavailable] where [text] [pinyin] does not read, [LearningResult::Failed]
    /// where the disk refused it; either way the word is as it was.
    EditWord {
        word: UserWord,
        text: Text,
        pinyin: Text,
    },
    /// 恢复 English correction of the texts, uses kept.
    RestoreCorrection(Vec<Text>),
    /// 「以后总是换」 of an added word on or off.
    VoiceAlways {
        text: Text,
        on: bool,
    },
    /// Removes the items from their [LearningOp::ListItems] list.
    RemoveItems(Vec<ListedItem>),
    /// What the settings ask of the backups (`BackupOp`, a `LearningOp` in Kotlin).
    Backup(BackupOp),
}

/// `LearningResult.Done`'s undo for none.
pub const NO_UNDO: i64 = 0;

/// What a word is to the user, which names what deleting it does (`WordKind`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WordKind {
    Dictionary,
    Mine,
    Added,
    Imported,
}

/// A long-press menu's item (`MenuItem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MenuItem {
    Delete,
    Block,
    Pin,
    Unpin,
    /// 往后排, and its undoing.
    Demote,
    Undemote,
    DeletePhrase,
    DeleteCommonWord,
    NoPredict,
    Why,
}

/// Where a block reaches (`BlockScope`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockScope {
    Everywhere,
    /// A table's candidate: blocked under the typed code alone.
    UnderCode,
}

/// Why a candidate is where it is (`Why`): its [tier] (None: unknown), [uses] under [code] in the last 30 typing
/// days; for a whole phrase's rest, [whole] and its whole commits; [remembered] a table's word the user had it
/// remember under [code]; [long] a sentence of the user's dictionary the input reads the start of; [demoted] put past
/// the first page there by the user (往后排).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Why {
    pub tier: Option<Tier>,
    pub uses: i32,
    pub code: Option<Code>,
    pub whole: Text,
    pub remembered: bool,
    pub long: bool,
    pub demoted: bool,
}

/// A pin ([code], word), a word [blocked] under a table's [code] or [demoted] under a [code], or a prediction off
/// after [prev] (`ListedItem`).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ListedItem {
    pub code: Option<Code>,
    pub prev: Text,
    pub text: Text,
    pub reading: Text,
    pub blocked: bool,
    pub demoted: bool,
}

/// A long-press menu (`LearningResult.Menu`): [kind] names the delete (删除 or 忘掉学到的), [items] in order, [why] the
/// reason, [scope] where a block reaches.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Menu {
    pub text: Text,
    pub kind: WordKind,
    pub items: Vec<MenuItem>,
    pub why: Option<Why>,
    pub scope: BlockScope,
}

/// The counts the clear confirmation and lexicon page show (`LearningResult.Overview`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Overview {
    pub mine: i32,
    pub added: i32,
    pub pinned: i32,
    pub blocked: i32,
    pub no_predict: i32,
    pub habits: bool,
    pub saving: bool,
    pub demoted: i32,
}

/// What an op did (`LearningResult`).
#[derive(Clone, Debug, PartialEq)]
pub enum LearningResult {
    /// Nothing done: no engine yet, the list changed, nothing learned there, or nowhere to keep it (direct boot).
    Unavailable,
    /// The undo names it for [LearningOp::Undo]; [NO_UNDO] for none.
    Done(i64),
    Menu(Menu),
    Text(Text),
    /// The disk failed: nothing done.
    Failed,
    /// Learned since an epoch minute (`ALL` for everything) is gone.
    Cleared(i32),
    Overview(Overview),
    /// [rewrites] false: no rewrite (clear, restore, undo) possible till restart, so a failure says to restart only
    /// where that helps. [whole] false: the disk refused some of what was learned since, whatever it took after,
    /// or a list of the user's did not read. [refused]: changes the disk did not take so far, the lists' too.
    Saving {
        saving: bool,
        rewrites: bool,
        whole: bool,
        refused: i32,
    },
    Listed(Vec<ListedItem>),
    /// A backup op's answer (`BackupResult`, a `LearningResult` in Kotlin).
    Backup(BackupResult),
}
