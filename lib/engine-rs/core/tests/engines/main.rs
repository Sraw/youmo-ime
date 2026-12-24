// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine through its doors (`runtime::Engines`), over data each test makes in memory.

// what makes the shipped data: youmo-dict is a program, so its builders come in by path
#[allow(dead_code)]
#[path = "../../../dict/src/char_readings.rs"]
mod char_readings;
#[allow(dead_code)]
#[path = "../../../dict/src/container.rs"]
mod container;
#[allow(dead_code)]
#[path = "../../../dict/src/english.rs"]
mod english;
#[allow(dead_code)]
#[path = "../../../dict/src/ngram.rs"]
mod ngram;
#[allow(dead_code)]
#[path = "../../../dict/src/pinyin.rs"]
mod pinyin;
#[allow(dead_code)]
#[path = "../../../dict/src/text.rs"]
mod text;

mod asides;
mod english_words;
mod fixture;
mod fuzzy_even;
mod glides;
mod imports;
mod ink;
mod keyboards;
mod learning;
mod models;
mod reading;
mod tables;
mod upkeep;
