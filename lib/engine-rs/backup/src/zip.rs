//! A backup as a zip: written in one order with the manifest first, so the same files give the same bytes; read front
//! to back with every entry held to the names' rules, to one item of the manifest and to the limits, every item's
//! digest checked.

use crate::limits::{
    ENTRIES, FILE_BYTES, LIMITS, RATIO, RATIO_FREE, RATIO_SLACK_WRITTEN, SMALL_BYTES, TOTAL_BYTES, entry_cap,
};
use crate::manifest::{Line, MANIFEST, Manifest, digest};
use crate::paths::{Names, to_nfc, valid_id};
use crate::{BackupError, Refusal};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use youmo_zip::{Limits, Strict, ZipError, ZipWriter, crc32_update, deflates_within};

/// Where a read's entries go (the staging); a refusal it returns ends the read.
pub trait Sink {
    /// The manifest, read and checked, before any other entry.
    fn begin(&mut self, _manifest: &Manifest) -> Result<(), Refusal> {
        Ok(())
    }
    /// `item`: the entry's item, by its place in the manifest
    fn open(&mut self, name: &str, item: usize, dir: bool) -> Result<(), Refusal>;
    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal>;
    fn close(&mut self) -> Result<(), Refusal>;
}

/// A read for its checks alone.
pub struct Discard;

impl Sink for Discard {
    fn open(&mut self, _: &str, _: usize, _: bool) -> Result<(), Refusal> {
        Ok(())
    }
    fn write(&mut self, _: &[u8]) -> Result<(), Refusal> {
        Ok(())
    }
    fn close(&mut self) -> Result<(), Refusal> {
        Ok(())
    }
}

fn refusal(e: ZipError) -> Refusal {
    match e {
        ZipError::TooBig(_) => Refusal::TooBig,
        ZipError::Name(_) => Refusal::BadPath,
        // not the file cut short: the phone could not read it
        ZipError::Io(e) if e.kind() != io::ErrorKind::UnexpectedEof => Refusal::Io,
        ZipError::Zip(_) | ZipError::Io(_) => Refusal::Corrupt { item: None },
    }
}

/// The backup in `r` read through and checked, its entries handed to `sink`; its manifest.
pub fn read(r: impl Read, sink: &mut impl Sink) -> Result<Manifest, Refusal> {
    read_with(r, sink, LIMITS)
}

pub(crate) fn read_with(r: impl Read, sink: &mut impl Sink, limits: Limits) -> Result<Manifest, Refusal> {
    // one past, so the entry too many is counted here and told apart from a size too big
    let mut z = Strict::new(r, Limits { entries: limits.entries + 1, ..limits });
    match z.next_entry() {
        Ok(Some(h)) if h.name == MANIFEST && !h.is_dir() => {}
        Err(e) => {
            let r = refusal(e);
            return Err(if matches!(r, Refusal::TooBig | Refusal::Io) { r } else { Refusal::NotABackup });
        }
        _ => return Err(Refusal::NotABackup),
    }
    let mut json = Vec::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = z.read(&mut buf).map_err(refusal)?;
        if n == 0 {
            break;
        }
        json.extend_from_slice(&buf[..n]);
        if json.len() as u64 > SMALL_BYTES.min(limits.entry_bytes) {
            return Err(Refusal::TooBig);
        }
    }
    let manifest = Manifest::parse(&json)?;
    sink.begin(&manifest)?;
    let at: HashMap<&str, usize> = manifest.items.iter().enumerate().map(|(n, i)| (i.path.as_str(), n)).collect();
    let mut lines: Vec<Vec<Line>> = vec![Vec::new(); manifest.items.len()];
    let mut names = Names::default();
    names.add(MANIFEST);
    let mut count = 1u64;
    while let Some(h) = z.next_entry().map_err(refusal)? {
        count += 1;
        if count > limits.entries {
            return Err(Refusal::TooManyEntries);
        }
        names.take(&h.name)?;
        let dir = h.is_dir();
        // the entry's own path, else the directory item it is under
        let item = at.get(h.name.as_str()).copied().filter(|&n| !manifest.items[n].is_dir() || dir).or_else(|| {
            h.name
                .match_indices('/')
                .find_map(|(i, _)| at.get(&h.name[..=i]).copied().filter(|&n| manifest.items[n].is_dir()))
        });
        let Some(item) = item else { return Err(Refusal::Corrupt { item: None }) };
        let corrupt = || Refusal::Corrupt { item: Some(manifest.items[item].path.clone()) };
        sink.open(&h.name, item, dir)?;
        let cap = entry_cap(&h.name).min(limits.entry_bytes);
        let (mut len, mut sha) = (0u64, Sha256::new());
        loop {
            let n = z.read(&mut buf).map_err(refusal)?;
            if n == 0 {
                break;
            }
            if dir {
                return Err(corrupt());
            }
            len += n as u64;
            if len > cap {
                return Err(Refusal::TooBig);
            }
            sha.update(&buf[..n]);
            sink.write(&buf[..n])?;
        }
        sink.close()?;
        lines[item].push(Line { path: h.name, len, sha256: sha.finalize().into() });
    }
    for (i, l) in manifest.items.iter().zip(lines) {
        let corrupt = || Refusal::Corrupt { item: Some(i.path.clone()) };
        let files = l.iter().filter(|l| !l.path.ends_with('/')).count() as u64;
        if l.is_empty() || i.files.is_some_and(|f| f != files) || digest(l) != i.digest {
            return Err(corrupt());
        }
    }
    Ok(manifest)
}

pub enum Source {
    Bytes(Vec<u8>),
    File(PathBuf),
    /// an empty directory
    Dir,
}

pub struct Entry {
    pub name: String,
    /// its item, by its place in the manifest
    pub item: usize,
    pub source: Source,
}

/// The groups entries are written in, each in its paths' byte order; any other last.
const ORDER: [&str; 9] = [
    "settings.json",
    "input-methods.json",
    "words/",
    "data/",
    "config/",
    "themes/",
    "layouts/",
    "clipboard/",
    "android/",
];

fn group(name: &str) -> usize {
    ORDER.iter().position(|g| if g.ends_with('/') { name.starts_with(g) } else { name == *g }).unwrap_or(ORDER.len())
}

impl Source {
    fn open(&self) -> io::Result<Box<dyn Read + '_>> {
        Ok(match self {
            Source::Bytes(b) => Box::new(&b[..]),
            Source::File(p) => Box::new(File::open(p)?),
            Source::Dir => Box::new(io::empty()),
        })
    }
}

/// A source's bytes as they were read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sum {
    len: u64,
    crc: u32,
    sha256: [u8; 32],
}

struct Hashing<R> {
    r: R,
    sha: Sha256,
    crc: u32,
    len: u64,
}

impl<R: Read> Hashing<R> {
    fn new(r: R) -> Self {
        Hashing { r, sha: Sha256::new(), crc: 0, len: 0 }
    }

    fn sum(self) -> Sum {
        Sum { len: self.len, crc: self.crc, sha256: self.sha.finalize().into() }
    }
}

impl<R: Read> Read for Hashing<R> {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let n = self.r.read(out)?;
        self.sha.update(&out[..n]);
        self.crc = crc32_update(self.crc, &out[..n]);
        self.len += n as u64;
        Ok(n)
    }
}

struct Counting<W> {
    w: W,
    n: u64,
}

impl<W: Write> Write for Counting<W> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let n = self.w.write(b)?;
        self.n += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.w.flush()
    }
}

/// `manifest` and `entries` written to `out`: names in NFC, each item's digest (and a directory item's `files`)
/// filled in; the manifest written. What it writes [read] takes; that each item is what its kind holds is the
/// caller's (`inspect` skips one that is not). Refused before a byte is written where a reader would refuse it, except a
/// zip grown past [FILE_BYTES], found at the end: the caller drops what it wrote.
pub fn write<W: Write>(out: W, mut manifest: Manifest, mut entries: Vec<Entry>) -> Result<(W, Manifest), BackupError> {
    let invalid = |what: &str| BackupError::Invalid(what.to_owned());
    if entries.len() as u64 + 1 > ENTRIES {
        return Err(BackupError::TooManyEntries);
    }
    for i in &mut manifest.items {
        i.path = to_nfc(&i.path);
        if i.id.as_deref().is_some_and(|id| !valid_id(id)) {
            return Err(invalid(&i.path));
        }
    }
    let mut names = Names::default();
    names.add(MANIFEST);
    let mut lines: Vec<Vec<Line>> = vec![Vec::new(); manifest.items.len()];
    let mut total = 0u64;
    let mut sums = Vec::with_capacity(entries.len());
    for e in &mut entries {
        e.name = to_nfc(&e.name);
        let held = manifest.items.get(e.item).is_some_and(|i| i.holds(&e.name));
        if !held || matches!(e.source, Source::Dir) != e.name.ends_with('/') {
            return Err(invalid(&e.name));
        }
        names.take(&e.name).map_err(|r| match r {
            Refusal::TooManyEntries => BackupError::TooManyEntries,
            Refusal::TooBig => BackupError::TooBig,
            _ => invalid(&e.name),
        })?;
        let mut h = Hashing::new(e.source.open()?);
        io::copy(&mut h, &mut io::sink())?;
        let sum = h.sum();
        total += sum.len;
        if sum.len > entry_cap(&e.name) || total > TOTAL_BYTES {
            return Err(BackupError::TooBig);
        }
        lines[e.item].push(Line { path: e.name.clone(), len: sum.len, sha256: sum.sha256 });
        sums.push(sum);
    }
    for (i, l) in manifest.items.iter_mut().zip(lines) {
        if l.is_empty() {
            return Err(invalid(&i.path));
        }
        if i.is_dir() {
            i.files = Some(l.iter().filter(|l| !l.path.ends_with('/')).count() as u64);
        }
        i.digest = digest(l);
    }
    let json = manifest.to_json();
    if json.len() as u64 > SMALL_BYTES || total + json.len() as u64 > TOTAL_BYTES {
        return Err(BackupError::TooBig);
    }
    // what is written is what a reader takes
    Manifest::parse(json.as_bytes()).map_err(|r| invalid(&format!("the manifest: {r:?}")))?;
    let mut planned: Vec<(Entry, Sum)> = entries.into_iter().zip(sums).collect();
    planned.sort_by(|(a, _), (b, _)| (group(&a.name), a.name.as_bytes()).cmp(&(group(&b.name), b.name.as_bytes())));
    let mut z = ZipWriter::new(Counting { w: out, n: 0 });
    z.stored(MANIFEST, json.as_bytes())?;
    for (e, sum) in planned {
        let deflates = sum.len > 0
            && (sum.len <= RATIO_FREE || deflates_within(e.source.open()?, sum.len, RATIO, RATIO_SLACK_WRITTEN)?);
        let mut h = Hashing::new(e.source.open()?);
        if deflates {
            z.deflated(&e.name, &mut h)?;
        } else {
            // nothing in it, or a bomb to a reader
            z.stored_from(&e.name, sum.len, sum.crc, &mut h)?;
        }
        // a file changed between its digest and its bytes would make a backup its own reader refuses
        if h.sum() != sum {
            return Err(io::Error::other(format!("{} changed while it was written", e.name)).into());
        }
    }
    let out = z.finish()?;
    if out.n > FILE_BYTES {
        return Err(BackupError::TooBig);
    }
    Ok((out.w, manifest))
}
