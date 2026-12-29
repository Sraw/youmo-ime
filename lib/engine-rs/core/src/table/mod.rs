// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The table input methods (`engine/table`: 五笔, 仓颉, 二笔, 自然码): a code table read as its header says
//! ([`TableDictionary`], with its 组词规则, [`PhraseRules`]), a typed code's candidates ranked as the table session
//! shows them (`session_rank`), keys tapped off-centre read as their neighbours ([`TableSlips`]), and the model's
//! weights for the 重码 ([`TextWords`](crate::lattice::TextWords)). The session itself is [`TableSession`]: keys, picks,
//! 顶字, the pinyin lookup ([`PinyinLookUp`]), habits, 联想, what is learned of characters typed one at a time, and the words an older version remembered
//! ([`SavedPhrases`]). On keys of several letters ([`Grouping`]) the keys typed may be several codes at once: `grouped`
//! keeps those the table goes on from, `grouped_rank` orders what they give. With 整句连打 on, codes typed on end are a sentence: `sentence` joins the words the runs of keys
//! may be, `session_sentence` is what the session does with it.

pub mod coded_index;
pub(crate) mod coded_words;
mod dictionary;
mod grouped;
mod grouped_rank;
mod language;
mod look_up;
mod merged;
mod options;
mod ranking;
mod roots;
mod rules;
mod saved;
mod sentence;
mod session;
mod session_rank;
mod session_sentence;
#[cfg(test)]
pub(crate) mod session_tests;
mod shared;
mod slips;

pub use coded_words::CodedWords;
pub use dictionary::{CharSet, MAX_MATCHES, TableDictionary};
pub use grouped::Grouping;
pub use language::{OfWord, TableLanguage, TablePredictor, TableUser};
pub use look_up::{HandedBack, LookUpSession, Looked, PinyinLookUp};
pub use merged::{Coded, Item, entry_item};
pub use options::{SHORT, TableOptions};
pub use roots::{KeyLabels, TableRoots};
pub use rules::{PhraseRules, code_points};
pub use saved::{ByCode, SavedPhrases};
pub use session::{TableParts, TableSession};
pub use shared::{NoShared, SharedWords, longer_first};
pub use slips::{SLIPS, Score, SlipCosts, SlipHooks, TableSlips};
