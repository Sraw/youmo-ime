//! Kotlin `WindowLooks`: what a theme says about the window around the keys (floating frame, handle, side buttons,
//! navigation bar), for each platform's window code.
use super::paint;
use crate::kt::oget;
use crate::shape::kmin;
use crate::theme::Theme;
use crate::theme::cascade::{Cascades, KeyLook};
use crate::theme::colors::{Argb, ColorExpr};
use crate::theme::pack_check::{contrast_ratio, over};
use crate::theme::selector::{Set, Target};
use crate::theme::values::{Fill, Value};

pub const ELEVATION_DP: f64 = 6.0;
pub const GRIP_WIDTH_DP: f64 = 36.0;
pub const GRIP_HEIGHT_DP: f64 = 4.0;
pub const HANDLE_INK_TENTHS: i32 = 1;
const TENTHS: i32 = 10;
const SIDE_BUTTON_RECTS: [&str; 2] = ["rect", "bar"];

#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub width_dp: f64,
    pub color: Argb,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub radius_dp: f64,
    pub round: bool,
    pub border: Option<Line>,
    pub elevation_dp: f64,
    pub shadow_color: Option<Argb>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Handle {
    pub fill: Option<Argb>,
    pub color: Argb,
    pub icon_color: Argb,
    pub width_dp: f64,
    pub height_dp: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SideButton {
    pub fill: Option<Argb>,
    pub icon_color: Argb,
    pub circle: bool,
    pub radius_dp: f64,
    pub round: bool,
    pub pressed: Argb,
}

pub fn handle_color(base: Argb, ink: Argb) -> Argb {
    let mix = |b: i32, i: i32| (TENTHS * b + HANDLE_INK_TENTHS * (i - b) + TENTHS / 2) / TENTHS;
    Argb::of(base.alpha(), mix(base.red(), ink.red()), mix(base.green(), ink.green()), mix(base.blue(), ink.blue()))
}

/// Android's `SceneWindow.darkButtonsOn`: not its luminance over a half, as a mid grey's white buttons stand out less than
/// black ones.
pub fn dark_buttons_on(color: Argb) -> bool {
    let opaque = Argb::of(255, color.red(), color.green(), color.blue()).0;
    contrast_ratio(0xff00_0000_u32 as i32, opaque) > contrast_ratio(-1, opaque)
}

fn with(scenes: &Set, s: &str) -> Set {
    let mut at = scenes.clone();
    at.insert(s.into());
    at
}

fn max_of(c: &[f64; 4]) -> f64 {
    c.iter().copied().reduce(crate::shape::kmax).unwrap_or(0.0)
}

pub struct WindowLooks {
    cascades: Cascades,
}

impl WindowLooks {
    pub fn new(cascades: Cascades) -> Self {
        WindowLooks { cascades }
    }

    fn theme(&self) -> &Theme {
        &self.cascades.theme
    }

    fn key() -> Target {
        Target { classes: ["letter".to_string()].into_iter().collect(), ..Target::widget("key") }
    }

    fn color(&self, v: Option<&Value>) -> Option<Argb> {
        match v {
            Some(Value::OfColor(c)) => Some(self.theme().color(c)),
            _ => None,
        }
    }

    fn fill(&self, v: &crate::kt::OMap<String, Value>) -> Option<Argb> {
        match (KeyLook { v, theme: self.theme() }).fill() {
            Some(Fill::Solid(c)) => Some(self.theme().color(c)),
            _ => None,
        }
    }

    fn variable(&self, name: &str) -> Argb {
        oget(&self.theme().colors, name).copied().unwrap_or(Argb::TRANSPARENT)
    }

    pub fn frame(&self, scenes: &Set) -> Frame {
        let at = with(scenes, "floating");
        let v = self.cascades.of(&at).of(&Target::widget("frame"));
        let radius = match oget(&v, "radius") {
            Some(Value::OfRadius(r)) => Some(r.clone()),
            _ => None,
        };
        let border = match oget(&v, "border") {
            Some(Value::OfBorder(b)) => b
                .color
                .as_ref()
                .map(|c| self.theme().color(c))
                .filter(|c| b.width > 0.0 && !c.transparent())
                .map(|c| Line { width_dp: b.width, color: c }),
            _ => None,
        };
        let shadow = match oget(&v, "shadow") {
            Some(Value::OfShadow(s)) => Some(s.clone()),
            _ => None,
        };
        Frame {
            radius_dp: radius.as_ref().map(|r| max_of(&r.corners)).unwrap_or_else(|| self.corner_dp(&at)),
            round: radius.as_ref().is_some_and(|r| r.half),
            border,
            elevation_dp: shadow.as_ref().map_or(ELEVATION_DP, |s| if s.color.is_none() { 0.0 } else { s.blur }),
            shadow_color: shadow.and_then(|s| s.color).map(|c| self.theme().color(&c)),
        }
    }

    pub fn corner_dp(&self, scenes: &Set) -> f64 {
        let dv = self.cascades.of(scenes).of(&Self::key());
        let drawn = KeyLook { v: &dv, theme: self.theme() };
        let mut unflat = scenes.clone();
        unflat.remove("flat");
        let sv = self.cascades.of(&unflat).of(&Self::key());
        let set = KeyLook { v: &sv, theme: self.theme() }.radius();
        if !set.half && max_of(&set.corners) == 0.0 {
            return 0.0;
        }
        let i = drawn.inset();
        let r = drawn.radius();
        let radius = if r.half { 0.0 } else { max_of(&r.corners) };
        radius + kmin(kmin(i.left, i.right), kmin(i.top, i.bottom))
    }

    pub fn handle(&self, scenes: &Set, top: bool) -> Handle {
        let v = self.cascades.of(scenes).of(&Target::widget("handle"));
        let color = self.color(oget(&v, "color")).unwrap_or_else(|| self.variable("altKeyText"));
        Handle {
            fill: self.fill(&v).or_else(|| top.then(|| handle_color(self.variable("bar"), self.variable("keyText")))),
            color,
            icon_color: self.color(oget(&v, "icon-color")).unwrap_or(color),
            width_dp: match oget(&v, "width") {
                Some(Value::Number(n)) => *n,
                _ => GRIP_WIDTH_DP,
            },
            height_dp: match oget(&v, "height") {
                Some(Value::Number(n)) => *n,
                _ => GRIP_HEIGHT_DP,
            },
        }
    }

    pub fn side_button(&self, scenes: &Set) -> SideButton {
        let cascade = self.cascades.of(scenes);
        let v = cascade.of(&Target::widget("side-button"));
        let look = KeyLook { v: &v, theme: self.theme() };
        let pv = cascade
            .of(&Target { states: ["pressed".to_string()].into_iter().collect(), ..Target::widget("side-button") });
        SideButton {
            fill: self.fill(&v),
            icon_color: self.color(oget(&v, "icon-color")).unwrap_or_else(|| self.variable("altKeyText")),
            circle: !matches!(oget(&v, "shape"), Some(Value::Word(w)) if SIDE_BUTTON_RECTS.contains(&w.as_str())),
            radius_dp: look.radius().corners[0],
            round: look.radius().half,
            pressed: (KeyLook { v: &pv, theme: self.theme() })
                .overlay()
                .unwrap_or_else(|| self.variable("keyPressHighlight")),
        }
    }

    pub fn navbar(&self, scenes: &Set) -> Option<Argb> {
        self.color(oget(&self.cascades.of(scenes).of(&Target::widget("navbar")), "color"))
    }

    pub fn keyboard_bottom(&self, scenes: &Set) -> Option<Argb> {
        let v = self.cascades.of(scenes).of(&Target::widget("keyboard"));
        let t = self.theme();
        let c = match (KeyLook { v: &v, theme: t }).fill() {
            Some(Fill::Solid(c)) => Some(t.color(c)),
            Some(Fill::Linear { angle, stops }) => self.bottom_of(*angle, stops),
            Some(Fill::Image { fallback, .. }) => fallback.as_ref().map(|c| t.color(c)),
            Some(Fill::Picture { over, .. }) => over.as_ref().map(|c| t.color(c)),
            None => None,
        };
        c.filter(|c| !c.transparent())
    }

    /// What the keys end on goes on in under them, over `base`; the system's bar too, but for the theme's own `navbar`.
    pub fn under_keys(&self, scenes: &Set, base: Argb) -> Argb {
        self.keyboard_bottom(scenes).map_or(base, |c| Argb(over(c.0, base.0)))
    }

    // none where there are no stops, which the reader never makes but wasm would trap on
    fn bottom_of(&self, angle: f64, raw: &[(ColorExpr, f64)]) -> Option<Argb> {
        let a = angle * std::f64::consts::PI / 180.0;
        let down = -a.cos();
        let t = 0.5 + 0.5 * down / (a.sin().abs() + down.abs());
        let stops = paint::stops(raw);
        let theme = self.theme();
        Some(match stops.iter().position(|s| s.1 >= t) {
            None => theme.color(&stops.last()?.0),
            Some(0) => theme.color(&stops[0].0),
            Some(after) => {
                let (from, at) = &stops[after - 1];
                let (to, end) = &stops[after];
                theme.color(&ColorExpr::Fn {
                    name: "mix".into(),
                    args: vec![from.clone(), to.clone()],
                    percent: (t - at) / (end - at) * 100.0,
                })
            }
        })
    }
}
