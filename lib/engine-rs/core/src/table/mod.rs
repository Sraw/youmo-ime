// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The table input methods (`engine/table`: 五笔, 仓颉, 二笔, 自然码): a code table read as its header says
//! ([`TableDictionary`], with its 组词规则, [`PhraseRules`]), a typed code's candidates ranked as the table session
//! shows them ([`TableLookup`]), keys tapped off-centre read as their neighbours ([`TableSlips`]), and the model's
//! weights for 调频 ([`TextWords`]). What the user learned reaches the ranking through [`UserState`].

mod coded_words;
mod dictionary;
mod lookup;
mod options;
mod rules;
mod slips;
mod text_words;

pub use coded_words::CodedWords;
pub use dictionary::{CharSet, MAX_MATCHES, TableDictionary};
pub use lookup::{Coded, Item, NoUser, Pick, Ranking, TableLookup, UserState, Weighing};
pub use options::TableOptions;
pub use rules::{PhraseRules, code_point_count, code_points};
pub use slips::{SLIPS, Score, SlipCosts, SlipHooks, TableSlips};
pub use text_words::{MAX_WORD, ModelScores, TextWords, previous};
