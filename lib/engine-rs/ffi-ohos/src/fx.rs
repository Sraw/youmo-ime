//! A theme's key sounds and key effects for ArkTS, which only plays and draws them: which sound a press plays and how
//! loud (the board's `key_sound`), each sound file checked as Android's `ThemeSounds` checks it before loading, and the
//! particles' flights (the scene's `KeyEffect::ends`).
use std::io::Read;
use std::path::Path;
use youmo_board::key_sound::{self, Choice};
use youmo_scene::scene::KeyEffect;
use youmo_scene::theme::sound_file;
use youmo_scene::theme::sound_key::SoundKey;
use youmo_scene::wire::{ThemeText, theme_of};

object! {
    /// One of the theme's `<sound key=…>`: its class and file; `ok` where the file is there, within the size limit and a
    /// sound (one not ok plays the system's click instead, as one that did not load).
    pub struct ThemeSound {
        pub key: String,
        pub path: String,
        pub ok: bool,
    }
}

object! {
    /// What a press plays: the theme's sound of class `key`, else the keyboard's own click; `volume` 0–1, below 0 the
    /// stream's own.
    pub struct SoundChoice {
        pub theme: bool,
        pub key: String,
        pub volume: f64,
    }
}

/// The theme's sounds this version knows, the last file of each class; none for a theme that does not read.
pub fn theme_sounds(theme: &ThemeText) -> Vec<ThemeSound> {
    let Some(t) = theme_of(theme) else { return Vec::new() };
    t.sounds().into_iter().map(|(k, path)| ThemeSound { key: k.word().into(), ok: sound_ok(&path), path }).collect()
}

// read only within the limit: a file grown since the import, or replaced as it is read, is not read whole
fn sound_ok(path: &str) -> bool {
    let p = Path::new(path);
    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
    // a pipe's open waits for a writer, on ArkTS's thread
    if !std::fs::metadata(p).is_ok_and(|m| m.is_file()) {
        return false;
    }
    let mut bytes = Vec::new();
    let read = std::fs::File::open(p).and_then(|f| f.take(sound_file::MAX_BYTES as u64 + 1).read_to_end(&mut bytes));
    read.is_ok() && bytes.len() <= sound_file::MAX_BYTES && sound_file::check(name, &bytes).is_empty()
}

/// For a key of layout `sound=` [layout_sound] and kind [kind]: [given] the theme's classes (none unless 按键音音色 is
/// 跟随主题), [loaded] those loaded, [percent] 按键声音量 (0 the default).
pub fn key_sound(layout_sound: &str, kind: &str, given: &[String], loaded: &[String], percent: i32) -> SoundChoice {
    let key = SoundKey::of_key(layout_sound, kind);
    let of = |words: &[String]| words.iter().filter_map(|w| SoundKey::of(w)).collect::<Vec<_>>();
    match key_sound::choose(key, &of(given), &of(loaded), percent, key) {
        Choice::Theme { key, volume } => SoundChoice { theme: true, key: key.word().into(), volume: f64::from(volume) },
        Choice::System { key, volume } => {
            SoundChoice { theme: false, key: key.word().into(), volume: f64::from(volume) }
        }
    }
}

/// Each particle's flight from the press, x then y in px, the same for the same [seed] as Android draws it.
pub fn particle_ends(count: i32, spread: f64, seed: i32) -> Vec<f64> {
    KeyEffect::Particles { file: String::new(), count, spread, ms: 0 }.ends(seed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(w: &[&str]) -> Vec<String> {
        w.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_class_the_theme_lacks_plays_its_letter_sound() {
        let c = key_sound("", "function", &words(&["letter"]), &words(&["letter"]), 0);
        assert!(c.theme);
        assert_eq!(c.key, "letter");
        assert_eq!(c.volume, f64::from(key_sound::THEME_DEFAULT_VOLUME));
    }

    #[test]
    fn a_sound_given_but_not_loaded_plays_the_click_at_the_set_volume() {
        let c = key_sound("delete", "function", &words(&["backspace"]), &[], 40);
        assert!(!c.theme);
        assert_eq!(c.key, "backspace");
        assert!((c.volume - 0.4).abs() < 1e-6);
    }

    #[test]
    fn no_theme_sound_at_the_default_volume_is_the_streams_own() {
        let c = key_sound("", "space", &[], &[], 0);
        assert!(!c.theme);
        assert_eq!(c.key, "space");
        assert!(c.volume < 0.0);
    }

    #[test]
    fn particles_fly_as_the_scene_says() {
        let e = KeyEffect::Particles { file: "p.png".into(), count: 6, spread: 40.0, ms: 300 };
        assert_eq!(particle_ends(6, 40.0, 3), e.ends(3));
        assert_eq!(particle_ends(6, 40.0, 3).len(), 12);
    }

    #[test]
    fn a_sound_file_missing_or_too_large_is_not_ok() {
        let dir = std::env::temp_dir().join(format!("youmo-fx-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let big = dir.join("big.wav");
        std::fs::write(&big, vec![0u8; sound_file::MAX_BYTES + 1]).unwrap();
        assert!(!sound_ok(big.to_str().unwrap()));
        assert!(!sound_ok(dir.join("none.wav").to_str().unwrap()));
        let junk = dir.join("junk.wav");
        std::fs::write(&junk, b"not a sound").unwrap();
        assert!(!sound_ok(junk.to_str().unwrap()));
        let pipe = dir.join("pipe.wav");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        let (tell, told) = std::sync::mpsc::channel();
        let path = pipe.to_str().unwrap().to_string();
        std::thread::spawn(move || tell.send(sound_ok(&path)));
        assert_eq!(told.recv_timeout(std::time::Duration::from_secs(5)), Ok(false), "not waited on");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
