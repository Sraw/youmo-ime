//! 学习备份: the learning backups the engine keeps, as Android's LearningBackupsFragment has them.

use crate::typist::Typist;
use crate::word_files::ImportDone;
use youmo_engine_ffi::RsBackupOp;

/// [time]: ms since the epoch; [day]: the typing day it is of; [own]: this install's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackupRow {
    pub name: String,
    pub time: i64,
    pub day: i32,
    pub own: bool,
}

impl Typist {
    /// 自动备份.
    pub fn set_auto_backup(&self, on: bool) -> Result<(), String> {
        self.backup(RsBackupOp::SetAuto { on }).map(|_| ())
    }

    /// The backups kept, and when the copy 退回恢复前 goes back to was made (ms, 0 unknown); none without one.
    pub fn kept_backups(&self) -> Result<(Vec<BackupRow>, Option<i64>), String> {
        let kept = self.backup(RsBackupOp::Kept)?;
        let row = |b: youmo_engine_ffi::RsBackupInfo| BackupRow {
            name: b.name,
            time: b.head.time,
            day: b.head.day,
            own: b.own,
        };
        Ok((kept.backups.into_iter().map(row).collect(), kept.revert_time))
    }

    /// [Typist::import_within] of the backup kept as [name].
    pub fn restore_kept(&self, name: &str, most: usize) -> Result<(ImportDone, u64), String> {
        self.restored_within(most, || self.restored(RsBackupOp::RestoreKept { name: name.into() }))
    }

    pub fn delete_backup(&self, name: &str) -> Result<(), String> {
        self.backup(RsBackupOp::Delete { name: name.into() }).map(|_| ())
    }

    /// 退回恢复前: Unsaved where some of it is in memory alone.
    pub fn revert_restore(&self) -> Result<ImportDone, String> {
        self.restored(RsBackupOp::Revert)
    }
}
