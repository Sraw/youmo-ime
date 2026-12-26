//! `XunfeiOwnSkin.kt`: an iFlytek (讯飞) skin made by hand from its published template (《皮肤制作规范》; a `.it` too):
//! `info.ini` (name, author, `Preview_Image`) and `<width>/style.ini`, `<width>/image.ini`, `<width>/res/`. Styles are
//! numbered, a key's own as `[<key>,<style>]`: `NM_`, `PS_` `Image` (`[Image<n>]`: `SRC`, `Scale` the band stretched,
//! left, top, right, bottom) or `Color`. It places no keys: the app's layouts.

use super::files::SkinFiles;
use super::look::{Reason, SkinError, SkinFill, SkinKey, SkinLook, SkinNote, SkinSource, Variant, limits};
use super::patch;
use super::pixels::{Pixels, PxBox};
use super::text::{self, Ini, sec};
use crate::kt::trim;
use std::rc::Rc;

type R<T> = Result<T, SkinError>;

const INFO: &str = "info.ini";
const NORMAL: &str = "NM_";
const PRESSED: &str = "PS_";
const WIDTH: i32 = 1080;
const MIN_WIDTH: i32 = 240;
const MAX_WIDTH: i32 = 4096;
const BAR: i32 = 302;
const FUNCTION_FACE: i32 = 601;
const FUNCTION: i32 = 602;
const FACE: i32 = 604;
const LETTER: i32 = 606;
const CANDIDATE: i32 = 614;
const BALLOON: i32 = 638;
const KEY_Q: i32 = 1125;
const KEYS: [(&str, i32); 9] = [
    ("key.space", 1112),
    ("key.enter", 1119),
    ("key[role=backspace]", 1115),
    ("key[role=shift]", 1158),
    ("key[role=lang]", 1113),
    ("key[role=symbols]", 1110),
    ("key[role=numbers]", 1118),
    ("key[role=comma]", 1111),
    ("key[role=period]", 1114),
];
const ICONS: [(&str, i32); 7] = [
    ("backspace", 1115),
    ("enter", 1119),
    ("language", 1113),
    ("number-pad", 1118),
    ("shift", 1158),
    ("shift-once", 1159),
    ("shift-locked", 1160),
];

// Regex("([1-9]\\d{0,4})/style\\.ini") matched whole, with its image.ini
fn sizes(names: &[&str]) -> Vec<i32> {
    let size = |n: &&str| {
        let d = n.strip_suffix("/style.ini")?;
        let ok = (1..=5).contains(&d.len()) && d.bytes().all(|c| c.is_ascii_digit()) && !d.starts_with('0');
        (ok && names.contains(&format!("{d}/image.ini").as_str())).then(|| d.parse().expect("digits"))
    };
    names.iter().filter_map(size).collect()
}

pub fn accepts(names: &[&str]) -> bool {
    names.contains(&INFO) && !sizes(names).is_empty()
}

pub struct XunfeiOwnSkin<'f> {
    f: &'f SkinFiles<'f>,
    size: i32,
    dir: String,
    style: Ini,
    image: Ini,
    info: Ini,
}

impl<'f> XunfeiOwnSkin<'f> {
    pub fn new(f: &'f SkinFiles<'f>) -> R<XunfeiOwnSkin<'f>> {
        let all = sizes(&f.names().collect::<Vec<_>>());
        let size = all.iter().filter(|s| **s <= WIDTH).max().or(all.iter().min());
        let size = *size.ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        let dir = format!("{size}/");
        let read = |n: &str| f.ini(Some(&format!("{dir}{n}")));
        let (style, image) = (read("style.ini"), read("image.ini"));
        Ok(XunfeiOwnSkin { f, size, dir, style, image, info: f.ini(Some(INFO)) })
    }

    fn info(&self, key: &str) -> Option<&str> {
        text::get(&self.info, "THEME_INFO", key)
    }

    fn picture(&self, number: Option<&str>) -> Option<SkinFill> {
        let section = format!("Image{}", trim(number?));
        let get = |k: &str| text::get(&self.image, &section, k);
        let name = get("SRC").map(trim).filter(|s| !s.is_empty())?;
        let at = self.f.first(&[&format!("{}res/{name}", self.dir)]);
        if at.is_none() {
            self.f.missing();
        }
        let px = self.f.face(at)?;
        let band = text::ints(get("Scale"), 4).filter(|b| {
            (0..b[2]).contains(&b[0]) && b[2] <= px.width && (0..b[3]).contains(&b[1]) && b[3] <= px.height
        });
        let insets = band.map(|b| PxBox { left: b[0], top: b[1], right: px.width - b[2], bottom: px.height - b[3] });
        Some(SkinFill::image(px, insets))
    }

    // [key] of [style] of the key numbered [of], else of every key
    fn get(&self, style: i32, of: Option<i32>, key: String) -> Option<&str> {
        let own = of.map(|k| format!("{k},{style}")).filter(|s| sec(&self.style, s).is_some());
        text::get(&self.style, &own.unwrap_or_else(|| style.to_string()), &key)
    }

    fn fill(&self, style: i32, of: Option<i32>, state: &str) -> Option<SkinFill> {
        let Some(img) = self.picture(self.get(style, of, format!("{state}Image"))) else {
            return self.color(style, of, state).map(SkinFill::Color);
        };
        Some(if pixels(&img).opaque_bounds().is_none() { SkinFill::Color(0) } else { img })
    }

    fn color(&self, style: i32, of: Option<i32>, state: &str) -> Option<i32> {
        text::color(self.get(style, of, format!("{state}Color")))
    }

    fn font(&self, look: &mut SkinLook) {
        let Some(name) = self.get(LETTER, None, "Font".to_string()).map(trim).filter(|n| !n.is_empty()) else { return };
        let at = self.f.first(&[name, &format!("{}{name}", self.dir), &format!("{}res/{name}", self.dir)]);
        match at.and_then(|a| self.f.bytes(a)) {
            Some(b) if b.len() <= limits::MAX_FONT_BYTES => {
                look.font = Some((name.rsplit('/').next().unwrap_or(name).to_lowercase(), b.to_vec()));
            }
            _ => look.notes.add(SkinNote::Font),
        };
    }
}

fn pixels(fill: &SkinFill) -> &Rc<Pixels> {
    match fill {
        SkinFill::Image(i) => &i.pixels,
        SkinFill::Color(_) => unreachable!("an image read"),
    }
}

impl SkinSource for XunfeiOwnSkin<'_> {
    fn name(&self) -> String {
        self.info("NAME").unwrap_or_default().to_string()
    }
    fn author(&self) -> String {
        self.info("AUTHOR").unwrap_or_default().to_string()
    }
    fn preview(&self) -> Option<Vec<u8>> {
        let n = self.info("Preview_Image").map(trim).filter(|n| !n.is_empty())?;
        let at = self.f.first(&[&format!("{}res/{n}", self.dir), &format!("{}{n}", self.dir), n]);
        at.and_then(|a| self.f.bytes(a)).map(<[u8]>::to_vec)
    }
    fn variants(&self) -> Vec<Variant> {
        vec![Variant::Light]
    }

    fn look(&self, _variant: Variant) -> R<SkinLook> {
        let mut look = SkinLook::new(self.size.clamp(MIN_WIDTH, MAX_WIDTH));
        let under = self.picture(Some("26")).or_else(|| self.picture(Some("1")));
        patch::board(&mut look, under.as_ref(), self.fill(BAR, None, NORMAL).as_ref());
        let q = Some(KEY_Q);
        let colors = |style: i32, of: Option<i32>| (self.color(style, of, NORMAL), self.color(style, of, PRESSED));
        let (color, over) = colors(LETTER, None);
        let letter = SkinKey::new(self.fill(FACE, q, NORMAL), self.fill(FACE, q, PRESSED), color, over, false);
        if letter.fill.is_none() {
            return Err(SkinError::new(Reason::NoKeyboard));
        }
        look.put_key("key", letter.clone());
        let face = self.fill(FUNCTION_FACE, None, NORMAL).or(letter.fill);
        let pressed = self.fill(FUNCTION_FACE, None, PRESSED).or(letter.pressed);
        let (color, over) = colors(FUNCTION, None);
        look.put_key("key.function", SkinKey::new(face.clone(), pressed, color, over, true));
        for (selector, key) in KEYS {
            let Some(own) =
                [FUNCTION_FACE, FACE].into_iter().find(|s| sec(&self.style, &format!("{key},{s}")).is_some())
            else {
                continue;
            };
            let Some(f) = self.fill(own, Some(key), NORMAL).filter(|f| !patch::same(Some(f), face.as_ref())) else {
                continue;
            };
            let (color, over) = colors(FUNCTION, Some(key));
            look.put_key(selector, SkinKey::new(Some(f), self.fill(own, Some(key), PRESSED), color, over, true));
        }
        for (name, number) in ICONS {
            if let Some(p) = self.picture(Some(&format!("{number}0"))) {
                let pressed = self.picture(Some(&format!("{number}1")));
                look.icon(name, pixels(&p), pressed.as_ref().map(|p| &**pixels(p)));
            }
        }
        look.candidate = self.color(CANDIDATE, None, NORMAL);
        look.first = self.color(CANDIDATE, None, "FS_");
        look.hint_fill = self.fill(BALLOON, None, NORMAL);
        self.font(&mut look);
        look.notes.add(SkinNote::NoDark);
        if self.f.image_failed() {
            look.notes.add(SkinNote::Images);
        }
        Ok(look)
    }
}
