//! `SogouDiySkin.kt`: a skin made in Sogou's own skin maker (搜狗自制皮肤): `phoneTheme.ini` (name, author, preview) and
//! for each screen width `<width>/skin.ini`: `[KeyboardBg] pic` under the bar and the keys, a key face `key_name` with
//! `layout_horizontal`/`layout_vertical` (a mode, then the two edges a stretch keeps), `text_color`, `_Press` its
//! pressed look, the bar's colours, and in some a picture drawn on a key (`fore_name`, `fore_char_name` a letter's).
//! It has no places for the keys: the app's layouts.

use super::files::SkinFiles;
use super::look::{Reason, SkinError, SkinFill, SkinKey, SkinLook, SkinNote, SkinSource, Variant};
use super::pixels::{Pixels, PxBox};
use super::sogou;
use super::text::{self, Ini, sec, to_int, val};
use crate::kt::{first_max_by, trim};
use std::rc::Rc;

type R<T> = Result<T, SkinError>;

const PRESSED: [&str; 2] = ["_Press", "Press"];
// a key's selector, the sections it is read from, its icon's name in the app
const KINDS: [(&str, &[&str], Option<&str>); 11] = [
    ("key", &["Key26_Normal", "Key9_Normal"], None),
    ("key.function", &["Key26Function_Normal", "Key9Function_Normal"], None),
    ("key.space", &["Key26Function_space", "Key26_Space"], None),
    ("key.enter", &["Key26Function_return"], Some("enter")),
    ("key[role=backspace]", &["Key26Function_del"], Some("backspace")),
    ("key[role=shift]", &["Key26Function_shift"], None),
    ("key[role=lang]", &["Key26Function_globe", "Key26Function_Normal"], Some("language")),
    ("key[role=symbols]", &["Key26Function_symbol"], None),
    ("key[role=numbers]", &["Key26Function_123"], Some("number-pad")),
    ("key[role=comma]", &["Key26_PyDot"], None),
    ("key[role=period]", &["Key26_PyDot"], None),
];

fn skin_at(n: &str) -> Option<&str> {
    let w = n.strip_suffix("/skin.ini")?;
    (!w.is_empty() && w.bytes().all(|c| c.is_ascii_digit())).then_some(w)
}

/// Whether [names] are such a skin's: no `phoneSkin.ini`, which is a skin of the phone's own format.
pub fn accepts(names: &[&str]) -> bool {
    names.contains(&"phoneTheme.ini")
        && names.iter().any(|n| skin_at(n).is_some())
        && !names.iter().any(|n| n.ends_with("phoneSkin.ini"))
}

pub struct SogouDiySkin<'f> {
    f: &'f SkinFiles<'f>,
    res: String,
    skin: Ini,
    name: String,
    author: String,
    preview: Option<Vec<u8>>,
}

impl<'f> SogouDiySkin<'f> {
    pub fn new(f: &'f SkinFiles<'f>) -> R<SogouDiySkin<'f>> {
        let res = first_max_by(f.names().filter_map(skin_at), |w| to_int(w).unwrap_or(0))
            .ok_or_else(|| SkinError::new(Reason::NoKeyboard))?
            .to_string();
        let skin = f.ini(Some(&format!("{res}/skin.ini")));
        let theme = f.ini(Some("phoneTheme.ini"));
        let general = |k: &str| text::get(&theme, "General", k).unwrap_or_default().to_string();
        Ok(SogouDiySkin {
            f,
            res,
            skin,
            name: general("skin_name"),
            author: general("skin_author"),
            preview: sogou::preview(f, &theme),
        })
    }

    fn get(&self, section: &str, key: &str) -> Option<&str> {
        text::get(&self.skin, section, key)
    }

    // a file named and not there is said
    fn picture(&self, name: Option<&str>) -> Option<Rc<Pixels>> {
        let n = name.map(trim).filter(|n| !n.is_empty())?;
        let at = self.f.first(&[&format!("{}/{n}", self.res), n]);
        if at.is_none() {
            self.f.missing();
        }
        self.f.face(at)
    }

    fn face(&self, section: &str) -> Option<SkinFill> {
        let px = self.picture(self.get(section, "key_name"))?;
        if px.opaque_bounds().is_none() {
            return Some(SkinFill::Color(0));
        }
        let insets = self.insets(section, &px);
        Some(SkinFill::image(px, insets))
    }

    fn insets(&self, section: &str, px: &Pixels) -> Option<PxBox> {
        let (left, right) = edges(self.get(section, "layout_horizontal"), px.width)?;
        let (top, bottom) = edges(self.get(section, "layout_vertical"), px.height)?;
        Some(PxBox { left, top, right, bottom })
    }

    fn keys(&self, look: &mut SkinLook) -> R<()> {
        for (selector, sections, icon) in KINDS {
            let Some(section) = sections.iter().find(|s| self.get(s, "key_name").is_some()) else { continue };
            let stem = section.strip_suffix("_Normal").unwrap_or(section);
            let pressed = PRESSED.iter().map(|p| format!("{stem}{p}")).find(|s| sec(&self.skin, s).is_some());
            let over = |key: &str| pressed.as_deref().and_then(|p| self.get(p, key));
            let Some(fill) = self.face(section) else { continue };
            let kind = if selector == "key" { section } else { "Key26Function_Normal" };
            let own = ["text_color", "title_color", "maskcolor"].map(|k| self.get(section, k));
            let color = own.into_iter().chain([self.get(kind, "text_color")]).find_map(text::color);
            let over_color = ["text_color", "title_color"].into_iter().find_map(|k| text::color(over(k)));
            // a picture of its own on the key, none of the app's; an empty one: the symbol is in the face
            let fore = self.get(section, "fore_name").and_then(|n| self.picture(Some(n)));
            let empty = fore.as_ref().is_some_and(|p| p.opaque_bounds().is_none());
            if let (Some(p), false, Some(name)) = (&fore, empty, icon) {
                let pressed = over("fore_name").and_then(|n| self.picture(Some(n)));
                look.icon(name, p, pressed.as_deref());
            }
            let face = pressed.as_deref().and_then(|p| self.face(p));
            let mut key = SkinKey::new(Some(fill), face, color, over_color, selector != "key");
            key.drawn = empty && self.get(section, "title_name_hide").map(trim) == Some("1");
            look.put_key(selector, key);
        }
        let key = look.key("key").cloned().ok_or_else(|| SkinError::new(Reason::NoKeyboard))?;
        look.inset = sogou::inset(look, &key);
        Ok(())
    }

    fn letters(&self, look: &mut SkinLook) {
        for c in 'A'..='Z' {
            let Some(normal) = self.picture(self.get(&format!("Key26_{c}"), "fore_char_name")) else { continue };
            if normal.opaque_bounds().is_none() {
                continue;
            }
            let pressed = self.picture(self.get(&format!("Key26_{c}_Press"), "fore_char_name"));
            look.letter_image(c, &normal, pressed.as_deref());
        }
    }
}

// 'mode,first,last'; none where the two leave nothing to stretch
fn edges(value: Option<&str>, side: i32) -> Option<(i32, i32)> {
    let v = text::ints(value, 3)?;
    let (a, b) = (v[1], v[2]);
    (a >= 0 && b >= 0 && a as i64 + (b as i64) < side as i64).then_some((a, b))
}

impl SkinSource for SogouDiySkin<'_> {
    fn name(&self) -> String {
        self.name.clone()
    }
    fn author(&self) -> String {
        self.author.clone()
    }
    fn preview(&self) -> Option<Vec<u8>> {
        self.preview.clone()
    }
    fn variants(&self) -> Vec<Variant> {
        vec![Variant::Light]
    }

    fn look(&self, _variant: Variant) -> R<SkinLook> {
        let mut look = SkinLook::new(sogou::width(&self.res));
        look.board_color = text::color(self.get("KeyboardBg", "color"));
        if let Some(p) = self.picture(self.get("KeyboardBg", "pic")) {
            let bar = self.picture(self.get("CandidateBar", "pic")).map(|b| {
                let insets = self.insets("CandidateBar", &b);
                SkinFill::image(b, insets)
            });
            sogou::under(&mut look, &SkinFill::image(p, None), bar.as_ref());
        }
        look.bar_color = look.bar_color.or(look.board_color);
        look.candidate = text::color(self.get("CandidateBar", "text_color"));
        look.first = text::color(self.get("CandidateBar", "textfirst_color"));
        look.preedit = text::color(self.get("PinYin", "text_color"));
        look.hint_text = text::color(self.get("Popup_Image", "text_color"));
        self.keys(&mut look)?;
        self.letters(&mut look);
        let mut names = self.f.names();
        if sec(&self.skin, "KeyPress_Physics").is_some()
            || names.any(|n| n == "paster.ini" || n.ends_with("/paster.ini"))
        {
            look.notes.add(SkinNote::Animation);
        }
        if self.skin.iter().any(|(_, s)| val(s, "title_size").is_some()) {
            look.notes.add(SkinNote::TextSize);
        }
        if self.f.image_failed() {
            look.notes.add(SkinNote::Images);
        }
        Ok(look)
    }
}
