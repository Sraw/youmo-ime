//! What Rust makes of the cases engine-binding's SceneSamenessTest wrote to a folder, for it to compare with Kotlin's:
//! `sameness <folder>` reads cases.txt, a case a line (its kind, then its fields, apart by tabs, escaped), and writes
//! rust.txt, each one's answer on the same line. `blobs/<hash>` is a file's bytes; `handed/<what>-<hash>` what Kotlin's
//! platform made of them: a digit (0 nothing, 1 what follows, 2 it threw, 3 past the limit), then its bytes.
#[path = "../tests/common/skins.rs"]
mod skins;

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use youmo_scene::built_in;
use youmo_scene::keys::default_marks;
use youmo_scene::kt::encoded;
use youmo_scene::layout::check::Sources;
use youmo_scene::layout::reader as layout_reader;
use youmo_scene::look::{Keys, reader, theme, writer};
use youmo_scene::parsed::Parsed;
use youmo_scene::skin::files::{Entries, SkinPlatform};
use youmo_scene::skin::pixels::{PixelsImage, SkinImage};
use youmo_scene::skin::{Reason, SkinError};

fn main() {
    skins::count_panics();
    youmo_golden::answer_cases(answer);
}

fn answer(kind: &str, fields: &[String], dir: &Path) -> Vec<String> {
    match kind {
        "look" => look(&fields[0]),
        "skin" => skin(fields, dir),
        "sogou-key" => sogou_key(),
        "marks" => marks(&fields[0]),
        _ => panic!("no case of kind {kind}"),
    }
}

/// A theme 3.0's text: the reader's word, then theme.xml, its files' names and the json written.
fn look(text: &str) -> Vec<String> {
    let file = match reader::read(text, Keys::MAX_OVERRIDES) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => return vec![p.iter().map(|p| p.to_string()).collect::<Vec<_>>().join("; ")],
    };
    let names = theme::file_names(&file.look);
    vec![
        "ok".into(),
        theme::xml(&file).unwrap_or_else(|e| format!("no xml: {e}")),
        names.iter().map(|(p, n)| format!("{} {}", encoded(p), encoded(n))).collect::<Vec<_>>().join("\n"),
        writer::write(&file),
    ]
}

/// A layout's corner marks before any setting, as the app's files of them are written.
fn marks(text: &str) -> Vec<String> {
    let Some(layout) = layout_reader::layout(text).or_null() else { return vec!["does not read".into()] };
    let bottom = layout_reader::fragment(built_in::layout("grouped-bottom").unwrap()).or_null().unwrap();
    let nodes = default_marks::nodes(&layout, &vec![("grouped-bottom".into(), bottom)]);
    let variant = default_marks::variant_of(&layout, None);
    [true, false].map(|up| default_marks::json(&default_marks::shortcuts(&variant, &Vec::new(), up, &nodes))).into()
}

/// A skin: its file's name, then each of its files' names and hashes.
fn skin(fields: &[String], dir: &Path) -> Vec<String> {
    let mut entries = Entries::new();
    for f in fields[1..].chunks(2) {
        entries.put(f[0].clone(), fs::read(dir.join("blobs").join(&f[1])).unwrap());
    }
    let platform = Handed { dir: dir.join("handed"), missing: RefCell::default() };
    let (_, said) = skins::converted(&entries, &platform, &fields[0]);
    // asked for what Kotlin did not ask: a difference though the skin came out the same
    let missing = platform.missing.into_inner();
    if missing.is_empty() { vec![said] } else { vec![said, format!("Kotlin asked for no {}", missing.join(", "))] }
}

#[cfg(feature = "sealed-skins")]
fn sogou_key() -> Vec<String> {
    use youmo_scene::skin::files::{SOGOU_IV, SOGOU_KEY};
    vec![SOGOU_KEY.into(), SOGOU_IV.into()]
}

#[cfg(not(feature = "sealed-skins"))]
fn sogou_key() -> Vec<String> {
    vec!["built without sealed-skins".into()]
}

/// Kotlin's platform's own answers.
struct Handed {
    dir: PathBuf,
    missing: RefCell<Vec<String>>,
}

impl Handed {
    // its first byte, and what follows
    fn of(&self, what: &str, b: &[u8]) -> (u8, Vec<u8>) {
        let name = format!("{what}-{}", skins::fnv(b.iter().copied()));
        let Ok(mut made) = fs::read(self.dir.join(&name)) else {
            self.missing.borrow_mut().push(name);
            return (b'0', Vec::new());
        };
        let head = made.remove(0);
        assert_ne!(head, b'2', "a decoder failed");
        (head, made)
    }
}

impl SkinPlatform for Handed {
    fn image(&self, b: &[u8]) -> Option<Rc<dyn SkinImage>> {
        Some(Rc::new(PixelsImage(skins::picture(&self.of("image", b).1)?)))
    }

    fn legacy_text(&self, b: &[u8]) -> String {
        String::from_utf8(self.of("text", b).1).unwrap()
    }

    fn sogou_plain(&self, b: &[u8], max: i32) -> Result<Option<Vec<u8>>, SkinError> {
        match self.of(&format!("plain{max}"), b) {
            (b'1', p) => Ok(Some(p)),
            (b'3', _) => Err(SkinError::new(Reason::UnpackedTooBig)),
            _ => Ok(None),
        }
    }

    fn layout_sources(&self) -> Option<&Sources> {
        Some(skins::app_layouts())
    }

    fn font_reads(&self, b: &[u8]) -> bool {
        self.of("font", b).0 == b'1'
    }
}
