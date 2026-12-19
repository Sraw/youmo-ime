// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The learning record (`learn.log`) and what it says (`engine/learn` of ime-core): its records and their
//! bytes, the state they build, the imported words; the user's controls and the backups.

pub mod backup;
pub mod clock;
pub mod commit_rows;
pub mod control;
pub mod converted;
mod day_counts;
mod gb2312;
pub mod habit_ranker;
pub mod habits;
pub mod imported;
pub mod kept;
pub mod keyed_rows;
pub mod last_word;
pub mod log;
pub mod phrases;
pub mod record;
pub mod records;
pub mod simplifier;
pub mod spelled_form;
pub mod staged;
pub mod state;
pub mod testing;

pub use day_counts::DayCounts;
pub use habits::{Habits, LearnTo, LogHabits, Off};
pub use imported::ImportedWords;
pub use last_word::LastWord;
pub use log::{LearnLog, LogOptions};
pub use record::{Before, Code, Commit, EnCommit, First, Head, LearnRecord, Mine, Pending, Row, Take, Word, Words};
pub use simplifier::Simplifier;
pub use state::{Changes, LearnState};
