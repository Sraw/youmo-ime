//! The themes' directory: `<id>/` each, as a backup restores them. What is not one yet, or no more, is beside them under
//! a dot name, which neither a list nor a backup takes: HarmonyOS's data group renames a directory but moves none to
//! another parent.

use crate::layouts::{self, Layouts, Made};
use crate::{APP_VERSION, said};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{self, BufWriter, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use youmo_backup::{Checks, PACK_LAYOUTS, PACKS, THEME_XML, THEME_XML_BYTES, theme_id, valid_id};
use youmo_scene::theme::{Theme, model::SystemColors, pack_check, reader};
use youmo_zip::ZipWriter;

const NEW: &str = ".new-";
const OLD: &str = ".old-";
const GONE: &str = ".gone-";
/// Of a skin with boards: its theme.xml if they are taken too, whose min-app counts them.
pub(crate) const WITH_LAYOUTS: &str = ".with-layouts";

/// A user's theme; one that does not read (made by a later app, damaged) or lacks a file is still listed, to be deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: String,
    pub name: String,
    pub light: bool,
    pub dark: bool,
    pub readable: bool,
    /// the keyboard's copies are there ([crate::ready])
    pub drawn: bool,
    /// its theme.xml's time in ms: imported anew, it is another
    pub stamp: i64,
    /// author, version, licence and format, a line each
    pub info: String,
    pub preview: Option<String>,
}

/// What the system must open before a theme not yet in place is drawn.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileNames {
    pub images: Vec<String>,
    pub fonts: Vec<String>,
}

pub(crate) fn parsed(source: &str) -> Option<Theme> {
    let text = source.strip_prefix('\u{feff}').unwrap_or(source);
    reader::theme(text, &SystemColors::default(), None, reader::PACK_MAX_STYLES).or_null()
}

fn read(dir: &Path) -> Option<(String, Theme)> {
    let xml = dir.join(THEME_XML);
    if fs::metadata(&xml).ok()?.len() > THEME_XML_BYTES {
        return None;
    }
    let source = fs::read_to_string(xml).ok()?;
    let theme = parsed(&source)?;
    Some((source, theme))
}

fn unread() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "the theme does not read")
}

fn no_id() -> io::Error {
    io::Error::new(ErrorKind::InvalidInput, "no theme's id")
}

/// The time in ms of the theme.xml in `dir`, 0 where there is none: imported or unpacked anew, it is another.
pub fn stamp(dir: &Path) -> i64 {
    let time = fs::metadata(dir.join(THEME_XML)).and_then(|m| m.modified());
    time.ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

// the names in the themes' directory; none where it is not there
fn names(themes: &Path) -> io::Result<Vec<String>> {
    match fs::read_dir(themes) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        d => d?.map(|d| Ok(d?.file_name().to_string_lossy().into_owned())).collect(),
    }
}

/// Newest first, by when each was imported.
pub fn list(themes: &Path) -> io::Result<Vec<Listed>> {
    let mut out = Vec::new();
    for id in names(themes)? {
        let dir = themes.join(&id);
        if !valid_id(&id) || !fs::symlink_metadata(&dir)?.is_dir() {
            continue;
        }
        let stamp = stamp(&dir);
        out.push(match read(&dir) {
            Some((_, t)) => Listed {
                light: t.variants.0,
                dark: t.variants.1,
                readable: pack_check::files(&t).required().iter().all(|f| dir.join(f).is_file()),
                drawn: crate::drawn(&dir).is_some(),
                stamp,
                info: said::info(said::Lang::Chinese, &t),
                preview: t.meta.and_then(|m| m.preview),
                name: t.name,
                id,
            },
            None => Listed {
                name: id.clone(),
                light: false,
                dark: false,
                readable: false,
                drawn: false,
                stamp,
                info: String::new(),
                preview: None,
                id,
            },
        });
    }
    out.sort_by(|a, b| b.stamp.cmp(&a.stamp).then_with(|| a.id.cmp(&b.id)));
    Ok(out)
}

pub(crate) fn full(themes: &Path, id: &str) -> io::Result<bool> {
    let all = names(themes)?;
    Ok(!all.iter().any(|n| n == id) && all.iter().filter(|n| valid_id(n)).count() >= PACKS)
}

/// A new directory for a theme not yet one of `themes`.
pub(crate) fn staging(themes: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(themes)?;
    let mut n = 0;
    loop {
        let dir = themes.join(format!("{NEW}{n}"));
        match fs::create_dir(&dir) {
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            r => return r.map(|()| dir),
        }
    }
}

fn staged_in(themes: &Path, staged: &Path) -> bool {
    staged.parent() == Some(themes) && staged.file_name().is_some_and(|n| n.to_string_lossy().starts_with(NEW))
}

fn rename(from: &Path, to: &Path) -> io::Result<()> {
    #[cfg(test)]
    tests::asked(from, to)?;
    youmo_os_file::rename(from, to)
}

fn cleared(dir: &Path) -> io::Result<()> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// A theme set aside by a [place] that did not end, in its place again: it may be the only one.
fn put_back(themes: &Path) -> io::Result<()> {
    for n in names(themes)? {
        if let Some(id) = n.strip_prefix(OLD)
            && !themes.join(id).try_exists()?
        {
            rename(&themes.join(&n), &themes.join(id))?;
        }
    }
    Ok(())
}

/// The theme [crate::open] left in `staged` made one of `themes` (by `as_id`, or its name's id), an old one of that id
/// gone; on failure that is as it was. `boards`: the user's layouts, where the theme's are to be saved with them: those
/// given back. One at a time with [sweep] and [delete].
pub fn place(
    themes: &Path,
    staged: &Path,
    as_id: Option<&str>,
    boards: Option<&Layouts>,
) -> io::Result<(String, Vec<Made>)> {
    if !staged_in(themes, staged) {
        return Err(io::Error::new(ErrorKind::InvalidInput, "not opened here"));
    }
    let theme = read(staged).ok_or_else(unread)?.1;
    let id = as_id.map_or_else(|| theme_id(&theme.name), str::to_string);
    if !valid_id(&id) {
        return Err(no_id());
    }
    put_back(themes)?;
    let mut made = Vec::new();
    if let Some(l) = boards {
        made = layouts::fitting(layouts::made(staged, &theme, l, Checks::new(APP_VERSION).sources())?.0, l);
    }
    // a skin's: its layouts go with the theme.xml whose min-app counts them, or neither does
    let with = staged.join(WITH_LAYOUTS);
    if with.is_file() && boards.is_some() {
        youmo_os_file::rename(with, staged.join(THEME_XML))?;
    } else if with.is_file() {
        cleared(&staged.join(PACK_LAYOUTS))?;
        fs::remove_file(with)?;
    }
    // on disk before it is the theme: a file cut short by a dead battery would be a damaged one
    synced(staged)?;

    let (target, old) = (themes.join(&id), themes.join(format!("{OLD}{id}")));
    let had = target.try_exists()?;
    if had {
        cleared(&old)?;
        rename(&target, &old)?;
    }
    if let Err(e) = rename(staged, &target) {
        // where even that fails, put back by the next place or sweep
        if had {
            _ = rename(&old, &target);
        }
        return Err(e);
    }
    _ = File::open(themes).and_then(|d| d.sync_all());
    _ = cleared(&old);
    Ok((id, made))
}

fn synced(dir: &Path) -> io::Result<()> {
    for f in fs::read_dir(dir)? {
        let f = f?;
        if f.file_type()?.is_dir() { synced(&f.path())? } else { youmo_os_file::open_to_sync(&f.path())?.sync_all()? }
    }
    _ = youmo_os_file::open_to_sync(dir).and_then(|d| d.sync_all());
    Ok(())
}

/// What [crate::open] left in `staged`, not taken.
pub fn give_up(themes: &Path, staged: &Path) {
    if staged_in(themes, staged) {
        _ = fs::remove_dir_all(staged);
    }
}

/// At the app's start, no import running. Nothing is cleared where a theme could not be put back.
pub fn sweep(themes: &Path) -> io::Result<()> {
    put_back(themes)?;
    for n in names(themes)?.iter().filter(|n| [NEW, OLD, GONE].iter().any(|k| n.starts_with(k))) {
        _ = fs::remove_dir_all(themes.join(n));
    }
    Ok(())
}

/// Out of the list at once, whatever becomes of its files.
pub fn delete(themes: &Path, id: &str) -> io::Result<()> {
    if !valid_id(id) {
        return Err(no_id());
    }
    put_back(themes)?;
    // one left there would come back in its place
    cleared(&themes.join(format!("{OLD}{id}")))?;
    let gone = themes.join(format!("{GONE}{id}"));
    cleared(&gone)?;
    match rename(&themes.join(id), &gone) {
        Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    _ = File::open(themes).and_then(|d| d.sync_all());
    _ = cleared(&gone);
    Ok(())
}

/// The file names in a theme's `layouts/`, in order.
pub(crate) fn layout_files(dir: &Path) -> io::Result<Vec<String>> {
    let mut out = names(&dir.join(PACK_LAYOUTS))?;
    out.sort();
    Ok(out)
}

/// The theme of `dir` as the `.theme` file `out`: its own files as imported. On failure `out` is gone.
pub fn export(dir: &Path, out: &Path) -> io::Result<()> {
    exported(dir, out).inspect_err(|_| drop(fs::remove_file(out)))
}

fn exported(dir: &Path, out: &Path) -> io::Result<()> {
    let (source, theme) = read(dir).ok_or_else(unread)?;
    let named = pack_check::files(&theme);
    let mut z = ZipWriter::new(BufWriter::new(File::create(out)?));
    z.deflated(THEME_XML, source.as_bytes())?;
    let required = named.required();
    for f in named.all().iter().filter(|f| required.contains(*f) || dir.join(f).is_file()) {
        z.deflated(f, File::open(dir.join(f)).map_err(|e| lacking(e, f))?)?;
    }
    for l in layout_files(dir)?.iter().filter(|l| l.ends_with(".xml")) {
        z.deflated(&format!("{PACK_LAYOUTS}{l}"), File::open(dir.join(PACK_LAYOUTS).join(l))?)?;
    }
    z.finish()?.into_inner().map_err(|e| e.into_error())?.sync_all()
}

// a file the theme names gone: said by its name ([said::io])
fn lacking(e: io::Error, file: &str) -> io::Error {
    if e.kind() == ErrorKind::NotFound { io::Error::new(ErrorKind::NotFound, file.to_string()) } else { e }
}

/// Of the theme in `dir`; none where it does not read.
pub fn file_names(dir: &Path) -> Option<FileNames> {
    Some(names_of(&read(dir)?.1))
}

pub(crate) fn names_of(theme: &Theme) -> FileNames {
    let f = pack_check::files(theme);
    let images = [&f.pictures, &f.dark_pictures, &f.images, &f.effects];
    let images: BTreeSet<&String> = images.into_iter().flatten().chain(&f.source).chain(&f.preview).collect();
    FileNames { images: images.into_iter().cloned().collect(), fonts: f.fonts.into_iter().collect() }
}

/// The name of the theme.xml `text`, and whether it has a light and a dark version; none where it does not read.
pub fn versions(text: &str) -> Option<(String, bool, bool)> {
    (text.len() as u64 <= THEME_XML_BYTES).then(|| parsed(text))?.map(|t| (t.name, t.variants.0, t.variants.1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    type Hook = Box<dyn FnMut(&Path, &Path) -> io::Result<()>>;

    thread_local! {
        static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
    }

    pub fn asked(from: &Path, to: &Path) -> io::Result<()> {
        assert_eq!(from.parent(), to.parent(), "a directory is given no other parent");
        HOOK.with_borrow_mut(|h| h.as_mut().map_or(Ok(()), |h| h(from, to)))
    }

    fn at_rename(n: usize, f: impl Fn() -> io::Result<()> + 'static) {
        let mut i = 0;
        HOOK.set(Some(Box::new(move |_, _| {
            i += 1;
            if i >= n { f() } else { Ok(()) }
        })));
    }

    fn staged(themes: &Path, name: &str, author: &str) -> PathBuf {
        let text = youmo_scene::built_in::theme("pixel").unwrap();
        let text = text.replacen("name=\"pixel\"", &format!("name=\"{name}\""), 1);
        let dir = staging(themes).unwrap();
        fs::write(dir.join(THEME_XML), format!("{text}<!--{author}-->")).unwrap();
        dir
    }

    fn says(themes: &Path, id: &str, author: &str) -> bool {
        fs::read_to_string(themes.join(id).join(THEME_XML)).is_ok_and(|t| t.ends_with(&format!("<!--{author}-->")))
    }

    #[test]
    fn a_replacement_that_fails_or_is_killed_leaves_the_old_theme() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path();
        place(t, &staged(t, "a", "one"), None, None).unwrap();

        // the new one not let in, the old one back at once
        let new = staged(t, "a", "two");
        let mut n = 0;
        HOOK.set(Some(Box::new(move |_, _| {
            n += 1;
            if n == 2 { Err(ErrorKind::StorageFull.into()) } else { Ok(()) }
        })));
        place(t, &new, None, None).unwrap_err();
        assert!(says(t, "a", "one"));

        // killed between the two, or not let back: it is there after the next sweep
        for put in [false, true] {
            at_rename(2, move || if put { panic!("killed") } else { Err(ErrorKind::StorageFull.into()) });
            let ended = catch_unwind(AssertUnwindSafe(|| place(t, &new, None, None)));
            assert!(!ended.is_ok_and(|r| r.is_ok()));
            assert!(!t.join("a").exists());
            HOOK.set(None);
            if put {
                // another import first, the app not started anew
                place(t, &staged(t, "b", "b"), None, None).unwrap();
            } else {
                at_rename(1, || Err(ErrorKind::PermissionDenied.into()));
                sweep(t).unwrap_err();
                place(t, &staged(t, "b", "b"), None, None).unwrap_err();
                delete(t, "b").unwrap_err();
                HOOK.set(None);
                assert!(t.join(".old-a").exists(), "what could not be put back is not cleared");
                sweep(t).unwrap();
                fs::create_dir(&new).unwrap();
                fs::copy(t.join("a").join(THEME_XML), new.join(THEME_XML)).unwrap();
            }
            assert!(says(t, "a", "one"));
        }
        sweep(t).unwrap();
        assert!(names(t).unwrap().iter().all(|n| !n.starts_with('.')));
    }

    #[test]
    fn a_deleted_theme_stays_deleted() {
        let d = tempfile::tempdir().unwrap();
        let t = d.path();
        place(t, &staged(t, "a", "one"), None, None).unwrap();
        // what a replacement could not clear
        fs::create_dir(t.join(".old-a")).unwrap();
        delete(t, "a").unwrap();
        sweep(t).unwrap();
        assert!(names(t).unwrap().is_empty());
        for id in ["../a", "", ".old-a"] {
            assert!(delete(t, id).is_err());
        }
    }

    #[test]
    fn only_what_was_opened_here_is_placed() {
        let d = tempfile::tempdir().unwrap();
        let themes = d.path().join("themes");
        let s = staged(d.path(), "a", "one");
        assert!(place(&themes, &s, None, None).is_err());
        give_up(&themes, &s);
        assert!(s.exists());
        assert_eq!(place(d.path(), &s, Some("liquid-glass"), None).unwrap().0, "liquid-glass");
    }
}
