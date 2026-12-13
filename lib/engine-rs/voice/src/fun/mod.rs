// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The enhanced voice (Fun-ASR-Nano): cut by silero's odds into parts and blocks, ticked as they grow.

pub mod blocking;
pub mod config;
pub mod cutter;
pub mod hints;
pub mod talk;
pub mod timing;
pub mod typed;
