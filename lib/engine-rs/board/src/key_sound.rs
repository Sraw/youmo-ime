// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Once 按键音 plays at all: the theme's sound of the key alone, else of its class, else its `letter`, where loaded; else
//! the system's click.

use youmo_scene::theme::sound_key::SoundKey;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Choice {
    /// The key's own.
    Own {
        volume: f32,
    },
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

/// `own`: whether the key's own sound is loaded, None where the theme gives it none; `given`: the theme's sounds, none unless 按键音音色 is 跟随主题; `system` the system click the key's layout `sound=`
/// gives.
pub fn choose(
    own: Option<bool>,
    key: SoundKey,
    given: &[SoundKey],
    loaded: &[SoundKey],
    percent: i32,
    system: SoundKey,
) -> Choice {
    if own == Some(true) {
        return Choice::Own { volume: volume(percent, THEME_DEFAULT_VOLUME) };
    }
    // one of its own not loaded clicks, rather than sound as its class now and as itself a moment later
    let of = [key, SoundKey::Letter].into_iter().find(|k| own.is_none() && given.contains(k));
    match of.filter(|k| loaded.contains(k)) {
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
            assert_eq!(
                choice,
                choose(None, key, given, loaded, percent, click),
                "{key:?} {given:?} {loaded:?} {percent}"
            );
        }
    }

    // @Uat("ST-530")
    #[test]
    fn a_keys_own_sound_comes_before_its_class() {
        let all: &[SoundKey] = &[Letter, Space];
        assert_eq!(Choice::Own { volume: 0.5 }, choose(Some(true), Space, all, all, 0, Space));
        assert_eq!(Choice::Own { volume: 0.2 }, choose(Some(true), Letter, &[], &[], 20, Letter));
        assert_eq!(
            Choice::System { key: Space, volume: SYSTEM_VOLUME },
            choose(Some(false), Space, all, all, 0, Space)
        );
    }
}
