// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's own 双拼 schemes in the user directory: `shuangpin/<id>.youmosp` each, and `known.tsv`, which id every set
//! of keys had, so a scheme deleted and imported again goes on with the order it learned. The app writes them, one
//! process; keyboards read.

use super::ShuangpinScheme;
use super::scheme_file::{self, SchemeError, SchemeKeys, SchemeRead, clean_name, is_id};
use crate::platform::{LogFile, UserFiles, write};
use crate::store::replace_file;
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock};

/// In the user directory.
pub const DIR: &str = "shuangpin";
pub const KNOWN: &str = "known.tsv";
pub const SUFFIX: &str = ".youmosp";
pub const MOST_SCHEMES: usize = 20;
const MOST_KNOWN: usize = 1000;
/// What [KNOWN] may take: its rows with the longest ids and names of four-byte characters.
pub const KNOWN_BYTES: usize = MOST_KNOWN * (16 + "\tZhongwenzhixing\t\n".len() + 4 * scheme_file::MOST_NAME);
const APPS_OWN: [&str; 5] = ["ZIRANMA", "MICROSOFT", "XIAOHE", "SHOUDAO", "LUAN17"];
const UNNAMED: &str = "我的双拼";

/// The file scheme [id] is kept in, under [DIR].
pub fn file_name(id: &str) -> String {
    format!("{id}{SUFFIX}")
}

/// The id [name], a file under [DIR], keeps.
pub fn id_of(name: &str) -> Option<&str> {
    name.strip_suffix(SUFFIX).filter(|id| is_id(id))
}

/// A user's scheme on the phone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnScheme {
    pub id: String,
    pub name: String,
    /// None: its file does not read.
    pub keys: Option<SchemeKeys>,
}

/// One the phone has that a file read is, or was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Twin {
    pub id: String,
    pub name: String,
    pub same_keys: bool,
}

/// Where a scheme read goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place<'a> {
    New,
    /// Over the scheme of this id, which keeps the id and so the order learned.
    Over(&'a str),
}

#[derive(Debug)]
pub enum KeepError {
    Scheme(SchemeError),
    Full,
    Gone,
    Write(io::Error),
}

impl fmt::Display for KeepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeepError::Scheme(e) => e.fmt(f),
            KeepError::Full => write!(f, "最多 {MOST_SCHEMES} 个方案，先删掉不用的"),
            KeepError::Gone => write!(f, "这个方案已经不在了"),
            KeepError::Write(_) => write!(f, "没能存下来，手机的存储空间可能满了"),
        }
    }
}

impl From<SchemeError> for KeepError {
    fn from(e: SchemeError) -> Self {
        KeepError::Scheme(e)
    }
}

impl From<io::Error> for KeepError {
    fn from(e: io::Error) -> Self {
        KeepError::Write(e)
    }
}

// one writer at a time: a double tap imports twice
fn writing() -> MutexGuard<'static, ()> {
    static WRITING: Mutex<()> = Mutex::new(());
    WRITING.lock().unwrap_or_else(|p| p.into_inner())
}

/// A row of [KNOWN]: these keys had this id, whose name is or last was this.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Row {
    hash: u64,
    id: String,
    name: String,
}

/// [KNOWN]'s rows, oldest first; a line that does not read is left out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Known(Vec<Row>);

impl Known {
    pub fn parse(bytes: &[u8]) -> Known {
        let row = |line: &str| {
            let mut cells = line.split('\t');
            let (hash, id, name) = (cells.next()?, cells.next()?, cells.next()?);
            let hash = u64::from_str_radix(hash, 16).ok()?;
            Some(Row { hash, id: is_id(id).then(|| id.to_string())?, name: clean_name(name)? })
        };
        let mut known = Known(String::from_utf8_lossy(bytes).lines().filter_map(row).collect());
        known.cut();
        known
    }

    pub fn text(&self) -> String {
        self.0.iter().map(|r| format!("{:016x}\t{}\t{}\n", r.hash, r.id, r.name)).collect()
    }

    /// These with [other]'s: its names for the ids both have, as its schemes replace those here.
    pub fn merged(mut self, other: &Known) -> Known {
        for r in &other.0 {
            self.put(r.hash, &r.id, &r.name);
        }
        self
    }

    fn put(&mut self, hash: u64, id: &str, name: &str) {
        self.named(id, name);
        if !self.0.iter().any(|r| r.hash == hash && r.id == id) {
            self.0.push(Row { hash, id: id.into(), name: name.into() });
        }
        self.cut();
    }

    pub fn named(&mut self, id: &str, name: &str) {
        self.0.iter_mut().filter(|r| r.id == id).for_each(|r| r.name = name.into());
    }

    fn cut(&mut self) {
        let over = self.0.len().saturating_sub(MOST_KNOWN);
        self.0.drain(..over);
    }

    fn name_of(&self, id: &str) -> Option<&str> {
        self.0.iter().find(|r| r.id == id).map(|r| r.name.as_str())
    }

    fn first(&self, id: &str) -> usize {
        self.0.iter().position(|r| r.id == id).unwrap_or(usize::MAX)
    }
}

/// [name], or it with a number where [others] or the app's own schemes have it.
pub fn numbered(name: Option<&str>, others: &BTreeSet<String>) -> String {
    let base = name.and_then(clean_name).unwrap_or_else(|| UNNAMED.into());
    let taken = |n: &str| others.contains(n) || APPS_OWN.iter().any(|b| scheme_file::built_in_name(b) == n);
    let with = |i: usize| {
        let end = format!(" {i}");
        let kept: String = base.chars().take(scheme_file::MOST_NAME - end.len()).collect();
        format!("{}{end}", kept.trim_end())
    };
    if taken(&base) { (2..).map(with).find(|n| !taken(n)).expect("no end of numbers") } else { base }
}

/// The user's schemes under one user directory.
pub struct OwnSchemes {
    dir: Arc<dyn UserFiles>,
}

impl OwnSchemes {
    pub fn new(user: &dyn UserFiles) -> Self {
        OwnSchemes { dir: user.dir(DIR) }
    }

    pub fn at(user_dir: &std::path::Path) -> Self {
        Self::new(&crate::platform::StdFiles::new(user_dir))
    }

    fn file(&self, id: &str) -> Arc<dyn LogFile> {
        self.dir.file(&file_name(id))
    }

    /// Which ids the keys that were here had.
    pub fn known(&self) -> Known {
        Known::parse(&self.dir.file(KNOWN).read().unwrap_or_default())
    }

    // at most a byte past what is read: a file grown huge is not taken whole into a keyboard's memory
    fn read(&self, id: &str) -> Option<SchemeRead> {
        let file = self.file(id);
        let length = usize::try_from(file.length()).ok()?;
        if !is_id(id) || length > scheme_file::MOST_BYTES || !file.exists() {
            return None;
        }
        scheme_file::read(&file.read().ok()?).ok()
    }

    /// In the order they came.
    pub fn list(&self) -> Vec<OwnScheme> {
        let known = self.known();
        let files = self.dir.files();
        let mut out: Vec<OwnScheme> = files
            .iter()
            .filter_map(|f| id_of(f))
            .map(|id| {
                let read = self.read(id);
                let name = read.as_ref().and_then(|r| r.name.clone());
                let name = name.or_else(|| known.name_of(id).map(str::to_string)).unwrap_or_else(|| UNNAMED.into());
                OwnScheme { id: id.into(), name, keys: read.map(|r| r.keys) }
            })
            .collect();
        out.sort_by_key(|s| (known.first(&s.id), s.id.clone()));
        out
    }

    /// The name scheme [id] is shown by, with whether it is on the phone still; None for one never here.
    pub fn name_of(&self, id: &str) -> Option<(String, bool)> {
        if !is_id(id) {
            return None;
        }
        let there = self.file(id).exists();
        let written = if there { self.read(id).and_then(|r| r.name) } else { None };
        let name = written.or_else(|| self.known().name_of(id).map(str::to_string))?;
        Some((name, there))
    }

    /// The scheme on the phone that [read] is: by its id, else by its keys.
    pub fn twin(&self, read: &SchemeRead) -> Option<Twin> {
        let list = self.list();
        let by_id = read.id.as_ref().and_then(|id| list.iter().find(|s| s.id == *id));
        let s = by_id.or_else(|| list.iter().find(|s| s.keys.as_ref() == Some(&read.keys)))?;
        Some(Twin { id: s.id.clone(), name: s.name.clone(), same_keys: s.keys.as_ref() == Some(&read.keys) })
    }

    /// [name], or it with a number where another scheme but [but] has it.
    pub fn free_name(&self, name: Option<&str>, but: Option<&str>) -> String {
        let others = self.list().into_iter().filter(|s| Some(s.id.as_str()) != but).map(|s| s.name).collect();
        numbered(name, &others)
    }

    /// Keeps [read] under [name] (its own where empty): its id.
    pub fn keep(&self, read: &SchemeRead, name: &str, place: Place) -> Result<String, KeepError> {
        let _one = writing();
        let list = self.list();
        let id = match place {
            Place::Over(id) => {
                list.iter().find(|s| s.id == id).ok_or(KeepError::Gone)?;
                id.to_string()
            }
            Place::New if list.len() >= MOST_SCHEMES => return Err(KeepError::Full),
            Place::New => self.new_id(read, &list),
        };
        let name = clean_name(name).or_else(|| read.name.clone());
        let name = self.free_name(name.as_deref(), Some(&id));
        self.save(&id, &name, &read.keys)?;
        Ok(id)
    }

    /// Adds [scheme_file::ready_made]'s [id], which it keeps; as it is where already there.
    pub fn add_ready(&self, id: &str) -> Result<(), KeepError> {
        let keys = SchemeKeys::ready(id).ok_or(KeepError::Gone)?;
        let _one = writing();
        if self.file(id).exists() {
            return Ok(());
        }
        if self.list().len() >= MOST_SCHEMES {
            return Err(KeepError::Full);
        }
        let name = scheme_file::ready_made().find(|(i, _)| *i == id).map(|(_, n)| n);
        self.save(id, &self.free_name(name, Some(id)), &keys)
    }

    pub fn rename(&self, id: &str, name: &str) -> Result<(), KeepError> {
        let _one = writing();
        let read = self.read(id).ok_or(KeepError::Gone)?;
        self.save(id, &self.free_name(Some(name), Some(id)), &read.keys)
    }

    /// Its file as it is shared, saved and edited; None where it is gone or does not read.
    pub fn text(&self, id: &str) -> Option<String> {
        let read = self.read(id)?;
        Some(read.keys.write(read.name.as_deref().unwrap_or(UNNAMED), id))
    }

    /// The order it learned stays, and its row in [KNOWN], which gives it back.
    pub fn delete(&self, id: &str) -> Result<(), KeepError> {
        let _one = writing();
        let file = self.file(id);
        if is_id(id) && file.taken() && !file.delete() && file.taken() {
            return Err(KeepError::Write(io::Error::other("cannot delete a scheme")));
        }
        Ok(())
    }

    // the file's own id where no scheme here has it, else the one these keys had here, else one made of them
    fn new_id(&self, read: &SchemeRead, list: &[OwnScheme]) -> String {
        let free = |id: &str| list.iter().all(|s| s.id != id);
        let hash = read.keys.hash();
        if let Some(id) = read.id.as_ref().filter(|id| free(id)) {
            return id.clone();
        }
        if let Some(r) = self.known().0.iter().rev().find(|r| r.hash == hash && free(&r.id)) {
            return r.id.clone();
        }
        let made = |n: u64| format!("own-{:08x}", hash.wrapping_add(n.wrapping_mul(0x9E37_79B9)) as u32);
        // past the first only where a copy of the same keys is kept beside it
        (0..).map(made).find(|id| free(id)).expect("few schemes")
    }

    fn save(&self, id: &str, name: &str, keys: &SchemeKeys) -> Result<(), KeepError> {
        if !self.dir.exists() && !self.dir.mkdirs() {
            return Err(KeepError::Write(io::Error::other("cannot make the schemes' directory")));
        }
        let text = keys.write(name, id);
        // written out, a file near the most may pass it, and would never read again
        scheme_file::read(text.as_bytes())?;
        self.put(&file_name(id), &text)?;
        let mut known = self.known();
        known.put(keys.hash(), id, name);
        // the scheme is kept: without its row only its place in the list and, once deleted, its name are lost
        let _ = self.put(KNOWN, &known.text());
        Ok(())
    }

    fn put(&self, name: &str, text: &str) -> io::Result<()> {
        let dest = self.dir.file(name);
        replace_file(&*dest, &*dest.beside(".new"), |temp| write(temp, text.as_bytes()))
    }

    /// Scheme [id] to type with now, known to [ShuangpinScheme::named] from here on. One of
    /// [scheme_file::ready_made] needs no file: 0.4's setting names it before the settings page has added it.
    pub fn load(&self, id: &str) -> Option<&'static ShuangpinScheme> {
        if !is_id(id) {
            return None;
        }
        let keys = match self.read(id) {
            Some(read) => read.keys,
            None if self.file(id).taken() => return None,
            None => SchemeKeys::ready(id)?,
        };
        let scheme = interned(keys);
        loaded().write().unwrap_or_else(|p| p.into_inner()).insert(id.into(), scheme);
        Some(scheme)
    }

    /// Its file's length and time, None where there is none.
    pub fn stat(&self, id: &str) -> Option<(u64, i64)> {
        let file = self.file(id);
        (is_id(id) && file.exists()).then(|| (file.length(), file.last_modified()))
    }
}

type Loaded = RwLock<HashMap<String, &'static ShuangpinScheme>>;

fn loaded() -> &'static Loaded {
    static LOADED: OnceLock<Loaded> = OnceLock::new();
    LOADED.get_or_init(Loaded::default)
}

// one for the same keys, never let go: sessions hold it as they do the app's own, and a process meets few
fn interned(keys: SchemeKeys) -> &'static ShuangpinScheme {
    static MADE: Mutex<Vec<(SchemeKeys, &'static ShuangpinScheme)>> = Mutex::new(Vec::new());
    let mut made = MADE.lock().unwrap_or_else(|p| p.into_inner());
    if let Some((_, s)) = made.iter().find(|(k, _)| *k == keys) {
        return s;
    }
    let scheme: &'static ShuangpinScheme = Box::leak(Box::new(keys.scheme()));
    made.push((keys, scheme));
    scheme
}

/// A user's scheme by its id: as last loaded in this process.
pub(super) fn by_id(id: &str) -> Option<&'static ShuangpinScheme> {
    if !is_id(id) {
        return None;
    }
    let found = loaded().read().unwrap_or_else(|p| p.into_inner()).get(id).copied();
    found.or_else(|| SchemeKeys::ready(id).map(interned))
}

#[cfg(test)]
#[path = "own_schemes_tests.rs"]
mod tests;
