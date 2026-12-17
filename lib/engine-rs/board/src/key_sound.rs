// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Once 按键音 plays at all: the theme's sound of the key's class, else its `letter`, where loaded; else the system's
//! click (ime-core's `KeySoundChoice`).

use youmo_scene::theme::sound_key::SoundKey;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    Theme {
        key: SoundKey,
        volume: f32,
    },
    /// [SYSTEM_VOLUME]: the system's own.
    System {
        key: SoundKey,
        volume: f32,
    },
}

/// The system's keypress sounds play at AOSP's `config_soundEffectVolumeDb`, −6 dB: half.
pub const THEME_DEFAULT_VOLUME: f32 = 0.5;

/// Android's `AudioManager.playSoundEffect` volume for the system's own.
pub const SYSTEM_VOLUME: f32 = -1.0;

/// `percent` 0: the system default.
pub fn system_volume(percent: i32) -> f32 {
    volume(percent, SYSTEM_VOLUME)
}

fn volume(percent: i32, default: f32) -> f32 {
    if percent == 0 { default } else { percent as f32 / 100.0 }
}

/// `given`: the theme's sounds, none unless 按键音音色 is 跟随主题; `system` the system click the key's layout `sound=`
/// gives.
pub fn choose(key: SoundKey, given: &[SoundKey], loaded: &[SoundKey], percent: i32, system: SoundKey) -> Choice {
    let own = [key, SoundKey::Letter].into_iter().find(|k| given.contains(k));
    match own.filter(|k| loaded.contains(k)) {
        Some(key) => Choice::Theme { key, volume: volume(percent, THEME_DEFAULT_VOLUME) },
        None => Choice::System { key: system, volume: system_volume(percent) },
    }
}

#[cfg(test)]
mod tests {
    use super::{Choice, SYSTEM_VOLUME, choose};
    use youmo_scene::theme::sound_key::SoundKey::{self, Backspace, Enter, Letter, Space};

    // @Uat("ST-87")
    #[test]
    fn the_themes_sound_of_the_class_else_its_letter_else_the_systems() {
        let all: &[SoundKey] = &[Letter, Space, Enter, Backspace];
        let theme = |key, volume| Choice::Theme { key, volume };
        let system = |key, volume| Choice::System { key, volume };
        for (key, given, loaded, percent, click, choice) in [
            (Space, all, all, 0, Space, theme(Space, 0.5)),
            (Enter, all, all, 90, Enter, theme(Enter, 0.9)),
            (Backspace, &[Letter], &[Letter], 20, Backspace, theme(Letter, 0.2)),
            (Enter, &[Space], &[Space], 0, Enter, system(Enter, SYSTEM_VOLUME)),
            // given but not loaded: the system's, not the theme's letter
            (Space, all, &[Letter], 50, Space, system(Space, 0.5)),
            (Space, &[Letter], &[], 0, Space, system(Space, SYSTEM_VOLUME)),
            // a key of another click than its class's
            (Enter, all, all, 0, Letter, theme(Enter, 0.5)),
            (Enter, &[], &[], 0, Letter, system(Letter, SYSTEM_VOLUME)),
        ] {
            assert_eq!(choice, choose(key, given, loaded, percent, click), "{key:?} {given:?} {loaded:?} {percent}");
        }
    }
}
