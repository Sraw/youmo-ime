//! Kotlin `ShapePath.kt`: `shape="path(…)"`, SVG's path data in 0–1 of the box, flattened to straight edges.
use crate::shape::{PathOp, Point, Rect, Shape, coerce_in, kmax};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Segment {
    Move(f64, f64),
    Line(f64, f64),
    Quad(f64, f64, f64, f64),
    Cubic(f64, f64, f64, f64, f64, f64),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ShapePath {
    pub segments: Vec<Segment>,
}

pub const TOLERANCE: f64 = 0.5;
pub const MAX_POINTS: usize = 256;
pub const MAX_LENGTH: usize = 8192;
pub const MAX_FLAT_POINTS: usize = 1024;
const COARSER: f64 = 4.0;
const MAX_STEPS: i32 = 256;
const CUBIC_BEND: f64 = 6.0;
const CHORD: f64 = 8.0;
const SLACK: f64 = 1e-9;
const GRID: f64 = 1e6;
pub const SPACES: &str = " ,\t\n\r";
const COMMANDS: &str = "MmLlHhVvCcQqZz";
const HALF_PI: f64 = PI / 2.0;
const UNIT_TOLERANCE: f64 = 1e-3;

fn steps(bend: f64, tolerance: f64) -> i32 {
    ((bend / (CHORD * tolerance)).sqrt().ceil() as i32).clamp(1, MAX_STEPS)
}

impl ShapePath {
    /// Where so many curves would make more than [MAX_FLAT_POINTS], the whole path's tolerance coarser till they do not.
    pub fn flatten(&self, b: Rect, tolerance: f64) -> Shape {
        let mut t = tolerance;
        let mut p = self.outline(b, t);
        let count = |p: &Vec<PathOp>| p.iter().filter(|o| !matches!(o, PathOp::Close)).count();
        let mut n = count(&p);
        while n > MAX_FLAT_POINTS {
            let r = n as f64 / MAX_FLAT_POINTS as f64;
            t *= kmax(COARSER, r * r);
            p = self.outline(b, t);
            n = count(&p);
        }
        Shape::Path(p)
    }

    fn outline(&self, b: Rect, tolerance: f64) -> Vec<PathOp> {
        let x = |v: f64| b.left + v * b.width();
        let y = |v: f64| b.top + v * b.height();
        let mut ops = Vec::new();
        let (mut px, mut py, mut sx, mut sy) = (0.0, 0.0, 0.0, 0.0);
        let mut open = false;
        // a drawing segment after a Z goes on from the sub-path's start (SVG's)
        let from = |ops: &mut Vec<PathOp>, open: &mut bool, px: f64, py: f64| {
            if !*open {
                ops.push(PathOp::MoveTo(px, py));
                *open = true;
            }
        };
        for s in &self.segments {
            match *s {
                Segment::Move(mx, my) => {
                    px = x(mx);
                    py = y(my);
                    sx = px;
                    sy = py;
                    ops.push(PathOp::MoveTo(px, py));
                    open = true;
                }
                Segment::Line(lx, ly) => {
                    from(&mut ops, &mut open, px, py);
                    px = x(lx);
                    py = y(ly);
                    ops.push(PathOp::LineTo(px, py));
                }
                Segment::Quad(qcx, qcy, qx, qy) => {
                    from(&mut ops, &mut open, px, py);
                    let (cx, cy, ex, ey) = (x(qcx), y(qcy), x(qx), y(qy));
                    let n = steps(2.0 * (px - 2.0 * cx + ex).hypot(py - 2.0 * cy + ey), tolerance);
                    for i in 1..=n {
                        let t = i as f64 / n as f64;
                        let u = 1.0 - t;
                        ops.push(PathOp::LineTo(
                            u * u * px + 2.0 * u * t * cx + t * t * ex,
                            u * u * py + 2.0 * u * t * cy + t * t * ey,
                        ));
                    }
                    px = ex;
                    py = ey;
                }
                Segment::Cubic(a1, b1, a2, b2, a3, b3) => {
                    from(&mut ops, &mut open, px, py);
                    let (c1x, c1y, c2x, c2y, ex, ey) = (x(a1), y(b1), x(a2), y(b2), x(a3), y(b3));
                    let bend = kmax(
                        (px - 2.0 * c1x + c2x).hypot(py - 2.0 * c1y + c2y),
                        (c1x - 2.0 * c2x + ex).hypot(c1y - 2.0 * c2y + ey),
                    );
                    let n = steps(CUBIC_BEND * bend, tolerance);
                    for i in 1..=n {
                        let t = i as f64 / n as f64;
                        let u = 1.0 - t;
                        let a = u * u * u;
                        let bb = 3.0 * u * u * t;
                        let c = 3.0 * u * t * t;
                        let d = t * t * t;
                        ops.push(PathOp::LineTo(
                            a * px + bb * c1x + c * c2x + d * ex,
                            a * py + bb * c1y + c * c2y + d * ey,
                        ));
                    }
                    px = ex;
                    py = ey;
                }
                Segment::Close => {
                    if open {
                        ops.push(PathOp::Close);
                    }
                    open = false;
                    px = sx;
                    py = sy;
                }
            }
        }
        ops
    }

    /// `M0 0 L1 1 Z` is refused; a line there and back off it encloses nothing yet passes, as a bowtie must.
    pub fn parse(data: &str) -> Option<ShapePath> {
        if crate::kt::len16(data) > MAX_LENGTH {
            return None;
        }
        let p = Reader::new(tokens(data)?).read()?;
        p.encloses().then_some(p)
    }

    // not the signed (shoelace) area, which is nought for a bowtie or a figure of eight that fill as much as any
    fn encloses(&self) -> bool {
        let mut polygons: Vec<Vec<Point>> = Vec::new();
        for op in self.outline(Rect::new(0.0, 0.0, 1.0, 1.0), UNIT_TOLERANCE) {
            match op {
                PathOp::MoveTo(x, y) => polygons.push(vec![Point { x, y }]),
                PathOp::LineTo(x, y) => {
                    if let Some(l) = polygons.last_mut() {
                        l.push(Point { x, y });
                    }
                }
                PathOp::Close => {}
            }
        }
        polygons.iter().any(|p| {
            let o = p[0];
            let mut sum = 0.0;
            for i in 1..p.len().saturating_sub(1) {
                sum += ((p[i].x - o.x) * (p[i + 1].y - o.y) - (p[i + 1].x - o.x) * (p[i].y - o.y)).abs();
            }
            sum / 2.0 > SLACK
        })
    }
}

#[derive(Clone, Copy, Debug)]
enum Token {
    Cmd(char),
    Num(f64),
}

struct Reader {
    tokens: Vec<Token>,
    out: Vec<Segment>,
    i: usize,
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
    points: usize,
}

impl Reader {
    fn new(tokens: Vec<Token>) -> Self {
        Reader { tokens, out: Vec::new(), i: 0, x: 0.0, y: 0.0, sx: 0.0, sy: 0.0, points: 0 }
    }

    fn read(mut self) -> Option<ShapePath> {
        let mut cmd: Option<char> = None;
        while self.i < self.tokens.len() {
            match self.tokens[self.i] {
                Token::Cmd(c) => {
                    cmd = Some(c);
                    self.i += 1;
                }
                // numbers with no command to take them; a Z takes none
                Token::Num(_) if matches!(cmd, None | Some('Z') | Some('z')) => return None,
                Token::Num(_) => {}
            }
            let c = cmd?;
            if self.out.is_empty() && c != 'M' && c != 'm' {
                return None;
            }
            let s = self.segment(c)?;
            self.add(s);
            if self.points > MAX_POINTS {
                return None;
            }
            // more pairs after a move are lines (SVG's)
            cmd = Some(match c {
                'M' => 'L',
                'm' => 'l',
                _ => c,
            });
        }
        Some(ShapePath { segments: self.out })
    }

    fn segment(&mut self, c: char) -> Option<Segment> {
        let lower = c.is_ascii_lowercase();
        let ox = if lower { self.x } else { 0.0 };
        let oy = if lower { self.y } else { 0.0 };
        match c.to_ascii_uppercase() {
            'M' => self.pair(ox, oy).map(|(a, b)| Segment::Move(a, b)),
            'L' => self.pair(ox, oy).map(|(a, b)| Segment::Line(a, b)),
            'H' => self.coord(ox).map(|v| Segment::Line(v, self.y)),
            'V' => self.coord(oy).map(|v| Segment::Line(self.x, v)),
            'Q' => {
                let (cx, cy) = self.pair(ox, oy)?;
                self.pair(ox, oy).map(|(a, b)| Segment::Quad(cx, cy, a, b))
            }
            'C' => {
                let (c1x, c1y) = self.pair(ox, oy)?;
                let (c2x, c2y) = self.pair(ox, oy)?;
                self.pair(ox, oy).map(|(a, b)| Segment::Cubic(c1x, c1y, c2x, c2y, a, b))
            }
            'Z' => Some(Segment::Close),
            _ => None,
        }
    }

    fn add(&mut self, s: Segment) {
        if s == Segment::Close && self.out.last() == Some(&Segment::Close) {
            return;
        }
        self.out.push(s);
        match s {
            Segment::Move(x, y) => {
                self.sx = x;
                self.sy = y;
                self.move_to(x, y, 1);
            }
            Segment::Line(x, y) => self.move_to(x, y, 1),
            Segment::Quad(_, _, x, y) => self.move_to(x, y, 2),
            Segment::Cubic(_, _, _, _, x, y) => self.move_to(x, y, 3),
            Segment::Close => {
                self.x = self.sx;
                self.y = self.sy;
            }
        }
    }

    fn move_to(&mut self, x: f64, y: f64, written: usize) {
        self.x = x;
        self.y = y;
        self.points += written;
    }

    fn coord(&mut self, o: f64) -> Option<f64> {
        let Some(Token::Num(v)) = self.tokens.get(self.i).copied() else { return None };
        self.i += 1;
        let s = o + v;
        (-SLACK..=1.0 + SLACK).contains(&s).then(|| (coerce_in(s, 0.0, 1.0) * GRID).round_ties_even() / GRID + 0.0)
    }

    fn pair(&mut self, ox: f64, oy: f64) -> Option<(f64, f64)> {
        let a = self.coord(ox)?;
        self.coord(oy).map(|b| (a, b))
    }
}

fn tokens(s: &str) -> Option<Vec<Token>> {
    let b: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let ch = b[i];
        if SPACES.contains(ch) {
            i += 1;
        } else if COMMANDS.contains(ch) {
            out.push(Token::Cmd(ch));
            i += 1;
        } else {
            let end = number(&b, i)?;
            let t: String = b[i..end].iter().collect();
            out.push(Token::Num(kotlin_double(&t)?));
            i = end;
        }
    }
    Some(out)
}

/// `String.toDoubleOrNull()` on what [number] took: a plain parse, as [number] takes only forms both languages read alike
/// ("1.", ".5e3" included).
pub(crate) fn kotlin_double(t: &str) -> Option<f64> {
    t.parse::<f64>().ok()
}

// a second point starts the next number, SVG's "0.5.5"
pub(crate) fn number(s: &[char], start: usize) -> Option<usize> {
    let mut i = start;
    if s[i] == '-' || s[i] == '+' {
        i += 1;
    }
    let digits = |i: &mut usize| {
        let from = *i;
        while *i < s.len() && s[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - from
    };
    let mut n = digits(&mut i);
    if i < s.len() && s[i] == '.' {
        i += 1;
        n += digits(&mut i);
    }
    if n == 0 {
        return None;
    }
    // an exponent, as SVG tools write (5e-7); an 'e' with no digits after it is not one
    if i < s.len() && (s[i] == 'e' || s[i] == 'E') {
        let mantissa = i;
        i += 1;
        if i < s.len() && (s[i] == '-' || s[i] == '+') {
            i += 1;
        }
        if digits(&mut i) == 0 {
            i = mantissa;
        }
    }
    Some(i)
}

/// Kotlin `ShapePath.roundedOutline`.
pub fn rounded_outline(b: Rect, radii: &[f64; 4], tail: Option<(f64, f64)>, tolerance: f64) -> Shape {
    let mut ops = Vec::new();
    let [tl, tr, br, bl] = *radii;
    ops.push(PathOp::MoveTo(b.left + tl, b.top));
    ops.push(PathOp::LineTo(b.right - tr, b.top));
    arc(&mut ops, b.right - tr, b.top + tr, tr, -HALF_PI, tolerance);
    ops.push(PathOp::LineTo(b.right, b.bottom - br));
    arc(&mut ops, b.right - br, b.bottom - br, br, 0.0, tolerance);
    if let Some((half, height)) = tail {
        let cx = b.center_x();
        ops.push(PathOp::LineTo(cx + half, b.bottom));
        ops.push(PathOp::LineTo(cx, b.bottom + height));
        ops.push(PathOp::LineTo(cx - half, b.bottom));
    }
    ops.push(PathOp::LineTo(b.left + bl, b.bottom));
    arc(&mut ops, b.left + bl, b.bottom - bl, bl, HALF_PI, tolerance);
    ops.push(PathOp::LineTo(b.left, b.top + tl));
    arc(&mut ops, b.left + tl, b.top + tl, tl, PI, tolerance);
    ops.push(PathOp::Close);
    Shape::Path(ops)
}

fn arc(ops: &mut Vec<PathOp>, cx: f64, cy: f64, r: f64, from: f64, tolerance: f64) {
    if r <= 0.0 {
        return;
    }
    let step = if r <= tolerance { HALF_PI } else { 2.0 * (1.0 - tolerance / r).acos() };
    let n = ((HALF_PI / step).ceil() as i32).clamp(1, MAX_STEPS);
    for i in 1..=n {
        let a = from + HALF_PI * i as f64 / n as f64;
        ops.push(PathOp::LineTo(cx + r * a.cos(), cy + r * a.sin()));
    }
}

/// Kotlin `ShapePath.distance`: from a point to a segment.
pub fn distance(px: f64, py: f64, ax: f64, ay: f64, bx: f64, by: f64) -> f64 {
    let dx = bx - ax;
    let dy = by - ay;
    let len = dx * dx + dy * dy;
    let t = if len == 0.0 { 0.0 } else { coerce_in(((px - ax) * dx + (py - ay) * dy) / len, 0.0, 1.0) };
    (px - (ax + t * dx)).hypot(py - (ay + t * dy))
}
