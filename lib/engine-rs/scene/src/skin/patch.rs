//! `SkinPatch.kt`: what the theme formats' readers (Trime, Floris) share: uncompiled nine-patches, CSS colours, a board.

use super::look::{SkinFill, SkinLook};
use super::pixels::{Pixels, PxBox, alpha, argb_of};
use crate::kt::round_int;
use std::rc::Rc;

/// An uncompiled Android `.9.png`: a one-pixel border whose black marks (top, left) are the stretchable band, as the
/// picture inside it and that band's insets; one too small for a border, as it is.
pub fn nine(px: &Rc<Pixels>) -> SkinFill {
    if px.width < MIN_NINE || px.height < MIN_NINE {
        return SkinFill::image(px.clone(), None);
    }
    let inner = px.crop(1, 1, px.width - 2, px.height - 2).expect("a border inside");
    let across = marked(&(1..px.width - 1).map(|i| px.get(i, 0)).collect::<Vec<_>>());
    let down = marked(&(1..px.height - 1).map(|i| px.get(0, i)).collect::<Vec<_>>());
    let l = across.map_or(0, |a| a.0);
    let r = across.map_or(0, |a| inner.width - 1 - a.1);
    let t = down.map_or(0, |d| d.0);
    let b = down.map_or(0, |d| inner.height - 1 - d.1);
    let insets =
        if across.is_none() && down.is_none() { None } else { Some(PxBox { left: l, top: t, right: r, bottom: b }) };
    SkinFill::image(Rc::new(inner), insets)
}

// the first to the last black, opaque mark of a border's line
fn marked(line: &[i32]) -> Option<(i32, i32)> {
    let dark = |p: i32| alpha(p) > HALF && ((p >> 16) & 0xFF) < DARK && ((p >> 8) & 0xFF) < DARK && (p & 0xFF) < DARK;
    let first = line.iter().position(|&p| dark(p))?;
    let last = line.iter().rposition(|&p| dark(p))?;
    Some((first as i32, last as i32))
}

/// The board of a theme whose keyboard picture ([board], under the keys only) has the bar above it: the bar's height (a
/// seventh of the width, as the app's) on top of the picture, the bar's fill there, the picture's mean colour under it
/// all; or, no picture, the colours alone.
pub fn board(look: &mut SkinLook, board: Option<&SkinFill>, bar: Option<&SkinFill>) {
    let bar_argb = match bar {
        Some(SkinFill::Color(c)) => Some(*c),
        Some(SkinFill::Image(i)) => i.pixels.average(false),
        None => None,
    };
    let Some(SkinFill::Image(kb)) = board else {
        look.board_color = match board {
            Some(SkinFill::Color(c)) => Some(*c),
            _ => None,
        };
        look.bar_color = bar_argb.or(look.board_color);
        return;
    };
    let kb = fitted(&kb.pixels, BAR_RATIO);
    let colour = kb.average(false).unwrap_or(GREY);
    let h = round_int(kb.width as f64 * BAR_RATIO).max(1);
    let mut out = Pixels::filled(kb.width, h + kb.height, colour);
    out.over(&kb, 0, h);
    match bar {
        Some(SkinFill::Image(i)) => out.over(&i.pixels.nine(i.insets, kb.width, h), 0, 0),
        Some(SkinFill::Color(c)) => out.over(&Pixels::filled(kb.width, h, *c), 0, 0),
        None => {}
    }
    look.bar_color = Some(out.crop(0, 0, kb.width, h).and_then(|p| p.average(false)).unwrap_or(colour));
    look.board = Some(out);
    look.board_color = Some(colour);
}

/// [kb] shrunk where a board of it, a bar [bar_per_width] of its width on top, would be past the theme's
/// `MAX_PICTURE_SIDE` either way: a picture of an odd shape (100000×120) is never put together at its size.
pub fn fitted(kb: &Pixels, bar_per_width: f64) -> Pixels {
    let side = super::theme::MAX_PICTURE_SIDE as f64;
    let s = (side / kb.width as f64).min(side / (kb.height as f64 + kb.width as f64 * bar_per_width));
    if s >= 1.0 {
        return kb.clone();
    }
    kb.resized(1.max(round_int(kb.width as f64 * s)), 1.max(round_int(kb.height as f64 * s)))
}

/// Whether two fills are the same (two of none too): equal colours, or images of the same pixels and insets.
pub fn same(a: Option<&SkinFill>, b: Option<&SkinFill>) -> bool {
    match (a, b) {
        (Some(SkinFill::Image(a)), Some(SkinFill::Image(b))) => {
            a.insets == b.insets
                && a.pixels.width == b.pixels.width
                && (Rc::ptr_eq(&a.pixels, &b.pixels) || a.pixels.argb == b.pixels.argb)
        }
        _ => a == b,
    }
}

/// A CSS colour as FlorisBoard writes it: `#rgb`, `#rrggbb`, `#rrggbbaa` (alpha last), `rgb(r, g, b)`,
/// `rgba(r, g, b, a)` (a from 0 to 1), `transparent`; as ARGB, or none.
pub fn css_color(value: Option<&str>) -> Option<i32> {
    let v = crate::kt::trim(value?).to_lowercase();
    if v == "transparent" {
        return Some(0);
    }
    if let Some(h) = v.strip_prefix('#') {
        // Regex("#([0-9a-f]{3}|[0-9a-f]{6}|[0-9a-f]{8})")
        if matches!(h.len(), 3 | 6 | 8) && h.bytes().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)) {
            let full: String = if h.len() == 3 { h.chars().flat_map(|c| [c, c]).collect() } else { h.to_string() };
            let rgb = i32::from_str_radix(&full[..6], 16).ok()?;
            let a = if full.len() == 8 { i32::from_str_radix(&full[6..], 16).ok()? } else { 0xFF };
            return Some(((a as u32) << 24) as i32 | rgb);
        }
    }
    let (rgb, a) = rgb_function(&v)?;
    let mut ch = [0; 3];
    for (i, g) in rgb.iter().enumerate() {
        ch[i] = round_int(g.parse::<f64>().ok()?).clamp(0, 0xFF);
    }
    let a = a.and_then(|g| g.parse::<f64>().ok()).map_or(0xFF, |n| round_int(n * 255.0).clamp(0, 0xFF));
    Some(argb_of(a, ch[0], ch[1], ch[2]))
}

// Regex("rgba?\\(\\s*([\\d.]+)\\s*,\\s*([\\d.]+)\\s*,\\s*([\\d.]+)\\s*(?:,\\s*([\\d.]+)\\s*)?\\)") matched whole
fn rgb_function(v: &str) -> Option<([&str; 3], Option<&str>)> {
    fn ws(s: &str) -> &str {
        s.trim_start_matches([' ', '\t', '\n', '\u{0B}', '\u{0C}', '\r'])
    }
    fn num(s: &str) -> Option<(&str, &str)> {
        let n = s.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(s.len());
        (n > 0).then(|| (&s[..n], &s[n..]))
    }
    let rest = v.strip_prefix("rgb")?;
    let rest = rest.strip_prefix('a').unwrap_or(rest);
    let (g1, rest) = num(ws(rest.strip_prefix('(')?))?;
    let (g2, rest) = num(ws(ws(rest).strip_prefix(',')?))?;
    let (g3, rest) = num(ws(ws(rest).strip_prefix(',')?))?;
    let rest = ws(rest);
    let (g4, rest) = match rest.strip_prefix(',') {
        Some(r) => {
            let (g, r) = num(ws(r))?;
            (Some(g), ws(r))
        }
        None => (None, rest),
    };
    (rest == ")").then_some(([g1, g2, g3], g4))
}

const MIN_NINE: i32 = 3;
const HALF: i32 = 128;
const DARK: i32 = 64;
const BAR_RATIO: f64 = 0.115;
const GREY: i32 = 0xFFD1D4DBu32 as i32;
