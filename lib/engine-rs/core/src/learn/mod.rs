// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The learning record (`learn.log`) and what it says (`engine/learn` of ime-core): its records and their
//! bytes, the state they build, the imported words.

pub mod clock;
mod day_counts;
pub mod imported;
pub mod log;
pub mod phrases;
pub mod record;
pub mod records;
pub mod spelled_form;
pub mod state;

pub use day_counts::DayCounts;
pub use imported::ImportedWords;
pub use log::{LearnLog, LogOptions};
pub use record::{Before, Code, Commit, EnCommit, First, Head, LearnRecord, Mine, Pending, Row, Take, Word, Words};
pub use state::{Changes, LearnState};
