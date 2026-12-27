//! What the skins' tests and examples/sameness.rs share: a conversion told as Kotlin's SkinCorpus tells it.
#![allow(dead_code)]
use std::fs;
use std::path::Path;
use std::rc::Rc;
use youmo_scene::layout::check::Sources;
use youmo_scene::skin::files::{Entries, SkinPlatform};
use youmo_scene::skin::pixels::{Pixels, PixelsImage, SkinImage};
use youmo_scene::skin::theme::{SkinConversion, SkinOutput};
use youmo_scene::skin::{Reason, converter};

fn be32(b: &[u8], at: usize) -> i32 {
    i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// A picture as Kotlin hands it over: width, height and the ARGB ints, big-endian; what is after them not read.
pub fn picture(b: &[u8]) -> Option<Pixels> {
    if b.len() < 8 {
        return None;
    }
    let (w, h) = (be32(b, 0), be32(b, 4));
    let size = w as i64 * h as i64;
    if w <= 0 || h <= 0 || (b.len() as i64) < 8 + 4 * size {
        return None;
    }
    Some(Pixels::with(w, h, (0..size as usize).map(|i| be32(b, 8 + 4 * i)).collect()))
}

// the app's layouts and fragments, as SkinFixtures.appLayouts reads them
pub fn app_layouts() -> &'static Sources {
    thread_local! {
        static SOURCES: &'static Sources = {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonMain/layouts");
            let mut texts: Vec<(String, String)> = fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter(|p| p.extension().is_some_and(|e| e == "xml"))
                .map(|p| (p.file_stem().unwrap().to_string_lossy().to_string(), fs::read_to_string(&p).unwrap()))
                .collect();
            texts.sort();
            let (fragments, layouts) = texts.into_iter().partition(|(id, _)| id == "grouped-bottom");
            Box::leak(Box::new(Sources::new(layouts, fragments)))
        };
    }
    SOURCES.with(|s| *s)
}

pub fn fnv(b: impl IntoIterator<Item = u8>) -> String {
    let h = b.into_iter().fold(0xcbf29ce484222325u64, |h, x| (h ^ x as u64).wrapping_mul(0x100000001b3));
    format!("{h:016x}")
}

fn text(out: &mut String, head: &str, t: &str) {
    out.push_str(&format!("{head}\t{}\n{t}\n", t.len()));
}

/// SkinCorpus.result.
fn result(c: &SkinConversion) -> String {
    let mut out = format!("name\t{}\n", c.name);
    for (k, v) in &c.notes.0 {
        out.push_str(&format!("note\t{}{}\n", k.name(), v.iter().map(|a| format!("\t{a}")).collect::<String>()));
    }
    for f in &c.files {
        match f {
            SkinOutput::Image { name, pixels, max_bytes, shrink } => out.push_str(&format!(
                "image\t{name}\t{}\t{}\t{max_bytes}\t{shrink}\t{}\n",
                pixels.width,
                pixels.height,
                fnv(pixels.argb.iter().flat_map(|p| p.to_be_bytes()))
            )),
            SkinOutput::Bytes { name, bytes } => {
                out.push_str(&format!("bytes\t{name}\t{}\t{}\n", bytes.len(), fnv(bytes.iter().copied())))
            }
        }
    }
    for (id, t) in &c.layouts {
        text(&mut out, &format!("layout\t{id}"), t);
    }
    text(&mut out, "xml", &c.theme_xml);
    if c.theme_xml_with_layouts != c.theme_xml {
        text(&mut out, "xmlWithLayouts", &c.theme_xml_with_layouts);
    }
    out
}

thread_local! {
    static PANICS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    static LAST_PANIC: std::cell::RefCell<String> = const { std::cell::RefCell::new(String::new()) };
    pub static CONVERTING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

// the panics a hostile skin makes on purpose, counted and not printed; the test's own still told
pub fn count_panics() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if CONVERTING.get() {
                PANICS.set(PANICS.get() + 1);
                let p = info.payload();
                let m = p.downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| p.downcast_ref::<String>().cloned());
                LAST_PANIC.set(m.unwrap_or_default());
            } else {
                before(info);
            }
        }))
    });
}

/// [converter::convert]'s outcome and it told; a panic it caught, as Kotlin's runtime exception caught, says only that:
/// the messages are each language's own (one the layout writer caught before a deliberate BROKEN is no such panic).
pub fn converted(entries: &Entries, platform: &dyn SkinPlatform, file: &str) -> (Option<SkinConversion>, String) {
    let panics = PANICS.get();
    CONVERTING.set(true);
    let converted = converter::convert(entries, platform, file);
    CONVERTING.set(false);
    match converted {
        Ok(c) => {
            let said = result(&c);
            (Some(c), said)
        }
        Err(e) if e.reason == Reason::Broken && PANICS.get() > panics && LAST_PANIC.with_borrow(|m| *m == e.detail) => {
            (None, "error\tBROKEN\tcaught\n".to_string())
        }
        Err(e) => (None, format!("error\t{}\t{}\n", e.reason.name(), e.detail)),
    }
}

/// A blob of the corpus: hex, a word repeated once as `(<times>x<word>)`.
pub fn unpack(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let hex = |i: usize| u8::from_str_radix(&s[i..i + 2], 16).unwrap();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'(' {
            let x = s[i..].find('x').unwrap() + i;
            let n: usize = s[i + 1..x].parse().unwrap();
            let word: Vec<u8> = (0..4).map(|k| hex(x + 1 + 2 * k)).collect();
            for _ in 0..n {
                out.extend_from_slice(&word);
            }
            i = x + 1 + 8 + 1;
        } else {
            out.push(hex(i));
            i += 2;
        }
    }
    out
}

/// The files of the corpus's case `<stem>.txt`, and the file name it was converted under.
pub fn case(stem: &str) -> (Entries, String) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonTest/data/skin-corpus");
    let text = fs::read_to_string(dir.join(format!("{stem}.txt"))).unwrap();
    let mut file = String::new();
    let mut entries = Entries::new();
    for line in text.split_once("\n===\n").unwrap().0.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        match parts[0] {
            "platform" => {}
            "file" => file = parts[1].to_string(),
            "in" => entries.put(
                parts[1].to_string(),
                unpack(fs::read_to_string(dir.join("blobs").join(parts[2])).unwrap().trim_end()),
            ),
            _ => panic!("{line}"),
        }
    }
    (entries, file)
}

/// SkinFixtures.Platform: pictures in the corpus's own format, the app's layouts.
pub struct Fixtures;

impl SkinPlatform for Fixtures {
    fn image(&self, b: &[u8]) -> Option<Rc<dyn SkinImage>> {
        picture(b.strip_prefix(b"IMG")?).map(|p| Rc::new(PixelsImage(p)) as Rc<dyn SkinImage>)
    }

    fn legacy_text(&self, _: &[u8]) -> String {
        String::new()
    }

    fn layout_sources(&self) -> Option<&Sources> {
        Some(app_layouts())
    }
}
