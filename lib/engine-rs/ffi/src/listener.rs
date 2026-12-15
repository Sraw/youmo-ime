//! What the engine asks of the app (`EngineListener`, implemented in Kotlin): files, fonts, time, saves, telling
//! errors. Every callback is caught on the Kotlin side and answers a set value: a callback that throws panics here.

use crate::text::Utf16;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::ThreadId;
use youmo_engine::learn::clock::LearnClock;

/// A file as `AppData` opens it: a descriptor the engine owns from here (a pack's file at 0, the APK's asset at its
/// offset), or why there is none.
#[derive(Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum Opened {
    Region {
        fd: i32,
        offset: u64,
        length: u64,
    },
    Missing {
        message: String,
    },
    /// The pack holding it is not usable (`PackUnavailableException`).
    Unavailable {
        kind: String,
        status: String,
    },
}

/// What went wrong with the user's data (`userDataFailed`'s cases).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum ErrorKind {
    /// `RecordStore.KeptAside`: an unreadable record set aside.
    KeptAside,
    /// `Unsaved`: a word added or blocked by hand not written.
    Unsaved,
    /// `RestoreStash.Unreadable`: a restored backup's learning did not read and was set aside, not merged.
    RestoreUnreadable,
    /// A file read but malformed.
    Data,
    Other,
}

/// The address bar's learning, carried by backups as is.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct AddressData {
    pub counts: Utf16,
    pub addresses: Utf16,
}

#[cfg_attr(feature = "binding", uniffi::export(with_foreign))]
pub trait EngineListener: Send + Sync {
    /// A data file by its name in the text pack (`engine/pinyin.data`), an APK asset's path, or an absolute path.
    fn open(&self, path: String) -> Opened;
    fn on_error(&self, kind: ErrorKind, message: String);
    /// Learning first failed to reach the disk this record.
    fn unkept(&self);
    /// Whether the phone draws [text]: an emoji's sequence, or a rare character.
    fn shows(&self, text: String, emoji: bool) -> bool;
    /// The clock's now, asked off the engine's thread (compactions, backups); on it the door's time is used.
    fn now(&self) -> i64;
    /// The zone's offset at [at], in ms; on any thread.
    fn offset(&self, at: i64) -> i32;
    /// The custom phrases as their file has them; false refuses the edit.
    fn save_phrases(&self, text: String) -> bool;
    fn save_common_words(&self, text: String) -> bool;
    /// Some enabled dictionaries are not merged yet.
    fn dictionary_pending(&self) -> bool;
    /// The merged dictionaries' file did not open: made again by the app.
    fn merged_unreadable(&self);
    fn addresses(&self) -> Option<AddressData>;
    fn put_addresses(&self, data: AddressData, merge: bool);
    /// 0 debug, 1 info, 2 warning, 3 error.
    fn log(&self, level: i32, message: String);
}

/// What the engine told: on the engine's thread kept till the outermost door closes, so the listener is not called
/// while the engine is borrowed; on its background threads handed over at once, as Kotlin's are, since no door may
/// come after (a write failing as the engine closes).
pub enum Told {
    Error(ErrorKind, String),
    Unkept,
}

pub struct Tells {
    owner: ThreadId,
    listener: Arc<dyn EngineListener>,
    kept: Mutex<Vec<Told>>,
}

impl Tells {
    /// For an engine made on this thread.
    pub fn new(listener: Arc<dyn EngineListener>) -> Arc<Tells> {
        Arc::new(Tells { owner: std::thread::current().id(), listener, kept: Mutex::default() })
    }

    pub fn tell(&self, t: Told) {
        if std::thread::current().id() == self.owner {
            self.kept.lock().unwrap_or_else(|e| e.into_inner()).push(t);
        } else {
            self.hand(t);
        }
    }

    /// What was kept, handed to the listener.
    pub fn deliver(&self) {
        let told: Vec<Told> = std::mem::take(&mut *self.kept.lock().unwrap_or_else(|e| e.into_inner()));
        for t in told {
            self.hand(t);
        }
    }

    fn hand(&self, t: Told) {
        match t {
            Told::Error(kind, message) => self.listener.on_error(kind, message),
            Told::Unkept => self.listener.unkept(),
        }
    }
}

pub fn kind_of(e: &std::io::Error) -> ErrorKind {
    use youmo_engine::learn::backup::restore_stash::Unreadable;
    use youmo_engine::store::{KeptAside, Unsaved};
    match e.get_ref() {
        Some(i) if i.is::<KeptAside>() => ErrorKind::KeptAside,
        Some(i) if i.is::<Unsaved>() => ErrorKind::Unsaved,
        Some(i) if i.is::<Unreadable>() => ErrorKind::RestoreUnreadable,
        _ if e.kind() == std::io::ErrorKind::InvalidData => ErrorKind::Data,
        _ => ErrorKind::Other,
    }
}

/// The record's clock: the time each door brings on the engine's thread, the listener's elsewhere, so a compaction
/// cuts days as Kotlin's, which reads the clock when it runs.
pub struct DoorClock {
    pub now: AtomicI64,
    pub owner: ThreadId,
    pub listener: Arc<dyn EngineListener>,
}

impl LearnClock for DoorClock {
    fn now(&self) -> i64 {
        if std::thread::current().id() == self.owner { self.now.load(Ordering::SeqCst) } else { self.listener.now() }
    }

    fn offset(&self, at: i64) -> i32 {
        self.listener.offset(at)
    }
}
