//! The text pack on a desktop: `text-<digest>.youmopack`, the one in use named by `current`. A pack put in as
//! [DROPPED] is taken from there: read through and checked, written as a file of its own, and named by [settle] once an
//! engine opened on it, so whatever stops this before then the pack in use stays.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use youmo_os_file::{create_anew, rename};
use youmo_pack::manifest::{Manifest, PackKind};
use youmo_pack::shelf::{Checker, Checking, Refusal, Status};

pub const DROPPED: &str = "text.youmopack";
const CURRENT: &str = "current";
const PART: &str = "text.part";

/// The pack in use in `dir`, its signature checked again; Ok(None) where there is none. What is said goes into a log, so
/// it has the file's name alone: the path names the user.
pub fn current(checker: &Checker, dir: &Path) -> Result<Option<PathBuf>, String> {
    let Some(path) = named(dir)? else { return Ok(None) };
    match manifest(checker, &path) {
        Ok(_) => Ok(Some(path)),
        Err(e) => Err(format!("{}: {e}", path.file_name().unwrap_or_default().display())),
    }
}

fn named(dir: &Path) -> Result<Option<PathBuf>, String> {
    let Ok(name) = fs::read_to_string(dir.join(CURRENT)) else { return Ok(None) };
    let name = name.trim();
    if ours(OsStr::new(name)) { Ok(Some(dir.join(name))) } else { Err(format!("{CURRENT}: not a pack's name")) }
}

/// The pack in use, as a page tells of it.
pub fn status(checker: &Checker, dir: &Path) -> Status {
    let Ok(Some(path)) = named(dir) else { return Status::Missing };
    match checker.installed(&path) {
        Ok(m) => checker.judge(&m),
        // its name alone is left
        Err(_) => Status::Missing,
    }
}

/// The pack at [DROPPED] checked whole and written beside the others, not in use yet. `older`: one older than the pack
/// in use will do too.
pub fn receive(checker: &Checker, dir: &Path, older: bool) -> Result<PathBuf, String> {
    let checking = checker.begin(&dir.join(DROPPED)).map_err(|e| format!("{e:?}"))?;
    let new = checking.manifest();
    if !older
        && let Ok(Some(path)) = current(checker, dir)
        && let Ok(old) = manifest(checker, &path)
        && new.version < old.version
    {
        return Err(format!("version {} is older than {}, in use", new.version, old.version));
    }
    take(checking, dir).map_err(|e| format!("{e:?}"))
}

/// The pack being checked read through and written beside the others, not in use yet.
pub fn take(checking: Checking, dir: &Path) -> Result<PathBuf, Refusal> {
    if checking.manifest().kind != PackKind::Text {
        return Err(Refusal::NotAPack("a voice pack, not the text pack".into()));
    }
    let part = dir.join(PART);
    // left by a run cut short, or a link, which would be written through
    let _ = fs::remove_file(&part);
    let written = checking.write_to(&part)?;
    let to = dir.join(file_name(&written));
    // the same pack again may be the one an engine has open: the rename is over it
    rename(&part, &to).map_err(|e| {
        let _ = fs::remove_file(&part);
        Refusal::Unreadable(e.to_string())
    })?;
    Ok(to)
}

/// The name a pack of these contents has here.
pub fn file_name(m: &Manifest) -> String {
    format!("text-{}.youmopack", &m.content_sha256()[..12])
}

/// `pack`, which an engine opened, is the one in use from now on. `waits`: one the user is still asked about. `done`: so is
/// the one at [DROPPED] with, taken already.
pub fn settle(dir: &Path, pack: &Path, waits: Option<&Path>, done: bool) -> Result<(), String> {
    let new = dir.join(format!("{CURRENT}.new"));
    let name = pack.file_name().and_then(OsStr::to_str).unwrap_or_default();
    let write = || {
        // the same again would turn a pack that works away where nothing can be written
        if named(dir).is_ok_and(|now| now.as_deref() == Some(pack)) {
            return Ok(());
        }
        let mut file = create_anew(&new)?;
        std::io::Write::write_all(&mut file, name.as_bytes())?;
        file.sync_all()?;
        drop(file);
        rename(&new, dir.join(CURRENT))
    };
    write().map_err(|e| format!("{CURRENT}: {e}"))?;
    if done {
        let _ = fs::remove_file(dir.join(DROPPED));
    }
    tidy(dir, pack, waits);
    Ok(())
}

/// Every pack here but `pack` and `waits` deleted; one an engine still has open goes the next time.
pub fn tidy(dir: &Path, pack: &Path, waits: Option<&Path>) {
    let kept = [Some(pack), waits].map(|p| p.and_then(Path::file_name));
    let entries = fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name());
    for name in entries.filter(|n| (ours(n) || n == PART) && !kept.contains(&Some(n))) {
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
