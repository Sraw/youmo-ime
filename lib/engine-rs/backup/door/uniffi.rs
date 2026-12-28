//! The backup for Kotlin and Swift, one source compiled into `ffi` and `ffi-ios`: [door] through UniFFI.

macro_rules! object {
    ($($t:tt)*) => {
        #[derive(uniffi::Record)]
        $($t)*
    };
}
macro_rules! choice {
    ($($t:tt)*) => {
        #[derive(uniffi::Enum)]
        $($t)*
    };
}
macro_rules! failure {
    ($($t:tt)*) => {
        #[derive(uniffi::Error)]
        $($t)*
    };
}
mod door;

use door::*;
use std::sync::Arc;

/// [door::setting_titles].
#[uniffi::export]
pub fn setting_titles(keys: Vec<String>, english: bool) -> Vec<String> {
    door::setting_titles(&keys, english)
}

/// The backup's calls over one phone's directories, each waiting for another process's (in the keyboard's process two
/// seconds at most, then `Busy`): off the main thread, but for Android's `recover` as it starts. Nothing is kept
/// between calls but these.
#[derive(uniffi::Object)]
pub struct Backups(Door);

#[uniffi::export]
impl Backups {
    /// `launch`: the App process's own random name (`[a-z0-9_-]{1,64}`), another each time it starts; none in the
    /// keyboard's process, which only recovers.
    #[uniffi::constructor]
    pub fn new(roots: BackupRoots, launch: Option<String>) -> Result<Arc<Self>, BackupFailure> {
        Ok(Arc::new(Backups(Door::new(roots, launch)?)))
    }

    /// `learning`: the engine's copy of it; none where the App cannot reach the keyboard's.
    pub fn export(
        &self,
        caps: BackupCaps,
        own: BackupOwn,
        learning: Option<Vec<u8>>,
        out: String,
    ) -> Result<BackupSummary, BackupFailure> {
        self.0.export(caps, own, learning, &out)
    }

    /// The backup read into a staging of `owner`'s (a random name) and checked; the phone's data as it was.
    pub fn inspect(&self, file: String, caps: BackupCaps, owner: String) -> Result<BackupPreview, BackupFailure> {
        self.0.inspect(&file, caps, &owner)
    }

    /// A staging the platform fills itself (Android's old backups), its files named by `prepare`'s extra steps.
    pub fn begin(&self, owner: String) -> Result<(), BackupFailure> {
        self.0.begin(&owner)
    }

    /// `owner`'s directory on each volume, none for one not there. What an inspect read is by its names in the backup
    /// under `staging/` of the volume it goes to: `android/external/` on the external storage's, not the first. Only
    /// all of them together tell what the backup lacks.
    pub fn token_dirs(&self, owner: String) -> Result<Vec<Option<String>>, BackupFailure> {
        self.0.token_dirs(&owner)
    }

    /// The App is still there, its preview or dialog open: each minute.
    pub fn heartbeat(&self, owner: String) -> Result<(), BackupFailure> {
        self.0.heartbeat(&owner)
    }

    /// Cancelled, or refused after the preview: `owner`'s staging let go of, unless committed.
    pub fn discard(&self, owner: String) -> Result<(), BackupFailure> {
        self.0.discard(&owner)
    }

    /// A staged theme the platform cannot open, left out before `prepare`; the keys of the settings that chose it.
    pub fn leave_theme(&self, owner: String, id: String) -> Result<Vec<String>, BackupFailure> {
        self.0.leave_theme(&owner, &id)
    }

    pub fn prepare(&self, owner: String, local: BackupLocal, extra: Vec<BackupStep>) -> Result<(), BackupFailure> {
        self.0.prepare(&owner, local, extra)
    }

    /// From here the restore is done, now or at a later start.
    pub fn commit(&self, owner: String) -> Result<BackupPending, BackupFailure> {
        self.0.commit(&owner)
    }

    /// Right before the platform writes `step`, or the engine reverts; only where true. `turn`: the `BackupPending`'s
    /// that gave the step, here and in the next two.
    pub fn platform_step_begins(&self, turn: String, step: String) -> Result<bool, BackupFailure> {
        self.0.platform_step_begins(&turn, &step)
    }

    pub fn platform_step_done(&self, turn: String, step: String) -> Result<BackupPending, BackupFailure> {
        self.0.platform_step_done(&turn, &step)
    }

    /// The platform's step could not be written; it is handed back by the next recover.
    pub fn platform_step_failed(&self, turn: String, no_room: bool) {
        self.0.platform_step_failed(&turn, no_room)
    }

    /// At each start, and before a restore or an undo: what was committed is done.
    pub fn recover(&self) -> BackupPending {
        self.0.recover()
    }

    /// The restore given up, the phone as before it; only where `can_abandon`.
    pub fn abandon(&self) -> Result<BackupPending, BackupFailure> {
        self.0.abandon()
    }

    pub fn undo_info(&self) -> Option<BackupUndoInfo> {
        self.0.undo_info()
    }

    /// The last restore undone; its steps as a commit's.
    pub fn undo(&self, owner: String, local: BackupLocal) -> Result<BackupPending, BackupFailure> {
        self.0.undo(&owner, local)
    }

    /// The clipboard or the learning cleared by the user: no undo brings it back.
    pub fn drop_undo(&self) -> Result<(), BackupFailure> {
        self.0.drop_undo()
    }

    /// The directories of old files that restores given up unread left.
    pub fn kept_aside(&self) -> Vec<String> {
        self.0.kept_aside()
    }

    pub fn drop_kept(&self) -> Result<(), BackupFailure> {
        self.0.drop_kept()
    }
}

/// A theme's id in a backup, by its name.
#[uniffi::export]
pub fn backup_theme_id(name: String) -> String {
    theme_id(&name)
}
