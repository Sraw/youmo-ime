//! Kotlin `Shape.kt`: boxes, points and the two shapes a key can have.

/// Kotlin `Box`, px.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Rect {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Kotlin's name for it; `Box` is taken in Rust.
pub type Bx = Rect;

impl Rect {
    pub const fn new(left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self { left, top, right, bottom }
    }
    pub fn width(&self) -> f64 {
        self.right - self.left
    }
    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
    pub fn center_x(&self) -> f64 {
        (self.left + self.right) / 2.0
    }
    pub fn center_y(&self) -> f64 {
        (self.top + self.bottom) / 2.0
    }
    pub fn has_size(&self) -> bool {
        self.width() > 0.0 && self.height() > 0.0
    }
    pub fn inset(&self, left: f64, top: f64, right: f64, bottom: f64) -> Self {
        Self::new(self.left + left, self.top + top, self.right - right, self.bottom - bottom)
    }
    pub fn moved(&self, dx: f64, dy: f64) -> Self {
        Self::new(self.left + dx, self.top + dy, self.right + dx, self.bottom + dy)
    }
    pub fn union(&self, o: &Rect) -> Self {
        Self::new(
            kmin(self.left, o.left),
            kmin(self.top, o.top),
            kmax(self.right, o.right),
            kmax(self.bottom, o.bottom),
        )
    }
    pub fn intersect(&self, o: &Rect) -> Self {
        Self::new(
            kmax(self.left, o.left),
            kmax(self.top, o.top),
            kmin(self.right, o.right),
            kmin(self.bottom, o.bottom),
        )
    }
    /// Its left and top edges in, its right and bottom out.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

/// `kotlin.math.min` on doubles (NaN wins, -0.0 below 0.0), as `Math.min`.
pub fn kmin(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_negative() { a } else { b }
    } else if a < b {
        a
    } else {
        b
    }
}

/// `kotlin.math.max` on doubles.
pub fn kmax(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == b {
        if a.is_sign_positive() { a } else { b }
    } else if a > b {
        a
    } else {
        b
    }
}

/// `Double.coerceIn(lo, hi)`; an empty range panics as Kotlin throws (caught at the entry, `parsed::safely`).
pub fn coerce_in(v: f64, lo: f64, hi: f64) -> f64 {
    if lo > hi {
        panic!("Cannot coerce value to an empty range: maximum {hi} is less than minimum {lo}.");
    }
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// Kotlin `Point`.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// Kotlin `Shape.Path.Op`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathOp {
    MoveTo(f64, f64),
    LineTo(f64, f64),
    Close,
}

/// Kotlin `Shape`.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A rounded rectangle; radii top left, top right, bottom right, bottom left.
    Rect(Rect, [f64; 4]),
    Path(Vec<PathOp>),
}

pub const NO_RADII: [f64; 4] = [0.0; 4];

impl Shape {
    pub fn rect(b: Rect) -> Self {
        Shape::Rect(b, NO_RADII)
    }

    pub fn bounds(&self) -> Rect {
        match self {
            Shape::Rect(b, _) => *b,
            Shape::Path(_) => {
                let pts: Vec<Point> = self.points().into_iter().flatten().collect();
                if pts.is_empty() {
                    return Rect::default();
                }
                let f = |g: fn(&Point) -> f64, m: fn(f64, f64) -> f64| pts.iter().map(g).reduce(m).unwrap_or(0.0);
                // minOf/maxOf: Math.min/max over the list
                Rect::new(f(|p| p.x, kmin), f(|p| p.y, kmin), f(|p| p.x, kmax), f(|p| p.y, kmax))
            }
        }
    }

    pub fn moved(&self, dx: f64, dy: f64) -> Shape {
        match self {
            Shape::Rect(b, r) => Shape::Rect(b.moved(dx, dy), *r),
            Shape::Path(ops) => Shape::Path(
                ops.iter()
                    .map(|o| match *o {
                        PathOp::MoveTo(x, y) => PathOp::MoveTo(x + dx, y + dy),
                        PathOp::LineTo(x, y) => PathOp::LineTo(x + dx, y + dy),
                        PathOp::Close => PathOp::Close,
                    })
                    .collect(),
            ),
        }
    }

    fn points(&self) -> Vec<Vec<Point>> {
        let Shape::Path(ops) = self else { return Vec::new() };
        let mut out = Vec::new();
        let mut cur: Vec<Point> = Vec::new();
        for op in ops {
            match *op {
                PathOp::MoveTo(x, y) => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                    cur = vec![Point { x, y }];
                }
                PathOp::LineTo(x, y) => cur.push(Point { x, y }),
                PathOp::Close => {
                    if !cur.is_empty() {
                        out.push(std::mem::take(&mut cur));
                    }
                }
            }
        }
        if !cur.is_empty() {
            out.push(cur);
        }
        out
    }

    /// The hit test: a rectangle's corners, a path's even-odd ray cast.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        match self {
            Shape::Rect(b, r) => {
                if !b.contains(x, y) {
                    return false;
                }
                if r.iter().all(|&v| v <= 0.0) {
                    return true;
                }
                // in a corner's square but outside its circle: out
                let corners = [
                    (b.left + r[0], b.top + r[0], r[0]),
                    (b.right - r[1], b.top + r[1], r[1]),
                    (b.right - r[2], b.bottom - r[2], r[2]),
                    (b.left + r[3], b.bottom - r[3], r[3]),
                ];
                !corners.iter().enumerate().any(|(i, &(cx, cy, r))| {
                    let in_corner =
                        (if i == 0 || i == 3 { x < cx } else { x > cx }) && (if i < 2 { y < cy } else { y > cy });
                    in_corner && (x - cx) * (x - cx) + (y - cy) * (y - cy) > r * r
                })
            }
            Shape::Path(_) => {
                let mut inside = false;
                for poly in self.points() {
                    for i in 0..poly.len() {
                        let a = poly[i];
                        let b = poly[(i + 1) % poly.len()];
                        if (a.y > y) != (b.y > y) && x < (b.x - a.x) * (y - a.y) / (b.y - a.y) + a.x {
                            inside = !inside;
                        }
                    }
                }
                inside
            }
        }
    }
}
