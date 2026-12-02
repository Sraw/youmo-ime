// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A glide over the keys (`engine/glide`): the layout's key centres ([`GlideLayout`]) and a path as decoders
//! walk it ([`GlidePath`]). English's decoder is [`crate::english::GlideDecoder`].

mod layout;
mod path;

pub use layout::{GlideLayout, LETTERS, ROW_HEIGHT};
pub use path::{GlidePath, MAX_STEPS, SAMPLES, Weights, dense, resample, thin};
