// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How far what is drawn reaches past its box (ime-core's `CanvasFrame.extent`): a view or layer clipped to its box needs
//! that room round it.

use youmo_scene::kt::{at_least, len16};
use youmo_scene::scene::{Op, Scene, TextOp};
use youmo_scene::shape::Rect;

// a text's ink at most this many times its size above and below its baseline (accents, descenders)
const TEXT_UP: f64 = 1.5;
const TEXT_DOWN: f64 = 0.6;

/// For the edges' anti-aliasing.
pub const EDGE_PX: f64 = 2.0;

/// `bounds` and whatever of `ops` reaches past them (shadow blur, a generous text-ink guess, rotation), `pad` more for
/// anti-aliasing.
pub fn extent<'a>(bounds: Rect, ops: impl IntoIterator<Item = &'a Op>, pad: f64) -> Rect {
    grown(&ops.into_iter().fold(bounds, |b, op| b.union(&reach(op))), pad)
}

/// Round a popup's scene where its shadow reaches: left, top, right and bottom, whole pixels.
pub fn popup_outset(scene: &Scene) -> [i32; 4] {
    // a text or an icon stays in its cell, and the guess of a text's ink is wide
    let ops = scene.base.iter().chain(scene.keys.iter().flat_map(|k| k.ops(false)));
    let shapes = ops.filter(|op| !matches!(op, Op::Text(_) | Op::Icon { .. }));
    let e = extent(Rect::new(0.0, 0.0, scene.width, scene.height), shapes, EDGE_PX);
    [-e.left, -e.top, e.right - scene.width, e.bottom - scene.height].map(|o| o.ceil().max(0.0) as i32)
}

fn reach(op: &Op) -> Rect {
    match op {
        Op::Shadow { shape, blur, .. } => grown(&shape.bounds(), *blur),
        Op::Stroke { shape, width, .. } => grown(&shape.bounds(), *width),
        // an inner shadow is clipped to its shape
        Op::Fill { shape, .. }
        | Op::InnerShadow { shape, .. }
        | Op::Ripple { shape, .. }
        | Op::Gradient { shape, .. }
        | Op::NineSlice { shape, .. }
        | Op::Picture { shape, .. } => shape.bounds(),
        // its stand-in drawn when the image does not decode
        Op::Sticker { bx, stand_in, .. } => extent(*bx, stand_in, 0.0),
        Op::Icon { bx, rotation, .. } if *rotation == 0.0 => *bx,
        Op::Icon { bx, .. } => turned(bx, bx.center_x(), bx.center_y()),
        Op::Text(text) => ink(text),
    }
}

fn grown(b: &Rect, by: f64) -> Rect {
    b.inset(-by, -by, -by, -by)
}

fn ink(op: &TextOp) -> Rect {
    let length = len16(&op.text) as f64;
    // letter spacing (em) widens it; a stroke reaches round it, a shadow moved and blurred
    let spaced = op.size * at_least(op.letter_spacing, 0.0) * length;
    let wide = op.size * op.scale_x * (length + 1.0) + spaced;
    let o = op.stroke.map_or(0.0, |s| s.width);
    let glyphs = Rect::new(
        op.x - op.size - o,
        op.baseline - op.size * TEXT_UP - o,
        op.x + wide + o,
        op.baseline + op.size * TEXT_DOWN + o,
    );
    let ink = op.shadow.map_or(glyphs, |s| glyphs.union(&grown(&glyphs.moved(s.dx, s.dy), s.blur)));
    if op.rotation == 0.0 { ink } else { turned(&ink, op.x, op.baseline) }
}

// the square round (`x`, `y`) reaching its farthest corner
fn turned(b: &Rect, x: f64, y: f64) -> Rect {
    let corners = [b.left, b.right].into_iter().flat_map(|cx| [b.top, b.bottom].map(|cy| (cx - x).hypot(cy - y)));
    let r = corners.fold(0.0, f64::max);
    Rect::new(x - r, y - r, x + r, y + r)
}
