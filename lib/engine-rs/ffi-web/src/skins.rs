//! Another input method's skin and a theme 3.0 converted for the page. The page decrypts, decodes pictures and writes
//! PNGs; it is asked for nothing half way: a conversion lacking a picture answers which it wants, and is asked
//! again with them.
use crate::json;
use crate::web::{Answer, Answered, Ask, failed, ok, problem};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use youmo_scene::layout::check::Sources;
use youmo_scene::look::{self, Keys};
use youmo_scene::parsed::Parsed;
use youmo_scene::skin::files::{Entries, SOGOU_IV, SOGOU_KEY, SkinPlatform};
use youmo_scene::skin::pixels::{Pixels, PixelsImage, SkinImage, argb_of};
use youmo_scene::skin::theme::SkinOutput;
use youmo_scene::skin::{Reason, SkinError, converter, limits};

/// What a conversion asks of the page as it runs.
pub trait SkinPage {
    /// GB18030, by the browser's own table.
    fn legacy_text(&self, bytes: &[u8]) -> String;

    /// Whether the conversion is past the time it has.
    fn late(&self) -> bool;
}

/// A page's answer about a file it was asked for.
enum Read<'a> {
    Not,
    Image { width: i32, height: i32, rgba: &'a [u8] },
    Font(bool),
}

/// A Sogou container's payload as the page opened it.
enum Payload<'a> {
    TooBig,
    Plain(&'a [u8]),
}

fn entries(a: &mut Ask<'_>) -> Entries {
    let mut out = Entries::new();
    for _ in 0..a.i32() {
        let (name, bytes) = (a.text(), a.bytes());
        // the first of a name twice, as a ZIP's
        if !out.contains(&name) {
            // never an empty allocation: a file is told by where its bytes are
            let mut own = Vec::with_capacity(bytes.len().max(1));
            own.extend_from_slice(bytes);
            out.put(name, own);
        }
    }
    out
}

/// The skin's files by where their bytes are: a reader hands the platform the very bytes it was given, or a copy.
struct Names<'a> {
    files: &'a Entries,
    at: HashMap<*const u8, &'a str>,
}

impl<'a> Names<'a> {
    fn new(files: &'a Entries) -> Names<'a> {
        Names { files, at: files.iter().map(|(n, b)| (b.as_ptr(), n)).collect() }
    }

    fn of(&self, bytes: &[u8]) -> Option<&'a str> {
        let copied = || self.files.iter().find(|(_, b)| *b == bytes).map(|(n, _)| n);
        self.at.get(&bytes.as_ptr()).copied().or_else(copied)
    }
}

fn refused(e: &SkinError) -> String {
    let name = e.reason.name();
    let problems = json::problems(&problem(format!("{name} {}", e.detail).trim()));
    json::obj([
        ("ok", "false".into()),
        ("reason", json::text(name)),
        ("detail", json::text(&e.detail)),
        ("problems", problems),
        ("warnings", "[]".into()),
    ])
}

fn late() -> SkinError {
    SkinError::with(Reason::Broken, "timed out")
}

pub(crate) fn limits() -> String {
    let own = [
        ("archiveBytes", limits::MAX_ARCHIVE_BYTES),
        ("entries", i64::from(limits::MAX_ENTRIES)),
        ("totalBytes", limits::MAX_TOTAL_BYTES),
        ("ratio", i64::from(limits::MAX_RATIO)),
        ("ratioFrom", limits::RATIO_FROM),
        ("imagePixels", limits::MAX_IMAGE_PIXELS),
    ];
    let cipher = [("sogouKey", SOGOU_KEY), ("sogouIv", SOGOU_IV)];
    json::obj(own.map(|(k, v)| (k, v.to_string())).into_iter().chain(cipher.map(|(k, v)| (k, json::text(v)))))
}

/// The id of a format told apart by the file's name and those in it and not converted, else null.
pub(crate) fn unsupported(a: &mut Ask<'_>) -> String {
    let (file, names) = (a.text(), a.list(Ask::text));
    json::opt(converter::unsupported(&file, &names.iter().map(String::as_str).collect::<Vec<_>>()))
}

/// The file's own files, as the apps' import unpacks it.
pub(crate) fn unpack(a: &mut Ask<'_>, page: &dyn SkinPage) -> Answer {
    let (bytes, file_name) = (a.bytes(), a.text());
    let files = match youmo_skin_zip::entries(bytes, &file_name, &|b| page.legacy_text(b)) {
        Ok(f) => f,
        Err(e) => return Answer { json: refused(&e), bytes: None },
    };
    let mut out = Out::default();
    let list = files.iter().map(|(n, b)| json::obj([("name", json::text(n)), out.bytes(b)]));
    let list = json::list(list.collect::<Vec<_>>());
    Answer { json: ok(&[], [("entries", list)]), bytes: Some(out.0) }
}

struct Opening<'a> {
    page: &'a dyn SkinPage,
    names: Names<'a>,
    prepared: HashMap<String, Payload<'a>>,
}

impl SkinPlatform for Opening<'_> {
    fn image(&self, _bytes: &[u8]) -> Option<Rc<dyn SkinImage>> {
        None
    }

    fn legacy_text(&self, bytes: &[u8]) -> String {
        self.page.legacy_text(bytes)
    }

    fn sogou_plain(&self, container: &[u8], max_bytes: i32) -> Result<Option<Vec<u8>>, SkinError> {
        match self.names.of(container).and_then(|n| self.prepared.get(n)) {
            None => Ok(None),
            Some(Payload::Plain(b)) if b.len() <= max_bytes as usize => Ok(Some(b.to_vec())),
            Some(_) => Err(SkinError::new(Reason::UnpackedTooBig)),
        }
    }
}

/// A skin's files as a reader takes them: each one of those given, by its place among them, or, out of a container,
/// bytes of its own.
pub(crate) fn open(a: &mut Ask<'_>, page: &dyn SkinPage) -> Answer {
    let files = entries(a);
    let prepared = a.list(|a| (a.text(), if a.bool() { Payload::Plain(a.bytes()) } else { Payload::TooBig }));
    let platform = Opening { page, names: Names::new(&files), prepared: prepared.into_iter().collect() };
    let opened = match converter::open(&files, &platform) {
        Ok(o) => o,
        Err(e) => return Answer { json: refused(&e), bytes: None },
    };
    let mut out = Out::default();
    let list = opened.iter().map(|(n, b)| {
        let given = platform.names.at.get(&b.as_ptr());
        let bytes = given.map_or_else(|| out.bytes(b), |of| ("of", json::text(of)));
        json::obj([("name", json::text(n)), bytes])
    });
    let list = json::list(list.collect::<Vec<_>>());
    Answer { json: ok(&[], [("entries", list)]), bytes: Some(out.0) }
}

/// The bytes after an answer's JSON, each piece told by where it is among them.
#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn at(&self, from: usize) -> (&'static str, String) {
        ("at", format!("[{from},{}]", self.0.len()))
    }

    fn bytes(&mut self, b: &[u8]) -> (&'static str, String) {
        let from = self.0.len();
        self.0.extend_from_slice(b);
        self.at(from)
    }

    fn rgba(&mut self, p: &Pixels) -> (&'static str, String) {
        let from = self.0.len();
        self.0.extend(p.argb.iter().flat_map(|c| {
            let [a, r, g, b] = c.to_be_bytes();
            [r, g, b, a]
        }));
        self.at(from)
    }
}

fn pixels(width: i32, height: i32, rgba: &[u8]) -> Option<Pixels> {
    let most = i64::from(width.max(0)) * i64::from(height.max(0));
    if width <= 0 || height <= 0 || most > limits::MAX_IMAGE_PIXELS || rgba.len() as i64 != 4 * most {
        return None;
    }
    let argb = rgba.chunks_exact(4).map(|p| argb_of(p[3].into(), p[0].into(), p[1].into(), p[2].into())).collect();
    Some(Pixels::with(width, height, argb))
}

struct Converting<'a> {
    page: &'a dyn SkinPage,
    names: Names<'a>,
    read: HashMap<String, Read<'a>>,
    wanted: RefCell<Vec<&'a str>>,
    layouts: Option<&'a Sources>,
    stopped: Cell<bool>,
}

impl<'a> Converting<'a> {
    fn read(&self, bytes: &[u8]) -> Option<&Read<'a>> {
        let name = self.names.of(bytes)?;
        let read = self.read.get(name);
        let mut wanted = self.wanted.borrow_mut();
        if read.is_none() && !wanted.contains(&name) {
            wanted.push(name);
        }
        read
    }

    fn late(&self) -> bool {
        self.stopped.set(self.stopped.get() || self.page.late());
        self.stopped.get()
    }
}

impl SkinPlatform for Converting<'_> {
    fn image(&self, bytes: &[u8]) -> Option<Rc<dyn SkinImage>> {
        match self.read(bytes) {
            Some(Read::Image { width, height, rgba }) if !self.late() => {
                Some(Rc::new(PixelsImage(pixels(*width, *height, rgba)?)))
            }
            _ => None,
        }
    }

    fn legacy_text(&self, bytes: &[u8]) -> String {
        if self.late() { String::new() } else { self.page.legacy_text(bytes) }
    }

    fn layout_sources(&self) -> Option<&Sources> {
        self.layouts
    }

    fn font_reads(&self, bytes: &[u8]) -> bool {
        !matches!(self.read(bytes), Some(Read::Font(false)))
    }

    fn stopped(&self) -> bool {
        self.late()
    }
}

/// [open]'s files as a theme's, or the names of those to be read first. `layouts`: none written without them.
pub(crate) fn convert(a: &mut Ask<'_>, page: &dyn SkinPage, layouts: &'static Sources) -> Answer {
    let files = entries(a);
    let read = a.list(|a| {
        let name = a.text();
        let read = match a.u8() {
            0 => Read::Not,
            1 => Read::Image { width: a.i32(), height: a.i32(), rgba: a.bytes() },
            _ => Read::Font(a.bool()),
        };
        (name, read)
    });
    let file_name = a.text();
    let platform = Converting {
        page,
        names: Names::new(&files),
        read: read.into_iter().collect(),
        wanted: RefCell::default(),
        layouts: a.bool().then_some(layouts),
        stopped: Cell::new(false),
    };
    let converted = converter::convert_opened(&files, &platform, &file_name);
    // asked once more: a skin of colours alone reads no picture
    if platform.late() {
        return Answer { json: refused(&late()), bytes: None };
    }
    let wanted = platform.wanted.borrow();
    if !wanted.is_empty() {
        return Answer {
            json: json::obj([("ok", "false".into()), ("wanted", json::texts(wanted.iter()))]),
            bytes: None,
        };
    }
    let c = match converted {
        Ok(c) => c,
        Err(e) => return Answer { json: refused(&e), bytes: None },
    };
    let mut out = Out::default();
    let files = c.files.iter().map(|f| match f {
        SkinOutput::Bytes { name, bytes } => json::obj([("name", json::text(name)), out.bytes(bytes)]),
        SkinOutput::Image { name, pixels, max_bytes, shrink } => json::obj([
            ("name", json::text(name)),
            ("width", pixels.width.to_string()),
            ("height", pixels.height.to_string()),
            out.rgba(pixels),
            ("maxBytes", max_bytes.to_string()),
            ("shrink", shrink.to_string()),
        ]),
    });
    let files = json::list(files.collect::<Vec<_>>());
    let layouts = c.layouts.iter().map(|(id, xml)| json::obj([("id", json::text(id)), ("xml", json::text(xml))]));
    let notes =
        c.notes.0.iter().map(|(n, args)| json::obj([("id", json::text(n.name())), ("args", json::texts(args))]));
    let json = ok(
        &[],
        [
            ("name", json::text(&c.name)),
            ("themeXml", json::text(&c.theme_xml)),
            ("themeXmlWithLayouts", json::text(&c.theme_xml_with_layouts)),
            ("files", files),
            ("layouts", json::list(layouts)),
            ("notes", json::list(notes)),
        ],
    );
    Answer { json, bytes: Some(out.0) }
}

/// An image as the app halves a skin's picture; one that is none answers as failed.
pub(crate) fn resized(a: &mut Ask<'_>) -> Answered<Answer> {
    let image = pixels(a.i32(), a.i32(), a.bytes()).ok_or_else(|| problem("image: not {width, height, rgba}"))?;
    let r = image.resized(a.i32().max(1), a.i32().max(1));
    let mut out = Out::default();
    out.rgba(&r);
    let json = json::obj([("width", r.width.to_string()), ("height", r.height.to_string())]);
    Ok(Answer { json, bytes: Some(out.0) })
}

/// A theme 3.0 as the 4.0 one it draws as; its files' names there and here.
pub(crate) fn convert30(source: &str) -> String {
    let f = match look::reader::read(source, Keys::MAX_OVERRIDES) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => return failed(&p),
    };
    let own = look::ThemeLookFile { name: look::theme::theme_name(&f.name), ..f };
    match look::theme::xml(&own) {
        Err(why) => failed(&problem(why)),
        Ok(xml) => {
            let files = look::theme::file_names(&own.look);
            let files = files.iter().map(|(from, to)| json::list([json::units(from), json::units(to)]));
            ok(
                &[],
                [
                    ("xml", json::text(&xml)),
                    ("name", json::units(&own.name)),
                    ("dark", own.dark.to_string()),
                    ("files", json::list(files)),
                ],
            )
        }
    }
}
