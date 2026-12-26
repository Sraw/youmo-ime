// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Voice input's decisions for every platform, ported from ime-core's `input/voice`: the sound before any model hears
//! it, the segments, choosing among the recognizer's guesses, the polish and the talk's state. Sans IO: no audio is
//! read and no model is called here; the platform runs them and hands back what they said. Text is UTF-16 code units
//! and every float is computed as the JVM computes it, the same on every processor; the golden files recorded
//! of the Kotlin it came from are the standard.

pub mod blocking;
mod chars;
pub mod choice;
pub mod end;
pub mod fdlibm;
pub mod fun;
pub mod jmath;
pub mod jtext;
pub mod live;
pub mod marks;
pub mod numbers;
pub mod polish;
pub mod post;
pub mod probe;
pub mod quiet;
pub mod run;
pub mod said;
pub mod segments;
pub mod session;
pub mod sound;
pub mod spaces;
pub mod taken;
pub mod talk;
pub mod text;
pub mod values;
pub mod writing;
