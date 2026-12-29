// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 辅助码's imported table: read and written by the engine's rules, into the user directory the engine reads it from.

use std::path::Path;
use youmo_engine::stroke::aux_code::{self, AuxScheme};

/// An import's outcome: [failure] `too_large`, `too_many`, `not_text`, `empty` or `write` (the last table kept), else what it kept,
/// and whether 乱序17 types it: its letters stand for initials.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsAuxImport {
    pub failure: Option<String>,
    pub chars: u32,
    pub codes: u32,
    pub skipped: u32,
    pub on_luan17: bool,
}

/// [bytes], a file of characters and their codes the user chose, as the table [user_dir]'s engine reads.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn aux_code_import(user_dir: String, bytes: Vec<u8>) -> RsAuxImport {
    match aux_code::import_into(Path::new(&user_dir), &bytes) {
        Ok(i) => RsAuxImport {
            failure: None,
            chars: i.chars as u32,
            codes: i.codes as u32,
            skipped: i.skipped as u32,
            on_luan17: i.by_initials,
        },
        Err(e) => RsAuxImport { failure: Some(e.key().into()), chars: 0, codes: 0, skipped: 0, on_luan17: false },
    }
}

/// [user_dir]'s imported table: how many characters it has, 0 for none, and [RsAuxImport]'s `on_luan17`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsAuxKept {
    pub chars: u32,
    pub on_luan17: bool,
}

#[cfg_attr(feature = "binding", uniffi::export)]
pub fn aux_code_imported(user_dir: String) -> RsAuxKept {
    let (chars, on_luan17) = aux_code::imported(Path::new(&user_dir));
    RsAuxKept { chars: chars as u32, on_luan17 }
}

/// `AuxCode`'s values whose table is none of a text pack's [paths]: all but 自然码 before v5.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn aux_codes_lacking(paths: Vec<String>) -> Vec<String> {
    let lacking = AuxScheme::lacking(|f| paths.iter().any(|p| p == f));
    lacking.into_iter().map(|s| s.key().to_string()).collect()
}
