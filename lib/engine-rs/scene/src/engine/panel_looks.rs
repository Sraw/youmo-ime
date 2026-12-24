//! Kotlin `PanelLooks`: what a theme says about the app's panels (clipboard, emoji picker, editing, voice,
//! handwriting pad), for each platform's panel code.
use super::bar_look::BarLook;
use super::window_looks::WindowLooks;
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
    /// The theme has a fill or a colour for its categories, the one shown among them.
    pub written: bool,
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

/// What a shell with a bar and panels of its own takes from a theme besides the colours it has by name. None: the theme
/// writes nothing there, and the shell's own stands.
#[derive(Clone, Debug, PartialEq)]
pub struct Shell {
    pub preedit: Option<Argb>,
    pub cursor: Option<Argb>,
    pub tool_fill: Option<Argb>,
    pub tool_on_fill: Option<Argb>,
    pub tool_radius: Option<Radius>,
    pub tool_pressed: Option<Argb>,
    pub candidate_pressed: Option<Argb>,
    pub divider: Option<Argb>,
    /// It fills the candidates or spaces them.
    pub spaced: bool,
    pub clipboard_fill: Argb,
    pub clipboard_color: Argb,
    pub clipboard_radius: Option<Radius>,
    pub editing_fill: Option<Argb>,
    pub editing_radius: Option<Radius>,
    pub voice_fill: Option<Argb>,
    pub voice_blur_dp: Option<f64>,
    /// The wave of a talk, and the pill it is in.
    pub wave: Option<Argb>,
    pub wave_fill: Option<Argb>,
    pub side_fill: Option<Argb>,
    pub side_icon: Option<Argb>,
    /// None: a circle.
    pub side_radius: Option<Radius>,
    pub side_pressed: Option<Argb>,
    /// Its pictures drawn in the part's colour, not their own.
    pub tinted_icons: Vec<String>,
}

/// Half the height, whatever that is: more than any part's.
pub const HALF_DP: f64 = 1000.0;

/// [r]'s corners in dp, [HALF_DP] each where it is half the height.
pub fn corners(r: &Radius) -> Vec<f64> {
    if r.half { vec![HALF_DP; 4] } else { r.corners.to_vec() }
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
            written: [&v, &shown].iter().any(|v| ["fill", "color"].iter().any(|&n| oget(v, n).is_some())),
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

    pub fn shell(&self, scenes: &Set) -> Shell {
        let c = self.cascades.of(scenes);
        let of = |widget: &str| c.of(&Target::widget(widget));
        let radius = |v: &OMap<String, Value>| match oget(v, "radius") {
            Some(Value::OfRadius(r)) => Some(r.clone()),
            _ => None,
        };
        let pressed =
            |widget: &str| self.color(oget(&c.stated(&target(widget, &["pressed"], None), "pressed"), "overlay"));
        let (preedit, candidate, clipboard, editing) = (of("preedit"), of("candidate"), of("clipboard"), of("editing"));
        // over a ground of the theme's own the press shows as over a key
        let over = |widget: &str, grounded: bool| {
            pressed(widget).or_else(|| grounded.then(|| self.variable("keyPressHighlight")))
        };
        // rounded alike all round, by the largest
        let even = |v: &OMap<String, Value>| radius(v).map(|r| Radius { corners: [max_of(&r.corners); 4], ..r });
        let (voice, mic) = (of("voice"), c.of(&target("voice", &[], Some("mic"))));
        let blur = number(oget(&voice, "blur"));
        let bar = BarLook::of(&self.cascades, scenes, false);
        let written = self.color(oget(&preedit, "color"));
        let panel = self.clipboard(scenes);
        let side = WindowLooks::new(Cascades::new(self.cascades.theme.clone())).side_button(scenes);
        Shell {
            preedit: written,
            cursor: self.color(oget(&preedit, "cursor-color")).or(written),
            tool_fill: bar.toolbar.fill,
            tool_on_fill: bar.toolbar.on_fill,
            tool_radius: bar.toolbar.radius,
            tool_pressed: over("toolbar", bar.toolbar.fill.or(bar.toolbar.on_fill).is_some()),
            candidate_pressed: pressed("candidate"),
            divider: bar.divider.filter(|_| oget(&of("candidates-divider"), "fill").is_some()),
            spaced: bar.plain.fill.is_some() || ["padding", "gap"].iter().any(|&n| oget(&candidate, n).is_some()),
            clipboard_fill: panel.fill,
            clipboard_color: panel.color,
            clipboard_radius: even(&clipboard),
            editing_fill: self.fill(&editing),
            editing_radius: even(&editing),
            voice_fill: self.fill(&voice).or_else(|| blur.map(|_| mask(self.variable("keyboard")))),
            voice_blur_dp: blur,
            wave: self.color(oget(&mic, "icon-color")),
            wave_fill: self.fill(&mic),
            side_radius: (!side.circle).then_some(Radius { corners: [side.radius_dp; 4], half: side.round }),
            side_fill: side.fill,
            side_icon: self.color(oget(&of("side-button"), "icon-color")),
            side_pressed: over("side-button", side.fill.is_some()),
            tinted_icons: self.cascades.theme.tinted_icons.clone(),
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
