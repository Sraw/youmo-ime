// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The table input methods (`engine/table`: 五笔, 仓颉, 二笔, 自然码): a code table read as its header says
//! ([`TableDictionary`], with its 组词规则, [`PhraseRules`]), a typed code's candidates ranked as the table session
//! shows them ([`TableLookup`]), keys tapped off-centre read as their neighbours ([`TableSlips`]), and the model's
//! weights for 调频 ([`TextWords`](crate::lattice::TextWords)). What the user learned reaches the ranking through [`UserState`].
//! The session itself is [`TableSession`]: keys, picks, 顶字, the pinyin lookup ([`PinyinLookUp`]), habits, 联想,
//! remembered words ([`SavedPhrases`]) and the codes words are offered under ([`table_code`]).

pub mod coded_index;
mod coded_words;
mod dictionary;
mod language;
mod look_up;
mod lookup;
mod merged;
mod offer_code;
mod options;
mod ranking;
mod roots;
mod rules;
mod saved;
mod session;
mod session_rank;
#[cfg(test)]
pub(crate) mod session_tests;
mod shared;
mod slips;

pub use coded_words::CodedWords;
pub use dictionary::{CharSet, MAX_MATCHES, TableDictionary};
pub use language::{TableLanguage, TablePredictor, TableUser};
pub use look_up::{Looked, PinyinLookUp};
pub use lookup::{NoUser, Pick, Ranking, TableLookup, UserState, Weighing};
pub use merged::{Coded, Item, entry_item};
pub use offer_code::table_code;
pub use options::TableOptions;
pub use roots::{KeyLabels, TableRoots};
pub use rules::{PhraseRules, code_point_count, code_points};
pub use saved::{ByCode, SavedPhrases, Tapped};
pub use session::{TableParts, TableSession};
pub use shared::{NoShared, SharedWords};
pub use slips::{SLIPS, Score, SlipCosts, SlipHooks, TableSlips};
