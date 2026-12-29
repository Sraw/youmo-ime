//! A restore's second and third parts. `prepare` lists every step in a journal, nothing of the phone's touched; one
//! rename commits it; from there it goes forward, by whoever comes next if its process dies, or where it
//! cannot be done and the user gives it up, back. A step is a rename
//! or two within its volume, and what is where tells how far it got, so each can be done again.

use crate::data::InputMethods;
use crate::disk::{self, Lock, lock, refusal, rename, there};
use crate::inspect::{INSPECTED, RESTORE_DIR, Roots, STAGING, Token};
use crate::slot::{self, By, JOURNAL_COPY, Place, STEPS, Stage, UNDO, blocked, token_dir, way};
use crate::snapshot::{self, LearningUndo, Snapshot, UNDO_DIR};
use crate::{Refusal, RootId, valid_id};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::Duration;
use youmo_engine::learn::backup::restore_stash;
use youmo_settings::schema::theme_version;

const JOURNAL: &str = "journal.json";
const TEXTS: &str = "platform.json";
const SETTINGS_JSON: &str = "settings.json";
/// Android's databases, by its name for their directory.
const DATABASES: &str = "databases";
/// What SQLite keeps beside one, by the end of its name.
const JOURNALS: [&str; 3] = ["-journal", "-wal", "-shm"];
const FAILS: &str = "fails.json";
/// A platform's step not told done; the learning's once handed out, and once told failed.
const TODO: &str = "todo";
const ASKED: &str = "asked";
const FAILED: &str = "failed";
const DICTIONARIES: &str = "pinyin/dictionaries";
/// The App's starts a restore is not done in before it can be given up: one may be a card out or a disk full once.
const GIVE_UP: u64 = 3;
/// Under `undo/`: the settings and the input methods as they were.
pub const BEFORE: &str = "settings-before.json";
/// The same again, beside the journal's copy.
const BEFORE_COPY: &str = "settings-before-copy.json";

/// The platform's own steps, by name.
pub const SETTINGS: &str = "settings";
pub const INPUT_METHODS: &str = "input-methods";
/// The engine's 退回恢复前 (`BackupOp::Revert`).
pub const LEARNING_REVERT: &str = "learning";

#[cfg(test)]
mod tests;

/// The keyboard opens without waiting longer.
pub(crate) const KEYBOARD_WAIT: Duration = Duration::from_secs(2);

/// One thing put in its place, or with no `src` taken away; what was there is kept for the undo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step {
    /// under the `<token>/` of the place's volume
    pub src: Option<String>,
    pub dst: Place,
}

impl Step {
    pub(crate) fn json(&self) -> Value {
        json!({"src": self.src, "dst": self.dst.json()})
    }

    pub(crate) fn parse(v: &Value) -> Option<Step> {
        Some(Step { src: v["src"].as_str().map(str::to_owned), dst: Place::parse(&v["dst"])? })
    }
}

/// The phone's settings and input methods, in the shape of a backup's settings.json and input-methods.json. An undo
/// hands the settings back as they are here: each theme as this phone writes it (`我的#dark`), not as a backup does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LocalState {
    pub settings_json: String,
    pub input_methods_json: String,
}

impl LocalState {
    fn json(&self) -> String {
        json!({SETTINGS: self.settings_json, INPUT_METHODS: self.input_methods_json}).to_string()
    }

    pub(crate) fn read(p: &Path) -> io::Result<LocalState> {
        let v: Value = serde_json::from_slice(&fs::read(p)?).map_err(|_| io::ErrorKind::InvalidData)?;
        let text = |k: &str| v[k].as_str().unwrap_or_default().to_owned();
        Ok(LocalState { settings_json: text(SETTINGS), input_methods_json: text(INPUT_METHODS) })
    }
}

/// Why a committed restore is not done.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    /// the item's volume is not there, or is another card
    Unavailable {
        item: String,
    },
    NoRoom,
    Other,
}

impl Reason {
    fn of(e: &io::Error) -> Reason {
        if disk::full(e) { Reason::NoRoom } else { Reason::Other }
    }
}

/// What a committed restore leaves to the platform.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pending {
    /// the platform's steps not done yet: each written whole, then told by `platform_step_done`
    pub steps: Vec<String>,
    /// which restore's or undo's steps, done or taken back: told with each, so that one a process held on to is not
    /// taken for a later one's
    pub turn: String,
    /// what to write, where its step is one of `steps`
    pub settings_json: Option<String>,
    pub input_methods_json: Option<String>,
    /// committed and not done
    pub still_pending: bool,
    /// the last failure; None where only the platform's steps are left
    pub reason: Option<Reason>,
    /// the phone's files were changed
    pub did_steps: bool,
    /// the App's starts it was not done in
    pub fails: u64,
    /// `abandon` may be called
    pub can_abandon: bool,
    /// given up, and not all back yet
    pub abandoning: bool,
    /// given up: what stays as restored, its volume not there (taken back once it is) or what it was lost; a platform's
    /// step by its name
    pub not_back: Vec<String>,
    /// its journal does not read: given up, the phone stays as it is
    pub unreadable: bool,
    /// given up so, where the user's old files now are (`kept_aside`)
    pub kept: Vec<PathBuf>,
}

/// Who recovers.
pub enum Role {
    /// `launch`: the App process's own random name, another each time it starts
    App {
        launch: Token,
    },
    Keyboard,
}

pub(crate) struct Journal {
    /// the snapshot an undo takes back
    pub undo_of: Option<Token>,
    /// each `src` under its volume's directory
    pub steps: Vec<Step>,
    pub platform: Vec<String>,
    /// the stash the restore leaves the engine, or the undone restore left it
    pub stash: Option<String>,
    /// the directories not there before the restore
    pub made: Vec<Place>,
}

/// How far a step got, the end of its mark's name: a rename, so a full disk still notes it. What is where does not
/// tell a file put in its place from the phone's own with the staged one lost.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    Todo,
    /// something was in the place: the phone's, kept for the undo
    Over,
    /// and is out of it
    Out,
    New,
    DidOver,
    DidNew,
    /// taken back, what it had put there deleted by the user
    Gone,
}

impl Mark {
    const ALL: [(Mark, &str); 7] = [
        (Mark::Todo, ""),
        (Mark::Over, ".over"),
        (Mark::Out, ".out"),
        (Mark::New, ".new"),
        (Mark::DidOver, ".over-did"),
        (Mark::DidNew, ".new-did"),
        (Mark::Gone, ".gone"),
    ];

    fn over(self) -> bool {
        matches!(self, Mark::Over | Mark::Out | Mark::DidOver)
    }

    /// Put in its place, once noted.
    fn did(self) -> Mark {
        if self.over() { Mark::DidOver } else { Mark::DidNew }
    }
}

/// Each step's mark; one not found is `Todo`'s.
fn marks(dir: &Path, steps: usize) -> io::Result<Vec<Mark>> {
    let names: BTreeSet<String> = disk::names(&dir.join(STEPS))?.into_iter().collect();
    let mark = |i| Mark::ALL.iter().find(|(_, end)| names.contains(&format!("{i}{end}"))).map_or(Mark::Todo, |m| m.0);
    Ok((0..steps).map(mark).collect())
}

pub(crate) fn texts(list: &Value) -> Vec<String> {
    list.as_array().into_iter().flatten().filter_map(|v| v.as_str().map(str::to_owned)).collect()
}

pub(crate) fn places(list: &Value) -> Option<Vec<Place>> {
    list.as_array()?.iter().map(Place::parse).collect()
}

pub(crate) fn steps_of(list: &Value) -> Option<Vec<Step>> {
    list.as_array()?.iter().map(Step::parse).collect()
}

impl Journal {
    fn json(&self) -> String {
        let steps: Vec<Value> = self.steps.iter().map(Step::json).collect();
        let made: Vec<Value> = self.made.iter().map(Place::json).collect();
        let undo_of = self.undo_of.as_ref().map(Token::as_str);
        json!({
            "v": 1,
            "undo_of": undo_of,
            "steps": steps,
            "platform": self.platform,
            "stash": self.stash,
            "made": made,
        })
        .to_string()
    }

    /// `InvalidData` where neither it nor its copy reads.
    fn read(dir: &Path, file: &str) -> io::Result<Journal> {
        match Journal::parse(&fs::read(dir.join(file))?) {
            Err(e) => disk::get(&dir.join(JOURNAL_COPY))?.map_or(Err(e), |b| Journal::parse(&b)),
            ok => ok,
        }
    }

    fn parse(bytes: &[u8]) -> io::Result<Journal> {
        let v: Value = serde_json::from_slice(bytes).map_err(|_| io::ErrorKind::InvalidData)?;
        let parsed = || {
            let j = Journal {
                undo_of: v["undo_of"].as_str().and_then(Token::new),
                steps: steps_of(&v["steps"])?,
                platform: texts(&v["platform"]),
                stash: v["stash"].as_str().map(str::to_owned),
                made: places(&v["made"])?,
            };
            // the stash is a restore's last step
            (j.undo_of.is_some() || j.stash.is_none() || !j.steps.is_empty()).then_some(j)
        };
        parsed().filter(|_| v["v"] == 1).ok_or_else(|| io::ErrorKind::InvalidData.into())
    }

    /// The journal and all it needs under the primary's `<token>/`. The platform's steps are files renamed as each is
    /// done: a full disk still says so.
    pub fn write(&self, roots: &Roots, token: &Token, new: &LocalState, local: &LocalState) -> io::Result<()> {
        let dir = token_dir(roots.primary(), token);
        disk::put(&dir.join(TEXTS), new.json().as_bytes())?;
        disk::put(&dir.join(UNDO).join(BEFORE), local.json().as_bytes())?;
        disk::put(&dir.join(BEFORE_COPY), local.json().as_bytes())?;
        // the learning's for a restore given up
        for p in self.platform.iter().map(String::as_str).chain(self.stash.as_ref().map(|_| LEARNING_REVERT)) {
            disk::put(&dir.join(format!("{p}.todo")), b"")?;
        }
        let steps = dir.join(STEPS);
        disk::mkdirs(&steps)?;
        for i in 0..self.steps.len() {
            disk::make(&steps.join(i.to_string()))?;
        }
        disk::sync_dir(Some(&steps));
        disk::put(&dir.join(JOURNAL_COPY), self.json().as_bytes())?;
        disk::put(&dir.join(JOURNAL), self.json().as_bytes())
    }

    /// The step that hands the engine the restore's learning, the last.
    fn stash_step(&self) -> Option<usize> {
        (self.undo_of.is_none() && self.stash.is_some()).then(|| self.steps.len() - 1)
    }
}

/// Whether `s` goes somewhere under `dir`.
pub(crate) fn within(roots: &Roots, s: &Step, dir: &Path) -> bool {
    roots.at(&s.dst).is_ok_and(|(_, at)| at != dir && at.starts_with(dir))
}

/// A restore's steps, the platform's, and the places no step takes away.
type Inspected = (Vec<Step>, Vec<String>, Vec<Place>);

/// What `inspect` found, held against the staging: a file gone is never taken for one the backup lacks.
fn inspected(roots: &Roots, token: &Token) -> Result<Inspected, Refusal> {
    let corrupt = || Refusal::ReadAgain;
    if !slot::owned(roots, token).map_err(refusal)? {
        return Err(corrupt());
    }
    let bytes = disk::get(&token_dir(roots.primary(), token).join(INSPECTED)).map_err(refusal)?.ok_or_else(corrupt)?;
    let v: Value = serde_json::from_slice(&bytes).map_err(|_| corrupt())?;
    for (item, entries) in v["items"].as_object().into_iter().flatten() {
        for (name, len) in entries.as_object().into_iter().flatten() {
            let there = roots.there().any(|(_, r)| {
                fs::symlink_metadata(token_dir(r, token).join(STAGING).join(name))
                    .is_ok_and(|m| if name.ends_with('/') { m.is_dir() } else { m.is_file() && *len == m.len() })
            });
            if !there {
                // staged on the volume since taken out
                let out = roots.volumes().iter().any(Option::is_none);
                let item = item.clone();
                return Err(if out { Refusal::Unavailable { item } } else { Refusal::ReadAgain });
            }
        }
    }
    let steps = if v["steps"].is_null() { Vec::new() } else { steps_of(&v["steps"]).ok_or_else(corrupt)? };
    let kept = if v["kept"].is_null() { Vec::new() } else { places(&v["kept"]).ok_or_else(corrupt)? };
    Ok((steps, texts(&v["platform"]), kept))
}

/// A staged theme the platform cannot open, left out before `prepare`; with it the settings that choose it
/// (`user:<id>`), unless the phone has one of its name. Those settings' keys.
pub fn leave_theme(roots: &Roots, owner: &Token, id: &str) -> Result<Vec<String>, Refusal> {
    if !valid_id(id) || !slot::owned(roots, owner).map_err(refusal)? {
        return Err(Refusal::ReadAgain);
    }
    let dir = token_dir(roots.primary(), owner);
    let bytes = disk::get(&dir.join(INSPECTED)).map_err(refusal)?.ok_or(Refusal::ReadAgain)?;
    let mut v: Value = serde_json::from_slice(&bytes).map_err(|_| Refusal::ReadAgain)?;
    let src = format!("{STAGING}/themes/{id}");
    if let Some(items) = v["items"].as_object_mut() {
        items.remove(&format!("themes/{id}/"));
    }
    let of = |s: &Value| Step::parse(s).filter(|s| s.src.as_deref() == Some(&*src));
    let dst = v["steps"].as_array().and_then(|s| s.iter().find_map(of)).map(|s| s.dst);
    let mut left = Vec::new();
    if let Some((_, at)) = dst.and_then(|d| roots.at(&d).ok())
        && !there(&at).map_err(refusal)?
        && let Some(listed) = v["items"].get_mut(SETTINGS_JSON)
    {
        left = unchosen(&dir, &format!("user:{}", at.file_name().unwrap_or_default().to_string_lossy()), listed)?;
    }
    if let Some(steps) = v["steps"].as_array_mut() {
        steps.retain(|s| of(s).is_none());
    }
    disk::put(&dir.join(INSPECTED), v.to_string().as_bytes()).map_err(refusal)?;
    let volume = roots.volumes()[roots.root(RootId::Themes).volume as usize].as_deref();
    match volume.map(|v| fs::remove_dir_all(token_dir(v, owner).join(src))) {
        Some(Err(e)) if e.kind() != io::ErrorKind::NotFound => Err(refusal(e)),
        _ => Ok(left),
    }
}

/// The staged settings without those whose theme is `theme`, `listed` their file's new length; their keys.
fn unchosen(dir: &Path, theme: &str, listed: &mut Value) -> Result<Vec<String>, Refusal> {
    let at = dir.join(STAGING).join(SETTINGS_JSON);
    let Some(bytes) = disk::get(&at).map_err(refusal)? else { return Ok(Vec::new()) };
    let mut v: Value = serde_json::from_slice(&bytes).map_err(|_| Refusal::ReadAgain)?;
    let Some(values) = v["values"].as_object_mut() else { return Ok(Vec::new()) };
    let chosen = |k: &str, v: &Value| k.ends_with("_theme") && v.as_str().is_some_and(|t| theme_version(t).0 == theme);
    let left: Vec<String> = values.iter().filter(|(k, v)| chosen(k, v)).map(|(k, _)| k.clone()).collect();
    if !left.is_empty() {
        values.retain(|k, _| !left.iter().any(|l| k == l || k.strip_suffix("_kept") == Some(l)));
        let json = format!("{v}\n");
        disk::put(&at, json.as_bytes()).map_err(refusal)?;
        listed[SETTINGS_JSON] = json.len().into();
    }
    Ok(left)
}

/// The stash's name: the time, past every one waiting, so they merge in the order they were left.
fn stash_name(roots: &Roots) -> io::Result<String> {
    let waiting = disk::names(&roots.root(RootId::Engine).path.join(restore_stash::DIR))?;
    let last = waiting.iter().filter_map(|n| n.parse::<u64>().ok()).max().unwrap_or(0);
    Ok(disk::now().max(last.saturating_add(1)).to_string())
}

/// The directories on the way to `dst` not there yet, its root among them.
fn missing(roots: &Roots, dst: &Place, made: &mut Vec<Place>) -> Result<(), Refusal> {
    let mut rel = dst.rel.as_str();
    while !rel.is_empty() {
        rel = rel.rsplit_once('/').map_or("", |(up, _)| up);
        let up = Place { root: dst.root.clone(), rel: rel.to_owned() };
        let (_, at) = roots.at(&up).map_err(|_| Refusal::BadPath)?;
        if there(&at).map_err(refusal)? {
            break;
        }
        if !made.contains(&up) {
            made.push(up);
        }
    }
    Ok(())
}

/// The dictionary `file` is of, whichever of its names it has.
fn dictionary(file: &str) -> Option<&str> {
    let on = file.strip_suffix(".disable").unwrap_or(file);
    on.strip_suffix(".txt.gz").or_else(|| on.strip_suffix(".txt"))
}

/// Adds the taking away of each stepped-on dictionary's other files: Android gzips a text one and turns one off by
/// renaming it, so the phone's and the restore's may be apart by name and still the same dictionary.
pub(crate) fn dictionary_names(roots: &Roots, steps: &mut Vec<Step>) -> io::Result<()> {
    let dir = roots.root(RootId::HostData).path.join(DICTIONARIES);
    let ats: BTreeSet<PathBuf> = steps.iter().filter_map(|s| Some(roots.at(&s.dst).ok()?.1)).collect();
    let stepped = ats.iter().filter(|p| p.parent() == Some(&dir)).filter_map(|p| dictionary(p.file_name()?.to_str()?));
    let stepped: BTreeSet<&str> = stepped.collect();
    if stepped.is_empty() {
        return Ok(());
    }
    for f in disk::names(&dir)? {
        if dictionary(&f).is_some_and(|n| stepped.contains(n)) && !ats.contains(&dir.join(&f)) {
            steps.push(Step { src: None, dst: Place::of(RootId::HostData, &format!("{DICTIONARIES}/{f}")) });
        }
    }
    Ok(())
}

/// Adds the taking away of the journals beside each of Android's databases stepped on: those of one database played
/// over another damage it.
pub(crate) fn database_journals(steps: &mut Vec<Step>) {
    let beside = |s: &Step| JOURNALS.map(|j| Place { rel: format!("{}{j}", s.dst.rel), ..s.dst.clone() });
    let all: Vec<Place> = steps.iter().filter(|s| s.dst.root == DATABASES).flat_map(beside).collect();
    for dst in all {
        if !steps.iter().any(|s| s.dst == dst) {
            steps.push(Step { src: None, dst });
        }
    }
}

/// Adds, before them all, the taking away of each file where a step needs a directory.
fn files_in_the_way(roots: &Roots, steps: &mut Vec<Step>) -> Result<(), Refusal> {
    let mut files: Vec<(PathBuf, Step)> = Vec::new();
    for s in steps.iter().filter(|s| s.src.is_some()) {
        let (root, _) = roots.at(&s.dst).map_err(|_| Refusal::BadPath)?;
        if let Some(rel) = way(&root.path, &s.dst.rel).ok_or(Refusal::BadPath)? {
            let at = root.path.join(&rel);
            if !files.iter().any(|(f, _)| *f == at) {
                files.push((at, Step { src: None, dst: Place { rel, ..s.dst.clone() } }));
            }
        }
    }
    steps.retain(|s| s.src.is_some() || roots.at(&s.dst).map_or(true, |(_, at)| !files.iter().any(|(f, _)| *f == at)));
    steps.splice(0..0, files.into_iter().map(|(_, s)| s));
    Ok(())
}

/// Whether `s`'s way is clear, or only of a file that a step of `steps` takes away.
fn clear(roots: &Roots, s: &Step, steps: &[Step]) -> bool {
    let Ok((root, _)) = roots.at(&s.dst) else { return false };
    let goes = |f: &Path| steps.iter().any(|s| s.src.is_none() && roots.at(&s.dst).is_ok_and(|(_, at)| at == f));
    way(&root.path, &s.dst.rel).is_some_and(|file| file.is_none_or(|f| goes(&root.path.join(f))))
}

/// A restore's second part, nothing of the phone's touched: each step, the stash and what the platform writes made
/// ready under `<token>/` and listed in its journal, all of it on disk. The learning under `staging/words/` is the
/// stash. `local`: the phone's now, for the undo; `extra`: Android's steps by its old rules, those that take away what
/// the backup has and `inspect` skipped left out. Refused, here or by `commit`, the staging stays until the caller's
/// `discard`.
pub fn prepare(roots: &Roots, owner: &Token, local: &LocalState, extra: Vec<Step>) -> Result<(), Refusal> {
    let (steps, platform, kept) = inspected(roots, owner)?;
    let mut steps: Vec<Step> = steps.into_iter().chain(extra).collect();
    let kept: Vec<PathBuf> = kept.iter().filter_map(|p| roots.at(p).ok()).map(|(_, at)| at).collect();
    let on_kept = |s: &Step| roots.at(&s.dst).is_ok_and(|(_, at)| kept.iter().any(|k| at.starts_with(k)));
    let over_kept = |s: &Step| roots.at(&s.dst).is_ok_and(|(_, at)| kept.iter().any(|k| k.starts_with(&at)));
    steps.retain(|s| s.src.is_some() || !on_kept(s));
    // the skipped one's place, or a directory it is in
    if steps.iter().any(over_kept) {
        return Err(Refusal::BadPath);
    }
    dictionary_names(roots, &mut steps).map_err(refusal)?;
    let engine = roots.root(RootId::Engine);
    let words = format!("{STAGING}/words");
    let mut stash = None;
    if let Some(v) = roots.volumes()[engine.volume as usize].as_deref()
        && !disk::names(&token_dir(v, owner).join(&words)).map_err(refusal)?.is_empty()
    {
        let name = stash_name(roots).map_err(refusal)?;
        // last: the rest is done once the engine may merge it, so giving up a restore takes no learning back
        steps
            .push(Step { src: Some(words), dst: Place::of(RootId::Engine, &format!("{}/{name}", restore_stash::DIR)) });
        stash = Some(name);
    }
    files_in_the_way(roots, &mut steps)?;
    let (mut kept, mut made, mut dsts) = (Vec::new(), Vec::new(), Vec::new());
    let mut staged = BTreeSet::new();
    for mut s in steps.clone() {
        let (root, at) = roots.at(&s.dst).map_err(|_| Refusal::BadPath)?;
        if s.dst.rel.is_empty() || s.dst.rel.starts_with('/') || !clear(roots, &s, &steps) {
            return Err(Refusal::BadPath);
        }
        match &mut s.src {
            Some(src) => {
                let i = root.volume as usize;
                let Some(v) = roots.volumes()[i].as_deref().filter(|_| slot::opened(roots, owner, i)) else {
                    return Err(Refusal::Unavailable { item: s.dst.label() });
                };
                if src.starts_with('/') || blocked(&token_dir(v, owner), src) {
                    return Err(Refusal::BadPath);
                }
                *src = format!("{RESTORE_DIR}/{}/{src}", owner.as_str());
                let at = v.join(&*src);
                disk::under(&at, &mut staged).map_err(refusal)?;
                staged.extend(disk::up_to(v, &at).skip(1));
                missing(roots, &s.dst, &mut made)?;
            }
            None if !there(&at).map_err(refusal)? => continue,
            None => {}
        }
        // a file a step needs a directory in place of: gone before that one
        if s.src.is_some() || at.is_dir() || !steps.iter().any(|o| within(roots, o, &at)) {
            dsts.push(at);
        }
        kept.push(s);
    }
    // a step within another's place could not be told done from not
    dsts.sort();
    if dsts.windows(2).any(|w| w[1].starts_with(&w[0])) {
        return Err(Refusal::BadPath);
    }
    disk::sync_all(&staged).map_err(refusal)?;
    let dir = token_dir(roots.primary(), owner);
    let staged = |name: &str| match platform.iter().any(|p| p == name) {
        true => fs::read_to_string(dir.join(STAGING).join(format!("{name}.json"))).map_err(refusal),
        false => Ok(String::new()),
    };
    let mut new = LocalState { settings_json: staged(SETTINGS)?, input_methods_json: staged(INPUT_METHODS)? };
    if !new.input_methods_json.is_empty() {
        let read = |s: &str| InputMethods::read(s.as_bytes());
        let backup = read(&new.input_methods_json).map_err(|_| Refusal::ReadAgain)?;
        // the phone's not read: its own would be lost
        let phone = read(&local.input_methods_json).map_err(|_| Refusal::Io)?;
        new.input_methods_json = backup.merged(phone).json();
    }
    let j = Journal { undo_of: None, steps: kept, platform, stash, made };
    let _held = lock(roots, None).map_err(refusal)?;
    // committed since by another call, it would be a done restore's journal and settings written over
    if slot::committed(roots).map_err(refusal)?.is_some() {
        return Err(Refusal::Busy);
    }
    if !slot::owned(roots, owner).map_err(refusal)? {
        return Err(Refusal::ReadAgain);
    }
    j.write(roots, owner, &new, local).map_err(refusal)
}

/// The commit, every step's directories probed right before it, then the steps. Refused, nothing of the phone's is
/// changed; committed, it is done or `recover` does the rest.
pub fn commit(roots: &Roots, owner: &Token) -> Result<Pending, Refusal> {
    let held = lock(roots, None).map_err(refusal)?;
    let done = inspected(roots, owner).and_then(|_| commit_held(roots, owner, &held));
    drop(held);
    disk::sweep(roots);
    done
}

pub(crate) fn commit_held(roots: &Roots, token: &Token, held: &Lock) -> Result<Pending, Refusal> {
    if slot::committed(roots).map_err(refusal)?.is_some() {
        return Err(Refusal::Busy);
    }
    let dir = token_dir(roots.primary(), token);
    if !there(&dir.join(JOURNAL)).map_err(refusal)? {
        return Err(Refusal::ReadAgain);
    }
    let j = Journal::read(&dir, JOURNAL).map_err(refusal)?;
    let mut places: Vec<(Place, bool)> = Vec::new();
    let mut used = BTreeSet::new();
    for s in &j.steps {
        let item = || s.dst.label();
        let root = roots.named(&s.dst.root).ok_or(Refusal::BadPath)?;
        let Some(v) = roots.volumes()[root.volume as usize].as_deref() else {
            return Err(Refusal::Unavailable { item: item() });
        };
        if !clear(roots, s, &j.steps) {
            return Err(Refusal::BadPath);
        }
        if !slot::opened(roots, token, root.volume as usize) {
            return Err(Refusal::Unavailable { item: item() });
        }
        let src = s.src.as_ref().map_or(Ok(true), |src| there(&v.join(src))).map_err(refusal)?;
        if !src || !token_dir(v, token).join(UNDO).is_dir() {
            return Err(Refusal::ReadAgain);
        }
        used.insert(v);
        let up = s.dst.rel.rsplit_once('/').map_or("", |(up, _)| up);
        let up = Place { root: s.dst.root.clone(), rel: up.to_owned() };
        let src = s.src.as_ref().is_some_and(|src| v.join(src).is_dir());
        let dir = src || roots.at(&s.dst).is_ok_and(|(_, at)| at.is_dir());
        match places.iter_mut().find(|(p, _)| *p == up) {
            Some((_, dirs)) => *dirs |= dir,
            None => places.push((up, dir)),
        }
    }
    for v in used {
        let undo = token_dir(v, token).join(UNDO);
        disk::up_to(v, &undo).for_each(|d| disk::sync_dir(Some(&d)));
    }
    slot::probe(roots, token, &places, held)?;
    rename(&dir.join(JOURNAL), &dir.join(Stage::Committed.file())).map_err(refusal)?;
    disk::sync_dir(Some(&dir));
    Ok(settle(roots, None, held))
}

/// The committed restore, if any, taken as far as it goes; done, what is no restore's any more let go of.
/// `launch`: the App's as it recovers, its start counted where this one does not do it.
fn settle(roots: &Roots, launch: Option<&Token>, held: &Lock) -> Pending {
    let mut out = Pending::default();
    let run = slot::committed(roots).and_then(|c| {
        let Some((token, stage)) = c else { return Ok(()) };
        out.still_pending = true;
        out.turn = turn(&token, stage);
        let dir = token_dir(roots.primary(), &token);
        let journal = Journal::read(&dir, stage.file()).inspect_err(|e| out.unreadable = unreadable(e))?;
        let marks = marks(&dir, journal.steps.len())?;
        let mut run =
            Run { roots, token: &token, dir, journal, marks, synced: false, moved: BTreeSet::new(), out: &mut out };
        if run.go(stage)? {
            out.still_pending = false;
            let _ = slot::clean(roots, &By::Anyone, held);
        }
        Ok(())
    });
    if let Err(e) = run {
        out.still_pending = true;
        out.reason.get_or_insert(Reason::of(&e));
    }
    if out.still_pending
        && let Ok(Some((token, stage))) = slot::committed(roots)
    {
        tally(roots, &token, stage, launch, &mut out);
    }
    out
}

fn unreadable(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::InvalidData
}

/// How often a restore was not done, and why the platform last could not.
#[derive(Default)]
struct Fails {
    count: u64,
    launch: String,
    no_room: Option<bool>,
}

impl Fails {
    fn read(dir: &Path) -> Fails {
        let v: Value = disk::get(&dir.join(FAILS))
            .ok()
            .flatten()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Fails {
            count: v["count"].as_u64().unwrap_or(0),
            launch: v["launch"].as_str().unwrap_or_default().to_owned(),
            no_room: v["no_room"].as_bool(),
        }
    }

    /// Not written, most likely the disk full: it can be given up now.
    fn write(&mut self, dir: &Path) {
        let v = json!({"count": self.count, "launch": self.launch, "no_room": self.no_room});
        if let Err(e) = disk::put(&dir.join(FAILS), v.to_string().as_bytes()) {
            (self.count, self.no_room) = (self.count.max(GIVE_UP), Some(disk::full(&e)));
        }
    }
}

fn tally(roots: &Roots, token: &Token, stage: Stage, launch: Option<&Token>, out: &mut Pending) {
    let dir = token_dir(roots.primary(), token);
    let mut f = Fails::read(&dir);
    out.abandoning = stage.back();
    if let Some(l) = launch.filter(|l| (!out.abandoning || out.unreadable) && f.launch != l.as_str()) {
        f.count += 1;
        f.launch = l.as_str().to_owned();
    }
    if launch.is_some() || out.abandoning {
        f.write(&dir);
    }
    out.fails = f.count;
    out.can_abandon = f.count >= GIVE_UP && (out.unreadable || can_go_back(roots, token, stage));
    if out.reason.is_none() && !out.steps.is_empty() {
        out.reason = f.no_room.map(|full| if full { Reason::NoRoom } else { Reason::Other });
    }
}

/// Whether the phone's own is still where the steps left it, not yet the snapshot or let go of. The learning an undo
/// took back does not come again.
fn can_go_back(roots: &Roots, token: &Token, stage: Stage) -> bool {
    let dir = token_dir(roots.primary(), token);
    let Ok(j) = Journal::read(&dir, stage.file()) else { return false };
    match (stage, &j.undo_of) {
        (Stage::Committed, None) => true,
        (Stage::Committed, Some(_)) => {
            let at = |state: &str| there(&dir.join(format!("{LEARNING_REVERT}.{state}"))).unwrap_or(true);
            let failed = || !at(FAILED) || snapshot::learning(roots, j.stash.as_deref()) == LearningUndo::Latest;
            !j.platform.iter().any(|p| p == LEARNING_REVERT) || (!at(ASKED) && !at("did") && failed())
        }
        (Stage::Done, None) => snapshot::current(roots).is_ok_and(|c| c.is_none_or(|c| c.id != *token)),
        _ => false,
    }
}

struct Run<'a> {
    roots: &'a Roots,
    token: &'a Token,
    /// the primary's `<token>/`
    dir: PathBuf,
    journal: Journal,
    marks: Vec<Mark>,
    /// the marks `ahead` made are on disk
    synced: bool,
    /// what it moved out of the way
    moved: BTreeSet<usize>,
    out: &'a mut Pending,
}

impl<'a> Run<'a> {
    /// Whether the restore is done, its `<token>/` let go of.
    fn go(&mut self, stage: Stage) -> io::Result<bool> {
        if stage.back() {
            return self.go_back(stage);
        }
        if stage == Stage::Committed {
            let stash = self.journal.stash_step();
            self.forward(0..stash.unwrap_or(self.journal.steps.len()));
            self.ask_platform(self.journal.platform.clone(), false)?;
            if let Some(i) = stash.filter(|_| self.all_done()) {
                self.forward(i..i + 1);
            }
            if !self.all_done() {
                return Ok(false);
            }
            self.to(Stage::Committed, Stage::Done)?;
        }
        let kept = match self.journal.undo_of.clone() {
            None => self.keep()?,
            Some(id) => {
                self.take_made();
                snapshot::spend(self.roots, &id)?;
                true
            }
        };
        if kept {
            slot::let_go(self.roots, self.token)?;
        }
        Ok(kept)
    }

    fn all_done(&self) -> bool {
        self.out.reason.is_none() && self.out.steps.is_empty()
    }

    /// The steps taken back, the last first, and the platform's written as before. What is on a volume not there
    /// waits for it, out of other restores' way. No snapshot is made, and the last one stays.
    fn go_back(&mut self, stage: Stage) -> io::Result<bool> {
        if stage != Stage::RolledBack {
            let mut left = false;
            let restore = self.journal.undo_of.is_none();
            if restore {
                // moved out by a finish the user gave up
                for (_, v) in self.roots.there() {
                    let (from, to) = (v.join(UNDO_DIR).join(self.token.as_str()), token_dir(v, self.token).join(UNDO));
                    if there(&from)? && !there(&to)? {
                        disk::mkdirs(&token_dir(v, self.token))?;
                        rename(&from, &to)?;
                    }
                }
            }
            for i in 0..self.journal.steps.len() {
                self.renamed_dictionary(i)?;
                self.journals_since(i)?;
            }
            // another volume's: their marks once it has them on disk, all together
            let (mut marks, mut dirs) = (Vec::new(), BTreeSet::new());
            for i in (0..self.journal.steps.len()).rev() {
                let mut did = false;
                let back = match self.place(&self.journal.steps[i]) {
                    Err(e) => Err(e),
                    Ok(Some((v, dst))) => self.step_back(i, v, &dst, &mut did).and_then(|to| {
                        if v == self.roots.primary() || matches!(self.marks[i], Mark::Todo | Mark::Gone) {
                            return self.mark(i, to);
                        }
                        let src = self.journal.steps[i].src.as_ref().map(|s| v.join(s));
                        let dst = Some(dst.as_path());
                        dirs.extend(
                            [dst, src.as_deref()].iter().flatten().filter_map(|p| p.parent()).map(Path::to_owned),
                        );
                        dirs.insert(token_dir(v, self.token).join(UNDO));
                        marks.push((i, to));
                        Ok(())
                    }),
                    // never begun, or back already
                    Ok(None) if matches!(self.marks[i], Mark::Todo | Mark::Gone) => Ok(()),
                    Ok(None) => {
                        left = true;
                        self.out.not_back.push(self.journal.steps[i].dst.label());
                        Ok(())
                    }
                };
                self.out.did_steps |= did;
                if let Err(e) = back {
                    self.out.reason.get_or_insert(Reason::of(&e));
                }
            }
            dirs.iter().for_each(|d| disk::sync_dir(Some(d)));
            for (i, to) in marks {
                if let Err(e) = self.mark(i, to) {
                    self.out.reason.get_or_insert(Reason::of(&e));
                }
            }
            let mut platform = self.journal.platform.clone();
            platform.retain(|p| p != LEARNING_REVERT);
            if restore && self.journal.stash.is_some() {
                platform.push(LEARNING_REVERT.to_owned());
            }
            self.ask_platform(platform, true)?;
            if !self.all_done() {
                return Ok(false);
            }
            match &self.journal.undo_of {
                None => self.take_made(),
                Some(id) => {
                    let gone = self.journal.steps.iter().zip(&self.marks).filter(|(_, m)| **m == Mark::Gone);
                    snapshot::again(self.roots, id, &gone.map(|(s, _)| s).collect::<Vec<_>>())?;
                }
            }
            if left {
                // those there are back: one still there says its volume is to be taken back
                slot::let_go_elsewhere(self.roots, self.token)?;
                self.to(stage, Stage::Left)?;
                return Ok(true);
            }
            self.to(stage, Stage::RolledBack)?;
        }
        slot::let_go(self.roots, self.token)?;
        Ok(true)
    }

    fn mark(&mut self, i: usize, to: Mark) -> io::Result<()> {
        let at = |m: Mark| {
            let end = Mark::ALL.iter().find(|(x, _)| *x == m).map_or("", |(_, end)| end);
            self.dir.join(STEPS).join(format!("{i}{end}"))
        };
        if self.marks[i] != to {
            rename(&at(self.marks[i]), &at(to))?;
            self.marks[i] = to;
        }
        Ok(())
    }

    /// Before step `i` is taken back: the dictionary it put in its place, under another name since (Android gzips a
    /// text one, the user turns one off), would stay beside the one coming back, and Android keep only the newer. A
    /// restore's goes; an undo's, the phone's own, goes back into the snapshot to be put back by the name it has now.
    fn renamed_dictionary(&mut self, i: usize) -> io::Result<()> {
        let steps = &self.journal.steps;
        let Some(src) = &steps[i].src else { return Ok(()) };
        if !matches!(self.marks[i], Mark::Out | Mark::New | Mark::DidOver | Mark::DidNew) {
            return Ok(());
        }
        let dir = self.roots.root(RootId::HostData).path.join(DICTIONARIES);
        let Some((v, dst)) = self.place(&steps[i])?.filter(|(_, dst)| dst.parent() == Some(&dir)) else {
            return Ok(());
        };
        let src = v.join(src);
        let Some(name) = dst.file_name().and_then(|f| dictionary(f.to_str()?)) else { return Ok(()) };
        if there(&src)? {
            return Ok(());
        }
        let mut since = Vec::new();
        for f in disk::names(&dir)?.into_iter().filter(|f| dictionary(f) == Some(name)) {
            // another step's: one it put there, or one it has not taken away yet
            let others = |(j, s): (usize, &Step)| {
                let taken = || there(&token_dir(v, self.token).join(UNDO).join(j.to_string())).unwrap_or(false);
                self.roots.at(&s.dst).is_ok_and(|(_, at)| at == dir.join(&f)) && (s.src.is_some() || !taken())
            };
            if !steps.iter().enumerate().any(others) {
                since.push(f);
            }
        }
        let own = match &self.journal.undo_of {
            Some(id) if !since.is_empty() && !there(&dst)? => Some((id, since.remove(0))),
            _ => None,
        };
        for f in since {
            disk::toss(v, &dir.join(f))?;
            self.out.did_steps = true;
        }
        if let Some((id, f)) = own {
            let to = Place::of(RootId::HostData, &format!("{DICTIONARIES}/{f}"));
            snapshot::renamed(self.roots, id, &steps[i], to)?;
            move_to(&dir.join(f), &src)?;
            self.out.did_steps = true;
        }
        Ok(())
    }

    /// Before step `i`, a database of Android's, is taken back: the journals made beside it since go, no other's.
    fn journals_since(&mut self, i: usize) -> io::Result<()> {
        let steps = &self.journal.steps;
        let put = matches!(self.marks[i], Mark::Out | Mark::New | Mark::DidOver | Mark::DidNew);
        let Some(src) = steps[i].src.as_ref().filter(|_| put && steps[i].dst.root == DATABASES) else { return Ok(()) };
        let Some((v, _)) = self.place(&steps[i])? else { return Ok(()) };
        // not put there, or back already
        if there(&v.join(src))? {
            return Ok(());
        }
        for j in JOURNALS {
            let beside = Place { rel: format!("{}{j}", steps[i].dst.rel), ..steps[i].dst.clone() };
            let own =
                steps.iter().zip(&self.marks).any(|(s, m)| s.dst == beside && (s.src.is_some() || *m != Mark::New));
            let Ok((_, at)) = self.roots.at(&beside) else { continue };
            if !own && there(&at)? {
                disk::toss(v, &at)?;
                self.out.did_steps = true;
            }
        }
        Ok(())
    }

    /// Step `i` taken back; its mark then, not made yet.
    fn step_back(&mut self, i: usize, v: &Path, dst: &Path, did: &mut bool) -> io::Result<Mark> {
        let kept = token_dir(v, self.token).join(UNDO).join(i.to_string());
        let src = self.journal.steps[i].src.as_ref().map(|s| v.join(s));
        let put = match &src {
            Some(s) => !there(s)?,
            None => false,
        };
        if there(&kept)? {
            if there(dst)? {
                match &src {
                    Some(s) if put => move_to(dst, s)?,
                    // made again since
                    _ => disk::toss(v, dst)?,
                }
            }
            move_to(&kept, dst)?;
            *did = true;
        } else if let Some(s) = src.as_ref().filter(|_| put && matches!(self.marks[i], Mark::New | Mark::DidNew)) {
            if there(dst)? {
                move_to(dst, s)?;
                *did = true;
            }
        } else if (put && self.marks[i] == Mark::DidOver)
            || (src.is_none() && self.marks[i] == Mark::Over && !there(dst)?)
        {
            self.out.not_back.push(self.journal.steps[i].dst.label());
        }
        let deleted = match &src {
            Some(s) => matches!(self.marks[i], Mark::DidOver | Mark::DidNew | Mark::Gone) && !there(s)?,
            None => false,
        };
        Ok(if deleted { Mark::Gone } else { Mark::Todo })
    }

    fn to(&self, from: Stage, to: Stage) -> io::Result<()> {
        // a step's renames before the stage that takes them for done
        let dirs: BTreeSet<PathBuf> = self
            .journal
            .steps
            .iter()
            .filter_map(|s| Some((s, self.place(s).ok()??)))
            .flat_map(|(s, (v, dst))| {
                let src = s.src.as_ref().and_then(|s| v.join(s).parent().map(Path::to_path_buf));
                let mut dirs = vec![token_dir(v, self.token).join(UNDO)];
                dirs.extend(src);
                let root = self.roots.named(&s.dst.root).map_or(v, |r| &r.path);
                // the root made too; one outside the volume's directory, like Android's shared_prefs, up to the one
                // above
                let top = if root.starts_with(v) { v } else { root.parent().unwrap_or(root) };
                dirs.extend(disk::up_to(top, &dst).skip(1));
                dirs
            })
            .collect();
        dirs.iter().for_each(|d| disk::sync_dir(Some(d)));
        if from != to {
            rename(&self.dir.join(from.file()), &self.dir.join(to.file()))?;
        }
        disk::sync_dir(Some(&self.dir));
        Ok(())
    }

    /// The step's volume and its place; None where the volume is not there, or is another card: one without this
    /// restore's `undo/`. One that does not say is an error, not taken for out.
    fn place(&self, s: &Step) -> io::Result<Option<(&'a Path, PathBuf)>> {
        let Ok((root, dst)) = self.roots.at(&s.dst) else { return Ok(None) };
        let Some(v) = self.roots.volumes()[root.volume as usize].as_deref() else { return Ok(None) };
        Ok(there(&token_dir(v, self.token).join(UNDO))?.then_some((v, dst)))
    }

    /// The marks that another volume's changes wait for, made for all its steps together: two syncs in all, not two for
    /// each of thousands of files. What fails here is tried again, and told, by its `step`.
    fn ahead(&mut self, steps: Range<usize>) {
        self.synced = false;
        self.moved.clear();
        let mut out = Vec::new();
        let mut any = false;
        for i in steps {
            let Ok(Some((v, dst))) = self.place(&self.journal.steps[i]) else { continue };
            if v == self.roots.primary() {
                continue;
            }
            any = true;
            let kept = token_dir(v, self.token).join(UNDO).join(i.to_string());
            if let Ok(true) = self.begin(i, v, &dst, &kept) {
                out.push((i, dst, kept));
            }
        }
        if !any {
            return;
        }
        disk::sync_dir(Some(&self.dir.join(STEPS)));
        out.retain(|(_, dst, kept)| rename(dst, kept).is_ok());
        for (i, ..) in &out {
            self.moved.insert(*i);
            if self.journal.steps[*i].src.is_some() {
                let _ = self.mark(*i, Mark::Out);
            } else {
                self.out.did_steps = true;
            }
        }
        if !out.is_empty() {
            disk::sync_dir(Some(&self.dir.join(STEPS)));
        }
        self.synced = true;
    }

    /// Step `i` marked begun; whether what is in its place is to be moved out.
    fn begin(&mut self, i: usize, v: &Path, dst: &Path, kept: &Path) -> io::Result<bool> {
        let (had, full, mark) = (there(kept)?, there(dst)?, self.marks[i]);
        let to = match &self.journal.steps[i].src {
            None if mark != Mark::Todo => mark,
            None => {
                if full {
                    Mark::Over
                } else {
                    Mark::New
                }
            }
            Some(src) if !there(&v.join(src))? => return Ok(false),
            Some(_) if mark == Mark::Out && had && !full => mark,
            Some(_) => {
                if had || full || mark.over() {
                    Mark::Over
                } else {
                    Mark::New
                }
            }
        };
        self.mark(i, to)?;
        Ok(to == Mark::Over && full && !had)
    }

    fn forward(&mut self, steps: Range<usize>) {
        self.ahead(steps.clone());
        for i in steps {
            let mut did = false;
            let reason = match self.place(&self.journal.steps[i]) {
                Err(e) => Some(Reason::of(&e)),
                Ok(None) => Some(Reason::Unavailable { item: self.journal.steps[i].dst.label() }),
                Ok(Some((v, dst))) => self.step(i, v, &dst, &mut did).err().map(|e| Reason::of(&e)),
            };
            self.out.did_steps |= did;
            if self.out.reason.is_none() {
                self.out.reason = reason;
            }
        }
    }

    /// Notes a change about to be made; on another volume, before that volume may have it.
    fn note(&mut self, i: usize, v: &Path, to: Mark) -> io::Result<()> {
        if self.synced && self.marks[i] == to {
            return Ok(());
        }
        self.mark(i, to)?;
        if v != self.roots.primary() {
            disk::sync_dir(Some(&self.dir.join(STEPS)));
        }
        Ok(())
    }

    fn step(&mut self, i: usize, v: &Path, dst: &Path, did: &mut bool) -> io::Result<()> {
        let kept = token_dir(v, self.token).join(UNDO).join(i.to_string());
        let mark = self.marks[i];
        let Some(src) = &self.journal.steps[i].src else {
            if mark == Mark::Todo {
                self.note(i, v, if there(dst)? { Mark::Over } else { Mark::New })?;
            }
            // made again since it was taken away: the user's, left
            if self.marks[i] == Mark::Over && there(dst)? && !there(&kept)? {
                rename(dst, &kept)?;
                *did = true;
            }
            return Ok(());
        };
        let src = v.join(src);
        if !there(&src)? {
            // put in place already, whatever became of it there
            if matches!(mark, Mark::DidOver | Mark::DidNew) {
                return Ok(());
            }
            // and killed before it was noted; the engine deletes a stash it merged
            let put = match mark {
                Mark::Out => there(dst)?,
                Mark::New => {
                    let merged = || snapshot::learning(self.roots, self.journal.stash.as_deref());
                    there(dst)? || (self.journal.stash_step() == Some(i) && merged() == LearningUndo::Latest)
                }
                _ => false,
            };
            return match put {
                true => self.mark(i, mark.did()),
                false => Err(io::Error::new(io::ErrorKind::NotFound, "what was staged is lost")),
            };
        }
        let had = there(&kept)?;
        let full = there(dst)?;
        if !(mark == Mark::Out && had && !full) {
            self.note(i, v, if had || full || mark.over() { Mark::Over } else { Mark::New })?;
        }
        disk::mkdirs(dst.parent().unwrap_or(dst))?;
        let mut out = had.then(|| kept.clone());
        if there(dst)? {
            // where the phone's was moved out, made by others since
            out = Some(if had { disk::toss_to(v, dst)? } else { rename(dst, &kept).map(|()| kept.clone())? });
        }
        let noted = if self.marks[i] == Mark::Over { self.note(i, v, Mark::Out) } else { Ok(()) };
        if let Err(e) = noted.and_then(|()| rename(&src, dst)) {
            // the phone's is back until the next try
            let back = out.is_none_or(|o| rename(&o, dst).is_ok());
            *did = (had && !self.moved.contains(&i)) || !back;
            if !there(&kept)? {
                self.mark(i, Mark::Todo)?;
            }
            return Err(e);
        }
        *did = true;
        self.mark(i, self.marks[i].did())
    }

    /// What the platform writes, back to before where `back`; None where that is lost.
    fn texts(&self, back: bool) -> io::Result<Option<LocalState>> {
        if !back {
            return LocalState::read(&self.dir.join(TEXTS)).map(Some);
        }
        for p in [self.dir.join(UNDO).join(BEFORE), self.dir.join(BEFORE_COPY)] {
            match LocalState::read(&p) {
                Err(e) if disk::absent(&e) || e.kind() == io::ErrorKind::InvalidData => {}
                r => return r.map(Some),
            }
        }
        Ok(None)
    }

    /// Those of the platform's `steps` not done, and what they write.
    fn ask_platform(&mut self, steps: Vec<String>, back: bool) -> io::Result<()> {
        for p in steps {
            let at = |state: &str| there(&self.dir.join(format!("{p}.{state}")));
            if if back { at("undone")? } else { !(at(TODO)? || at(ASKED)? || at(FAILED)?) } {
                continue;
            }
            // last: the words learned since go with it, for nothing if the rest were then given up
            if p == LEARNING_REVERT && !self.all_done() {
                continue;
            }
            // reverted already, not merged, or the copy is another restore's by now
            if p == LEARNING_REVERT
                && snapshot::learning(self.roots, self.journal.stash.as_deref()) != LearningUndo::Latest
            {
                mark(&self.dir, &p, back)?;
                continue;
            }
            if p == LEARNING_REVERT && at(TODO)? {
                rename(&self.dir.join(format!("{p}.{TODO}")), &self.dir.join(format!("{p}.{ASKED}")))?;
                disk::sync_dir(Some(&self.dir));
            }
            if p != LEARNING_REVERT {
                let Some(texts) = self.texts(back)? else {
                    // stays as it is, or the giving up would never end
                    self.out.not_back.push(p);
                    continue;
                };
                match p.as_str() {
                    SETTINGS => self.out.settings_json = Some(texts.settings_json),
                    INPUT_METHODS => self.out.input_methods_json = Some(texts.input_methods_json),
                    _ => {}
                }
            }
            self.out.steps.push(p);
        }
        Ok(())
    }

    /// What the restore took the place of made the snapshot an undo goes back to: the last one's until `CURRENT` is
    /// renamed over. False where a volume it used is not there.
    fn keep(&mut self) -> io::Result<bool> {
        if snapshot::current(self.roots)?.is_some_and(|c| c.id == *self.token) {
            return Ok(true);
        }
        let mut volumes = vec![(0, String::new())];
        for s in &self.journal.steps {
            let v = self.roots.named(&s.dst.root).map_or(0, |r| r.volume as usize);
            if !volumes.iter().any(|(i, _)| *i == v) {
                volumes.push((v, s.dst.label()));
            }
        }
        for (i, item) in &volumes {
            let moved = match self.roots.volumes()[*i].as_deref() {
                None => false,
                Some(v) => {
                    let (from, to) = (token_dir(v, self.token).join(UNDO), v.join(UNDO_DIR).join(self.token.as_str()));
                    if there(&from)? {
                        disk::mkdirs(&v.join(UNDO_DIR))?;
                        rename(&from, &to)?;
                        disk::sync_dir(Some(&v.join(UNDO_DIR)));
                        true
                    } else {
                        there(&to)?
                    }
                }
            };
            if !moved {
                self.out.reason = Some(Reason::Unavailable { item: item.clone() });
                return Ok(false);
            }
        }
        let volumes: Vec<usize> = volumes.into_iter().map(|(i, _)| i).collect();
        let over: Vec<bool> = self.marks.iter().map(|m| m.over()).collect();
        Snapshot::of(self.roots, self.token, &self.journal, &over, &volumes)?.write(self.roots)?;
        Ok(true)
    }

    /// The directories the restore made, where nothing else is in them.
    fn take_made(&self) {
        let mut dirs: Vec<PathBuf> =
            self.journal.made.iter().filter_map(|p| self.roots.at(p).ok()).map(|(_, at)| at).collect();
        dirs.sort();
        for d in dirs.iter().rev() {
            let _ = fs::remove_dir(d);
        }
    }
}

/// `from` moved, its new directory made again where that is gone.
fn move_to(from: &Path, to: &Path) -> io::Result<()> {
    disk::mkdirs(to.parent().unwrap_or(to))?;
    rename(from, to)
}

/// A platform's step told done, or done back.
fn mark(dir: &Path, step: &str, back: bool) -> io::Result<()> {
    let to = dir.join(format!("{step}.{}", if back { "undone" } else { "did" }));
    for from in [TODO, ASKED, FAILED, "did"] {
        let from = dir.join(format!("{step}.{from}"));
        if from != to && there(&from)? {
            return rename(&from, &to);
        }
    }
    Ok(())
}

fn turn(token: &Token, stage: Stage) -> String {
    format!("{}{}", token.as_str(), if stage.back() { "/back" } else { "" })
}

/// The committed restore whose steps `asked` names, if it is still at them.
fn at_turn(roots: &Roots, asked: &str) -> Result<Option<(PathBuf, Stage)>, Refusal> {
    let now = slot::committed(roots).map_err(refusal)?.filter(|(t, s)| turn(t, *s) == asked);
    Ok(now.map(|(t, s)| (token_dir(roots.primary(), &t), s)))
}

/// Right before the platform writes `step`, or the engine reverts: false where it is done by now, by another process or
/// for a restore since undone, and is not to be written. Refused, it is not either.
pub fn platform_step_begins(roots: &Roots, turn: &str, step: &str) -> Result<bool, Refusal> {
    let _held = lock(roots, None).map_err(refusal)?;
    let Some((dir, stage)) = at_turn(roots, turn)? else { return Ok(false) };
    let at = |state: &str| there(&dir.join(format!("{step}.{state}"))).map_err(refusal);
    let left = at(TODO)? || at(ASKED)? || at(FAILED)?;
    // told failed once, an undo could be given up in the middle of the engine's next try
    if step == LEARNING_REVERT && at(FAILED)? {
        rename(&dir.join(format!("{step}.{FAILED}")), &dir.join(format!("{step}.{ASKED}"))).map_err(refusal)?;
        disk::sync_dir(Some(&dir));
    }
    Ok(left || (stage.back() && at("did")?))
}

/// A platform's step done, written whole; what is left. `turn`, `step`: as `Pending` gave them; another's is not noted.
pub fn platform_step_done(roots: &Roots, turn: &str, step: &str) -> Result<Pending, Refusal> {
    let held = lock(roots, None).map_err(refusal)?;
    let mut out = Pending::default();
    if let Some((dir, stage)) = at_turn(roots, turn)? {
        mark(&dir, step, stage.back()).map_err(refusal)?;
        out = settle(roots, None, &held);
    }
    drop(held);
    disk::sweep(roots);
    Ok(out)
}

/// A platform's step not written, the disk full or not: handed back by the next `recover`, which tells why.
pub fn platform_step_failed(roots: &Roots, turn: &str, no_room: bool) {
    if let Ok(_held) = lock(roots, None)
        && let Ok(Some((dir, _))) = at_turn(roots, turn)
    {
        // a revert that failed changed nothing
        let _ =
            rename(&dir.join(format!("{LEARNING_REVERT}.{ASKED}")), &dir.join(format!("{LEARNING_REVERT}.{FAILED}")));
        Fails { no_room: Some(no_room), ..Fails::read(&dir) }.write(&dir);
    }
}

/// The committed restore or undo given up, the phone taken back to before it: only where `can_abandon`, else `Busy`.
/// Given up already, it goes on.
pub fn abandon(roots: &Roots) -> Result<Pending, Refusal> {
    let held = lock(roots, None).map_err(refusal)?;
    let out = abandon_held(roots, &held);
    drop(held);
    disk::sweep(roots);
    out
}

fn abandon_held(roots: &Roots, held: &Lock) -> Result<Pending, Refusal> {
    let Some((token, stage)) = slot::committed(roots).map_err(refusal)? else { return Ok(Pending::default()) };
    let dir = token_dir(roots.primary(), &token);
    let lost = Journal::read(&dir, stage.file()).is_err_and(|e| unreadable(&e));
    if lost || !stage.back() {
        let mut f = Fails::read(&dir);
        // a full disk kept the count from being written
        f.write(&dir);
        if lost && f.count >= GIVE_UP {
            slot::keep_aside(roots, &token).map_err(refusal)?;
            slot::clean(roots, &By::Anyone, held).map_err(refusal)?;
            return Ok(Pending { kept: slot::kept_aside(roots), ..Pending::default() });
        }
        if f.count < GIVE_UP || !can_go_back(roots, &token, stage) {
            return Err(Refusal::Busy);
        }
        rename(&dir.join(stage.file()), &dir.join(Stage::Rollback.file())).map_err(refusal)?;
        disk::sync_dir(Some(&dir));
    }
    Ok(settle(roots, None, held))
}

/// Whether a restore or an undo is committed and not yet done, nor yet given up in full.
pub fn waits(roots: &Roots) -> bool {
    disk::carrying(roots) || !matches!(slot::committed(roots), Ok(None))
}

/// As the App or the keyboard starts, and before a restore or an undo: the committed one, if any, done as far as it
/// goes, the platform's steps left handed back; with none left, what is no restore's any more let go of.
pub fn recover(roots: &Roots, role: &Role) -> Pending {
    let any = disk::carrying(roots)
        || roots.there().any(|(_, v)| [RESTORE_DIR, UNDO_DIR].iter().any(|d| there(&v.join(d)).unwrap_or(true)));
    let mut out = Pending::default();
    if any {
        let wait = matches!(role, Role::Keyboard).then_some(KEYBOARD_WAIT);
        match lock(roots, wait) {
            Ok(held) => {
                let launch = match role {
                    Role::App { launch } => Some(launch),
                    Role::Keyboard => None,
                };
                out = settle(roots, launch, &held);
                if !out.still_pending {
                    let _ = slot::clean(roots, &launch.map_or(By::Anyone, By::App), &held);
                }
            }
            Err(e) => {
                out.still_pending = waits(roots);
                if out.still_pending && e.kind() != io::ErrorKind::WouldBlock {
                    out.reason = Some(Reason::of(&e));
                }
            }
        }
    }
    disk::sweep(roots);
    out
}
