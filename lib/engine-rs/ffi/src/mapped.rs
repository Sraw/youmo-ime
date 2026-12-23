// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The tables' index files mapped, as Kotlin's `JvmFile.map` maps them, not read into the heap: a large imported
//! dictionary's indexes would otherwise stay as dirty memory while a table is used.

use std::fs::File;
use std::io;
use std::sync::Arc;
use youmo_engine::data::Bytes;
use youmo_engine::platform::{Listing, LogFile, LogOutput, UserFiles};

/// [UserFiles] whose files [map](LogFile::map) by mmap; everything else as the files it wraps.
pub struct MappedFiles(pub Arc<dyn UserFiles>);

impl UserFiles for MappedFiles {
    fn file(&self, name: &str) -> Arc<dyn LogFile> {
        Arc::new(MappedFile(self.0.file(name)))
    }

    fn dir(&self, name: &str) -> Arc<dyn UserFiles> {
        Arc::new(MappedFiles(self.0.dir(name)))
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

    fn listing(&self) -> Option<Listing> {
        self.0.listing()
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

    fn rename_to(&self, dest: &dyn UserFiles) -> bool {
        youmo_os_file::rename(self.0.path(), dest.path()).is_ok()
    }

    fn path(&self) -> String {
        self.0.path()
    }
}

struct MappedFile(Arc<dyn LogFile>);

impl LogFile for MappedFile {
    fn name(&self) -> String {
        self.0.name()
    }

    fn exists(&self) -> bool {
        self.0.exists()
    }

    fn taken(&self) -> bool {
        self.0.taken()
    }

    fn length(&self) -> u64 {
        self.0.length()
    }

    fn read(&self) -> io::Result<Vec<u8>> {
        self.0.read()
    }

    fn read_prefix(&self, length: usize) -> io::Result<Vec<u8>> {
        self.0.read_prefix(length)
    }

    fn map(&self) -> io::Result<Bytes> {
        // Windows moves no directory with a mapped file in it, and a restore moves the user's
        if cfg!(windows) {
            return self.0.read().map(Bytes::Owned);
        }
        let file = File::open(self.0.path())?;
        if file.metadata()?.len() == 0 {
            return Ok(Bytes::Owned(Vec::new()));
        }
        // SAFETY: both engines write an index apart and rename it over the old one, never in place, so a mapping
        // keeps the bytes it was made with (an unlinked file's included)
        let map = unsafe { memmap2::Mmap::map(&file) }?;
        Ok(Bytes::Shared(Arc::new(map)))
    }

    fn last_modified(&self) -> i64 {
        self.0.last_modified()
    }

    fn set_last_modified(&self, time: i64) -> bool {
        self.0.set_last_modified(time)
    }

    fn create(&self) -> io::Result<Box<dyn LogOutput>> {
        self.0.create()
    }

    fn append(&self) -> io::Result<Box<dyn LogOutput>> {
        self.0.append()
    }

    fn truncate(&self, length: u64) -> io::Result<()> {
        self.0.truncate(length)
    }

    fn rename_to(&self, dest: &dyn LogFile) -> bool {
        youmo_os_file::rename(self.0.path(), dest.path()).is_ok()
    }

    fn delete(&self) -> bool {
        self.0.delete()
    }

    fn create_new(&self) -> io::Result<bool> {
        self.0.create_new()
    }

    fn mkdirs(&self) {
        self.0.mkdirs()
    }

    fn beside(&self, suffix: &str) -> Arc<dyn LogFile> {
        Arc::new(MappedFile(self.0.beside(suffix)))
    }

    fn path(&self) -> String {
        self.0.path()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_engine::platform::StdFiles;

    #[test]
    fn a_file_maps_as_it_reads_and_keeps_its_bytes_when_renamed_over() {
        let dir = std::env::temp_dir().join(format!("youmo-mapped-{}", std::process::id()));
        let files = MappedFiles(Arc::new(StdFiles::new(&dir)));
        assert!(files.mkdirs());
        let (file, next) = (files.file("merged.wubi.ymc"), files.file("next.tmp"));
        youmo_engine::platform::write(&*file, b"first").unwrap();
        let mapped = file.map().unwrap();
        assert_eq!(matches!(mapped, Bytes::Shared(_)), cfg!(unix), "mapped, not read");
        assert_eq!(&mapped[..], b"first");
        youmo_engine::platform::write(&*next, b"second, longer").unwrap();
        assert!(next.rename_to(&*file));
        assert_eq!(&mapped[..], b"first", "the mapping keeps the file it was made of");
        assert_eq!(&file.map().unwrap()[..], b"second, longer");
        youmo_engine::platform::write(&*file, b"").unwrap();
        assert!(file.map().unwrap().is_empty(), "an empty file maps as nothing");
        assert!(files.delete_all());
    }
}
