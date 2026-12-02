// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's controls over what was learned (`learn/control`): the ops the settings and the long-press menu send,
//! acts taken back, the clears and how they rewrite the log, the lexicon page's lists.

pub mod backup_ops;
pub mod learning_control;
pub mod learning_menu;
pub mod learning_op;
pub mod lexicon_view;
pub mod log_rewrites;

pub use backup_ops::{BackupOp, BackupResult};
pub use learning_control::{LearningControl, Span, TakenBack};
pub use learning_op::{LearningOp, LearningResult};
