//! Another input method's skin made a theme's files: its ZIP unpacked in memory (Kotlin `SkinZip`), then converted by
//! `youmo_scene::skin` as Android converts it (`SkinImport`, `AndroidSkinCodec`). A skin is hostile input: names are only
//! keys, and one leading out of it (`..`, `/x`, `C:`) is refused, not cleaned; sizes are counted as it inflates.

use crate::png::png;
use crate::{Codec, names};
use miniz_oxide::inflate::stream::{InflateState, inflate};
use miniz_oxide::{DataFormat, MZFlush, MZStatus};
use std::cell::Cell;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};
use youmo_engine::data::crc32;
use youmo_engine::text::charset::Charset;
use youmo_scene::layout::check::Sources;
use youmo_scene::layout::user;
use youmo_scene::scene_text::cmp16;
use youmo_scene::skin::files::{Entries, SkinPlatform};
use youmo_scene::skin::pixels::{PixelsImage, SkinImage};
use youmo_scene::skin::theme::{SkinConversion, SkinOutput};
use youmo_scene::skin::{Reason, SkinError, converter, limits, sogou_container};

type R<T> = Result<T, SkinError>;

/// Past it the conversion stops at its next image or text: a crafted skin must not spin for ever.
pub(crate) const MOST: Duration = Duration::from_secs(60);

// a skin's own file that is a ZIP; not a 仓, 手心 or APK one, whose name says it is not supported
const INNER: [&str; 6] = ["flex", "bds", "bdi", "bda", "ssf", "it"];
const MAX_INNER: usize = 8;

fn fail<T>(reason: Reason, detail: &str) -> R<T> {
    Err(SkinError::with(reason, detail))
}

/// The skin `bytes`, a file named `file_name`, as a theme's files, by `until`. `scratch`: a folder of the import's own.
pub fn convert(bytes: &[u8], file_name: &str, codec: &dyn Codec, until: Instant, scratch: &Path) -> R<SkinConversion> {
    let platform = Platform { codec, until, stopped: Cell::new(false), scratch };
    let converted = converter::convert(&entries(bytes, file_name)?, &platform, file_name);
    // asked once more: one of colours alone reads no picture
    if platform.stopped.get() || platform.late() { fail(Reason::Broken, "timed out") } else { converted }
}

/// An image as PNG, halved till within its bytes where it may be (a picture, the preview).
pub fn bytes_of(out: SkinOutput) -> Vec<u8> {
    match out {
        SkinOutput::Bytes { bytes, .. } => bytes,
        SkinOutput::Image { mut pixels, max_bytes, shrink, .. } => {
            let mut bytes = png(&pixels);
            while shrink && bytes.len() as i64 > max_bytes && i64::from(pixels.width) * i64::from(pixels.height) > 1 {
                pixels = pixels.resized((pixels.width / 2).max(1), (pixels.height / 2).max(1));
                bytes = png(&pixels);
            }
            bytes
        }
    }
}

struct Platform<'a> {
    codec: &'a dyn Codec,
    until: Instant,
    stopped: Cell<bool>,
    scratch: &'a Path,
}

impl Platform<'_> {
    // past its time nothing more is read, and [convert] refuses what came of it
    fn late(&self) -> bool {
        if Instant::now() > self.until || self.codec.let_go() {
            self.stopped.set(true);
        }
        self.stopped.get()
    }
}

impl SkinPlatform for Platform<'_> {
    fn image(&self, bytes: &[u8]) -> Option<Rc<dyn SkinImage>> {
        if self.late() {
            return None;
        }
        let p = self.codec.image(bytes, limits::MAX_IMAGE_PIXELS as u64)?;
        let whole = p.width > 0 && p.height > 0 && p.argb.len() as i64 == i64::from(p.width) * i64::from(p.height);
        whole.then(|| Rc::new(PixelsImage(p)) as Rc<dyn SkinImage>)
    }

    fn legacy_text(&self, bytes: &[u8]) -> String {
        if self.late() { String::new() } else { Charset::Gb18030.string(bytes) }
    }

    // without it the trait's none: the container refused as SogouEncrypted
    #[cfg(feature = "sealed-skins")]
    fn sogou_plain(&self, container: &[u8], max_bytes: i32) -> R<Option<Vec<u8>>> {
        // "Skin" and a version, before the cipher text
        let Some(sealed) = container.get(8..).filter(|s| !s.is_empty() && !self.late()) else { return Ok(None) };
        let Some(plain) = self.codec.unseal(sealed) else { return Ok(None) };
        let Some((head, data)) = plain.split_first_chunk::<4>() else { return Ok(None) };
        let raw = i64::from(u32::from_le_bytes(*head));
        if raw > limits::RATIO_FROM && raw > i64::from(limits::MAX_RATIO) * sealed.len() as i64 {
            return Ok(None);
        }
        // a true length (zlib data follows) past what is left is too big; a wrong key's random one is no payload
        if raw > i64::from(max_bytes) {
            let zlib =
                data.len() >= 2 && data[0] & 0xF == 8 && u16::from_be_bytes([data[0], data[1]]).is_multiple_of(31);
            return if zlib { fail(Reason::UnpackedTooBig, "") } else { Ok(None) };
        }
        let out = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(data, raw as usize).ok();
        Ok(out.filter(|o| o.len() as i64 == raw))
    }

    fn layout_sources(&self) -> Option<&Sources> {
        Some(user::sources())
    }

    // the system reads a font by its file
    fn font_reads(&self, bytes: &[u8]) -> bool {
        let at = self.scratch.join(".font");
        let reads = fs::write(&at, bytes).is_ok() && self.codec.font_reads(&at);
        let _ = fs::remove_file(&at);
        reads
    }

    fn stopped(&self) -> bool {
        self.late()
    }
}

/// A lone YAML theme (Trime's) or Sogou container as itself; a ZIP holding one skin file ([INNER]: one zipped itself)
/// and nothing a reader takes of its own as that one's.
pub fn entries(b: &[u8], file_name: &str) -> R<Entries> {
    if b.len() as i64 > limits::MAX_ARCHIVE_BYTES {
        return fail(Reason::TooBig, "");
    }
    let name = file_name.rsplit('/').next().unwrap_or(file_name);
    let alone = |b: &[u8]| Ok([(name.to_string(), b.to_vec())].into_iter().collect());
    if names::is_yaml(name) {
        return if b.len() > limits::MAX_TEXT_BYTES { fail(Reason::TooBig, "") } else { alone(b) };
    }
    if sogou_container::is_container(b) {
        return alone(b);
    }
    let out = unzip(b, limits::MAX_TOTAL_BYTES)?;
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
        return if sogou_container::is_container(bytes(one)) { Ok(out) } else { unzip(bytes(one), left) };
    }
    // several: a FlorisBoard repository's theme beside its keyboard layouts
    if inner.len() <= MAX_INNER && inner.iter().all(|n| names::extension(n) == "flex") {
        inner.sort_by(|a, b| cmp16(a, b));
        let (mut opened, mut first) = (false, None);
        for n in inner {
            // a broken one is passed over for the next, and told where none opens
            match unzip(bytes(n), left) {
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
fn unzip(b: &[u8], budget: i64) -> R<Entries> {
    if b.starts_with(b"Skin") {
        return fail(Reason::SogouEncrypted, "");
    }
    // found from the end, whatever comes first (a self-extractor's code); a scan only if it begins as a ZIP
    let list = match central(b)? {
        Some((l, true)) => l,
        // it leaves files out, but what it has is good
        Some((l, false)) => scan(b, budget).unwrap_or(l),
        None if u32_(b, 0) == LOCAL => scan(b, budget)?,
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
fn central(b: &[u8]) -> R<Option<(Vec<Packed>, bool)>> {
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
        let name = name(raw, flags)?;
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
fn scan(b: &[u8], budget: i64) -> R<Vec<Packed>> {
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
        let name = name(&b[p + 30..p + 30 + usize::from(u16_(b, p + 26))], flags)?;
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
                (used, Some(bytes))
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
    sums.iter().any(|&(size, sum)| size.is_none_or(|n| n == bytes.len()) && sum == crc32(bytes))
}

fn unpack(b: &[u8], e: &Packed, left: i64) -> R<Vec<u8>> {
    let data = &b[e.data..e.data + e.packed];
    let cap = limits::MAX_ENTRY_BYTES.min(left);
    let read = match e.method {
        0 if e.packed as i64 > cap => fail(Reason::UnpackedTooBig, &e.name),
        0 => Ok((data.to_vec(), e.packed)),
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
    let mut state = InflateState::new_boxed(DataFormat::Raw);
    let (mut out, mut used, mut buf) = (Vec::new(), 0, vec![0; 64 << 10]);
    loop {
        let r = inflate(&mut state, &b[used..], &mut buf, MZFlush::None);
        used += r.bytes_consumed;
        out.extend_from_slice(&buf[..r.bytes_written]);
        let size = out.len() as i64;
        let most = packed.unwrap_or(used) as i64 * i64::from(limits::MAX_RATIO);
        if size > cap || (size > limits::RATIO_FROM && size > most) {
            return fail(Reason::UnpackedTooBig, name);
        }
        match r.status {
            Ok(MZStatus::StreamEnd) => return Ok((out, used)),
            Ok(_) if r.bytes_consumed + r.bytes_written > 0 => {}
            // broken, or the data ran out before the stream's end: never taken as whole
            _ => return fail(Reason::NotZip, name),
        }
    }
}

// UTF-8 if flagged or valid, else GB18030 (Chinese tools' ZIPs)
fn name(raw: &[u8], flags: u16) -> R<String> {
    let text = match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) if flags & UTF8 != 0 => String::from_utf8_lossy(raw).into_owned(),
        Err(_) => Charset::Gb18030.string(raw),
    };
    names::inside(&text).ok_or_else(|| SkinError::with(Reason::UnsafeName, text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_zip::ZipWriter;

    fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut z = ZipWriter::new(Vec::new());
        for (n, b) in files {
            z.deflated(n, *b).unwrap();
        }
        z.finish().unwrap()
    }

    fn reason(r: R<Entries>) -> Reason {
        r.err().expect("refused").reason
    }

    #[test]
    fn a_zip_is_read_by_its_directory_or_without_it() {
        let whole = zip(&[("a/b.txt", b"hello"), ("c.txt", &[7; 5000])]);
        let cut = whole.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
        for b in [&whole[..], &whole[..cut]] {
            let e = entries(b, "x.zip").unwrap();
            assert_eq!(e.names().collect::<Vec<_>>(), ["a/b.txt", "c.txt"]);
            assert_eq!(e.get("a/b.txt"), Some(&b"hello"[..]));
            assert_eq!(e.get("c.txt"), Some(&[7; 5000][..]));
        }
        assert_eq!(reason(entries(&whole[..cut - 20], "x.zip")), Reason::NotZip);
        assert_eq!(reason(entries(b"text", "x.zip")), Reason::NotZip);
        assert_eq!(reason(entries(b"", "x.zip")), Reason::NotZip);
    }

    #[test]
    fn one_skin_zipped_itself_is_opened_unless_the_outer_is_a_skin() {
        let skin = zip(&[("Info.txt", b"x")]);
        assert_eq!(entries(&zip(&[("my.bds", &skin)]), "x.zip").unwrap().names().next(), Some("Info.txt"));
        let own = zip(&[("extension.json", b"{}"), ("my.bds", &skin)]);
        assert!(entries(&own, "x.zip").unwrap().contains("my.bds"));
    }

    // @Uat("ST-731")
    #[test]
    fn a_theme_among_several_flex_files() {
        let keys = zip(&[("extension.json", b"{}"), ("layouts/a.json", b"{}")]);
        let theme = zip(&[("extension.json", b"{}"), ("stylesheets/a.json", b"{}")]);
        let e = entries(&zip(&[("dist/a.flex", &keys), ("dist/b.flex", &theme)]), "x.zip").unwrap();
        assert!(e.contains("stylesheets/a.json"));
        let broken = &theme[..theme.len() / 2];
        let e = entries(&zip(&[("a.flex", broken), ("b.flex", b"no zip"), ("c.flex", &theme)]), "x.zip").unwrap();
        assert!(e.contains("stylesheets/a.json"), "a broken one refuses none of the others");
        let none = entries(&zip(&[("a.flex", b"no zip"), ("b.flex", &theme[..40])]), "x.zip");
        assert_eq!(reason(none), Reason::NotZip, "none opens: the first one's fault, not that the ZIP is no skin");
        assert!(entries(&zip(&[("a.flex", b"no zip"), ("b.flex", &keys)]), "x.zip").unwrap().contains("b.flex"));
        let e = entries(&zip(&[("a.flex", &keys), ("b.flex", &keys)]), "x.zip").unwrap();
        assert!(e.contains("a.flex") && e.contains("b.flex"));
    }

    #[test]
    fn a_name_leading_out_and_a_bomb_are_refused() {
        for n in ["../a", "a/../../b", "/a", "C:/a", "a\\..\\b"] {
            assert_eq!(reason(entries(&zip(&[(n, b"x")]), "x.zip")), Reason::UnsafeName, "{n}");
        }
        assert_eq!(reason(entries(&zip(&[("a", &vec![0; 8 << 20])]), "x.zip")), Reason::UnpackedTooBig);
    }

    #[test]
    fn its_files_are_held_to_their_sum() {
        // no bomb: 100 KB packed to a third
        let one: Vec<u8> = (0..50_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 29) as u8).collect();
        let b = zip(&[("a", &one), ("b", &one)]);
        assert!(unzip(&b, 100_000).is_ok());
        assert_eq!(reason(unzip(&b, 99_999)), Reason::UnpackedTooBig);
    }

    #[test]
    fn an_old_chinese_name_is_read() {
        let mut b = zip(&[("zz.png", b"x")]);
        // 中 in GB18030, and no UTF-8 flag
        for at in (0..b.len() - 6).filter(|&i| &b[i..i + 6] == b"zz.png").collect::<Vec<_>>() {
            b[at..at + 2].copy_from_slice(&[0xD6, 0xD0]);
        }
        for (sig, flags) in [(LOCAL, 6), (CENTRAL, 8)] {
            let at = b.windows(4).position(|w| w == sig.to_le_bytes()).unwrap();
            b[at + flags + 1] &= !8;
        }
        assert!(entries(&b, "x.zip").unwrap().contains("中.png"));
    }

    /// What a tool against unpacking did to an entry of [odd].
    #[derive(Clone, Default)]
    struct Odd {
        stored: bool,
        // the encrypted bit in the local header, in the directory
        marked: (bool, bool),
        // the descriptor bit, and whether one is written, with its signature or without
        flagged: bool,
        descriptor: Option<bool>,
        // the local header's sizes and CRC-32 0, as a streaming writer leaves them
        streamed: bool,
        // the directory's sizes and offset 0xFFFFFFFF; with a ZIP64 field that holds them
        elsewhere: bool,
        wide: bool,
        // the directory's sizes alone 0xFFFFFFFF, its offset right; the local header's sizes so
        no_sizes: bool,
        local_no_sizes: bool,
        // ZipCrypto's work: 12 bytes before the data, none of it plain
        encrypted: bool,
    }

    fn deflated(b: &[u8]) -> Vec<u8> {
        miniz_oxide::deflate::compress_to_vec(b, 6)
    }

    /// A ZIP of `files`; the end record's two counts and the directory's length are `end`'s where given.
    fn odd(files: &[(&str, &[u8], Odd)], end: Option<(u16, u16, u32)>) -> Vec<u8> {
        let (mut b, mut dir) = (Vec::new(), Vec::new());
        for (name, plain, o) in files {
            let (at, crc, size) = (b.len() as u32, crc32(plain), plain.len() as u32);
            let mut data = if o.stored { plain.to_vec() } else { deflated(plain) };
            if o.encrypted {
                data = zip_crypto(&data, crc);
            }
            let method = if o.stored { 0u16 } else { 8 };
            let flags = |marked| u16::from(marked) | if o.flagged { DESCRIPTOR } else { 0 };
            let packed = data.len() as u32;
            let put = |b: &mut Vec<u8>, shorts: &[u16], sums: [u32; 3]| {
                shorts.iter().for_each(|x| b.extend(x.to_le_bytes()));
                sums.iter().for_each(|x| b.extend(x.to_le_bytes()));
                b.extend((name.len() as u16).to_le_bytes());
            };
            b.extend(LOCAL.to_le_bytes());
            let sums = match o {
                Odd { streamed: true, .. } => [0; 3],
                Odd { local_no_sizes: true, .. } => [crc, ELSEWHERE, ELSEWHERE],
                _ => [crc, packed, size],
            };
            put(&mut b, &[20, flags(o.marked.0), method, 0, 0], sums);
            b.extend([0, 0]);
            b.extend(name.as_bytes());
            b.extend(&data);
            if let Some(signed) = o.descriptor {
                let sig = signed.then_some(DESCRIPTOR_SIG);
                sig.into_iter().chain([crc, packed, size]).for_each(|x| b.extend(x.to_le_bytes()));
            }
            dir.extend(CENTRAL.to_le_bytes());
            let [p, s, offset] = match o {
                Odd { elsewhere: true, .. } => [ELSEWHERE; 3],
                Odd { no_sizes: true, .. } => [ELSEWHERE, ELSEWHERE, at],
                _ => [packed, size, at],
            };
            put(&mut dir, &[20, 20, flags(o.marked.1), method, 0, 0], [crc, p, s]);
            dir.extend((if o.wide { 32u16 } else { 0 }).to_le_bytes());
            dir.extend([0; 10]);
            dir.extend(offset.to_le_bytes());
            dir.extend(name.as_bytes());
            if o.wide {
                // another field first: the ZIP64 one is looked for
                dir.extend([7, 0, 0, 0, 1, 0, 24, 0]);
                [size, packed, at].iter().for_each(|&x| dir.extend(u64::from(x).to_le_bytes()));
            }
        }
        let (at, n) = (b.len() as u32, files.len() as u16);
        let (disk, all, len) = end.unwrap_or((n, n, dir.len() as u32));
        b.extend(dir);
        b.extend(END.to_le_bytes());
        [0, 0, disk, all].iter().for_each(|x| b.extend(x.to_le_bytes()));
        [len, at].iter().for_each(|x| b.extend(x.to_le_bytes()));
        b.extend([0, 0]);
        b
    }

    /// PKWARE's traditional encryption, by the password `x`.
    fn zip_crypto(b: &[u8], crc: u32) -> Vec<u8> {
        // the CRC-32's step without its inversions
        let step = |k: u32, x: u8| !youmo_engine::data::crc32_on(!k, &[x]);
        let mut keys = [0x1234_5678u32, 0x2345_6789, 0x3456_7890];
        let update = |keys: &mut [u32; 3], x: u8| {
            keys[0] = step(keys[0], x);
            keys[1] = keys[1].wrapping_add(keys[0] & 0xFF).wrapping_mul(134_775_813).wrapping_add(1);
            keys[2] = step(keys[2], (keys[1] >> 24) as u8);
        };
        update(&mut keys, b'x');
        let head = [3, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5, (crc >> 24) as u8];
        let mut out = Vec::new();
        for &x in head.iter().chain(b) {
            let t = (keys[2] | 2) & 0xFFFF;
            out.push(x ^ (t.wrapping_mul(t ^ 1) >> 8) as u8);
            update(&mut keys, x);
        }
        out
    }

    const TEXT: &[u8] = b"[PANEL]\nBACK_STYLE=1\nBACK_STYLE=1\nBACK_STYLE=1\n";

    fn reads(b: &[u8], what: &str) {
        let e = entries(b, "x.bds").unwrap_or_else(|e| panic!("{what}: {:?} {:?}", e.reason, e.detail));
        assert_eq!(e.names().collect::<Vec<_>>(), ["port/a.ini", "b.png"], "{what}");
        assert_eq!((e.get("port/a.ini"), e.get("b.png")), (Some(TEXT), Some(&[9; 300][..])), "{what}");
    }

    /// Both files of [reads] spoiled as `o`, one of them stored if `stored`.
    fn both(o: &Odd, stored: bool, end: Option<(u16, u16, u32)>) -> Vec<u8> {
        odd(&[("port/a.ini", TEXT, Odd { stored, ..o.clone() }), ("b.png", &[9; 300], o.clone())], end)
    }

    // @Uat("ST-406")
    #[test]
    fn a_skin_spoiled_against_unpacking_is_read() {
        let marks = [(false, false), (false, true), (true, true), (true, false)];
        let ends = [None, Some((0, 0, 0)), Some((1, 1, 7)), Some((2, 0, u32::MAX)), Some((0xFFFF, 0xFFFF, 0))];
        // the bit true, true of one unsigned, false of one not written, false of one written; and as a stream leaves it
        let told = [
            (false, None),
            (true, Some(true)),
            (true, Some(false)),
            (true, None),
            (false, Some(true)),
            (false, Some(false)),
        ];
        for (marked, end) in marks.iter().flat_map(|m| ends.iter().map(move |e| (*m, *e))) {
            for (flagged, descriptor) in told {
                for (elsewhere, wide) in [(false, false), (true, false), (true, true)] {
                    for (streamed, stored) in [(false, false), (false, true), (true, false), (true, true)] {
                        // nothing tells where a stored one ends
                        if streamed && (descriptor.is_none() || (stored && elsewhere && !wide)) {
                            continue;
                        }
                        let o = Odd { marked, flagged, descriptor, streamed, elsewhere, wide, ..Odd::default() };
                        let what = format!(
                            "{marked:?} {end:?} {flagged} {descriptor:?} {elsewhere} {wide} {streamed} {stored}"
                        );
                        reads(&both(&o, stored, end), &what);
                    }
                }
            }
        }
    }

    #[test]
    fn a_folder_or_a_second_file_of_a_name_is_passed_over() {
        let o = Odd { marked: (true, true), ..Odd::default() };
        let folder = Odd { stored: true, ..o.clone() };
        let files: [(&str, &[u8], Odd); 5] = [
            ("port/", b"", folder.clone()),
            ("port/a.ini/", b"", folder),
            ("port/a.ini", TEXT, o.clone()),
            ("b.png", &[9; 300], o.clone()),
            ("port/a.ini", b"another", o),
        ];
        reads(&odd(&files, None), "by the directory");
        let spoiled = files.map(|(n, b, o)| (n, b, Odd { elsewhere: true, flagged: true, ..o }));
        reads(&odd(&spoiled, None), "by the local headers");
    }

    #[test]
    fn an_encrypted_entry_is_still_refused() {
        for stored in [false, true] {
            for (elsewhere, flagged) in [(false, false), (true, false), (false, true), (true, true)] {
                for streamed in [false, flagged] {
                    let descriptor = flagged.then_some(true);
                    let o = Odd {
                        marked: (true, true),
                        encrypted: true,
                        elsewhere,
                        flagged,
                        descriptor,
                        streamed,
                        ..Odd::default()
                    };
                    let err = entries(&both(&o, stored, None), "x.bds").err().expect("refused");
                    // stored, its size told only after it: not found, encrypted or not
                    let lost = stored && streamed && elsewhere;
                    let reason = if lost { Reason::NotZip } else { Reason::Encrypted };
                    assert_eq!(err.reason, reason, "{stored} {elsewhere} {flagged} {streamed}");
                    let said = crate::said::refused(&crate::Refused::Skin(err), "x.bds");
                    assert!(lost || said == "皮肤里有加密或用读不了的方式压缩的文件", "{said}");
                }
            }
        }
    }

    #[test]
    fn one_marked_as_encrypted_proves_itself_plain() {
        let o = Odd { marked: (true, true), ..Odd::default() };
        let good = both(&o, false, None);
        let crc = crc32(TEXT).to_le_bytes();
        let mut wrong = good.clone();
        for at in (0..good.len() - 4).filter(|&i| good[i..i + 4] == crc) {
            wrong[at] ^= 1;
        }
        assert_eq!(reason(entries(&wrong, "x.bds")), Reason::Encrypted, "another CRC-32");
        // `03 00` is a whole empty stream: 1 in 1024 encrypted ones begins so
        let mut empty =
            both(&Odd { flagged: true, streamed: true, elsewhere: true, descriptor: Some(true), ..o }, false, None);
        empty[40..42].copy_from_slice(&[3, 0]);
        assert_eq!(reason(entries(&empty, "x.bds")), Reason::Encrypted, "an empty stream before other bytes");
    }

    #[test]
    fn a_spoiled_zip_is_held_to_the_limits() {
        let bomb = vec![0; 8 << 20];
        for marked in [(false, false), (true, true)] {
            for (flagged, elsewhere) in [(false, false), (false, true), (true, true)] {
                let o = Odd { marked, flagged, elsewhere, ..Odd::default() };
                let refused = if marked.0 { Reason::Encrypted } else { Reason::UnpackedTooBig };
                assert_eq!(reason(entries(&odd(&[("a", &bomb, o)], None), "x.bds")), refused);
            }
        }
        let one = Odd { stored: true, ..Odd::default() };
        let names: Vec<String> = (0..=limits::MAX_ENTRIES).map(|i| format!("{i}")).collect();
        for elsewhere in [false, true] {
            let many: Vec<(&str, &[u8], Odd)> =
                names.iter().map(|n| (n.as_str(), &b"x"[..], Odd { elsewhere, ..one.clone() })).collect();
            assert_eq!(reason(entries(&odd(&many, Some((1, 0, 0))), "x.bds")), Reason::TooManyFiles);
        }
    }

    #[test]
    fn entries_sharing_their_data_do_not_have_it_read_over_and_over() {
        // empty stored blocks: 5 MB that inflate to nothing, so no limit on what comes out holds it
        let empty = [0u8, 0, 0, 0xFF, 0xFF].repeat(1 << 20);
        let mut b = odd(&[("a", b"", Odd::default())], None);
        let dir = b.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
        let mut record = b[dir..dir + 47].to_vec();
        record[20..24].copy_from_slice(&(empty.len() as u32).to_le_bytes());
        b.splice(31..dir, empty);
        let at = b.len() - 22 - 47;
        b.splice(at..at + 47, record.repeat(4000));
        let end = b.len() - 6;
        b[end..end + 4].copy_from_slice(&(at as u32).to_le_bytes());
        let from = Instant::now();
        assert_eq!(reason(entries(&b, "x.bds")), Reason::UnpackedTooBig);
        assert!(from.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_place_past_the_file_is_no_place() {
        // the ZIP64 field's sizes and offset, each past what an index holds
        for at in 0..3 {
            let o = Odd { elsewhere: true, wide: true, ..Odd::default() };
            let mut b = both(&o, true, None);
            for i in (0..b.len() - 32).filter(|&i| b[i..i + 8] == [7, 0, 0, 0, 1, 0, 24, 0]).collect::<Vec<_>>() {
                b[i + 8 + at * 8..i + 16 + at * 8].fill(0xFF);
            }
            reads(&b, "by the local headers");
            // and not even a local header first
            b[0] = 0;
            assert_eq!(reason(entries(&b, "x.bds")), Reason::NotZip);
        }
    }

    #[test]
    fn a_streamed_local_headers_zeros_are_no_size() {
        let marks = [(false, false), (false, true), (true, true)];
        for (marked, flagged, signed) in
            marks.iter().flat_map(|&m| [(m, true, true), (m, true, false), (m, false, true)])
        {
            let o = Odd { marked, flagged, descriptor: Some(signed), streamed: true, no_sizes: true, ..Odd::default() };
            reads(&both(&o, false, None), &format!("{marked:?} {flagged} {signed}"));
            let stored = odd(&[("port/a.ini", TEXT, Odd { stored: true, ..o.clone() }), ("b.png", &[9; 300], o)], None);
            assert_eq!(reason(entries(&stored, "x.bds")), Reason::NotZip, "{marked:?} {flagged} {signed}");
        }
        // the directory's sums zeroed too: an encrypted file does not come out empty, a file that is empty does
        let o = Odd { marked: (true, true), stored: true, streamed: true, ..Odd::default() };
        let mut b = odd(&[("a.ini", TEXT, Odd { encrypted: true, ..o.clone() })], None);
        let dir = b.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
        b[dir + 16..dir + 28].fill(0);
        assert_eq!(reason(entries(&b, "x.bds")), Reason::Encrypted);
        let e = entries(&odd(&[("a.ini", b"", o.clone()), ("b", b"", o)], None), "x.bds").unwrap();
        assert_eq!((e.get("a.ini"), e.get("b")), (Some(&b""[..]), Some(&b""[..])));
    }

    #[test]
    fn files_the_directory_leaves_out_are_found() {
        for end in [None, Some((0, 0, 0)), Some((9, 9, 9))] {
            let good = both(&Odd::default(), false, end);
            let dir = good.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
            let second = dir + 46 + "port/a.ini".len();
            let mut skipped = good.clone();
            let at = good.len() - 6;
            skipped[at..at + 4].copy_from_slice(&(second as u32).to_le_bytes());
            reads(&skipped, "the first record passed over");
            let mut covered = good.clone();
            covered[dir + 32..dir + 34].copy_from_slice(&((good.len() - 22 - second) as u16).to_le_bytes());
            reads(&covered, "the second in the first one's comment");
        }
        // the lying count happens to be that of the records left
        let mut lying = both(&Odd::default(), false, Some((2, 1, 112)));
        let dir = lying.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
        lying[dir + 32] = 46 + 5;
        reads(&lying, "one record, as one of the counts says");
        // what a tool deleted from the directory, its end right, stays so
        let mut deleted = both(&Odd::default(), false, None);
        let dir = deleted.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
        deleted.drain(dir..dir + 56);
        let end = deleted.len() - 22;
        deleted[end + 8..end + 16].copy_from_slice(&[1, 0, 1, 0, 46 + 5, 0, 0, 0]);
        assert_eq!(entries(&deleted, "x.bds").unwrap().names().collect::<Vec<_>>(), ["b.png"]);
    }

    #[test]
    fn a_folder_said_to_be_deflated_is_passed_over() {
        for (flagged, descriptor) in [(false, None), (true, None), (true, Some(true)), (true, Some(false))] {
            let o = Odd { elsewhere: true, ..Odd::default() };
            let folder = Odd { stored: true, flagged, descriptor, ..o.clone() };
            let files: [(&str, &[u8], Odd); 3] =
                [("port/", b"", folder), ("port/a.ini", TEXT, o.clone()), ("b.png", &[9; 300], o)];
            let mut b = odd(&files, None);
            b[8] = 8;
            reads(&b, &format!("{flagged} {descriptor:?}"));
        }
    }

    #[test]
    fn an_offset_past_every_index_is_read_as_nothing() {
        for at in [usize::MAX, usize::MAX - 1, usize::MAX - 3] {
            assert_eq!((u16_(b"PK", at), u32_(b"PK", at)), (0, 0));
        }
        let mut b = both(&Odd::default(), false, None);
        let at = b.len() - 6;
        b[at..at + 4].fill(0xFF);
        reads(&b, "by the local headers");
    }

    #[test]
    fn one_whose_size_no_header_gives_is_proven_by_its_crc() {
        for (elsewhere, no_sizes) in [(true, false), (false, true)] {
            let o = Odd { marked: (true, true), elsewhere, no_sizes, local_no_sizes: true, ..Odd::default() };
            reads(&both(&o, false, None), "plain");
            let b = both(&Odd { encrypted: true, ..o }, false, None);
            assert_eq!(reason(entries(&b, "x.bds")), Reason::Encrypted);
        }
    }

    /// [reads]' files behind an entry `old` that the directory no longer has; the end record's counts and length `end`.
    fn with_a_deleted(old: (&str, &[u8], Odd), end: (u16, u16, u32)) -> Vec<u8> {
        let o = Odd::default();
        let len = 46 + old.0.len();
        let mut b = odd(&[old, ("port/a.ini", TEXT, o.clone()), ("b.png", &[9; 300], o)], Some(end));
        let dir = b.windows(4).position(|w| w == CENTRAL.to_le_bytes()).unwrap();
        b.drain(dir..dir + len);
        b
    }

    #[test]
    fn a_deleted_file_does_not_come_back_for_a_wrong_length() {
        for len in [0, 7, u32::MAX] {
            reads(&with_a_deleted(("b.png", b"old", Odd::default()), (2, 2, len)), "a file of a name still there");
            reads(&with_a_deleted(("gone", b"old", Odd::default()), (2, 2, len)), "a file of a name of its own");
        }
    }

    #[test]
    fn a_directory_is_kept_where_the_scan_fails() {
        // stored and streamed: nothing before the data tells where it ends
        let old = Odd { stored: true, flagged: true, streamed: true, descriptor: Some(true), ..Odd::default() };
        for end in [(2, 2, 7), (0, 0, 0), (1, 2, 107), (0xFFFF, 0xFFFF, 107)] {
            reads(&with_a_deleted(("gone", b"old", old.clone()), end), &format!("{end:?}"));
        }
    }
}
