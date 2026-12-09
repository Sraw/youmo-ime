//! 学习备份 for Swift; but for [Keyboard::set_auto_backup], on an engine of [Keyboard::on_store].

use crate::words_door::WordsImported;
use crate::{Keyboard, TypingError};
use youmo_typist::word_files::{ImportDone, MAX_WORDS};

/// [time]: ms since the epoch; [own]: 这次安装存的, else 别处来的.
#[derive(uniffi::Record, Debug, PartialEq)]
pub struct KeptBackup {
    pub name: String,
    pub time: i64,
    pub day: i32,
    pub own: bool,
}

#[derive(uniffi::Record, Debug, PartialEq)]
pub struct KeptBackups {
    pub backups: Vec<KeptBackup>,
    /// 退回恢复前 has something to go back to.
    pub can_revert: bool,
    /// When what it goes back to was made (ms, 0 unknown), for its question.
    pub revert_time: Option<i64>,
}

fn said((done, dropped): (ImportDone, u64)) -> WordsImported {
    match done {
        ImportDone::Restored => WordsImported::Restored { dropped },
        ImportDone::Undropped => WordsImported::Undropped,
        _ => WordsImported::Unsaved,
    }
}

#[uniffi::export]
impl Keyboard {
    /// 自动备份, on at an opening: told before anything is typed.
    pub fn set_auto_backup(&self, on: bool) -> Result<(), TypingError> {
        self.asked(|t| t.set_auto_backup(on))
    }

    pub fn kept_backups(&self) -> Result<KeptBackups, TypingError> {
        let (rows, revert_time) = self.asked(|t| t.kept_backups())?;
        let backups =
            rows.into_iter().map(|b| KeptBackup { name: b.name, time: b.time, day: b.day, own: b.own }).collect();
        Ok(KeptBackups { backups, can_revert: revert_time.is_some(), revert_time })
    }

    /// Merged with what is learned, as a backup's file is: Restored or Unsaved.
    pub fn restore_kept(&self, name: String) -> Result<WordsImported, TypingError> {
        self.asked(|t| t.restore_kept(&name, MAX_WORDS)).map(said)
    }

    pub fn delete_backup(&self, name: String) -> Result<(), TypingError> {
        self.asked(|t| t.delete_backup(&name))
    }

    /// 退回恢复前: Restored or Unsaved.
    pub fn revert_restore(&self) -> Result<WordsImported, TypingError> {
        self.asked(|t| t.revert_restore()).map(|done| said((done, 0)))
    }
}
