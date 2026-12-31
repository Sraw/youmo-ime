// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What listens on the computers, a process of its own beside the engine: orders in on its standard input, what it heard
//! out on its standard output, a line each. The engine has the types from here.

pub mod ask;
pub mod fake;
pub mod guard;
pub mod line;
pub mod memory;
