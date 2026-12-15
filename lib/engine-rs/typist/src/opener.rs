//! When to open an engine and what to fall back to, the same on every platform: a pack that did not open is not
//! tried again until its file changes (a new import); a learning store that is busy or cannot be had is no fault of
//! the pack, so the engine opens on memory alone and says it does not keep what it learns.

use crate::typist::{Level, OpenError, Typist};
use std::fs::File;
use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, SystemTime};
use youmo_os_file::FileId;
use youmo_pack::DataSource;

/// A pack file as it is now: an import renames another file over it, which changes these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    id: FileId,
    size: u64,
    modified: Option<SystemTime>,
    base: u64,
}

impl Stamp {
    pub(crate) fn of(file: &File, base: u64) -> std::io::Result<Stamp> {
        let m = file.metadata()?;
        Ok(Stamp { id: FileId::of(file)?, size: m.len(), modified: m.modified().ok(), base })
    }

    fn at(path: &Path) -> std::io::Result<Stamp> {
        let m = std::fs::metadata(path)?;
        Ok(Stamp { id: FileId::at(path)?, size: m.len(), modified: m.modified().ok(), base: 0 })
    }
}

#[derive(Default)]
pub struct Opener {
    failed: Mutex<Option<Stamp>>,
}

impl Opener {
    pub fn new() -> Opener {
        Opener::default()
    }

    /// The engine over the pack at [data] (or a directory of its files); None when this same pack failed before.
    /// [Typist::keeps] says whether it learns into [user_dir] or in memory alone.
    pub fn open(
        &self,
        data: &Path,
        user_dir: Option<&Path>,
        offset_ms: i32,
        wait: Duration,
    ) -> Result<Option<Typist>, String> {
        let stamp = Stamp::at(data).map_err(|e| format!("{}: {e}", data.display()))?;
        self.attempt(stamp, || DataSource::open(data), user_dir, offset_ms, wait, &data.display().to_string())
    }

    /// The same over a pack lying in [file] from [base] for [size] bytes, as a HAP's rawfile; [lent]: files the pack
    /// lacks (name, file, offset, length), as the app's own assets.
    pub fn open_within(
        &self,
        file: File,
        base: u64,
        size: u64,
        name: &str,
        lent: Vec<(String, File, u64, u64)>,
        user_dir: Option<&Path>,
        offset_ms: i32,
        wait: Duration,
    ) -> Result<Option<Typist>, String> {
        let stamp = Stamp::of(&file, base).map_err(|e| format!("{name}: {e}"))?;
        let source = || {
            let pack = DataSource::open_within(file, base, size, name)?;
            lent.into_iter().try_fold(pack, |s, (n, f, o, l)| s.lend(&n, f, o, l))
        };
        self.attempt(stamp, source, user_dir, offset_ms, wait, name)
    }

    fn attempt(
        &self,
        stamp: Stamp,
        source: impl FnOnce() -> std::io::Result<DataSource>,
        user_dir: Option<&Path>,
        offset_ms: i32,
        wait: Duration,
        name: &str,
    ) -> Result<Option<Typist>, String> {
        let mut failed = self.failed.lock().unwrap_or_else(|p| p.into_inner());
        if *failed == Some(stamp) {
            return Ok(None);
        }
        let opened = source().map_err(|e| OpenError::Failed(format!("{name}: {e}"))).and_then(|source| {
            let again = source.try_clone().ok();
            // over fails on the learning store or on the pack's data, told apart by no message: a try without the
            // store learns in memory where the store was at fault, and fails again (its error kept) where the data was
            match (Typist::over(source, user_dir, offset_ms, wait), again) {
                (Ok(typist), _) => Ok(typist),
                (Err(e), Some(again)) if user_dir.is_some() => {
                    let typist = Typist::over(again, None, offset_ms, Duration::ZERO)?;
                    typist.log(Level::Warn, "learning in memory: the store did not open", &e.to_string());
                    Ok(typist)
                }
                (Err(e), _) => Err(e),
            }
        });
        match opened {
            Ok(o) => {
                *failed = None;
                Ok(Some(o))
            }
            Err(e) => {
                *failed = Some(stamp);
                Err(e.to_string())
            }
        }
    }
}
