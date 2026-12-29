//! The portable backup: one zip every platform writes and reads, its manifest first. Files and bytes only: no
//! engine instance, no platform storage.

pub mod checks;
mod data;
mod disk;
mod export;
mod inspect;
mod items;
mod journal;
mod limits;
mod manifest;
pub mod opened_file;
mod paths;
mod slot;
mod snapshot;
mod undone;
mod zip;

#[cfg(test)]
mod tests;

pub use checks::{
    Checked, Checks, OLD_BUILT_IN, PACK_LAYOUTS, PACKS, THEME_BYTES, THEME_FILE_BYTES, THEME_FILES, THEME_XML,
    THEME_XML_BYTES, ThemeFault, listed,
};
pub use data::{COMPUTER_BUILD, Favorite, RETIRED, merged_input_methods, sent_home};
pub use disk::{LOCK, TRASH, full};
pub use export::{CustomTheme, Lacks, Own, Summary, Why, export, theme_id};
pub use inspect::{
    BuiltIn, Caps, INSPECTED, Origin, Platform, Preview, RESTORE_DIR, Restore, Room, Root, Roots, Rules, STAGING, Skip,
    SkipReason, StandIn, Token, inspect,
};
pub use items::{
    ALL, AUX_CODE, Dst, FCITX_CONFIGS, How, ItemKind, KNOWN_V, QUICK_PHRASE_STATE, RootId, SCHEMES, classify,
    entry_fits, replaced,
};
pub use journal::{
    INPUT_METHODS, LEARNING_REVERT, LocalState, Pending, Reason, Role, SETTINGS, Step, abandon, commit, leave_theme,
    platform_step_begins, platform_step_done, platform_step_failed, prepare, recover, waits,
};
pub use limits::{
    BLOCK, ENTRIES, ENTRY_BYTES, FILE_BYTES, LEARNING_BYTES, LIMITS, NAMES_BYTES, RATIO, RATIO_FROM, RATIO_SLACK,
    ROOM_MARGIN, SMALL_BYTES, TOTAL_BYTES, entry_cap, fits,
};
pub use manifest::{AppInfo, FORMAT, Item, Line, MANIFEST, Manifest, digest, sha256};
pub use paths::{Names, to_id, to_nfc, valid_id, valid_name};
pub use slot::{KEPT_DIR, Place, UNDO, begin, discard, drop_kept, heartbeat, kept_aside};
pub use snapshot::{LearningUndo, UNDO_DIR, UNDO_MILLIS, UndoInfo, drop_undo, undo, undo_info};
pub use undone::{Does, Undone, android_alone, undone};
pub use youmo_os_file::{fits_here, windows_keeps};
pub use zip::{Discard, Entry, Sink, Source, read, write};

use std::io;

/// Why writing a backup failed; nothing a reader would refuse is written.
#[derive(Debug)]
pub enum BackupError {
    Io(io::Error),
    TooBig,
    TooManyEntries,
    /// a restore or an undo committed and not yet done
    Busy,
    /// a volume not there now
    Unavailable,
    /// a name a reader refuses, or an item and its entries not matching
    Invalid(String),
}

impl From<io::Error> for BackupError {
    fn from(e: io::Error) -> Self {
        BackupError::Io(e)
    }
}

/// Why a backup is refused whole, nothing changed; each platform has a sentence for each.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotABackup,
    NewerFormat {
        version: u64,
    },
    /// the item found damaged, by its path; None where it is the zip itself
    Corrupt {
        item: Option<String>,
    },
    TooBig,
    TooManyEntries,
    NoRoom,
    /// the phone could not read the file or write the staging: the backup may be good, to be tried again
    Io,
    BadPath,
    /// a restore or an undo committed and not yet done, or the keyboard's wait for the lock over
    Busy,
    /// the staging is gone, changed or not prepared: the backup, itself good, read again
    ReadAgain,
    NothingToUndo,
    /// the item's directory and its staging are not on one mount
    CrossVolume {
        item: String,
    },
    /// the item's directory cannot be written
    Unwritable {
        item: String,
    },
    /// the item lies on a volume not there now, or one that takes no staging
    Unavailable {
        item: String,
    },
}
