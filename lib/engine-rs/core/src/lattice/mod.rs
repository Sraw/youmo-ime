// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Readings into words (`engine/lattice`): the lattice of every dictionary word over the syllable graph, the
//! beam search over it with the language model, and the decoder's sentences and first words.
//!
//! Ported so far: one decode from scratch with `Penalties()`. Not yet: user words, tones, the coarse list,
//! layer priors, reuse of the last decode across keys, and the other keyboards' readings.

mod arcs;
mod decoder;
mod penalties;

pub use decoder::{Candidate, Decoder, Decoding};
