//! Kotlin `PanelLooks`: what a theme says about the app's panels (clipboard, emoji picker, editing, voice,
//! handwriting pad), for each platform's panel code.
use crate::kt::{OMap, oget};
use crate::theme::Theme;
use crate::theme::cascade::{Cascades, KeyLook};
use crate::theme::colors::Argb;
use crate::theme::selector::{Set, Target};
use crate::theme::values::{Fill, Radius, Value};

pub const SIDE_FADE: i32 = 153;
pub const TAB_FADE: i32 = 128;
pub const MASK_ALPHA: i32 = 0xE0;
pub const MIC_ALPHA: i32 = 0x29;
const RGB: i32 = 0xFFFFFF;
const OPAQUE: i32 = 0xFF;
const ALPHA: i32 = 24;
const BYTE: i32 = 0xFF;

#[derive(Clone, Debug, PartialEq)]
pub struct Clipboard {
    pub fill: Argb,
    pub radius_dp: f64,
    pub round: bool,
    pub color: Argb,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Categories {
    pub fill: Option<Argb>,
    pub color: Argb,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picker {
    pub fill: Option<Argb>,
    pub categories: Categories,
    pub selected: Categories,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Editing {
    pub fill: Option<Argb>,
    pub radius_dp: Option<f64>,
    pub round: bool,
    pub key_radius_dp: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pad {
    pub color: Option<Argb>,
    pub width_dp: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub fill: Argb,
    pub blur_dp: Option<f64>,
    pub mic_fill: Argb,
    pub mic_color: Argb,
}

fn with_alpha(c: Argb, alpha: i32) -> Argb {
    Argb((c.0 & RGB) | (alpha << ALPHA))
}

pub fn mask(color: Argb) -> Argb {
    with_alpha(color, color.alpha() * MASK_ALPHA / BYTE)
}

fn max_of(c: &[f64; 4]) -> f64 {
    c.iter().copied().reduce(crate::shape::kmax).unwrap_or(0.0)
}

fn target(widget: &str, states: &[&str], part: Option<&str>) -> Target {
    Target {
        states: states.iter().map(|s| s.to_string()).collect(),
        part: part.map(str::to_string),
        ..Target::widget(widget)
    }
}

fn number(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => Some(*n),
        _ => None,
    }
}

pub struct PanelLooks {
    cascades: Cascades,
}

impl PanelLooks {
    pub fn new(cascades: Cascades) -> Self {
        PanelLooks { cascades }
    }

    fn theme(&self) -> &Theme {
        &self.cascades.theme
    }

    fn of(&self, scenes: &Set, t: &Target) -> crate::theme::cascade::Values {
        self.cascades.of(scenes).of(t)
    }

    fn key_radius(&self, scenes: &Set) -> Radius {
        let mut unflat = scenes.clone();
        unflat.remove("flat");
        let v = self
            .of(&unflat, &Target { classes: ["letter".to_string()].into_iter().collect(), ..Target::widget("key") });
        KeyLook { v: &v, theme: self.theme() }.radius()
    }

    fn color(&self, v: Option<&Value>) -> Option<Argb> {
        match v {
            Some(Value::OfColor(c)) => Some(self.theme().color(c)),
            _ => None,
        }
    }

    fn fill(&self, v: &OMap<String, Value>) -> Option<Argb> {
        match (KeyLook { v, theme: self.theme() }).fill() {
            Some(Fill::Solid(c)) => Some(self.theme().color(c)),
            _ => None,
        }
    }

    fn variable(&self, name: &str) -> Argb {
        oget(&self.theme().colors, name).copied().unwrap_or(Argb::TRANSPARENT)
    }

    pub fn clipboard(&self, scenes: &Set) -> Clipboard {
        let v = self.of(scenes, &Target::widget("clipboard"));
        let radius = match oget(&v, "radius") {
            Some(Value::OfRadius(r)) => r.clone(),
            _ => {
                let r = self.key_radius(scenes);
                Radius { corners: r.corners.map(|c| c / 2.0), ..r }
            }
        };
        Clipboard {
            fill: self.fill(&v).unwrap_or_else(|| self.variable("clipboardEntry")),
            radius_dp: max_of(&radius.corners),
            round: radius.half,
            color: self.color(oget(&v, "color")).unwrap_or_else(|| self.variable("keyText")),
        }
    }

    pub fn picker(&self, scenes: &Set, side: bool) -> Picker {
        let v = self.of(scenes, &target("picker", &[], Some("categories")));
        let shown = self.of(scenes, &target("picker", &["selected"], Some("categories")));
        let text = self.variable("keyText");
        Picker {
            fill: self.fill(&self.of(scenes, &Target::widget("picker"))),
            categories: Categories {
                fill: self.fill(&v).or_else(|| side.then(|| self.variable("bar"))),
                color: self
                    .color(oget(&v, "color"))
                    .unwrap_or_else(|| with_alpha(text, if side { SIDE_FADE } else { TAB_FADE })),
            },
            selected: Categories {
                fill: self.fill(&shown).or_else(|| side.then(|| self.variable("keyboard"))),
                color: self.color(oget(&shown, "color")).unwrap_or_else(|| with_alpha(text, OPAQUE)),
            },
        }
    }

    pub fn editing(&self, scenes: &Set) -> Editing {
        let v = self.of(scenes, &Target::widget("editing"));
        let radius = match oget(&v, "radius") {
            Some(Value::OfRadius(r)) => Some(r.clone()),
            _ => None,
        };
        let keys = self.key_radius(scenes);
        Editing {
            fill: self.fill(&v),
            radius_dp: radius.as_ref().map(|r| max_of(&r.corners)),
            round: radius.as_ref().unwrap_or(&keys).half,
            key_radius_dp: max_of(&keys.corners),
        }
    }

    pub fn voice(&self, scenes: &Set) -> Voice {
        let v = self.of(scenes, &Target::widget("voice"));
        let mic = self.of(scenes, &target("voice", &[], Some("mic")));
        let accent = self.variable("accentKey");
        Voice {
            fill: self.fill(&v).unwrap_or_else(|| mask(self.variable("keyboard"))),
            blur_dp: number(oget(&v, "blur")),
            mic_fill: self.fill(&mic).unwrap_or_else(|| with_alpha(accent, MIC_ALPHA)),
            mic_color: self.color(oget(&mic, "icon-color")).unwrap_or(accent),
        }
    }

    pub fn pad(&self, scenes: &Set) -> Pad {
        let t = Target {
            board: Some("handwriting".into()),
            key: Some("pad".into()),
            classes: ["letter".to_string()].into_iter().collect(),
            slot: true,
            ..Target::widget("key")
        };
        let v = self.of(scenes, &t);
        Pad { color: self.color(oget(&v, "ink-color")), width_dp: number(oget(&v, "ink-width")) }
    }
}
