//! The backup for ArkTS: [backup] through N-API. Synchronous and bound to no thread: a taskpool's task makes its own
//! [Backups] and calls it there.

use crate::backup::*;
use crate::kept::Kept;
use napi_derive_ohos::napi;
use napi_ohos::bindgen_prelude::Uint8Array;
use napi_ohos::{Error, Result, Status};
use std::fs::File;
use std::path::Path;
use youmo_settings::schema::{Kind, OHOS, Store, schema};

// the message is the failure's name, then `:` and its item where it has one
fn thrown(e: BackupFailure) -> Error {
    Error::new(Status::GenericFailure, e.to_string())
}

#[napi]
pub struct Backups(Door);

#[napi]
impl Backups {
    /// `launch`: the App process's own random name (`[a-z0-9_-]{1,64}`), another each time it starts; none in the
    /// keyboard's process, which only recovers.
    #[napi(constructor, catch_unwind)]
    pub fn new(roots: BackupRoots, launch: Option<String>) -> Result<Self> {
        Door::new(roots, launch).map(Backups).map_err(thrown)
    }

    /// `learning`: the engine's copy of it; none where the App cannot reach the keyboard's.
    #[napi(catch_unwind)]
    pub fn export(
        &self,
        caps: BackupCaps,
        own: BackupOwn,
        learning: Option<Uint8Array>,
        out: String,
    ) -> Result<BackupSummary> {
        self.0.export(caps, own, learning.map(|l| l.to_vec()), &out).map_err(thrown)
    }

    /// The backup read into a staging of `owner`'s (a random name) and checked; the phone's data as it was.
    #[napi(catch_unwind)]
    pub fn inspect(&self, file: String, caps: BackupCaps, owner: String) -> Result<BackupPreview> {
        self.0.inspect(&file, caps, &owner).map_err(thrown)
    }

    /// A staging the platform fills itself (Android's old backups), its files named by `prepare`'s extra steps.
    #[napi(catch_unwind)]
    pub fn begin(&self, owner: String) -> Result<()> {
        self.0.begin(&owner).map_err(thrown)
    }

    /// `owner`'s directory on each volume, none for one not there. What an inspect read is by its names in the backup
    /// under `staging/` of the volume it goes to: `android/external/` on the external storage's, not the first. Only
    /// all of them together tell what the backup lacks.
    #[napi(catch_unwind)]
    pub fn token_dirs(&self, owner: String) -> Result<Vec<Option<String>>> {
        self.0.token_dirs(&owner).map_err(thrown)
    }

    /// The App is still there, its preview or dialog open: each minute.
    #[napi(catch_unwind)]
    pub fn heartbeat(&self, owner: String) -> Result<()> {
        self.0.heartbeat(&owner).map_err(thrown)
    }

    /// Cancelled, or refused after the preview: `owner`'s staging let go of, unless committed.
    #[napi(catch_unwind)]
    pub fn discard(&self, owner: String) -> Result<()> {
        self.0.discard(&owner).map_err(thrown)
    }

    /// A staged theme the platform cannot open, left out before `prepare`; the keys of the settings that chose it.
    #[napi(catch_unwind)]
    pub fn leave_theme(&self, owner: String, id: String) -> Result<Vec<String>> {
        self.0.leave_theme(&owner, &id).map_err(thrown)
    }

    #[napi(catch_unwind)]
    pub fn prepare(&self, owner: String, local: BackupLocal, extra: Vec<BackupStep>) -> Result<()> {
        self.0.prepare(&owner, local, extra).map_err(thrown)
    }

    /// From here the restore is done, now or at a later start.
    #[napi(catch_unwind)]
    pub fn commit(&self, owner: String) -> Result<BackupPending> {
        self.0.commit(&owner).map_err(thrown)
    }

    /// Right before the platform writes `step`, or the engine reverts; only where true. `turn`: the `BackupPending`'s
    /// that gave the step, here and in the next two.
    #[napi(catch_unwind)]
    pub fn platform_step_begins(&self, turn: String, step: String) -> Result<bool> {
        self.0.platform_step_begins(&turn, &step).map_err(thrown)
    }

    #[napi(catch_unwind)]
    pub fn platform_step_done(&self, turn: String, step: String) -> Result<BackupPending> {
        self.0.platform_step_done(&turn, &step).map_err(thrown)
    }

    /// The platform's step could not be written; it is handed back by the next recover.
    #[napi(catch_unwind)]
    pub fn platform_step_failed(&self, turn: String, no_room: bool) {
        self.0.platform_step_failed(&turn, no_room)
    }

    /// At each start, and before a restore or an undo: what was committed is done.
    #[napi(catch_unwind)]
    pub fn recover(&self) -> BackupPending {
        self.0.recover()
    }

    /// The restore given up, the phone as before it; only where `can_abandon`.
    #[napi(catch_unwind)]
    pub fn abandon(&self) -> Result<BackupPending> {
        self.0.abandon().map_err(thrown)
    }

    #[napi(catch_unwind)]
    pub fn undo_info(&self) -> Option<BackupUndoInfo> {
        self.0.undo_info()
    }

    /// The last restore undone; its steps as a commit's.
    #[napi(catch_unwind)]
    pub fn undo(&self, owner: String, local: BackupLocal) -> Result<BackupPending> {
        self.0.undo(&owner, local).map_err(thrown)
    }

    /// The clipboard or the learning cleared by the user: no undo brings it back.
    #[napi(catch_unwind)]
    pub fn drop_undo(&self) -> Result<()> {
        self.0.drop_undo().map_err(thrown)
    }

    /// The directories of old files that restores given up unread left.
    #[napi(catch_unwind)]
    pub fn kept_aside(&self) -> Vec<String> {
        self.0.kept_aside()
    }

    #[napi(catch_unwind)]
    pub fn drop_kept(&self) -> Result<()> {
        self.0.drop_kept().map_err(thrown)
    }
}

/// A theme's id in a backup, by its name.
#[napi(catch_unwind)]
pub fn backup_theme_id(name: String) -> String {
    theme_id(&name)
}

/// `youmo_backup::Undone`: a command's or a button's key each, or `space:` and the long press's value; `works_on` whose
/// keyboard does them, a preview's platform.
#[napi(object)]
pub struct RestoredUndone {
    pub commands: Vec<String>,
    pub works_on: String,
}

/// What a restore brought that this keyboard does not do, `settings_json` its `settings` step's, `from` the preview's
/// platform, `layouts` where the user's are, `buttons` the bar's here.
#[napi(catch_unwind)]
pub fn restored_undone(settings_json: String, from: String, layouts: String, buttons: Vec<String>) -> RestoredUndone {
    let u = crate::scene::undone_here(&settings_json, &from, layouts.as_ref(), &buttons);
    RestoredUndone { commands: u.commands, works_on: u.works_on.into() }
}

/// The locks held of what a restore's files take the place of: the learning's, so that no engine is on it, 快速输入's
/// and the clipboard's, the data group's `.lock`s.
#[napi]
pub struct LearningHold(Option<[File; 3]>);

#[napi]
impl LearningHold {
    #[napi(constructor, catch_unwind)]
    pub fn new(dir: String) -> Self {
        let dir = Path::new(&dir);
        let group = dir.parent().unwrap_or(dir);
        let kept = |name: &str| Kept::new(group.join(name)).hold().ok();
        let held = || Some([crate::packs::hold_learning(dir)?, kept("host/data/quickphrase.d")?, kept("clipboard")?]);
        LearningHold(held())
    }

    /// False: an engine has it, or a change to the phrases or the clipboard goes on.
    #[napi(getter, catch_unwind)]
    pub fn held(&self) -> bool {
        self.0.is_some()
    }

    #[napi(catch_unwind)]
    pub fn release(&mut self) {
        self.0 = None;
    }
}

/// A setting a backup carries: `kind` `bool`, `number` or `text`, `engine` one of the engine's options.
#[napi(object)]
pub struct CarriedSetting {
    pub key: String,
    pub kind: String,
    pub engine: bool,
}

#[napi(catch_unwind)]
pub fn carried_settings() -> Vec<CarriedSetting> {
    let here = schema().into_iter().filter(|d| d.carried() && d.platforms.contains(&OHOS));
    here.map(|d| CarriedSetting {
        key: d.key.into(),
        kind: match d.kind {
            Kind::Bool => "bool",
            Kind::Int { .. } | Kind::Float { .. } => "number",
            _ => "text",
        }
        .into(),
        engine: d.store == Store::Engine,
    })
    .collect()
}
