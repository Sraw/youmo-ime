// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A glide over the keys (`engine/glide`): the layout's key centres ([`GlideLayout`]) and a path as decoders
//! walk it ([`GlidePath`]). English's decoder is [`crate::english::GlideDecoder`].

#[cfg(feature = "golden")]
pub mod dump;
mod layout;
mod path;
pub mod pinyin_glide;
pub mod session;
pub mod table_glide;

pub use layout::{GlideLayout, LETTERS, ROW_HEIGHT};
pub use path::{GlidePath, MAX_STEPS, SAMPLES, Weights, dense, resample, thin};
pub use pinyin_glide::{GlideUser, PinyinGlide, Spelling};
pub use session::GlideSession;
pub use table_glide::{TableGlide, TableGlideUser};
