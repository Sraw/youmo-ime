// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 辅助码's imported table, for the app's settings: written into the App Group's user directory the keyboard reads.

use std::path::Path;
use youmo_engine::stroke::aux_code;

/// An import's outcome: [failure] `too_large`, `not_text`, `empty` or `write` (the last table kept), else what it kept.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AuxImport {
    pub failure: Option<String>,
    pub chars: u32,
    pub codes: u32,
    pub skipped: u32,
}

/// [bytes], a `字=码` file the user chose, as the table [user_dir]'s keyboard reads.
#[uniffi::export]
pub fn aux_code_import(user_dir: String, bytes: Vec<u8>) -> AuxImport {
    match aux_code::import_into(Path::new(&user_dir), &bytes) {
        Ok(i) => AuxImport { failure: None, chars: i.chars as u32, codes: i.codes as u32, skipped: i.skipped as u32 },
        Err(e) => AuxImport { failure: Some(e.key().into()), chars: 0, codes: 0, skipped: 0 },
    }
}

/// How many characters [user_dir]'s imported table has, 0 for none.
#[uniffi::export]
pub fn aux_code_imported(user_dir: String) -> u32 {
    aux_code::imported_chars(Path::new(&user_dir)) as u32
}
