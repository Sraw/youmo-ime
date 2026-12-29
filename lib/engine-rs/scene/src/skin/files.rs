//! `SkinFiles.kt` and `SkinPlatform`: a skin's files by name, as the platform unpacked them (in memory, held to
//! [limits]; names `/`-separated, no `..`), read as text, INI or images here, each image decoded once. Nothing here
//! touches a disk: a name in a skin never becomes a path.

use super::SkinError;
use super::look::SkinFill;
use super::patch;
use super::pixels::{Pixels, PxBox, SkinImage};
use super::text::{self, Ini};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

/// What the platform does for the converter: decoding pictures and old text, opening a Sogou container.
pub trait SkinPlatform {
    /// Past [limits::MAX_IMAGE_PIXELS] is checked before decoding.
    fn image(&self, bytes: &[u8]) -> Option<Rc<dyn SkinImage>>;

    /// GB18030, as old Chinese skins are written.
    fn legacy_text(&self, bytes: &[u8]) -> String;

    /// A Sogou container's (its `Skin` header and all) payload, decrypted ([SOGOU_KEY], [SOGOU_IV]) and inflated to
    /// exactly its stated length of at most [max_bytes]; none where any of it fails, `UNPACKED_TOO_BIG` where the
    /// stated length, of a payload that opens, is past [max_bytes].
    fn sogou_plain(&self, _container: &[u8], _max_bytes: i32) -> Result<Option<Vec<u8>>, SkinError> {
        Ok(None)
    }

    /// The app's layouts and fragments, which a skin's boards are written on; none: no layouts written.
    fn layout_sources(&self) -> Option<&crate::layout::check::Sources> {
        None
    }

    /// Whether [bytes], a font's, are one the system opens: a theme with one it does not is refused whole.
    fn font_reads(&self, _bytes: &[u8]) -> bool {
        true
    }

    /// Whether the import is to end (out of time, or let go): no more is drawn, and what came of it is the asker's to
    /// refuse.
    fn stopped(&self) -> bool {
        false
    }
}

// AES-256-CBC, from the MIT-licensed unSSF project
#[cfg(feature = "sealed-skins")]
pub const SOGOU_KEY: &str = "5236461AD38503669045162879033623DDBE6F03FF04E3CAD57FFCA350E49ED9";
#[cfg(feature = "sealed-skins")]
pub const SOGOU_IV: &str = "E07AAD35E090AA038A51FD05DF8C5D0F";

/// A skin's files in the order given (the order a reader's "first" is of), found by name; a copy shares their bytes.
#[derive(Clone, Default)]
pub struct Entries {
    list: Vec<(String, Rc<Vec<u8>>)>,
    index: HashMap<String, usize>,
}

impl Entries {
    pub fn new() -> Entries {
        Entries::default()
    }

    /// Replacing one of the same name in its place, as a `LinkedHashMap`.
    pub fn put(&mut self, name: String, bytes: Vec<u8>) {
        self.share(name, Rc::new(bytes));
    }

    fn share(&mut self, name: String, bytes: Rc<Vec<u8>>) {
        match self.index.get(&name) {
            Some(&i) => self.list[i].1 = bytes,
            None => {
                self.index.insert(name.clone(), self.list.len());
                self.list.push((name, bytes));
            }
        }
    }

    pub fn get(&self, name: &str) -> Option<&[u8]> {
        self.index.get(name).map(|&i| self.list[i].1.as_slice())
    }

    /// Those [name] gives one to, under it, in their order.
    pub fn renamed<'n>(&'n self, name: impl Fn(&'n str) -> Option<&'n str>) -> Entries {
        let mut out = Entries::new();
        for (n, b) in &self.list {
            if let Some(to) = name(n) {
                out.share(to.to_string(), b.clone());
            }
        }
        out
    }

    pub fn contains(&self, name: &str) -> bool {
        self.index.contains_key(name)
    }

    pub fn names(&self) -> impl Iterator<Item = &str> + Clone {
        self.list.iter().map(|(n, _)| n.as_str())
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.list.iter().map(|(n, b)| (n.as_str(), b.as_slice()))
    }

    fn entry(&self, name: &str) -> Option<(&str, &[u8])> {
        self.index.get(name).map(|&i| (self.list[i].0.as_str(), self.list[i].1.as_slice()))
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }

    pub fn single(&self) -> Option<(&str, &[u8])> {
        if self.list.len() == 1 { self.iter().next() } else { None }
    }
}

impl FromIterator<(String, Vec<u8>)> for Entries {
    fn from_iter<T: IntoIterator<Item = (String, Vec<u8>)>>(iter: T) -> Self {
        let mut e = Entries::new();
        for (n, b) in iter {
            e.put(n, b);
        }
        e
    }
}

/// A nine-patch picture as read: its pixels, and where its content goes when it says.
type NineRead = (Rc<Pixels>, Option<PxBox>);

pub struct SkinFiles<'a> {
    entries: &'a Entries,
    platform: &'a dyn SkinPlatform,
    // skins are made on systems whose file names have no case: `bg.png` is written for a `BG.PNG`
    by_lower_case: OnceCell<HashMap<String, usize>>,
    images: RefCell<HashMap<String, Option<Rc<dyn SkinImage>>>>,
    kept_pixels: Cell<i64>,
    // all of an image's pixels, by name: one copy however many times it is asked for, counted in the same
    // [kept_pixels] as [images]: one bound for both
    whole: RefCell<HashMap<String, Option<Rc<Pixels>>>>,
    // the pictures handed to a look by [face], by name: they live as long as it, so they are not let go with the others
    held: RefCell<HashMap<String, Rc<Pixels>>>,
    // the pictures inside the `.9.png` handed to a look by [nine], by name
    nines: RefCell<HashMap<String, NineRead>>,
    held_pixels: Cell<i64>,
    image_failed: Cell<bool>,
}

impl<'a> SkinFiles<'a> {
    pub fn new(entries: &'a Entries, platform: &'a dyn SkinPlatform) -> SkinFiles<'a> {
        SkinFiles {
            entries,
            platform,
            by_lower_case: OnceCell::new(),
            images: RefCell::default(),
            kept_pixels: Cell::new(0),
            whole: RefCell::default(),
            held: RefCell::default(),
            nines: RefCell::default(),
            held_pixels: Cell::new(0),
            image_failed: Cell::new(false),
        }
    }

    pub fn names(&self) -> impl Iterator<Item = &'a str> + Clone {
        self.entries.names()
    }

    pub fn entries(&self) -> &'a Entries {
        self.entries
    }

    /// Whether an image failed to decode, was past the limits or is not there (said to the user once).
    pub fn image_failed(&self) -> bool {
        self.image_failed.get()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.entries.contains(name)
    }

    pub fn bytes(&self, name: &str) -> Option<&'a [u8]> {
        self.entries.get(name)
    }

    /// The first of [names] there is, else the first there is in another case.
    pub fn first(&self, names: &[&str]) -> Option<&'a str> {
        if let Some((n, _)) = names.iter().find_map(|n| self.entries.entry(n)) {
            return Some(n);
        }
        let by = self.by_lower_case.get_or_init(|| {
            let mut m = HashMap::new();
            for (i, n) in self.entries.names().enumerate() {
                m.entry(n.to_lowercase()).or_insert(i);
            }
            m
        });
        names.iter().find_map(|n| by.get(&n.to_lowercase())).map(|&i| self.entries.list[i].0.as_str())
    }

    /// A picture the skin names is not in it: said as one that does not read is.
    pub fn missing(&self) {
        self.image_failed.set(true);
    }

    /// [name] as text, or "" where it is not there or past [limits::MAX_TEXT_BYTES].
    pub fn text(&self, name: Option<&str>) -> String {
        let Some(b) = name.and_then(|n| self.entries.get(n)) else { return String::new() };
        if b.len() > super::limits::MAX_TEXT_BYTES {
            return String::new();
        }
        text::decode(b, &|b| self.platform.legacy_text(b))
    }

    pub fn ini(&self, name: Option<&str>) -> Ini {
        text::ini(&self.text(name))
    }

    /// [name] decoded, or none (not there, not an image, past the limits). Kept to be read again (an atlas, a key's
    /// tile at a time) within [limits::MAX_KEPT_PIXELS]: past it, those kept are let go, decoded again if asked for.
    pub fn image(&self, name: Option<&str>) -> Option<Rc<dyn SkinImage>> {
        let name = name?;
        let bytes = self.entries.get(name)?;
        if let Some(i) = self.images.borrow().get(name) {
            return i.clone();
        }
        let image = self.platform.image(bytes);
        if image.is_none() {
            self.image_failed.set(true);
        }
        self.keep(image.as_ref().map_or(0, |i| i.width() as i64 * i.height() as i64));
        self.images.borrow_mut().insert(name.to_string(), image.clone());
        image
    }

    /// All of [name]'s pixels, or none: the same [Pixels] each time (read, never drawn into). Only these are kept, not
    /// the decoded image too (unless [image] kept it already).
    pub fn pixels(&self, name: Option<&str>) -> Option<Rc<Pixels>> {
        let name = name?;
        let bytes = self.entries.get(name)?;
        if let Some(p) = self.held.borrow().get(name) {
            return Some(p.clone());
        }
        if let Some(p) = self.whole.borrow().get(name) {
            return p.clone();
        }
        let known = self.images.borrow().get(name).cloned();
        let image = match known {
            Some(i) => i,
            None => {
                let i = self.platform.image(bytes);
                if i.is_none() {
                    self.image_failed.set(true);
                }
                i
            }
        };
        let px = image.as_ref().map(|i| Rc::new(i.pixels(0, 0, i.width(), i.height())));
        self.keep(image.as_ref().map_or(0, |i| i.width() as i64 * i.height() as i64));
        self.whole.borrow_mut().insert(name.to_string(), px.clone());
        px
    }

    /// [pixels] of [name] for a look to hold (a key's face, a picture under them), counted by [hold]; none past the most.
    pub fn face(&self, name: Option<&str>) -> Option<Rc<Pixels>> {
        let name = name?;
        if self.held.borrow().contains_key(name) {
            return self.pixels(Some(name));
        }
        let px = self.pixels(Some(name)).filter(|p| self.hold(p.width, p.height))?;
        self.held.borrow_mut().insert(name.to_string(), px.clone());
        Some(px)
    }

    /// [face] of an uncompiled `.9.png`: the picture inside its border, cut once however many keys share it. A fill of
    /// its own each time: the theme's files are named by the fill.
    pub fn nine(&self, name: Option<&str>) -> Option<SkinFill> {
        let name = name?;
        if let Some((px, insets)) = self.nines.borrow().get(name) {
            return Some(SkinFill::image(px.clone(), *insets));
        }
        let px = self.pixels(Some(name)).filter(|p| self.hold(p.width, p.height))?;
        let fill = patch::nine(&px);
        if let SkinFill::Image(i) = &fill {
            self.nines.borrow_mut().insert(name.to_string(), (i.pixels.clone(), i.insets));
        }
        Some(fill)
    }

    /// Whether a look may hold [width]×[height] more pixels: past [limits::MAX_HELD_PIXELS] none is given and the skin is
    /// refused ([too_big]) once it is read.
    pub fn hold(&self, width: i32, height: i32) -> bool {
        self.held_pixels.set(self.held_pixels.get() + i64::from(width) * i64::from(height));
        !self.too_big()
    }

    /// Whether the skin's looks asked for more pixels than they may hold.
    pub fn too_big(&self) -> bool {
        self.held_pixels.get() > super::limits::MAX_HELD_PIXELS
    }

    // [size] more pixels kept: past [limits::MAX_KEPT_PIXELS] all those kept (decoded and whole) are let go first
    fn keep(&self, size: i64) {
        if self.kept_pixels.get() + size > super::limits::MAX_KEPT_PIXELS {
            self.images.borrow_mut().clear();
            self.whole.borrow_mut().clear();
            self.kept_pixels.set(0);
        }
        self.kept_pixels.set(self.kept_pixels.get() + size);
    }

    /// [bytes] decoded as an image (a preview not named in the skin), or none.
    pub fn decode(&self, bytes: Option<&[u8]>) -> Option<Pixels> {
        let i = self.platform.image(bytes?)?;
        Some(i.pixels(0, 0, i.width(), i.height()))
    }

    pub fn platform(&self) -> &'a dyn SkinPlatform {
        self.platform
    }
}
