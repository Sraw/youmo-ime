// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A merged dictionary's words coded for one table (`table/CodedIndex.kt`): two characters or more, none the table
//! has so. File: a header (magic, version, key, code width, count), then records sorted by code length, code, place
//! (the code NUL-padded to the width, then the place), then a CRC32; big-endian, as Kotlin's streams write it, so
//! either side reads what the other built. A cache, rebuilt whenever the key differs.

use super::TableDictionary;
use super::merged::Coded;
use super::rules::code_point_count;
use crate::data::Bytes;
use crate::platform::{LogFile, UserFiles};
use crate::user::dictionary_file::DictionaryFile;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::io::{self, Write};
use std::sync::{Arc, Mutex, OnceLock};

pub const MAGIC: i32 = 0x594d_4331;
pub const VERSION: i32 = 2;
const STOP_CHECK: i32 = 4096;
/// Past any table's code length; a wider header is a damaged file.
const MAX_WIDTH: i32 = 1024;

/// `CodedIndex`: the records as read, `width` UTF-16 units a code.
pub struct CodedIndex {
    all: Bytes,
    start: usize,
    width: usize,
    pub size: usize,
}

fn be16(b: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([b[at], b[at + 1]])
}

fn be32(b: &[u8], at: usize) -> i32 {
    i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

// magic, version, the key as writeUTF writes it (ASCII: a length, a byte a char), width, count
fn header_size(key: &str) -> usize {
    4 * 4 + 2 + key.len()
}

impl CodedIndex {
    /// `NONE`: no words, what a build stopped early leaves.
    pub fn none() -> Self {
        CodedIndex { all: Bytes::Owned(Vec::new()), start: 0, width: 1, size: 0 }
    }

    /// `open`: the index at [file] if built for [key] and whole; None otherwise (rebuilt then).
    pub fn open(file: &dyn LogFile, key: &str) -> Option<Self> {
        if !file.exists() {
            return None;
        }
        let all = file.map().ok()?;
        let b = &all[..];
        let start = header_size(key);
        if b.len() < start || be32(b, 0) != MAGIC || be32(b, 4) != VERSION {
            return None;
        }
        if usize::from(be16(b, 8)) != key.len() || &b[10..10 + key.len()] != key.as_bytes() {
            return None;
        }
        let (width, size) = (be32(b, 10 + key.len()), be32(b, 14 + key.len()));
        // a width no table's rules reach: a tampered file, whose runs a prefix's search would allocate one by one
        if !(1..=MAX_WIDTH).contains(&width) || size < 0 {
            return None;
        }
        let bytes = size as u64 * (width as u64 * 2 + 4);
        if b.len() as u64 != start as u64 + bytes + 8 {
            return None;
        }
        let end = start + bytes as usize;
        let stored = i64::from_be_bytes(b[end..end + 8].try_into().ok()?);
        if i64::from(crate::data::crc32(&b[start..end])) != stored {
            return None;
        }
        Some(CodedIndex { all, start, width: width as usize, size: size as usize })
    }

    fn record_bytes(&self) -> usize {
        self.width * 2 + 4
    }

    fn char(&self, i: usize, k: usize) -> u16 {
        be16(&self.all, self.start + i * self.record_bytes() + k * 2)
    }

    fn place(&self, i: usize) -> i32 {
        be32(&self.all, self.start + i * self.record_bytes() + self.width * 2)
    }

    fn length(&self, i: usize) -> usize {
        (0..self.width).find(|&k| self.char(i, k) == 0).unwrap_or(self.width)
    }

    fn code(&self, i: usize) -> Vec<u16> {
        (0..self.length(i)).map(|k| self.char(i, k)).collect()
    }

    fn compare(&self, i: usize, length: usize, prefix: &[u16]) -> Ordering {
        let n = self.length(i);
        if n != length {
            return n.cmp(&length);
        }
        for (k, &c) in prefix.iter().enumerate() {
            let here = self.char(i, k);
            if here != c {
                return here.cmp(&c);
            }
        }
        Ordering::Equal
    }

    fn lower_bound(&self, length: usize, prefix: &[u16]) -> usize {
        if prefix.len() > length {
            return self.size;
        }
        let (mut low, mut high) = (0, self.size);
        while low < high {
            let mid = (low + high) >> 1;
            if self.compare(mid, length, prefix).is_lt() { low = mid + 1 } else { high = mid }
        }
        low
    }

    // the next record of a run from [i] whose place the file has: a place past it is a file built for another, a
    // negative one a damaged file (Kotlin's text() throws there; here it would panic)
    fn next_in_run(&self, mut i: usize, length: usize, prefix: &[u16], file: &DictionaryFile) -> Option<usize> {
        while i < self.size && self.compare(i, length, prefix).is_eq() {
            if (0..file.size).contains(&self.place(i)) {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn word(&self, i: usize, file: &DictionaryFile) -> Coded {
        (self.code(i), file.text(self.place(i)))
    }

    /// `exact`: the words under [code] itself.
    pub fn exact(&self, code: &[u16], file: &DictionaryFile) -> Vec<Coded> {
        let mut out = Vec::new();
        if code.is_empty() || code.len() > self.width {
            return out;
        }
        let mut at = self.lower_bound(code.len(), code);
        while let Some(i) = self.next_in_run(at, code.len(), code, file) {
            out.push(self.word(i, file));
            at = i + 1;
        }
        out
    }

    /// `longer`: the words under codes longer than [prefix] and starting with it, lazily: by length then code
    /// ([by_length]), or by code.
    pub fn longer<'a>(
        self: &Arc<Self>,
        prefix: &[u16],
        by_length: bool,
        file: Arc<DictionaryFile<'a>>,
    ) -> Box<dyn Iterator<Item = Coded> + 'a> {
        if prefix.is_empty() {
            return Box::new(std::iter::empty());
        }
        let runs = (prefix.len() + 1..=self.width).map(|n| (n, self.lower_bound(n, prefix))).collect();
        Box::new(Longer { index: self.clone(), file, prefix: prefix.to_vec(), runs, by_length })
    }

    /// `leadsAnywhere`.
    pub fn leads_anywhere(&self, prefix: &[u16]) -> bool {
        !prefix.is_empty()
            && (prefix.len()..=self.width).any(|n| {
                let i = self.lower_bound(n, prefix);
                i < self.size && self.compare(i, n, prefix).is_eq()
            })
    }

    /// `has`.
    pub fn has(&self, code: &[u16], text: &[u16], file: &DictionaryFile) -> bool {
        self.exact(code, file).iter().any(|(_, t)| t == text)
    }

    /// `build`: codes [file] by [table] into [name] of [dir] for [key], replaced whole, and opens it; None if
    /// [wanted] said stop. One build of a file at a time in this process, as Kotlin's; written beside it under a
    /// name of this engine's own, so Kotlin's build of it at once does not write the same file.
    pub fn build(
        table: &TableDictionary,
        file: &DictionaryFile,
        dir: &dyn UserFiles,
        name: &str,
        key: &str,
        wanted: &dyn Fn() -> bool,
    ) -> io::Result<Option<Self>> {
        // writeUTF's modified UTF-8 is UTF-8 only for ASCII without NUL, as open reads its length
        if !key.bytes().all(|c| (1..=0x7f).contains(&c)) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, format!("key {key}")));
        }
        let dest = dir.file(name);
        let alone = Building::of(dest.path());
        let _alone = alone.lock.lock().unwrap_or_else(|e| e.into_inner());
        let mut codes = Codes::default();
        if !table.rules.is_empty() {
            for place in 0..file.size {
                if place % STOP_CHECK == 0 && !wanted() {
                    return Ok(None);
                }
                let text = file.text(place);
                if code_point_count(&text) < 2 || !first_of_text(file, &text, place) {
                    continue;
                }
                if let Some(code) = table.encode(&text)
                    && !code.is_empty()
                    && !table.contains(&code, &text)
                {
                    codes.add(&code, place)?;
                }
            }
        }
        if !wanted() {
            return Ok(None);
        }
        let order = codes.order();
        // ends as the app's work files do, which backups leave out; one a killed build left is written over
        let temp = dest.beside(".rs.ymc.tmp");
        let written = write(&*temp, key, &codes, &order).and_then(|()| {
            // the directory not synced after: a cache by key and CRC, which a power cut costs at most a rebuild
            if !temp.rename_to(&*dest) {
                return Err(io::Error::other(format!("could not write {}", dest.path())));
            }
            // what was just written reads back, or the disk failed it: reported, not a table quietly without them
            CodedIndex::open(&*dest, key).ok_or_else(|| io::Error::other(format!("{} did not read back", dest.path())))
        });
        temp.delete();
        written.map(Some)
    }
}

type Locks = Mutex<HashMap<String, Arc<Mutex<()>>>>;

fn building() -> std::sync::MutexGuard<'static, HashMap<String, Arc<Mutex<()>>>> {
    static BUILDING: OnceLock<Locks> = OnceLock::new();
    BUILDING.get_or_init(Mutex::default).lock().unwrap_or_else(|e| e.into_inner())
}

// the lock a build of the file at [path] holds; its entry goes with the last build that holds it
struct Building {
    path: String,
    lock: Arc<Mutex<()>>,
}

impl Building {
    fn of(path: String) -> Self {
        let lock = building().entry(path.clone()).or_default().clone();
        Building { path, lock }
    }
}

impl Drop for Building {
    fn drop(&mut self) {
        let mut all = building();
        // the map's and this one's: no other build holds or waits for it
        if Arc::strong_count(&self.lock) == 2 {
            all.remove(&self.path);
        }
    }
}

// the records before sorting, flat: a code's units end at its [ends]; a heap allocation per code was several times
// the index's size for a dictionary of millions of words
#[derive(Default)]
struct Codes {
    units: Vec<u16>,
    ends: Vec<u32>,
    places: Vec<i32>,
    width: usize,
}

impl Codes {
    fn add(&mut self, code: &[u16], place: i32) -> io::Result<()> {
        self.units.extend_from_slice(code);
        self.ends.push(u32::try_from(self.units.len()).map_err(|_| io::Error::other("too many words to index"))?);
        self.places.push(place);
        self.width = self.width.max(code.len());
        Ok(())
    }

    fn code(&self, i: usize) -> &[u16] {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.units[start..self.ends[i] as usize]
    }

    // by code length, code, place; a place is in one record at most, so an unstable sort is the stable one's order
    fn order(&self) -> Vec<u32> {
        let mut order: Vec<u32> = (0..self.places.len() as u32).collect();
        order.sort_unstable_by(|&a, &b| {
            let (a, b) = (a as usize, b as usize);
            let (ca, cb) = (self.code(a), self.code(b));
            ca.len().cmp(&cb.len()).then_with(|| ca.cmp(cb)).then(self.places[a].cmp(&self.places[b]))
        });
        order
    }
}

// written a record at a time, the CRC taken as it goes
fn write(temp: &dyn LogFile, key: &str, codes: &Codes, order: &[u32]) -> io::Result<()> {
    let width = codes.width.max(1);
    let count = i32::try_from(order.len()).map_err(|_| io::Error::other("too many words to index"))?;
    let mut header = Vec::with_capacity(header_size(key));
    header.extend_from_slice(&MAGIC.to_be_bytes());
    header.extend_from_slice(&VERSION.to_be_bytes());
    header.extend_from_slice(&(key.len() as u16).to_be_bytes());
    header.extend_from_slice(key.as_bytes());
    header.extend_from_slice(&(width as i32).to_be_bytes());
    header.extend_from_slice(&count.to_be_bytes());
    temp.delete();
    let mut out = io::BufWriter::with_capacity(1 << 16, temp.create()?);
    out.write_all(&header)?;
    let mut crc = 0;
    let mut record = vec![0u8; width * 2 + 4];
    for &i in order {
        let (code, place) = (codes.code(i as usize), codes.places[i as usize]);
        for k in 0..width {
            record[k * 2..k * 2 + 2].copy_from_slice(&code.get(k).copied().unwrap_or(0).to_be_bytes());
        }
        record[width * 2..].copy_from_slice(&place.to_be_bytes());
        crc = crate::data::crc32_on(crc, &record);
        out.write_all(&record)?;
    }
    out.write_all(&i64::from(crc).to_be_bytes())?;
    let mut f = out.into_inner().map_err(io::IntoInnerError::into_error)?;
    f.flush()?;
    f.sync()
}

// one record per text: its first place, its other readings coded the same
fn first_of_text(file: &DictionaryFile, text: &[u16], place: i32) -> bool {
    let mut first = true;
    file.for_each_of_text(text, |p| {
        if p < place {
            first = false;
        }
    });
    first
}

// `longer`'s runs, one per code length: (length, next record)
struct Longer<'a> {
    index: Arc<CodedIndex>,
    file: Arc<DictionaryFile<'a>>,
    prefix: Vec<u16>,
    runs: Vec<(usize, usize)>,
    by_length: bool,
}

impl Iterator for Longer<'_> {
    type Item = Coded;

    fn next(&mut self) -> Option<Coded> {
        let (index, file, prefix) = (&*self.index, &*self.file, &self.prefix[..]);
        // each run's head moved to a record the file has; spent runs dropped
        self.runs.retain_mut(|(n, i)| match index.next_in_run(*i, *n, prefix, file) {
            Some(at) => {
                *i = at;
                true
            }
            None => false,
        });
        let k = if self.by_length {
            0
        } else {
            // merged by code, a code's words by place: a scan of the heads, a few at most
            let codes: Vec<Vec<u16>> = self.runs.iter().map(|&(_, i)| index.code(i)).collect();
            (0..codes.len()).min_by(|&a, &b| codes[a].cmp(&codes[b]))?
        };
        let (_, i) = self.runs.get_mut(k)?;
        let word = index.word(*i, file);
        *i += 1;
        Some(word)
    }
}

/// `InBackground<CodedIndex>` for one table, or another index [T] of a merged file: the index of the merged file asked
/// last, made in place or on an executor; a later ask stops an earlier make, whose result is then dropped.
pub struct Indexing<K, T = CodedIndex> {
    asked: Option<K>,
    slot: Arc<Mutex<Slot<T>>>,
    // the last make failed, told
    fell: bool,
}

impl<K, T> Default for Indexing<K, T> {
    fn default() -> Self {
        Indexing { asked: None, slot: Arc::new(Mutex::new(Slot { asks: 0, made: None, failed: None })), fell: false }
    }
}

struct Slot<T> {
    asks: u64,
    made: Option<Arc<T>>,
    failed: Option<io::Error>,
}

fn slot<T>(s: &Mutex<Slot<T>>) -> std::sync::MutexGuard<'_, Slot<T>> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// A make's work: given whether it is still asked for, the index or what failed.
pub type MakeIndex<T = CodedIndex> = Box<dyn FnOnce(&dyn Fn() -> bool) -> io::Result<T> + Send>;

/// [MakeIndex] holding what stays on the asking thread.
pub type MakeHere<'w, T = CodedIndex> = Box<dyn FnOnce(&dyn Fn() -> bool) -> io::Result<T> + 'w>;

/// How an ask makes its index: [Make::Sent] to an executor (in place where there is none or it refuses), or
/// [Make::Here], holding what cannot cross threads.
pub enum Make<'w, T = CodedIndex> {
    Sent(MakeIndex<T>),
    Here(MakeHere<'w, T>),
}

impl<K, T: Send + Sync + 'static> Indexing<K, T> {
    /// `get`: the index made for [key] (compared by [same]), None while being made. [work] is asked once per key.
    /// A make's failure is told [on_error] on the asking thread, at this ask or the next.
    pub fn get<'w>(
        &mut self,
        key: K,
        same: impl Fn(&K, &K) -> bool,
        executor: Option<&dyn crate::store::Executor>,
        work: impl FnOnce() -> Make<'w, T>,
        on_error: &dyn Fn(io::Error),
    ) -> Option<Arc<T>> {
        if self.asked.as_ref().is_some_and(|k| same(k, &key)) {
            return self.made(on_error);
        }
        self.asked = Some(key);
        self.fell = false;
        let ask = {
            let mut s = slot(&self.slot);
            s.asks += 1;
            s.made = None;
            s.failed = None;
            s.asks
        };
        let shared = self.slot.clone();
        let still = move || slot(&shared).asks == ask;
        let shared = self.slot.clone();
        let keep = move |made: io::Result<T>| {
            let mut s = slot(&shared);
            if s.asks == ask {
                match made {
                    Ok(index) => s.made = Some(Arc::new(index)),
                    Err(e) => s.failed = Some(e),
                }
            }
        };
        match work() {
            Make::Sent(make) => {
                let run = move || {
                    if still() {
                        let made = make(&still);
                        keep(made);
                    }
                };
                match executor {
                    Some(ex) => {
                        if let Err(refused) = ex.execute(Box::new(run)) {
                            refused();
                        }
                    }
                    None => run(),
                }
            }
            Make::Here(make) => keep(make(&still)),
        }
        self.made(on_error)
    }

    fn made(&mut self, on_error: &dyn Fn(io::Error)) -> Option<Arc<T>> {
        let (made, failed) = {
            let mut s = slot(&self.slot);
            (s.made.clone(), s.failed.take())
        };
        if let Some(e) = failed {
            self.fell = true;
            on_error(io::Error::new(e.kind(), format!("coding the merged dictionaries for a table: {e}")));
        }
        made
    }

    /// The next [get](Self::get) makes again what the last could not (a full disk).
    pub fn retry(&mut self) {
        if std::mem::take(&mut self.fell) {
            self.asked = None;
        }
    }

    /// Stops a make under way, as the engines close: it writes nothing more.
    pub fn stop(&mut self) {
        self.asked = None;
        let mut s = slot(&self.slot);
        s.asks += 1;
        s.made = None;
    }
}

#[cfg(test)]
mod tests;
