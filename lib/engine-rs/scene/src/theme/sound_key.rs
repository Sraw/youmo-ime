//! Kotlin `SoundKey`: the classes of key a theme's `<sound key=…>` gives a sound to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SoundKey {
    Letter,
    Function,
    Space,
    Enter,
    Backspace,
}

/// The `<sound key=…>` whose `<key>`s give single keys their own: a word an older version ignores with a warning.
pub const SINGLE: &str = "keys";

impl SoundKey {
    pub const ALL: [SoundKey; 5] =
        [SoundKey::Letter, SoundKey::Function, SoundKey::Space, SoundKey::Enter, SoundKey::Backspace];

    pub fn word(self) -> &'static str {
        match self {
            SoundKey::Letter => "letter",
            SoundKey::Function => "function",
            SoundKey::Space => "space",
            SoundKey::Enter => "enter",
            SoundKey::Backspace => "backspace",
        }
    }

    pub fn of(word: &str) -> Option<SoundKey> {
        Self::ALL.into_iter().find(|k| k.word() == word)
    }

    /// A key's class: its layout's `sound=` where that is one of its own, else by its kind.
    pub fn of_key(layout_sound: &str, kind: &str) -> SoundKey {
        match layout_sound {
            "space" => SoundKey::Space,
            "delete" => SoundKey::Backspace,
            "return" => SoundKey::Enter,
            _ => match kind {
                "enter" => SoundKey::Enter,
                "space" => SoundKey::Space,
                "function" => SoundKey::Function,
                _ => SoundKey::Letter,
            },
        }
    }
}
