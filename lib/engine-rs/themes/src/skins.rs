//! Another input method's skin made a theme's files: its ZIP unpacked in memory (Kotlin `SkinZip`), then converted by
//! `youmo_scene::skin` as Android converts it (`SkinImport`, `AndroidSkinCodec`). A skin is hostile input: names are only
//! keys, and one leading out of it (`..`, `/x`, `C:`) is refused, not cleaned; sizes are counted as it inflates.

use crate::png::png;
use crate::{Codec, names};
use miniz_oxide::inflate::TINFLStatus;
use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags};
use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};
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
        if self.late() { String::new() } else { Charset::gb18030_of_a_file(bytes) }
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
const DESCRIPTOR_SIG: u32 = 0x0807_4b50;
const ENCRYPTED: u16 = 1;
const DESCRIPTOR: u16 = 8;
const UTF8: u16 = 0x800;

fn u16_(b: &[u8], at: usize) -> u16 {
    b.get(at..at + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]))
}

fn u32_(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}

// `inflated`: a local scan's entry whose size comes after its data, inflated already to find where it ends
struct Packed {
    name: String,
    flags: u16,
    method: u16,
    data: usize,
    packed: usize,
    inflated: Option<Vec<u8>>,
}

/// `/`-separated, no directories, the first of a name twice; at least one. By its central directory, else entry by entry
/// (skin tools write odd ZIPs).
fn unzip(b: &[u8], budget: i64) -> R<Entries> {
    if b.starts_with(b"Skin") {
        return fail(Reason::SogouEncrypted, "");
    }
    // found from the end, whatever comes first (a self-extractor's code); a scan only if it begins as a ZIP
    let list = match central(b)? {
        Some(l) => l,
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

// none where there is none to read, or one that says none (a tool left it empty)
fn central(b: &[u8]) -> R<Option<Vec<Packed>>> {
    let Some(last) = b.len().checked_sub(22) else { return Ok(None) };
    let Some(end) = (last.saturating_sub(0xFFFF)..=last).rev().find(|&i| u32_(b, i) == END) else { return Ok(None) };
    let (count, mut p) = (u16_(b, end + 10), u32_(b, end + 16) as usize);
    if i32::from(count) > limits::MAX_ENTRIES {
        return fail(Reason::TooManyFiles, "");
    }
    if count == 0 || p >= end {
        return Ok(None);
    }
    let mut out = Vec::new();
    for _ in 0..count {
        if p + 46 > b.len() || u32_(b, p) != CENTRAL {
            return Ok(None);
        }
        let (flags, method, packed) = (u16_(b, p + 8), u16_(b, p + 10), u32_(b, p + 20) as usize);
        let [len, extra, comment] = [28, 30, 32].map(|o| usize::from(u16_(b, p + o)));
        let local = u32_(b, p + 42) as usize;
        let Some(raw) = b.get(p + 46..p + 46 + len) else { return Ok(None) };
        let name = name(raw, flags)?;
        if local + 30 > b.len() || u32_(b, local) != LOCAL {
            return Ok(None);
        }
        let data = local + 30 + usize::from(u16_(b, local + 26)) + usize::from(u16_(b, local + 28));
        if data + packed > b.len() {
            return Ok(None);
        }
        out.push(Packed { name, flags, method, data, packed, inflated: None });
        p += 46 + len + extra + comment;
    }
    Ok(Some(out))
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
        let len = usize::from(u16_(b, p + 26));
        let data = p + 30 + len + usize::from(u16_(b, p + 28));
        if data > b.len() {
            return fail(Reason::NotZip, "");
        }
        let name = name(&b[p + 30..p + 30 + len], flags)?;
        let mut packed = u32_(b, p + 18) as usize;
        let mut inflated = None;
        if flags & DESCRIPTOR != 0 {
            // sizes after the data: a deflated stream ends itself, a stored one cannot be found
            if method != 8 {
                return fail(Reason::NotZip, "");
            }
            if flags & ENCRYPTED != 0 {
                return fail(Reason::Encrypted, &name);
            }
            let (bytes, used) = inflated_of(&b[data..], None, limits::MAX_ENTRY_BYTES.min(budget - held), &name)?;
            held += bytes.len() as i64;
            (inflated, packed) = (Some(bytes), used);
        }
        if data + packed > b.len() {
            return fail(Reason::NotZip, "");
        }
        out.push(Packed { name, flags, method, data, packed, inflated });
        p = data + packed;
        if flags & DESCRIPTOR != 0 {
            p += if u32_(b, p) == DESCRIPTOR_SIG { 16 } else { 12 };
        }
    }
    if out.is_empty() { fail(Reason::NotZip, "") } else { Ok(out) }
}

fn unpack(b: &[u8], e: &Packed, left: i64) -> R<Vec<u8>> {
    let data = &b[e.data..e.data + e.packed];
    let cap = limits::MAX_ENTRY_BYTES.min(left);
    match e.method {
        _ if e.flags & ENCRYPTED != 0 => fail(Reason::Encrypted, &e.name),
        0 if e.packed as i64 > cap => fail(Reason::UnpackedTooBig, &e.name),
        0 => Ok(data.to_vec()),
        8 => Ok(inflated_of(data, Some(e.packed), cap, &e.name)?.0),
        // Encrypted's case too, as its sentence says: a file encrypted or packed in a way not read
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
fn name(raw: &[u8], flags: u16) -> R<String> {
    let text = match std::str::from_utf8(raw) {
        Ok(s) => s.to_string(),
        Err(_) if flags & UTF8 != 0 => String::from_utf8_lossy(raw).into_owned(),
        Err(_) => Charset::gb18030_of_a_file(raw),
    };
    names::inside(&text).ok_or_else(|| SkinError::with(Reason::UnsafeName, text.replace('\\', "/")))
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
    fn a_copy_from_before_the_start_is_a_broken_file() {
        // a literal `a`, then three bytes copied from four before
        let b = [0x4B, 0x04, 0x62, 0x00, 0x00];
        assert!(matches!(inflated_of(&b, Some(b.len()), 100, "a"), Err(e) if e.reason == Reason::NotZip));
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
}
