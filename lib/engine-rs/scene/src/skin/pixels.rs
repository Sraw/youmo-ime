//! `Pixels.kt`: an image as ARGB ints (Kotlin's signed `Int`), not premultiplied, row by row; the platform decodes and
//! encodes, nothing here reads a file format.

use crate::kt::round_int;

#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    pub width: i32,
    pub height: i32,
    pub argb: Vec<i32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PxBox {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl PxBox {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }
    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

pub const SAMPLES: i32 = 96;
pub const OPAQUE: i32 = 0xFF;
pub const NEARLY_OPAQUE: i32 = 250;
const GLYPH_ALPHA: i32 = 160;
const BYTE: i32 = 0xFF;
const RGB: i32 = 0xFF_FFFF;

/// `p ushr 24`.
pub fn alpha(p: i32) -> i32 {
    ((p as u32) >> 24) as i32
}

fn ch(p: i32, shift: u32) -> i32 {
    (p >> shift) & BYTE
}

pub fn argb_of(a: i32, r: i32, g: i32, b: i32) -> i32 {
    ((a.clamp(0, BYTE) as u32) << 24) as i32 | (r.clamp(0, BYTE) << 16) | (g.clamp(0, BYTE) << 8) | b.clamp(0, BYTE)
}

fn blend(s: i32, d: i32) -> i32 {
    let sa = alpha(s);
    if sa == BYTE {
        return s;
    }
    if sa == 0 {
        return d;
    }
    let da = alpha(d);
    let out_a = sa + da * (BYTE - sa) / BYTE;
    if out_a == 0 {
        return 0;
    }
    let c = |shift| (ch(s, shift) * sa + ch(d, shift) * da * (BYTE - sa) / BYTE) / out_a;
    argb_of(out_a, c(16), c(8), c(0))
}

impl Pixels {
    /// `Pixels(w, h)`: transparent; a size not positive (or past an `IntArray`) panics as Kotlin's `require` throws.
    pub fn new(width: i32, height: i32) -> Pixels {
        Self::with(width, height, vec![0; Self::size(width, height)])
    }

    fn size(width: i32, height: i32) -> usize {
        assert!(width > 0 && height > 0, "{width}×{height}");
        let n = width as i64 * height as i64;
        assert!(n <= i32::MAX as i64, "{width}×{height}");
        n as usize
    }

    pub fn with(width: i32, height: i32, argb: Vec<i32>) -> Pixels {
        assert!(
            width > 0 && height > 0 && argb.len() as i64 == width as i64 * height as i64,
            "{width}×{height}: {} pixels",
            argb.len()
        );
        Pixels { width, height, argb }
    }

    pub fn filled(w: i32, h: i32, argb: i32) -> Pixels {
        Self::with(w, h, vec![argb; Self::size(w, h)])
    }

    pub fn get(&self, x: i32, y: i32) -> i32 {
        self.argb[(y * self.width + x) as usize]
    }

    pub fn crop(&self, x: i32, y: i32, w: i32, h: i32) -> Option<Pixels> {
        let l = 0.max(x);
        let t = 0.max(y);
        let r = self.width.min((x as i64 + w as i64).clamp(0, i32::MAX as i64) as i32);
        let b = self.height.min((y as i64 + h as i64).clamp(0, i32::MAX as i64) as i32);
        if r <= l || b <= t {
            return None;
        }
        if r - l == self.width && b - t == self.height {
            return Some(self.clone());
        }
        let ow = r - l;
        let mut out = Vec::with_capacity(((b - t) * ow) as usize);
        for row in t..b {
            out.extend_from_slice(&self.argb[(row * self.width + l) as usize..(row * self.width + r) as usize]);
        }
        Some(Pixels::with(ow, b - t, out))
    }

    pub fn opaque_bounds(&self) -> Option<PxBox> {
        let (mut l, mut t, mut r, mut b) = (self.width, self.height, -1, -1);
        for y in 0..self.height {
            for x in 0..self.width {
                if alpha(self.get(x, y)) != 0 {
                    l = l.min(x);
                    r = r.max(x);
                    t = t.min(y);
                    b = y;
                }
            }
        }
        if r < 0 { None } else { Some(PxBox { left: l, top: t, right: r + 1, bottom: b + 1 }) }
    }

    pub fn translucent(&self) -> bool {
        self.argb.iter().any(|&p| alpha(p) != OPAQUE)
    }

    fn sample(&self, mut each: impl FnMut(i32)) {
        let sx = 1.max(self.width / SAMPLES);
        let sy = 1.max(self.height / SAMPLES);
        let mut y = 0;
        while y < self.height {
            let mut x = 0;
            while x < self.width {
                each(self.get(x, y));
                x += sx;
            }
            y += sy;
        }
    }

    /// Each pixel counted by its alpha; at most [SAMPLES]² pixels are read.
    pub fn average(&self, keep_alpha: bool) -> Option<i32> {
        let (mut r, mut g, mut bl, mut a, mut n) = (0i64, 0i64, 0i64, 0i64, 0i64);
        self.sample(|p| {
            let al = alpha(p) as i64;
            r += ch(p, 16) as i64 * al;
            g += ch(p, 8) as i64 * al;
            bl += ch(p, 0) as i64 * al;
            a += al;
            n += 1;
        });
        if a == 0 {
            return None;
        }
        let alpha = round_int(a as f64 / n as f64);
        let rgb = argb_of(
            OPAQUE,
            round_int(r as f64 / a as f64),
            round_int(g as f64 / a as f64),
            round_int(bl as f64 / a as f64),
        );
        Some(if !keep_alpha || alpha >= NEARLY_OPAQUE { rgb } else { (rgb & RGB) | ((alpha as u32) << 24) as i32 })
    }

    pub fn glyph_color(&self) -> Option<i32> {
        let (mut r, mut g, mut b, mut n) = (0i64, 0i64, 0i64, 0i64);
        self.sample(|p| {
            if alpha(p) > GLYPH_ALPHA {
                r += ch(p, 16) as i64;
                g += ch(p, 8) as i64;
                b += ch(p, 0) as i64;
                n += 1;
            }
        });
        if n == 0 {
            return None;
        }
        Some(argb_of(
            OPAQUE,
            round_int(r as f64 / n as f64),
            round_int(g as f64 / n as f64),
            round_int(b as f64 / n as f64),
        ))
    }

    /// Alpha-weighted, so a transparent pixel's colour does not bleed. Across first, as Kotlin's; down first only where
    /// that half-way image would be past [MAX_KEPT_PIXELS](crate::skin::look::limits::MAX_KEPT_PIXELS) (a skin's thin
    /// strip stretched wide), and past it both ways a panic, which the skin's import catches: a failed allocation it
    /// could not.
    pub fn resized(&self, w: i32, h: i32) -> Pixels {
        if w == self.width && h == self.height {
            return self.clone();
        }
        let most = crate::skin::look::limits::MAX_KEPT_PIXELS;
        let fits = |w: i32, h: i32| w > 0 && h > 0 && i64::from(w) * i64::from(h) <= most;
        assert!(fits(w, h), "resized to {w}×{h}");
        if fits(w, self.height) {
            let rows = resample(&self.argb, self.width, self.height, w, true);
            return Pixels::with(w, h, resample(&rows, w, self.height, h, false));
        }
        assert!(fits(self.width, h), "resized from {}×{} to {w}×{h}", self.width, self.height);
        let columns = resample(&self.argb, self.width, self.height, h, false);
        Pixels::with(w, h, resample(&columns, self.width, h, w, true))
    }

    /// Insets that leave no middle along an axis (a skin's inner rect outside its source) are none along it, so nothing is left undrawn.
    pub fn nine(&self, insets: Option<PxBox>, w: i32, h: i32) -> Pixels {
        let given = insets.unwrap_or(PxBox { left: 0, top: 0, right: 0, bottom: 0 });
        let across = (given.left as i64 + given.right as i64) < self.width as i64;
        let down = (given.top as i64 + given.bottom as i64) < self.height as i64;
        let ins = PxBox {
            left: if across { given.left } else { 0 },
            top: if down { given.top } else { 0 },
            right: if across { given.right } else { 0 },
            bottom: if down { given.bottom } else { 0 },
        };
        let (width, height) = (self.width, self.height);
        let l = ins.left.min(w / 2).min(width);
        let r = ins.right.min(w / 2).min(width - l);
        let t = ins.top.min(h / 2).min(height);
        let b = ins.bottom.min(h / 2).min(height - t);
        let mut out = Pixels::new(w, h);
        let xs = [[0, l, 0, l], [l, width - r, l, w - r], [width - r, width, w - r, w]];
        let ys = [[0, t, 0, t], [t, height - b, t, h - b], [height - b, height, h - b, h]];
        for y in ys.iter().filter(|it| it[1] > it[0] && it[3] > it[2]) {
            for x in xs.iter().filter(|it| it[1] > it[0] && it[3] > it[2]) {
                let Some(part) = self.crop(x[0], y[0], x[1] - x[0], y[1] - y[0]) else { continue };
                out.paste(&part.resized(x[3] - x[2], y[3] - y[2]), x[2], y[2]);
            }
        }
        out
    }

    /// Replaced, not blended.
    pub fn paste(&mut self, src: &Pixels, x: i32, y: i32) {
        let from = 0.max(-x);
        let to = src.width.min(self.width - x);
        if to <= from {
            return;
        }
        for row in 0.max(-y)..src.height.min(self.height - y) {
            let d = ((y + row) * self.width + x + from) as usize;
            let s = (row * src.width + from) as usize;
            let n = (to - from) as usize;
            self.argb[d..d + n].copy_from_slice(&src.argb[s..s + n]);
        }
    }

    pub fn over(&mut self, src: &Pixels, x: i32, y: i32) {
        for row in 0.max(-y)..src.height.min(self.height - y) {
            for col in 0.max(-x)..src.width.min(self.width - x) {
                let i = ((y + row) * self.width + x + col) as usize;
                self.argb[i] = blend(src.argb[(row * src.width + col) as usize], self.argb[i]);
            }
        }
    }
}

fn resample(src: &[i32], w: i32, h: i32, n: i32, horizontal: bool) -> Vec<i32> {
    let old = if horizontal { w } else { h };
    let lines = if horizontal { h } else { w };
    let new_w = if horizontal { n } else { w };
    let mut out = vec![0; if horizontal { n * h } else { w * n } as usize];
    let scale = old as f64 / n as f64;
    for line in 0..lines {
        let at = |k: i32| if horizontal { src[(line * w + k) as usize] } else { src[(k * w + line) as usize] };
        for i in 0..n {
            let px = covered(i as f64 * scale, (i + 1) as f64 * scale, old, &at);
            if horizontal {
                out[(line * new_w + i) as usize] = px;
            } else {
                out[(i * new_w + line) as usize] = px;
            }
        }
    }
    out
}

fn covered(a0: f64, a1: f64, old: i32, at: &dyn Fn(i32) -> i32) -> i32 {
    let (mut wa, mut wr, mut wg, mut wb, mut total) = (0.0, 0.0, 0.0, 0.0, 0.0);
    let mut k = a0 as i32;
    while (k as f64) < a1 && k < old {
        let cover = a1.min(k as f64 + 1.0) - a0.max(k as f64);
        let p = at(k);
        let al = alpha(p) as f64 * cover;
        wa += al;
        wr += ch(p, 16) as f64 * al;
        wg += ch(p, 8) as f64 * al;
        wb += ch(p, 0) as f64 * al;
        total += cover;
        k += 1;
    }
    if wa <= 0.0 {
        0
    } else {
        argb_of(round_int(wa / total), round_int(wr / wa), round_int(wg / wa), round_int(wb / wa))
    }
}

/// Read a part at a time: an atlas of several megapixels is not copied whole.
pub trait SkinImage {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn pixels(&self, x: i32, y: i32, w: i32, h: i32) -> Pixels;
}

pub struct PixelsImage(pub Pixels);

impl SkinImage for PixelsImage {
    fn width(&self) -> i32 {
        self.0.width
    }
    fn height(&self) -> i32 {
        self.0.height
    }
    fn pixels(&self, x: i32, y: i32, w: i32, h: i32) -> Pixels {
        self.0.crop(x, y, w, h).unwrap_or_else(|| Pixels::new(1, 1))
    }
}
