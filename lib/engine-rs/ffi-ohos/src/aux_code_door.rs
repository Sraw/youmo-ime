// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 辅助码's imported table, for the settings page: written into the user directory the keyboard's engine reads.

use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::Uint8Array;
use std::path::Path;
use youmo_engine::stroke::aux_code;

/// An import's outcome: [failure] `too_large`, `too_many`, `not_text`, `empty` or `write` (the last table kept), else what it kept,
/// and whether 乱序17 types it: its letters stand for initials.
#[napi(object)]
pub struct AuxImport {
    pub failure: Option<String>,
    pub chars: u32,
    pub codes: u32,
    pub skipped: u32,
    pub on_luan17: bool,
}

/// [bytes], a file of characters and their codes the user chose, as the table [user_dir]'s engine reads.
#[napi(catch_unwind)]
pub fn aux_code_import(user_dir: String, bytes: Uint8Array) -> AuxImport {
    match aux_code::import_into(Path::new(&user_dir), &bytes) {
        Ok(i) => AuxImport {
            failure: None,
            chars: i.chars as u32,
            codes: i.codes as u32,
            skipped: i.skipped as u32,
            on_luan17: i.by_initials,
        },
        Err(e) => AuxImport { failure: Some(e.key().into()), chars: 0, codes: 0, skipped: 0, on_luan17: false },
    }
}

/// [user_dir]'s imported table: how many characters it has, 0 for none, and [AuxImport]'s `on_luan17`.
#[napi(object)]
pub struct AuxKept {
    pub chars: u32,
    pub on_luan17: bool,
}

#[napi(catch_unwind)]
pub fn aux_code_imported(user_dir: String) -> AuxKept {
    let (chars, on_luan17) = aux_code::imported(Path::new(&user_dir));
    AuxKept { chars: chars as u32, on_luan17 }
}
