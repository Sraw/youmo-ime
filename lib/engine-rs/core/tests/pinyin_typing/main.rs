// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What is typed on each pinyin keyboard as its session reads and shows it: the cursor, the code line, the bar,
//! 简拼, 拆字, and what the habits put first; over a few words each test names.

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

mod abbrev;
mod asides;
mod bar;
mod boards;
mod chaizi;
mod coarse;
mod cursor;
mod demote;
mod habit;
mod kept;
mod keys_shown;
mod marked;
mod mixed;
mod reads_along;
mod touches;
#[allow(dead_code)]
#[path = "../pinyin_session/typist.rs"]
mod typist;
