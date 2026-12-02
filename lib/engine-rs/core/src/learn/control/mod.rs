// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's controls over what was learned (`learn/control`): acts taken back, the clears, and how they rewrite
//! the log.

pub mod learning_control;
pub mod log_rewrites;

pub use learning_control::{LearningControl, Span, TakenBack};
