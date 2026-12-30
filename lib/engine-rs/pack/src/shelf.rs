//! The imported packs and their import (ime-core's `PackShelf`). A pack is `root/<id>/<generation>/`;
//! `root/<id>/current` names the one in use. An import copies into staging, checking every byte against the signed
//! manifest, then renames it and replaces `current` atomically, so a kill at any point leaves the old pack in use;
//! [Shelf::load] deletes leftovers. The replaced generation stays till [Shelf::sweep], since the host still reads it
//! until restarted. A `verified` or `damaged` file in a generation records [Shelf::verify]'s result.

use crate::ed25519;
use crate::manifest::{self, Manifest, PackKind, Requirement};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use youmo_zip::{ZipError, ZipStream};

pub const CURRENT: &str = "current";
pub const VERIFIED: &str = "verified";
pub const DAMAGED: &str = "damaged";
/// Read through again after this (at a start, charging).
pub const VERIFY_EVERY_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const CLOCK_SLACK_MS: i64 = 24 * 60 * 60 * 1000;
const STAGING: &str = ".staging-";
/// How long what an import stages may be one under way in another process.
const STAGING_FRESH: Duration = Duration::from_secs(30 * 60);
const BUFFER: usize = 1 << 16;
/// [Refusal::BadFile]'s file where it is not one the manifest lists.
pub const UNLISTED: &str = "?";
/// Kept free beyond a pack's size: the phone's own need, the engine's user files growing.
pub const DEFAULT_MARGIN: u64 = 32 << 20;

/// Why a phone cannot run a pack's engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Cpu,
    Memory,
    Runtime,
}

/// What the platform answers: the time, the room left on the pack's storage, whether this phone runs an engine.
pub trait Ports: Send + Sync {
    fn now_ms(&self) -> i64;
    fn free_space(&self, dir: &Path) -> u64;
    fn refusal(&self, engine: &str) -> Option<Reason>;
    /// For the platform's log; nothing of the user's is in it.
    fn log(&self, _line: &str) {}
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Missing,
    Ready(Manifest),
    NeedsUpdate(Manifest),
    NeedsNewerApp(Manifest),
    Damaged(Manifest),
}

impl Status {
    pub fn manifest(&self) -> Option<&Manifest> {
        match self {
            Status::Missing => None,
            Status::Ready(m) | Status::NeedsUpdate(m) | Status::NeedsNewerApp(m) | Status::Damaged(m) => Some(m),
        }
    }
}

/// When a pack last read through whole at [verified_at], none for never, is to be read through again.
pub fn verify_due(verified_at: Option<i64>, now: i64) -> VerifyDue {
    let Some(at) = verified_at else { return VerifyDue::Unverified };
    // a time the clock has not reached: the clock was set back; saturating, [at] a file's and maybe any value
    if now.saturating_sub(at) > VERIFY_EVERY_MS || at > now.saturating_add(CLOCK_SLACK_MS) {
        VerifyDue::Stale
    } else {
        VerifyDue::None
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerifyDue {
    None,
    /// The first start after an import.
    Unverified,
    /// Or at a time the clock has not reached.
    Stale,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No manifest and signature first, or a manifest that does not read.
    NotAPack(String),
    /// The manifest's name of its key.
    BadSignature(String),
    BadFile(String),
    Incompatible(Manifest),
    NoSpace {
        need: u64,
        free: u64,
    },
    Unreadable(String),
    Unsupported(Manifest, Reason),
}

/// What importing would replace: another engine in the slot, or the same engine at a lower version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Replacing {
    pub installed: Manifest,
    pub cross_engine: bool,
    pub older: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportResult {
    Imported { manifest: Manifest, replaced: Option<Manifest> },
    AlreadyThere(Manifest),
    Refused(Refusal),
}

#[derive(Clone)]
struct Held {
    status: Status,
    dir: Option<PathBuf>,
    verified_at: Option<i64>,
    /// What kept a pack there from being ready, for the log.
    why: Option<String>,
}

const MISSING: Held = Held { status: Status::Missing, dir: None, verified_at: None, why: None };

enum Current {
    None,
    Unreadable(io::Error),
    Named(String),
}

/// Not intact: the file, and what is wrong with it.
enum ReadThrough {
    Intact,
    Damaged(String),
    Unknown(String),
}

/// The signed head (manifest, signature) checked against the keys and the build's requirements.
#[derive(Clone)]
pub struct Checker {
    trusted: Vec<[u8; 32]>,
    requirements: BTreeMap<PackKind, Requirement>,
}

impl Checker {
    pub fn new(trusted: Vec<[u8; 32]>, requirements: BTreeMap<PackKind, Requirement>) -> Result<Checker, String> {
        if trusted.is_empty() {
            return Err("no trusted key".into());
        }
        if PackKind::ALL.iter().any(|k| !requirements.contains_key(k)) {
            return Err("a requirement for each pack".into());
        }
        Ok(Checker { trusted, requirements })
    }

    pub fn signed(&self, manifest: &[u8], signature: &[u8]) -> bool {
        self.trusted.iter().any(|k| ed25519::verify(k, manifest, signature))
    }

    pub fn judge(&self, m: &Manifest) -> Status {
        let needed = &self.requirements[&m.kind];
        if needed.needs_newer_app(m) {
            Status::NeedsNewerApp(m.clone())
        } else if needed.needs_update(m) {
            Status::NeedsUpdate(m.clone())
        } else {
            Status::Ready(m.clone())
        }
    }

    pub fn requirement(&self, kind: PackKind) -> &Requirement {
        &self.requirements[&kind]
    }

    // manifest and signature, the first two entries; what the manifest says is read only once it is known to be ours
    fn head<R: Read>(&self, zip: &mut ZipStream<R>) -> Result<(Manifest, Vec<u8>, Vec<u8>), Refusal> {
        let bytes = head(zip, manifest::NAME, manifest::MAX_BYTES)?;
        let signature = head(zip, manifest::SIGNATURE, ed25519::SIGNATURE_SIZE)?;
        if !self.signed(&bytes, &signature) {
            let key = Manifest::parse(&bytes).map(|m| m.key).unwrap_or_default();
            return Err(Refusal::BadSignature(shown(&key)));
        }
        let m = Manifest::parse(&bytes).map_err(Refusal::NotAPack)?;
        Ok((m, bytes, signature))
    }

    /// A pack file's signed head read and judged, nothing written yet: the caller looks at the manifest (kind, size,
    /// version) before [Checking::write_to] reads every file through.
    pub fn begin(&self, path: &Path) -> Result<Checking, Refusal> {
        self.begin_file(File::open(path).map_err(|e| Refusal::Unreadable(e.to_string()))?)
    }

    /// The same of a file already open (a document picker's, which may have no path of its own), read from where it is.
    pub fn begin_file(&self, file: File) -> Result<Checking, Refusal> {
        let mut zip = ZipStream::new(file);
        let (m, bytes, signature) = self.head(&mut zip)?;
        if !matches!(self.judge(&m), Status::Ready(_)) {
            return Err(Refusal::Incompatible(m));
        }
        Ok(Checking { zip, m, bytes, signature })
    }

    /// An installed pack's own manifest, its signature checked again by this build's keys: what a pack written
    /// by an earlier build (one trusting another key) says, before the engine maps it.
    pub fn installed(&self, path: &Path) -> Result<Manifest, Refusal> {
        self.installed_in(&crate::DataSource::open(path).map_err(|e| Refusal::Unreadable(e.to_string()))?)
    }

    /// The same of a pack already open, as one lying in an app's package.
    pub fn installed_in(&self, source: &crate::DataSource) -> Result<Manifest, Refusal> {
        let unreadable = |e: io::Error| Refusal::Unreadable(e.to_string());
        let entry = |name: &str, max: usize| -> Result<Vec<u8>, Refusal> {
            let (file, r) = source.open_region(name).map_err(|e| match e.kind() {
                io::ErrorKind::NotFound | io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput => {
                    Refusal::NotAPack(format!("no {name}"))
                }
                // no descriptor left, say: the pack may be good
                _ => unreadable(e),
            })?;
            if r.length > max as u64 {
                return Err(Refusal::NotAPack(format!("{name} too large")));
            }
            let mut out = vec![0u8; r.length as usize];
            crate::source::read_exact_at(&file, &mut out, r.offset).map_err(unreadable)?;
            Ok(out)
        };
        let bytes = entry(manifest::NAME, manifest::MAX_BYTES)?;
        let signature = entry(manifest::SIGNATURE, ed25519::SIGNATURE_SIZE)?;
        if !self.signed(&bytes, &signature) {
            return Err(Refusal::BadSignature(shown(&Manifest::parse(&bytes).map(|m| m.key).unwrap_or_default())));
        }
        Manifest::parse(&bytes).map_err(Refusal::NotAPack)
    }

    /// A pack file read through as an import reads it, nothing written.
    pub fn check_file(&self, path: &Path) -> Result<Manifest, Refusal> {
        let mut c = self.begin(path)?;
        copy_files(&mut c.zip, &c.m, Out::None, &mut |_, _| true)?;
        Ok(c.m)
    }
}

/// A pack whose head checked: [write_to] reads the rest.
pub struct Checking {
    zip: ZipStream<File>,
    m: Manifest,
    bytes: Vec<u8>,
    signature: Vec<u8>,
}

impl Checking {
    pub fn manifest(&self) -> &Manifest {
        &self.m
    }

    /// Every file read through and checked, the pack written to [out] as this build makes packs (every entry
    /// STORED, to be mapped in place) whatever zip it came as: a pack zipped again with compression takes where
    /// Android's import takes it. Nothing left at [out] if it is refused.
    pub fn write_to(self, out: &Path) -> Result<Manifest, Refusal> {
        self.write_watched(out, &mut |_, _| true)
    }

    /// [write_to], [progress] told the bytes copied and their total: false stops it, refused as Unreadable.
    pub fn write_watched(
        mut self,
        out: &Path,
        progress: &mut dyn FnMut(u64, u64) -> bool,
    ) -> Result<Manifest, Refusal> {
        let r = self.write(out, progress);
        if r.is_err() {
            let _ = fs::remove_file(out);
        }
        r.map(|()| self.m)
    }

    fn write(&mut self, out: &Path, progress: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), Refusal> {
        let io = |e: io::Error| Refusal::Unreadable(e.to_string());
        let mut w = StoredWriter::create(out).map_err(io)?;
        for (name, data) in [(manifest::NAME, &self.bytes), (manifest::SIGNATURE, &self.signature)] {
            w.begin(name, data.len() as u64).map_err(io)?;
            w.write(data).map_err(io)?;
            w.end().map_err(io)?;
        }
        copy_files(&mut self.zip, &self.m, Out::Zip(&mut w), progress)?;
        w.finish().map_err(io)
    }
}

/// Text from a pack (a key's name) as it may be shown or logged: no control or direction marks, not long.
pub fn shown(s: &str) -> String {
    let bidi =
        |c: char| matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{061C}');
    let clean: String = s.chars().filter(|&c| !c.is_control() && !bidi(c)).take(64).collect();
    if clean.chars().count() < s.chars().count() { format!("{clean}…") } else { clean }
}

// where an import's files go: nowhere (a check), a staging directory, or a pack rewritten STORED
enum Out<'a> {
    None,
    Dir(&'a Path),
    Zip(&'a mut StoredWriter),
}

/// A zip of STORED entries as the pack build writes one: each local header's CRC filled in once its bytes are written.
struct StoredWriter {
    file: io::BufWriter<File>,
    at: u64,
    entries: Vec<(String, u64, u32, u32)>,
    open: Option<(u64, u32)>,
}

impl StoredWriter {
    fn create(path: &Path) -> io::Result<StoredWriter> {
        Ok(StoredWriter { file: io::BufWriter::new(File::create(path)?), at: 0, entries: Vec::new(), open: None })
    }

    fn put(&mut self, b: &[u8]) -> io::Result<()> {
        self.file.write_all(b)?;
        self.at += b.len() as u64;
        Ok(())
    }

    fn begin(&mut self, name: &str, size: u64) -> io::Result<()> {
        let size = u32::try_from(size).map_err(|_| io::Error::other("a file past 4 GB"))?;
        self.entries.push((name.to_string(), self.at, size, 0));
        let mut h = Vec::with_capacity(30 + name.len());
        h.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        // version 2.0, flags: UTF-8 names, STORED, no time
        h.extend_from_slice(&[20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]);
        h.extend_from_slice(&0u32.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&size.to_le_bytes());
        h.extend_from_slice(&name_len(name)?.to_le_bytes());
        h.extend_from_slice(&0u16.to_le_bytes());
        h.extend_from_slice(name.as_bytes());
        self.put(&h)?;
        self.open = Some((0, 0));
        Ok(())
    }

    fn write(&mut self, b: &[u8]) -> io::Result<()> {
        if let Some((n, crc)) = self.open.as_mut() {
            *n += b.len() as u64;
            *crc = youmo_zip::crc32_update(*crc, b);
        }
        self.put(b)
    }

    fn end(&mut self) -> io::Result<()> {
        use std::io::{Seek, SeekFrom};
        let (_, crc) = self.open.take().unwrap_or_default();
        let last = self.entries.last_mut().ok_or_else(|| io::Error::other("no entry"))?;
        last.3 = crc;
        let at = last.1 + 14;
        self.file.seek(SeekFrom::Start(at))?;
        self.file.write_all(&crc.to_le_bytes())?;
        self.file.seek(SeekFrom::Start(self.at))?;
        Ok(())
    }

    fn finish(mut self) -> io::Result<()> {
        let dir_at = self.at;
        let entries = std::mem::take(&mut self.entries);
        for (name, offset, size, crc) in &entries {
            let mut c = Vec::with_capacity(46 + name.len());
            c.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            c.extend_from_slice(&[20, 0, 20, 0, 0, 8, 0, 0, 0, 0, 0x21, 0]);
            c.extend_from_slice(&crc.to_le_bytes());
            c.extend_from_slice(&size.to_le_bytes());
            c.extend_from_slice(&size.to_le_bytes());
            c.extend_from_slice(&name_len(name)?.to_le_bytes());
            c.extend_from_slice(&[0; 8]);
            c.extend_from_slice(&[0; 4]);
            let offset = u32::try_from(*offset).map_err(|_| io::Error::other("a pack past 4 GB"))?;
            c.extend_from_slice(&offset.to_le_bytes());
            c.extend_from_slice(name.as_bytes());
            self.put(&c)?;
        }
        let count = u16::try_from(entries.len()).map_err(|_| io::Error::other("too many files"))?;
        let mut e = Vec::with_capacity(22);
        e.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        e.extend_from_slice(&[0; 4]);
        e.extend_from_slice(&count.to_le_bytes());
        e.extend_from_slice(&count.to_le_bytes());
        let len = u32::try_from(self.at - dir_at).map_err(|_| io::Error::other("a directory past 4 GB"))?;
        e.extend_from_slice(&len.to_le_bytes());
        e.extend_from_slice(&u32::try_from(dir_at).map_err(|_| io::Error::other("a pack past 4 GB"))?.to_le_bytes());
        e.extend_from_slice(&[0, 0]);
        self.put(&e)?;
        let file = self.file.into_inner().map_err(|e| e.into_error())?;
        file.sync_all()
    }
}

fn name_len(name: &str) -> io::Result<u16> {
    u16::try_from(name.len()).map_err(|_| io::Error::other("a file name past 64 KB"))
}

// [within]: what of the pack was being read, damaged where the zip ends in it
fn from_zip(e: ZipError, within: &str) -> Refusal {
    match e {
        e if e.cut() => Refusal::BadFile(within.into()),
        ZipError::Zip(m) => Refusal::Unreadable(m),
        ZipError::Io(e) => Refusal::Unreadable(e.to_string()),
        ZipError::Name(m) => Refusal::NotAPack(m),
        ZipError::TooBig(m) => Refusal::Unreadable(m),
    }
}

fn head<R: Read>(zip: &mut ZipStream<R>, name: &str, max: usize) -> Result<Vec<u8>, Refusal> {
    let Some(entry) = zip.next_entry().map_err(|e| from_zip(e, name))? else {
        // cut after the manifest; what ends before it may be any file
        let cut = name != manifest::NAME && zip.cut();
        return Err(if cut { Refusal::BadFile(name.into()) } else { Refusal::NotAPack("empty".into()) });
    };
    if entry.name != name {
        return Err(Refusal::NotAPack(format!("no {name}")));
    }
    let mut out = Vec::new();
    let mut buf = vec![0u8; BUFFER];
    loop {
        let n = zip.read(&mut buf).map_err(|e| from_zip(e, name))?;
        if n == 0 {
            break;
        }
        out.extend_from_slice(&buf[..n]);
        if out.len() > max {
            return Err(Refusal::NotAPack(format!("{name} too large")));
        }
    }
    Ok(out)
}

// every listed file once, nothing else; each hashed as read, written under [staging] if given
fn copy_files<R: Read>(
    zip: &mut ZipStream<R>,
    m: &Manifest,
    mut to: Out<'_>,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<(), Refusal> {
    let listed: BTreeMap<&str, &manifest::Entry> = m.files.iter().map(|e| (e.path.as_str(), e)).collect();
    let mut seen = HashSet::new();
    let mut buf = vec![0u8; BUFFER];
    let mut copied = 0u64;
    let total = m.size();
    loop {
        let due = || m.files.iter().find(|f| !seen.contains(f.path.as_str())).map_or(UNLISTED, |f| &f.path);
        let Some(entry) = zip.next_entry().map_err(|e| from_zip(e, due()))? else { break };
        if entry.is_dir() {
            // a directory holds nothing: one that inflates to anything is refused before it is read through
            if zip.read(&mut buf).map_err(|e| from_zip(e, UNLISTED))? != 0 {
                return Err(Refusal::BadFile(UNLISTED.into()));
            }
            continue;
        }
        // the name is not shown: it is the sender's, unsigned
        let file = *listed.get(entry.name.as_str()).ok_or_else(|| Refusal::BadFile(UNLISTED.into()))?;
        if !seen.insert(file.path.as_str()) {
            return Err(Refusal::BadFile(file.path.clone()));
        }
        let io = |e: io::Error| Refusal::Unreadable(e.to_string());
        let mut out = match &mut to {
            Out::Dir(dir) => {
                let target = dir.join(&file.path);
                if let Some(parent) = target.parent() {
                    fs::create_dir_all(parent).map_err(io)?;
                }
                Some(File::create(&target).map_err(io)?)
            }
            Out::Zip(w) => {
                w.begin(&file.path, file.size).map_err(io)?;
                None
            }
            Out::None => None,
        };
        let mut digest = Sha256::new();
        let mut size = 0u64;
        loop {
            // a file's bytes changed after it was made fail the zip's CRC before the hash: the same file wrong
            let n = match zip.read(&mut buf) {
                Ok(n) => n,
                Err(ZipError::Io(e)) if e.kind() != io::ErrorKind::UnexpectedEof => {
                    return Err(Refusal::Unreadable(e.to_string()));
                }
                Err(_) => return Err(Refusal::BadFile(file.path.clone())),
            };
            if n == 0 {
                break;
            }
            size += n as u64;
            // no more than it says: a pack cannot fill the storage past its size
            if size > file.size {
                return Err(Refusal::BadFile(file.path.clone()));
            }
            digest.update(&buf[..n]);
            if let Some(out) = out.as_mut() {
                out.write_all(&buf[..n]).map_err(io)?;
            }
            if let Out::Zip(w) = &mut to {
                w.write(&buf[..n]).map_err(io)?;
            }
            copied += n as u64;
            if !progress(copied, total) {
                return Err(Refusal::Unreadable("stopped".into()));
            }
        }
        if let Some(out) = out {
            out.sync_all().map_err(io)?;
        }
        if let Out::Zip(w) = &mut to {
            w.end().map_err(io)?;
        }
        if size != file.size || manifest::hex(&digest.finalize()) != file.sha256 {
            return Err(Refusal::BadFile(file.path.clone()));
        }
    }
    if let Some(missing) = m.files.iter().find(|f| !seen.contains(f.path.as_str())) {
        return Err(Refusal::BadFile(missing.path.clone()));
    }
    Ok(())
}

pub struct Shelf {
    root: PathBuf,
    checker: Checker,
    margin: u64,
    ports: Box<dyn Ports>,
    state: RwLock<BTreeMap<PackKind, Held>>,
    // the Kotlin class's monitor: load, tidy, sweep, import and the end of a verify, one at a time
    lock: Mutex<()>,
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut f = File::create(path)?;
    f.write_all(bytes)?;
    f.sync_all()
}

/// `fsync` on the directory opened read-only, as Linux allows; false where the system refuses.
pub fn sync_directory(dir: &Path) -> bool {
    File::open(dir).and_then(|d| d.sync_all()).is_ok()
}

/// The first `g<ms>-<n>` from [n] not in [dir]: the replaced generations stay till [Shelf::sweep], and a rename
/// onto one of them fails; the ports' clock can stand still and the wall clock ticks in microseconds here.
pub(crate) fn fresh_generation(dir: &Path, ms: i64, mut n: u128) -> PathBuf {
    loop {
        let g = dir.join(format!("g{ms}-{n}"));
        if !g.exists() {
            return g;
        }
        n += 1;
    }
}

#[cfg(test)]
type RenameHook = Option<Box<dyn Fn(&Path)>>;

#[cfg(test)]
thread_local! {
    /// A test's hook: what takes an import's generation name between its choice and the rename.
    pub(crate) static BEFORE_RENAME: std::cell::RefCell<RenameHook> = const { std::cell::RefCell::new(None) };
}

fn nanos() -> u128 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)
}

impl Shelf {
    pub fn new(root: PathBuf, checker: Checker, margin: u64, ports: Box<dyn Ports>) -> Shelf {
        let state = PackKind::ALL.into_iter().map(|k| (k, MISSING)).collect();
        Shelf { root, checker, margin, ports, state: RwLock::new(state), lock: Mutex::new(()) }
    }

    fn held(&self, kind: PackKind) -> Held {
        self.state.read().unwrap_or_else(|p| p.into_inner())[&kind].clone()
    }

    fn set(&self, kind: PackKind, held: Held) {
        self.state.write().unwrap_or_else(|p| p.into_inner()).insert(kind, held);
    }

    fn guard(&self) -> std::sync::MutexGuard<'_, ()> {
        self.lock.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn status(&self, kind: PackKind) -> Status {
        self.held(kind).status
    }

    pub fn dir(&self, kind: PackKind) -> Option<PathBuf> {
        self.held(kind).dir
    }

    /// None if not read through since its import.
    pub fn verified_at(&self, kind: PackKind) -> Option<i64> {
        self.held(kind).verified_at
    }

    pub fn installed(&self, kind: PackKind) -> Option<Manifest> {
        self.held(kind).status.manifest().cloned()
    }

    /// Once after import (the copy was checked as written, not as kept), then every [VERIFY_EVERY_MS].
    pub fn due(&self, kind: PackKind) -> VerifyDue {
        let held = self.held(kind);
        if !matches!(held.status, Status::Ready(_)) {
            return VerifyDue::None;
        }
        verify_due(held.verified_at, self.ports.now_ms())
    }

    /// Reads which packs are there; manifests checked against the keys, files by size only ([Shelf::verify] reads
    /// them later). With [tidy] false the leftovers stay for [Shelf::tidy].
    pub fn load(&self, tidy: bool) {
        let _g = self.guard();
        for kind in PackKind::ALL {
            let held = self.load_one(kind);
            self.set(kind, held);
        }
        if tidy {
            self.tidy_locked();
        }
    }

    pub fn tidy(&self) {
        let _g = self.guard();
        self.tidy_locked();
    }

    fn tidy_locked(&self) {
        for kind in PackKind::ALL {
            let dir = self.root.join(kind.id());
            // a pointer that cannot be read now (an I/O error): nothing deleted
            let current = match current_of(&dir) {
                Current::Unreadable(_) => continue,
                Current::Named(n) => Some(n),
                Current::None => None,
            };
            delete(&dir, names(&dir), current.as_deref());
        }
    }

    /// What an import replaced, once its readers moved to the new one (the host restarted). Nothing while another process
    /// may be importing: the next start's [Shelf::tidy] does it.
    pub fn sweep(&self) {
        let _g = self.guard();
        for kind in PackKind::ALL {
            let dir = self.root.join(kind.id());
            // listed before the look at what is staged and at the pointer: one another process is installing is then either
            // still staged or the one in use
            let there = names(&dir);
            if names(&dir).iter().any(|n| n.starts_with(STAGING) && fresh(&dir.join(n))) {
                continue;
            }
            match current_of(&dir) {
                Current::Named(current) => delete(&dir, there, Some(&current)),
                // a first import cut short
                Current::None => delete(&dir, there, None),
                // nothing is known to be unused
                Current::Unreadable(_) => {}
            }
        }
    }

    fn load_one(&self, kind: PackKind) -> Held {
        let dir = self.root.join(kind.id());
        let current = match current_of(&dir) {
            Current::Named(n) => n,
            Current::None => return MISSING,
            Current::Unreadable(e) => return Held { why: Some(format!("{CURRENT}: {e}")), ..MISSING },
        };
        let generation = dir.join(current);
        // unreadable, unsigned or unparsable: as good as none, imported anew
        let read = || -> Result<Manifest, String> {
            let file = |name: &str| fs::read(generation.join(name)).map_err(|e| format!("{name}: {e}"));
            let (bytes, signature) = (file(manifest::NAME)?, file(manifest::SIGNATURE)?);
            let m = Manifest::parse(&bytes)?;
            if !self.checker.signed(&bytes, &signature) {
                return Err("not signed by a key of ours".into());
            }
            if m.kind != kind { Err("another kind's".into()) } else { Ok(m) }
        };
        let m = match read() {
            Ok(m) => m,
            Err(why) => return Held { why: Some(why), ..MISSING },
        };
        let wrong = |f: &manifest::Entry| match fs::metadata(generation.join(&f.path)) {
            Err(e) => Some(format!("{}: {e}", f.path)),
            Ok(md) if !md.is_file() || md.len() != f.size => Some(format!("{}: {} bytes", f.path, md.len())),
            Ok(_) => None,
        };
        let marked = generation.join(DAMAGED).exists().then(|| "marked damaged".to_string());
        if let Some(why) = marked.or_else(|| m.files.iter().find_map(wrong)) {
            return Held { status: Status::Damaged(m), why: Some(why), ..MISSING };
        }
        let status = self.checker.judge(&m);
        if !matches!(status, Status::Ready(_)) {
            return Held { status, ..MISSING };
        }
        // unreadable or half written (a power cut): read through again
        let verified_at = fs::read_to_string(generation.join(VERIFIED)).ok().and_then(|t| t.trim().parse().ok());
        Held { status, dir: Some(generation), verified_at, why: None }
    }

    /// Hashes [kind]'s files in use against its manifest; a change marks it Damaged (true), a match marks it
    /// verified. An I/O error other than absence says nothing: retried at the next due. Not under the lock (it is
    /// long): an import meanwhile is left as it is.
    pub fn verify(&self, kind: PackKind) -> bool {
        let held = self.held(kind);
        let (Status::Ready(m), Some(generation)) = (&held.status, &held.dir) else { return false };
        let read = read_through(m, generation, &mut |_, _| {});
        let _g = self.guard();
        // an import came between: what was read is no longer what is used
        if self.held(kind).dir.as_ref() != Some(generation) {
            return false;
        }
        match read {
            ReadThrough::Damaged(why) => {
                // not written: the next verify finds it again
                let _ = write_synced(&generation.join(DAMAGED), b"damaged");
                self.set(kind, Held { status: Status::Damaged(m.clone()), why: Some(why), ..MISSING });
                return true;
            }
            ReadThrough::Intact => {
                let at = self.mark_verified(generation);
                self.set(kind, Held { verified_at: Some(at), ..held.clone() });
            }
            ReadThrough::Unknown(_) => {}
        }
        false
    }

    // not written (the storage refusing): the next start reads it through again
    fn mark_verified(&self, generation: &Path) -> i64 {
        let now = self.ports.now_ms();
        let _ = write_synced(&generation.join(VERIFIED), now.to_string().as_bytes());
        now
    }

    pub fn usable(&self, m: &Manifest) -> bool {
        matches!(self.checker.judge(m), Status::Ready(_))
    }

    /// None where nothing would be replaced, or [Shelf::import] would refuse [m] (nothing to ask about).
    pub fn replacing(&self, m: &Manifest) -> Option<Replacing> {
        if !self.usable(m) || self.ports.refusal(&m.engine).is_some() {
            return None;
        }
        let installed = self.installed(m.kind).filter(|i| !i.same_as(m))?;
        let cross_engine = installed.engine != m.engine;
        let older = !cross_engine && m.version < installed.version;
        Some(Replacing { installed, cross_engine, older })
    }

    /// Only the head read and checked as ours; None where an import would refuse it.
    pub fn manifest_of(&self, input: impl Read) -> Option<Manifest> {
        self.checker.head(&mut ZipStream::new(input)).ok().map(|(m, _, _)| m)
    }

    /// Imports the zip [input] reads (manifest, signature, files); nothing in use changes unless all of it checks.
    pub fn import(&self, input: impl Read, progress: &mut dyn FnMut(u64, u64)) -> ImportResult {
        let _g = self.guard();
        match self.import_zip(&mut ZipStream::new(input), progress) {
            Ok(r) => r,
            Err(why) => ImportResult::Refused(why),
        }
    }

    fn import_zip<R: Read>(
        &self,
        zip: &mut ZipStream<R>,
        progress: &mut dyn FnMut(u64, u64),
    ) -> Result<ImportResult, Refusal> {
        let (m, bytes, signature) = self.checker.head(zip)?;
        if !matches!(self.checker.judge(&m), Status::Ready(_)) {
            return Err(Refusal::Incompatible(m));
        }
        if let Some(r) = self.ports.refusal(&m.engine) {
            return Err(Refusal::Unsupported(m, r));
        }
        let held = self.held(m.kind);
        let installed = held.status.manifest().cloned();
        // the same pack: nothing copied if its files still hash right; else (or unreadable) copied anew to mend it
        let mut why = held.why.clone();
        if let (Status::Ready(before), Some(generation)) = (&held.status, &held.dir)
            && before.same_as(&m)
        {
            match read_through(before, generation, progress) {
                ReadThrough::Intact => {
                    let at = self.mark_verified(generation);
                    self.set(m.kind, Held { verified_at: Some(at), ..held.clone() });
                    return Ok(ImportResult::AlreadyThere(m));
                }
                ReadThrough::Damaged(w) | ReadThrough::Unknown(w) => why = Some(w),
            }
        }
        if let Some(why) = why {
            let there = installed.as_ref().map_or("unread".to_string(), |i| format!("v{}", i.version));
            self.ports.log(&format!(
                "pack import: {} v{} copied, the one there ({there}) not used: {why}",
                m.kind.id(),
                m.version
            ));
        }
        let dir = self.room_for(&m)?;
        let staging = dir.join(format!("{STAGING}{}", nanos()));
        // there from before the rename till `current` names the new one, for another process's [Shelf::sweep]
        let installing = staging.with_extension("installing");
        let mut unused: Option<PathBuf> = None;
        let result = (|| -> Result<(), Refusal> {
            let io = |e: io::Error| Refusal::Unreadable(e.to_string());
            fs::create_dir_all(&staging).map_err(io)?;
            let mut told = |copied, total| {
                progress(copied, total);
                true
            };
            copy_files(zip, &m, Out::Dir(&staging), &mut told)?;
            write_synced(&staging.join(manifest::NAME), &bytes).map_err(io)?;
            write_synced(&staging.join(manifest::SIGNATURE), &signature).map_err(io)?;
            let ms = self.ports.now_ms();
            let generation = fresh_generation(&dir, ms, nanos() % 1_000_000);
            File::create(&installing).map_err(io)?;
            #[cfg(test)]
            BEFORE_RENAME.with_borrow(|hook| hook.as_ref().map(|h| h(&generation)));
            youmo_os_file::rename(&staging, &generation).map_err(io)?;
            // only now ours: a failed rename leaves whatever took the name, maybe the pack in use
            unused = Some(generation.clone());
            // or a power cut could leave `current` naming a generation whose rename was lost
            sync_directory(&dir);
            let pointer = dir.join(format!("{CURRENT}.tmp"));
            write_synced(&pointer, generation.file_name().unwrap_or_default().as_encoded_bytes()).map_err(io)?;
            // the one step that changes which pack is used
            youmo_os_file::rename(&pointer, dir.join(CURRENT)).map_err(io)?;
            unused = None;
            sync_directory(&dir);
            // not marked verified: read through at the next start; the old generation kept till [sweep]
            self.set(m.kind, Held { status: Status::Ready(m.clone()), dir: Some(generation), ..MISSING });
            Ok(())
        })();
        if staging.exists() {
            let _ = fs::remove_dir_all(&staging);
        }
        if let Some(u) = unused.filter(|u| u.exists()) {
            let _ = fs::remove_dir_all(u);
        }
        let _ = fs::remove_file(&installing);
        result.map(|()| ImportResult::Imported { manifest: m, replaced: installed })
    }

    fn room_for(&self, m: &Manifest) -> Result<PathBuf, Refusal> {
        let dir = self.root.join(m.kind.id());
        fs::create_dir_all(&dir).map_err(|e| Refusal::Unreadable(format!("cannot make {}: {e}", dir.display())))?;
        let need = m.size() + self.margin;
        let free = self.ports.free_space(&dir);
        if free < need {
            return Err(Refusal::NoSpace { need, free });
        }
        Ok(dir)
    }
}

fn current_of(dir: &Path) -> Current {
    match fs::read(dir.join(CURRENT)) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Current::None,
        Err(e) => Current::Unreadable(e),
        Ok(b) => {
            let text = String::from_utf8_lossy(&b).trim().to_string();
            if manifest::safe_path(&text) && !text.contains('/') { Current::Named(text) } else { Current::None }
        }
    }
}

fn names(dir: &Path) -> Vec<String> {
    let Ok(list) = fs::read_dir(dir) else { return Vec::new() };
    list.flatten().filter_map(|e| e.file_name().into_string().ok()).collect()
}

fn fresh(staged: &Path) -> bool {
    let at = fs::metadata(staged).and_then(|m| m.modified());
    at.is_ok_and(|t| t.elapsed().map_or(true, |a| a < STAGING_FRESH))
}

fn delete(dir: &Path, names: Vec<String>, current: Option<&str>) {
    for name in names {
        if name != CURRENT && Some(name.as_str()) != current {
            let p = dir.join(name);
            let _ = if p.is_dir() && !p.is_symlink() { fs::remove_dir_all(&p) } else { fs::remove_file(&p) };
        }
    }
}

// one gone is damage, one unreadable says nothing
fn read_through(m: &Manifest, generation: &Path, progress: &mut dyn FnMut(u64, u64)) -> ReadThrough {
    let mut buf = vec![0u8; BUFFER];
    let mut done = 0u64;
    for entry in &m.files {
        let path = generation.join(&entry.path);
        let mut f = match File::open(&path) {
            Ok(f) => f,
            Err(e) if !path.exists() => return ReadThrough::Damaged(format!("{}: {e}", entry.path)),
            Err(e) => return ReadThrough::Unknown(format!("{}: {e}", entry.path)),
        };
        let mut digest = Sha256::new();
        let mut size = 0u64;
        loop {
            let n = match f.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return ReadThrough::Unknown(format!("{}: {e}", entry.path)),
            };
            size += n as u64;
            done += n as u64;
            digest.update(&buf[..n]);
            progress(done, m.size());
        }
        if size != entry.size || manifest::hex(&digest.finalize()) != entry.sha256 {
            return ReadThrough::Damaged(format!("{}: {size} bytes, another hash", entry.path));
        }
    }
    ReadThrough::Intact
}
