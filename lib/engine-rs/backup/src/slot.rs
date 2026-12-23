//! One restore or undo at a time. Each has its own `.youmo-restore/<token>/` on every volume, its journal and its
//! owner on the primary alone: whether it is committed and whose it is are only ever read there. Made, committed and
//! let go of under the lock, the look and the change in one hold of it.

use crate::disk::{self, Lock, absent, lock, refusal, rename, there};
use crate::inspect::{INSPECTED, RESTORE_DIR, Root, Roots, STAGING, Token};
use crate::paths::ours;
use crate::snapshot::{self, UNDO_DIR};
use crate::{BackupError, Refusal, RootId};
use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use youmo_engine::learn::backup::restore_stash;

/// Under a `<token>/`: what the restore took the place of, each by its step's number.
pub const UNDO: &str = "undo";
/// Under the primary's `<token>/`: each step's mark.
pub(crate) const STEPS: &str = "steps";
/// The journal again, for one damaged: only it tells where what is under `undo/` goes.
pub(crate) const JOURNAL_COPY: &str = "journal-copy.json";
/// Each volume's directory of restores given up with a journal that does not read.
pub const KEPT_DIR: &str = ".youmo-kept";
const OWNER: &str = "owner.json";
const PROBES: &str = "probes.json";
const PROBE: &str = ".youmo-probe-";
/// A staging whose App has not been heard from this long is anyone's to delete.
const SILENT: u64 = 60 * 60 * 1000;

/// A path on the phone by its root's name (`Roots::named`), never by where the root is: an iOS container moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub root: String,
    pub rel: String,
}

impl Place {
    pub(crate) fn of(root: RootId, rel: &str) -> Place {
        Place { root: root.name().to_owned(), rel: rel.trim_end_matches('/').to_owned() }
    }

    pub(crate) fn label(&self) -> String {
        format!("{}/{}", self.root, self.rel)
    }

    pub(crate) fn json(&self) -> Value {
        json!([self.root, self.rel])
    }

    pub(crate) fn parse(v: &Value) -> Option<Place> {
        Some(Place { root: v.get(0)?.as_str()?.to_owned(), rel: v.get(1)?.as_str()?.to_owned() })
    }
}

impl Roots {
    /// A root by name: one of the five, or an Android prefix.
    pub(crate) fn named(&self, name: &str) -> Option<&Root> {
        match RootId::ALL.into_iter().find(|r| r.name() == name) {
            Some(r) => Some(self.root(r)),
            None => self.extra().iter().find(|(p, _)| p == name).map(|(_, r)| r),
        }
    }

    pub(crate) fn at(&self, p: &Place) -> Result<(&Root, PathBuf), BackupError> {
        let r = self.named(&p.root).ok_or_else(|| BackupError::Invalid(p.label()))?;
        Ok((r, if p.rel.is_empty() { r.path.clone() } else { r.path.join(&p.rel) }))
    }

    /// The directories whose own directories a step moves: the quick phrases' `data/quickphrase.d/` too.
    pub(crate) fn parents(&self) -> [PathBuf; 3] {
        let quick_phrases = self.root(RootId::HostData).path.join("data");
        [self.root(RootId::Themes).path.clone(), self.root(RootId::Engine).path.join(restore_stash::DIR), quick_phrases]
    }

    /// The volumes there now, by their place in the list.
    pub(crate) fn there(&self) -> impl DoubleEndedIterator<Item = (usize, &Path)> {
        self.volumes().iter().enumerate().filter_map(|(i, v)| Some((i, v.as_deref()?)))
    }
}

/// A volume's directory of one restore.
pub(crate) fn token_dir(volume: &Path, token: &Token) -> PathBuf {
    volume.join(RESTORE_DIR).join(token.as_str())
}

/// How far a restore's journal got, the journal's own name under the primary's `<token>/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Stage {
    /// the steps being done
    Committed,
    /// the steps done: what they took the place of kept, the rest let go of
    Done,
    /// given up: the steps being taken back
    Rollback,
    /// the steps taken back: the rest let go of
    RolledBack,
    /// taken back but for what is on a volume not there: none's business until it is, then `Rollback` again
    Left,
}

impl Stage {
    const ALL: [Stage; 4] = [Stage::Committed, Stage::Done, Stage::Rollback, Stage::RolledBack];

    pub(crate) fn file(self) -> &'static str {
        match self {
            Stage::Committed => "COMMITTED.json",
            Stage::Done => "DONE.json",
            Stage::Rollback => "ROLLBACK.json",
            Stage::RolledBack => "ROLLED_BACK.json",
            Stage::Left => "LEFT.json",
        }
    }

    /// Given up.
    pub(crate) fn back(self) -> bool {
        !matches!(self, Stage::Committed | Stage::Done)
    }
}

fn tokens(volume: &Path) -> io::Result<Vec<Token>> {
    Ok(disk::names(&volume.join(RESTORE_DIR))?.iter().filter_map(|n| Token::new(n)).collect())
}

/// The one restore or undo committed and not yet let go of; with none, one given up whose missing volume is back.
pub(crate) fn committed(roots: &Roots) -> io::Result<Option<(Token, Stage)>> {
    let tokens = tokens(roots.primary())?;
    for t in &tokens {
        for s in Stage::ALL {
            if there(&token_dir(roots.primary(), t).join(s.file()))? {
                return Ok(Some((t.clone(), s)));
            }
        }
    }
    for t in tokens {
        if left(roots, &t)? && kept_elsewhere(roots, &t) {
            return Ok(Some((t, Stage::Left)));
        }
    }
    Ok(None)
}

fn left(roots: &Roots, token: &Token) -> io::Result<bool> {
    there(&token_dir(roots.primary(), token).join(Stage::Left.file()))
}

/// Whether a volume there besides the primary holds what `token`'s restore took the place of.
fn kept_elsewhere(roots: &Roots, token: &Token) -> bool {
    let kept = |v: &Path| [token_dir(v, token).join(UNDO), v.join(UNDO_DIR).join(token.as_str())];
    roots.there().any(|(i, v)| i != 0 && kept(v).iter().any(|p| there(p).unwrap_or(false)))
}

/// Of a restore given up and waiting for a volume, what takes that volume back is kept, not the staging.
fn slim(roots: &Roots, token: &Token) -> io::Result<()> {
    let dir = token_dir(roots.primary(), token);
    let keep = [UNDO, STEPS, JOURNAL_COPY, Stage::Left.file()];
    for n in disk::names(&dir)?.iter().filter(|n| !keep.contains(&n.as_str()) && !n.ends_with(".undone")) {
        disk::toss(roots.primary(), &dir.join(n))?;
    }
    Ok(())
}

struct Owner {
    launch: String,
    heartbeat: u64,
}

fn owner(roots: &Roots, token: &Token) -> io::Result<Option<Owner>> {
    let bytes = disk::get(&token_dir(roots.primary(), token).join(OWNER))?;
    let v: Option<Value> = bytes.and_then(|b| serde_json::from_slice(&b).ok());
    Ok(v.and_then(|v| Some(Owner { launch: v["launch"].as_str()?.into(), heartbeat: v["heartbeat"].as_u64()? })))
}

/// Whether `token`'s `<token>/` is still there: none is made again in its place.
pub(crate) fn owned(roots: &Roots, token: &Token) -> io::Result<bool> {
    Ok(owner(roots, token)?.is_some())
}

fn put_owner(roots: &Roots, token: &Token, launch: &str) -> io::Result<()> {
    let o = json!({"launch": launch, "heartbeat": disk::now()});
    disk::put(&token_dir(roots.primary(), token).join(OWNER), o.to_string().as_bytes())
}

/// Whose uncommitted stagings a cleaning takes, besides those silent for an hour.
pub(crate) enum By<'a> {
    Anyone,
    /// those of another launch: its process, its dialog with it, is gone
    App(&'a Token),
    /// its own
    Owner(&'a Token),
    /// all of them: the App starts another, and only it ever does
    Start,
}

/// What is no restore's any more let go of, only while none is committed: a committed one's journal may name any of
/// it. With the lock held.
pub(crate) fn clean(roots: &Roots, by: &By, _: &Lock) -> io::Result<()> {
    if committed(roots)?.is_some() {
        return Ok(());
    }
    for t in tokens(roots.primary())? {
        if left(roots, &t)? {
            let _ = slim(roots, &t);
            continue;
        }
        let gone = match owner(roots, &t)? {
            None => true,
            Some(o) if o.heartbeat.abs_diff(disk::now()) > SILENT => true,
            Some(o) => match by {
                By::Anyone => false,
                By::App(launch) => o.launch != launch.as_str(),
                By::Owner(own) => t == **own,
                By::Start => true,
            },
        };
        if gone {
            take_probes(roots, &t);
            let_go(roots, &t)?;
        }
    }
    disk::no_move(roots);
    let kept = tokens(roots.primary())?;
    for (i, v) in roots.there() {
        // a card that cannot be read or written holds up no restore
        for t in tokens(v).or_else(|e| if i == 0 { Err(e) } else { Ok(Vec::new()) })? {
            if !kept.contains(&t) {
                // given up unread while this volume was out
                let aside = i != 0 && there(&kept_dir(roots.primary(), &t))?;
                primarys(i, if aside { set_aside(roots, v, &t) } else { disk::toss(v, &token_dir(v, &t)) })?;
            }
        }
        let _ = fs::remove_dir(v.join(RESTORE_DIR));
    }
    snapshot::clean(roots, &kept)
}

/// A failure where it is the primary volume's.
pub(crate) fn primarys(volume: usize, r: io::Result<()>) -> io::Result<()> {
    if volume == 0 { r } else { Ok(()) }
}

/// `token`'s `<token>/` let go of on every volume there but the primary; one with something still in its `undo/` did
/// not answer as that was taken back, and is kept for when it does.
pub(crate) fn let_go_elsewhere(roots: &Roots, token: &Token) -> io::Result<()> {
    for (_, v) in roots.there().filter(|(i, _)| *i != 0) {
        let dir = token_dir(v, token);
        if there(&dir)? && disk::names(&dir.join(UNDO))?.is_empty() {
            disk::toss(v, &dir)?;
        }
    }
    Ok(())
}

/// A restore's `<token>/` let go of on every volume there, the primary's last: while it is there the others are its.
pub(crate) fn let_go(roots: &Roots, token: &Token) -> io::Result<()> {
    for (i, v) in roots.there().rev() {
        let dir = token_dir(v, token);
        let tossed = there(&dir).and_then(|t| if t { disk::toss(v, &dir) } else { Ok(()) });
        // Windows moves no directory a file is being read in: the one reading it sees it is no one's, stops, and cleans it
        let tossed = tossed.or_else(|e| if cfg!(windows) { fs::remove_file(dir.join(OWNER)) } else { Err(e) });
        // another volume's is nobody's once the primary's is gone, and cleaned then
        primarys(i, tossed)?;
        let _ = fs::remove_dir(v.join(RESTORE_DIR));
    }
    Ok(())
}

fn kept_dir(volume: &Path, token: &Token) -> PathBuf {
    volume.join(KEPT_DIR).join(token.as_str())
}

/// A restore whose journal does not read given up: no one knows what goes where, so all but its staging is moved to
/// each volume's [KEPT_DIR], the only copy there may be of what it took the place of. The primary's last, as `let_go`;
/// there, it has `clean` do the same for a volume out or failing now.
pub(crate) fn keep_aside(roots: &Roots, token: &Token) -> io::Result<()> {
    // an undo, nothing inspected for it: part of its snapshot is in place, the rest no undo's any more
    let undo = !there(&token_dir(roots.primary(), token).join(INSPECTED))?;
    if let Some(id) = snapshot::begun(roots)?.filter(|_| undo) {
        for (i, v) in roots.there().rev() {
            let dir = v.join(UNDO_DIR).join(id.as_str());
            primarys(i, there(&dir).and_then(|t| if t { to_kept(v, &dir, &id) } else { Ok(()) }))?;
        }
    }
    for (i, v) in roots.there().rev() {
        primarys(i, there(&token_dir(v, token)).and_then(|t| if t { set_aside(roots, v, token) } else { Ok(()) }))?;
    }
    Ok(())
}

fn set_aside(roots: &Roots, v: &Path, token: &Token) -> io::Result<()> {
    let dir = token_dir(v, token);
    // moved out by a finish that did not get to name it the snapshot
    let moved = v.join(UNDO_DIR).join(token.as_str());
    if there(&moved)? && !there(&dir.join(UNDO))? && snapshot::current(roots)?.is_none_or(|c| c.id != *token) {
        rename(&moved, &dir.join(UNDO))?;
    }
    if there(&dir.join(STAGING))? {
        disk::toss(v, &dir.join(STAGING))?;
    }
    disk::tidy(&dir)?;
    to_kept(v, &dir, token)?;
    let _ = fs::remove_dir(v.join(RESTORE_DIR));
    Ok(())
}

fn to_kept(v: &Path, dir: &Path, id: &Token) -> io::Result<()> {
    disk::mkdirs(&v.join(KEPT_DIR))?;
    rename(dir, &kept_dir(v, id))?;
    disk::sync_dir(Some(&v.join(KEPT_DIR)));
    Ok(())
}

/// A snapshot's `<id>/` on volume `i` let go of, or where the primary's was kept aside, kept too.
pub(crate) fn toss_snapshot(roots: &Roots, i: usize, v: &Path, id: &Token) -> io::Result<()> {
    let dir = v.join(UNDO_DIR).join(id.as_str());
    if i != 0 && there(&kept_dir(roots.primary(), id))? { to_kept(v, &dir, id) } else { disk::toss(v, &dir) }
}

/// What restores given up unread left, a directory for each on each volume there: the user's old files, by their steps'
/// numbers under `undo/`. Nothing but `drop_kept` deletes them.
pub fn kept_aside(roots: &Roots) -> Vec<PathBuf> {
    let dirs = roots.there().map(|(_, v)| v.join(KEPT_DIR));
    dirs.flat_map(|d| disk::names(&d).unwrap_or_default().into_iter().map(move |n| d.join(n))).collect()
}

/// All of `kept_aside` deleted, the user asked.
pub fn drop_kept(roots: &Roots) -> io::Result<()> {
    let held = lock(roots, None)?;
    for (_, v) in roots.there() {
        if there(&v.join(KEPT_DIR))? {
            disk::toss(v, &v.join(KEPT_DIR))?;
        }
    }
    drop(held);
    disk::sweep(roots);
    Ok(())
}

/// Whether `token`'s `<token>/` is on volume `i`, for something to be staged there.
pub(crate) fn opened(roots: &Roots, token: &Token, i: usize) -> bool {
    roots.volumes()[i].as_deref().is_some_and(|v| i == 0 || token_dir(v, token).join(UNDO).is_dir())
}

/// A `<token>/` of `owner`'s made on every volume there, its `undo/` with it: a full disk says so now. Another volume
/// than the primary that takes none is as one not there: most backups have nothing for it.
pub(crate) fn open(roots: &Roots, owner: &Token, launch: &Token, held: &Lock) -> Result<(), Refusal> {
    // before anything looks, or cleans, through it
    if roots.there().any(|(_, v)| v.join(RESTORE_DIR).is_symlink()) {
        return Err(Refusal::BadPath);
    }
    if committed(roots).map_err(refusal)?.is_some() {
        return Err(Refusal::Busy);
    }
    clean(roots, &By::Start, held).map_err(refusal)?;
    // a name is one restore's alone: the snapshot is kept by it. A card that does not read does not stop a restore, as
    // at `clean`: a new name is not on it
    if roots.there().any(|(i, v)| there(&v.join(UNDO_DIR).join(owner.as_str())).unwrap_or(i == 0)) {
        return Err(Refusal::Busy);
    }
    let make = |i, v: &Path| {
        let dir = token_dir(v, owner);
        disk::mkdirs(&dir)?;
        if i == 0 {
            put_owner(roots, owner, launch.as_str())?;
        }
        disk::mkdirs(&v.join(disk::TRASH))?;
        disk::mkdirs(&dir.join(UNDO))
    };
    roots.there().try_for_each(|(i, v)| primarys(i, make(i, v))).map_err(|e| {
        let _ = let_go(roots, owner);
        refusal(e)
    })
}

/// A staging the platform fills itself (Android's old backups), its files named by `prepare`'s extra steps.
/// `launch`: the App process's own random name, another each time it starts.
pub fn begin(roots: &Roots, owner: &Token, launch: &Token) -> Result<(), Refusal> {
    let held = lock(roots, None).map_err(refusal)?;
    open(roots, owner, launch, &held)?;
    disk::put(&token_dir(roots.primary(), owner).join(INSPECTED), b"{}").map_err(refusal)
}

/// The App is still there, its preview or dialog open: each minute.
pub fn heartbeat(roots: &Roots, token: &Token) {
    if let Ok(Some(o)) = owner(roots, token) {
        let _ = put_owner(roots, token, &o.launch);
    }
}

/// Cancelled: `owner`'s staging let go of, unless committed.
pub fn discard(roots: &Roots, owner: &Token) {
    if let Ok(held) = lock(roots, None) {
        let _ = clean(roots, &By::Owner(owner), &held);
    }
    disk::sweep(roots);
}

/// The directory there nearest above `p`, or `p`.
fn nearest(p: &Path) -> &Path {
    p.ancestors().find(|a| a.is_dir()).unwrap_or(p)
}

/// Moves a file from each place's volume's `<token>/` into its directory, and back, and where told so a directory with
/// a file in it, as the steps do: only that tells whether the two are on one mount and what may be moved between them.
/// With the lock held.
pub(crate) fn probe(roots: &Roots, token: &Token, places: &[(Place, bool)], _: &Lock) -> Result<(), Refusal> {
    let list = Value::from(places.iter().map(|(p, _)| p.json()).collect::<Vec<_>>());
    let primary = token_dir(roots.primary(), token);
    disk::put(&primary.join(PROBES), list.to_string().as_bytes()).map_err(refusal)?;
    disk::keep_room(&primary).map_err(refusal)?;
    for (p, dirs) in places {
        let (root, at) = roots.at(p).map_err(|_| Refusal::BadPath)?;
        let i = root.volume as usize;
        let Some(v) = roots.volumes()[i].as_deref().filter(|_| opened(roots, token, i)) else { continue };
        let there = nearest(&at).join(format!("{PROBE}{}", token.as_str()));
        let (file, dir) = (token_dir(v, token).join("probe"), token_dir(v, token).join("probe-dir"));
        disk::put(&file, b"").map_err(refusal)?;
        if *dirs {
            disk::mkdirs(&dir).and_then(|()| disk::put(&dir.join("probe"), b"")).map_err(refusal)?;
        }
        for from in [&file, &dir].into_iter().take(if *dirs { 2 } else { 1 }) {
            if let Err(e) = rename(from, &there).and_then(|()| rename(&there, from)) {
                take_probe(&there);
                return Err(match e.kind() {
                    _ if disk::full(&e) => Refusal::NoRoom,
                    io::ErrorKind::CrossesDevices => Refusal::CrossVolume { item: p.label() },
                    _ => Refusal::Unwritable { item: p.label() },
                });
            }
        }
    }
    Ok(())
}

fn take_probe(at: &Path) {
    let _ = fs::remove_file(at).or_else(|_| fs::remove_dir_all(at));
}

/// What a kill between a probe's two renames left.
fn take_probes(roots: &Roots, token: &Token) {
    let list = disk::get(&token_dir(roots.primary(), token).join(PROBES)).ok().flatten();
    let list: Vec<Value> = list.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    for (_, at) in list.iter().filter_map(Place::parse).filter_map(|p| roots.at(&p).ok()) {
        take_probe(&nearest(&at).join(format!("{PROBE}{}", token.as_str())));
    }
}

/// The way to `rel` under `root`: None where it is not its directories', a link there or a name of the restores' own.
/// A file where a directory would be, by its path under `root`, is in the way.
pub(crate) fn way(root: &Path, rel: &str) -> Option<Option<String>> {
    let mut at = root.to_path_buf();
    let mut up = String::new();
    let mut file = None;
    let mut segs = rel.split('/').filter(|s| !s.is_empty()).peekable();
    while let Some(seg) = segs.next() {
        // the restores' own
        if ours(seg) || seg == ".." {
            return None;
        }
        at.push(seg);
        up = if up.is_empty() { seg.to_owned() } else { format!("{up}/{seg}") };
        match fs::symlink_metadata(&at) {
            Ok(m) if m.is_symlink() => return None,
            Ok(m) if file.is_none() && segs.peek().is_some() && !m.is_dir() => file = Some(up.clone()),
            Ok(_) => {}
            Err(e) if absent(&e) => {}
            Err(_) => return None,
        }
    }
    Some(file)
}

/// Whether the way to `rel` is none, or has a file in it.
pub(crate) fn blocked(root: &Path, rel: &str) -> bool {
    way(root, rel) != Some(None)
}
