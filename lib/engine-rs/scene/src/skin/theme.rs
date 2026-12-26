//! `SkinTheme.kt`: a [SkinSource]'s looks written as a theme 4.0 pack: `theme.xml`, its pictures, sounds and font.

pub const MIN_APP: &str = "0.6.0";
pub const BOARD: &str = "board.png";
pub const DARK_BOARD_FILE: &str = "board-dark.png";
/// A dark picture's longer side at most (a second board in memory with the first).
pub const DARK_PICTURE_SIDE: i32 = 2048;
/// ime-core's ThemeAssetLimits: MAX_ENTRIES, MAX_TOTAL_BYTES, MAX_THEME_XML_BYTES.
pub const MAX_PACK_ENTRIES: usize = 300;
pub const MAX_PACK_BYTES: i64 = 64 * 1024 * 1024;
pub const MAX_THEME_XML_BYTES: i64 = 1024 * 1024;
/// ThemeReader's, SVG and raster alike.
pub const MAX_ICONS: usize = 200;
pub const MAX_STICKER_SIDE: i32 = 256;
pub const PREVIEW: &str = "preview.png";
pub const MAX_KEY_SIDE: i32 = 512;
pub const MAX_KEY_BYTES: i64 = 2 * 1024 * 1024;
pub const MAX_PICTURE_SIDE: i32 = 4096;
pub const MAX_PICTURE_BYTES: i64 = 16 * 1024 * 1024;
pub const MAX_PREVIEW_SIDE: i32 = 720;
pub const MAX_PREVIEW_BYTES: i64 = 500 * 1024;
/// A skin's width across the keyboard is this many dp: its pixels per dp, whatever the format.
pub const DP_ACROSS: f64 = 360.0;
const WEIGHTS: [i32; 3] = [300, 400, 700];
const SHIFTED: [(&str, &str); 2] = [("shifted", "shift-once"), ("locked", "shift-locked")];
const PNG_OVERHEAD_PER: i64 = 1000;
const PNG_HEADERS: i64 = 1024;
const MAX_DENSITY: i32 = 8;
const MAX_META: usize = 64;
const MAX_FILE_PART: usize = 40;
const SHADOW: &str = "0 2dp 6dp #33000000";
const WHITE: i32 = 0xFFFFFFFFu32 as i32;
const NEAR_BLACK: i32 = 0xFF111111u32 as i32;
const DEFAULT_BOARD: i32 = 0xFFD1D4DBu32 as i32;
const ALT_KEY: i32 = 0xFFBDC2CCu32 as i32;
const DARK_BOARD: f64 = 0.1;
const DARK_TEXT: f64 = 0.2;
const ACTIVE_DARK: f64 = 0.4;
const SOLID_ALPHA: i32 = 0x99;
const GAMMA: f64 = 2.2;

use super::files::SkinPlatform;
use super::icons::{self as skin_icons, Pressed};
use super::layout_writer;
use super::look::{ImageFill, SkinError, SkinFill, SkinKey, SkinLook, SkinNote, SkinSource, Variant};
use super::pixels::{Pixels, PxBox, alpha, argb_of};
use crate::kt::{OMap, oget, oput, round_int, take16, trim};
use crate::theme::{features, raster_icon, reader, values};
use std::rc::Rc;

/// A file of a converted skin's theme, named by the converter; the platform writes it (an image as PNG).
#[derive(Clone, Debug)]
pub enum SkinOutput {
    /// [pixels] as PNG within [max_bytes]; where [shrink], halved in size till it is (a picture stretched anyway), else none.
    Image {
        name: String,
        pixels: Pixels,
        max_bytes: i64,
        shrink: bool,
    },
    Bytes {
        name: String,
        bytes: Vec<u8>,
    },
}

impl SkinOutput {
    pub fn name(&self) -> &str {
        match self {
            SkinOutput::Image { name, .. } | SkinOutput::Bytes { name, .. } => name,
        }
    }
}

// the versions' looks in order, and the second's board as its dark picture
type Looks = (Vec<(Variant, SkinLook)>, Option<Pixels>);
// a rule's selector and its declarations
type Style<'s> = dyn FnMut(&str, &[(&str, Option<String>)]) + 's;

/// A skin converted: the theme's [name], its `theme.xml`, its [files] and what did not carry over ([notes], in the order
/// seen, each with its arguments). [layouts] are `layouts/<id>.xml` by id, not in [files]: the user picks whether they
/// come; with them the theme is [theme_xml_with_layouts], its `min-app` theirs if later.
#[derive(Clone, Debug)]
pub struct SkinConversion {
    pub name: String,
    pub theme_xml: String,
    pub files: Vec<SkinOutput>,
    pub notes: super::look::Notes,
    pub layouts: OMap<String, String>,
    pub theme_xml_with_layouts: String,
}

impl SkinConversion {
    /// Named apart from a theme of the app's own of the same name: 「奶油（皮肤）」.
    pub fn told_apart(mut self) -> Self {
        let name = format!("{}（皮肤）", trim(take16(&self.name, reader::MAX_NAME - 4)));
        let named = |n: &str| format!(" name=\"{}\" variants=", escape(n));
        let (was, now) = (named(&self.name), named(&name));
        for xml in [&mut self.theme_xml, &mut self.theme_xml_with_layouts] {
            *xml = xml.replacen(&was, &now, 1);
        }
        self.name = name;
        self
    }
}

/// A board's layout as written (`SkinLayoutWriter.Written`): [lacks] each a `lacks` finding's arguments.
#[derive(Clone, Debug)]
pub struct Written {
    pub text: String,
    pub min_app: String,
    pub dropped: i32,
    pub lacks: Vec<Vec<String>>,
}

struct Planned {
    name: String,
    normal: Pixels,
    pressed_image: Option<Pixels>,
    pressed: Pressed,
    tinted: bool,
}

/// A picture as it is stretched and by how much of it a dp is.
#[derive(PartialEq)]
struct Drawn(*const Pixels, Option<PxBox>, f64);

/// A skin's looks written as a theme 4.0 pack, for the import's own check to read as any pack. A second version
/// restates what the first set that it has not, so a light style never shows in the dark; file names are its own,
/// never a name from the skin.
pub struct SkinTheme<'s> {
    source: &'s dyn SkinSource,
    decode: &'s dyn Fn(&[u8]) -> Option<Pixels>,
    fallback_name: String,
    platform: &'s dyn SkinPlatform,
    files: OMap<String, SkinOutput>,
    uses063: bool,
    // a key's mark colours, after the shared `key mark` (as specific as `key mark`, they come later)
    marks: Vec<(String, String)>,
    // a picture (the reader's one copy of it) as it is stretched: written once, whichever keys have it
    written: Vec<(Drawn, String)>,
}

/// The pack's limits (ime-core's ThemeAssetLimits) less what is written regardless: theme.xml, the layouts and those written.
struct Budget {
    entries: i64,
    bytes: i64,
}

impl Budget {
    fn new(layouts: &[i64], written: &OMap<String, SkinOutput>) -> Budget {
        Budget {
            entries: MAX_PACK_ENTRIES as i64 - 1 - layouts.len() as i64 - written.len() as i64,
            bytes: MAX_PACK_BYTES
                - MAX_THEME_XML_BYTES
                - layouts.iter().sum::<i64>()
                - written.iter().map(|(_, o)| Budget::bound(o)).sum::<i64>(),
        }
    }

    /// Whether [out] fits in what is left, and if so counted.
    fn take(&mut self, out: &SkinOutput) -> bool {
        let b = Budget::bound(out);
        if self.entries < 1 || b > self.bytes {
            return false;
        }
        self.entries -= 1;
        self.bytes -= b;
        true
    }

    // one halved till within its bytes is at most those
    fn bound(o: &SkinOutput) -> i64 {
        match o {
            SkinOutput::Bytes { bytes, .. } => bytes.len() as i64,
            SkinOutput::Image { pixels, max_bytes, shrink, .. } => {
                let b = png_bound(pixels.width, pixels.height);
                if *shrink { b.min(*max_bytes) } else { b }
            }
        }
    }
}

type Styles = Vec<String>;

impl<'s> SkinTheme<'s> {
    pub fn new(
        source: &'s dyn SkinSource,
        decode: &'s dyn Fn(&[u8]) -> Option<Pixels>,
        fallback_name: &str,
        platform: &'s dyn SkinPlatform,
    ) -> SkinTheme<'s> {
        SkinTheme {
            source,
            decode,
            fallback_name: fallback_name.to_string(),
            platform,
            files: Vec::new(),
            uses063: false,
            marks: Vec::new(),
            written: Vec::new(),
        }
    }

    // a second version's board kept only as its dark picture, made small as it is read: two boards in memory at most
    fn read_looks(&self) -> Result<Looks, SkinError> {
        let mut order = self.source.variants();
        order.sort_by_key(|v| *v as u8);
        let mut main_board: Option<Pixels> = None;
        let mut dark_picture = None;
        let mut looks = Vec::new();
        for (i, v) in order.iter().enumerate() {
            let mut look = self.source.look(*v)?;
            if i == 0 {
                main_board = look.board.clone();
            } else {
                dark_picture = look.board.as_ref().and_then(|b| dark_of(b, main_board.as_ref()));
                look.board = None;
            }
            // ⏎ is a function key to every skin's own app; to a theme `key.function` is not it, and `key` would be
            if look.key("key.enter").is_none()
                && let Some(function) = look.key("key.function").cloned()
            {
                oput(&mut look.keys, "key.enter".into(), function);
            }
            legible(&mut look);
            looks.push((*v, look));
        }
        Ok((looks, dark_picture))
    }

    pub fn write(mut self) -> Result<SkinConversion, SkinError> {
        let (mut looks, dark_board) = self.read_looks()?;
        let first = looks[0].0;
        if looks[0].1.font.as_ref().is_some_and(|(_, b)| !self.platform.font_reads(b)) {
            looks[0].1.font = None;
            looks[0].1.notes.add(super::look::SkinNote::Font);
        }
        let main = &looks[0].1;
        let mut notes = super::look::Notes::default();
        for (_, l) in &looks {
            for (n, args) in &l.notes.0 {
                if !notes.has(*n) {
                    notes.0.push((*n, args.clone()));
                }
            }
        }
        let layouts = self.layouts(main, &mut notes);
        let variants = variants(&looks, main);
        let mut body: Vec<String> = Vec::new();
        body.extend(color_lines(&looks, first));
        let board = main.board.as_ref().map(|b| capped(b, MAX_PICTURE_SIDE));
        if let Some(b) = &board {
            self.add(SkinOutput::Image {
                name: BOARD.into(),
                pixels: b.clone(),
                max_bytes: MAX_PICTURE_BYTES,
                shrink: true,
            });
            body.extend(picture_lines(BOARD, false));
        }
        let preview = match self.source.preview().and_then(|b| (self.decode)(&b)) {
            Some(p) => {
                self.add(SkinOutput::Image {
                    name: PREVIEW.into(),
                    pixels: capped(&p, MAX_PREVIEW_SIDE),
                    max_bytes: MAX_PREVIEW_BYTES,
                    shrink: true,
                });
                Some(PREVIEW)
            }
            None => None,
        };
        if let Some((file, bytes)) = &main.font {
            self.add(SkinOutput::Bytes { name: font_name(file), bytes: bytes.clone() });
        }
        let sounds = self.sound_lines(main);
        let mut styled = Vec::new();
        let first_keys: Vec<String> = main.keys.iter().map(|(k, _)| k.clone()).collect();
        for (variant, look) in &looks {
            let scene = if *variant == first { "" } else { "@dark " };
            styled.extend(self.styles(look, *variant, scene, &first_keys, *variant == first && board.is_some()));
        }
        // made after the faces: the board, preview, font, sounds and faces are written whatever is left, the rest only in it
        let layout_bytes: Vec<i64> = layouts.iter().map(|(_, w)| w.text.len() as i64).collect();
        let mut pack = Budget::new(&layout_bytes, &self.files);
        // the dark picture after the faces, fonts and sounds the budget holds first
        let dark = if looks.len() == 2 {
            main.dark_picture.as_ref().and_then(|d| dark_of(d, main.board.as_ref())).or(dark_board)
        } else {
            None
        };
        if let Some(dark) = dark {
            if board.is_some() && self.dark_picture(dark, &mut pack) {
                body.extend(picture_lines(DARK_BOARD_FILE, true));
                styled.push(r#"  <style select="@dark keyboard" fill="picture"/>"#.into());
                styled.push(r#"  <style select="@dark bar" fill="picture"/>"#.into());
            } else {
                notes.add(SkinNote::DarkPicture);
            }
        }
        if let Some((file, _)) = &main.font {
            body.push(format!(r#"  <font name="skin" src="{}"/>"#, escape(&font_name(file))));
        }
        body.extend(styled);
        let icon_lines = self.icons(main, &mut pack, &mut notes);
        body.extend(self.stickers(main, &mut pack, &mut notes));
        body.extend(icon_lines);
        body.extend(sounds);
        let mut name = theme_name(&self.source.name());
        if name.is_empty() {
            name = theme_name(base_name(&self.fallback_name));
        }
        if name.is_empty() {
            name = "skin".into();
        }
        let own = if self.uses063 { features::MIN_APP_063 } else { MIN_APP };
        let with_layouts = layouts
            .iter()
            .fold(own.to_string(), |v, (_, l)| if reader::newer(&l.min_app, &v) { l.min_app.clone() } else { v });
        let author = self.source.author();
        let theme_xml = xml(&author, &name, &variants, preview, &body, own);
        let theme_xml_with_layouts = if with_layouts == own {
            theme_xml.clone()
        } else {
            xml(&author, &name, &variants, preview, &body, &with_layouts)
        };
        Ok(SkinConversion {
            name,
            theme_xml,
            files: self.files.into_iter().map(|(_, o)| o).collect(),
            notes,
            layouts: layouts.into_iter().map(|(id, w)| (id, w.text)).collect(),
            theme_xml_with_layouts,
        })
    }

    fn sound_lines(&mut self, look: &SkinLook) -> Vec<String> {
        if look.sounds.is_empty() {
            return Vec::new();
        }
        let mut out = vec!["  <sounds>".to_string()];
        for (key, (file, bytes)) in &look.sounds {
            let ext = file.rsplit('.').next().unwrap_or(file);
            let name = format!("sound-{}.{ext}", key.word());
            out.push(format!(r#"    <sound key="{}" src="{name}"/>"#, key.word()));
            self.add(SkinOutput::Bytes { name, bytes: bytes.clone() });
        }
        out.push("  </sounds>".into());
        out
    }

    // written where the pack has room for it
    fn dark_picture(&mut self, dark: Pixels, pack: &mut Budget) -> bool {
        let out = SkinOutput::Image {
            name: DARK_BOARD_FILE.into(),
            pixels: dark,
            max_bytes: MAX_PICTURE_BYTES,
            shrink: true,
        };
        if !pack.take(&out) {
            return false;
        }
        self.add(out);
        self.uses063 = true;
        true
    }

    // the boards that take, by id; the rest told of
    fn layouts(&self, main: &SkinLook, notes: &mut super::look::Notes) -> OMap<String, Written> {
        let Some(sources) = self.platform.layout_sources() else { return Vec::new() };
        let mut boards: Vec<&super::look::SkinBoard> = Vec::new();
        for b in main.layouts.iter().filter(|b| layout_writer::IDS.contains(&b.id.as_str())) {
            if !boards.iter().any(|x| x.id == b.id) {
                boards.push(b);
            }
        }
        if boards.is_empty() {
            return Vec::new();
        }
        let mut out: OMap<String, Written> = Vec::new();
        let mut failed = Vec::new();
        for b in boards {
            match layout_writer::write(b, sources) {
                Some(w) => oput(&mut out, b.id.clone(), w),
                None => failed.push(b.id.clone()),
            }
        }
        if out.is_empty() {
            notes.add(SkinNote::Layout);
        } else {
            notes.remove(SkinNote::Layout);
            if !failed.is_empty() {
                notes.set(SkinNote::LayoutSome, failed);
            }
            let extra: Vec<String> = out.iter().filter(|(_, w)| w.dropped > 0).map(|(id, _)| id.clone()).collect();
            if !extra.is_empty() {
                notes.set(SkinNote::LayoutExtra, extra);
            }
            let lacks: Vec<String> = out
                .iter()
                .flat_map(|(id, w)| {
                    w.lacks.iter().map(move |args| {
                        std::iter::once(id.clone()).chain(args.iter().cloned()).collect::<Vec<_>>().join("\t")
                    })
                })
                .collect();
            if !lacks.is_empty() {
                notes.set(SkinNote::LayoutLacks, lacks);
            }
        }
        out
    }

    /// [look]'s icons as `<icon>`s and their keys' styles, written after the faces: each at rest while the pack has room,
    /// then each pressed one. One in a colour is drawn as a mask in its colour, so a pressed one in another is only that colour.
    fn icons(&mut self, look: &SkinLook, pack: &mut Budget, notes: &mut super::look::Notes) -> Vec<String> {
        let mut plans: Vec<Planned> = look
            .icons
            .iter()
            .map(|(name, icon)| Planned {
                name: name.clone(),
                normal: icon.normal.clone(),
                pressed_image: icon.pressed.clone(),
                pressed: if skin_icons::key_of(name).is_none() { Pressed::Same } else { skin_icons::pressed(icon) },
                tinted: true,
            })
            .collect();
        let all: Vec<usize> = (0..plans.len()).collect();
        let rest = self.allot(&all, MAX_ICONS, pack, |i| SkinOutput::Image {
            name: format!("icon-{}.png", plans[i].name),
            pixels: plans[i].normal.clone(),
            max_bytes: raster_icon::MAX_BYTES as i64,
            shrink: true,
        });
        let own_pressed: Vec<usize> = rest.iter().copied().filter(|&i| own_pressed(&plans[i])).collect();
        let own: Vec<String> = self
            .allot(&own_pressed, MAX_ICONS - rest.len(), pack, |i| SkinOutput::Image {
                name: format!("icon-{}-p.png", plans[i].name),
                pixels: plans[i].pressed_image.clone().expect("an own pressed icon"),
                max_bytes: raster_icon::MAX_BYTES as i64,
                shrink: true,
            })
            .into_iter()
            .map(|i| plans[i].name.clone())
            .collect();
        let left: Vec<usize> = all
            .iter()
            .copied()
            .filter(|i| !rest.contains(i))
            .chain(own_pressed.iter().copied().filter(|&i| !own.contains(&plans[i].name)))
            .collect();
        if left.iter().any(|&i| skin_icons::key_of(&plans[i].name).is_some()) {
            notes.add(SkinNote::KeyIcons);
        }
        if left.iter().any(|&i| skin_icons::key_of(&plans[i].name).is_none()) {
            notes.add(SkinNote::ToolbarIcons);
        }
        if rest.is_empty() {
            return Vec::new();
        }
        self.uses063 = true;
        // Return's icons share one key's colours: ones in different colours are each drawn in their own
        let mut colours_seen: Vec<(Option<i32>, Option<i32>)> = Vec::new();
        for &i in rest.iter().filter(|&&i| crate::icons::RETURN.contains(&plans[i].name.as_str())) {
            let c = colours(&plans[i], own.contains(&plans[i].name));
            if !colours_seen.contains(&c) {
                colours_seen.push(c);
            }
        }
        let returns_tinted = colours_seen.len() <= 1;
        let mut styles = Vec::new();
        let mut pressed_styles = Vec::new();
        let mut elements = Vec::new();
        for &i in &rest {
            let p = &mut plans[i];
            let sel = skin_icons::key_of(&p.name);
            p.tinted = !crate::icons::RETURN.contains(&p.name.as_str()) || returns_tinted;
            let mono = sel.filter(|_| p.tinted).and_then(|_| skin_icons::mono(&p.normal));
            elements.push(icon_element(&p.name, &format!("icon-{}.png", p.name), mono.is_some()));
            if let Some(sel) = sel {
                let is_own = own.contains(&p.name);
                icon_styles(p, sel, mono, is_own, &mut styles, &mut pressed_styles, &mut elements);
            }
        }
        // Return's icons of one colour each set it
        let mut out: Vec<String> = Vec::new();
        for s in styles.into_iter().chain(pressed_styles) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out.extend(elements);
        out
    }

    // 26 keys' letters drawn as pictures: each at rest while the pack has room, then each pressed one
    fn stickers(&mut self, look: &SkinLook, pack: &mut Budget, notes: &mut super::look::Notes) -> Vec<String> {
        let letters = &look.letter_images;
        let all: Vec<usize> = (0..letters.len()).collect();
        let rest = self.allot(&all, raster_icon::MAX_STICKERS, pack, |i| {
            sticker(&format!("st-{}.png", letters[i].0), &letters[i].1.normal)
        });
        let own_pressed: Vec<usize> = rest
            .iter()
            .copied()
            .filter(|&i| letters[i].1.pressed.as_ref().is_some_and(|p| !same_pixels(p, &letters[i].1.normal)))
            .collect();
        let pressed: Vec<usize> = self.allot(&own_pressed, raster_icon::MAX_STICKERS - rest.len(), pack, |i| {
            sticker(&format!("st-{}-p.png", letters[i].0), letters[i].1.pressed.as_ref().expect("a pressed sticker"))
        });
        if rest.len() < letters.len() || pressed.len() < own_pressed.len() {
            notes.add(SkinNote::LetterImages);
        }
        if rest.is_empty() {
            return Vec::new();
        }
        self.uses063 = true;
        let mut out = Vec::new();
        for &i in &rest {
            let l = letters[i].0;
            out.push(style(&format!("qwerty/{l}"), &[("sticker", &format!("st-{l}.png"))]));
            out.push(style(&format!("qwerty/{l} label"), &[("hidden", "true")]));
            if pressed.contains(&i) {
                out.push(style(&format!("qwerty/{l}:pressed"), &[("sticker", &format!("st-{l}-p.png"))]));
            }
        }
        out
    }

    // each written, in order, while the pack has room and fewer than [max] are; the ones written
    fn allot(
        &mut self,
        items: &[usize],
        max: usize,
        pack: &mut Budget,
        out: impl Fn(usize) -> SkinOutput,
    ) -> Vec<usize> {
        let mut taken = Vec::new();
        for &t in items {
            let o = out(t);
            if taken.len() < max && pack.take(&o) {
                self.add(o);
                taken.push(t);
            }
        }
        taken
    }

    fn add(&mut self, out: SkinOutput) {
        oput(&mut self.files, out.name().to_string(), out);
    }

    // one version's styles; [scene] '' for the first, '@dark ' for the second, which restates each of [first_keys]
    fn styles(
        &mut self,
        look: &SkinLook,
        variant: Variant,
        scene: &str,
        first_keys: &[String],
        picture: bool,
    ) -> Styles {
        let mut out: Styles = Vec::new();
        let px = look.width as f64 / DP_ACROSS;
        let prefix = &variant.word()[..1];
        let st = |out: &mut Styles, selectors: &str, attrs: &[(&str, Option<String>)]| {
            let set: Vec<&(&str, Option<String>)> = attrs.iter().filter(|a| a.1.is_some()).collect();
            if set.is_empty() {
                return;
            }
            let sel = selectors.split(',').map(|s| format!("{scene}{}", trim(s))).collect::<Vec<_>>().join(", ");
            let attrs = set
                .iter()
                .map(|(k, v)| format!(r#"{k}="{}""#, escape(v.as_deref().unwrap_or_default())))
                .collect::<Vec<_>>()
                .join(" ");
            out.push(format!(r#"  <style select="{}" {attrs}/>"#, escape(&sel)));
        };
        let s = |v: &str| Some(v.to_string());
        if picture {
            st(&mut out, "keyboard", &[("fill", s("picture"))]);
            st(&mut out, "bar", &[("fill", s("picture"))]);
        } else {
            st(&mut out, "keyboard", &[("fill", s("@keyboard"))]);
            st(&mut out, "bar", &[("fill", s("@bar"))]);
        }
        st(&mut out, "panel", &[("fill", s("@keyboard"))]);
        st(
            &mut out,
            "key",
            &[
                (
                    "radius",
                    Some(if look.capsule {
                        "50%".into()
                    } else {
                        look.radius.map_or("0".into(), |r| format!("{}dp", dp(r)))
                    }),
                ),
                ("border", s("none")),
                ("shadow", s("none")),
                ("color", s("@keyText")),
                ("icon-color", s("@keyText")),
                ("press", s("tint")),
                ("inset", look.inset.map(|(v, h)| format!("{v}dp {h}dp"))),
            ],
        );
        if let Some((v, h)) = look.inset {
            st(&mut out, "@compact key", &[("inset", Some(format!("{}dp {h}dp", crate::engine::env::gap_compact(v))))]);
        }
        // the app's press tint, under any kind's pressed face of its own (more specific, or later)
        st(&mut out, "key:pressed", &[("overlay", s("@keyPressHighlight"))]);
        let again = !scene.is_empty();
        for (sel, k) in &look.keys {
            self.write_key(sel, k, prefix, px, again, &mut |sel, attrs| st(&mut out, sel, attrs));
        }
        // the first version's single keys and kinds this one has not: as this one's letters, not the first's
        if again {
            let base = look.key("key");
            for sel in first_keys.iter().filter(|k| look.key(k).is_none()) {
                match base {
                    Some(base) => {
                        // one that shows an icon: the first's own, more to the point, would tint it
                        let base = &SkinKey { icons: base.icons || shows_icons(sel), ..base.clone() };
                        self.write_key(sel, base, prefix, px, true, &mut |sel, attrs| st(&mut out, sel, attrs))
                    }
                    None => {
                        st(
                            &mut out,
                            sel,
                            &[("fill", s("@key")), ("color", s("@keyText")), ("icon-color", s("@keyText"))],
                        );
                        st(
                            &mut out,
                            &format!("{sel}:pressed"),
                            &[("fill", s("@key")), ("overlay", s("@keyPressHighlight")), ("color", s("@keyText"))],
                        );
                    }
                }
            }
        }
        st(&mut out, "key mark, key shortcut", &[("color", s("@keyHint")), ("icon-color", s("@keyHint"))]);
        for (sel, c) in std::mem::take(&mut self.marks) {
            st(&mut out, &sel, &[("color", Some(c))]);
        }
        st(&mut out, "candidate", &[("color", s("@candidateText"))]);
        st(&mut out, "candidate:first", &[("fill", look.first_fill.map(hex)), ("color", s("@first"))]);
        st(&mut out, "candidate label", &[("color", s("@candidateLabel"))]);
        st(&mut out, "candidate comment", &[("color", s("@candidateComment"))]);
        st(&mut out, "candidates-divider", &[("fill", s("transparent"))]);
        st(&mut out, "candidates-panel", &[("fill", s("@keyboard"))]);
        st(
            &mut out,
            "preedit",
            &[("color", Some(look.preedit.map_or("@keyText".into(), hex))), ("cursor-color", s("@first"))],
        );
        st(&mut out, "toolbar", &[("icon-color", s("@toolbarIcon"))]);
        st(&mut out, "toolbar:selected", &[("icon-color", s("@first"))]);
        match &look.hint_fill {
            Some(hint @ SkinFill::Image(_)) => {
                let f = self.fill(hint, prefix, "preview", "n", px);
                st(&mut out, "preview", &[("fill", Some(f)), ("color", s("@popupText"))]);
            }
            _ => st(
                &mut out,
                "preview",
                &[
                    ("fill", s("@popupBackground")),
                    ("radius", s("6dp")),
                    ("shadow", s(SHADOW)),
                    ("color", s("@popupText")),
                ],
            ),
        }
        st(
            &mut out,
            "popup",
            &[("fill", s("@popupBackground")), ("radius", s("6dp")), ("shadow", s(SHADOW)), ("color", s("@popupText"))],
        );
        st(
            &mut out,
            "popup:selected",
            &[("fill", s("@genericActiveBackground")), ("color", s("@genericActiveForeground"))],
        );
        st(
            &mut out,
            "menu",
            &[
                ("fill", s("@popupBackground")),
                ("radius", s("6dp")),
                ("color", s("@popupText")),
                ("icon-color", s("@popupText")),
            ],
        );
        st(
            &mut out,
            "menu:selected",
            &[
                ("fill", s("@genericActiveBackground")),
                ("color", s("@genericActiveForeground")),
                ("icon-color", s("@genericActiveForeground")),
            ],
        );
        st(&mut out, "clipboard", &[("fill", s("@clipboardEntry")), ("color", s("@keyText"))]);
        st(&mut out, "picker categories", &[("fill", s("@altKey")), ("color", s("@altKeyText"))]);
        // else the one shown inherits the line above and looks as the others; written as 0.7.0 reads it too
        st(
            &mut out,
            "picker:selected categories",
            &[("fill", s("@genericActiveBackground")), ("color", s("@genericActiveForeground"))],
        );
        st(&mut out, "editing", &[("fill", s("@altKey"))]);
        st(&mut out, "voice mic", &[("fill", s("@first")), ("icon-color", s("@genericActiveForeground"))]);
        if look.font.is_some() && scene.is_empty() {
            st(&mut out, "key", &[("font", s("skin"))]);
        }
        out
    }

    /// A kind of key's ([sel]) face and colours, by [st]: its pressed face with no tint over it, or, none, the tint.
    /// [again]: a second version's, which sets its pressed colour too, whatever the first version's was.
    fn write_key(&mut self, sel: &str, k: &SkinKey, prefix: &str, px: f64, again: bool, st: &mut Style) {
        let fill = k.fill.as_ref().map(|f| self.fill(f, prefix, sel, "n", px));
        // a face with its symbol in it: none of the app's on top
        let color = if k.drawn { Some("transparent".to_string()) } else { k.color.map(hex) };
        st(
            sel,
            &[
                ("fill", fill.clone()),
                ("color", color.clone()),
                ("icon-color", color.clone().filter(|_| k.icons || k.drawn)),
                ("scale", k.scale.map(|s| format!("{}%", s.clamp(values::MIN_SCALE as i32, values::MAX_SCALE as i32)))),
                ("weight", k.weight.filter(|w| WEIGHTS.contains(w)).map(|w| w.to_string())),
            ],
        );
        let pressed = k
            .pressed
            .as_ref()
            .filter(|p| !super::patch::same(Some(p), k.fill.as_ref()))
            .map(|p| self.fill(p, prefix, sel, "p", px));
        let pressed_color = k.pressed_color.filter(|c| Some(*c) != k.color && !k.drawn).map(hex);
        let pressed_text = pressed_color.or_else(|| color.clone().filter(|_| again));
        let pressed_sel = sel.split(',').map(|s| format!("{s}:pressed")).collect::<Vec<_>>().join(",");
        st(
            &pressed_sel,
            &[
                // none of its own: its own face still (a more general kind's pressed face never shows through)
                ("fill", pressed.clone().or(fill)),
                ("overlay", Some(if pressed.is_some() { "transparent" } else { "@keyPressHighlight" }.to_string())),
                ("color", pressed_text.clone()),
                (
                    "icon-color",
                    k.pressed_icon_color.map(hex).or_else(|| pressed_text.clone().filter(|_| k.icons || k.drawn)),
                ),
                (
                    "press-scale",
                    k.press_scale.map(|s| {
                        format!("{}%", s.clamp(values::MIN_PRESS_SCALE as i32, values::MAX_PRESS_SCALE as i32))
                    }),
                ),
                (
                    "transition",
                    k.transition_ms.map(|t| format!("{}ms ease-out", t.clamp(0, values::MAX_TRANSITION_MS))),
                ),
                (
                    "press-sink",
                    k.press_sink
                        .filter(|s| s.is_finite())
                        .map(|s| format!("{}dp", dp(s.clamp(0.0, values::MAX_PRESS_SINK_DP)))),
                ),
            ],
        );
        let mark =
            |state: &str| sel.split(',').map(|s| format!("{}{state} mark", trim(s))).collect::<Vec<_>>().join(",");
        if let Some(c) = k.mark_color {
            self.marks.push((mark(""), hex(c)));
        }
        if let Some(c) = k.pressed_mark_color {
            self.marks.push((mark(":pressed"), hex(c)));
        }
    }

    // a face's fill value: a colour, or an image of its own (its transparent margins cut, at most MAX_KEY_SIDE)
    fn fill(&mut self, f: &SkinFill, prefix: &str, sel: &str, which: &str, px: f64) -> String {
        let img = match f {
            SkinFill::Color(c) => return hex(*c),
            SkinFill::Image(i) => i,
        };
        let drawn = Drawn(Rc::as_ptr(&img.pixels), img.insets, px);
        if let Some((_, n)) = self.written.iter().find(|(w, _)| *w == drawn) {
            return n.clone();
        }
        let n = if self.platform.stopped() { "transparent".into() } else { self.image(img, prefix, sel, which, px) };
        self.written.push((drawn, n.clone()));
        n
    }

    fn image(&mut self, img: &ImageFill, prefix: &str, sel: &str, which: &str, px: f64) -> String {
        let mut p: Pixels = (*img.pixels).clone();
        let mut ins = img.insets.unwrap_or(PxBox { left: 0, top: 0, right: 0, bottom: 0 });
        if let Some(b) = p.opaque_bounds() {
            if b.width() != p.width || b.height() != p.height {
                ins = PxBox {
                    left: 0.max(ins.left - b.left),
                    top: 0.max(ins.top - b.top),
                    right: 0.max(ins.right - (p.width - b.right)),
                    bottom: 0.max(ins.bottom - (p.height - b.bottom)),
                };
                p = p.crop(b.left, b.top, b.width(), b.height()).expect("opaque bounds inside");
            }
        }
        let side = p.width.max(p.height);
        let mut scale = if side > MAX_KEY_SIDE { MAX_KEY_SIDE as f64 / side as f64 } else { 1.0 };
        // drawn at a whole density (`image(…, Nx)` takes 1–8): the picture scaled to the nearest, so it draws at the
        // skin's size, down a step where up would pass MAX_KEY_SIDE
        let d = px * scale;
        if d >= 1.0 {
            let mut whole = round_int(d).min(MAX_DENSITY);
            if side as f64 * scale * whole as f64 / d > MAX_KEY_SIDE as f64 {
                whole = (d.floor() as i32).clamp(1, MAX_DENSITY);
            }
            scale *= whole as f64 / d;
        }
        if scale != 1.0 {
            p = p.resized(1.max(round_int(p.width as f64 * scale)), 1.max(round_int(p.height as f64 * scale)));
        }
        let name = format!("{}.png", not_name(&format!("{prefix}-{sel}-{which}").to_lowercase()));
        let (pw, ph) = (p.width, p.height);
        self.add(SkinOutput::Image { name: name.clone(), pixels: p, max_bytes: MAX_KEY_BYTES, shrink: false });
        let (mut l, mut r) = (round_int(ins.left as f64 * scale), round_int(ins.right as f64 * scale));
        let (mut t, mut b) = (round_int(ins.top as f64 * scale), round_int(ins.bottom as f64 * scale));
        if l + r >= pw {
            l = 0;
            r = 0;
        }
        if t + b >= ph {
            t = 0;
            b = 0;
        }
        let n = round_int(px * scale).clamp(1, MAX_DENSITY);
        format!("image({name}, {l} {t} {r} {b}, {n}x)")
    }
}

// `replace(Regex("[^a-z0-9]+"), "-").trim('-')`
fn not_name(s: &str) -> String {
    let mut out = String::new();
    let mut run = false;
    for c in s.chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            out.push(c);
            run = false;
        } else if !run {
            out.push('-');
            run = true;
        }
    }
    out.trim_matches('-').to_string()
}

// a word that is all but its ground's colour (a skin whose own app draws it in another): the letters', else black or white
fn legible(look: &mut SkinLook) {
    let board = look.board_color.map_or(DEFAULT_BOARD, opaque);
    let bar = look.bar_color.map_or(board, opaque);
    let on = |fill: Option<i32>, under: i32| fill.map_or(under, |f| over(f, under));
    let read = |c: i32, ground: i32| contrast(over(c, ground), ground) >= MIN_CONTRAST;
    let seen = |ground: i32, own: Option<i32>| {
        let plain = if contrast(WHITE, ground) >= contrast(NEAR_BLACK, ground) { WHITE } else { NEAR_BLACK };
        own.filter(|c| read(*c, ground)).unwrap_or(plain)
    };
    let letters = look.key("key").and_then(|k| k.color);
    for (_, k) in &mut look.keys {
        let Some(c) = k.color.or(letters) else { continue };
        let ground = on(drawn_color(k.fill.as_ref()), board);
        // one wholly transparent is a word the skin hides
        if !k.drawn && alpha(c) != 0 && !read(c, ground) {
            k.color = Some(seen(ground, letters));
        }
    }
    let Some(first) = look.first else { return };
    let ground = on(look.first_fill, bar);
    if !read(first, ground) {
        look.first = Some(seen(ground, look.candidate));
    }
}

// none where it is the board itself; else at most DARK_PICTURE_SIDE and no larger than the board
fn dark_of(dark: &Pixels, board: Option<&Pixels>) -> Option<Pixels> {
    if board.is_some_and(|b| same_pixels(dark, b)) {
        return None;
    }
    Some(capped(dark, DARK_PICTURE_SIDE.min(board.map_or(DARK_PICTURE_SIDE, |b| b.width.max(b.height)))))
}

// a light skin with a dark board is told as dark
fn variants(looks: &[(Variant, SkinLook)], main: &SkinLook) -> String {
    let dark = looks.len() == 1 && looks[0].0 == Variant::Light && lum(main.board_color.unwrap_or(WHITE)) < DARK_BOARD;
    if dark { "dark".into() } else { looks.iter().map(|(v, _)| v.word()).collect::<Vec<_>>().join(" ") }
}

fn color_lines(looks: &[(Variant, SkinLook)], first: Variant) -> Vec<String> {
    let palettes: Vec<(Variant, OMap<&str, String>)> = looks.iter().map(|(v, l)| (*v, palette(l))).collect();
    let get = |v: Variant| &palettes.iter().find(|(x, _)| *x == v).expect("a variant read").1;
    let mut out = colors(get(first), false);
    if looks.len() == 2 {
        let light = get(Variant::Light);
        let dark: OMap<&str, String> =
            get(Variant::Dark).iter().filter(|(k, v)| oget(light, *k) != Some(v)).cloned().collect();
        out.extend(colors(&dark, true));
    }
    out
}

fn picture_lines(file: &str, dark: bool) -> Vec<String> {
    vec![
        if dark {
            format!(r#"  <picture variant="dark" src="{file}">"#)
        } else {
            format!(r#"  <picture src="{file}">"#)
        },
        format!(r#"    <cut orientation="portrait" file="{file}"/>"#),
        "  </picture>".into(),
    ]
}

fn xml(author: &str, name: &str, variants: &str, preview: Option<&str>, body: &[String], min_app: &str) -> String {
    let author = take16(&clean(author), MAX_META).to_string();
    let mut s = String::new();
    s.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    s.push_str(&format!(
        "<theme xmlns=\"{}\" name=\"{}\" variants=\"{variants}\" version=\"4.0\">\n",
        reader::NAMESPACE,
        escape(name)
    ));
    s.push_str("  <meta");
    if !trim(&author).is_empty() {
        s.push_str(&format!(" author=\"{}\"", escape(&author)));
    }
    s.push_str(&format!(" version=\"1\" min-app=\"{min_app}\""));
    if let Some(p) = preview {
        s.push_str(&format!(" preview=\"{p}\""));
    }
    s.push_str("/>\n");
    for l in body {
        s.push_str(l);
        s.push('\n');
    }
    s.push_str("</theme>\n");
    s
}

// an icon's colour at rest and pressed, as its key's styles would set them
fn colours(p: &Planned, own: bool) -> (Option<i32>, Option<i32>) {
    let mono = skin_icons::mono(&p.normal);
    let pressed = if own {
        skin_icons::mono(p.pressed_image.as_ref().expect("an own pressed icon"))
    } else {
        match p.pressed {
            Pressed::Color(c) => Some(c),
            _ => mono,
        }
    };
    (mono, pressed)
}

// Return's pressed one by its action, and "previous" has none of its own (a `content` would show on every action)
fn own_pressed(p: &Planned) -> bool {
    p.pressed == Pressed::Image
        && !p.name.starts_with("shift-")
        && (!crate::icons::RETURN.contains(&p.name.as_str()) || return_action(&p.name).is_some())
}

fn icon_element(name: &str, file: &str, tint: bool) -> String {
    format!(r#"  <icon name="{name}" src="{file}"{}/>"#, if tint { r#" tint="true""# } else { "" })
}

fn icon_styles(
    p: &Planned,
    sel: &str,
    mono: Option<i32>,
    own: bool,
    styles: &mut Vec<String>,
    pressed_styles: &mut Vec<String>,
    elements: &mut Vec<String>,
) {
    let state = match p.name.as_str() {
        "shift-once" => ":shifted",
        "shift-locked" => ":locked",
        _ => "",
    };
    if let Some(m) = mono {
        styles.push(style(&format!("{sel}{state}"), &[("icon-color", &hex(m))]));
    }
    if !state.is_empty() {
        return;
    }
    if own {
        let pm = if p.tinted { skin_icons::mono(p.pressed_image.as_ref().expect("an own pressed icon")) } else { None };
        elements.push(icon_element(&format!("{}-pressed", p.name), &format!("icon-{}-p.png", p.name), pm.is_some()));
        if let Some(pm) = pm {
            pressed_styles.push(style(&format!("{sel}:pressed"), &[("icon-color", &hex(pm))]));
        }
        let shown = return_action(&p.name).map_or("content".to_string(), |a| format!("{}{a}", values::RETURN_ICON));
        pressed_styles.push(style(&format!("{sel}:pressed icon"), &[(&shown, &format!("icon({}-pressed)", p.name))]));
        // `:pressed` selects a shifted or locked ⇧ too, which would flash the unshifted picture
        if p.name == "shift" {
            for (state, icon) in SHIFTED {
                pressed_styles
                    .push(style(&format!("{sel}:{state}:pressed icon"), &[("content", &format!("icon({icon})"))]));
            }
        }
    } else if let Some(m) = mono {
        let c = match p.pressed {
            Pressed::Color(c) => c,
            _ => m,
        };
        pressed_styles.push(style(&format!("{sel}:pressed"), &[("icon-color", &hex(c))]));
    }
}

fn sticker(name: &str, p: &Pixels) -> SkinOutput {
    SkinOutput::Image {
        name: name.into(),
        pixels: p.clone(),
        max_bytes: raster_icon::MAX_STICKER_BYTES as i64,
        shrink: true,
    }
}

fn return_action(icon: &str) -> Option<&str> {
    let a = if icon == "enter" { "newline" } else { icon };
    values::RETURN_ACTIONS.contains(&a).then_some(a)
}

fn style(sel: &str, attrs: &[(&str, &str)]) -> String {
    format!(
        r#"  <style select="{}" {}/>"#,
        escape(sel),
        attrs.iter().map(|(k, v)| format!(r#"{k}="{}""#, escape(v))).collect::<Vec<_>>().join(" ")
    )
}

fn font_name(file: &str) -> String {
    let kept: Vec<char> = file.chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '.').collect();
    let from = kept.len().saturating_sub(MAX_FILE_PART);
    format!("skin-{}", kept[from..].iter().collect::<String>())
}

fn colors(c: &OMap<&str, String>, dark: bool) -> Vec<String> {
    let mut out = vec![if dark { r#"  <colors variant="dark">"#.to_string() } else { "  <colors>".to_string() }];
    out.extend(c.iter().map(|(k, v)| format!(r#"    <color name="{k}" value="{v}"/>"#)));
    out.push("  </colors>".into());
    out
}

// a kind of key a skin's first version may tint an icon of, not its letters nor a single one of them
fn shows_icons(sel: &str) -> bool {
    ["key.function", "key.enter", "key.space", "key[role="].iter().any(|k| sel.starts_with(k))
        // `nine/2` is letters, `nine/enter` a function key
        || sel.starts_with("nine/") && !sel.ends_with(|c: char| c.is_ascii_digit())
}

// the app's own widgets' colours (panels, the clipboard, menus) from the skin's
fn palette(look: &SkinLook) -> OMap<&'static str, String> {
    let key = look.key("key");
    let fun = look.key("key.function").or(key);
    let en = look.key("key.enter").or(fun);
    let sp = look.key("key.space").or(key);
    let board = look.board_color.map_or(DEFAULT_BOARD, opaque);
    let dark = lum(board) < DARK_TEXT;
    let text = key.and_then(|k| k.color).unwrap_or(if dark { WHITE } else { NEAR_BLACK });
    let cand = look.candidate.unwrap_or(text);
    let first = look.first.unwrap_or(cand);
    let face = |k: Option<&SkinKey>, default: i32| {
        solid(fill_color(k.and_then(|k| k.fill.as_ref())).unwrap_or(default), board)
    };
    vec![
        ("background", hex(board)),
        ("bar", hex(look.bar_color.map_or(board, opaque))),
        ("keyboard", hex(board)),
        ("key", hex(face(key, WHITE))),
        ("keyText", hex(text)),
        ("candidateText", hex(cand)),
        ("candidateLabel", format!("alpha({}, 70%)", hex(cand))),
        ("candidateComment", format!("alpha({}, 70%)", hex(cand))),
        ("altKey", hex(face(fun, ALT_KEY))),
        ("altKeyText", hex(fun.and_then(|k| k.color).unwrap_or(text))),
        ("accentKey", hex(face(en, ALT_KEY))),
        ("accentKeyText", hex(en.and_then(|k| k.color).or(fun.and_then(|k| k.color)).unwrap_or(text))),
        ("keyPressHighlight", if dark { "#33ffffff" } else { "#1f000000" }.into()),
        ("keyShadow", "#33000000".into()),
        ("popupBackground", hex(solid(fill_color(look.hint_fill.as_ref()).unwrap_or(face(key, WHITE)), board))),
        ("popupText", hex(look.hint_text.unwrap_or(text))),
        ("spaceBar", hex(face(sp, WHITE))),
        ("divider", format!("alpha({}, 12%)", hex(text))),
        ("clipboardEntry", hex(face(key, WHITE))),
        ("genericActiveBackground", hex(first)),
        ("genericActiveForeground", if lum(first) < ACTIVE_DARK { "#ffffff" } else { "#000000" }.into()),
        ("keyBorder", "transparent".into()),
        ("keyHint", format!("alpha({}, 60%)", hex(text))),
        ("toolbarIcon", hex(cand)),
        ("first", hex(first)),
    ]
}

// a length in dp as written: whole, or to two places
fn dp(v: f64) -> String {
    let r = round_int(v * 100.0);
    if r % 100 == 0 { (r / 100).to_string() } else { crate::theme::icon_path::java_double(r as f64 / 100.0) }
}

fn fill_color(f: Option<&SkinFill>) -> Option<i32> {
    match f? {
        SkinFill::Color(c) => Some(*c),
        SkinFill::Image(i) => i.pixels.average(true),
    }
}

// of what is drawn of it: the transparent margins are cut off a face ([image])
fn drawn_color(f: Option<&SkinFill>) -> Option<i32> {
    match f? {
        SkinFill::Image(i) => {
            let b = i.pixels.opaque_bounds()?;
            i.pixels.crop(b.left, b.top, b.width(), b.height())?.average(true)
        }
        f => fill_color(Some(f)),
    }
}

/// A file's name with no folder and no suffix (`a/b.c.ssf` → `b.c`), as ime-core's ThemeFileName.base.
pub fn base_name(file_name: &str) -> &str {
    let name = file_name.rsplit('/').next().unwrap_or(file_name);
    match name.rfind('.') {
        Some(dot) if dot > 0 => &name[..dot],
        _ => name,
    }
}

fn same_pixels(a: &Pixels, b: &Pixels) -> bool {
    a.width == b.width && a.height == b.height && a.argb == b.argb
}

/// [s] with no control character and one space for each run of white space.
pub fn clean(s: &str) -> String {
    let kept: String = s.chars().filter(|&c| c >= ' ' && !('\u{7F}'..='\u{9F}').contains(&c)).collect();
    let mut out = String::new();
    let mut space = false;
    // Regex("\\s+"): Java's \s is ASCII white space only
    for c in kept.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\u{0B}' | '\u{0C}' | '\r') {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    trim(&out).to_string()
}

/// A PNG's bytes at most: its pixels stored as they are (filter bytes too), with deflate's and the chunks' overhead.
pub fn png_bound(width: i32, height: i32) -> i64 {
    let raw = 4 * width as i64 * height as i64 + height as i64;
    raw + raw / PNG_OVERHEAD_PER + PNG_HEADERS
}

/// A skin's name as its theme's: [clean], no `/` nor `\` (a theme's name names its folder), not led by a dot, not ending
/// as the app's names of a version do (`#dark`), at most the theme reader's `MAX_NAME`; none of one no one could see.
pub fn theme_name(s: &str) -> String {
    let c = clean(s).replace(['/', '\\'], "-");
    let mut n = c.trim_start_matches(['.', ' ']).to_string();
    // Regex("#(light|dark)$", IGNORE_CASE): ASCII case only
    loop {
        let lower = n.to_ascii_lowercase();
        let cut = if lower.ends_with("#light") {
            6
        } else if lower.ends_with("#dark") {
            5
        } else {
            break;
        };
        n.truncate(n.len() - cut);
        n = n.trim_end_matches(crate::kt::is_whitespace).to_string();
    }
    let name = trim(take16(&n, reader::MAX_NAME));
    let seen = |c: char| !crate::kt::is_whitespace(c) && !INVISIBLE.iter().any(|r| r.contains(&c));
    if name.chars().any(seen) { name.to_string() } else { String::new() }
}

// the characters that take no room: joiners, directions, the soft hyphen
const INVISIBLE: [std::ops::RangeInclusive<char>; 5] = [
    '\u{AD}'..='\u{AD}',
    '\u{200B}'..='\u{200F}',
    '\u{202A}'..='\u{202E}',
    '\u{2060}'..='\u{206F}',
    '\u{FEFF}'..='\u{FEFF}',
];

pub fn hex(argb: i32) -> String {
    let a = alpha(argb);
    let rgb = format!("{:06x}", argb & 0xFF_FFFF);
    if a == 0xFF { format!("#{rgb}") } else { format!("#{a:02x}{rgb}") }
}

fn opaque(argb: i32) -> i32 {
    argb | (0xFF << 24)
}

// a face mostly transparent (art drawn on the board): the app's own panels need a solid colour
fn solid(argb: i32, board: i32) -> i32 {
    if alpha(argb) == 0xFF {
        argb
    } else if alpha(argb) > SOLID_ALPHA {
        opaque(argb)
    } else {
        board
    }
}

const LUM_OFFSET: f64 = 0.05;
const MIN_CONTRAST: f64 = 2.0;

// [c] on [under], an opaque one
fn over(c: i32, under: i32) -> i32 {
    let a = alpha(c);
    let ch = |shift: u32| (((c >> shift) & 0xFF) * a + ((under >> shift) & 0xFF) * (0xFF - a) + 0x7F) / 0xFF;
    argb_of(0xFF, ch(16), ch(8), ch(0))
}

pub fn contrast(a: i32, b: i32) -> f64 {
    let (la, lb) = (lum(a), lum(b));
    (la.max(lb) + LUM_OFFSET) / (la.min(lb) + LUM_OFFSET)
}

pub fn lum(argb: i32) -> f64 {
    let ch = |shift: u32| (((argb >> shift) & 0xFF) as f64 / 255.0).powf(GAMMA);
    0.2126 * ch(16) + 0.7152 * ch(8) + 0.0722 * ch(0)
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

pub fn capped(p: &Pixels, side: i32) -> Pixels {
    let m = p.width.max(p.height);
    if m <= side {
        return p.clone();
    }
    let s = side as f64 / m as f64;
    p.resized(1.max(round_int(p.width as f64 * s)), 1.max(round_int(p.height as f64 * s)))
}
