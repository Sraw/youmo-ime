//! `SogouContainer.kt`: Sogou's encrypted skin container: `Skin`, a version, then AES-CBC over a length and zlib data,
//! which the platform opens ([SkinPlatform::sogou_plain]). The payload: a word not read, the index's bytes, the index
//! (each a word, an offset from the payload's start), and at each offset a name's bytes, the name (UTF-16LE), the data's
//! bytes and the data. All little-endian. Held to [limits] as a ZIP's files are; names are only keys.

use super::files::{Entries, SkinPlatform};
use super::look::{Reason, SkinError, limits};

const NAME_MAX: i64 = 260;
const HEAD: i64 = 8;
const WORD: i64 = 4;

type R<T> = Result<T, SkinError>;

pub fn is_container(b: &[u8]) -> bool {
    b.starts_with(b"Skin")
}

fn broken<T>() -> R<T> {
    Err(SkinError::new(Reason::SogouEncrypted))
}

/// [b]'s files by name, `/`-separated, the first of a name twice; [budget] what is left of the whole that may be
/// unpacked (less a ZIP's other files where the container is in one).
pub fn open(b: &[u8], platform: &dyn SkinPlatform, budget: i64) -> R<Entries> {
    if !is_container(b) {
        return broken();
    }
    let Some(payload) = platform.sogou_plain(b, budget.clamp(0, limits::MAX_TOTAL_BYTES) as i32)? else {
        return broken();
    };
    entries(&payload, budget)
}

/// The payload's files ([open] without the cipher), all of them [budget] at most.
pub fn entries(p: &[u8], budget: i64) -> R<Entries> {
    let most = budget.min(limits::MAX_TOTAL_BYTES);
    let index = word(p, WORD)?;
    if index % WORD != 0 || HEAD + index > p.len() as i64 {
        return broken();
    }
    let count = index / WORD;
    if count > limits::MAX_ENTRIES as i64 {
        return Err(SkinError::new(Reason::TooManyFiles));
    }
    let mut out = Entries::new();
    let mut total = 0i64;
    for i in 0..count {
        let at = word(p, HEAD + WORD * i)?;
        let name_bytes = word(p, at)?;
        if name_bytes % 2 != 0 || name_bytes > 2 * NAME_MAX {
            return Err(SkinError::with(Reason::UnsafeName, format!("#{}", i + 1)));
        }
        let data_at = at + WORD + name_bytes;
        let size = word(p, data_at)?;
        let from = data_at + WORD;
        if from + size > p.len() as i64 {
            return broken();
        }
        if size > limits::MAX_ENTRY_BYTES {
            return Err(SkinError::new(Reason::UnpackedTooBig));
        }
        // an index may point at the same data again and again: counted each time, as each is a copy
        total += size;
        if total > most {
            return Err(SkinError::new(Reason::UnpackedTooBig));
        }
        let Some(name) = name(p, (at + WORD) as usize, name_bytes as usize)? else { continue };
        if !out.contains(&name) {
            out.put(name, p[from as usize..(from + size) as usize].to_vec());
        }
    }
    if out.is_empty() {
        return broken();
    }
    Ok(out)
}

// `\` as `/`, none leading; none for a folder's; a `..` part, a control character or past NAME_MAX refused
fn name(p: &[u8], at: usize, len: usize) -> R<Option<String>> {
    let units: Vec<u16> = (0..len / 2).map(|i| u16::from_le_bytes([p[at + 2 * i], p[at + 2 * i + 1]])).collect();
    let control = units.iter().any(|&u| u < 0x20);
    let raw = String::from_utf16_lossy(&units);
    let replaced = raw.replace('\\', "/");
    let parts: Vec<&str> = replaced.split('/').collect();
    if parts.contains(&"..") || control {
        return Err(SkinError::with(Reason::UnsafeName, raw));
    }
    let name = parts.iter().filter(|p| !p.is_empty() && **p != ".").copied().collect::<Vec<_>>().join("/");
    Ok((!(name.is_empty() || raw.ends_with('/') || raw.ends_with('\\'))).then_some(name))
}

// a u32 at [at], or past the end (so any bound after it fails)
fn word(p: &[u8], at: i64) -> R<i64> {
    if at < 0 || at + WORD > p.len() as i64 {
        return broken();
    }
    let i = at as usize;
    Ok(u32::from_le_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]]) as i64)
}
