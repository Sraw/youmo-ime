//! `youmo-pack`'s shelf for the app (`RustPackShelf`, engine-binding): conversions only.

use std::collections::{BTreeMap, HashMap};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use youmo_pack::guide_page;
use youmo_pack::manifest::{Entry, Manifest, PackKind, Requirement};
use youmo_pack::shelf::{Checker, ImportResult, Ports, Reason, Refusal, Shelf, Status, VerifyDue};

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsPackEntry {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsPackManifest {
    /// `PackKind.id`.
    pub kind: String,
    pub version: i32,
    pub format: i32,
    pub files: Vec<RsPackEntry>,
    pub key: String,
    pub engine: String,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsPackRequirement {
    pub kind: String,
    pub first_format: i32,
    pub last_format: i32,
    /// Engine name → the oldest version taken.
    pub min_version: HashMap<String, i32>,
    /// Engine name → its own formats (first, last).
    pub engine_formats: HashMap<String, Vec<i32>>,
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsPackStatus {
    Missing,
    Ready { manifest: RsPackManifest },
    NeedsUpdate { manifest: RsPackManifest },
    NeedsNewerApp { manifest: RsPackManifest },
    Damaged { manifest: RsPackManifest },
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsVerifyDue {
    None,
    Unverified,
    Stale,
}

/// `Refusal.Unsupported.Reason`'s names: CPU, MEMORY, RUNTIME.
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsRefusal {
    NotAPack { detail: String },
    BadSignature { key: String },
    BadFile { path: String },
    Incompatible { manifest: RsPackManifest },
    NoSpace { need: u64, free: u64 },
    Unreadable { detail: String },
    Unsupported { manifest: RsPackManifest, reason: String },
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Enum))]
pub enum RsImportResult {
    Imported { manifest: RsPackManifest, replaced: Option<RsPackManifest> },
    AlreadyThere { manifest: RsPackManifest },
    Refused { why: RsRefusal },
}

#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsReplacing {
    pub installed: RsPackManifest,
    pub cross_engine: bool,
    pub older: bool,
}

/// [youmo_pack::built::engine_refusal] by its name (CPU, MEMORY, RUNTIME); null: this phone runs [engine].
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn pack_engine_refusal(engine: String, cpu_missing: Option<u32>, memory: u64) -> Option<String> {
    youmo_pack::built::engine_refusal(&engine, cpu_missing, memory).map(|r| {
        match r {
            Reason::Cpu => "CPU",
            Reason::Memory => "MEMORY",
            Reason::Runtime => "RUNTIME",
        }
        .to_string()
    })
}

/// What the app answers the shelf.
#[cfg_attr(feature = "binding", uniffi::export(with_foreign))]
pub trait PackPorts: Send + Sync {
    fn now_ms(&self) -> i64;
    fn free_space(&self, dir: String) -> u64;
    /// Null if this phone runs [engine], else why not (CPU, MEMORY, RUNTIME).
    fn refusal(&self, engine: String) -> Option<String>;
    /// A line for the app's log.
    fn log(&self, line: String);
}

/// A read of the import's stream: up to [max] bytes, none at its end; [error] where it failed (said as Unreadable).
#[derive(Clone, Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Record))]
pub struct RsChunk {
    pub bytes: Vec<u8>,
    pub error: Option<String>,
}

#[cfg_attr(feature = "binding", uniffi::export(with_foreign))]
pub trait PackInput: Send + Sync {
    fn read(&self, max: u32) -> RsChunk;
}

#[cfg_attr(feature = "binding", uniffi::export(with_foreign))]
pub trait PackProgress: Send + Sync {
    fn progress(&self, done: u64, total: u64);
}

struct AppPorts(Arc<dyn PackPorts>);

impl Ports for AppPorts {
    fn now_ms(&self) -> i64 {
        self.0.now_ms()
    }
    fn free_space(&self, dir: &Path) -> u64 {
        self.0.free_space(dir.to_string_lossy().into_owned())
    }
    fn refusal(&self, engine: &str) -> Option<Reason> {
        self.0.refusal(engine.to_string()).map(|r| match r.as_str() {
            "CPU" => Reason::Cpu,
            "MEMORY" => Reason::Memory,
            _ => Reason::Runtime,
        })
    }
    fn log(&self, line: &str) {
        self.0.log(line.to_string());
    }
}

struct Stream(Arc<dyn PackInput>);

impl Read for Stream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let chunk = self.0.read(u32::try_from(buf.len()).unwrap_or(u32::MAX));
        if let Some(e) = chunk.error {
            return Err(io::Error::other(e));
        }
        // more than asked is the caller's bug: dropping the rest would show as a damaged file
        let n = chunk.bytes.len();
        if n > buf.len() {
            return Err(io::Error::other(format!("the input gave {n} bytes for {}", buf.len())));
        }
        buf[..n].copy_from_slice(&chunk.bytes);
        Ok(n)
    }
}

fn kind_of(id: &str) -> Result<PackKind, PackError> {
    PackKind::by_id(id).ok_or_else(|| PackError::Bad { detail: format!("no pack {id}") })
}

#[derive(Debug)]
#[cfg_attr(feature = "binding", derive(uniffi::Error))]
pub enum PackError {
    Bad { detail: String },
}

impl std::fmt::Display for PackError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let PackError::Bad { detail } = self;
        f.write_str(detail)
    }
}

impl std::error::Error for PackError {}

fn rs(m: &Manifest) -> RsPackManifest {
    RsPackManifest {
        kind: m.kind.id().to_string(),
        version: m.version,
        format: m.format,
        files: m
            .files
            .iter()
            .map(|f| RsPackEntry { path: f.path.clone(), size: f.size, sha256: f.sha256.clone() })
            .collect(),
        key: m.key.clone(),
        engine: m.engine.clone(),
    }
}

fn manifest(m: &RsPackManifest) -> Result<Manifest, PackError> {
    Ok(Manifest {
        kind: kind_of(&m.kind)?,
        version: m.version,
        format: m.format,
        files: m.files.iter().map(|f| Entry { path: f.path.clone(), size: f.size, sha256: f.sha256.clone() }).collect(),
        key: m.key.clone(),
        engine: m.engine.clone(),
    })
}

fn status(s: &Status) -> RsPackStatus {
    match s {
        Status::Missing => RsPackStatus::Missing,
        Status::Ready(m) => RsPackStatus::Ready { manifest: rs(m) },
        Status::NeedsUpdate(m) => RsPackStatus::NeedsUpdate { manifest: rs(m) },
        Status::NeedsNewerApp(m) => RsPackStatus::NeedsNewerApp { manifest: rs(m) },
        Status::Damaged(m) => RsPackStatus::Damaged { manifest: rs(m) },
    }
}

fn status_of(s: &RsPackStatus) -> Result<Status, PackError> {
    Ok(match s {
        RsPackStatus::Missing => Status::Missing,
        RsPackStatus::Ready { manifest: m } => Status::Ready(manifest(m)?),
        RsPackStatus::NeedsUpdate { manifest: m } => Status::NeedsUpdate(manifest(m)?),
        RsPackStatus::NeedsNewerApp { manifest: m } => Status::NeedsNewerApp(manifest(m)?),
        RsPackStatus::Damaged { manifest: m } => Status::Damaged(manifest(m)?),
    })
}

/// The guide's 导入文字包 page: whether it adds the skip note under the text pack's `status`.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn guide_pack_warns(status: RsPackStatus) -> Result<bool, PackError> {
    Ok(guide_page::warns(&status_of(&status)?))
}

/// Whether a pack `imported` over `replaced` goes unsaid there, the text pack's status line saying it; any other
/// result is said, as `guide_page::restates` has it.
#[cfg_attr(feature = "binding", uniffi::export)]
pub fn guide_pack_restates(
    imported: RsPackManifest,
    replaced: Option<RsPackManifest>,
    status: RsPackStatus,
) -> Result<bool, PackError> {
    let result = ImportResult::Imported {
        manifest: manifest(&imported)?,
        replaced: replaced.as_ref().map(manifest).transpose()?,
    };
    Ok(guide_page::restates(&result, &status_of(&status)?))
}

fn refusal(r: Refusal) -> RsRefusal {
    match r {
        Refusal::NotAPack(detail) => RsRefusal::NotAPack { detail },
        Refusal::BadSignature(key) => RsRefusal::BadSignature { key },
        Refusal::BadFile(path) => RsRefusal::BadFile { path },
        Refusal::Incompatible(m) => RsRefusal::Incompatible { manifest: rs(&m) },
        Refusal::NoSpace { need, free } => RsRefusal::NoSpace { need, free },
        Refusal::Unreadable(detail) => RsRefusal::Unreadable { detail },
        Refusal::Unsupported(m, r) => RsRefusal::Unsupported {
            manifest: rs(&m),
            reason: match r {
                Reason::Cpu => "CPU",
                Reason::Memory => "MEMORY",
                Reason::Runtime => "RUNTIME",
            }
            .to_string(),
        },
    }
}

/// The packs under a root, checked and installed as `PackShelf` does.
#[cfg_attr(feature = "binding", derive(uniffi::Object))]
pub struct RsPackShelf {
    shelf: Shelf,
}

#[cfg_attr(feature = "binding", uniffi::export)]
impl RsPackShelf {
    #[cfg_attr(feature = "binding", uniffi::constructor)]
    pub fn new(
        root: String,
        trusted: Vec<Vec<u8>>,
        requirements: Vec<RsPackRequirement>,
        margin: u64,
        ports: Arc<dyn PackPorts>,
    ) -> Result<Arc<Self>, PackError> {
        let bad = |detail: String| PackError::Bad { detail };
        let keys = trusted
            .into_iter()
            .map(|k| <[u8; 32]>::try_from(k).map_err(|_| bad("a trusted key is not 32 bytes".into())))
            .collect::<Result<Vec<_>, _>>()?;
        let mut reqs = BTreeMap::new();
        for r in requirements {
            let formats = |v: &Vec<i32>| match v.as_slice() {
                [a, b] => Ok(*a..=*b),
                _ => Err(bad("formats are first and last".into())),
            };
            let engine_formats =
                r.engine_formats.iter().map(|(e, v)| Ok((e.clone(), formats(v)?))).collect::<Result<_, PackError>>()?;
            reqs.insert(
                kind_of(&r.kind)?,
                Requirement {
                    formats: r.first_format..=r.last_format,
                    min_version: r.min_version.into_iter().collect(),
                    engine_formats,
                },
            );
        }
        let checker = Checker::new(keys, reqs).map_err(bad)?;
        Ok(Arc::new(RsPackShelf { shelf: Shelf::new(PathBuf::from(root), checker, margin, Box::new(AppPorts(ports))) }))
    }

    pub fn load(&self, tidy: bool) {
        self.shelf.load(tidy);
    }

    pub fn tidy(&self) {
        self.shelf.tidy();
    }

    pub fn sweep(&self) {
        self.shelf.sweep();
    }

    pub fn status(&self, kind: String) -> Result<RsPackStatus, PackError> {
        Ok(status(&self.shelf.status(kind_of(&kind)?)))
    }

    pub fn dir(&self, kind: String) -> Result<Option<String>, PackError> {
        Ok(self.shelf.dir(kind_of(&kind)?).map(|d| d.to_string_lossy().into_owned()))
    }

    pub fn verified_at(&self, kind: String) -> Result<Option<i64>, PackError> {
        Ok(self.shelf.verified_at(kind_of(&kind)?))
    }

    pub fn due(&self, kind: String) -> Result<RsVerifyDue, PackError> {
        Ok(match self.shelf.due(kind_of(&kind)?) {
            VerifyDue::None => RsVerifyDue::None,
            VerifyDue::Unverified => RsVerifyDue::Unverified,
            VerifyDue::Stale => RsVerifyDue::Stale,
        })
    }

    pub fn verify(&self, kind: String) -> Result<bool, PackError> {
        Ok(self.shelf.verify(kind_of(&kind)?))
    }

    pub fn usable(&self, manifest: RsPackManifest) -> Result<bool, PackError> {
        Ok(self.shelf.usable(&self::manifest(&manifest)?))
    }

    pub fn replacing(&self, manifest: RsPackManifest) -> Result<Option<RsReplacing>, PackError> {
        Ok(self.shelf.replacing(&self::manifest(&manifest)?).map(|r| RsReplacing {
            installed: rs(&r.installed),
            cross_engine: r.cross_engine,
            older: r.older,
        }))
    }

    pub fn installed(&self, kind: String) -> Result<Option<RsPackManifest>, PackError> {
        Ok(self.shelf.installed(kind_of(&kind)?).as_ref().map(rs))
    }

    pub fn manifest_of(&self, input: Arc<dyn PackInput>) -> Option<RsPackManifest> {
        self.shelf.manifest_of(Stream(input)).as_ref().map(rs)
    }

    pub fn import(&self, input: Arc<dyn PackInput>, progress: Arc<dyn PackProgress>) -> RsImportResult {
        match self.shelf.import(Stream(input), &mut |done, total| progress.progress(done, total)) {
            ImportResult::Imported { manifest, replaced } => {
                RsImportResult::Imported { manifest: rs(&manifest), replaced: replaced.as_ref().map(rs) }
            }
            ImportResult::AlreadyThere(m) => RsImportResult::AlreadyThere { manifest: rs(&m) },
            ImportResult::Refused(r) => RsImportResult::Refused { why: refusal(r) },
        }
    }
}
