//! 并入基础词库 for the keyboard: the base's dictionaries as the app compiled them (`typist`'s [Dictionaries]), told to
//! the engine with the word texts, as Android's `MergedDictionary.current`.

use crate::{Keyboard, TypingError, failed};
use std::path::Path;
use youmo_engine_ffi::RsMergedRef;
use youmo_typist::base_dictionaries::{Base, Dictionaries, Merged};

/// [Dictionaries::seen] for Swift: the compiled file and its stamp, or none; [token] names what the engine has, so a
/// showing tells it again only where that changed; [stale]: compiled for another pack, used till the app compiles again.
#[derive(uniffi::Record, Clone, Debug, Default, PartialEq, Eq)]
pub struct MergedSeen {
    pub path: Option<String>,
    pub stamp: String,
    pub token: String,
    pub stale: bool,
}

/// The base's dictionaries in [dir] (Android's `pinyinDicDir`) for the text pack at [pack]; none merged where they are
/// not read, which the engine then types without, as before they were imported.
#[uniffi::export]
pub fn merged_seen(dir: String, pack: String) -> MergedSeen {
    let base = Base::of_pack(Path::new(&pack)).ok();
    match Dictionaries::new(Path::new(&dir)).seen(base.as_ref()) {
        Ok(m) => MergedSeen {
            stamp: m.dictionary.as_ref().map(|d| d.stamp.clone()).unwrap_or_default(),
            path: m.dictionary.map(|d| d.path),
            token: m.token,
            stale: m.stale,
        },
        Err(_) => MergedSeen::default(),
    }
}

#[uniffi::export]
impl Keyboard {
    /// [Keyboard::set_additions] with the base's dictionaries ([merged_seen]).
    pub fn set_additions_merged(
        &self,
        phrases: String,
        common_words: String,
        rare_chars: String,
        merged: MergedSeen,
    ) -> Result<(), TypingError> {
        let merged = Merged {
            dictionary: merged.path.map(|path| RsMergedRef { path, stamp: merged.stamp }),
            token: merged.token,
            stale: merged.stale,
            pending: false,
        };
        self.typist().set_additions_merged(&phrases, &common_words, &rare_chars, &merged).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_dictionaries_merge_nothing() {
        let dir = std::env::temp_dir().join(format!("youmo-merged-seen-{}", std::process::id()));
        let seen =
            merged_seen(dir.join("pinyin/dictionaries").display().to_string(), dir.join("none").display().to_string());
        assert_eq!(seen, MergedSeen::default());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("words.txt.gz"), b"").unwrap();
        let named = merged_seen(dir.display().to_string(), String::new());
        assert!(named.path.is_none() && named.token.contains("words"), "{named:?}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
