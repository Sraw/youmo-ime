//! The text pack on a desktop: `text-<digest>.youmopack`, the one in use named by `current`. A pack put in as
//! [DROPPED] is taken from there: read through and checked, written as a file of its own, and named by [settle] once an
//! engine opened on it, so whatever stops this before then the pack in use stays.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use youmo_os_file::rename;
use youmo_pack::manifest::{Manifest, PackKind};
use youmo_pack::shelf::{Checker, Status};

pub const DROPPED: &str = "text.youmopack";
const CURRENT: &str = "current";
const PART: &str = "text.part";

/// The pack in use in `dir`, its signature checked again; Ok(None) where there is none.
pub fn current(checker: &Checker, dir: &Path) -> Result<Option<PathBuf>, String> {
    let Ok(name) = fs::read_to_string(dir.join(CURRENT)) else { return Ok(None) };
    let Some(path) = ours(OsStr::new(name.trim())).then(|| dir.join(name.trim())) else {
        return Err(format!("{CURRENT}: not a pack's name"));
    };
    manifest(checker, &path).map(|_| Some(path.clone())).map_err(|e| format!("{}: {e}", path.display()))
}

/// The pack at [DROPPED] checked whole and written beside the others, not in use yet. `older`: one older than the pack
/// in use will do too.
pub fn receive(checker: &Checker, dir: &Path, older: bool) -> Result<PathBuf, String> {
    let checking = checker.begin(&dir.join(DROPPED)).map_err(|e| format!("{e:?}"))?;
    let new = checking.manifest();
    if new.kind != PackKind::Text {
        return Err("a voice pack, not the text pack".into());
    }
    if !older
        && let Ok(Some(path)) = current(checker, dir)
        && let Ok(old) = manifest(checker, &path)
        && new.version < old.version
    {
        return Err(format!("version {} is older than {}, in use", new.version, old.version));
    }
    let part = dir.join(PART);
    let written = checking.write_to(&part).map_err(|e| format!("{e:?}"))?;
    let to = dir.join(format!("text-{}.youmopack", &written.content_sha256()[..12]));
    // the same pack again may be the one an engine has open: the rename is over it
    rename(&part, &to).map_err(|e| {
        let _ = fs::remove_file(&part);
        format!("{}: {e}", to.display())
    })?;
    Ok(to)
}

/// `pack`, which an engine opened, is the one in use from now on. `done`: so is the one at [DROPPED] with, taken already.
pub fn settle(dir: &Path, pack: &Path, done: bool) -> Result<(), String> {
    let new = dir.join(format!("{CURRENT}.new"));
    let name = pack.file_name().and_then(OsStr::to_str).unwrap_or_default();
    let write = || {
        let mut file = fs::File::create(&new)?;
        std::io::Write::write_all(&mut file, name.as_bytes())?;
        file.sync_all()?;
        drop(file);
        rename(&new, dir.join(CURRENT))
    };
    write().map_err(|e| format!("{CURRENT}: {e}"))?;
    if done {
        let _ = fs::remove_file(dir.join(DROPPED));
    }
    tidy(dir, pack);
    Ok(())
}

/// Every pack here but `pack` deleted; one an engine still has open goes the next time.
pub fn tidy(dir: &Path, pack: &Path) {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name());
    for name in entries.filter(|n| (ours(n) || n == PART) && pack.file_name() != Some(n)) {
        let _ = fs::remove_file(dir.join(name));
    }
}

fn manifest(checker: &Checker, path: &Path) -> Result<Manifest, String> {
    match checker.judge(&checker.installed(path).map_err(|e| format!("{e:?}"))?) {
        Status::Ready(m) if m.kind == PackKind::Text => Ok(m),
        other => Err(format!("{other:?}")),
    }
}

fn ours(name: &OsStr) -> bool {
    let digest = name.to_str().and_then(|n| n.strip_prefix("text-")?.strip_suffix(".youmopack"));
    digest.is_some_and(|d| !d.is_empty() && d.bytes().all(|b| b.is_ascii_hexdigit()))
}
