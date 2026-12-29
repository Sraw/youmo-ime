// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engines typed at through their doors over a few words compiled in memory, so each expected candidate is plain
//! from the data beside it.

mod disk;
mod small;

// the compilers' own source: their crate is a command alone, with no library to depend on; their unit tests run here
// again, accepted: a library made for this alone is not worth it
#[allow(dead_code)]
#[path = "../../../dict/src/char_readings.rs"]
mod char_readings;
#[allow(dead_code)]
#[path = "../../../dict/src/chars.rs"]
mod chars;
#[allow(dead_code)]
#[path = "../../../dict/src/container.rs"]
mod container;
#[allow(dead_code)]
#[path = "../../../dict/src/english.rs"]
mod english;
#[allow(dead_code)]
#[path = "../../../dict/src/lists.rs"]
mod lists;
#[allow(dead_code)]
#[path = "../../../dict/src/ngram.rs"]
mod ngram;
#[allow(dead_code)]
#[path = "../../../dict/src/pinyin.rs"]
mod pinyin;
#[allow(dead_code)]
#[path = "../../../dict/src/text.rs"]
mod text;

mod aux_direct;
mod faults;
mod filters;
mod grouped_tables;
mod indexing;
mod keyboards;
mod keys;
mod latin;
mod luan17_bar;
mod own_schemes;
mod partial_picks;
mod picking;
mod rare;
mod readings;
mod shared;
mod shuangpin;
mod stroke_words;
mod strokes;
mod tables;
mod typing;
mod user_words;
mod voice;
