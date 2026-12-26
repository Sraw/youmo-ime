//! `SkinIcons.kt`: a skin's icons as the app's: their names, whether they are one colour, how their pressed one differs.

use super::look::SkinIcon;
use super::pixels::{Pixels, PxBox, alpha, argb_of};
use crate::kt::round_int;

/// Baidu's key codes ([SkinLook::icons]' names); a code's states (`F39_S<n>`, `STAT_STYLE`) are the reader's.
pub const BY_BAIDU_CODE: [(&str, &str); 8] = [
    ("F36", "backspace"),
    ("F10", "shift"),
    ("F11", "shift"),
    ("F39", "enter"),
    ("F75", "enter"),
    ("F16", "language"),
    ("F6", "number-pad"),
    ("F7", "emoji"),
];

pub fn by_baidu_code(code: &str) -> Option<&'static str> {
    BY_BAIDU_CODE.iter().find(|(c, _)| *c == code).map(|(_, n)| *n)
}

pub const TOOLBAR_WORDS: [(&[&str], &str); 7] = [
    (&["emoji", "face"], "emoji"),
    (&["keyboard"], "choose-keyboard"),
    (&["cursor", "edit"], "cursor-move"),
    (&["clip"], "clipboard"),
    (&["setting"], "input-method-settings"),
    (&["skin", "theme"], "theme"),
    (&["float"], "floating"),
];

/// A toolbar button's icon name by a word in the skin's name of it (Baidu's `toolbarMenuItem_<X>`), the first that matches.
pub fn by_toolbar_name(name: &str) -> Option<&'static str> {
    let n = name.to_lowercase();
    TOOLBAR_WORDS.iter().find(|(words, _)| words.iter().any(|w| n.contains(w))).map(|(_, i)| *i)
}

/// Whether a theme's `<icon>` may replace [name].
pub fn is_name(name: &str) -> bool {
    use crate::icons::*;
    RETURN.contains(&name)
        || COMMANDS.contains(&name)
        || KEYS.contains(&name)
        || TOOLBAR.contains(&name)
        || PANEL.contains(&name)
}

/// The key an icon is drawn on, styled by this selector; any other is the bar's, drawn as it is.
pub fn key_of(name: &str) -> Option<&'static str> {
    match name {
        "backspace" => Some("key[role=backspace]"),
        "shift" | "shift-once" | "shift-locked" => Some("key[role=shift]"),
        "language" => Some("key[role=lang]"),
        _ if crate::icons::RETURN.contains(&name) => Some("key.enter"),
        _ => None,
    }
}

/// The colour of an icon drawn in one ([MONO_SHARE_PARTS]% of its opaque pixels within [MONO_SPREAD] of their mean in
/// each of red, green and blue), opaque; none for one of colours (or none opaque).
pub fn mono(p: &Pixels) -> Option<i32> {
    let (mut n, mut r, mut g, mut b) = (0i64, 0i64, 0i64, 0i64);
    for &c in &p.argb {
        if alpha(c) < OPAQUE_FROM {
            continue;
        }
        n += 1;
        r += ((c >> 16) & 0xFF) as i64;
        g += ((c >> 8) & 0xFF) as i64;
        b += (c & 0xFF) as i64;
    }
    if n == 0 {
        return None;
    }
    let mr = round_int(r as f64 / n as f64);
    let mg = round_int(g as f64 / n as f64);
    let mb = round_int(b as f64 / n as f64);
    let mut near = 0i64;
    for &c in &p.argb {
        if alpha(c) < OPAQUE_FROM {
            continue;
        }
        let d = (((c >> 16) & 0xFF) - mr).abs().max((((c >> 8) & 0xFF) - mg).abs().max(((c & 0xFF) - mb).abs()));
        if d <= MONO_SPREAD {
            near += 1;
        }
    }
    if near * MONO_DIVISOR >= n * MONO_SHARE_PARTS { Some(argb_of(0xFF, mr, mg, mb)) } else { None }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    /// Drawn as at rest.
    Same,
    /// The same shape in another colour: only its `:pressed` `icon-color`.
    Color(i32),
    /// An icon of its own.
    Image,
}

/// How [icon]'s pressed one differs from it at rest, both as [fit] makes them.
pub fn pressed(icon: &SkinIcon) -> Pressed {
    let Some(p) = &icon.pressed else { return Pressed::Same };
    let n = &icon.normal;
    if p.width == n.width && p.height == n.height && p.argb == n.argb {
        return Pressed::Same;
    }
    match (mono(n), mono(p)) {
        (Some(a), Some(b)) if same_shape(n, p) => {
            if a == b {
                Pressed::Same
            } else {
                Pressed::Color(b)
            }
        }
        _ => Pressed::Image,
    }
}

fn same_shape(a: &Pixels, b: &Pixels) -> bool {
    a.width == b.width
        && a.height == b.height
        && a.argb.iter().zip(&b.argb).all(|(&x, &y)| (alpha(x) - alpha(y)).abs() <= SHAPE_SPREAD)
}

/// At most [side] on its longer side, its transparent margins kept (where it sits in its box is the skin's).
pub fn fit(p: &Pixels, side: i32) -> Pixels {
    let m = p.width.max(p.height);
    if m <= side {
        return p.clone();
    }
    let s = side as f64 / m as f64;
    p.resized(1.max(round_int(p.width as f64 * s)), 1.max(round_int(p.height as f64 * s)))
}

pub const ICON_SIDE: i32 = crate::theme::raster_icon::MAX_SIDE;
const OPAQUE_FROM: i32 = 0x80;
pub const MONO_SPREAD: i32 = 24;
const MONO_SHARE_PARTS: i64 = 95;
const MONO_DIVISOR: i64 = 100;
const SHAPE_SPREAD: i32 = 8;

/// The app's box for a key's icon.
pub const BOX_DP: i32 = 24;

/// An icon, drawn by the skin in the middle of a picture as large as its key, in one that the app's box for an icon
/// ([side] of the skin's pixels) draws at the skin's own size: the app fits the whole picture into that box.
pub fn close(n: &Pixels, p: Option<&Pixels>, side: i32) -> SkinIcon {
    let Some(b) = n.opaque_bounds() else { return SkinIcon { normal: n.clone(), pressed: p.cloned() } };
    let held = p.and_then(Pixels::opaque_bounds);
    // the two of one size stay in line
    let both = p.zip(held).filter(|(p, _)| p.width == n.width && p.height == n.height).map(|(_, h)| PxBox {
        left: b.left.min(h.left),
        top: b.top.min(h.top),
        right: b.right.max(h.right),
        bottom: b.bottom.max(h.bottom),
    });
    SkinIcon {
        normal: closed(n, both.unwrap_or(b), side),
        pressed: p.map(|p| both.or(held).map_or_else(|| p.clone(), |b| closed(p, b, side))),
    }
}

fn closed(p: &Pixels, b: PxBox, side: i32) -> Pixels {
    let (w, h) = (b.right - b.left, b.bottom - b.top);
    let s = side.max(w).max(h);
    if s >= p.width.max(p.height) {
        return p.clone();
    }
    let mut out = Pixels::filled(s, s, 0);
    out.paste(&p.crop(b.left, b.top, w, h).expect("inside it"), (s - w) / 2, (s - h) / 2);
    out
}
