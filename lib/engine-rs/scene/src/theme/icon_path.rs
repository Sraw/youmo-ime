//! Kotlin `IconPath`: a theme icon's `d=` made absolute M, L, Q, C and Z once, for every platform's painter; an arc is up
//! to four cubics (SVG 1.1 appendix F.6).
use crate::theme::shape_path::{self, SPACES, Segment};
use std::f64::consts::PI;

pub const MAX_ARC_CUBICS: i32 = 4;
pub const MAX_NUMBERS: i32 = 20_000;
pub const MAX_NUMBER: f64 = 1e6;
const COMMANDS: &str = "MmLlHhVvCcSsQqTtAaZz";
const WHOLE: f64 = 1e15;
const FLAG_LARGE: usize = 3;
const FLAG_SWEEP: usize = 4;

#[derive(Clone, Debug, PartialEq)]
pub enum Read {
    Ok { segments: Vec<Segment>, numbers: i32 },
    Bad(String),
    TooMany,
}

pub fn parse(d: &str, budget: i32) -> Read {
    Reader {
        d: d.chars().collect(),
        budget,
        out: Vec::new(),
        i: 0,
        numbers: 0,
        x: 0.0,
        y: 0.0,
        sx: 0.0,
        sy: 0.0,
        last_cubic: None,
        last_quad: None,
        error: None,
        cmd: None,
    }
    .read()
}

/// Kotlin `Double.toString()`: shortest digits, in E notation below 1e-3 and from 1e7.
pub fn java_double(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    let a = v.abs();
    if a == 0.0 || (1e-3..1e7).contains(&a) {
        let s = format!("{v}");
        return if s.contains('.') { s } else { format!("{s}.0") };
    }
    let e = format!("{v:e}");
    let (m, x) = e.split_once('e').unwrap_or((&e, "0"));
    let m = if m.contains('.') { m.to_string() } else { format!("{m}.0") };
    format!("{m}E{x}")
}

fn n(v: f64) -> String {
    if v == v.floor() && v.abs() < WHOLE { (v as i64).to_string() } else { java_double(v) }
}

pub fn text(segments: &[Segment]) -> String {
    segments
        .iter()
        .map(|s| match *s {
            Segment::Move(x, y) => format!("M{} {}", n(x), n(y)),
            Segment::Line(x, y) => format!("L{} {}", n(x), n(y)),
            Segment::Quad(cx, cy, x, y) => format!("Q{} {} {} {}", n(cx), n(cy), n(x), n(y)),
            Segment::Cubic(a, b, c, d, x, y) => format!("C{} {} {} {} {} {}", n(a), n(b), n(c), n(d), n(x), n(y)),
            Segment::Close => "Z".into(),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn draws(segments: &[Segment]) -> bool {
    segments.iter().any(|s| !matches!(s, Segment::Move(..) | Segment::Close))
}

fn arity(c: char) -> usize {
    match c.to_ascii_uppercase() {
        'M' | 'L' | 'T' => 2,
        'H' | 'V' => 1,
        'Q' | 'S' => 4,
        'C' => 6,
        'A' => 7,
        _ => 0,
    }
}

struct Reader {
    d: Vec<char>,
    budget: i32,
    out: Vec<Segment>,
    i: usize,
    numbers: i32,
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
    last_cubic: Option<(f64, f64)>,
    last_quad: Option<(f64, f64)>,
    error: Option<Read>,
    cmd: Option<char>,
}

impl Reader {
    fn read(mut self) -> Read {
        self.skip();
        if self.i >= self.d.len() {
            return Read::Bad("empty".into());
        }
        loop {
            self.skip();
            if self.i >= self.d.len() {
                return Read::Ok { segments: self.out, numbers: self.numbers };
            }
            if let Some(r) = self.step() {
                return r;
            }
        }
    }

    fn is_command(&self) -> bool {
        self.i < self.d.len() && COMMANDS.contains(self.d[self.i])
    }

    fn step(&mut self) -> Option<Read> {
        let ch = self.d[self.i];
        let c;
        if COMMANDS.contains(ch) {
            if self.cmd.is_none() && ch != 'M' && ch != 'm' {
                return Some(Read::Bad("a path starts with M".into()));
            }
            self.i += 1;
            if ch == 'Z' || ch == 'z' {
                self.close();
                self.cmd = Some(ch);
                return None;
            }
            c = ch;
        } else {
            match self.cmd {
                None => {
                    return Some(Read::Bad(if shape_path::number(&self.d, self.i).is_none() {
                        self.no_command()
                    } else {
                        "a path starts with M".into()
                    }));
                }
                Some('Z' | 'z') => {
                    return Some(Read::Bad(format!("{} at {}: Z takes no numbers", self.shown(), self.i + 1)));
                }
                Some(x) => c = x,
            }
        }
        let Some(a) = self.args(c) else {
            return Some(self.error.take().unwrap_or_else(|| Read::Bad(self.incomplete(c))));
        };
        self.segment(c, &a);
        self.cmd = Some(match c {
            'M' => 'L',
            'm' => 'l',
            _ => c,
        });
        None
    }

    fn args(&mut self, cmd: char) -> Option<Vec<f64>> {
        let mut args = vec![0.0; arity(cmd)];
        for (k, a) in args.iter_mut().enumerate() {
            self.skip();
            *a = if cmd.eq_ignore_ascii_case(&'A') && (k == FLAG_LARGE || k == FLAG_SWEEP) {
                self.flag()?
            } else {
                self.number()?
            };
        }
        Some(args)
    }

    fn skip(&mut self) {
        while self.i < self.d.len() && SPACES.contains(self.d[self.i]) {
            self.i += 1;
        }
    }

    fn shown(&self) -> String {
        format!("'{}'", self.d[self.i])
    }

    fn no_command(&self) -> String {
        format!("{} at {} is no command or number", self.shown(), self.i + 1)
    }

    fn incomplete(&self, c: char) -> String {
        if self.i < self.d.len() && !self.is_command() {
            self.no_command()
        } else {
            format!("{c} needs {} numbers at {}", arity(c), self.i + 1)
        }
    }

    fn number(&mut self) -> Option<f64> {
        if self.i >= self.d.len() || self.is_command() {
            return None;
        }
        let Some(end) = shape_path::number(&self.d, self.i) else {
            self.error = Some(Read::Bad(self.no_command()));
            return None;
        };
        let text: String = self.d[self.i..end].iter().collect();
        match shape_path::kotlin_double(&text) {
            Some(v) if v.abs() <= MAX_NUMBER => {
                self.numbers += 1;
                if self.numbers > self.budget {
                    self.error = Some(Read::TooMany);
                    return None;
                }
                self.i = end;
                Some(v)
            }
            _ => {
                self.error = Some(Read::Bad(format!("{text} at {} is past a number's range", self.i + 1)));
                None
            }
        }
    }

    fn flag(&mut self) -> Option<f64> {
        if self.i >= self.d.len() || (self.d[self.i] != '0' && self.d[self.i] != '1') {
            self.error = (self.i < self.d.len() && !self.is_command())
                .then(|| Read::Bad(format!("{} at {} is no arc flag (0 or 1)", self.shown(), self.i + 1)));
            return None;
        }
        self.numbers += 1;
        if self.numbers > self.budget {
            self.error = Some(Read::TooMany);
            return None;
        }
        let v = if self.d[self.i] == '1' { 1.0 } else { 0.0 };
        self.i += 1;
        Some(v)
    }

    fn close(&mut self) {
        if self.out.last().is_some_and(|s| *s != Segment::Close) {
            self.out.push(Segment::Close);
        }
        self.x = self.sx;
        self.y = self.sy;
        self.last_cubic = None;
        self.last_quad = None;
    }

    fn segment(&mut self, c: char, a: &[f64]) {
        let rel = c.is_ascii_lowercase();
        let (ox, oy) = if rel { (self.x, self.y) } else { (0.0, 0.0) };
        let mut cubic = None;
        let mut quad = None;
        match c.to_ascii_uppercase() {
            'M' => {
                self.x = ox + a[0];
                self.y = oy + a[1];
                self.sx = self.x;
                self.sy = self.y;
                self.out.push(Segment::Move(self.x, self.y));
            }
            'L' => self.line(ox + a[0], oy + a[1]),
            'H' => self.line(ox + a[0], self.y),
            'V' => self.line(self.x, oy + a[0]),
            'C' => {
                self.out.push(Segment::Cubic(ox + a[0], oy + a[1], ox + a[2], oy + a[3], ox + a[4], oy + a[5]));
                cubic = Some((ox + a[2], oy + a[3]));
                self.x = ox + a[4];
                self.y = oy + a[5];
            }
            'S' => {
                let (c1x, c1y) =
                    self.last_cubic.map_or((self.x, self.y), |(px, py)| (2.0 * self.x - px, 2.0 * self.y - py));
                self.out.push(Segment::Cubic(c1x, c1y, ox + a[0], oy + a[1], ox + a[2], oy + a[3]));
                cubic = Some((ox + a[0], oy + a[1]));
                self.x = ox + a[2];
                self.y = oy + a[3];
            }
            'Q' => {
                self.out.push(Segment::Quad(ox + a[0], oy + a[1], ox + a[2], oy + a[3]));
                quad = Some((ox + a[0], oy + a[1]));
                self.x = ox + a[2];
                self.y = oy + a[3];
            }
            'T' => {
                let (cx, cy) =
                    self.last_quad.map_or((self.x, self.y), |(px, py)| (2.0 * self.x - px, 2.0 * self.y - py));
                self.out.push(Segment::Quad(cx, cy, ox + a[0], oy + a[1]));
                quad = Some((cx, cy));
                self.x = ox + a[0];
                self.y = oy + a[1];
            }
            'A' => self.arc(a[0], a[1], a[2], a[FLAG_LARGE] != 0.0, a[FLAG_SWEEP] != 0.0, ox + a[5], oy + a[6]),
            _ => {}
        }
        self.last_cubic = cubic;
        self.last_quad = quad;
    }

    fn line(&mut self, px: f64, py: f64) {
        self.out.push(Segment::Line(px, py));
        self.x = px;
        self.y = py;
    }

    fn arc(&mut self, rx_in: f64, ry_in: f64, degrees: f64, large: bool, sweep: bool, ex: f64, ey: f64) {
        // F.6.2: an arc to its own start is drawn as nothing
        if ex == self.x && ey == self.y {
            return;
        }
        let (mut rx, mut ry) = (rx_in.abs(), ry_in.abs());
        if rx == 0.0 || ry == 0.0 {
            return self.line(ex, ey);
        }
        let phi = degrees * PI / 180.0;
        let (cos_p, sin_p) = (phi.cos(), phi.sin());
        let dx = (self.x - ex) / 2.0;
        let dy = (self.y - ey) / 2.0;
        let x1 = cos_p * dx + sin_p * dy;
        let y1 = -sin_p * dx + cos_p * dy;
        let lambda = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
        if lambda > 1.0 {
            rx *= lambda.sqrt();
            ry *= lambda.sqrt();
        }
        let num = rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1;
        let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
        let mut k = crate::shape::kmax(0.0, num / den).sqrt();
        if large == sweep {
            k = -k;
        }
        let cx1 = k * rx * y1 / ry;
        let cy1 = -k * ry * x1 / rx;
        let cx = cos_p * cx1 - sin_p * cy1 + (self.x + ex) / 2.0;
        let cy = sin_p * cx1 + cos_p * cy1 + (self.y + ey) / 2.0;
        let theta = ((y1 - cy1) / ry).atan2((x1 - cx1) / rx);
        let mut delta = ((-y1 - cy1) / ry).atan2((-x1 - cx1) / rx) - theta;
        if sweep && delta < 0.0 {
            delta += 2.0 * PI;
        }
        if !sweep && delta > 0.0 {
            delta -= 2.0 * PI;
        }
        let n = ((delta.abs() / (PI / 2.0) - 1e-9).ceil() as i32).clamp(1, MAX_ARC_CUBICS);
        let step = delta / n as f64;
        let t = 4.0 / 3.0 * (step / 4.0).tan();
        let from = self.out.len();
        let turn = |u: f64, v: f64| (cos_p * u - sin_p * v, sin_p * u + cos_p * v);
        let point = |ca: f64, sa: f64| {
            let (u, v) = turn(rx * ca, ry * sa);
            (cx + u, cy + v)
        };
        let mut a0 = theta;
        for j in 0..n {
            let a1 = a0 + step;
            let (p0x, p0y) = point(a0.cos(), a0.sin());
            let (p3x, p3y) = if j == n - 1 { (ex, ey) } else { point(a1.cos(), a1.sin()) };
            let (d0x, d0y) = turn(rx * -a0.sin(), ry * a0.cos());
            let (d1x, d1y) = turn(rx * -a1.sin(), ry * a1.cos());
            self.out.push(Segment::Cubic(p0x + t * d0x, p0y + t * d0y, p3x - t * d1x, p3y - t * d1y, p3x, p3y));
            a0 = a1;
        }
        let finite = self.out[from..]
            .iter()
            .all(|s| matches!(s, Segment::Cubic(a, b, c, d, x, y) if [a, b, c, d, x, y].iter().all(|v| v.is_finite())));
        if !finite {
            self.out.truncate(from);
            return self.line(ex, ey);
        }
        self.x = ex;
        self.y = ey;
    }
}
