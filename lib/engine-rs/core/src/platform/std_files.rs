// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::{Listing, LogFile, LogOutput, UserFiles};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// User files in a directory of the file system (`JvmFiles`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StdFiles {
    pub dir: PathBuf,
}

impl StdFiles {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        StdFiles { dir: dir.into() }
    }

    fn names(&self, keep: impl Fn(&fs::FileType) -> bool) -> Vec<String> {
        // sorted: the disk's order is arbitrary
        let mut out: Vec<String> = fs::read_dir(&self.dir)
            .map(|rd| {
                rd.filter_map(Result::ok)
                    .filter(|e| e.path().metadata().is_ok_and(|m| keep(&m.file_type())))
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }
}

fn size_of(path: &Path) -> u64 {
    let Ok(meta) = fs::metadata(path) else { return 0 };
    // directory lengths too, as the stash's limit has always counted them
    let mut size = meta.len();
    if meta.is_dir()
        && let Ok(rd) = fs::read_dir(path)
    {
        for e in rd.filter_map(Result::ok) {
            size += size_of(&e.path());
        }
    }
    size
}

impl UserFiles for StdFiles {
    fn file(&self, name: &str) -> Arc<dyn LogFile> {
        Arc::new(StdFile::new(self.dir.join(name)))
    }

    fn dir(&self, name: &str) -> Arc<dyn UserFiles> {
        Arc::new(StdFiles::new(self.dir.join(name)))
    }

    fn exists(&self) -> bool {
        self.dir.is_dir()
    }

    fn mkdirs(&self) -> bool {
        fs::create_dir_all(&self.dir).is_ok() || self.dir.is_dir()
    }

    fn files(&self) -> Vec<String> {
        self.names(|t| t.is_file())
    }

    fn dirs(&self) -> Vec<String> {
        self.names(|t| t.is_dir())
    }

    // one listing; a stat that fails reads as neither and is listed as unknown, not dropped
    fn listing(&self) -> Option<Listing> {
        let rd = fs::read_dir(&self.dir).ok()?;
        let mut l = Listing::default();
        for e in rd.filter_map(Result::ok) {
            let name = e.file_name().to_string_lossy().into_owned();
            match e.path().metadata() {
                Ok(m) if m.is_file() => l.files.push(name),
                Ok(m) if m.is_dir() => l.dirs.push(name),
                _ => l.unknown.push(name),
            }
        }
        l.files.sort();
        l.dirs.sort();
        l.unknown.sort();
        Some(l)
    }

    fn size(&self) -> u64 {
        size_of(&self.dir)
    }

    fn delete(&self) -> bool {
        fs::remove_dir(&self.dir).is_ok()
    }

    fn delete_all(&self) -> bool {
        !self.dir.exists() || fs::remove_dir_all(&self.dir).is_ok()
    }

    fn rename_to(&self, dest: &dyn UserFiles) -> bool {
        fs::rename(&self.dir, dest.path()).is_ok()
    }

    fn path(&self) -> String {
        self.dir.to_string_lossy().into_owned()
    }
}

/// A user file in the file system (`JvmFile`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StdFile {
    pub file: PathBuf,
}

impl StdFile {
    pub fn new(file: impl Into<PathBuf>) -> Self {
        StdFile { file: file.into() }
    }
}

struct Output(File);

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl LogOutput for Output {
    fn sync(&mut self) -> io::Result<()> {
        self.0.sync_all()
    }
}

impl LogFile for StdFile {
    fn name(&self) -> String {
        self.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
    }

    fn exists(&self) -> bool {
        self.file.is_file()
    }

    fn taken(&self) -> bool {
        self.file.exists()
    }

    fn length(&self) -> u64 {
        fs::metadata(&self.file).map(|m| m.len()).unwrap_or(0)
    }

    fn read(&self) -> io::Result<Vec<u8>> {
        fs::read(&self.file)
    }

    fn read_prefix(&self, length: usize) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; length];
        File::open(&self.file)?.read_exact(&mut bytes)?;
        Ok(bytes)
    }

    fn last_modified(&self) -> i64 {
        fs::metadata(&self.file)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }

    fn set_last_modified(&self, time: i64) -> bool {
        let Ok(f) = File::options().write(true).open(&self.file) else { return false };
        let at = UNIX_EPOCH + Duration::from_millis(time.max(0) as u64);
        f.set_modified(at).is_ok() || at == SystemTime::UNIX_EPOCH
    }

    fn create(&self) -> io::Result<Box<dyn LogOutput>> {
        Ok(Box::new(Output(File::create(&self.file)?)))
    }

    fn append(&self) -> io::Result<Box<dyn LogOutput>> {
        Ok(Box::new(Output(OpenOptions::new().append(true).create(true).open(&self.file)?)))
    }

    fn truncate(&self, length: u64) -> io::Result<()> {
        OpenOptions::new().write(true).create(true).truncate(false).open(&self.file)?.set_len(length)
    }

    fn rename_to(&self, dest: &dyn LogFile) -> bool {
        fs::rename(&self.file, dest.path()).is_ok()
    }

    fn delete(&self) -> bool {
        fs::remove_file(&self.file).is_ok() || fs::remove_dir(&self.file).is_ok()
    }

    fn create_new(&self) -> io::Result<bool> {
        match OpenOptions::new().write(true).create_new(true).open(&self.file) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(e),
        }
    }

    fn mkdirs(&self) {
        if let Some(parent) = self.file.parent() {
            let _ = fs::create_dir_all(parent);
        }
    }

    fn beside(&self, suffix: &str) -> Arc<dyn LogFile> {
        let mut path = self.file.clone().into_os_string();
        path.push(suffix);
        Arc::new(StdFile::new(path))
    }

    fn delete_beside(&self, ending: &str) {
        let (Some(dir), own) = (self.file.parent(), self.name()) else { return };
        for name in StdFiles::new(dir).names(|t| t.is_file()) {
            if name.strip_prefix(&own).is_some_and(|rest| rest.ends_with(ending)) {
                let _ = fs::remove_file(dir.join(name));
            }
        }
    }

    fn path(&self) -> String {
        self.file.to_string_lossy().into_owned()
    }
}
