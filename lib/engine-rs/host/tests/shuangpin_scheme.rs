// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 双拼's 方案 on a phone the app is new on.

use youmo_engine::runtime::settings::{ModelLevel, SCHEMES};
use youmo_host::engine_options::{EngineOptions, SHUANGPIN_PROFILE};

// @Uat("SP-27")
#[test]
fn a_new_installs_shuangpin_is_xiaohe_with_nothing_to_tell_and_stays_so() {
    let mut options = EngineOptions::new();
    options.load("", false);
    assert_eq!(Some("Xiaohe"), options.get(SHUANGPIN_PROFILE));
    assert!(options.scheme_migrated().is_none(), "no notice");
    assert_eq!("XIAOHE", options.to_settings(ModelLevel::High).scheme_name());
    // the phone started again
    let mut again = EngineOptions::new();
    again.load(&options.text(), false);
    assert_eq!(Some("Xiaohe"), again.get(SHUANGPIN_PROFILE));
    assert!(again.scheme_migrated().is_none());
}

// @Uat("SP-27")
#[test]
fn the_schemes_offered_are_the_five_kept() {
    assert_eq!(["Ziranma", "MS", "Xiaohe", "Shoudao", "Luan17"], SCHEMES.map(|(name, _)| name));
}
