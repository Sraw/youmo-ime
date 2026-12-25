//! The user's quick phrases (快速输入) in Android's files under the shared `host` directory, as `QuickPhraseManager.kt`
//! keeps them: a backup moves them between the two.

use crate::files::Kept;
use std::io;
use std::path::PathBuf;
pub use youmo_host::quickphrase_book::BUILT_IN;
use youmo_host::quickphrase_book::{DIR, MAX_CONTENT, MINE, QuickPhraseBook, QuickPhraseEntry, USED, disable, files};
use youmo_host::quickphrase_store::{Imported, QuickPhraseStore, Removed};
use youmo_host::quickphrase_table::QuickPhraseTable;

object! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct QuickPhrase {
        pub key: String,
        pub content: String,
        pub note: String,
        pub folder: String,
        /// 使用变量.
        pub variables: bool,
    }
}

object! {
    /// `entries` the last used first; `off`: the built-in tables turned off.
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct QuickPhraseList {
        pub entries: Vec<QuickPhrase>,
        pub folders: Vec<String>,
        pub off: Vec<String>,
    }
}

object! {
    /// What an undo puts back.
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct RemovedPhrase {
        pub entry: QuickPhrase,
        pub index: u32,
        pub used_at: Option<i64>,
    }
}

object! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ImportedPhrases {
        pub added: u32,
        pub duplicates: u32,
        pub too_long: u32,
        pub bad_key: u32,
        pub keyless: u32,
        pub over_limit: u32,
    }
}

impl From<QuickPhraseEntry> for QuickPhrase {
    fn from(e: QuickPhraseEntry) -> Self {
        Self { key: e.key, content: e.content, note: e.note, folder: e.folder, variables: e.variables }
    }
}

impl From<QuickPhrase> for QuickPhraseEntry {
    fn from(e: QuickPhrase) -> Self {
        let (key, content, note, folder) = (e.key, e.content, e.note, e.folder);
        Self { key, content, note, folder, ..Self::default() }.ticked(e.variables)
    }
}

/// What of [e] cannot be saved: `key`, `content` or `note`.
pub fn wrong(e: &QuickPhrase) -> Option<&'static str> {
    if !files::valid_key(&e.key) {
        Some("key")
    } else if e.content.is_empty() || e.content.encode_utf16().count() > MAX_CONTENT {
        Some("content")
    } else {
        (!files::valid_note(&e.note)).then_some("note")
    }
}

/// [files]' bytes by their paths under the host's directory.
pub type Files = Vec<(String, Vec<u8>)>;

#[derive(Clone)]
pub struct Phrases(Kept);

impl Phrases {
    pub fn new(host: &str) -> Self {
        Self(Kept::new(PathBuf::from(host).join(DIR)))
    }

    fn all(kept: &Kept) -> io::Result<QuickPhraseStore> {
        let used = kept.read(USED)?.map(|b| String::from_utf8_lossy(&b).into_owned());
        Ok(QuickPhraseStore::read(kept.read(MINE)?.as_deref(), used.as_deref()))
    }

    fn off(kept: &Kept) -> io::Result<Vec<String>> {
        let mut out = Vec::new();
        for name in BUILT_IN {
            if kept.path(&disable(name)).try_exists()? {
                out.push(name.to_string());
            }
        }
        Ok(out)
    }

    /// [change] of the files as they are now, written where it says so (the second, `mine.mb` too). A list that is
    /// saved is, though the times of use are not.
    fn change<T>(&self, change: impl FnOnce(&mut QuickPhraseStore) -> (T, bool, bool)) -> io::Result<T> {
        self.0.locked(|kept| {
            let mut all = Self::all(kept)?;
            let (out, changed, mine) = change(&mut all);
            if changed && mine {
                kept.replace(MINE, all.mine_text().as_bytes())?;
            }
            if changed {
                let used = kept.replace(USED, all.used_text().as_bytes());
                if !mine {
                    used?;
                }
            }
            Ok(out)
        })
    }

    pub fn list(&self) -> io::Result<QuickPhraseList> {
        self.0.reading(|kept| {
            let all = Self::all(kept)?;
            let book = QuickPhraseBook::new(QuickPhraseTable::default(), all.mine.entries, all.used);
            let entries = book.mine().into_iter().map(Into::into).collect();
            Ok(QuickPhraseList { entries, folders: all.mine.folders, off: Self::off(kept)? })
        })
    }

    /// What the keyboard's host reads (`Typist::set_files`).
    pub fn files(&self) -> io::Result<Files> {
        self.0.reading(|kept| {
            let mut out = Files::new();
            for name in [MINE, USED] {
                out.extend(kept.read(name)?.map(|bytes| (format!("{DIR}/{name}"), bytes)));
            }
            out.extend(Self::off(kept)?.iter().map(|name| (format!("{DIR}/{}", disable(name)), Vec::new())));
            Ok(out)
        })
    }

    /// The files the keyboard's host changed: the times of use alone, the later of each kept, as the app may have
    /// written the list since the host read it.
    pub fn keep(&self, changed: &[(String, String)]) -> io::Result<()> {
        let used = format!("{DIR}/{USED}");
        let Some((_, text)) = changed.iter().find(|(path, _)| *path == used) else { return Ok(()) };
        let told = files::parse_used(text);
        self.change(|all| {
            let mut any = false;
            for (entry, at) in told {
                if all.used.get(&entry).is_none_or(|&was| was < at) {
                    any |= all.mark_used(&entry, at);
                }
            }
            ((), any, false)
        })
    }

    /// False for one whose key and content are another's.
    pub fn put(&self, old: Option<QuickPhrase>, new: QuickPhrase, now: i64) -> io::Result<bool> {
        self.change(|all| {
            let put = all.put(old.map(Into::into).as_ref(), new.into(), now);
            (put, put, true)
        })
    }

    pub fn remove(&self, entry: QuickPhrase) -> io::Result<Option<RemovedPhrase>> {
        self.change(|all| {
            let removed = all.remove(&entry.into());
            let was = |r: Removed| RemovedPhrase { entry: r.entry.into(), index: r.index as u32, used_at: r.used_at };
            (removed.clone().map(was), removed.is_some(), true)
        })
    }

    /// False where one the same was added meanwhile.
    pub fn restore(&self, removed: RemovedPhrase) -> io::Result<bool> {
        let RemovedPhrase { entry, index, used_at } = removed;
        self.change(|all| {
            let put = all.restore(Removed { entry: entry.into(), index: index as usize, used_at });
            (put, put, true)
        })
    }

    pub fn add_folder(&self, name: &str) -> io::Result<bool> {
        self.change(|all| {
            let added = all.add_folder(name);
            (added, added, true)
        })
    }

    pub fn rename_folder(&self, old: &str, new: &str) -> io::Result<bool> {
        self.change(|all| {
            let renamed = all.rename_folder(old, new);
            (renamed, renamed, true)
        })
    }

    /// Its phrases stay, out of any folder.
    pub fn delete_folder(&self, name: &str) -> io::Result<bool> {
        self.change(|all| {
            let deleted = all.delete_folder(name).is_some();
            (deleted, deleted, true)
        })
    }

    pub fn import(&self, bytes: &[u8]) -> io::Result<ImportedPhrases> {
        self.change(|all| {
            let Imported { changed, added, duplicates, too_long, bad_key, keyless, over_limit } = all.import(bytes);
            let [added, duplicates, too_long, bad_key, keyless, over_limit] =
                [added, duplicates, too_long, bad_key, keyless, over_limit].map(|n| n as u32);
            (ImportedPhrases { added, duplicates, too_long, bad_key, keyless, over_limit }, changed, true)
        })
    }

    /// As desktop fcitx5 reads it too.
    pub fn export(&self) -> io::Result<String> {
        self.0.reading(|kept| Ok(Self::all(kept)?.mine_text()))
    }

    pub fn set_built_in(&self, name: &str, on: bool) -> io::Result<()> {
        if !BUILT_IN.contains(&name) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        self.0.locked(|kept| {
            let there = kept.path(&disable(name)).try_exists()?;
            match on {
                true if there => std::fs::remove_file(kept.path(&disable(name))),
                false if !there => kept.replace(&disable(name), b""),
                _ => Ok(()),
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn phrase(key: &str, content: &str) -> QuickPhrase {
        QuickPhrase { key: key.into(), content: content.into(), ..Default::default() }
    }

    fn keys(p: &Phrases) -> Vec<String> {
        p.list().unwrap().entries.into_iter().map(|e| e.key).collect()
    }

    #[test]
    fn the_page_and_the_keyboard_keep_each_others_changes() {
        let dir = tempfile::tempdir().unwrap();
        let host = dir.path().to_str().unwrap();
        let (app, keyboard) = (Phrases::new(host), Phrases::new(host));
        assert!(app.put(None, phrase("a", "甲"), 10).unwrap());
        assert!(app.put(None, phrase("b", "乙"), 20).unwrap());
        assert!(!app.put(None, phrase("a", "甲"), 30).unwrap());
        assert_eq!(keys(&app), ["b", "a"]);

        // the keyboard's host read these two; the page adds c and deletes b before it tells of a's use
        let store = Phrases::all(&keyboard.0).unwrap();
        let mut used = store.used.clone();
        used.insert(QuickPhraseEntry::new("a", "甲"), 99);
        let told = vec![(format!("{DIR}/{USED}"), files::format_used(&used, &store.mine.entries))];
        app.put(None, phrase("c", "丙"), 40).unwrap();
        let gone = app.remove(phrase("b", "乙")).unwrap().unwrap();
        keyboard.keep(&told).unwrap();
        assert_eq!(keys(&app), ["a", "c"]);
        assert!(app.restore(gone.clone()).unwrap());
        assert!(!app.restore(gone).unwrap());
        assert_eq!(keys(&app), ["a", "c", "b"]);
    }

    #[test]
    fn two_at_once_lose_none() {
        let dir = tempfile::tempdir().unwrap();
        std::thread::scope(|s| {
            for who in ["a", "b"] {
                let p = Phrases::new(dir.path().to_str().unwrap());
                s.spawn(move || {
                    for i in 0..100 {
                        // a busy machine may hold the lock past the wait
                        while p
                            .put(None, phrase(&format!("{who}{i}"), "x"), i)
                            .map_err(|e| assert_eq!(e.kind(), io::ErrorKind::WouldBlock))
                            .is_err()
                        {}
                    }
                });
            }
        });
        assert_eq!(keys(&Phrases::new(dir.path().to_str().unwrap())).len(), 200);
    }

    #[test]
    fn nothing_is_written_while_the_lock_is_anothers() {
        let dir = tempfile::tempdir().unwrap();
        let p = Phrases::new(dir.path().to_str().unwrap());
        assert!(p.0.locked(|_| Ok(p.put(None, phrase("a", "甲"), 1).is_err())).unwrap());
        assert!(keys(&p).is_empty());
    }

    #[test]
    fn a_later_use_in_the_file_stays() {
        let dir = tempfile::tempdir().unwrap();
        let p = Phrases::new(dir.path().to_str().unwrap());
        p.put(None, phrase("a", "甲"), 50).unwrap();
        p.put(None, phrase("b", "乙"), 40).unwrap();
        let store = Phrases::all(&p.0).unwrap();
        let told = |at: i64| {
            let used = [(QuickPhraseEntry::new("a", "甲"), at)].into_iter().collect();
            vec![(format!("{DIR}/{USED}"), files::format_used(&used, &store.mine.entries))]
        };
        p.keep(&told(30)).unwrap();
        assert_eq!(keys(&p), ["a", "b"]);
        assert_eq!(Phrases::all(&p.0).unwrap().used[&QuickPhraseEntry::new("a", "甲")], 50);
    }

    #[test]
    fn a_list_saved_is_saved_though_the_times_of_use_are_not() {
        let dir = tempfile::tempdir().unwrap();
        let p = Phrases::new(dir.path().to_str().unwrap());
        fs::create_dir_all(p.0.path(&format!("{USED}.new"))).unwrap();
        assert!(p.put(None, phrase("a", "甲"), 1).unwrap());
        assert_eq!(keys(&p), ["a"]);
    }

    #[test]
    fn what_does_not_read_is_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let p = Phrases::new(dir.path().to_str().unwrap());
        // a directory in the file's place: there, and not read
        fs::create_dir_all(p.0.path(MINE)).unwrap();
        assert!(p.put(None, phrase("a", "甲"), 1).is_err());
        assert!(p.list().is_err() && p.files().is_err());
        assert!(p.0.path(MINE).is_dir() && !p.0.path(USED).exists());
    }

    #[test]
    fn a_lock_held_for_long_is_an_error_not_a_hang() {
        let dir = tempfile::tempdir().unwrap();
        let kept = Kept::new(dir.path().into());
        let other = kept.clone();
        let refused = kept.locked(|_| Ok(other.locked(|_| Ok(())).unwrap_err().kind())).unwrap();
        assert_eq!(refused, io::ErrorKind::WouldBlock);
        other.locked(|_| Ok(())).unwrap();
    }

    #[test]
    fn built_in_tables_are_turned_off_by_androids_files() {
        let dir = tempfile::tempdir().unwrap();
        let p = Phrases::new(dir.path().to_str().unwrap());
        p.set_built_in("latex.mb", false).unwrap();
        assert!(dir.path().join("data/quickphrase.d/latex.mb.disable").exists());
        assert_eq!(p.list().unwrap().off, ["latex.mb"]);
        assert_eq!(p.files().unwrap(), [("data/quickphrase.d/latex.mb.disable".to_string(), Vec::new())]);
        p.set_built_in("latex.mb", true).unwrap();
        assert!(p.list().unwrap().off.is_empty());
        assert!(p.set_built_in("../x", false).is_err());
    }

    #[test]
    fn an_export_reads_back_with_its_folders_and_notes() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        let (from, to) = (Phrases::new(a.to_str().unwrap()), Phrases::new(b.to_str().unwrap()));
        assert!(from.add_folder("工作").unwrap() && !from.add_folder("工作").unwrap());
        let filed = QuickPhrase { note: "地址".into(), folder: "工作".into(), ..phrase("dz", "一行\n两行") };
        from.put(None, filed.clone(), 1).unwrap();
        let n = to.import(from.export().unwrap().as_bytes()).unwrap();
        assert_eq!((n.added, n.duplicates), (1, 0));
        assert_eq!(to.list().unwrap().entries, [filed]);
        assert!(to.rename_folder("工作", "家").unwrap() && to.delete_folder("家").unwrap());
        assert_eq!(to.list().unwrap().entries[0].folder, "");
    }
}
