//! Kotlin `Values.kt`: what a style's property values are, read.
use super::colors::{ColorExpr, split_top};
use super::shape_path::ShapePath;
use crate::kt::trim;
use crate::pat;

/// Kotlin `Fill`.
#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    Solid(ColorExpr),
    Linear { angle: f64, stops: Vec<(ColorExpr, f64)> },
    Image { file: String, insets: Vec<i32>, px_per_dp: i32, fallback: Option<ColorExpr> },
    Picture { blur_dp: Option<f64>, brightness: Option<f64>, over: Option<ColorExpr> },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Radius {
    pub corners: [f64; 4],
    pub half: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Inset {
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
    pub left: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shadow {
    pub dx: f64,
    pub dy: f64,
    pub blur: f64,
    pub color: Option<ColorExpr>,
}

impl Shadow {
    pub const NONE: Shadow = Shadow { dx: 0.0, dy: 0.0, blur: 0.0, color: None };
}

#[derive(Clone, Debug, PartialEq)]
pub struct Border {
    pub width: f64,
    pub color: Option<ColorExpr>,
}

impl Border {
    pub const NONE: Border = Border { width: 0.0, color: None };
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Twin {
    pub portrait: f64,
    pub landscape: f64,
}

impl Twin {
    pub fn of(&self, landscape: bool) -> f64 {
        if landscape { self.landscape } else { self.portrait }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Shown {
    ImeName,
    None,
    Text(String),
    Icon(String),
}

/// Kotlin `Value`.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    OfShown(Shown),
    OfPath(ShapePath),
    Percent(f64),
    OfFill(Fill),
    OfColor(ColorExpr),
    OfRadius(Radius),
    OfInset(Inset),
    OfShadow(Shadow),
    OfBorder(Border),
    Word(String),
    Number(f64),
    Flag(bool),
    OfTwin(Twin),
    OfTransition(Transition),
    OfAppear(Appear),
    OfEffect(Option<Effect>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Ripple { file: String, radius: f64, ms: i32 },
    Particles { file: String, count: i32, spread: f64, ms: i32 },
}

impl Effect {
    pub fn file(&self) -> &str {
        match self {
            Effect::Ripple { file, .. } | Effect::Particles { file, .. } => file,
        }
    }
    pub fn ms(&self) -> i32 {
        match self {
            Effect::Ripple { ms, .. } | Effect::Particles { ms, .. } => *ms,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Transition {
    pub ms: i32,
    pub easing: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Appear {
    pub kind: String,
    pub ms: i32,
}

pub const MAX_LENGTH_DP: f64 = 24.0;
pub const MAX_OFFSET_DP: f64 = 16.0;
pub const MAX_BORDER_DP: f64 = 3.0;
pub const MIN_SCALE: f64 = 85.0;
pub const MAX_SCALE: f64 = 130.0;
const MAX_SP: f64 = 48.0;
pub const MAX_BLUR_DP: f64 = 25.0;
const MAX_PERCENT: f64 = 100.0;
pub const MAX_DEPTH_DP: f64 = 8.0;
const MIN_BUBBLE: f64 = 100.0;
const MAX_BUBBLE: f64 = 160.0;
pub const MIN_SPACING_EM: f64 = -0.1;
pub const MAX_SPACING_EM: f64 = 0.5;
pub const MIN_STOPS: usize = 2;
pub const MAX_STOPS: usize = 8;
pub const RETURN_ICON: &str = "return-icon-";
pub const RETURN_ACTIONS: [&str; 6] = ["send", "search", "go", "next", "done", "newline"];

pub fn properties() -> Vec<String> {
    let mut p: Vec<String> = [
        "fill",
        "overlay",
        "shape",
        "radius",
        "border",
        "shadow",
        "inset",
        "color",
        "font",
        "weight",
        "scale",
        "size",
        "hidden",
        "icon-color",
        "press",
        "padding",
        "align",
        "letter-spacing",
        "stroke",
        "text-shadow",
        "font-han",
        "font-latin",
        "space-content",
        "inner-shadow",
        "depth",
        "depth-color",
        "tail",
        "offset",
        "gap",
        "label-style",
        "underline",
        "cursor-color",
        "blur",
        "ink-color",
        "ink-width",
        "grid-color",
        "grid",
        "transition",
        "press-scale",
        "press-sink",
        "effect",
        "appear",
        "content",
        "sticker",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    p.extend(RETURN_ACTIONS.iter().map(|a| format!("{RETURN_ICON}{a}")));
    p
}

/// Kotlin `Values.RESERVED`: later-version properties, read where well-formed and ignored with a warning.
pub fn reserved(property: &str, raw: &str) -> Option<Option<Vec<ColorExpr>>> {
    let len_or_percent = |s: &str| {
        let one = |p: &str| pat::len(p) || pat::percent(p);
        match s.split_once(' ') {
            Some((a, b)) => one(a) && one(b),
            None => one(s),
        }
    };
    let ok = match property {
        "height" | "side-padding" | "bottom-padding" => len_or_percent(raw),
        "width" => pat::len(raw),
        _ => return None,
    };
    Some(ok.then(Vec::new))
}

pub const RESERVED_NAMES: [&str; 4] = ["height", "width", "side-padding", "bottom-padding"];
pub const KEYBOARD_SIZES: [&str; 3] = ["height", "side-padding", "bottom-padding"];
const MIN_HEIGHT: f64 = 20.0;
const MAX_HEIGHT: f64 = 90.0;
const MAX_SIDE_DP: f64 = 300.0;
const MAX_BOTTOM_DP: f64 = 100.0;

pub fn keyboard_size(property: &str, raw: &str) -> Option<Twin> {
    let parts: Vec<&str> = raw.split(' ').collect();
    if !(1..=2).contains(&parts.len()) {
        return None;
    }
    let mut v = Vec::new();
    for p in &parts {
        v.push(match property {
            "height" => percent(p).filter(|x| (MIN_HEIGHT..=MAX_HEIGHT).contains(x)),
            "side-padding" => dp(p, MAX_SIDE_DP, false),
            "bottom-padding" => dp(p, MAX_BOTTOM_DP, false),
            _ => None,
        }?);
    }
    Some(Twin { portrait: v[0], landscape: *v.last()? })
}

pub const HANDLE_SIZES: [&str; 2] = ["width", "height"];
pub const MAX_GRIP_WIDTH_DP: f64 = 160.0;
pub const MAX_GRIP_HEIGHT_DP: f64 = 24.0;

pub fn grip_size(property: &str, raw: &str) -> Option<f64> {
    dp(raw, if property == "width" { MAX_GRIP_WIDTH_DP } else { MAX_GRIP_HEIGHT_DP }, false)
}

pub const FOLLOW: &str = "follow";
pub const NONE: &str = "none";

/// Kotlin `Values.read`.
pub fn read(property: &str, raw: &str) -> Option<Value> {
    match property {
        "fill" => fill(raw).map(Value::OfFill),
        "overlay" | "color" | "icon-color" => ColorExpr::parse(raw).map(Value::OfColor),
        "shape" => shape(raw),
        "radius" => radius(raw).map(Value::OfRadius),
        "border" => border(raw).map(Value::OfBorder),
        "shadow" => shadow(raw).map(Value::OfShadow),
        "inset" | "padding" => inset(raw).map(Value::OfInset),
        "scale" => percent(raw).filter(|v| (MIN_SCALE..=MAX_SCALE).contains(v)).map(Value::Number),
        "size" => size(raw),
        "hidden" => flag(raw),
        "gap" => dp(raw, MAX_LENGTH_DP, false).map(Value::Number),
        _ => word(property, raw)
            .or_else(|| text_on_a_key(property, raw))
            .or_else(|| cap_and_bubble(property, raw))
            .or_else(|| panel(property, raw))
            .or_else(|| preedit(property, raw))
            .or_else(|| motion(property, raw)),
    }
}

pub const LABEL_STYLES: [&str; 3] = ["none", "number", "dot"];

fn word(property: &str, raw: &str) -> Option<Value> {
    match property {
        "font" => pat::font(raw).then(|| Value::Word(raw.into())),
        "weight" => ["300", "400", "700"].contains(&raw).then(|| Value::Number(raw.parse().unwrap_or(400.0))),
        "press" => ["tint", "ripple", "face"].contains(&raw).then(|| Value::Word(raw.into())),
        "label-style" => LABEL_STYLES.contains(&raw).then(|| Value::Word(raw.into())),
        "content" => icon_shown(raw).map(|n| Value::OfShown(Shown::Icon(n.into()))),
        "sticker" => (raw == NONE || pat::theme_file(raw)).then(|| Value::Word(raw.into())),
        _ => None,
    }
}

pub const EASINGS: [&str; 5] = ["linear", "ease", "ease-in", "ease-out", "ease-in-out"];
pub const MAX_TRANSITION_MS: i32 = 600;
pub const MIN_PRESS_SCALE: f64 = 85.0;
pub const MAX_PRESS_SCALE: f64 = 110.0;
pub const MAX_PRESS_SINK_DP: f64 = 4.0;
pub const APPEARS: [&str; 3] = ["fade", "scale", "rise"];
pub const MAX_APPEAR_MS: i32 = 250;

/// `[0-9]{1,3}ms` → the number.
fn ms3(s: &str) -> Option<i32> {
    let d = s.strip_suffix("ms")?;
    pat::digits(d, 1, 3).then(|| d.parse().ok()).flatten()
}

fn motion(property: &str, raw: &str) -> Option<Value> {
    match property {
        "transition" => {
            let (m, e) = raw.split_once(' ')?;
            let ms = ms3(m)?;
            let easing_form = !e.is_empty() && e.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
            (easing_form && ms <= MAX_TRANSITION_MS && EASINGS.contains(&e))
                .then(|| Value::OfTransition(Transition { ms, easing: e.into() }))
        }
        "press-scale" => percent(raw).filter(|v| (MIN_PRESS_SCALE..=MAX_PRESS_SCALE).contains(v)).map(Value::Number),
        "press-sink" => dp(raw, MAX_PRESS_SINK_DP, false).map(Value::Number),
        "appear" => {
            let (k, m) = raw.split_once(' ')?;
            let ms = ms3(m)?;
            (APPEARS.contains(&k) && ms <= MAX_APPEAR_MS).then(|| Value::OfAppear(Appear { kind: k.into(), ms }))
        }
        "effect" => effect(raw),
        _ => None,
    }
}

pub const MIN_RIPPLE_RADIUS: f64 = 10.0;
pub const MAX_RIPPLE_RADIUS: f64 = 200.0;
pub const MAX_PARTICLES: i32 = 12;
pub const MAX_SPREAD_DP: f64 = 64.0;
pub const MAX_EFFECT_MS: i32 = 600;

fn effect(raw: &str) -> Option<Value> {
    if raw == "none" {
        return Some(Value::OfEffect(None));
    }
    // FILE holds no comma, parenthesis or space: the parts split where the pattern would
    if let Some(body) = raw.strip_prefix("ripple-image(").and_then(|b| b.strip_suffix(')')) {
        let (file, r) = body.split_once(',').unwrap_or((body, ""));
        if pat::value_file(file) {
            let r = r.strip_prefix(' ').unwrap_or(r);
            if let Some((p, r)) = r.split_once(',') {
                let m = r.strip_prefix(' ').unwrap_or(r);
                if pat::percent(p) && ms3(m).is_some() {
                    let radius = percent(p).filter(|v| (MIN_RIPPLE_RADIUS..=MAX_RIPPLE_RADIUS).contains(v))?;
                    let ms = ms3(m).filter(|v| (1..=MAX_EFFECT_MS).contains(v))?;
                    return Some(Value::OfEffect(Some(Effect::Ripple { file: file.into(), radius, ms })));
                }
            }
        }
    }
    if let Some(body) = raw.strip_prefix("particles(").and_then(|b| b.strip_suffix(')')) {
        let parts: Vec<&str> = body.split(',').collect();
        if parts.len() == 4 {
            let sp = |s: &'_ str| -> String { s.strip_prefix(' ').unwrap_or(s).to_string() };
            let (file, c, l, m) = (parts[0].to_string(), sp(parts[1]), sp(parts[2]), sp(parts[3]));
            if pat::value_file(&file) && pat::digits(&c, 1, 2) && pat::len(&l) && ms3(&m).is_some() {
                let count = c.parse::<i32>().ok().filter(|v| (1..=MAX_PARTICLES).contains(v))?;
                let spread = dp(&l, MAX_SPREAD_DP, false)?;
                let ms = ms3(&m).filter(|v| (1..=MAX_EFFECT_MS).contains(v))?;
                return Some(Value::OfEffect(Some(Effect::Particles { file, count, spread, ms })));
            }
        }
    }
    None
}

fn preedit(property: &str, raw: &str) -> Option<Value> {
    match property {
        "underline" => border(raw).map(Value::OfBorder),
        "cursor-color" => ColorExpr::parse(raw).map(Value::OfColor),
        _ => None,
    }
}

pub const MAX_PANEL_BLUR_DP: f64 = 25.0;
pub const MIN_INK_DP: f64 = 1.0;
pub const MAX_INK_DP: f64 = 8.0;

fn panel(property: &str, raw: &str) -> Option<Value> {
    match property {
        "blur" => dp(raw, MAX_PANEL_BLUR_DP, false).map(Value::Number),
        "ink-width" => dp(raw, MAX_INK_DP, false).filter(|&v| v >= MIN_INK_DP).map(Value::Number),
        "ink-color" | "grid-color" => ColorExpr::parse(raw).map(Value::OfColor),
        "grid" => flag(raw),
        _ => None,
    }
}

pub const MIN_BAR_HEIGHT: f64 = 80.0;
pub const MAX_BAR_HEIGHT: f64 = 140.0;

pub fn bar_height(raw: &str) -> Option<f64> {
    percent(raw).filter(|v| (MIN_BAR_HEIGHT..=MAX_BAR_HEIGHT).contains(v))
}

pub const MIN_TOOL_ICON: f64 = 80.0;
pub const MAX_TOOL_ICON: f64 = 140.0;

/// A toolbar button's icon, of the size the app draws it at.
pub fn tool_icon(raw: &str) -> Option<f64> {
    percent(raw).filter(|v| (MIN_TOOL_ICON..=MAX_TOOL_ICON).contains(v))
}

fn size(raw: &str) -> Option<Value> {
    if let Some(d) = raw.strip_suffix("sp")
        && pat::decimal(d, false)
    {
        let v: f64 = d.parse().ok()?;
        if v > 0.0 && v <= MAX_SP {
            return Some(Value::Number(v));
        }
    }
    percent(raw).filter(|v| (MIN_BUBBLE..=MAX_BUBBLE).contains(v)).map(Value::Percent)
}

fn flag(raw: &str) -> Option<Value> {
    match raw {
        "true" => Some(Value::Flag(true)),
        "false" => Some(Value::Flag(false)),
        _ => None,
    }
}

pub const BUBBLE: &str = "bubble";

fn shape(raw: &str) -> Option<Value> {
    if ["rect", "bar", "circle", BUBBLE].contains(&raw) {
        return Some(Value::Word(raw.into()));
    }
    if raw.starts_with("path(") && raw.ends_with(')') && raw.len() >= "path()".len() {
        return ShapePath::parse(&raw["path(".len()..raw.len() - 1]).map(Value::OfPath);
    }
    None
}

fn cap_and_bubble(property: &str, raw: &str) -> Option<Value> {
    match property {
        "inner-shadow" => shadow(raw).map(Value::OfShadow),
        "depth" => dp(raw, MAX_DEPTH_DP, false).map(Value::Number),
        "depth-color" => ColorExpr::parse(raw).map(Value::OfColor),
        "tail" => flag(raw),
        "offset" => dp(raw, MAX_LENGTH_DP, true).map(Value::Number),
        _ => None,
    }
}

pub const CENTER: &str = "center";
pub const TOP_LEFT: &str = "top-left";
pub const TOP_CENTER: &str = "top-center";

fn em(raw: &str) -> Option<f64> {
    let d = raw.strip_suffix("em")?;
    let b = d.strip_prefix('-').unwrap_or(d);
    let ok = match b.split_once('.') {
        Some((w, f)) => pat::digits(w, 1, 1) && pat::digits(f, 1, 3),
        None => pat::digits(b, 1, 1),
    };
    if ok { d.parse().ok() } else { None }
}

fn text_on_a_key(property: &str, raw: &str) -> Option<Value> {
    match property {
        "align" => [CENTER, TOP_LEFT, TOP_CENTER].contains(&raw).then(|| Value::Word(raw.into())),
        // -0em as 0
        "letter-spacing" => {
            em(raw).filter(|v| (MIN_SPACING_EM..=MAX_SPACING_EM).contains(v)).map(|v| Value::Number(v + 0.0))
        }
        "stroke" => stroke(raw).map(Value::OfBorder),
        "text-shadow" => shadow(raw).map(Value::OfShadow),
        "font-han" | "font-latin" => pat::font(raw).then(|| Value::Word(raw.into())),
        "space-content" => match raw {
            "ime-name" => Some(Shown::ImeName),
            "none" => Some(Shown::None),
            _ => shown(raw),
        }
        .map(Value::OfShown),
        _ => {
            let action = property.strip_prefix(RETURN_ICON)?;
            if RETURN_ACTIONS.contains(&action) { shown(raw).map(Value::OfShown) } else { None }
        }
    }
}

/// `icon\(([a-z0-9]+(-[a-z0-9]+)*)\)` → the name.
pub fn icon_shown(raw: &str) -> Option<&str> {
    let n = raw.strip_prefix("icon(")?.strip_suffix(')')?;
    pat::kebab(n).then_some(n)
}

fn shown(raw: &str) -> Option<Shown> {
    if let Some(n) = icon_shown(raw) {
        return Some(Shown::Icon(n.into()));
    }
    let t = raw.strip_prefix("text(")?.strip_suffix(')')?;
    let n = t.chars().count();
    ((1..=32).contains(&n) && !t.contains(['(', ')']) && t.chars().all(pat::dot)).then(|| Shown::Text(t.into()))
}

pub fn stroke(raw: &str) -> Option<Border> {
    let (w, c) = raw.split_once(' ')?;
    let width = dp(w, MAX_BORDER_DP, false)?;
    Some(Border { width, color: Some(ColorExpr::parse(c)?) })
}

/// Kotlin `Values.dp`.
pub fn dp(raw: &str, max: f64, signed: bool) -> Option<f64> {
    if !pat::len(raw) {
        return None;
    }
    // -0dp as 0: written back as 0, it reads as the same value
    let v = (if raw == "0" { 0.0 } else { raw.strip_suffix("dp")?.parse::<f64>().ok()? }) + 0.0;
    ((signed || v >= 0.0) && v >= -max && v <= max).then_some(v)
}

pub fn dp24(raw: &str) -> Option<f64> {
    dp(raw, MAX_LENGTH_DP, false)
}

pub fn percent(raw: &str) -> Option<f64> {
    pat::percent(raw).then(|| raw[..raw.len() - 1].parse().ok()).flatten()
}

/// Kotlin `Values.fill`.
pub fn fill(raw: &str) -> Option<Fill> {
    if let Some(c) = ColorExpr::parse(raw) {
        return Some(Fill::Solid(c));
    }
    if let Some(body) = raw.strip_prefix("image(").and_then(|b| b.strip_suffix(')')) {
        if let Some(m) = image(body) {
            return m;
        }
    }
    if let Some(m) = picture(raw) {
        return m;
    }
    if let Some(body) = raw.strip_prefix("linear(").and_then(|b| b.strip_suffix(')'))
        && let Some((a, rest)) = body.split_once("deg")
    {
        let a_ok = {
            let b = a.strip_prefix('-').unwrap_or(a);
            pat::decimal_upto(b, 3)
        };
        if let Some(stops_raw) = pat::comma_rest(rest).filter(|_| a_ok) {
            let parts = split_top(stops_raw)?;
            let mut stops = Vec::new();
            for stop in &parts {
                let t = trim(stop);
                let (c, p) = match t.rfind(' ') {
                    Some(i) => (&t[..i], &t[i + 1..]),
                    None => (t, t),
                };
                let color = ColorExpr::parse(c)?;
                let at = percent(p).filter(|&v| v <= MAX_PERCENT)?;
                stops.push((color, at));
            }
            return (MIN_STOPS..=MAX_STOPS)
                .contains(&stops.len())
                .then(|| Fill::Linear { angle: a.parse().unwrap_or(0.0), stops });
        }
    }
    None
}

/// The IMAGE pattern on what is inside `image(…)`: None where it does not match, Some(None) where it does and the fill
/// is refused.
fn image(body: &str) -> Option<Option<Fill>> {
    let (file, rest) = body.split_once(',')?;
    if file.is_empty() || file.contains(['(', ')']) {
        return None;
    }
    let rest = rest.strip_prefix(' ').unwrap_or(rest);
    let mut nums = Vec::new();
    let mut r = rest;
    for i in 0..4 {
        let end = r.find(|c: char| !c.is_ascii_digit()).unwrap_or(r.len());
        if !pat::digits(&r[..end], 1, 4) {
            return None;
        }
        nums.push(r[..end].parse::<i32>().ok()?);
        r = &r[end..];
        if i < 3 {
            r = r.strip_prefix(' ')?;
        }
    }
    // (?:, ?([1-8])x)?(?:, ?(.+))? as the regex tries them: the scale first, then all the rest a colour
    fn tail(r: &str) -> Option<&str> {
        if r.is_empty() { Some("") } else { pat::comma_rest(r) }
    }

    let with_scale = pat::comma_space(r).and_then(|s| {
        let b = s.as_bytes();
        (b.len() >= 2 && (b'1'..=b'8').contains(&b[0]) && b[1] == b'x')
            .then(|| (&s[..1], &s[2..]))
            .and_then(|(d, t)| tail(t).map(|o| (d, o)))
    });
    let (scale, over) = match with_scale {
        Some((d, o)) => (d, o),
        None => ("", tail(r)?),
    };
    let fallback = if over.is_empty() {
        None
    } else {
        match ColorExpr::parse(trim(over)) {
            Some(c) => Some(c),
            None => return Some(None),
        }
    };
    let file = trim(file);
    if !pat::theme_file(file) {
        return Some(None);
    }
    let px = if scale.is_empty() { 1 } else { scale.parse().unwrap_or(1) };
    Some(Some(Fill::Image { file: file.into(), insets: nums, px_per_dp: px, fallback }))
}

/// The PICTURE pattern: None where it does not match.
fn picture(raw: &str) -> Option<Option<Fill>> {
    let rest = raw.strip_prefix("picture")?;
    if rest.is_empty() {
        return Some(Some(Fill::Picture { blur_dp: None, brightness: None, over: None }));
    }
    let body = rest.strip_prefix('(')?.strip_suffix(')')?;
    let (b, r) = body.split_once("dp")?;
    if !pat::decimal_upto(b, 2) {
        return None;
    }
    let r = pat::comma_space(r)?;
    let pct_end = r.find('%')?;
    let p = &r[..pct_end];
    if !pat::decimal_upto(p, 3) {
        return None;
    }
    let after = &r[pct_end + 1..];
    let over_raw = if after.is_empty() { "" } else { pat::comma_rest(after)? };
    let blur: f64 = b.parse().ok()?;
    let bright: f64 = p.parse().ok()?;
    if blur > MAX_BLUR_DP || bright > MAX_PERCENT {
        return Some(None);
    }
    let over = if over_raw.is_empty() {
        None
    } else {
        match ColorExpr::parse(trim(over_raw)) {
            Some(c) => Some(c),
            None => return Some(None),
        }
    };
    Some(Some(Fill::Picture { blur_dp: Some(blur), brightness: Some(bright), over }))
}

pub fn radius(raw: &str) -> Option<Radius> {
    let parts: Vec<&str> = raw.split(' ').collect();
    if parts.len() == 1 && parts[0] == "50%" {
        return Some(Radius { corners: [0.0; 4], half: true });
    }
    if parts.len() != 1 && parts.len() != 4 {
        return None;
    }
    let mut d = Vec::new();
    for p in parts {
        d.push(dp24(p)?);
    }
    let corners = if d.len() == 1 { [d[0]; 4] } else { [d[0], d[1], d[2], d[3]] };
    Some(Radius { corners, half: false })
}

pub fn inset(raw: &str) -> Option<Inset> {
    let mut v = Vec::new();
    for p in raw.split(' ') {
        v.push(dp24(p)?);
    }
    match v.len() {
        1 => Some(Inset { top: v[0], right: v[0], bottom: v[0], left: v[0] }),
        2 => Some(Inset { top: v[0], right: v[1], bottom: v[0], left: v[1] }),
        4 => Some(Inset { top: v[0], right: v[1], bottom: v[2], left: v[3] }),
        _ => None,
    }
}

pub fn shadow(raw: &str) -> Option<Shadow> {
    if raw == "none" {
        return Some(Shadow::NONE);
    }
    let p: Vec<&str> = raw.splitn(4, ' ').collect();
    if p.len() != 4 {
        return None;
    }
    let dx = dp(p[0], MAX_OFFSET_DP, true)?;
    let dy = dp(p[1], MAX_OFFSET_DP, true)?;
    let blur = dp(p[2], MAX_OFFSET_DP, false)?;
    Some(Shadow { dx, dy, blur, color: Some(ColorExpr::parse(p[3])?) })
}

pub fn border(raw: &str) -> Option<Border> {
    if raw == "none" {
        return Some(Border::NONE);
    }
    let (w, c) = raw.split_once(' ')?;
    let width = dp(w, MAX_BORDER_DP, false)?;
    Some(Border { width, color: Some(ColorExpr::parse(c)?) })
}
