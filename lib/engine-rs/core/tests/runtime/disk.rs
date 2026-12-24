// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A disk that fails as a phone's would, for the tests of what the user's files are then.

use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use youmo_engine::platform::{Listing, LogFile, LogOutput, UserFiles};

/// What the disk refuses now.
#[derive(Default)]
pub struct Refusing {
    /// Every write.
    pub full: AtomicBool,
    /// The next write to a file appended to.
    pub next: AtomicBool,
    /// A file opened to append.
    pub opens: AtomicBool,
    pub reads: AtomicBool,
    /// A file cut back.
    pub cuts: AtomicBool,
    /// A file made, and one renamed.
    pub creates: AtomicBool,
    /// What has this in its path deleted.
    pub deletes: Mutex<Option<&'static str>>,
    pub killed_at_rename: AtomicBool,
    /// Killed at this many changes of its files from now; 0: not.
    pub kill_in: AtomicUsize,
    /// [full] once this many bytes more are appended, the write they end cut there; 0: not.
    pub room: AtomicUsize,
}

impl Refusing {
    fn changes(&self) {
        let left = self.kill_in.load(SeqCst);
        self.kill_in.store(left.saturating_sub(1), SeqCst);
        assert!(left != 1, "killed");
    }

    fn keeps(&self, path: &str) -> bool {
        self.deletes.lock().unwrap().is_some_and(|name| path.contains(name))
    }
}

pub fn on(flag: &AtomicBool) -> bool {
    flag.load(SeqCst)
}

fn refused<T>() -> io::Result<T> {
    Err(io::Error::other("refused"))
}

pub struct OnDisk<T: ?Sized> {
    pub real: Arc<T>,
    pub refusing: Arc<Refusing>,
}

impl UserFiles for OnDisk<dyn UserFiles> {
    fn file(&self, name: &str) -> Arc<dyn LogFile> {
        Arc::new(OnDisk { real: self.real.file(name), refusing: self.refusing.clone() })
    }
    fn dir(&self, name: &str) -> Arc<dyn UserFiles> {
        Arc::new(OnDisk { real: self.real.dir(name), refusing: self.refusing.clone() })
    }
    fn exists(&self) -> bool {
        self.real.exists()
    }
    fn mkdirs(&self) -> bool {
        self.real.mkdirs()
    }
    fn files(&self) -> Vec<String> {
        self.real.files()
    }
    fn dirs(&self) -> Vec<String> {
        self.real.dirs()
    }
    fn listing(&self) -> Option<Listing> {
        self.real.listing()
    }
    fn size(&self) -> u64 {
        self.real.size()
    }
    fn delete(&self) -> bool {
        !self.refusing.keeps(&self.path()) && self.real.delete()
    }
    fn delete_all(&self) -> bool {
        !self.refusing.keeps(&self.path()) && self.real.delete_all()
    }
    fn rename_to(&self, dest: &dyn UserFiles) -> bool {
        !on(&self.refusing.creates) && self.real.rename_to(dest)
    }
    fn path(&self) -> String {
        self.real.path()
    }
}

impl LogFile for OnDisk<dyn LogFile> {
    fn name(&self) -> String {
        self.real.name()
    }
    fn exists(&self) -> bool {
        self.real.exists()
    }
    fn taken(&self) -> bool {
        self.real.taken()
    }
    fn length(&self) -> u64 {
        self.real.length()
    }
    fn read(&self) -> io::Result<Vec<u8>> {
        if on(&self.refusing.reads) { refused() } else { self.real.read() }
    }
    fn read_prefix(&self, length: usize) -> io::Result<Vec<u8>> {
        self.real.read_prefix(length)
    }
    fn last_modified(&self) -> i64 {
        self.real.last_modified()
    }
    fn set_last_modified(&self, time: i64) -> bool {
        self.real.set_last_modified(time)
    }
    fn create(&self) -> io::Result<Box<dyn LogOutput>> {
        self.refusing.changes();
        if on(&self.refusing.full) || on(&self.refusing.creates) { refused() } else { self.real.create() }
    }
    fn append(&self) -> io::Result<Box<dyn LogOutput>> {
        if on(&self.refusing.opens) {
            return refused();
        }
        Ok(Box::new(Appended { real: self.real.append()?, refusing: self.refusing.clone() }))
    }
    fn truncate(&self, length: u64) -> io::Result<()> {
        if on(&self.refusing.cuts) { refused() } else { self.real.truncate(length) }
    }
    fn rename_to(&self, dest: &dyn LogFile) -> bool {
        assert!(!on(&self.refusing.killed_at_rename), "killed");
        self.refusing.changes();
        !on(&self.refusing.creates) && self.real.rename_to(dest)
    }
    fn delete(&self) -> bool {
        self.refusing.changes();
        !self.refusing.keeps(&self.path()) && self.real.delete()
    }
    fn create_new(&self) -> io::Result<bool> {
        if on(&self.refusing.creates) { refused() } else { self.real.create_new() }
    }
    fn mkdirs(&self) {
        self.real.mkdirs();
    }
    fn beside(&self, suffix: &str) -> Arc<dyn LogFile> {
        Arc::new(OnDisk { real: self.real.beside(suffix), refusing: self.refusing.clone() })
    }
    fn delete_beside(&self, ending: &str) {
        self.real.delete_beside(ending);
    }
    fn path(&self) -> String {
        self.real.path()
    }
}

struct Appended {
    real: Box<dyn LogOutput>,
    refusing: Arc<Refusing>,
}

impl Write for Appended {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        if on(&self.refusing.full) {
            return Err(io::Error::other("full"));
        }
        if self.refusing.next.swap(false, SeqCst) {
            return refused();
        }
        let room = self.refusing.room.load(SeqCst);
        if room > 0 && b.len() >= room {
            self.refusing.room.store(0, SeqCst);
            self.refusing.full.store(true, SeqCst);
            return self.real.write(&b[..room]);
        }
        self.refusing.room.store(room.saturating_sub(b.len()), SeqCst);
        self.real.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.real.flush()
    }
}

impl LogOutput for Appended {
    fn sync(&mut self) -> io::Result<()> {
        self.real.sync()
    }
}
