// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A restored settings backup's learning, left by the app in [DIR] while the engine was stopped (one directory per
//! import, named by epoch millis), merged at the next start rather than laid over the phone's (`RestoreStash`).
//! Each is deleted only once merged (merging twice changes nothing); an unreadable one is set aside.

use super::learn_backup::{self, Backup, ListedWord};
use crate::learn::LearnState;
use crate::learn::log::{FILE, replay};
use crate::platform::UserFiles;
use crate::text::Text;
use std::io;
use std::sync::Arc;

pub const DIR: &str = "learn.restore";
/// Beside [DIR]: unreadable stashes, reported once rather than retried every start.
pub const UNREADABLE: &str = "learn.restore.unreadable";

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

// Kotlin's toLongOrNull for the names the app gives: a sign, then decimal digits
fn to_long(s: &str) -> Option<i64> {
    let digits = s.strip_prefix(['+', '-']).unwrap_or(s);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// Sets [stash] aside beside [DIR], or deletes it if it does not move (`setAside`).
pub fn set_aside(user_dir: &dyn UserFiles, stash: &dyn UserFiles) {
    let aside = user_dir.dir(UNREADABLE);
    aside.delete_all();
    if !stash.rename_to(&*aside) {
        stash.delete_all();
    }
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
    let state = if log.exists() { replay(&log.read()?) } else { LearnState::new() };
    let (added, mut blocked, voice_always) = lists.word_lists(dir, on_error);
    // its install derived from the files: the same zip again is the same install
    let mut files = dir.files();
    files.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
    let mut parts = Vec::new();
    for f in &files {
        parts.push(f.as_bytes().to_vec());
        parts.push(dir.file(f).read()?);
    }
    let origin = learn_backup::origin(&parts.iter().map(Vec::as_slice).collect::<Vec<_>>());
    blocked.extend(lists.english_blocked(dir, on_error).into_iter().map(|w| ListedWord::new(w, Text::new())));
    let mut b = Backup::new(None, state, added, blocked);
    b.origin = origin;
    b.voice_always = voice_always;
    Ok(b)
}
