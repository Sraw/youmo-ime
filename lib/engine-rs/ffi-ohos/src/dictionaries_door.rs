//! 并入基础词库, the keyboard's half: the dictionaries the app compiled read in beside the base
//! ([Dictionaries::seen], [Typist::set_additions_merged](youmo_typist::typist::Typist)); compiling is the app's.
#[cfg(target_env = "ohos")]
use crate::ohos::{Engine, failed};
#[cfg(target_env = "ohos")]
use napi_derive_ohos::napi;
#[cfg(target_env = "ohos")]
use napi_ohos::Result;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::UNIX_EPOCH;
use youmo_pack::DataSource;
#[cfg(target_env = "ohos")]
use youmo_typist::base_dictionaries::Dictionaries;
use youmo_typist::base_dictionaries::{Base, Merged};

/// Where the engine's text pack lies, for the base a compile is told apart by (read only once there are dictionaries).
pub(crate) enum PackAt {
    Path(PathBuf),
    Within(File, u64, u64),
}

/// The additions as last given, and the dictionaries as last seen.
pub(crate) struct Merging {
    pack: PackAt,
    // None: not read yet; Some(None): it did not read
    base: Option<Option<Base>>,
    // the directory's files with their sizes and times: the same, nothing to read again; None: read again, as an
    // empty directory lists as nothing too
    listed: Option<String>,
    merged: Merged,
    additions: [String; 3],
}

pub(crate) fn merging(pack: PackAt) -> Mutex<Merging> {
    let merged = Merged { dictionary: None, token: String::new(), stale: false, pending: false, unindexed: false };
    Mutex::new(Merging { pack, base: None, listed: Some(String::new()), merged, additions: Default::default() })
}

// cheap enough for every field: names and metadata, no file read
fn listing(dir: &Path) -> String {
    let Ok(read) = fs::read_dir(dir) else { return String::new() };
    let mut rows: Vec<String> = read
        .flatten()
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let ms = m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_millis();
            Some(format!("{}\u{0}{}\u{0}{ms}", e.file_name().to_string_lossy(), m.len()))
        })
        .collect();
    rows.sort();
    rows.join("\n")
}

impl Merging {
    fn base(&mut self) -> Option<&Base> {
        if self.base.is_none() {
            let read = match &self.pack {
                PackAt::Path(p) => Base::of_pack(p),
                PackAt::Within(f, offset, length) => f
                    .try_clone()
                    .and_then(|f| DataSource::open_within(f, *offset, *length, "text.youmopack"))
                    .and_then(|s| Base::of_source(&s)),
            };
            self.base = Some(read.ok());
        }
        self.base.as_ref().and_then(Option::as_ref)
    }

    fn unchanged(&self, listed: &str) -> bool {
        self.listed.as_deref() == Some(listed)
    }

    // a reload that failed: read again at the next field, as the app may still be writing them, or the error may pass
    fn reload_failed(&mut self, before: Merged) {
        self.merged = before;
        self.listed = None;
    }
}

#[cfg(target_env = "ohos")]
impl Engine {
    pub(crate) fn reload_additions(&self, given: Option<[String; 3]>) -> Result<()> {
        let mut m = self.merging.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(a) = given {
            m.additions = a;
        }
        let [p, c, r] = &m.additions;
        self.typist.set_additions_merged(p, c, r, &m.merged).map_err(failed)
    }
}

#[cfg(target_env = "ohos")]
#[napi]
impl Engine {
    /// The base's dictionaries in [dir] (the host data's `pinyin/dictionaries`) as the app last compiled them, read in
    /// when they changed; false when they did not.
    #[napi(catch_unwind)]
    pub fn set_dictionaries(&self, dir: String) -> Result<bool> {
        let dir = Path::new(&dir);
        let merged = {
            let mut m = self.merging.lock().unwrap_or_else(|e| e.into_inner());
            let listed = listing(dir);
            if m.unchanged(&listed) {
                return Ok(false);
            }
            let dictionaries = Dictionaries::new(dir);
            let base = if listed.is_empty() { None } else { m.base() };
            let seen = dictionaries.seen(base).map_err(|e| failed(format!("{}: {e}", dir.display())))?;
            m.listed = Some(listed);
            seen
        };
        let mut m = self.merging.lock().unwrap_or_else(|e| e.into_inner());
        if m.merged.token == merged.token && m.merged.stale == merged.stale {
            return Ok(false);
        }
        let before = std::mem::replace(&mut m.merged, merged);
        drop(m);
        if let Err(e) = self.reload_additions(None) {
            self.merging.lock().unwrap_or_else(|e| e.into_inner()).reload_failed(before);
            return Err(e);
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_empty_directory_is_read_again_only_after_a_failed_reload() {
        let mut m = merging(PackAt::Path(PathBuf::new())).into_inner().unwrap();
        assert!(m.unchanged(""));
        assert!(!m.unchanged("a\u{0}1\u{0}2"));
        let before = Merged { dictionary: None, token: "t1".into(), stale: false, pending: false, unindexed: false };
        m.merged = Merged { dictionary: None, token: "t2".into(), stale: true, pending: false, unindexed: false };
        m.reload_failed(before);
        assert!(!m.unchanged(""));
        assert_eq!((m.merged.token.as_str(), m.merged.stale), ("t1", false));
    }
}
