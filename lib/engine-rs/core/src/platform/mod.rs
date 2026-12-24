// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the engine asks of the platform (`engine/platform`): user files by name, a clock.

mod std_files;

pub use std_files::{StdFile, StdFiles};

use std::io::{self, Write};
use std::sync::Arc;

/// A directory of user files, reached only by name through this and [LogFile] (`UserFiles`).
pub trait UserFiles: Send + Sync {
    fn file(&self, name: &str) -> Arc<dyn LogFile>;
    fn dir(&self, name: &str) -> Arc<dyn UserFiles>;
    /// Whether it is there as a directory.
    fn exists(&self) -> bool;
    /// Whether it is there now.
    fn mkdirs(&self) -> bool;
    /// Sorted; none if absent.
    fn files(&self) -> Vec<String>;
    /// Sorted; none if absent.
    fn dirs(&self) -> Vec<String>;
    /// Listed at once; None if it cannot be listed now, which a copy must not take for empty.
    fn listing(&self) -> Option<Listing> {
        self.exists().then(|| Listing { files: self.files(), dirs: self.dirs(), unknown: Vec::new() })
    }
    /// Everything in it, directory lengths too; 0 if absent.
    fn size(&self) -> u64;
    /// Only if empty; false if absent.
    fn delete(&self) -> bool;
    fn delete_all(&self) -> bool;
    fn rename_to(&self, dest: &dyn UserFiles) -> bool;
    /// Its path, for errors and for a rename between two of one platform.
    fn path(&self) -> String;
}

/// [unknown]: names whose kind did not read: something is there, so a move must not ignore it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Listing {
    pub files: Vec<String>,
    pub dirs: Vec<String>,
    pub unknown: Vec<String>,
}

/// A user file: appended to, written whole, read (`LogFile`).
pub trait LogFile: Send + Sync {
    fn name(&self) -> String;
    /// Whether it is there as a file.
    fn exists(&self) -> bool;
    /// Anything at its path, a directory too.
    fn taken(&self) -> bool;
    /// 0 if absent.
    fn length(&self) -> u64;
    fn read(&self) -> io::Result<Vec<u8>>;
    /// Its first [length] bytes as they are now: another thread may be appending.
    fn read_prefix(&self, length: usize) -> io::Result<Vec<u8>>;
    /// The whole file at once, mapped where the platform can.
    fn map(&self) -> io::Result<crate::data::Bytes> {
        self.read().map(Into::into)
    }
    /// Milliseconds since the epoch; 0 if absent.
    fn last_modified(&self) -> i64;
    fn set_last_modified(&self, time: i64) -> bool;
    /// Writes it anew from empty (its directory must exist).
    fn create(&self) -> io::Result<Box<dyn LogOutput>>;
    /// Made if absent.
    fn append(&self) -> io::Result<Box<dyn LogOutput>>;
    /// Zeros past the old end; made if absent.
    fn truncate(&self, length: u64) -> io::Result<()>;
    /// Replaces a file at [dest].
    fn rename_to(&self, dest: &dyn LogFile) -> bool;
    /// Deletes it, or an empty directory at its path.
    fn delete(&self) -> bool;
    /// Makes it empty unless anything is at its path: whether it was made.
    fn create_new(&self) -> io::Result<bool>;
    fn mkdirs(&self);
    /// The sibling file named as this plus [suffix].
    fn beside(&self, suffix: &str) -> Arc<dyn LogFile>;
    /// Deletes each sibling named as this, then anything, then [ending].
    fn delete_beside(&self, ending: &str);
    /// Its path, for errors and renames.
    fn path(&self) -> String;
}

/// A file being written; [sync] puts the bytes written so far on disk (`LogOutput`).
pub trait LogOutput: Write + Send {
    fn sync(&mut self) -> io::Result<()>;
}

/// Not atomic ([crate::store::replace_file] is).
pub fn write(file: &dyn LogFile, bytes: &[u8]) -> io::Result<()> {
    let mut out = file.create()?;
    out.write_all(bytes)?;
    out.flush()
}
