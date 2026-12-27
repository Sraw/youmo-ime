//! Another input method's skin made a theme's files: unpacked by `youmo_skin_zip`, then converted by `youmo_scene::skin` as
//! Android converts it (`SkinImport`, `AndroidSkinCodec`).

use crate::png::png;
use crate::{Codec, Refused};
use std::cell::{Cell, RefCell};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};
use youmo_backup::{PACK_LAYOUTS, THEME_XML};
use youmo_engine::text::charset::Charset;
use youmo_scene::layout::check::Sources;
use youmo_scene::layout::user;
use youmo_scene::skin::files::{Entries, SkinPlatform};
use youmo_scene::skin::look::SkinNote;
use youmo_scene::skin::pixels::{PixelsImage, SkinImage};
use youmo_scene::skin::theme::{SkinConversion, SkinOutput};
use youmo_scene::skin::{Reason, SkinError, converter, layout_writer, limits};

type R<T> = Result<T, SkinError>;

/// Past it the conversion stops at its next image or text: a crafted skin must not spin for ever.
pub(crate) const MOST: Duration = Duration::from_secs(60);

fn fail<T>(reason: Reason, detail: &str) -> R<T> {
    Err(SkinError::with(reason, detail))
}

/// What [write] left in its folder.
pub struct Written {
    /// in the order written, a keyboard's under `layouts/`
    pub names: Vec<String>,
    /// what did not carry over, each with its arguments
    pub notes: Vec<(SkinNote, Vec<String>)>,
    /// theme.xml for the skin's keyboards taken too, where it has any
    pub with_layouts: Option<String>,
}

/// The skin `bytes`, a file named `file_name`, as a theme's files in `to`, a folder of the import's own, by `until`.
/// `boards`: its keyboards too, else only its look. `own`: whether a name is one of the app's own themes'.
pub fn write(
    bytes: Vec<u8>,
    file_name: &str,
    to: &Path,
    boards: bool,
    codec: &dyn Codec,
    until: Instant,
    own: impl Fn(&str) -> bool,
) -> Result<Written, Refused> {
    let mut c = convert(bytes, file_name, codec, until, to)?;
    // its name is in the file, out of the user's reach
    if own(&c.name) {
        c = c.told_apart();
    }
    fs::write(to.join(THEME_XML), &c.theme_xml)?;
    let mut names = vec![THEME_XML.to_string()];
    for f in c.files {
        let name = f.name().to_string();
        if name.contains('/') || name.starts_with('.') || name == THEME_XML {
            return Err(Refused::Skin(SkinError::with(Reason::Broken, name)));
        }
        if Instant::now() > until || codec.let_go() {
            return Err(Refused::Skin(SkinError::with(Reason::Broken, "timed out")));
        }
        File::create_new(to.join(&name))?.write_all(&bytes_of(f))?;
        names.push(name);
    }
    let mut notes = c.notes.0;
    let mut with_layouts = None;
    if boards {
        for (id, text) in c.layouts.iter().filter(|(id, _)| layout_writer::IDS.contains(&id.as_str())) {
            let name = format!("{PACK_LAYOUTS}{id}.xml");
            fs::create_dir_all(to.join(PACK_LAYOUTS))?;
            fs::write(to.join(&name), text)?;
            names.push(name);
            with_layouts.get_or_insert_with(|| c.theme_xml_with_layouts.clone());
        }
    } else if !c.layouts.is_empty() && !notes.iter().any(|(n, _)| *n == SkinNote::Layout) {
        notes.retain(|(n, _)| !matches!(n, SkinNote::LayoutSome | SkinNote::LayoutExtra | SkinNote::LayoutLacks));
        notes.insert(0, (SkinNote::Layout, Vec::new()));
    }
    Ok(Written { names, notes, with_layouts })
}

fn convert(
    bytes: Vec<u8>,
    file_name: &str,
    codec: &dyn Codec,
    until: Instant,
    scratch: &Path,
) -> Result<SkinConversion, Refused> {
    let platform = Platform { codec, until, stopped: Cell::new(false), scratch, failed: RefCell::new(None) };
    let files = entries(&bytes, file_name).map_err(Refused::Skin)?;
    // its files are held now: not both
    drop(bytes);
    let converted = converter::convert(&files, &platform, file_name);
    if let Some(e) = platform.failed.take() {
        return Err(Refused::Io(e));
    }
    // asked once more: one of colours alone reads no picture
    let late = platform.stopped.get() || platform.late();
    if late { fail(Reason::Broken, "timed out") } else { converted }.map_err(Refused::Skin)
}

/// An image as PNG, halved till within its bytes where it may be (a picture, the preview).
fn bytes_of(out: SkinOutput) -> Vec<u8> {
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
    /// the storage's, which ends the conversion: a font not written is none that does not read
    failed: RefCell<Option<io::Error>>,
}

impl Platform<'_> {
    // past its time nothing more is read, and [convert] refuses what came of it
    fn late(&self) -> bool {
        if Instant::now() > self.until || self.codec.let_go() || self.failed.borrow().is_some() {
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
        let Some(mut plain) = self.codec.unseal(sealed) else { return Ok(None) };
        let mut head = [0; 4];
        if plain.read_exact(&mut head).is_err() {
            return Ok(None);
        }
        let raw = i64::from(u32::from_le_bytes(head));
        if raw > limits::RATIO_FROM && raw > i64::from(limits::MAX_RATIO) * sealed.len() as i64 {
            return Ok(None);
        }
        // a true length (zlib data follows) past what is left is too big; a wrong key's random one is no payload
        if raw > i64::from(max_bytes.min(self.codec.most_unsealed())) {
            let mut zlib = [0; 2];
            let is = plain.read_exact(&mut zlib).is_ok()
                && zlib[0] & 0xF == 8
                && u16::from_be_bytes(zlib).is_multiple_of(31);
            return if is { fail(Reason::UnpackedTooBig, "") } else { Ok(None) };
        }
        inflated(plain.as_mut(), raw as usize)
    }

    fn layout_sources(&self) -> Option<&Sources> {
        Some(user::sources())
    }

    // the system reads a font by its file
    fn font_reads(&self, bytes: &[u8]) -> bool {
        let at = self.scratch.join(".font");
        let written = fs::write(&at, bytes).map_err(|e| self.failed.replace(Some(e))).is_ok();
        let reads = written && self.codec.font_reads(&at);
        let _ = fs::remove_file(&at);
        reads
    }

    fn stopped(&self) -> bool {
        self.late()
    }
}

/// The zlib data `from`, of exactly `len` bytes; none where it is not that.
#[cfg(feature = "sealed-skins")]
fn inflated(from: &mut dyn std::io::Read, len: usize) -> R<Option<Vec<u8>>> {
    use miniz_oxide::inflate::TINFLStatus;
    use miniz_oxide::inflate::core::{DecompressorOxide, decompress, inflate_flags::*};
    let mut out = Vec::new();
    if out.try_reserve_exact(len).is_err() {
        return fail(Reason::UnpackedTooBig, "");
    }
    out.resize(len, 0);
    let mut state = Box::<DecompressorOxide>::default();
    let mut buf = vec![0; 64 << 10];
    let (mut at, mut filled, mut wrote) = (0, 0, 0);
    loop {
        if at == filled {
            (at, filled) = (0, from.read(&mut buf).unwrap_or(0));
        }
        let more = if filled > 0 { TINFL_FLAG_HAS_MORE_INPUT } else { 0 };
        let flags = TINFL_FLAG_PARSE_ZLIB_HEADER | TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF | more;
        let (status, read, n) = decompress(&mut state, &buf[at..filled], &mut out, wrote, flags);
        at += read;
        wrote += n;
        match status {
            TINFLStatus::Done => return Ok((wrote == len).then_some(out)),
            // the output full, and only its end unread: more is wanted all the same
            TINFLStatus::NeedsMoreInput | TINFLStatus::HasMoreOutput if at == filled && filled > 0 => {}
            _ => return Ok(None),
        }
    }
}

/// [youmo_skin_zip::entries], a name in the old Chinese encoding read by the engine's table.
pub fn entries(b: &[u8], file_name: &str) -> R<Entries> {
    youmo_skin_zip::entries(b, file_name, &|raw| Charset::gb18030_of_a_file(raw))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Refused, said};
    use youmo_zip::ZipWriter;

    #[test]
    fn an_old_name_is_read_by_the_engines_table() {
        let mut z = ZipWriter::new(Vec::new());
        z.deflated("zz.png", &b"x"[..]).unwrap();
        let mut b = z.finish().unwrap();
        for at in (0..b.len() - 6).filter(|&i| &b[i..i + 6] == b"zz.png").collect::<Vec<_>>() {
            b[at..at + 2].copy_from_slice(&[0xD6, 0xD0]);
        }
        // no UTF-8 flag
        for (sig, flags) in [(b"PK\x03\x04", 6), (b"PK\x01\x02", 8)] {
            let at = b.windows(4).position(|w| w == sig).unwrap();
            b[at + flags + 1] &= !8;
        }
        assert!(entries(&b, "x.zip").unwrap().contains("中.png"));
    }

    /// A sealed skin's zlib data over the edges of what is read at a time: whole it is taken, a byte short it is not.
    #[cfg(feature = "sealed-skins")]
    #[test]
    fn zlib_data_is_read_to_its_end_wherever_that_falls() {
        use miniz_oxide::deflate::compress_to_vec_zlib;
        // a few at a time, as a file may give them
        struct Few<'a>(&'a [u8], usize);
        impl io::Read for Few<'_> {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let n = self.0.len().min(self.1).min(buf.len());
                buf[..n].copy_from_slice(&self.0[..n]);
                self.0 = &self.0[n..];
                Ok(n)
            }
        }
        let read = |z: &[u8], len: usize, few: usize| inflated(&mut Few(z, few), len).unwrap();
        let mut x = 0x9E37_79B9u32;
        let noise: Vec<u8> = std::iter::repeat_with(|| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .take(200 << 10)
        .collect();
        // of 256 values, stored; of 16, packed to half; and one that repeats
        let half: Vec<u8> = noise.iter().map(|b| b & 15).collect();
        let text: Vec<u8> = noise.iter().enumerate().map(|(i, b)| if i % 9 < 5 { b & 63 } else { 7 }).collect();
        const CHUNK: usize = 64 << 10;
        for (what, data, level) in [("noise", &noise, 1), ("half", &half, 6), ("text", &text, 6)] {
            for edge in [CHUNK, 2 * CHUNK] {
                // the plain length whose zlib data ends about there
                let end = |n: usize| compress_to_vec_zlib(&data[..n], level).len();
                let (mut low, mut high) = (0, data.len());
                while high - low > 1 {
                    let mid = (low + high) / 2;
                    if end(mid) < edge { low = mid } else { high = mid }
                }
                if high == data.len() {
                    continue;
                }
                for n in high.saturating_sub(24)..(high + 24).min(data.len()) {
                    let z = compress_to_vec_zlib(&data[..n], level);
                    assert!(read(&z, n, usize::MAX).as_deref() == Some(&data[..n]), "{what} {n}: {}", z.len());
                    for cut in [1, 2, 4, 5, 9, z.len().saturating_sub(edge), z.len() / 2] {
                        let short = &z[..z.len() - cut];
                        assert!(cut == 0 || read(short, n, usize::MAX).is_none(), "{what} {n} cut by {cut}");
                    }
                    assert!(read(&z, n - 1, usize::MAX).is_none(), "{what} {n}: longer than said");
                    assert!(read(&z, n + 1, usize::MAX).is_none(), "{what} {n}: shorter than said");
                }
            }
            // its last bytes in reads of their own, the output full
            for n in (1..40).chain([1 << 15, (72 << 10) + 5, (72 << 10) + 6]) {
                let z = compress_to_vec_zlib(&data[..n], level);
                for few in [1, 7, z.len() - 1, z.len() - 4, z.len() - 5] {
                    assert!(read(&z, n, few).as_deref() == Some(&data[..n]), "{what} {n} by {few}");
                    assert!(read(&z[..z.len() - 1], n, few).is_none(), "{what} {n} by {few}, cut");
                }
            }
        }
    }

    #[test]
    fn an_encrypted_one_is_told_as_such() {
        let e = SkinError::new(Reason::Encrypted);
        assert_eq!(said::refused(&Refused::Skin(e), "x.bds"), "皮肤里有加密或用读不了的方式压缩的文件");
    }
}
