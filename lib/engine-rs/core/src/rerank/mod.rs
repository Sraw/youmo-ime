// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The sentence reranker (`engine/rerank` of ime-core): a small character-level transformer read from a
//! safetensors file, scoring the decoder's best readings after the text before, and the pickers that add its
//! scores to the decoder's. Its float work is the Kotlin kernel's to the bit: a fixed order, no fused
//! multiply-add, its own exp and log ([`kernel`]); the int8 products are exact integers.

pub mod json;
pub mod kernel;
pub mod matrix;
pub mod model;
pub mod reranker;
pub mod safetensors;

pub use matrix::Matrix;
pub use model::{Node, Scorer, SentenceModel};
pub use reranker::{GatedPicker, LargeHandle, Reading, Reranker, SentencePicker};
pub use safetensors::Safetensors;
