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
use std::io;
use std::sync::atomic::{AtomicU64, Ordering as Atomic};
use std::sync::{Arc, Mutex};

pub const MAGIC: i32 = 0x594d_4331;
pub const VERSION: i32 = 2;
const STOP_CHECK: i32 = 4096;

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
        if width < 1 || size < 0 {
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

    // the next record of a run from [i] whose place the file has: a place past it is a file built for another
    fn next_in_run(&self, mut i: usize, length: usize, prefix: &[u16], file: &DictionaryFile) -> Option<usize> {
        while i < self.size && self.compare(i, length, prefix).is_eq() {
            if self.place(i) < file.size {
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
    /// [wanted] said stop. Written under a name no other build takes, then renamed: two engines may build at once.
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
        let mut codes: Vec<(Vec<u16>, i32)> = Vec::new();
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
                    codes.push((code, place));
                }
            }
        }
        if !wanted() {
            return Ok(None);
        }
        codes.sort_by(|a, b| a.0.len().cmp(&b.0.len()).then_with(|| a.0.cmp(&b.0)).then(a.1.cmp(&b.1)));
        let dest = dir.file(name);
        static BUILDS: AtomicU64 = AtomicU64::new(0);
        let temp = dest.beside(&format!(".{}-{}.tmp", std::process::id(), BUILDS.fetch_add(1, Atomic::SeqCst)));
        let written = write(&*temp, key, &codes).and_then(|()| {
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

fn write(temp: &dyn LogFile, key: &str, codes: &[(Vec<u16>, i32)]) -> io::Result<()> {
    let width = codes.iter().map(|(c, _)| c.len()).max().unwrap_or(0).max(1);
    let count = i32::try_from(codes.len()).map_err(|_| io::Error::other("too many words to index"))?;
    let mut out = Vec::with_capacity(header_size(key) + codes.len() * (width * 2 + 4) + 8);
    out.extend_from_slice(&MAGIC.to_be_bytes());
    out.extend_from_slice(&VERSION.to_be_bytes());
    out.extend_from_slice(&(key.len() as u16).to_be_bytes());
    out.extend_from_slice(key.as_bytes());
    out.extend_from_slice(&(width as i32).to_be_bytes());
    out.extend_from_slice(&count.to_be_bytes());
    let start = out.len();
    for (code, place) in codes {
        for k in 0..width {
            out.extend_from_slice(&code.get(k).copied().unwrap_or(0).to_be_bytes());
        }
        out.extend_from_slice(&place.to_be_bytes());
    }
    let crc = i64::from(crate::data::crc32(&out[start..]));
    out.extend_from_slice(&crc.to_be_bytes());
    temp.delete();
    let mut f = temp.create()?;
    f.write_all(&out)?;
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

/// `InBackground<CodedIndex>` for one table: the index of the merged file asked last, made in place or on an
/// executor; a later ask stops an earlier make, whose result is then dropped.
#[derive(Default)]
pub struct Indexing<K> {
    asked: Option<K>,
    slot: Arc<Mutex<Slot>>,
}

#[derive(Default)]
struct Slot {
    asks: u64,
    made: Option<Arc<CodedIndex>>,
    failed: Option<io::Error>,
}

fn slot(s: &Mutex<Slot>) -> std::sync::MutexGuard<'_, Slot> {
    s.lock().unwrap_or_else(|e| e.into_inner())
}

/// A make's work: given whether it is still asked for, the index or what failed.
pub type MakeIndex = Box<dyn FnOnce(&dyn Fn() -> bool) -> io::Result<CodedIndex> + Send>;

/// [MakeIndex] holding what stays on the asking thread.
pub type MakeHere<'w> = Box<dyn FnOnce(&dyn Fn() -> bool) -> io::Result<CodedIndex> + 'w>;

/// How an ask makes its index: [Make::Sent] to an executor (in place where there is none or it refuses), or
/// [Make::Here], holding what cannot cross threads.
pub enum Make<'w> {
    Sent(MakeIndex),
    Here(MakeHere<'w>),
}

impl<K> Indexing<K> {
    /// `get`: the index made for [key] (compared by [same]), None while being made. [work] is asked once per key.
    /// A make's failure is told [on_error] on the asking thread, at this ask or the next.
    pub fn get<'w>(
        &mut self,
        key: K,
        same: impl Fn(&K, &K) -> bool,
        executor: Option<&dyn crate::store::Executor>,
        work: impl FnOnce() -> Make<'w>,
        on_error: &dyn Fn(io::Error),
    ) -> Option<Arc<CodedIndex>> {
        if self.asked.as_ref().is_some_and(|k| same(k, &key)) {
            return self.made(on_error);
        }
        self.asked = Some(key);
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
        let keep = move |made: io::Result<CodedIndex>| {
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

    fn made(&self, on_error: &dyn Fn(io::Error)) -> Option<Arc<CodedIndex>> {
        let (made, failed) = {
            let mut s = slot(&self.slot);
            (s.made.clone(), s.failed.take())
        };
        if let Some(e) = failed {
            on_error(io::Error::new(e.kind(), format!("coding the merged dictionaries for a table: {e}")));
        }
        made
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
