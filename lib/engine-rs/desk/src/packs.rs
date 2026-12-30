//! The text pack on a desktop: `text-<digest>.youmopack`, the one in use named by `current`. A pack put in as
//! [DROPPED] is taken from there: read through and checked, written as a file of its own, and named by [settle] once an
//! engine opened on it, so whatever stops this before then the pack in use stays. Beside the user's own there may be a
//! shared one, which came with the program: read where it lies, for every user of the computer, and never changed here.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use youmo_os_file::{create_anew, rename};
use youmo_pack::manifest::{Manifest, PackKind};
use youmo_pack::shelf::{Checker, Checking, Refusal, Status};

pub const DROPPED: &str = "text.youmopack";
const CURRENT: &str = "current";
const PART: &str = "text.part";
// the shared pack the user took their own over, by its file's name
const CHOSEN: &str = "chosen";

/// The pack in use in `dir`, its signature checked again; Ok(None) where there is none. What is said goes into a log, so
/// it has the file's name alone: the path names the user.
pub fn current(checker: &Checker, dir: &Path) -> Result<Option<PathBuf>, String> {
    let Some(path) = named(dir)? else { return Ok(None) };
    match manifest(checker, &path) {
        Ok(_) => Ok(Some(path)),
        Err(e) => Err(format!("{}: {e}", path.file_name().unwrap_or_default().display())),
    }
}

// None only where nothing is named: what is there and does not read now names a pack all the same
fn named(dir: &Path) -> Result<Option<PathBuf>, String> {
    let name = match fs::read_to_string(dir.join(CURRENT)) {
        Ok(name) => name,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{CURRENT}: {e}")),
    };
    let name = name.trim();
    if ours(OsStr::new(name)) { Ok(Some(dir.join(name))) } else { Err(format!("{CURRENT}: not a pack's name")) }
}

/// The packs that may be opened, the one to use first: the user's own where it is newer than the `shared` one, or was
/// chosen over that very one.
pub fn usable(checker: &Checker, dir: &Path, shared: Option<&Path>) -> Vec<PathBuf> {
    let own = current(checker, dir).ok().flatten().and_then(|p| Some((manifest(checker, &p).ok()?.version, p)));
    let shared = shared.and_then(|p| Some((manifest(checker, p).ok()?.version, p.to_owned())));
    let own_first = own.as_ref().zip(shared.as_ref()).is_some_and(|(o, s)| o.0 > s.0 || chosen_over(dir, &s.1));
    let both = if own_first { [own, shared] } else { [shared, own] };
    both.into_iter().flatten().map(|(_, path)| path).collect()
}

fn chosen_over(dir: &Path, shared: &Path) -> bool {
    fs::read_to_string(dir.join(CHOSEN)).is_ok_and(|name| shared.file_name() == Some(OsStr::new(name.trim())))
}

/// The user's own is the one to use over `shared`, until another lies there.
pub fn choose(dir: &Path, shared: &Path) -> Result<(), String> {
    let name = shared.file_name().and_then(OsStr::to_str).unwrap_or_default();
    write_name(dir, CHOSEN, name)
}

/// The user's own goes, as they asked, but not one that `waits` for their word: one an engine still has open goes the next
/// time.
pub fn forget(dir: &Path, waits: Option<&Path>) -> Result<(), String> {
    for name in [CURRENT, CHOSEN] {
        match fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(format!("{name}: {e}")),
            _ => {}
        }
    }
    tidy(dir, None, waits);
    Ok(())
}

/// The user's own pack, as a page tells of it.
pub fn status(checker: &Checker, dir: &Path) -> Status {
    named(dir).ok().flatten().map_or(Status::Missing, |path| status_of(checker, &path))
}

/// That of the pack at `path`.
pub fn status_of(checker: &Checker, path: &Path) -> Status {
    match checker.installed(path) {
        Ok(m) => checker.judge(&m),
        // its name alone is left
        Err(_) => Status::Missing,
    }
}

/// The pack at [DROPPED] checked whole and written beside the others, not in use yet. `over`: the pack in use, which one
/// older does not take the place of.
pub fn receive(checker: &Checker, dir: &Path, over: Option<&Path>) -> Result<PathBuf, String> {
    let checking = checker.begin(&dir.join(DROPPED)).map_err(|e| format!("{e:?}"))?;
    let new = checking.manifest();
    if let Some(path) = over
        && let Ok(old) = manifest(checker, path)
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
/// the one at [DROPPED] with, taken already. With the `shared` one the user's own stays as it is; one of their own that is
/// new is chosen over it.
pub fn settle(dir: &Path, pack: &Path, shared: Option<&Path>, waits: Option<&Path>, done: bool) -> Result<(), String> {
    let own = pack.parent() == Some(dir);
    let before = named(dir);
    // the same again would turn a pack that works away where nothing can be written
    if own && !matches!(&before, Ok(Some(now)) if now == pack) {
        write_name(dir, CURRENT, pack.file_name().and_then(OsStr::to_str).unwrap_or_default())?;
        if let Some(shared) = shared {
            // it works all the same, only maybe not at the next start
            let _ = choose(dir, shared);
        }
    }
    if done {
        let _ = fs::remove_file(dir.join(DROPPED));
    }
    // where it is not known what was the user's, nothing goes
    if let Ok(before) = before {
        tidy(dir, if own { Some(pack) } else { before.as_deref() }, waits);
    }
    Ok(())
}

fn write_name(dir: &Path, file: &str, name: &str) -> Result<(), String> {
    let new = dir.join(format!("{file}.new"));
    let write = || {
        let mut out = create_anew(&new)?;
        std::io::Write::write_all(&mut out, name.as_bytes())?;
        out.sync_all()?;
        drop(out);
        rename(&new, dir.join(file))
    };
    write().map_err(|e| format!("{file}: {e}"))
}

/// Every pack here but `own` and `waits` deleted; one an engine still has open goes the next time.
fn tidy(dir: &Path, own: Option<&Path>, waits: Option<&Path>) {
    let kept = [own, waits].map(|p| p.and_then(Path::file_name));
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
