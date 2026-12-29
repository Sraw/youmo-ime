// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The input methods after an Android backup's restore, whose list is in fcitx's profile and not in `input-methods.json`.

#[uniffi::export]
pub fn merged_input_methods(backup: Vec<String>, phone: Vec<String>) -> Vec<String> {
    youmo_backup::merged_input_methods(backup, phone)
}
