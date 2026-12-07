//! Kotlin `SvgSubset`: the SVG a theme's `<icon>` may be, filled paths and nothing else; anything that reaches outside
//! the file, runs, or that a painter would have to grow for is refused.
use crate::parsed::{Parsed, Problem};
use crate::shape::Rect;
use crate::theme::colors::Argb;
use crate::theme::icon_path::{self, Read};
use crate::theme::shape_path::Segment;
use crate::xml::{self, XmlElement};

pub const MAX_PATHS: usize = 256;
pub const MAX_NUMBERS: i32 = icon_path::MAX_NUMBERS;
pub const MAX_NUMBER: f64 = 1e6;
pub const MIN_SIDE: f64 = 1e-3;
pub const NOTHING_DRAWN: &str = "nothing to draw: every path is filled none, of no opacity, or moves only";
const SHARED: [&str; 5] = ["fill", "fill-rule", "fill-opacity", "opacity", "id"];
const NAMESPACE: &str = "http://www.w3.org/2000/svg";
const DEFAULT_SIDE: f64 = 24.0;
const SHOWN: usize = 32;

#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    pub width: f64,
    pub height: f64,
    pub paths: Vec<Path>,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub scale: f64,
    pub dx: f64,
    pub dy: f64,
}

impl Icon {
    pub fn fit(&self, b: &Rect) -> Fit {
        let scale = crate::shape::kmin(b.width() / self.width, b.height() / self.height);
        Fit {
            scale,
            dx: b.left + (b.width() - self.width * scale) / 2.0 - self.x * scale,
            dy: b.top + (b.height() - self.height * scale) / 2.0 - self.y * scale,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    pub segments: Vec<Segment>,
    pub even_odd: bool,
    pub alpha: f64,
    pub color: Option<Argb>,
}

fn allowed(name: &str) -> Option<Vec<&'static str>> {
    let mut a = SHARED.to_vec();
    match name {
        "svg" => a.extend(["xmlns", "version", "width", "height", "viewBox"]),
        "g" => {}
        "path" => a.push("d"),
        _ => return None,
    }
    Some(a)
}

/// The regex `[+-]?(?:[0-9]+\.?[0-9]*|\.[0-9]+)(?:[eE][+-]?[0-9]+)?`, whole.
fn is_number(s: &str) -> bool {
    let b = s.as_bytes();
    let mut i = 0;
    if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let from = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - from
    };
    if digits(&mut i) > 0 {
        if i < b.len() && b[i] == b'.' {
            i += 1;
            digits(&mut i);
        }
    } else if i < b.len() && b[i] == b'.' {
        i += 1;
        if digits(&mut i) == 0 {
            return false;
        }
    } else {
        return false;
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

fn is_color(s: &str) -> bool {
    s.strip_prefix('#').is_some_and(|h| [3, 4, 6, 8].contains(&h.len()) && h.bytes().all(|c| c.is_ascii_hexdigit()))
}

fn finite(v: &str) -> bool {
    is_number(v) && v.parse::<f64>().is_ok_and(|x| x.abs() <= MAX_NUMBER)
}

fn split_box(v: &str) -> Vec<&str> {
    let sep = |c: char| c == ',' || c == ' ' || ('\t'..='\r').contains(&c);
    v.trim_matches(crate::kt::is_whitespace).split(sep).filter(|s| !s.is_empty()).collect()
}

fn view_box(v: &str) -> bool {
    let v = split_box(v);
    v.len() == 4
        && v.iter().all(|x| finite(x))
        && v[2].parse::<f64>().unwrap_or(0.0) >= MIN_SIDE
        && v[3].parse::<f64>().unwrap_or(0.0) >= MIN_SIDE
}

fn attribute(name: &str, value: &str) -> Option<String> {
    let unless = |m: String, ok: bool| (!ok).then_some(m);
    match name {
        "fill" => unless(
            "a #hex colour, none or currentColor".into(),
            value == "none" || value == "currentColor" || is_color(value),
        ),
        "fill-rule" => unless("nonzero or evenodd".into(), value == "nonzero" || value == "evenodd"),
        "fill-opacity" | "opacity" => {
            unless("a number 0–1".into(), finite(value) && (0.0..=1.0).contains(&value.parse::<f64>().unwrap_or(-1.0)))
        }
        "width" | "height" => {
            let v = value.strip_suffix("px").unwrap_or(value);
            unless(
                format!("a number {} or over", icon_path::java_double(MIN_SIDE)),
                is_number(v) && finite(v) && v.parse::<f64>().unwrap_or(0.0) >= MIN_SIDE,
            )
        }
        "viewBox" => unless("four numbers, the last two over 0".into(), view_box(value)),
        "xmlns" => unless(format!("must be {NAMESPACE}"), value == NAMESPACE),
        _ => None,
    }
}

pub fn css_color(hex: &str) -> Argb {
    let h = hex.strip_prefix('#').unwrap_or(hex);
    let full: String = if h.len() <= 4 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
    let ch = |k: usize| i32::from_str_radix(&full[2 * k..2 * k + 2], 16).unwrap_or(0);
    Argb::of(if full.len() == 8 { ch(3) } else { 255 }, ch(0), ch(1), ch(2))
}

pub fn check(source: &str) -> Vec<Problem> {
    match read(source) {
        Parsed::Failed(p) => p,
        Parsed::Ok { .. } => Vec::new(),
    }
}

#[derive(Default)]
struct Count {
    paths: usize,
    numbers: i32,
    too_many: bool,
    // each <path>'s segments, in the order a walk meets them
    segments: Vec<Vec<Segment>>,
}

fn element(el: &XmlElement, p: &mut Vec<Problem>, count: &mut Count) {
    let Some(ok) = allowed(&el.name) else {
        p.push(Problem::new(el.line, format!("<{}> is not allowed in an icon (only <svg>, <g> and <path>)", el.name)));
        return;
    };
    if !el.text.chars().all(crate::kt::is_whitespace) {
        p.push(Problem::new(el.line, format!("text is not allowed in <{}>", el.name)));
    }
    for (name, value) in &el.attributes {
        if !ok.contains(&name.as_str()) {
            p.push(Problem::new(el.line, format!("{name}= is not allowed on <{}>", el.name)));
            continue;
        }
        if let Some(m) = attribute(name, value) {
            p.push(Problem::new(el.line, format!("{name}=\"{}\": {m}", value.chars().take(SHOWN).collect::<String>())));
        }
    }
    if el.name == "path" {
        count.paths += 1;
        match el.get("d") {
            None => p.push(Problem::new(el.line, "<path> needs d=")),
            Some(d) if !count.too_many => match icon_path::parse(d, MAX_NUMBERS - count.numbers) {
                Read::Ok { segments, numbers } => {
                    count.numbers += numbers;
                    count.segments.push(segments);
                }
                Read::Bad(m) => p.push(Problem::new(el.line, format!("d=: {m}"))),
                Read::TooMany => {
                    count.too_many = true;
                    count.numbers = MAX_NUMBERS + 1;
                }
            },
            Some(_) => {}
        }
    }
    for child in &el.children {
        if child.name == "svg" {
            p.push(Problem::new(child.line, "<svg> is not allowed in an icon's <svg>"));
        } else {
            element(child, p, count);
        }
    }
}

/// An icon file comes from anywhere: a bug of ours it finds is its problem too, never a panic (`parsed::safely`).
pub fn read(source: &str) -> Parsed<Icon> {
    crate::parsed::safely("the icon could not be read", 0, || icon(source))
}

fn icon(source: &str) -> Parsed<Icon> {
    let root = match xml::parse(source, false) {
        Parsed::Failed(p) => return Parsed::Failed(p),
        Parsed::Ok { value, .. } => value,
    };
    if root.name != "svg" {
        return Parsed::failed(root.line, format!("the root is <{}>, not <svg>", root.name));
    }
    let mut problems = Vec::new();
    let mut count = Count::default();
    element(&root, &mut problems, &mut count);
    if count.paths > MAX_PATHS {
        problems.push(Problem::new(0, format!("over {MAX_PATHS} paths")));
    }
    if count.numbers > MAX_NUMBERS {
        problems.push(Problem::new(0, format!("over {MAX_NUMBERS} numbers in the paths")));
    }
    if !problems.is_empty() {
        return Parsed::Failed(problems);
    }
    let bx: Option<Vec<f64>> =
        root.get("viewBox").map(|v| split_box(v).iter().map(|x| x.parse::<f64>().unwrap_or(0.0)).collect());
    let side = |n: &str| root.get(n).map(|v| v.strip_suffix("px").unwrap_or(v).parse::<f64>().unwrap_or(DEFAULT_SIDE));
    let w = bx.as_ref().map(|b| b[2]).or_else(|| side("width")).unwrap_or(DEFAULT_SIDE);
    let h = bx.as_ref().map(|b| b[3]).or_else(|| side("height")).unwrap_or(DEFAULT_SIDE);
    let mut paths = Vec::new();
    let mut next = 0;
    walk(&root, None, None, 1.0, 1.0, &count.segments, &mut next, &mut paths);
    if paths.is_empty() {
        return Parsed::failed(root.line, NOTHING_DRAWN);
    }
    Parsed::ok(Icon {
        width: w,
        height: h,
        paths,
        x: bx.as_ref().map_or(0.0, |b| b[0]),
        y: bx.as_ref().map_or(0.0, |b| b[1]),
    })
}

fn walk(
    el: &XmlElement,
    fill: Option<&str>,
    rule: Option<&str>,
    fill_opacity: f64,
    alpha: f64,
    segments: &[Vec<Segment>],
    next: &mut usize,
    paths: &mut Vec<Path>,
) {
    let f = el.get("fill").or(fill);
    let r = el.get("fill-rule").or(rule);
    let fo = el.get("fill-opacity").map_or(fill_opacity, |v| v.parse().unwrap_or(fill_opacity));
    let a = alpha * el.get("opacity").map_or(1.0, |v| v.parse().unwrap_or(1.0));
    if el.name == "path" {
        let s = &segments[*next];
        *next += 1;
        if f != Some("none") {
            let color = f.filter(|c| c.starts_with('#')).map(css_color);
            if a * fo * color.map_or(255.0, |c| c.alpha() as f64) > 0.0 && icon_path::draws(s) {
                paths.push(Path { segments: s.clone(), even_odd: r == Some("evenodd"), alpha: a * fo, color });
            }
        }
    }
    for c in &el.children {
        walk(c, f, r, fo, a, segments, next, paths);
    }
}
