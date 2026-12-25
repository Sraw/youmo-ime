//! 并入基础词库 for the keyboard: the base's dictionaries as the app compiled them (`typist`'s [Dictionaries]), told to
//! the engine with the word texts, as Android's `MergedDictionary.current`.

use crate::panics::calm;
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

/// The base's dictionaries in [dir] (Android's `pinyinDicDir`) for the text pack at [pack]; nil where they did not
/// read (the app compiling or renaming them), the last ones read then typed on, as Android's open file is.
#[uniffi::export]
pub fn merged_seen(dir: String, pack: String) -> Option<MergedSeen> {
    calm(
        || None,
        || {
            let base = Base::of_pack(Path::new(&pack)).ok();
            let m = Dictionaries::new(Path::new(&dir)).seen(base.as_ref()).ok()?;
            Some(MergedSeen {
                stamp: m.dictionary.as_ref().map(|d| d.stamp.clone()).unwrap_or_default(),
                path: m.dictionary.map(|d| d.path),
                token: m.token,
                stale: m.stale,
            })
        },
    )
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
            unindexed: false,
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
        assert_eq!(seen, Some(MergedSeen::default()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("words.txt.gz"), b"").unwrap();
        let named = merged_seen(dir.display().to_string(), String::new()).unwrap();
        assert!(named.path.is_none() && named.token.contains("words"), "{named:?}");
        // one that does not read is none, not "nothing merged": Swift keeps the ones it had
        let file = dir.join("words.txt.gz").display().to_string();
        assert_eq!(merged_seen(file, String::new()), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
