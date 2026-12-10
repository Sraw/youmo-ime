//! 学习备份 for ArkTS: the typist's kept backups (ffi-ios's backups_door), on the keyboard's engine, which alone holds
//! the learning; the app asks through the settings (common/KeptBackups.ets).

use crate::ohos::{Engine, failed};
use napi_derive_ohos::napi;
use napi_ohos::Result;
use youmo_typist::word_files::{ImportDone, MAX_WORDS};

/// [time]: ms since the epoch; [own]: 这次安装存的, else 别处来的.
#[napi(object)]
pub struct KeptBackup {
    pub name: String,
    pub time: i64,
    pub day: i32,
    pub own: bool,
}

/// [revert_time]: when what 退回恢复前 goes back to was made (ms, 0 unknown), none without one.
#[napi(object)]
pub struct KeptBackups {
    pub backups: Vec<KeptBackup>,
    pub can_revert: bool,
    pub revert_time: Option<i64>,
}

/// A restore's outcome: `restored` ([dropped] of its imported words past the keyboard's memory), `undropped` (all
/// saved, but those past it not let go) or `unsaved` (some of it in memory alone).
#[napi(object)]
pub struct KeptRestored {
    pub outcome: String,
    pub dropped: u32,
}

fn said((done, dropped): (ImportDone, u64)) -> KeptRestored {
    let outcome = match done {
        ImportDone::Restored => "restored",
        ImportDone::Undropped => "undropped",
        _ => "unsaved",
    };
    KeptRestored { outcome: outcome.into(), dropped: u32::try_from(dropped).unwrap_or(u32::MAX) }
}

#[napi]
impl Engine {
    /// 自动备份, told at an opening before anything is typed.
    #[napi(catch_unwind)]
    pub fn set_auto_backup(&self, on: bool) -> Result<()> {
        self.typist.set_auto_backup(on).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn kept_backups(&self) -> Result<KeptBackups> {
        let (rows, revert_time) = self.typist.kept_backups().map_err(failed)?;
        let backups =
            rows.into_iter().map(|b| KeptBackup { name: b.name, time: b.time, day: b.day, own: b.own }).collect();
        Ok(KeptBackups { backups, can_revert: revert_time.is_some(), revert_time })
    }

    /// Merged with what is learned, as a backup's file is.
    #[napi(catch_unwind)]
    pub fn restore_kept(&self, name: String) -> Result<KeptRestored> {
        self.typist.restore_kept(&name, MAX_WORDS).map(said).map_err(failed)
    }

    #[napi(catch_unwind)]
    pub fn delete_backup(&self, name: String) -> Result<()> {
        self.typist.delete_backup(&name).map_err(failed)
    }

    /// 退回恢复前, `restored` or `unsaved`.
    #[napi(catch_unwind)]
    pub fn revert_restore(&self) -> Result<KeptRestored> {
        self.typist.revert_restore().map(|done| said((done, 0))).map_err(failed)
    }
}
