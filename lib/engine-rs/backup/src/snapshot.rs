//! The last restore's undo: what it took the place of, moved whole into each volume's `.youmo-undo/<id>/`, and the
//! primary's `CURRENT` naming it. One at a time, for seven days. An undo is a restore whose sources are there.

use crate::disk::{self, Lock, lock, refusal, there};
use crate::inspect::{Roots, Token};
use crate::journal::{
    BEFORE, Journal, LEARNING_REVERT, LocalState, Pending, Step, commit_held, database_journals, dictionary_names,
    places, steps_of, texts, within,
};
use crate::slot::{self, By, Place};
use crate::{Refusal, RootId};
use serde_json::{Value, json};
use std::fs;
use std::io;
use std::path::Path;
use youmo_engine::learn::backup::{backups, restore_stash};

/// Each volume's directory of what the last restore took the place of.
pub const UNDO_DIR: &str = ".youmo-undo";
// it, its `v`, `id` and `expires`, and DROP are read again by Android's RestoreAtStart.clean, which runs before this
// library loads: a change here is made there too
const CURRENT: &str = "CURRENT";
/// The snapshot to be deleted once nothing is committed.
const DROP: &str = "DROP";
/// How long a restore can be undone.
pub const UNDO_MILLIS: u64 = 7 * 24 * 60 * 60 * 1000;

/// What an undo does about the learning a restore merged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LearningUndo {
    /// the restore brought none
    None,
    /// not merged yet: its stash is taken away
    Pending,
    /// the engine goes back to its copy from before
    Latest,
    /// stays: restored again or cleared since
    NotUndone,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoInfo {
    /// when the restore was done and until when it can be undone, epoch millis
    pub time: u64,
    pub expires: u64,
    pub learning: LearningUndo,
    /// part of it is on a volume not there now: kept, and not to be undone until it is
    pub unavailable: bool,
}

pub(crate) struct Snapshot {
    pub id: Token,
    time: u64,
    expires: u64,
    /// each volume's files and their bytes, by path under its `<id>/`
    files: Vec<(usize, Vec<(String, u64)>)>,
    /// what undoes the restore: a thing put back from its volume's directory, or a new one taken away
    steps: Vec<Step>,
    made: Vec<Place>,
    platform: Vec<String>,
    stash: Option<String>,
}

impl Snapshot {
    /// Of a restore done, its `undo/` moved to `<id>/` on `volumes`. `over`: whether a step took something's place;
    /// that gone since, the snapshot is not whole.
    pub fn of(roots: &Roots, id: &Token, j: &Journal, over: &[bool], volumes: &[usize]) -> io::Result<Snapshot> {
        let mut steps = Vec::new();
        for (i, (s, over)) in j.steps.iter().zip(over).enumerate() {
            if *over {
                let src = format!("{UNDO_DIR}/{}/{i}", id.as_str());
                steps.push(Step { src: Some(src), dst: s.dst.clone() });
            } else if s.src.is_some() {
                steps.push(Step { src: None, dst: s.dst.clone() });
            }
        }
        let files = volumes.iter().map(|&i| Ok((i, files(roots, i, id)?))).collect::<io::Result<_>>()?;
        let time = disk::now();
        Ok(Snapshot {
            id: id.clone(),
            time,
            expires: time.saturating_add(UNDO_MILLIS),
            files,
            steps,
            made: j.made.clone(),
            platform: j.platform.clone(),
            stash: j.stash.clone(),
        })
    }

    /// The one rename that makes it the snapshot.
    pub fn write(&self, roots: &Roots) -> io::Result<()> {
        let v = json!({
            "v": 1,
            "id": self.id.as_str(),
            "time": self.time,
            "expires": self.expires,
            "files": self.files,
            "steps": self.steps.iter().map(Step::json).collect::<Vec<_>>(),
            "made": self.made.iter().map(Place::json).collect::<Vec<_>>(),
            "platform": self.platform,
            "stash": self.stash,
        });
        disk::put(&roots.primary().join(UNDO_DIR).join(CURRENT), v.to_string().as_bytes())
    }

    fn parse(v: &Value) -> Option<Snapshot> {
        let file = |f: &Value| Some((f.get(0)?.as_str()?.to_owned(), f.get(1)?.as_u64()?));
        let volume = |f: &Value| {
            let files = f.get(1)?.as_array()?.iter().map(file).collect::<Option<Vec<_>>>()?;
            Some((f.get(0)?.as_u64()? as usize, files))
        };
        (v["v"] == 1).then_some(())?;
        Some(Snapshot {
            id: Token::new(v["id"].as_str()?)?,
            time: v["time"].as_u64()?,
            expires: v["expires"].as_u64()?,
            files: v["files"].as_array()?.iter().map(volume).collect::<Option<_>>()?,
            steps: steps_of(&v["steps"])?,
            made: places(&v["made"])?,
            platform: texts(&v["platform"]),
            stash: v["stash"].as_str().map(str::to_owned),
        })
    }

    /// Whether every file is still there, each as long as it was: one gone is never taken for one the phone lacked.
    /// What is on a volume not there now, or not read, is not gone.
    fn whole(&self, roots: &Roots) -> bool {
        let gone = |p: &Path, len: Option<u64>| match fs::symlink_metadata(p) {
            Ok(m) => len.is_some_and(|l| m.len() != l),
            Err(e) => disk::absent(&e),
        };
        self.files.iter().all(|(i, files)| {
            let Some(v) = self.on(roots, *i) else { return true };
            let dir = v.join(UNDO_DIR).join(self.id.as_str());
            files.iter().all(|(f, len)| !gone(&dir.join(f), Some(*len)))
        }) && self.steps.iter().all(|s| match (&s.src, self.volume(roots, s)) {
            (Some(src), Some(v)) => !gone(&v.join(src), None),
            _ => true,
        })
    }

    /// The volume, where it is there and the card in it is the one this was kept on.
    fn on<'a>(&self, roots: &'a Roots, volume: usize) -> Option<&'a Path> {
        let v = roots.volumes().get(volume)?.as_deref()?;
        (volume == 0 || there(&v.join(UNDO_DIR).join(self.id.as_str())).unwrap_or(false)).then_some(v)
    }

    fn volume<'a>(&self, roots: &'a Roots, s: &Step) -> Option<&'a Path> {
        roots.named(&s.dst.root).and_then(|r| self.on(roots, r.volume as usize))
    }

    /// The first thing on a volume not there now.
    fn unavailable(&self, roots: &Roots) -> Option<String> {
        self.steps.iter().find(|s| self.volume(roots, s).is_none()).map(|s| s.dst.label())
    }
}

/// A volume's files of the snapshot `id` as they are.
fn files(roots: &Roots, volume: usize, id: &Token) -> io::Result<Vec<(String, u64)>> {
    let mut out = Vec::new();
    if let Some(v) = roots.volumes()[volume].as_deref() {
        disk::sizes(&v.join(UNDO_DIR).join(id.as_str()), "", &mut out)?;
    }
    Ok(out)
}

/// The undo of `id` given up, what it had put back in the snapshot again: kept as it is now, changed while it was in
/// place or not. `deleted`: what the user deleted there, not to be put back; the restore's there now is taken away.
pub(crate) fn again(roots: &Roots, id: &Token, deleted: &[&Step]) -> io::Result<()> {
    let Some(mut c) = current(roots)?.filter(|c| c.id == *id) else { return Ok(()) };
    let mut steps = c.steps.clone();
    for s in steps.iter_mut().filter(|s| deleted.iter().any(|d| d.src == s.src)) {
        s.src = None;
    }
    let mut now = Vec::new();
    for (i, old) in &c.files {
        now.push((*i, if c.on(roots, *i).is_some() { files(roots, *i, id)? } else { old.clone() }));
    }
    if (&now, &steps) == (&c.files, &c.steps) {
        return Ok(());
    }
    (c.files, c.steps) = (now, steps);
    c.write(roots)
}

/// What the undo of `id` put back by `step` goes by another name now: the next undo puts it back there.
pub(crate) fn renamed(roots: &Roots, id: &Token, step: &Step, to: Place) -> io::Result<()> {
    let Some(mut c) = current(roots)?.filter(|c| c.id == *id) else { return Ok(()) };
    // what the restore put there goes as this takes its place: taken away by a step of its own, this one would be
    c.steps.retain(|s| s.src.is_some() || s.dst != to);
    for s in c.steps.iter_mut().filter(|s| s.src == step.src) {
        s.dst = to.clone();
    }
    c.write(roots)
}

/// The snapshot `CURRENT` names; None where there is none or it does not read.
pub(crate) fn current(roots: &Roots) -> io::Result<Option<Snapshot>> {
    let bytes = disk::get(&roots.primary().join(UNDO_DIR).join(CURRENT))?;
    Ok(bytes.and_then(|b| serde_json::from_slice(&b).ok()).and_then(|v| Snapshot::parse(&v)))
}

/// The snapshot of which an undo has put something back, or may have on a volume not there.
pub(crate) fn begun(roots: &Roots) -> io::Result<Option<Token>> {
    Ok(current(roots)?.filter(|c| !c.whole(roots) || c.unavailable(roots).is_some()).map(|c| c.id))
}

/// The undo of `id` done: there is none to undo any more, its files anyone's to clean.
pub(crate) fn spend(roots: &Roots, id: &Token) -> io::Result<()> {
    match current(roots)? {
        Some(c) if c.id == *id => disk::remove(&roots.primary().join(UNDO_DIR).join(CURRENT)),
        _ => Ok(()),
    }
}

/// `slot::clean`'s part here: a snapshot expired, asked to go or no longer whole, and every `<id>/` not the
/// current one's.
/// `left`: the restores whose `<token>/` stays, one waiting for a volume may have its `undo/` here.
pub(crate) fn clean(roots: &Roots, left: &[Token]) -> io::Result<()> {
    let dir = roots.primary().join(UNDO_DIR);
    let drop = there(&dir.join(DROP))?;
    // by a clock behind it stays: one started flat is years back until it is on the network
    let keep = current(roots)?.filter(|c| !drop && disk::now() < c.expires && c.whole(roots));
    if keep.is_none() && there(&dir.join(CURRENT))? {
        disk::remove(&dir.join(CURRENT))?;
    }
    for (i, v) in roots.there() {
        let dir = v.join(UNDO_DIR);
        let ids = disk::names(&dir).or_else(|e| if i == 0 { Err(e) } else { Ok(Vec::new()) })?;
        for id in ids.iter().filter_map(|n| Token::new(n)) {
            if keep.as_ref().is_none_or(|k| k.id != id) && !left.contains(&id) {
                slot::primarys(i, slot::toss_snapshot(roots, i, v, &id))?;
            }
        }
    }
    if drop {
        disk::remove(&dir.join(DROP))?;
    }
    for f in [CURRENT, DROP] {
        let _ = fs::remove_file(dir.join(format!("{f}.tmp")));
    }
    for (_, v) in roots.there() {
        let _ = fs::remove_dir(v.join(UNDO_DIR));
    }
    Ok(())
}

/// What undoing does about the learning of `stash`, asked with the engine closed.
pub(crate) fn learning(roots: &Roots, stash: Option<&str>) -> LearningUndo {
    let Some(stash) = stash else { return LearningUndo::None };
    let engine = &roots.root(RootId::Engine).path;
    let copies = engine.join(backups::DIR);
    let merged = match copies.join(backups::BEFORE_RESTORE).is_file() {
        true => fs::read(copies.join(backups::BEFORE_RESTORE_STASHES)).map(|b| backups::parse_stashes(&b)),
        false => Ok(Vec::new()),
    }
    .unwrap_or_default();
    // before its directory is looked for: killed as it merged, a stash may be merged and still there
    match stash.parse::<i64>() {
        Ok(s) if merged == [s] => LearningUndo::Latest,
        Ok(s) if !merged.contains(&s) && engine.join(restore_stash::DIR).join(stash).is_dir() => LearningUndo::Pending,
        _ => LearningUndo::NotUndone,
    }
}

/// The last restore's undo, if it can be undone; a snapshot expired is let go of here. None while a restore is
/// committed and not done.
pub fn undo_info(roots: &Roots) -> Option<UndoInfo> {
    if !there(&roots.primary().join(UNDO_DIR)).ok()? {
        return None;
    }
    let held = lock(roots, None).ok()?;
    let _ = slot::clean(roots, &By::Anyone, &held);
    let info = match slot::committed(roots) {
        Ok(None) => current(roots).ok().flatten().map(|c| UndoInfo {
            time: c.time,
            expires: c.expires,
            learning: learning(roots, c.stash.as_deref()),
            unavailable: c.unavailable(roots).is_some(),
        }),
        _ => None,
    };
    drop(held);
    disk::sweep(roots);
    info
}

/// The last restore undone, by the same slot, probes, commit and journal; nothing copied, and not itself to be undone.
/// `NothingToUndo` where there is none.
pub fn undo(roots: &Roots, owner: &Token, launch: &Token, local: &LocalState) -> Result<Pending, Refusal> {
    let held = lock(roots, None).map_err(refusal)?;
    let done = undo_held(roots, owner, launch, local, &held);
    if done.is_err() {
        let _ = slot::clean(roots, &By::Owner(owner), &held);
    }
    drop(held);
    disk::sweep(roots);
    done
}

fn undo_held(
    roots: &Roots,
    owner: &Token,
    launch: &Token,
    local: &LocalState,
    held: &Lock,
) -> Result<Pending, Refusal> {
    slot::open(roots, owner, launch, held)?;
    let Some(c) = current(roots).map_err(refusal)? else { return Err(Refusal::NothingToUndo) };
    if let Some(item) = c.unavailable(roots) {
        return Err(Refusal::Unavailable { item });
    }
    let mut steps = Vec::new();
    let mut all = c.steps;
    dictionary_names(roots, &mut all).map_err(refusal)?;
    database_journals(&mut all);
    // what the restore put in a directory made over the phone's file goes with the directory
    let back: Vec<_> = all.iter().filter(|s| s.src.is_some()).filter_map(|s| Some(roots.at(&s.dst).ok()?.1)).collect();
    all.retain(|s| s.src.is_some() || !back.iter().any(|at| within(roots, s, at)));
    for s in all {
        let (_, at) = roots.at(&s.dst).map_err(|_| Refusal::BadPath)?;
        if s.src.is_some() || there(&at).map_err(refusal)? {
            steps.push(s);
        }
    }
    let mut platform = c.platform;
    if learning(roots, c.stash.as_deref()) == LearningUndo::Latest {
        platform.push(LEARNING_REVERT.to_owned());
    }
    let before = roots.primary().join(UNDO_DIR).join(c.id.as_str()).join(BEFORE);
    let before = LocalState::read(&before).map_err(refusal)?;
    let j = Journal { undo_of: Some(c.id), steps, platform, stash: c.stash, made: c.made };
    j.write(roots, owner, &before, local).map_err(refusal)?;
    commit_held(roots, owner, held)
}

/// The clipboard or the learning cleared: no undo brings it back. The whole snapshot let go of, once nothing is
/// committed.
pub fn drop_undo(roots: &Roots) -> io::Result<()> {
    let dir = roots.primary().join(UNDO_DIR);
    if !there(&dir)? && slot::committed(roots)?.is_none() {
        return Ok(());
    }
    let held = lock(roots, None)?;
    if slot::committed(roots)?.is_some() {
        disk::mkdirs(&dir)?;
        disk::put(&dir.join(DROP), b"")?;
    } else {
        disk::remove(&dir.join(CURRENT))?;
    }
    let cleaned = slot::clean(roots, &By::Anyone, &held);
    drop(held);
    disk::sweep(roots);
    cleaned
}
