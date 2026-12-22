//! Kotlin `BarLook`: the candidate bar's look out of a theme, for the app's own bar to draw.
use crate::kt::{oget, round_int};
use crate::theme::Theme;
use crate::theme::cascade::{Cascade, Cascades};
use crate::theme::colors::Argb;
use crate::theme::selector::{Set, Target};
use crate::theme::values::{Border, Fill, Inset, Radius, Value};

#[derive(Clone, Debug, PartialEq)]
pub enum Base {
    Solid(Argb),
    Picture { blur_dp: f64, brightness: f64, over: Option<Argb>, fallback: Argb },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LabelStyle {
    None,
    Number,
    Dot,
}

impl LabelStyle {
    pub fn of(xml: &str) -> Option<LabelStyle> {
        match xml {
            "none" => Some(LabelStyle::None),
            "number" => Some(LabelStyle::Number),
            "dot" => Some(LabelStyle::Dot),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CandidateLook {
    pub fill: Option<Argb>,
    pub pressed: Argb,
    pub color: Argb,
    pub label_color: Argb,
    pub comment_color: Argb,
    pub font: Option<String>,
    pub weight: Option<i32>,
    pub radius: Option<Radius>,
    pub inset: Option<Inset>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Underline {
    pub width_dp: f64,
    pub color: Option<Argb>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PreeditLook {
    pub color: Argb,
    pub cursor: Argb,
    pub underline: Option<Underline>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ToolbarLook {
    pub fill: Option<Argb>,
    pub radius: Option<Radius>,
    pub icon: Argb,
    pub pressed: Argb,
    pub on_fill: Option<Argb>,
    pub on_icon: Argb,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BarLook {
    pub base: Option<Base>,
    /// What its words stand on, opaque: the base's colour, or the keyboard's where that shows through.
    pub behind: Argb,
    pub plain: CandidateLook,
    pub first: CandidateLook,
    pub selected: CandidateLook,
    pub first_selected: CandidateLook,
    pub radius: Radius,
    pub inset: Inset,
    pub padding: Option<Inset>,
    pub gap_dp: f64,
    pub label_style: Option<LabelStyle>,
    pub divider: Option<Argb>,
    pub panel: Option<Argb>,
    pub height_percent: f64,
    pub preedit: PreeditLook,
    pub toolbar: ToolbarLook,
}

const SQUARE: Radius = Radius { corners: [0.0; 4], half: false };
const NO_INSET: Inset = Inset { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 };
pub const BLOCK_RADIUS: Radius = Radius { corners: [8.0; 4], half: false };
pub const BLOCK_INSET: Inset = Inset { top: 5.0, right: 1.0, bottom: 5.0, left: 1.0 };
const ACCENT_TINT: f64 = 0.28;
const TEXT_TINT: f64 = 0.14;
const SEEN: f64 = 1.2;
const READ: f64 = 3.0;
const LIGHTER: [f64; 3] = [1.0, 0.8, 0.6];
const BYTE: f64 = 255.0;
const OPAQUE: i32 = 255;
const FLARE: f64 = 0.05;
const FULL: f64 = 100.0;
const FIRST: &str = "first";
const SELECTED: &str = "selected";
const PRESSED: &str = "pressed";

fn t(widget: &str, states: &[&str], part: Option<&str>) -> Target {
    Target {
        states: states.iter().map(|s| s.to_string()).collect(),
        part: part.map(str::to_string),
        ..Target::widget(widget)
    }
}

fn variable(theme: &Theme, name: &str) -> Argb {
    oget(&theme.colors, name).copied().unwrap_or(Argb::TRANSPARENT)
}

fn color(v: Option<&Value>, theme: &Theme) -> Option<Argb> {
    match v {
        Some(Value::OfColor(c)) => Some(theme.color(c)),
        _ => None,
    }
}

fn solid(v: Option<&Value>, theme: &Theme, otherwise: Option<Argb>) -> Option<Argb> {
    match v {
        Some(Value::OfFill(Fill::Solid(c))) => Some(theme.color(c)).filter(|a| !a.transparent()),
        Some(Value::OfFill(_)) => None,
        _ => otherwise,
    }
}

fn base(v: Option<&Value>, theme: &Theme) -> Option<Base> {
    match v {
        Some(Value::OfFill(Fill::Solid(c))) => Some(theme.color(c)).filter(|a| !a.transparent()).map(Base::Solid),
        Some(Value::OfFill(Fill::Picture { blur_dp, brightness, over })) => Some(Base::Picture {
            blur_dp: blur_dp.or(theme.shown_picture().map(|p| p.blur_dp)).unwrap_or(0.0),
            brightness: brightness.or(theme.shown_picture().map(|p| p.brightness)).unwrap_or(FULL),
            over: over.as_ref().map(|c| theme.color(c)),
            fallback: variable(theme, "bar"),
        }),
        _ => None,
    }
}

pub fn over(top: Argb, under: Argb) -> Argb {
    let a = top.alpha() as f64 / BYTE;
    let mix = |t: i32, u: i32| round_int(t as f64 * a + u as f64 * (1.0 - a));
    Argb::of(OPAQUE, mix(top.red(), under.red()), mix(top.green(), under.green()), mix(top.blue(), under.blue()))
}

fn luminance(c: Argb) -> f64 {
    let lin = |v: i32| {
        let x = v as f64 / BYTE;
        if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
    };
    0.2126 * lin(c.red()) + 0.7152 * lin(c.green()) + 0.0722 * lin(c.blue())
}

/// WCAG's: 1 for the same colour, 21 for black on white.
pub fn contrast(a: Argb, b: Argb) -> f64 {
    let (la, lb) = (luminance(a), luminance(b));
    (crate::shape::kmax(la, lb) + FLARE) / (crate::shape::kmin(la, lb) + FLARE)
}

fn tint(c: Argb, alpha: f64) -> Argb {
    Argb::of(round_int(c.alpha() as f64 * alpha), c.red(), c.green(), c.blue())
}

/// Kotlin `BarLook.blocked`: a first candidate the theme leaves unfilled gets a tint of the accent, or else of the
/// text, that shows on the bar and keeps the words readable.
pub fn blocked(
    look: &CandidateLook,
    accent: Argb,
    behind: Argb,
    ink: Argb,
    radius: &Radius,
    inset: &Inset,
) -> CandidateLook {
    let floor = crate::shape::kmin(READ, contrast(look.color, behind));
    let fill = [(accent, ACCENT_TINT), (ink, TEXT_TINT)]
        .iter()
        .flat_map(|&(c, alpha)| LIGHTER.iter().map(move |l| tint(c, alpha * l)))
        .find(|&t| {
            let on = over(t, behind);
            contrast(on, behind) >= SEEN && contrast(look.color, on) >= floor
        });
    let Some(fill) = fill else { return look.clone() };
    let plain = *radius == SQUARE && *inset == NO_INSET;
    CandidateLook {
        fill: Some(fill),
        radius: plain.then_some(BLOCK_RADIUS),
        inset: plain.then_some(BLOCK_INSET),
        ..look.clone()
    }
}

fn preedit(c: &Cascade, theme: &Theme) -> PreeditLook {
    let v = c.of(&Target::widget("preedit"));
    let col = color(oget(&v, "color"), theme).unwrap_or_else(|| variable(theme, "keyText"));
    let underline = match oget(&v, "underline") {
        Some(Value::OfBorder(b)) => Some(Underline {
            width_dp: b.width,
            color: b.color.as_ref().filter(|_| *b != Border::NONE && b.width > 0.0).map(|c| theme.color(c)),
        }),
        _ => None,
    };
    PreeditLook { color: col, cursor: color(oget(&v, "cursor-color"), theme).unwrap_or(col), underline }
}

fn toolbar(c: &Cascade, theme: &Theme) -> ToolbarLook {
    let v = c.of(&Target::widget("toolbar"));
    let on = c.stated(&t("toolbar", &[SELECTED], None), SELECTED);
    let fill = solid(oget(&v, "fill"), theme, None);
    ToolbarLook {
        fill,
        radius: match oget(&v, "radius") {
            Some(Value::OfRadius(r)) => Some(r.clone()),
            _ => None,
        },
        icon: color(oget(&v, "icon-color"), theme).unwrap_or_else(|| variable(theme, "toolbarIcon")),
        pressed: color(oget(&c.stated(&t("toolbar", &[PRESSED], None), PRESSED), "overlay"), theme)
            .unwrap_or_else(|| variable(theme, "keyPressHighlight")),
        on_fill: if oget(&on, "fill").is_some() { solid(oget(&on, "fill"), theme, None) } else { fill },
        on_icon: color(oget(&on, "icon-color"), theme).unwrap_or_else(|| variable(theme, "accentKey")),
    }
}

fn item(c: &Cascade, theme: &Theme, first: bool, selected: bool) -> CandidateLook {
    let mut states: Vec<&str> = Vec::new();
    if first {
        states.push(FIRST);
    }
    if selected {
        states.push(SELECTED);
    }
    let target = t("candidate", &states, None);
    let v = c.of(&target);
    let chosen = if selected { c.stated(&target, SELECTED) } else { Vec::new() };
    let part = |name: &str, otherwise: &str| {
        let p = t("candidate", &states, Some(name));
        let set = if selected {
            let s = c.stated(&p, SELECTED);
            color(oget(&s, "color").or(oget(&chosen, "color")), theme)
        } else {
            color(oget(&c.of(&p), "color"), theme)
        };
        set.unwrap_or_else(|| variable(theme, if selected { "genericActiveForeground" } else { otherwise }))
    };
    let mut pressed_states = states.clone();
    if !pressed_states.contains(&PRESSED) {
        pressed_states.push(PRESSED);
    }
    CandidateLook {
        fill: if selected {
            solid(oget(&chosen, "fill"), theme, Some(variable(theme, "genericActiveBackground")))
        } else {
            solid(oget(&v, "fill"), theme, None)
        },
        pressed: color(oget(&c.stated(&t("candidate", &pressed_states, None), PRESSED), "overlay"), theme)
            .unwrap_or_else(|| variable(theme, "keyPressHighlight")),
        color: color(if selected { oget(&chosen, "color") } else { oget(&v, "color") }, theme)
            .unwrap_or_else(|| variable(theme, if selected { "genericActiveForeground" } else { "candidateText" })),
        label_color: part("label", "candidateLabel"),
        comment_color: part("comment", "candidateComment"),
        font: match oget(&v, "font") {
            Some(Value::Word(w)) => Some(w.clone()),
            _ => None,
        },
        weight: match oget(&v, "weight") {
            Some(Value::Number(n)) => Some(*n as i32),
            _ => None,
        },
        radius: None,
        inset: None,
    }
}

impl BarLook {
    pub fn candidate(&self, first: bool, selected: bool) -> &CandidateLook {
        match (first, selected) {
            (true, true) => &self.first_selected,
            (true, false) => &self.first,
            (false, true) => &self.selected,
            (false, false) => &self.plain,
        }
    }

    pub fn of(cascades: &Cascades, scenes: &Set, block: bool) -> BarLook {
        let c = cascades.of(scenes);
        let theme = &*cascades.theme;
        let v = c.of(&Target::widget("candidate"));
        let radius = match oget(&v, "radius") {
            Some(Value::OfRadius(r)) => r.clone(),
            _ => SQUARE,
        };
        let inset = match oget(&v, "inset") {
            Some(Value::OfInset(i)) => *i,
            _ => NO_INSET,
        };
        let base = base(oget(&c.of(&Target::widget("bar")), "fill"), theme);
        let under = over(
            variable(theme, "background"),
            if theme.dark { Argb::of(OPAQUE, 0, 0, 0) } else { Argb::of(OPAQUE, OPAQUE, OPAQUE, OPAQUE) },
        );
        let ground = solid(oget(&c.of(&Target::widget("keyboard")), "fill"), theme, None)
            .map(|g| over(g, under))
            .unwrap_or(under);
        let behind = match &base {
            Some(Base::Solid(color)) => over(*color, ground),
            Some(Base::Picture { fallback, .. }) => over(*fallback, ground),
            None => ground,
        };
        let plain = item(&c, theme, false, false);
        let first = item(&c, theme, true, false);
        let first_filled = oget(&c.of(&t("candidate", &[FIRST], None)), "fill").is_some();
        let panel_fill = c.of(&Target::widget("candidates-panel"));
        let keyboard_panel = c.of(&Target::widget("panel"));
        BarLook {
            base,
            behind,
            first: if block && !first_filled {
                blocked(&first, variable(theme, "accentKey"), behind, plain.color, &radius, &inset)
            } else {
                first
            },
            plain,
            selected: item(&c, theme, false, true),
            first_selected: item(&c, theme, true, true),
            padding: match oget(&v, "padding") {
                Some(Value::OfInset(i)) => Some(*i),
                _ => None,
            },
            gap_dp: match oget(&v, "gap") {
                Some(Value::Number(n)) => *n,
                _ => 0.0,
            },
            label_style: match oget(&v, "label-style") {
                Some(Value::Word(w)) => LabelStyle::of(w),
                _ => None,
            },
            divider: solid(
                oget(&c.of(&Target::widget("candidates-divider")), "fill"),
                theme,
                Some(variable(theme, "divider")),
            ),
            panel: solid(oget(&panel_fill, "fill").or(oget(&keyboard_panel, "fill")), theme, None),
            height_percent: match oget(&c.of(&Target::widget("bar")), "height") {
                Some(Value::Percent(p)) => *p,
                _ => FULL,
            },
            preedit: preedit(&c, theme),
            toolbar: toolbar(&c, theme),
            radius,
            inset,
        }
    }
}
