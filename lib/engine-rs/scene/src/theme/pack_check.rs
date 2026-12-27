//! Kotlin `ThemePackCheck` (ime-core) with the `Contrast.ratio` it asks: what a theme pack names and holds, and what an
//! import warns of.
use super::blank_keys::{self, Blank, Board};
use super::model::Theme;
use super::values::{Fill, NONE, Value};
use crate::kt::oget;
use std::collections::BTreeSet;
use std::rc::Rc;

/// Each read as what it is before taken: `pictures` the picture's source photo, `effects` the press effects' images.
/// Sorted sets, where Kotlin's keep the order the theme names them in: listed alike on every platform this way.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Files {
    pub pictures: BTreeSet<String>,
    pub source: Option<String>,
    pub images: BTreeSet<String>,
    pub fonts: BTreeSet<String>,
    pub icons: BTreeSet<String>,
    pub preview: Option<String>,
    pub effects: BTreeSet<String>,
    /// Of a class this version does not know too: kept, checked, exported all the same.
    pub sounds: BTreeSet<String>,
    /// The dark version's picture: its source and cuts.
    pub dark_pictures: BTreeSet<String>,
    pub stickers: BTreeSet<String>,
    pub pets: BTreeSet<String>,
}

impl Files {
    /// What a pack must hold: a sticker it lacks is drawn as its stand-in, and a 0.6.2 pack's reserved one was never copied.
    pub fn required(&self) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        for s in [
            &self.pictures,
            &self.images,
            &self.fonts,
            &self.icons,
            &self.effects,
            &self.sounds,
            &self.dark_pictures,
            &self.pets,
        ] {
            out.extend(s.iter().cloned());
        }
        out.extend(self.source.iter().chain(&self.preview).cloned());
        out
    }

    /// What is placed and exported where it is there.
    pub fn all(&self) -> BTreeSet<String> {
        let mut out = self.required();
        out.extend(self.stickers.iter().cloned());
        out
    }
}

pub fn files(theme: &Theme) -> Files {
    let values = || theme.styles.iter().flat_map(|s| s.values.iter().map(|(_, v)| v));
    Files {
        pictures: theme.picture.iter().flat_map(|p| p.cuts.iter().map(|(_, f)| f.clone())).collect(),
        source: theme.picture.as_ref().map(|p| p.src.clone()),
        images: values()
            .filter_map(|v| match v {
                Value::OfFill(Fill::Image { file, .. }) => Some(file.clone()),
                _ => None,
            })
            .collect(),
        fonts: theme.fonts.iter().map(|(_, f)| f.clone()).collect(),
        icons: theme.icons.iter().map(|(_, f)| f.clone()).collect(),
        preview: theme.meta.as_ref().and_then(|m| m.preview.clone()),
        effects: values()
            .filter_map(|v| match v {
                Value::OfEffect(Some(e)) => Some(e.file().to_string()),
                _ => None,
            })
            .collect(),
        sounds: theme
            .sound_files
            .iter()
            .map(|(_, f)| f)
            .chain(theme.key_sounds.iter().map(|k| &k.file))
            .cloned()
            .collect(),
        dark_pictures: theme
            .dark_picture
            .iter()
            .flat_map(|p| p.cuts.iter().map(|(_, f)| f.clone()).chain(std::iter::once(p.src.clone())))
            .collect(),
        stickers: theme
            .styles
            .iter()
            .filter_map(|s| match oget(&s.values, "sticker") {
                Some(Value::Word(w)) if w != NONE => Some(w.clone()),
                _ => None,
            })
            .collect(),
        pets: theme.pet.iter().flat_map(|p| p.states.iter().map(|(_, s)| s.sheet.clone())).collect(),
    }
}

/// The first found, on the app's and the pack's boards; `blank_keys::find` asks the engine's own drawing.
pub fn hides_required(theme: &Rc<Theme>, boards: &[Board]) -> Vec<Blank> {
    blank_keys::find(theme, boards, 1)
}

/// WCAG's for large text: under it, a warning.
pub const MIN_CONTRAST: f64 = 3.0;

/// Light (false) and dark (true) versions under [MIN_CONTRAST]: warned of, not refused.
pub fn low_contrast(theme: &Theme) -> Vec<bool> {
    faint(theme, |_, key| key)
}

/// As [low_contrast], the keys as a platform that draws no picture has them (iOS): over the background's colour.
pub fn low_contrast_bare(theme: &Theme) -> Vec<bool> {
    faint(theme, |v, key| over(key, oget(&v.colors, "background").map_or(-1, |c| c.0)))
}

fn faint(theme: &Theme, ground: impl Fn(&Theme, i32) -> i32) -> Vec<bool> {
    [false, true]
        .into_iter()
        .filter(|&dark| theme.has_variant(dark))
        .filter(|&dark| {
            let v = theme.variant(dark);
            match (oget(&v.colors, "keyText"), oget(&v.colors, "key")) {
                (Some(text), Some(key)) => contrast_ratio(text.0, ground(&v, key.0)) < MIN_CONTRAST,
                _ => false,
            }
        })
        .collect()
}

/// Kotlin `Contrast.ratio`: a translucent colour reads as what it makes of the background.
pub fn contrast_ratio(a: i32, b: i32) -> f64 {
    let la = luminance(over(a, b));
    let lb = luminance(b);
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// WCAG AA: 14 sp bold is not large text.
const TEXT: f64 = 4.5;

/// Kotlin `Contrast.legible`: as it is where it reads on [background] (alpha too), else a tenth at a time toward
/// [toward], or black or white where that does not read either.
pub fn legible(colour: i32, background: i32, toward: i32) -> i32 {
    const BLACK: i32 = 0xff00_0000_u32 as i32;
    const WHITE: i32 = -1;
    let reads = |c: i32| contrast_ratio(c, background) >= TEXT;
    if reads(colour) {
        return colour;
    }
    let drawn = over(colour, background);
    let extreme = if contrast_ratio(BLACK, background) >= contrast_ratio(WHITE, background) { BLACK } else { WHITE };
    [toward, extreme]
        .into_iter()
        .flat_map(|target| (1..=10).map(move |step| blend(drawn, target, f64::from(step) / 10.0)))
        .find(|&c| reads(c))
        .unwrap_or(extreme)
}

pub fn over(fg: i32, bg: i32) -> i32 {
    blend(bg, fg, f64::from((fg as u32 >> 24) & 0xff) / 255.0)
}

fn blend(a: i32, b: i32, t: f64) -> i32 {
    let channel = |shift: u32| {
        let x = (a >> shift) & 0xff;
        let y = (b >> shift) & 0xff;
        ((f64::from(x) + f64::from(y - x) * t) as i32).clamp(0, 0xff) << shift
    };
    (0xff00_0000_u32 as i32) | channel(16) | channel(8) | channel(0)
}

fn luminance(c: i32) -> f64 {
    let linear = |shift: u32| {
        let s = f64::from((c >> shift) & 0xff) / 255.0;
        if s <= 0.03928 { s / 12.92 } else { ((s + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * linear(16) + 0.7152 * linear(8) + 0.0722 * linear(0)
}
