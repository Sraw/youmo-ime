//! The themes the candidate window may have, and one of the user's put in.

use super::{Answered, Done, Fail, Here, Manager, What, fail, is_file, text};
use crate::settings::{self, Settings};
use serde_json::{Value as Json, json};
use std::io::Read;
use std::path::{Path, PathBuf};
use youmo_themes::said::{self, Lang, Shows};
use youmo_themes::{BUILT_IN, Codec, Import, Slots};
use youmo_wire::message::Look;

const USER: &str = "user:";
const SLOTS: [&str; 3] = ["light_mode_theme", "dark_mode_theme", "normal_mode_theme"];

// What an import asks of pictures and fonts, by their first bytes: this window shows none.
struct Heads;

impl Codec for Heads {
    fn image_size(&self, file: &Path) -> Option<(u32, u32)> {
        size(&head(file, 256 << 10)?)
    }

    fn font_reads(&self, file: &Path) -> bool {
        let known = [&[0, 1, 0, 0], b"OTTO", b"true", b"ttcf"];
        head(file, 4).is_some_and(|h| known.iter().any(|k| h == *k))
    }

    fn image(&self, _: &[u8], _: u64) -> Option<youmo_themes::Pixels> {
        None
    }
}

fn head(file: &Path, most: u64) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    std::fs::File::open(file).ok()?.take(most).read_to_end(&mut out).ok()?;
    Some(out)
}

// of a PNG, a GIF, a WebP or a JPEG
fn size(b: &[u8]) -> Option<(u32, u32)> {
    let be = |at: usize| Some(u32::from(u16::from_be_bytes(b.get(at..at + 2)?.try_into().ok()?)));
    let le = |at: usize| Some(u32::from(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?)));
    let three = |at: usize| Some(le(at)? | u32::from(*b.get(at + 2)?) << 16);
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some((be(16)? << 16 | be(18)?, be(20)? << 16 | be(22)?));
    }
    if b.starts_with(b"GIF8") {
        return Some((le(6)?, le(8)?));
    }
    if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP") {
        return match b.get(12..16)? {
            b"VP8 " => Some((le(26)? & 0x3fff, le(28)? & 0x3fff)),
            b"VP8L" => {
                let bits = le(21)? | le(23)? << 16;
                Some(((bits & 0x3fff) + 1, (bits >> 14 & 0x3fff) + 1))
            }
            b"VP8X" => Some((three(24)? + 1, three(27)? + 1)),
            _ => None,
        };
    }
    if !b.starts_with(&[0xff, 0xd8]) {
        return None;
    }
    let mut at = 2;
    loop {
        let (mark, long) = (be(at)?, be(at + 2)? as usize);
        match mark {
            // a frame's head, the tables among them apart
            0xffc0..=0xffcf if ![0xffc4, 0xffc8, 0xffcc].contains(&mark) => return Some((be(at + 7)?, be(at + 5)?)),
            0xff01..=0xfffe if long >= 2 => at += 2 + long,
            _ => return None,
        }
    }
}

fn colors(l: &Look) -> Json {
    let css = |c: u32| format!("#{:06x}{:02x}", c & 0xff_ffff, c >> 24);
    json!({
        "paper": css(l.paper), "edge": css(l.edge), "radius": l.radius, "text": css(l.plain.text),
        "label": css(l.plain.label), "comment": css(l.plain.comment), "chosen_text": css(l.chosen.text),
        "chosen_label": css(l.chosen.label), "fill": css(l.fill), "fill_radius": l.fill_radius
    })
}

impl Manager {
    /// Each a theme setting may name: a pair's two versions apart, but a user's, picked here to go by the system.
    pub(super) fn themes(&self, at: &Here) -> Done {
        let look = |value: &str, dark: bool| {
            let slots = Slots { follow: Some(false), normal: Some(value.to_owned()), ..Slots::default() };
            colors(&at.home.look(&Settings { theme: slots, ..Settings::default() }, dark))
        };
        let mut out = Vec::new();
        for b in &BUILT_IN {
            let versions = [(b.light, "#light", false), (b.dark, "#dark", true)];
            for (_, mark, dark) in versions.into_iter().filter(|v| v.0) {
                let value = if b.light && b.dark { format!("{}{mark}", b.id) } else { b.id.to_owned() };
                out.push(json!({"value": value, "name": b.name, "dark": dark, "look": look(&value, dark)}));
            }
        }
        for t in youmo_themes::list(&self.folder(at))? {
            let value = format!("{USER}{}", t.id);
            let looks = [(t.light, false), (t.dark, true)].into_iter().filter(|v| v.0);
            let looks: Vec<Json> = looks.map(|(_, dark)| look(&value, dark)).collect();
            out.push(json!({
                "value": value, "name": t.name, "user": true, "reads": t.readable, "info": t.info,
                "dark": t.dark && !t.light, "look": looks.first(), "other": looks.get(1)
            }));
        }
        Ok(json!({"themes": out}))
    }

    fn folder(&self, at: &Here) -> PathBuf {
        at.home.root().join("themes")
    }

    pub(super) fn theme_file(&mut self, at: &Here, ask: &Json) -> Answered {
        let path = match text(ask, "path") {
            Ok(p) => PathBuf::from(p),
            Err(f) => return Answered::Now(f.json()),
        };
        let themes = self.folder(at);
        self.stage(move || {
            is_file(&path)?;
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let how = Import { layouts: None, built_in: false };
            let opened = youmo_themes::open(&path, &name, &themes, how, &Heads).map_err(|r| {
                let said = |l| said::refused_in(l, &r, &name);
                Fail::with("theme.refused", json!({"said": said(Lang::Chinese), "said_english": said(Lang::English)}))
            })?;
            let said = |l, keyboard| {
                let shows =
                    Shows { keyboard, picture: false, sounds: false, pet: false, effects: false, no_boards: &[] };
                said::confirm_in(l, &opened, &shows)
            };
            let asks = json!({"name": opened.name, "replaces": opened.replaces,
                "said": said(Lang::Chinese, "候选窗"), "said_english": said(Lang::English, "the candidate window")});
            Ok((What::Theme(Box::new(opened), themes), asks))
        })
    }

    pub(super) fn theme_import(&mut self, at: &Here, ask: &Json) -> Done {
        let What::Theme(opened, themes) = self.take(ask)? else { return Err(fail("gone")) };
        let placed = youmo_themes::place(&themes, &opened.dir, None, None);
        if placed.is_err() {
            youmo_themes::give_up(&themes, &opened.dir);
        }
        let (id, _) = placed?;
        debug_assert_eq!(themes, self.folder(at));
        Ok(json!({"value": format!("{USER}{id}")}))
    }

    /// The settings that name it are then at their defaults.
    pub(super) fn theme_remove(&mut self, at: &mut Here, ask: &Json) -> Done {
        let value = text(ask, "value")?;
        let id = value.strip_prefix(USER).filter(|id| youmo_themes::valid_id(id)).ok_or_else(|| fail("asked"))?;
        youmo_themes::delete(&self.folder(at), id)?;
        if let Ok(mut stored) = at.home.stored() {
            let named = |v: &Json| v.as_str().is_some_and(|v| youmo_themes::named(v).0 == id && v.starts_with(USER));
            let gone: Vec<_> = SLOTS.iter().filter(|s| stored.get(**s).is_some_and(named)).collect();
            if !gone.is_empty() {
                gone.iter().for_each(|s| _ = stored.remove(**s));
                at.home.store(&stored)?;
            }
        }
        debug_assert!(SLOTS.iter().all(|s| settings::here(at.home.computer()).any(|d| d.key == *s)));
        Ok(json!({}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pictures_size_is_in_its_head() {
        let png = youmo_themes::png::png(&youmo_themes::Pixels { width: 3, height: 2, argb: vec![0; 6] });
        assert_eq!(size(&png), Some((3, 2)));
        assert_eq!(size(b"GIF89a\x05\x00\x04\x00"), Some((5, 4)));
        let jpeg = [0xff, 0xd8, 0xff, 0xe0, 0, 4, 1, 2, 0xff, 0xc0, 0, 11, 8, 0, 7, 0, 9, 1];
        assert_eq!(size(&jpeg), Some((9, 7)));
        for cut in 0..jpeg.len() - 1 {
            assert_eq!(size(&jpeg[..cut]), None);
        }
        assert_eq!(size(b"RIFF\0\0\0\0WEBPVP8X\0\0\0\0\0\0\0\0\x09\0\0\x04\0\0"), Some((10, 5)));
        assert_eq!(size(b"text"), None);
    }
}
