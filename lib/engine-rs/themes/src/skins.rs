//! Another input method's skin made a theme's files: unpacked by `youmo_skin_zip`, then converted by `youmo_scene::skin` as
//! Android converts it (`SkinImport`, `AndroidSkinCodec`).

use crate::Codec;
use crate::png::png;
use std::cell::Cell;
use std::fs;
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};
use youmo_engine::text::charset::Charset;
use youmo_scene::layout::check::Sources;
use youmo_scene::layout::user;
use youmo_scene::skin::files::{Entries, SkinPlatform};
use youmo_scene::skin::pixels::{PixelsImage, SkinImage};
use youmo_scene::skin::theme::{SkinConversion, SkinOutput};
use youmo_scene::skin::{Reason, SkinError, converter, limits};

type R<T> = Result<T, SkinError>;

/// Past it the conversion stops at its next image or text: a crafted skin must not spin for ever.
pub(crate) const MOST: Duration = Duration::from_secs(60);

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

    #[test]
    fn an_encrypted_one_is_told_as_such() {
        let e = SkinError::new(Reason::Encrypted);
        assert_eq!(said::refused(&Refused::Skin(e), "x.bds"), "皮肤里有加密或用读不了的方式压缩的文件");
    }
}
