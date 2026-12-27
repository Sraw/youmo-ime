//! Another input method's skin file unpacked in memory (Kotlin `SkinZip`): the app's import's and the theme maker's page's.
//! A skin is hostile input: names are only keys, and one leading out of it (`..`, `/x`, `C:`) is refused, not cleaned;
//! sizes are counted as it inflates.

pub mod names;

use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};
use std::collections::HashSet;
use youmo_scene::scene_text::cmp16;
use youmo_scene::skin::files::Entries;
use youmo_scene::skin::{Reason, SkinError, converter, limits, sogou_container};
use youmo_zip::crc32_update;

type R<T> = Result<T, SkinError>;

/// GB18030's text: the platform's own table, so the page need not carry one.
pub type Legacy<'a> = &'a dyn Fn(&[u8]) -> String;

// a skin's own file that is a ZIP; not a 仓, 手心 or APK one, whose name says it is not supported
const INNER: [&str; 6] = ["flex", "bds", "bdi", "bda", "ssf", "it"];
const MAX_INNER: usize = 8;

fn fail<T>(reason: Reason, detail: &str) -> R<T> {
    Err(SkinError::with(reason, detail))
}

fn copied(b: &[u8], name: &str) -> R<Vec<u8>> {
    let mut out = Vec::new();
    if out.try_reserve_exact(b.len()).is_err() {
        return fail(Reason::UnpackedTooBig, name);
    }
    out.extend_from_slice(b);
    Ok(out)
}

/// A lone YAML theme (Trime's) or Sogou container as itself; a ZIP holding one skin file ([INNER]: one zipped itself)
/// and nothing a reader takes of its own as that one's.
pub fn entries(b: &[u8], file_name: &str, legacy: Legacy<'_>) -> R<Entries> {
    if b.len() as i64 > limits::MAX_ARCHIVE_BYTES {
        return fail(Reason::TooBig, "");
    }
    let name = file_name.rsplit('/').next().unwrap_or(file_name);
    let alone = |b: &[u8]| Ok([(name.to_string(), copied(b, "")?)].into_iter().collect());
    if names::is_yaml(name) {
        return if b.len() > limits::MAX_TEXT_BYTES { fail(Reason::TooBig, "") } else { alone(b) };
    }
    if sogou_container::is_container(b) {
        return alone(b);
    }
    let out = unzip(b, limits::MAX_TOTAL_BYTES, legacy)?;
    let files = converter::without_mac_files(&out);
    let own: Vec<&str> = files.names().collect();
    let mut inner: Vec<&str> = own.iter().copied().filter(|n| INNER.contains(&names::extension(n).as_str())).collect();
    if inner.is_empty() || own.contains(&"extension.json") || converter::folder(&own).is_some() {
        return Ok(out);
    }
    // within what the outer's files left of the one budget: both are held at once
    let left = limits::MAX_TOTAL_BYTES - out.iter().map(|(_, b)| b.len() as i64).sum::<i64>();
    let bytes = |n: &str| files.get(n).unwrap_or_default();
    if let [one] = inner[..] {
        return if sogou_container::is_container(bytes(one)) { Ok(out) } else { unzip(bytes(one), left, legacy) };
    }
    // several: a FlorisBoard repository's theme beside its keyboard layouts
    if inner.len() <= MAX_INNER && inner.iter().all(|n| names::extension(n) == "flex") {
        inner.sort_by(|a, b| cmp16(a, b));
        let (mut opened, mut first) = (false, None);
        for n in inner {
            // a broken one is passed over for the next, and told where none opens
            match unzip(bytes(n), left, legacy) {
                Ok(i) if converter::folder(&i.names().collect::<Vec<_>>()).is_some() => return Ok(i),
                Ok(_) => opened = true,
                Err(e) => first = first.or(Some(e)),
            }
        }
        if let (false, Some(e)) = (opened, first) {
            return Err(e);
        }
    }
    Ok(out)
}

const LOCAL: u32 = 0x0403_4b50;
const CENTRAL: u32 = 0x0201_4b50;
const END: u32 = 0x0605_4b50;
const END64: u32 = 0x0606_4b50;
const DESCRIPTOR_SIG: u32 = 0x0807_4b50;
const ENCRYPTED: u16 = 1;
const DESCRIPTOR: u16 = 8;
const UTF8: u16 = 0x800;
/// A field that says its value is in the ZIP64 extra field.
const ELSEWHERE: u32 = u32::MAX;

fn u16_(b: &[u8], at: usize) -> u16 {
    at.checked_add(2).and_then(|end| b.get(at..end)).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]))
}

fn u32_(b: &[u8], at: usize) -> u32 {
    at.checked_add(4).and_then(|end| b.get(at..end)).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}

// `inflated`: a local scan's entry whose size comes after its data, inflated already to find where it ends
struct Packed {
    name: String,
    flags: u16,
    method: u16,
    data: usize,
    packed: usize,
    inflated: Option<Vec<u8>>,
    // the size and CRC-32 its headers give: they tell one only marked as encrypted
    sums: Vec<(Option<usize>, u32)>,
}

/// The header's 32-bit `fields`, each that is [ELSEWHERE] from the ZIP64 `extra` field; none where that has it not.
fn fields<const N: usize>(fields: [u32; N], mut extra: &[u8]) -> [Option<usize>; N] {
    while extra.len() >= 4 && u16_(extra, 0) != 1 {
        extra = extra.get(4 + usize::from(u16_(extra, 2))..).unwrap_or_default();
    }
    let len = usize::from(u16_(extra, 2));
    let mut wide = extra.get(4..4 + len).unwrap_or_default().as_chunks::<8>().0.iter();
    fields.map(|v| match v {
        ELSEWHERE => wide.next().and_then(|x| usize::try_from(u64::from_le_bytes(*x)).ok()),
        _ => Some(v as usize),
    })
}

/// Where the data of the local header at `p` begins, its packed size, and its size with its CRC-32.
fn local(b: &[u8], p: usize) -> (usize, Option<usize>, (Option<usize>, u32)) {
    let extra = p + 30 + usize::from(u16_(b, p + 26));
    let data = extra + usize::from(u16_(b, p + 28));
    let [size, packed] = fields([u32_(b, p + 22), u32_(b, p + 18)], b.get(extra..data).unwrap_or_default());
    (data, packed, (size, u32_(b, p + 14)))
}

/// `/`-separated, no directories, the first of a name twice; at least one. By its central directory, else entry by entry
/// (skin tools write odd ZIPs, and some spoil a skin's fields on purpose: what one says wrongly is taken from another).
fn unzip(b: &[u8], budget: i64, legacy: Legacy<'_>) -> R<Entries> {
    if b.starts_with(b"Skin") {
        return fail(Reason::SogouEncrypted, "");
    }
    // found from the end, whatever comes first (a self-extractor's code); a scan only if it begins as a ZIP
    let list = match central(b, legacy)? {
        Some((l, true)) => l,
        // it leaves files out, but what it has is good
        Some((l, false)) => scan(b, budget, legacy).unwrap_or(l),
        None if u32_(b, 0) == LOCAL => scan(b, budget, legacy)?,
        None => return fail(Reason::NotZip, ""),
    };
    let mut out = Entries::new();
    let mut total = 0;
    for e in list {
        if e.name.is_empty() || e.name.ends_with('/') {
            continue;
        }
        let bytes = match e.inflated {
            Some(x) => x,
            None => unpack(b, &e, budget - total)?,
        };
        total += bytes.len() as i64;
        if total > budget {
            return fail(Reason::UnpackedTooBig, &e.name);
        }
        if !out.contains(&e.name) {
            out.put(e.name, bytes);
        }
    }
    if out.is_empty() { fail(Reason::NotZip, "") } else { Ok(out) }
}

/// The packed size of the entry whose data is at `data`, by its local header's `packed`; none where that is not to be
/// believed.
fn known(b: &[u8], data: usize, packed: Option<usize>, flags: u16, method: u16, name: &str) -> Option<usize> {
    let (flagged, marked) = (flags & DESCRIPTOR != 0, flags & ENCRYPTED != 0);
    let after = |n| past_descriptor(b, data + n, flagged);
    // a 0 no header follows: true of a last entry with other bytes behind it, not where more of the ZIP comes
    let last = || {
        let part = |w: &[u8]| matches!(u32_(w, 0), LOCAL | CENTRAL | END | DESCRIPTOR_SIG);
        !flagged && !marked && !b[data..].windows(4).any(part)
    };
    packed.filter(|&n| match n {
        _ if n > b.len() - data => false,
        0 if name.ends_with('/') => after(0).is_some() || last(),
        // no deflated stream is empty; a stored one's 0 may stand for a size not told
        0 if method == 8 => false,
        0 if flagged => after(0).is_some_and(|q| q > data),
        0 => after(0).is_some() || last(),
        _ => !flagged || after(n).is_some(),
    })
}

// none where there is none to read, or one whose entries' places are not known. With whether it is all the file
// has; the end's count is not trusted
fn central(b: &[u8], legacy: Legacy<'_>) -> R<Option<(Vec<Packed>, bool)>> {
    let Some(last) = b.len().checked_sub(22) else { return Ok(None) };
    let Some(end) = (last.saturating_sub(0xFFFF)..=last).rev().find(|&i| u32_(b, i) == END) else { return Ok(None) };
    let (count, mut p) = (usize::from(u16_(b, end + 10)), u32_(b, end + 16) as usize);
    let mut out = Vec::new();
    let mut starts = HashSet::new();
    let mut read = 0;
    while p < end && u32_(b, p) == CENTRAL {
        if out.len() as i32 >= limits::MAX_ENTRIES {
            return fail(Reason::TooManyFiles, "");
        }
        let (flags, method) = (u16_(b, p + 8), u16_(b, p + 10));
        let [len, extra, comment] = [28, 30, 32].map(|o| usize::from(u16_(b, p + o)));
        let next = p + 46 + len + extra + comment;
        let Some(raw) = b.get(p + 46..p + 46 + len) else { return Ok(None) };
        let name = name(raw, flags, legacy)?;
        let wide = b.get(p + 46 + len..p + 46 + len + extra).unwrap_or_default();
        let [size, packed, at] = fields([24, 20, 42].map(|o| u32_(b, p + o)), wide);
        let Some(at) = at.filter(|&at| at < b.len() && u32_(b, at) == LOCAL) else { return Ok(None) };
        let (data, local_packed, sum) = local(b, at);
        let Some(rest) = b.len().checked_sub(data) else { return Ok(None) };
        let crc = u32_(b, p + 16);
        let by_local = || {
            let empty = name.ends_with('/') || (crc == 0 && size.unwrap_or(0) == 0);
            known(b, data, local_packed, flags | u16_(b, at + 6), method, &name).filter(|&n| n > 0 || empty)
        };
        let Some(packed) = packed.or_else(by_local).filter(|&n| n <= rest) else { return Ok(None) };
        // entries may share their data: not read over and over
        read += packed as i64;
        if read > limits::MAX_ARCHIVE_BYTES {
            return fail(Reason::UnpackedTooBig, &name);
        }
        let sums = vec![(size, crc), sum];
        out.push(Packed { name, flags, method, data, packed, inflated: None, sums });
        starts.insert(at);
        p = next;
    }
    let whole = p == end || out.len() == count || u32_(b, p) == END64;
    // where both counts are right, what it leaves out was deleted
    let right = [8, 10].iter().all(|o| usize::from(u16_(b, end + o)) == out.len());
    let all = right || !leaves_out(b, &out, &starts);
    Ok((whole && !out.is_empty()).then_some((out, all)))
}

/// Whether the file has an entry that is none of `listed`, at `starts`: first of all, or after one of them.
fn leaves_out(b: &[u8], listed: &[Packed], starts: &HashSet<usize>) -> bool {
    let first = u32_(b, 0) == LOCAL && !starts.contains(&0);
    let next = |e: &Packed| past_descriptor(b, e.data + e.packed, e.flags & DESCRIPTOR != 0);
    first || listed.iter().filter_map(next).any(|p| u32_(b, p) == LOCAL && !starts.contains(&p))
}

/// Past the descriptor an entry's data may have at `p`, whatever its flag (`flagged`) says: where a header or the end
/// follows. None where none does.
fn past_descriptor(b: &[u8], p: usize, flagged: bool) -> Option<usize> {
    let lengths: &[usize] = match flagged {
        _ if u32_(b, p) == DESCRIPTOR_SIG => &[16, 24],
        true => &[12, 0, 20],
        false => &[0, 12, 20],
    };
    let ends = |&p: &usize| p == b.len() || matches!(u32_(b, p), LOCAL | CENTRAL | END | END64);
    lengths.iter().map(|n| p + n).find(ends)
}

// entries one after another from the start: a ZIP whose directory is broken or missing
fn scan(b: &[u8], budget: i64, legacy: Legacy<'_>) -> R<Vec<Packed>> {
    let mut out: Vec<Packed> = Vec::new();
    let (mut held, mut p) = (0i64, 0usize);
    while p + 30 <= b.len() && u32_(b, p) == LOCAL {
        if out.len() as i32 >= limits::MAX_ENTRIES {
            return fail(Reason::TooManyFiles, "");
        }
        let (flags, method) = (u16_(b, p + 6), u16_(b, p + 8));
        let (flagged, marked) = (flags & DESCRIPTOR != 0, flags & ENCRYPTED != 0);
        let (data, packed, sum) = local(b, p);
        if data > b.len() {
            return fail(Reason::NotZip, "");
        }
        let name = name(&b[p + 30..p + 30 + usize::from(u16_(b, p + 26))], flags, legacy)?;
        let (packed, inflated) = match known(b, data, packed, flags, method, &name) {
            Some(n) => (n, None),
            // a deflated stream ends itself, a stored one cannot be found
            None if method != 8 => return fail(Reason::NotZip, ""),
            None => {
                let cap = limits::MAX_ENTRY_BYTES.min(budget - held);
                let (bytes, used) = match inflated_of(&b[data..], None, cap, &name) {
                    Ok((bytes, used)) if !marked || told(b, data + used, used, sum, &bytes) => (bytes, used),
                    Err(e) if !marked => return Err(e),
                    _ => return fail(Reason::Encrypted, &name),
                };
                held += bytes.len() as i64;
                // other bytes after the stream's end, counted in its packed size
                let junk = flagged && past_descriptor(b, data + used, true).is_none();
                (if junk { described(b, data, used).unwrap_or(used) } else { used }, Some(bytes))
            }
        };
        out.push(Packed { name, flags, method, data, packed, inflated, sums: vec![sum] });
        let end = data + packed;
        p = past_descriptor(b, end, flagged).unwrap_or(match flagged {
            true if u32_(b, end) == DESCRIPTOR_SIG => end + 16,
            true => end + 12,
            false => end,
        });
    }
    if out.is_empty() { fail(Reason::NotZip, "") } else { Ok(out) }
}

/// The packed size a descriptor after the `used` bytes at `data` gives as its own place.
fn described(b: &[u8], data: usize, used: usize) -> Option<usize> {
    (used..b.len() - data).find(|&n| {
        let q = data + n;
        let signed = u32_(b, q) == DESCRIPTOR_SIG && u32_(b, q + 8) as usize == n;
        signed || (u32_(b, q + 4) as usize == n && past_descriptor(b, q, true).is_some())
    })
}

// `bytes`, inflated from `used` ones to `end`, are what the header's `sum` or the descriptor at `end` says. An empty
// header says nothing: two bytes of encrypted data can read as an empty stream
fn told(b: &[u8], end: usize, used: usize, sum: (Option<usize>, u32), bytes: &[u8]) -> bool {
    let at = if u32_(b, end) == DESCRIPTOR_SIG { end + 4 } else { end };
    let descriptor =
        u32_(b, at + 4) as usize == used && proven(&[(Some(u32_(b, at + 8) as usize), u32_(b, at))], bytes);
    // a size not given: where the stream ends the entry has to end too
    let ends = sum.0.is_some() || past_descriptor(b, end, false).is_some();
    descriptor || (sum.1 != 0 && ends && proven(&[sum], bytes))
}

// a size not given is none to differ from
fn proven(sums: &[(Option<usize>, u32)], bytes: &[u8]) -> bool {
    sums.iter().any(|&(size, sum)| size.is_none_or(|n| n == bytes.len()) && sum == crc32_update(0, bytes))
}

fn unpack(b: &[u8], e: &Packed, left: i64) -> R<Vec<u8>> {
    let data = &b[e.data..e.data + e.packed];
    let cap = limits::MAX_ENTRY_BYTES.min(left);
    let read = match e.method {
        0 if e.packed as i64 > cap => fail(Reason::UnpackedTooBig, &e.name),
        0 => Ok((copied(data, &e.name)?, e.packed)),
        8 => inflated_of(data, Some(e.packed), cap, &e.name),
        // Encrypted's case too, as its sentence says: a file encrypted or packed in a way not read
        _ => fail(Reason::Encrypted, &e.name),
    };
    if e.flags & ENCRYPTED == 0 {
        return Ok(read?.0);
    }
    // zeros everywhere are also what a header says that tells no size
    let empty = || {
        let zeros = e.sums.iter().all(|&(size, crc)| size.unwrap_or(0) == 0 && crc == 0);
        zeros && past_descriptor(b, e.data, e.flags & DESCRIPTOR != 0).is_some()
    };
    // only marked so, against unpacking, if it reads as plain to its last byte
    match read {
        Ok((bytes, used)) if used == e.packed && proven(&e.sums, &bytes) && (e.packed > 0 || empty()) => Ok(bytes),
        _ => fail(Reason::Encrypted, &e.name),
    }
}

// `packed` is the ratio's base; none (a local scan's): the bytes read so far. And the bytes read
fn inflated_of(b: &[u8], packed: Option<usize>, cap: i64, name: &str) -> R<(Vec<u8>, usize)> {
    // into the whole file's bytes: miniz_oxide lets a copy from before their start through in a window it wraps
    let flags = inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF;
    let mut state = Box::<DecompressorOxide>::default();
    let (mut out, mut used, mut len) = (Vec::new(), 0, 0);
    loop {
        // a failed allocation would end the process
        if out.try_reserve(64 << 10).is_err() {
            return fail(Reason::UnpackedTooBig, name);
        }
        out.resize(len + (64 << 10), 0);
        let (status, read, wrote) = decompress(&mut state, &b[used..], &mut out, len, flags);
        used += read;
        len += wrote;
        let size = len as i64;
        let most = packed.unwrap_or(used) as i64 * i64::from(limits::MAX_RATIO);
        if size > cap || (size > limits::RATIO_FROM && size > most) {
            return fail(Reason::UnpackedTooBig, name);
        }
        match status {
            TINFLStatus::Done => {
                out.truncate(len);
                return Ok((out, used));
            }
            TINFLStatus::HasMoreOutput => {}
            // broken, or the data ran out before the stream's end: never taken as whole
            _ => return fail(Reason::NotZip, name),
        }
    }
}

// UTF-8 if flagged or valid, else GB18030 (Chinese tools' ZIPs)
fn name(raw: &[u8], flags: u16, legacy: Legacy<'_>) -> R<String> {
    let text = match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) if flags & UTF8 != 0 => String::from_utf8_lossy(raw).into_owned(),
        Err(_) => legacy(raw),
    };
    names::inside(&text).ok_or_else(|| SkinError::with(Reason::UnsafeName, text.replace('\\', "/")))
}

#[cfg(test)]
mod tests;
