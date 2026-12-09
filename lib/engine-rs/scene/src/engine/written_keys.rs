// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How keys written on look (ime-core's `HandwritingMode`; whether they are is the board crate's `handwriting`).

use crate::kt::round_int;
use crate::scene::{Op, TextShadow, TextStroke};
use crate::theme::colors::Argb;
use crate::theme::pack_check::contrast_ratio;

/// WCAG 1.4.11's for graphics: a theme's ink fainter than this is not used.
const INK_CONTRAST: f64 = 3.0;

/// Seen, and plainly not for typing.
pub const LETTERS_FADED: f64 = 0.35;

/// The theme's ink where it stands out from `letter_fill`, else `key_text` (a white pad ink is lost on a light key).
pub fn ink_color(theme_ink: Option<Argb>, key_text: Argb, letter_fill: Argb) -> Argb {
    theme_ink.filter(|ink| contrast_ratio(ink.0, letter_fill.0) >= INK_CONTRAST).unwrap_or(key_text)
}

/// Texts and icons at [LETTERS_FADED] alpha, outline and shadow with them; the face as is.
pub fn faded(ops: &[Op]) -> Vec<Op> {
    ops.iter().cloned().map(faded_op).collect()
}

fn faded_op(mut op: Op) -> Op {
    match &mut op {
        Op::Text(text) => {
            text.color = faded_color(text.color);
            text.stroke = text.stroke.map(|s| TextStroke { color: faded_color(s.color), ..s });
            text.shadow = text.shadow.map(|s| TextShadow { color: faded_color(s.color), ..s });
        }
        Op::Icon { tint, .. } => *tint = faded_color(*tint),
        Op::Sticker { alpha, stand_in, .. } => {
            *alpha *= LETTERS_FADED;
            *stand_in = faded(stand_in);
        }
        _ => {}
    }
    op
}

fn faded_color(c: Argb) -> Argb {
    Argb((c.0 & 0xFF_FFFF) | (round_int(f64::from(c.alpha()) * LETTERS_FADED) << 24))
}
