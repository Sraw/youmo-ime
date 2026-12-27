// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! youmo-ime's input method engine, in Rust: every platform's (specs/rust-engine.md).
//!
//! What is here: the data container and `pinyin.data` read in place ([`data`]), full pinyin cut into
//! syllables ([`pinyin`]), the decoder that reads them as words and sentences ([`lattice`]), the table input
//! methods' lookup ([`table`]), 笔画's characters and words by their strokes ([`stroke`]), handwriting's sentences
//! from the recognizer's readings and the recognizer's inputs from ink ([`handwriting`]), English ([`english`]),
//! glide typing ([`glide`]), the sentence models ([`rerank`]), voice's post-processing ([`voice`]), custom phrases
//! ([`phrase`]), the user's words and imports ([`user`]), learning with its `learn.log` ([`learn`], [`store`]),
//! the sessions ([`session`]) and the engine that makes them ([`runtime`]). Scores are the same to
//! the bit on every platform, which the golden files hold them to.

pub mod data;
#[cfg(feature = "golden")]
pub mod dump;
pub mod english;
pub mod glide;
pub mod handwriting;
pub mod lattice;
pub mod learn;
pub mod phrase;
pub mod pinyin;
pub mod platform;
pub mod reading;
pub mod rerank;
pub mod runtime;
pub mod session;
#[cfg(feature = "golden")]
pub mod stand_in;
pub mod store;
pub mod stroke;
pub mod table;
#[cfg(feature = "golden")]
pub mod table_session_dump;
pub mod text;
pub mod user;
pub(crate) mod util;
pub mod voice;

pub use data::{DataError, PinyinData};
pub use lattice::{Candidate, Decoder, DecoderParts, Decoding};
pub use pinyin::{PinyinSegmenter, Segmenter, ShuangpinScheme, ShuangpinSegmenter, SyllableGraph};
