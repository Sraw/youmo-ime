// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The pinyin session as someone types in it: what it shows, commits, learns and takes back, over a few words each
//! test names.

// what makes the shipped data: youmo-dict is a program, so its builders come in by path
#[allow(dead_code)]
#[path = "../../../dict/src/char_readings.rs"]
mod char_readings;
#[allow(dead_code)]
#[path = "../../../dict/src/container.rs"]
mod container;
#[allow(dead_code)]
#[path = "../../../dict/src/ngram.rs"]
mod ngram;
#[allow(dead_code)]
#[path = "../../../dict/src/pinyin.rs"]
mod pinyin;
#[allow(dead_code)]
#[path = "../../../dict/src/text.rs"]
mod text;

mod corrections;
mod direct_aux;
mod hints;
mod learn_log;
mod learning;
mod long;
mod nine_keys;
mod phrases;
mod predictions;
mod pressed_keys;
mod reads;
mod retype;
mod session;
mod shuangpin;
mod shuangpin_cursor;
mod slips;
mod touch;
mod typist;
mod undo;
mod zhuyin;
