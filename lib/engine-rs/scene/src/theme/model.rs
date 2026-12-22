//! Kotlin `Theme.kt`: a theme as theme-4.xsd writes it, its colour variables resolved.
use super::colors::{Argb, ColorExpr};
use super::selector::{Selector, Target};
use super::sound_key::SoundKey;
use super::values::{Effect, Fill, NONE, Twin, Value};
use crate::kt::{OMap, oget};
use crate::pet::Pet;
use std::rc::Rc;

/// Kotlin `Theme`. Cloned cheaply: its styles are shared.
#[derive(Clone, Debug)]
pub struct Theme {
    pub name: String,
    pub dark: bool,
    pub version: String,
    pub colors: OMap<String, Argb>,
    pub styles: Rc<Vec<Style>>,
    pub fonts: OMap<String, String>,
    pub icons: OMap<String, String>,
    pub picture: Option<Picture>,
    /// Kotlin's `variants: Set<Boolean>`: (has light, has dark).
    pub variants: (bool, bool),
    pub base_colors: OMap<String, Argb>,
    pub dark_colors: Option<OMap<String, Argb>>,
    pub meta: Option<Meta>,
    pub system_colors: SystemColors,
    pub sound_files: Vec<(String, String)>,
    pub key_sounds: Rc<Vec<KeySound>>,
    pub dark_picture: Option<Picture>,
    pub tinted_icons: Vec<String>,
    pub pet: Option<Pet>,
}

/// Kotlin `KeySound`: the keys `selectors` name play `file`.
#[derive(Clone, Debug, PartialEq)]
pub struct KeySound {
    pub selectors: Vec<Selector>,
    pub file: String,
}

/// Kotlin `Style`.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub selectors: Vec<Selector>,
    pub values: OMap<String, Value>,
    pub order: i32,
    pub line: i32,
}

/// Kotlin `Picture`.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub src: String,
    pub brightness: f64,
    pub blur_dp: f64,
    pub cuts: OMap<String, String>,
    pub animated: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub author: Option<String>,
    pub version: Option<String>,
    pub license: Option<String>,
    pub min_app: Option<String>,
    pub preview: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct SystemColors {
    pub light: OMap<String, Argb>,
    pub dark: OMap<String, Argb>,
}

impl SystemColors {
    pub fn of(&self, dark: bool) -> &OMap<String, Argb> {
        if dark { &self.dark } else { &self.light }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct KeyboardSizes {
    pub height: Option<Twin>,
    pub side_padding: Option<Twin>,
    pub bottom_padding: Option<Twin>,
}

impl Theme {
    pub fn has_variant(&self, dark: bool) -> bool {
        if dark { self.variants.1 } else { self.variants.0 }
    }

    pub fn shown_picture(&self) -> Option<&Picture> {
        if self.dark { self.dark_picture.as_ref().or(self.picture.as_ref()) } else { self.picture.as_ref() }
    }

    /// Kotlin `sounds`: the keys this version knows, the last file of each.
    pub fn sounds(&self) -> OMap<SoundKey, String> {
        let mut out: OMap<SoundKey, String> = Vec::new();
        for (k, f) in &self.sound_files {
            if let Some(s) = SoundKey::of(k) {
                crate::kt::oput(&mut out, s, f.clone());
            }
        }
        out
    }

    /// The file `key` alone plays: of the heaviest selector that names it, the later of two, as styles go.
    pub fn key_sound(&self, key: &Target) -> Option<&str> {
        let mut best: Option<(i32, &str)> = None;
        for k in self.key_sounds.iter() {
            for s in k.selectors.iter().filter(|s| s.selects(key)) {
                let w = s.specificity();
                if best.is_none_or(|(b, _)| w >= b) {
                    best = Some((w, &k.file));
                }
            }
        }
        best.map(|(_, f)| f)
    }

    pub fn color(&self, expr: &ColorExpr) -> Argb {
        let sys = self.system_colors.of(self.dark);
        expr.resolve(&|n| oget(&self.colors, n).copied(), &|n| oget(sys, n).copied()).unwrap_or(Argb::TRANSPARENT)
    }

    /// The later style's where two do.
    pub fn keyboard_sizes(&self) -> KeyboardSizes {
        let last = |name: &str| {
            self.styles.iter().rev().find_map(|s| match oget(&s.values, name) {
                Some(Value::OfTwin(t)) => Some(*t),
                _ => None,
            })
        };
        KeyboardSizes {
            height: last("height"),
            side_padding: last("side-padding"),
            bottom_padding: last("bottom-padding"),
        }
    }

    /// Itself where it has only the other.
    pub fn variant(&self, dark: bool) -> Theme {
        if dark == self.dark || !self.has_variant(dark) {
            return self.clone();
        }
        let drawn = if dark {
            self.dark_colors.clone().unwrap_or_else(|| self.base_colors.clone())
        } else {
            self.base_colors.clone()
        };
        Theme { dark, colors: drawn, ..self.clone() }
    }

    /// Every file it draws named through [path] (a pack's directory), the rest as it is.
    pub fn with_paths(&self, path: &dyn Fn(&str) -> String) -> Theme {
        let value = |prop: &str, v: &Value| -> Value {
            match v {
                Value::OfEffect(Some(Effect::Ripple { file, radius, ms })) => {
                    Value::OfEffect(Some(Effect::Ripple { file: path(file), radius: *radius, ms: *ms }))
                }
                Value::OfEffect(Some(Effect::Particles { file, count, spread, ms })) => {
                    Value::OfEffect(Some(Effect::Particles {
                        file: path(file),
                        count: *count,
                        spread: *spread,
                        ms: *ms,
                    }))
                }
                Value::OfFill(Fill::Image { file, insets, px_per_dp, fallback }) => Value::OfFill(Fill::Image {
                    file: path(file),
                    insets: insets.clone(),
                    px_per_dp: *px_per_dp,
                    fallback: fallback.clone(),
                }),
                Value::Word(w) if prop == "sticker" && w != NONE => Value::Word(path(w)),
                _ => v.clone(),
            }
        };
        let at = |p: &Picture| Picture {
            src: path(&p.src),
            brightness: p.brightness,
            blur_dp: p.blur_dp,
            cuts: p.cuts.iter().map(|(k, v)| (k.clone(), path(v))).collect(),
            animated: p.animated,
        };
        let styles = self
            .styles
            .iter()
            .map(|s| Style {
                selectors: s.selectors.clone(),
                values: s.values.iter().map(|(k, v)| (k.clone(), value(k, v))).collect(),
                order: s.order,
                line: s.line,
            })
            .collect();
        Theme {
            styles: Rc::new(styles),
            fonts: self.fonts.iter().map(|(k, v)| (k.clone(), path(v))).collect(),
            icons: self.icons.iter().map(|(k, v)| (k.clone(), path(v))).collect(),
            picture: self.picture.as_ref().map(at),
            sound_files: self.sound_files.iter().map(|(k, f)| (k.clone(), path(f))).collect(),
            key_sounds: Rc::new(
                self.key_sounds
                    .iter()
                    .map(|k| KeySound { selectors: k.selectors.clone(), file: path(&k.file) })
                    .collect(),
            ),
            dark_picture: self.dark_picture.as_ref().map(at),
            pet: self.pet.as_ref().map(|p| p.with_paths(path)),
            ..self.clone()
        }
    }
}
