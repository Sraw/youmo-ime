//! Kotlin `Pads`: the handwriting pad's ink and grid.
use crate::kt::OMap;
use crate::kt::{oget, round_int};
use crate::scene::{Ink, Op};
use crate::shape::{Rect, Shape, kmax, kmin};
use crate::theme::Theme;
use crate::theme::colors::Argb;
use crate::theme::values::Value;

pub const KIND: &str = "handwriting-pad";
pub const INK_DP: f64 = 3.5;
pub const GRID_LINE_DP: f64 = 1.0;

fn color_of(v: &OMap<String, Value>, name: &str, theme: &Theme) -> Option<Argb> {
    match oget(v, name) {
        Some(Value::OfColor(c)) => Some(theme.color(c)),
        _ => None,
    }
}

pub fn ink(v: &OMap<String, Value>, theme: &Theme, density: f64) -> Ink {
    let color = color_of(v, "ink-color", theme)
        .or_else(|| oget(&theme.colors, "keyText").copied())
        .unwrap_or(Argb::TRANSPARENT);
    let w = match oget(v, "ink-width") {
        Some(Value::Number(n)) => *n,
        _ => INK_DP,
    };
    Ink { color, width: w * density }
}

pub fn grid(v: &OMap<String, Value>, theme: &Theme, face: &Rect, density: f64) -> Vec<Op> {
    if !matches!(oget(v, "grid"), Some(Value::Flag(true))) || !face.has_size() {
        return Vec::new();
    }
    let Some(color) = color_of(v, "grid-color", theme).or_else(|| oget(&theme.colors, "divider").copied()) else {
        return Vec::new();
    };
    if color.transparent() {
        return Vec::new();
    }
    let w = kmax(1.0, round_int(GRID_LINE_DP * density) as f64);
    let side = face.height();
    let n = 1.max((face.width() / side).floor() as i32);
    let left = face.left + (face.width() - n as f64 * side) / 2.0;
    let right = left + n as f64 * side;
    let mut xs: Vec<f64> =
        (0..=n).map(|i| left + i as f64 * side).filter(|x| x - face.left >= w && face.right - x >= w).collect();
    xs.extend((0..n).map(|i| left + (i as f64 + 0.5) * side));
    xs.sort_by(|a, b| a.total_cmp(b));
    let line = |b: Rect| Op::Fill { shape: Shape::rect(b), color, less: None };
    let mut out: Vec<Op> = xs
        .iter()
        .map(|x| line(Rect::new((x - w / 2.0).floor(), face.top, (x - w / 2.0).floor() + w, face.bottom)))
        .collect();
    let y = (face.center_y() - w / 2.0).floor();
    out.push(line(Rect::new(kmax(face.left, left.floor()), y, kmin(face.right, right.floor()), y + w)));
    out
}
