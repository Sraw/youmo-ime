// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A restored settings backup's learning, left by the app in [DIR] while the engine was stopped (one directory per
//! import, named by epoch millis), merged at the next start rather than laid over the phone's (`RestoreStash`).
//! Each is deleted only once merged (merging twice changes nothing); an unreadable one is set aside.

use super::learn_backup::{self, Backup, ListedWord};
use crate::learn::LearnState;
use crate::learn::log::{FILE, replay};
use crate::learn::records::FORMAT;
use crate::platform::{LogFile, UserFiles, write};
use crate::store::replace_file;
use crate::text::{Text, lossy};
use std::sync::Arc;
use std::{fmt, io};

pub const DIR: &str = "learn.restore";
/// Beside [DIR]: unreadable stashes, reported once rather than retried every start.
pub const UNREADABLE: &str = "learn.restore.unreadable";
/// Beside [DIR]: what the merges brought of imports, a line each ([noted]), where the host holds only so many. The user's
/// own are never in it.
pub const BROUGHT: &str = "learn.restored";
/// Beside [DIR]: what a merge under way brings ([brings]), after its stash's time: once one is killed the record may have
/// them, not the note.
const BRINGING: &str = "learn.restoring";

/// Told to an `on_error` when a stash did not read and was set aside: its learning is not merged, and the user is to be
/// told (`RestoreStash.Unreadable`).
#[derive(Debug)]
pub struct Unreadable(pub String);

impl fmt::Display for Unreadable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Unreadable {}

/// The backup a stash holds, if any.
pub const BACKUP: &str = "learning.fxlb";

/// The word lists a stash's files hold, as the user model's `WordLists` and English's `EnglishBlocks` read them in a
/// directory; their port is not this one's.
pub trait StashLists {
    /// The added and blocked words (codes apostrophed) and the added ones voice always puts in. Read before the
    /// stash's files are listed: reading may rewrite its voice list.
    fn word_lists(
        &self,
        dir: &dyn UserFiles,
        on_error: &dyn Fn(io::Error),
    ) -> (Vec<ListedWord>, Vec<ListedWord>, Vec<Text>);
    /// The English words blocked.
    fn english_blocked(&self, dir: &dyn UserFiles, on_error: &dyn Fn(io::Error)) -> Vec<Text>;
}

/// Oldest first, with the epoch millis each was left at (`pending`).
pub fn pending(root: &dyn UserFiles) -> Vec<(Arc<dyn UserFiles>, i64)> {
    let mut out: Vec<(Arc<dyn UserFiles>, i64)> =
        root.dirs().into_iter().filter_map(|name| to_long(&name).map(|t| (root.dir(&name), t))).collect();
    out.sort_by_key(|(_, t)| *t);
    out
}

/// Every stash in [user_dir] deleted, for a clear of everything: merged after, one would bring back what was cleared,
/// and the one set aside is learning no page lists. An error if one stays, the others deleted all the same.
pub fn drop_pending(user_dir: &dyn UserFiles) -> io::Result<()> {
    let stashes = pending(&*user_dir.dir(DIR)).into_iter().map(|(dir, _)| dir);
    let mut dropped = Ok(());
    for dir in stashes.chain([user_dir.dir(UNREADABLE)]) {
        if !dir.delete_all() && dir.exists() {
            dropped = Err(io::Error::other(format!("cannot delete {}", dir.path())));
        }
    }
    forget_brought(user_dir);
    dropped
}

/// For what gives the batches' ids anew.
pub fn forget_brought(user_dir: &dyn UserFiles) {
    user_dir.file(BROUGHT).delete();
    user_dir.file(BRINGING).delete();
}

/// A batch's line in [BROUGHT].
pub fn noted(id: i32, day: i32, file: &str) -> String {
    format!("{id} {day} {}", file.replace('\n', " "))
}

/// A batch's line where its id is not known: what a merge tells one by.
pub fn brings(day: i32, count: i32, file: &Text) -> String {
    noted(count, day, &lossy(file))
}

/// The merge of the stash left at [time] begins, to bring [lines]. Those of a try of it that was killed.
pub fn begin(user_dir: &dyn UserFiles, time: i64, lines: impl Iterator<Item = String>) -> io::Result<Vec<String>> {
    let file = user_dir.file(BRINGING);
    let was = if file.exists() { String::from_utf8_lossy(&file.read()?).into_owned() } else { String::new() };
    let head = format!("{time}\n");
    let killed: Vec<String> = was.strip_prefix(&head).unwrap_or_default().lines().map(str::to_string).collect();
    let all: Vec<String> = killed.iter().cloned().chain(lines.filter(|l| !killed.contains(l))).collect();
    write_lines(&*file, head, &all)?;
    Ok(killed)
}

/// The merge begun ends, before its stash is deleted: [rows] join [BROUGHT].
pub fn note(user_dir: &dyn UserFiles, mut rows: Vec<String>) -> io::Result<()> {
    let file = user_dir.file(BROUGHT);
    let written = (|| {
        if rows.is_empty() {
            return Ok(());
        }
        let was = if file.exists() { String::from_utf8_lossy(&file.read()?).into_owned() } else { String::new() };
        rows.retain(|r| !was.lines().any(|l| l == r));
        write_lines(&*file, was, &rows)
    })();
    // the user goes on from here, and may import what reads the same
    user_dir.file(BRINGING).delete();
    written
}

fn write_lines(file: &dyn LogFile, mut text: String, lines: &[String]) -> io::Result<()> {
    lines.iter().for_each(|l| text.extend([l.as_str(), "\n"]));
    replace_file(file, &*file.beside(".new"), |f| write(f, text.as_bytes()))
}

// Kotlin's toLongOrNull for the names the app gives: a sign, then decimal digits
fn to_long(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Sets [stash] aside beside [DIR] (`setAside`): by its files where the directory does not move, as HarmonyOS's data
/// group gives one no other parent. Where a file does not move either, the stash stays whole for the next start: it may
/// be the only copy, and what was moved would go with the aside that start clears.
pub fn set_aside(user_dir: &dyn UserFiles, stash: &dyn UserFiles) {
    let aside = user_dir.dir(UNREADABLE);
    aside.delete_all();
    if stash.rename_to(&*aside) {
        return;
    }
    aside.mkdirs();
    let files = stash.files();
    for (n, f) in files.iter().enumerate() {
        if !stash.file(f).rename_to(&*aside.file(f)) {
            for back in &files[..n] {
                aside.file(back).rename_to(&*stash.file(back));
            }
            return;
        }
    }
    stash.delete();
}

/// What [dir] holds (`read`): a backup, or a log and lists; an error if it does not read, or is only an older
/// build's logs.
pub fn read(dir: &dyn UserFiles, lists: &dyn StashLists, on_error: &dyn Fn(io::Error)) -> io::Result<Backup> {
    let backup = dir.file(BACKUP);
    if backup.exists() {
        return learn_backup::read(&backup.read()?);
    }
    let log = dir.file(FILE);
    let old_logs = dir.files().iter().chain(&dir.dirs()).any(|n| n.ends_with(".user"));
    if !log.exists() && old_logs {
        return Err(io::Error::other(format!(
            "{}: the learning of a build before 0.3.1, which this one no longer reads",
            dir.path()
        )));
    }
    let state = if log.exists() {
        let bytes = log.read()?;
        // another FXLR version, empty or foreign: Kotlin's `require` is caught and the stash set aside, never a panic
        if !FORMAT.has_header(&bytes) {
            return Err(io::Error::new(io::ErrorKind::InvalidData, format!("{}: not a learning log", dir.path())));
        }
        replay(&bytes)
    } else {
        LearnState::new()
    };
    let (added, mut blocked, voice_always) = lists.word_lists(dir, on_error);
    // its install derived from the files: the same zip again is the same install
    let mut files = dir.files();
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    // a file at a time: a stash may be hundreds of MB, and a failed allocation aborts
    let mut digest = learn_backup::Origin::new();
    for f in &files {
        digest.update(f.as_bytes());
        digest.update(&dir.file(f).read()?);
    }
    let origin = digest.id();
    blocked.extend(lists.english_blocked(dir, on_error).into_iter().map(|w| ListedWord::new(w, Text::new())));
    let mut b = Backup::new(None, state, added, blocked);
    b.origin = origin;
    b.voice_always = voice_always;
    Ok(b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::StdFiles;
    use crate::user::backup_lists::BackupLists;

    fn stash_with_log(name: &str, log: &[u8]) -> StdFiles {
        let d = std::env::temp_dir().join(format!("youmo-stash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(FILE), log).unwrap();
        StdFiles::new(d)
    }

    // @Uat("PR-76")
    #[test]
    fn a_log_of_another_format_is_unreadable_not_a_panic() {
        let mut v2 = b"FXLR".to_vec();
        v2.extend_from_slice(&2i32.to_be_bytes());
        for (name, log) in [("v2", v2), ("empty", Vec::new()), ("foreign", b"PK\x03\x04 not a log".to_vec())] {
            let dir = stash_with_log(name, &log);
            let e = read(&dir, &BackupLists, &|_| {}).err().expect(name);
            assert_eq!(e.kind(), io::ErrorKind::InvalidData, "{name}");
            let _ = std::fs::remove_dir_all(&dir.dir);
        }
        let dir = stash_with_log("v1", &FORMAT.header());
        assert!(read(&dir, &BackupLists, &|_| {}).is_ok());
        let _ = std::fs::remove_dir_all(&dir.dir);
    }

    #[test]
    fn the_origin_is_of_every_file_by_name_then_bytes_in_utf16_order() {
        let log = FORMAT.header();
        let dir = stash_with_log("origin", &log);
        std::fs::write(dir.dir.join("a.txt"), b"x").unwrap();
        let b = read(&dir, &BackupLists, &|_| {}).unwrap();
        let mut names = [FILE.to_string(), "a.txt".to_string()];
        names.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        let bytes = |n: &str| if n == FILE { log.clone() } else { b"x".to_vec() };
        let parts: Vec<Vec<u8>> = names.iter().flat_map(|n| [n.as_bytes().to_vec(), bytes(n)]).collect();
        assert_eq!(b.origin, learn_backup::origin(&parts.iter().map(Vec::as_slice).collect::<Vec<_>>()));
        let _ = std::fs::remove_dir_all(&dir.dir);
    }

    /// As HarmonyOS's data group: a directory is given no other parent; and a file named [1] there does not move.
    struct OneParent(StdFiles, Option<&'static str>);

    impl UserFiles for OneParent {
        fn file(&self, name: &str) -> Arc<dyn crate::platform::LogFile> {
            if self.1 == Some(name) {
                return StdFiles::new(self.0.dir.join("missing")).file(name);
            }
            self.0.file(name)
        }
        fn dir(&self, name: &str) -> Arc<dyn UserFiles> {
            Arc::new(OneParent(StdFiles::new(self.0.dir.join(name)), self.1))
        }
        fn exists(&self) -> bool {
            self.0.exists()
        }
        fn mkdirs(&self) -> bool {
            self.0.mkdirs()
        }
        fn files(&self) -> Vec<String> {
            self.0.files()
        }
        fn dirs(&self) -> Vec<String> {
            self.0.dirs()
        }
        fn size(&self) -> u64 {
            self.0.size()
        }
        fn delete(&self) -> bool {
            self.0.delete()
        }
        fn delete_all(&self) -> bool {
            self.0.delete_all()
        }
        fn rename_to(&self, _: &dyn UserFiles) -> bool {
            false
        }
        fn path(&self) -> String {
            self.0.path()
        }
    }

    #[test]
    fn set_aside_by_its_files_and_never_deleted() {
        let user = std::env::temp_dir().join(format!("youmo-aside-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let (stash, aside) = (user.join(DIR).join("1"), user.join(UNREADABLE));
        std::fs::create_dir_all(&stash).unwrap();
        for f in [BACKUP, "words.en.blocked"] {
            std::fs::write(stash.join(f), f).unwrap();
        }
        // no room for the directory: something in its place
        let root = StdFiles::new(&user);
        std::fs::write(&aside, "").unwrap();
        set_aside(&root, &OneParent(StdFiles::new(&stash), None));
        assert_eq!(std::fs::read(stash.join(BACKUP)).unwrap(), BACKUP.as_bytes());
        let _ = std::fs::remove_file(&aside);
        set_aside(&root, &OneParent(StdFiles::new(&stash), None));
        assert!(!stash.exists());
        for f in [BACKUP, "words.en.blocked"] {
            assert_eq!(std::fs::read(aside.join(f)).unwrap(), f.as_bytes());
        }
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn a_file_that_does_not_move_leaves_the_stash_whole_for_the_next_start() {
        let user = std::env::temp_dir().join(format!("youmo-aside-part-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&user);
        let stash = user.join(DIR).join("1");
        std::fs::create_dir_all(&stash).unwrap();
        for f in [BACKUP, "words.en.blocked"] {
            std::fs::write(stash.join(f), f).unwrap();
        }
        // the aside's file of that name is where nothing can be put
        let root = OneParent(StdFiles::new(&user), Some("words.en.blocked"));
        set_aside(&root, &OneParent(StdFiles::new(&stash), None));
        for f in [BACKUP, "words.en.blocked"] {
            assert_eq!(std::fs::read(stash.join(f)).unwrap(), f.as_bytes(), "{f}");
        }
        set_aside(&root, &OneParent(StdFiles::new(&stash), None));
        assert_eq!(std::fs::read(stash.join(BACKUP)).unwrap(), BACKUP.as_bytes(), "not lost with the aside cleared");
        let _ = std::fs::remove_dir_all(&user);
    }
}
