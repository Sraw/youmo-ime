//! A staged theme or layout held to what an import takes (the app's `ThemePackFiles.check`, ime-core's
//! `ThemeAssetLimits` and `CustomLayoutFiles.restorable`): a backup is from anywhere, and the keyboard reads each at
//! every start.

use crate::Refusal;
use crate::disk::refusal;
use crate::inspect::SkipReason;
use crate::paths::{fold, to_nfc, valid_name};
use std::cell::OnceCell;
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Read};
use std::path::Path;
use std::rc::Rc;
use youmo_scene::built_in::{LAYOUTS, THEMES};
use youmo_scene::kt::OMap;
use youmo_scene::layout::check::{self, Sources};
use youmo_scene::layout::{key_data, pack_layouts, reader as layouts};
use youmo_scene::parsed::{Parsed, safely};
use youmo_scene::pet;
use youmo_scene::theme::blank_keys::Board;
use youmo_scene::theme::{Theme, model::SystemColors, pack_check, raster_icon, reader, sound_file, svg_subset};

/// The most themes, or layouts, a phone holds.
pub const PACKS: usize = 100;
pub const THEME_FILES: u64 = 300;
pub const THEME_FILE_BYTES: u64 = 32 << 20;
pub const THEME_BYTES: u64 = 64 << 20;
pub const THEME_XML_BYTES: u64 = 1 << 20;
pub const LAYOUT_BYTES: u64 = pack_layouts::MAX_BYTES as u64;
pub const THEME_XML: &str = "theme.xml";
pub const PACK_LAYOUTS: &str = "layouts/";
const THEME_LAYOUTS: usize = 16;
const PICTURE_SIDE: u32 = 4096;
const KEY_IMAGE: (u32, u64) = (1024, 2 << 20);
const PREVIEW: (u32, u64) = (2048, 512 << 10);
const EFFECT: (u32, u64) = (256, 128 << 10);
const SVG_BYTES: u64 = 64 << 10;
/// What `check` not strict only tells of, a restore does not take.
const NOT_RESTORED: [&str; 3] = ["id-built-in", "id-prefix", "family"];

/// Why an item is not staged after all: its own fault, or the phone's.
pub enum Fault {
    Skip(SkipReason),
    Refuse(Refusal),
}

impl From<io::Error> for Fault {
    fn from(e: io::Error) -> Self {
        Fault::Refuse(refusal(e))
    }
}

const BAD: Fault = Fault::Skip(SkipReason::BadItem);

/// Why a theme is not taken: an import tells the user, a restore only whose fault it is ([Fault]). Files by their names
/// in the theme; a reader's own words in English.
#[derive(Debug)]
pub enum ThemeFault {
    Io(io::Error),
    /// for a later app, by its `min-app` where that says so
    Newer(Option<String>),
    NoXml,
    Unread(Vec<String>),
    Missing(String),
    TooManyLayouts(usize),
    /// Shift, Backspace, the space or Enter left with nothing on it
    Blank(String),
    Image(String),
    /// the longest side and the most bytes it may have
    Size {
        file: String,
        side: u32,
        bytes: u64,
    },
    Icon {
        file: String,
        why: String,
    },
    Sound {
        file: String,
        why: String,
    },
    Sounds(sound_file::Over),
    Pet {
        file: String,
        why: String,
    },
}

impl From<io::Error> for ThemeFault {
    fn from(e: io::Error) -> Self {
        ThemeFault::Io(e)
    }
}

impl From<ThemeFault> for Fault {
    fn from(f: ThemeFault) -> Self {
        match f {
            ThemeFault::Io(e) => e.into(),
            ThemeFault::Newer(_) => Fault::Skip(SkipReason::NewerItem),
            _ => BAD,
        }
    }
}

fn need(ok: bool, or: impl FnOnce() -> ThemeFault) -> Result<(), ThemeFault> {
    if ok { Ok(()) } else { Err(or()) }
}

fn holds(ok: bool) -> Result<(), Fault> {
    if ok { Ok(()) } else { Err(BAD) }
}

fn text(file: &Path) -> Result<String, Fault> {
    let s = String::from_utf8(fs::read(file)?).map_err(|_| BAD)?;
    Ok(s.strip_prefix('\u{feff}').map(str::to_owned).unwrap_or(s))
}

pub struct Checks<'a> {
    app_version: &'a str,
    sources: OnceCell<Sources>,
    boards: OnceCell<Vec<Board>>,
}

impl<'a> Checks<'a> {
    pub fn new(app_version: &'a str) -> Self {
        Checks { app_version, sources: OnceCell::new(), boards: OnceCell::new() }
    }

    pub fn sources(&self) -> &Sources {
        self.sources.get_or_init(|| {
            let all = LAYOUTS.iter().map(|(n, t)| (n.to_string(), t.to_string()));
            let (fragments, layouts) = all.partition(|(n, _)| pack_layouts::FRAGMENTS.contains(&n.as_str()));
            Sources::new(layouts, fragments)
        })
    }

    pub fn boards(&self) -> &[Board] {
        self.boards.get_or_init(|| {
            let s = self.sources();
            let fragments: OMap<_, _> =
                s.fragments.iter().filter_map(|(n, _)| Some((n.clone(), s.fragment(n)?.clone()))).collect();
            let layouts = s.layouts.iter().filter_map(|(n, _)| s.layout(n));
            layouts.map(|l| Board { fragments: key_data::includes(l, &fragments), ..Board::new(l.clone()) }).collect()
        })
    }

    /// The layout `id` in `file`.
    pub fn layout(&self, id: &str, file: &Path) -> Result<(), Fault> {
        let text = text(file)?;
        let Some(layout) = layouts::layout(&text).or_null() else {
            let later = layouts::later_build(&text, self.app_version).is_some();
            return Err(if later { Fault::Skip(SkipReason::NewerItem) } else { BAD });
        };
        holds(layout.id == id && id.len() <= check::MAX_ID && check::FAMILIES.contains(&layout.family.as_str()))?;
        let report = safely("the layout could not be checked", 0, || {
            Parsed::ok(check::check(&text, self.sources(), self.app_version, None, false))
        });
        let report = report.or_null().ok_or(BAD)?;
        if report.errors.iter().any(|e| e.key == "newer") {
            return Err(Fault::Skip(SkipReason::NewerItem));
        }
        holds(report.ok() && !report.warnings.iter().any(|w| NOT_RESTORED.contains(&w.key.as_str())))
    }

    /// The theme in `dir`, whose entries and their sizes are `files`, left with the ones it has a use for. The rest is
    /// nobody's: a stamp the app leaves beside a theme it has checked would be the backup's word for it.
    pub fn theme(&self, dir: &Path, files: &mut BTreeMap<String, u64>) -> Result<Checked, ThemeFault> {
        need(files.contains_key(THEME_XML), || ThemeFault::NoXml)?;
        let source = String::from_utf8(fs::read(dir.join(THEME_XML))?)
            .map_err(|_| ThemeFault::Unread(vec!["not UTF-8".into()]))?;
        let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
        let read = |app| reader::theme(source, &SystemColors::default(), app, reader::PACK_MAX_STYLES);
        if reader::later_builds(source, Some(self.app_version)) {
            return Err(ThemeFault::Newer(read(None).or_null().and_then(|t| t.meta?.min_app)));
        }
        let (theme, warnings) = match read(Some(self.app_version)) {
            Parsed::Ok { value, warnings } => (Rc::new(value), warnings),
            Parsed::Failed(p) => return Err(ThemeFault::Unread(p.iter().map(|p| p.to_string()).collect())),
        };
        let named = pack_check::files(&theme);
        let all = named.all();
        // a Mac's spelling: the writer made the entry's NFC, the app looks for the theme's own
        for f in all.iter().filter(|f| plain(f)) {
            let nfc = to_nfc(f);
            if nfc != *f
                && let Some(len) = files.remove(&nfc)
            {
                fs::rename(dir.join(nfc), dir.join(f))?;
                files.insert(f.clone(), len);
            }
        }
        files.retain(|f, _| {
            f.is_empty() || f == THEME_XML || f.starts_with(PACK_LAYOUTS) || (plain(f) && all.contains(f))
        });
        if let Some(f) = named.required().iter().find(|f| !files.contains_key(*f)) {
            return Err(ThemeFault::Missing(f.clone()));
        }

        let own: Vec<&str> =
            files.keys().filter_map(|f| f.strip_prefix(PACK_LAYOUTS)).filter(|f| !f.is_empty()).collect();
        need(own.len() <= THEME_LAYOUTS, || ThemeFault::TooManyLayouts(THEME_LAYOUTS))?;
        // one that does not read is kept, as an import keeps it: the app's own is drawn in its place
        let mut texts: OMap<String, String> = Vec::new();
        for f in own {
            // as the app finds it on a storage that folds case
            let id = fold(f.strip_suffix(".xml").unwrap_or(f));
            if pack_layouts::replaces(&id) {
                let bytes = fs::read(dir.join(PACK_LAYOUTS).join(f))?;
                let t = String::from_utf8_lossy(&bytes);
                let t = pack_layouts::aliased(&id, t.strip_prefix('\u{feff}').unwrap_or(&t));
                texts.push((id, t));
            }
        }
        let blank = safely("the theme's keys could not be checked", 0, || {
            let app = |id: &str| LAYOUTS.iter().find(|(n, _)| *n == id).map(|(_, t)| t.to_string());
            Parsed::ok(pack_check::hides_required(&theme, &pack_layouts::drawn(self.boards(), &texts, app)))
        });
        match blank {
            Parsed::Ok { value, .. } if value.is_empty() => {}
            Parsed::Ok { value, .. } => return Err(ThemeFault::Blank(value[0].to_string())),
            Parsed::Failed(p) => return Err(ThemeFault::Unread(p.iter().map(|p| p.to_string()).collect())),
        }

        let len = |f: &str| files.get(f).copied().unwrap_or(0);
        let image = |f: &str, (side, bytes): (u32, u64)| -> Result<(), ThemeFault> {
            let size = || ThemeFault::Size { file: f.into(), side, bytes };
            need(len(f) <= bytes, size)?;
            let s = side_of(&dir.join(f))?.ok_or_else(|| ThemeFault::Image(f.into()))?;
            need(s <= side, size)
        };
        for f in named.pictures.iter().chain(&named.source).chain(&named.dark_pictures) {
            image(f, (PICTURE_SIDE, THEME_FILE_BYTES))?;
        }
        for f in &named.images {
            image(f, KEY_IMAGE)?;
        }
        for f in &named.effects {
            need(raster_icon::named(f), || ThemeFault::Icon {
                file: f.clone(),
                why: "not a PNG or WebP image".into(),
            })?;
            image(f, EFFECT)?;
        }
        if let Some(f) = &named.preview {
            image(f, PREVIEW)?;
        }
        let read = |f: &str, most: u64| -> Result<Vec<u8>, ThemeFault> {
            need(len(f) <= most, || ThemeFault::Size { file: f.into(), side: 0, bytes: most })?;
            Ok(fs::read(dir.join(f))?)
        };
        for f in &named.icons {
            let why = if raster_icon::named(f) {
                raster_icon::icon_problem(&read(f, raster_icon::MAX_BYTES as u64)?)
            } else {
                match String::from_utf8(read(f, SVG_BYTES)?) {
                    Ok(svg) => svg_subset::check(&svg).first().map(|p| p.to_string()),
                    Err(_) => Some("not UTF-8".into()),
                }
            };
            why.map_or(Ok(()), |why| Err(ThemeFault::Icon { file: f.clone(), why }))?;
        }
        for f in named.stickers.iter().filter(|f| files.contains_key(*f)) {
            let why = raster_icon::sticker_problem(&read(f, raster_icon::MAX_STICKER_BYTES as u64)?);
            why.map_or(Ok(()), |why| Err(ThemeFault::Icon { file: f.clone(), why }))?;
        }
        let mut sounds = Vec::new();
        for f in &named.sounds {
            match sound_file::read(f, &read(f, sound_file::MAX_BYTES as u64)?) {
                Parsed::Ok { value, .. } => sounds.push(value),
                Parsed::Failed(p) => {
                    let why = p.first().map(|p| p.to_string()).unwrap_or_default();
                    return Err(ThemeFault::Sound { file: f.clone(), why });
                }
            }
        }
        if let Some(over) = sound_file::over(&sounds) {
            return Err(ThemeFault::Sounds(over));
        }
        for (_, s) in theme.pet.iter().flat_map(|p| &p.states) {
            let sheet = read(&s.sheet, pet::MAX_SHEET_BYTES as u64)?;
            let h = raster_icon::header(&sheet).ok_or_else(|| ThemeFault::Image(s.sheet.clone()))?;
            let why = pet::check(s, h.width, h.height, sheet.len() as i64, h.animated);
            why.map_or(Ok(()), |why| Err(ThemeFault::Pet { file: s.sheet.clone(), why }))?;
        }
        Ok(Checked { theme, warnings: warnings.iter().map(|p| p.to_string()).collect() })
    }
}

/// A theme that may be taken, and what its reader warned of.
pub struct Checked {
    pub theme: Rc<Theme>,
    pub warnings: Vec<String>,
}

/// A theme as an export needs it: its name, the files it names (in NFC), its versions and the app it asks for.
pub struct ThemeFile {
    pub name: String,
    pub files: Vec<String>,
    pub versions: (bool, bool),
    pub min_app: Option<String>,
}

/// The theme.xml at `file`; None where this app does not read it.
pub fn theme_of(file: &Path, app_version: &str) -> io::Result<Option<ThemeFile>> {
    if fs::metadata(file)?.len() > THEME_XML_BYTES {
        return Ok(None);
    }
    let Ok(source) = String::from_utf8(fs::read(file)?) else { return Ok(None) };
    let source = source.strip_prefix('\u{feff}').unwrap_or(&source);
    let read = reader::theme(source, &SystemColors::default(), Some(app_version), reader::PACK_MAX_STYLES);
    Ok(read.or_null().map(|t| ThemeFile {
        files: pack_check::files(&t).all().iter().map(|f| to_nfc(f)).collect(),
        versions: t.variants,
        min_app: t.meta.and_then(|m| m.min_app),
        name: t.name,
    }))
}

/// A file of the theme's own directory, not its theme.xml nor one of the app's dot files (`.checked`).
fn plain(f: &str) -> bool {
    !f.contains('/') && !f.starts_with('.') && f != THEME_XML
}

/// Themes' names before 0.6.0, still the built-ins' in the app's settings (`BuiltinThemeFiles.LEGACY`).
const OLD_BUILT_IN: [&str; 11] = [
    "MaterialLight",
    "MaterialDark",
    "PixelLight",
    "PixelDark",
    "NordLight",
    "NordDark",
    "DeepBlue",
    "Monokai",
    "AMOLEDBlack",
    "MonetLight",
    "MonetDark",
];

/// Whether Android lists a theme of this name, its directory's there (`ThemePackFiles.listed`).
pub fn listed(name: &str) -> bool {
    valid_name(&to_nfc(name))
        && !name.contains('/')
        && !name.starts_with('.')
        && !name.ends_with("#light")
        && !name.ends_with("#dark")
        && !THEMES.iter().any(|(n, _)| *n == name)
        && !OLD_BUILT_IN.contains(&name)
}

/// [image_side] of the file at `p`, read whole only where its first bytes do not tell: a JPEG's or a HEIF's header
/// may be past other data.
fn side_of(p: &Path) -> io::Result<Option<u32>> {
    const HEAD: u64 = 64 << 10;
    let mut head = Vec::new();
    fs::File::open(p)?.take(HEAD).read_to_end(&mut head)?;
    match image_side(&head) {
        None if head.len() as u64 == HEAD => Ok(image_side(&fs::read(p)?)),
        side => Ok(side),
    }
}

/// An image's longer side by its header, no pixel decoded; None where it is of no kind a phone's photos are, or has
/// none.
fn image_side(b: &[u8]) -> Option<u32> {
    let raster = raster_icon::header(b).map(|h| (h.width as u32, h.height as u32));
    let (w, h) = raster.or_else(|| jpeg(b)).or_else(|| gif(b)).or_else(|| bmp(b)).or_else(|| heif(b))?;
    (w > 0 && h > 0).then_some(w.max(h))
}

fn be16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?)))
}

fn le16(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)))
}

/// Its frame header, the segments before it stepped over.
fn jpeg(b: &[u8]) -> Option<(u32, u32)> {
    if !b.starts_with(&[0xFF, 0xD8]) {
        return None;
    }
    let mut at = 2;
    loop {
        // to the next marker, as libjpeg looks for it
        at += b.get(at..)?.iter().position(|&x| x == 0xFF)?;
        at += b[at..].iter().position(|&x| x != 0xFF)?;
        let marker = b[at];
        at += 1;
        match marker {
            0x00 | 0x01 | 0xD0..=0xD8 => {}
            0xC0..=0xCF if !matches!(marker, 0xC4 | 0xC8 | 0xCC) => return Some((be16(b, at + 5)?, be16(b, at + 3)?)),
            0xD9 | 0xDA => return None,
            _ => at += be16(b, at)?.max(2) as usize,
        }
    }
}

/// Its screen, or its first frame where that is past it: a decoder makes the canvas as large.
fn gif(b: &[u8]) -> Option<(u32, u32)> {
    if !b.starts_with(b"GIF8") {
        return None;
    }
    let colors = |flags: u8| if flags & 0x80 == 0 { 0 } else { 3 << ((flags & 7) + 1) };
    let mut at = 13 + colors(*b.get(10)?);
    // extensions: a label, then blocks up to an empty one
    while *b.get(at)? == 0x21 {
        at += 2;
        while *b.get(at)? != 0 {
            at += 1 + usize::from(b[at]);
        }
        at += 1;
    }
    let end = |from: usize| Some(le16(b, at + from)? + le16(b, at + from + 4)?);
    (b[at] == 0x2C).then_some(())?;
    Some((le16(b, 6)?.max(end(1)?), le16(b, 8)?.max(end(3)?)))
}

fn bmp(b: &[u8]) -> Option<(u32, u32)> {
    if !b.starts_with(b"BM") {
        return None;
    }
    if le16(b, 14)? == 12 {
        return Some((le16(b, 18)?, le16(b, 20)?));
    }
    let side = |at: usize| Some(i32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?).unsigned_abs());
    Some((side(18)?, side(22)?))
}

/// HEIC or AVIF: the largest size any of its images is said to have (`ispe`), a grid's whole among them; only in its
/// `meta` box, where a decoder looks.
fn heif(b: &[u8]) -> Option<(u32, u32)> {
    if b.get(4..8)? != b"ftyp" {
        return None;
    }
    let side = |w: &[u8], at: usize| Some(u32::from_be_bytes(w.get(at..at + 4)?.try_into().ok()?));
    let (mut most, mut rest) = (None, b);
    while let Some(kind) = rest.get(4..8) {
        // 1: a long size after the type; 0: to the end
        let len = match side(rest, 0)? {
            0 => Some(rest.len()),
            1 => rest.get(8..16).and_then(|n| usize::try_from(u64::from_be_bytes(n.try_into().ok()?)).ok()),
            n => Some(n as usize),
        };
        // no box: what some phones put after the last
        let Some(whole) = len.and_then(|l| rest.get(..l)).filter(|w| w.len() >= 8) else { break };
        if kind == b"meta" {
            // type, version and flags, width, height
            let sizes = whole.windows(16).filter(|w| w.starts_with(b"ispe"));
            most = sizes.filter_map(|w| Some((side(w, 8)?, side(w, 12)?))).chain(most).max_by_key(|(w, h)| *w.max(h));
        }
        rest = &rest[whole.len()..];
    }
    most
}

#[cfg(test)]
mod tests {
    use super::{image_side, side_of};

    #[test]
    fn a_header_past_the_first_bytes_is_read_from_the_whole_file() {
        // two segments of 64 KB before the frame header
        let mut jpeg = vec![0xFF, 0xD8];
        for _ in 0..2 {
            jpeg.extend([0xFF, 0xE1, 0xFF, 0xFF]);
            jpeg.extend(std::iter::repeat_n(0, 0xFFFF - 2));
        }
        jpeg.extend([0xFF, 0xC0, 0, 17, 8, 0x10, 0, 0x20, 0, 3]);
        let dir = tempfile::TempDir::new().unwrap();
        let p = dir.path().join("a.jpg");
        std::fs::write(&p, &jpeg).unwrap();
        assert_eq!(side_of(&p).unwrap(), Some(0x2000));
        std::fs::write(&p, &jpeg[..1000]).unwrap();
        assert_eq!(side_of(&p).unwrap(), None);
    }

    #[test]
    fn an_images_side_is_read_from_its_header() {
        let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        png.extend([0, 0, 0x75, 0x30, 0, 0, 0, 1]);
        assert_eq!(image_side(&png), Some(30_000));
        // an EXIF segment with a thumbnail's frame header inside it, then its own
        let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, 11, 0xFF, 0xC0, 0, 17, 8, 0, 9, 0, 9];
        jpeg.extend([0xFF, 0xC2, 0, 17, 8, 0x10, 0, 0x20, 0, 3]);
        assert_eq!(image_side(&jpeg), Some(0x2000));
        assert_eq!(image_side(&jpeg[..16]), None, "cut before it");
        // a colour table of two, a comment, the first frame
        let gif = |left: u8, width: u8| {
            let mut b = b"GIF89a\x05\0\x07\0\x80\0\0rgbrgb\x21\xFE\x02hi\0\x2C".to_vec();
            b.extend([left, 0, 0, 0, 0, width, 7, 0, 0]);
            b
        };
        assert_eq!(image_side(&gif(0, 0)), Some(7));
        assert_eq!(image_side(&gif(9, 0x40)), Some(0x4009), "a first frame past its screen");
        let mut bmp = b"BM".to_vec();
        bmp.extend([0; 12]);
        bmp.extend([40, 0, 0, 0, 3, 0, 0, 0, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!(image_side(&bmp), Some(4), "upside down");
        let of = |kind: &[u8], body: &[u8]| [&(8 + body.len() as u32).to_be_bytes()[..], kind, body].concat();
        let ispe = |w: u32, h: u32| of(b"ispe", &[[0; 4], w.to_be_bytes(), h.to_be_bytes()].concat());
        let meta = of(b"meta", &[ispe(512, 512), ispe(0x2000, 0x1000)].concat());
        let heic = [of(b"ftyp", b"heic"), meta.clone()].concat();
        assert_eq!(image_side(&heic), Some(0x2000));
        // a small one's bytes where no decoder looks, the pixels before its own
        let (free, long) = (of(b"free", &ispe(100, 100)), vec![0u8; 2 << 20]);
        let mdat = [&[0, 0, 0, 1][..], b"mdat", &(16 + long.len() as u64).to_be_bytes(), &long].concat();
        assert_eq!(image_side(&[of(b"ftyp", b"heic"), free.clone(), mdat, meta].concat()), Some(0x2000));
        assert_eq!(image_side(&[of(b"ftyp", b"heic"), free].concat()), None);
        assert_eq!(image_side(b"text"), None);
    }
}
