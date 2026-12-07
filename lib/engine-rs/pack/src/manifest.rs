//! A pack's signed list of its files (ime-core's `PackManifest`, `PackKind`, `PackRequirement`).

use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::ops::RangeInclusive;

/// The slot a pack fills (`PackKind`): its id, its own engine, the paths it may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PackKind {
    Text,
    Voice,
}

impl PackKind {
    pub const ALL: [PackKind; 2] = [PackKind::Text, PackKind::Voice];

    pub fn id(self) -> &'static str {
        match self {
            PackKind::Text => "text",
            PackKind::Voice => "voice",
        }
    }

    pub fn engine(self) -> &'static str {
        match self {
            PackKind::Text => "text",
            PackKind::Voice => "xasr",
        }
    }

    fn owned(self) -> &'static [&'static str] {
        match self {
            PackKind::Text => &[
                "engine/pinyin.data",
                "engine/english.data",
                "engine/sentence-model",
                "engine/stroke.data",
                "engine/table/",
                "handwriting/",
            ],
            PackKind::Voice => &["voice/"],
        }
    }

    pub fn owns(self, path: &str) -> bool {
        self.owned().iter().any(|o| path.starts_with(o))
    }

    pub fn by_id(id: &str) -> Option<PackKind> {
        PackKind::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// What a build takes of a slot (`PackRequirement`): formats, the oldest version of each engine it knows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requirement {
    pub formats: RangeInclusive<i32>,
    pub min_version: BTreeMap<String, i32>,
    pub engine_formats: BTreeMap<String, RangeInclusive<i32>>,
}

impl Requirement {
    /// One format, the slot's own engine.
    pub fn of(kind: PackKind, format: i32, min_version: i32) -> Requirement {
        Requirement {
            formats: format..=format,
            min_version: BTreeMap::from([(kind.engine().to_string(), min_version)]),
            engine_formats: BTreeMap::new(),
        }
    }

    pub fn formats_of(&self, engine: &str) -> RangeInclusive<i32> {
        self.engine_formats.get(engine).cloned().unwrap_or_else(|| self.formats.clone())
    }

    /// Of a newer format, or an engine this build does not know: the app needs updating, not the pack.
    pub fn needs_newer_app(&self, m: &Manifest) -> bool {
        !self.min_version.contains_key(&m.engine) || m.format > *self.formats_of(&m.engine).end()
    }

    /// Too old a format or version for this build; only asked of an engine it knows.
    pub fn needs_update(&self, m: &Manifest) -> bool {
        m.format < *self.formats_of(&m.engine).start() || m.version < self.min_version[&m.engine]
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub path: String,
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub kind: PackKind,
    pub version: i32,
    pub format: i32,
    pub files: Vec<Entry>,
    /// The name of the key that signed it, as the manifest says (not trusted for anything).
    pub key: String,
    pub engine: String,
}

pub const NAME: &str = "manifest.json";
pub const SIGNATURE: &str = "manifest.sig";
/// Far more than two packs' few dozen files need.
pub const MAX_BYTES: usize = 1 << 20;
const MAX_FILES: usize = 4096;
// 2^53: JSON's numbers are doubles where Kotlin reads them
const EXACT: f64 = 9.007_199_254_740_992E15;

impl Manifest {
    pub fn size(&self) -> u64 {
        self.files.iter().map(|f| f.size).sum()
    }

    /// `format<TAB>n\n` then `path<TAB>size<TAB>sha256\n` by path, SHA-256'd, as `PackManifest.contentSha256`.
    pub fn content_sha256(&self) -> String {
        let mut d = Sha256::new();
        d.update(format!("format\t{}\n", self.format));
        let mut files: Vec<&Entry> = self.files.iter().collect();
        files.sort_by(|a, b| utf16_order(&a.path, &b.path));
        for f in files {
            d.update(format!("{}\t{}\t{}\n", f.path, f.size, f.sha256));
        }
        hex(&d.finalize())
    }

    pub fn same_as(&self, o: &Manifest) -> bool {
        self.kind == o.kind
            && self.engine == o.engine
            && self.version == o.version
            && self.format == o.format
            && self.content_sha256() == o.content_sha256()
    }

    /// The error says what is wrong.
    pub fn parse(bytes: &[u8]) -> Result<Manifest, String> {
        if bytes.len() > MAX_BYTES {
            return Err("manifest too large".into());
        }
        let text = String::from_utf8_lossy(bytes);
        let json: serde_json::Value = serde_json::from_str(&text).map_err(|e| format!("manifest: {e}"))?;
        let json = json.as_object().ok_or("manifest is no object")?;
        let id = json.get("pack").and_then(|v| v.as_str()).ok_or("no pack")?;
        let kind = PackKind::by_id(id).ok_or_else(|| format!("unknown pack {id}"))?;
        let files = json.get("files").and_then(|v| v.as_array()).ok_or("no files")?;
        if files.len() > MAX_FILES {
            return Err("too many files".into());
        }
        let mut entries = Vec::with_capacity(files.len());
        for f in files {
            let file = f.as_object().ok_or("file is no object")?;
            let path = file.get("path").and_then(|v| v.as_str()).ok_or("file without path")?;
            if !safe_path(path) {
                return Err(format!("bad path {path}"));
            }
            if !kind.owns(path) {
                return Err(format!("{path} is not the {id} pack's"));
            }
            let sha = file.get("sha256").and_then(|v| v.as_str()).ok_or_else(|| format!("{path} without sha256"))?;
            if !(sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))) {
                return Err(format!("{path}: bad sha256"));
            }
            let size = whole(file.get("size"), &format!("{path}'s size"))?;
            entries.push(Entry { path: path.to_string(), size, sha256: sha.to_string() });
        }
        let mut paths: Vec<&str> = entries.iter().map(|e| e.path.as_str()).collect();
        paths.sort_unstable();
        paths.dedup();
        if paths.len() != entries.len() {
            return Err("a file listed twice".into());
        }
        let engine = match json.get("engine") {
            None | Some(serde_json::Value::Null) => kind.engine().to_string(),
            Some(v) => v.as_str().ok_or("bad engine")?.to_string(),
        };
        if !(1..=32).contains(&engine.len())
            || !engine.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err("bad engine".into());
        }
        let version = small(json.get("version"), "version")?;
        let format = small(json.get("format"), "format")?;
        let key = json.get("key").and_then(|v| v.as_str()).unwrap_or("").to_string();
        Ok(Manifest { kind, version, format, files: entries, key, engine })
    }
}

fn whole(v: Option<&serde_json::Value>, what: &str) -> Result<u64, String> {
    let d = v.and_then(|v| v.as_f64()).ok_or_else(|| format!("no {what}"))?;
    if !(d >= 0.0 && d == d.floor() && d <= EXACT) {
        return Err(format!("bad {what}"));
    }
    Ok(d as u64)
}

fn small(v: Option<&serde_json::Value>, what: &str) -> Result<i32, String> {
    let n = whole(v, what)?;
    i32::try_from(n).map_err(|_| format!("bad {what}"))
}

// Kotlin sorts strings by UTF-16 units; paths are ASCII (safe_path), so bytes order the same
fn utf16_order(a: &str, b: &str) -> std::cmp::Ordering {
    a.cmp(b)
}

/// No `.`/`..` step, no leading or doubled `/`, nothing a file name could hide.
pub fn safe_path(path: &str) -> bool {
    !path.is_empty()
        && path.split('/').all(|step| {
            !step.is_empty()
                && step != "."
                && step != ".."
                && step.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        })
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The first 16 hex digits of the key's SHA-256 (`PackManifest.keyName`).
pub fn key_name(public_key: &[u8]) -> String {
    hex(&Sha256::digest(public_key))[..16].to_string()
}
