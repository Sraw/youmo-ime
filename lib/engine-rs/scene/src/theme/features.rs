//! Kotlin `ThemeFeatures`: what 0.6.3, 0.7.0 and 0.7.1 added to a theme, so it says `min-app`, and the reader's checks of it.
use super::model::{Meta, Picture, Style, Theme};
use super::raster_icon;
use super::reader;
use super::selector::Selector;
use super::values::{self, Value};
use crate::kt::{OMap, oget};
use crate::parsed::Problems;
use crate::pet::Place;
use crate::xml::{Attributes, XmlElement};

pub const MIN_APP_063: &str = "0.6.3";
pub const MIN_APP_070: &str = "0.7.0";
pub const MIN_APP_071: &str = "0.7.1";

fn sticker_word(values: &OMap<String, Value>) -> Option<&str> {
    match oget(values, "sticker") {
        Some(Value::Word(w)) => Some(w),
        _ => None,
    }
}

pub fn since063(theme: &Theme) -> bool {
    theme.icons.iter().any(|(_, f)| raster_icon::named(f))
        || theme.dark_picture.is_some()
        || theme.pet.is_some()
        || theme
            .styles
            .iter()
            .any(|s| oget(&s.values, "content").is_some() || sticker_word(&s.values).is_some_and(|w| w != values::NONE))
}

pub fn since070(theme: &Theme) -> bool {
    theme.pet.as_ref().is_some_and(|p| p.place == Place::Above)
}

pub fn min_app_of(theme: &Theme) -> Option<&'static str> {
    if since070(theme) {
        Some(MIN_APP_070)
    } else if since063(theme) {
        Some(MIN_APP_063)
    } else {
        None
    }
}

/// A state written after the part (`picker categories:selected`), which 0.7.0 refuses with the whole theme.
pub fn state_after_part(select: &str) -> bool {
    // split at commas not after a backslash
    let mut parts = Vec::new();
    let mut start = 0;
    let mut prev = '\0';
    for (i, c) in select.char_indices() {
        if c == ',' && prev != '\\' {
            parts.push(&select[start..i]);
            start = i + 1;
        }
        prev = c;
    }
    parts.push(&select[start..]);
    parts.iter().any(|s| {
        let words: Vec<&str> =
            crate::kt::trim(s).split([' ', '\t', '\n', '\u{0B}', '\u{0C}', '\r']).filter(|w| !w.is_empty()).collect();
        let words: Vec<&str> = if words.is_empty() { vec![""] } else { words };
        words.iter().skip_while(|w| w.starts_with('@')).nth(1).is_some_and(|w| w.contains(':'))
    })
}

// 0.6.0–0.6.2 read any file name as a reserved sticker and ignored it: such a pack still imports
pub fn old_sticker(values: &mut OMap<String, Value>, line: i32, p: &mut Problems) -> i32 {
    let Some(word) = sticker_word(values).filter(|w| *w != values::NONE && !raster_icon::named(w)).map(str::to_string)
    else {
        return 0;
    };
    values.retain(|(k, _)| k != "sticker");
    p.warn(line, format!("sticker=\"{word}\" is no PNG or WebP: ignored"));
    1
}

pub fn stickers(styles: &[Style], p: &mut Problems) {
    let mut files: OMap<String, i32> = Vec::new();
    for s in styles {
        if let Some(w) = sticker_word(&s.values).filter(|w| *w != values::NONE)
            && oget(&files, w).is_none()
        {
            files.push((w.to_string(), s.line));
        }
    }
    if files.len() > raster_icon::MAX_STICKERS {
        p.add(files[raster_icon::MAX_STICKERS].1, format!("over {} sticker files", raster_icon::MAX_STICKERS));
    }
}

fn distinct<T: PartialEq>(v: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut out = Vec::new();
    for x in v {
        if !out.contains(&x) {
            out.push(x);
        }
    }
    out
}

// a key's whole face has a sticker, an icon part a content; elsewhere neither is drawn
pub fn key_only(selectors: &[Selector], props: &[&str], line: i32, p: &mut Problems) {
    if props.contains(&"sticker") {
        for w in
            distinct(selectors.iter().map(|s| s.widget.as_str()).filter(|w| *w != "key" && !reader::read_by_table(w)))
        {
            p.warn(line, format!("sticker= on {w} does nothing: only a key has one"));
        }
        for part in distinct(selectors.iter().filter(|s| s.widget == "key").filter_map(|s| s.part.as_deref())) {
            p.warn(line, format!("sticker= on a key's {part} does nothing: it is the key's, over its face"));
        }
    }
    if props.contains(&"content") {
        for w in
            distinct(selectors.iter().map(|s| s.widget.as_str()).filter(|w| *w != "key" && !reader::read_by_table(w)))
        {
            p.warn(line, format!("content= on {w} does nothing: only a key's icon is changed"));
        }
        if selectors.iter().any(|s| s.widget == "key" && s.classes.contains("letter")) {
            p.warn(line, "content= on a .letter key does nothing: it has no icon");
        }
    }
}

// read but not drawn by an app older than 0.6.3, which refuses only a min-app= it is under
pub fn min_app(theme: &Theme, meta: Option<&Meta>, root: &XmlElement, p: &mut Problems) {
    let later = root.all("style").any(|el| el.get("select").is_some_and(state_after_part)).then_some(MIN_APP_071);
    let Some(need) = later.or_else(|| min_app_of(theme)) else { return };
    let min = meta.and_then(|m| m.min_app.as_deref());
    if min.is_none_or(|m| reader::newer(need, m)) {
        let line = root.all("meta").next().map_or(root.line, |m| m.line);
        p.warn(
            line,
            format!(
                "the theme uses what {need} added, which an older app refuses or draws wrong: write min-app=\"{need}\""
            ),
        );
    }
}

pub fn pictures(
    root: &XmlElement,
    variants: (bool, bool),
    p: &mut Problems,
    picture: &dyn Fn(&XmlElement, &mut Problems) -> Option<Picture>,
) -> (Option<Picture>, Option<Picture>) {
    let (dark, light): (Vec<&XmlElement>, Vec<&XmlElement>) =
        root.all("picture").partition(|e| e.get("variant") == Some("dark"));
    if light.len() > 1 {
        p.add(light[1].line, "<picture> given twice");
    }
    if dark.len() > 1 {
        p.add(dark[1].line, "<picture variant=\"dark\"> given twice");
    }
    if !dark.is_empty() && light.is_empty() {
        p.add(dark[0].line, "<picture variant=\"dark\"> needs a <picture> without variant=");
    }
    if !dark.is_empty() && !variants.1 {
        p.warn(dark[0].line, "<picture variant=\"dark\"> in a theme with no dark version is not drawn");
    }
    let l = light.first().and_then(|e| picture(e, p));
    let d = dark.first().and_then(|e| picture(e, p));
    (l, d)
}

// a PNG or WebP is drawn as it is unless tint= says it is a mask
pub fn icon(a: &mut Attributes<'_>, src: Option<&str>) {
    let tint = a.one_of("tint", &["true", "false"]);
    if tint.is_some() && src.is_some_and(|s| !raster_icon::named(s)) {
        a.problem("tint= is a PNG's or WebP's: an SVG is drawn in icon-color");
    }
}
