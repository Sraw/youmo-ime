//! Kotlin `Faces` and `FaceGeometry`: a key's face, cap, shadow and border line, by its look.
use crate::layout::model::Face;

use crate::shape::{PathOp, Rect, Shape, coerce_in, kmax, kmin};
use crate::theme::cascade::KeyLook;
use crate::theme::shape_path::{ShapePath, TOLERANCE};
use crate::theme::values::Radius;

pub struct FaceGeometry {
    pub face: Option<Shape>,
    pub shadow: Option<Shape>,
    pub border: f64,
    pub pressed: Shape,
    pub content: Rect,
    pub line: Option<Shape>,
    pub depth: Option<Shape>,
}

pub const SPACE_MIN_HEIGHT_DP: f64 = 26.0;
pub const SPACE_H_INSET_DP: f64 = 10.0;
pub const SPACE_MAX_V_INSET_DP: f64 = 16.0;
pub const ENTER_MAX_DP: f64 = 35.0;

pub fn of(cell: &Rect, look: &KeyLook<'_>, face: Face, margin: bool, flat: bool, density: f64) -> FaceGeometry {
    let inset = look.inset();
    let k = if margin { density } else { 0.0 };
    let inner = cell.inset(inset.left * k, inset.top * k, inset.right * k, inset.bottom * k);
    let plain = face == Face::Default && flat;
    let shape = if plain { "rect" } else { look.shape() };
    let path = look.path().filter(|_| !plain);
    let capped = face != Face::None && (path.is_some() || !["bar", "circle"].contains(&shape));
    let depth = if capped { kmin(look.depth() * density, kmax(0.0, inner.height() / 2.0)) } else { 0.0 };
    let top = inner.inset(0.0, 0.0, 0.0, depth);
    let face_shape = match path.filter(|_| top.has_size()) {
        Some(p) => p.flatten(top, TOLERANCE),
        None => rect(shape, cell, &top, look, density),
    };
    let drawn = Some(face_shape.clone()).filter(|s| face != Face::None && s.bounds().has_size());
    let cap = drawn.as_ref().filter(|_| depth > 0.0).map(|d| d.moved(0.0, depth));
    let shadow =
        drawn.as_ref().and_then(|d| shadow(&cap.as_ref().map_or(d.clone(), |c| outline(d, c)), look, cell, density));
    let border = if drawn.is_none() { 0.0 } else { look.border().width * density };
    let line = drawn.as_ref().filter(|_| border > 0.0).map(|d| line(d, border, path, &top));
    FaceGeometry { face: drawn, shadow, border, pressed: face_shape, content: top, line, depth: cap }
}

fn rect(shape: &str, cell: &Rect, top: &Rect, look: &KeyLook<'_>, density: f64) -> Shape {
    match shape {
        "bar" => {
            let h = SPACE_H_INSET_DP * density;
            let v = if cell.height() < SPACE_MIN_HEIGHT_DP * density {
                0.0
            } else {
                kmin((cell.height() - SPACE_MIN_HEIGHT_DP * density) / 2.0, SPACE_MAX_V_INSET_DP * density)
            };
            let bar = cell.inset(h, v, h, v);
            Shape::Rect(bar, radii(&look.radius(), &bar, density))
        }
        "circle" => {
            let size = kmin(kmin(cell.width(), cell.height()), ENTER_MAX_DP * density);
            let left = cell.left + (cell.width() - size) / 2.0;
            let y = cell.top + (cell.height() - size) / 2.0;
            Shape::Rect(Rect::new(left, y, left + size, y + size), [size / 2.0; 4])
        }
        _ => Shape::Rect(*top, radii(&look.radius(), top, density)),
    }
}

fn shadow(whole: &Shape, look: &KeyLook<'_>, cell: &Rect, density: f64) -> Option<Shape> {
    let s = look.shadow();
    if s.dx == 0.0 && s.dy == 0.0 && s.blur == 0.0 {
        return None;
    }
    s.color.as_ref()?;
    Some(match whole {
        Shape::Rect(b, r) => Shape::Rect(b.union(&b.moved(s.dx * density, s.dy * density)).intersect(cell), *r),
        Shape::Path(_) => within(&whole.moved(s.dx * density, s.dy * density), cell),
    })
}

pub fn line(face: &Shape, width: f64, path: Option<&ShapePath>, bx: &Rect) -> Shape {
    let w = width / 2.0;
    match (face, path) {
        (Shape::Rect(b, r), _) => Shape::Rect(b.inset(w, w, w, w), r.map(|c| kmax(0.0, c - w))),
        (_, Some(p)) => p.flatten(bx.inset(w, w, w, w), TOLERANCE),
        _ => face.clone(),
    }
}

fn outline(face: &Shape, cap: &Shape) -> Shape {
    match face {
        Shape::Rect(b, r) => Shape::Rect(b.union(&cap.bounds()), *r),
        Shape::Path(_) => cap.clone(),
    }
}

fn within(p: &Shape, b: &Rect) -> Shape {
    let Shape::Path(ops) = p else { return p.clone() };
    Shape::Path(
        ops.iter()
            .map(|o| match o {
                PathOp::MoveTo(x, y) => PathOp::MoveTo(coerce_in(*x, b.left, b.right), coerce_in(*y, b.top, b.bottom)),
                PathOp::LineTo(x, y) => PathOp::LineTo(coerce_in(*x, b.left, b.right), coerce_in(*y, b.top, b.bottom)),
                PathOp::Close => PathOp::Close,
            })
            .collect(),
    )
}

pub fn radii(r: &Radius, b: &Rect, density: f64) -> [f64; 4] {
    let max = kmax(0.0, kmin(b.width(), b.height()) / 2.0);
    if r.half { [max; 4] } else { r.corners.map(|c| coerce_in(c * density, 0.0, max)) }
}
