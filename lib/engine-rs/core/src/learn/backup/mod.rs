// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Learning backups (`learn/backup`): their file, merging one into the phone's learning, the ones kept, restoring
//! and making them, and a settings restore's learning left for the next start.

pub mod backup_control;
pub mod backup_merge;
pub mod backups;
pub mod learn_backup;
pub mod restore_stash;
mod sha256;

pub use backup_control::{BackupControl, LearningBackups, WordListText};
pub use backups::{BackupInfo, Backups};
pub use learn_backup::{AddressData, Backup, BackupHead, ListedWord};
pub use restore_stash::StashLists;
