// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the enhanced voice asks of the phone it runs on (Kotlin's `RustFunPhone`).

use youmo_voice::fun::timing::{Tier, heat_tier, pick_cores};

/// Whether the phone is too hot, or is saving its battery, to recognize while speaking.
#[uniffi::export]
pub fn fun_heat(status: i32, headroom: Option<f32>, power_save: bool) -> bool {
    heat_tier(status, headroom, power_save) == Tier::PartByPart
}

#[uniffi::export]
pub fn fun_cores(max_freqs: Vec<i64>, allowed: i64, n: u32) -> i64 {
    pick_cores(&max_freqs, allowed, n as usize)
}
