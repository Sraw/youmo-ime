// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The lone floating keyboard button (a hardware keyboard, nothing typed; ime-core's `FloatingButtonPlacement`): top-left
//! in the parent, from its left edge in any direction. Beside the cursor it follows it, a drag holding for this field
//! only; with no cursor, top right (a bottom corner covered apps' buttons) or where last dragged, kept as fractions of the
//! parent.

use crate::floating::{Spot, at_least, coerce_in};

/// `top`/`bottom`: the band clear of the status and navigation bars.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub width: f32,
    pub height: f32,
    pub top: f32,
    pub bottom: f32,
}

#[derive(Clone, Debug, Default)]
pub struct FloatingButtonPlacement {
    // this field's drag, from where the cursor put the button
    offset: (f32, f32),
    // before the drag offset: what a drop is measured from
    beside: Option<(f32, f32)>,
}

impl FloatingButtonPlacement {
    /// A position saved with no cursor is the caller's and stays.
    pub fn new_field(&mut self) {
        *self = Self::default();
    }

    /// `saved`: fractions of the parent.
    pub fn no_cursor(&mut self, saved: Option<Spot>, size: (f32, f32), area: &Area, margin: f32) -> Spot {
        self.beside = None;
        match saved {
            Some(s) => clamp(s.x * area.width, s.y * area.height, size, area),
            None => clamp(area.width - size.0 - margin, area.top + margin, size, area),
        }
    }

    /// Moved by this field's drag, if any.
    pub fn beside_cursor(&mut self, x: f32, y: f32, size: (f32, f32), area: &Area) -> Spot {
        self.beside = Some((x, y));
        clamp(x + self.offset.0, y + self.offset.1, size, area)
    }

    /// Already clamped. Beside the cursor: this field's offset, None returned; else the fractions to save.
    pub fn drop(&mut self, at: Spot, area: &Area) -> Option<Spot> {
        if let Some((x, y)) = self.beside {
            self.offset = (at.x - x, at.y - y);
            return None;
        }
        (area.width > 0.0 && area.height > 0.0).then(|| Spot { x: at.x / area.width, y: at.y / area.height })
    }
}

/// Kept inside the parent.
pub fn clamp(x: f32, y: f32, (w, h): (f32, f32), area: &Area) -> Spot {
    let bottom = at_least(area.bottom - h, 0.0);
    let top = if area.top > bottom { bottom } else { area.top };
    Spot { x: coerce_in(x, 0.0, at_least(area.width - w, 0.0)), y: coerce_in(y, top, bottom) }
}

pub fn is_drag(dx: f32, dy: f32, slop: f32) -> bool {
    dx * dx + dy * dy > slop * slop
}

/// In RTL it is laid out at the right edge.
pub fn to_left(translation: f32, w: f32, parent_width: f32, rtl: bool) -> f32 {
    if rtl { translation + parent_width - w } else { translation }
}

pub fn to_translation(left: f32, w: f32, parent_width: f32, rtl: bool) -> f32 {
    if rtl { left - (parent_width - w) } else { left }
}

/// Within its own size a scroll, which the window follows once the cursor rests; a jump moves it at once.
pub fn is_scroll(dx: i32, dy: i32, w: i32, h: i32, same_size: bool) -> bool {
    same_size && dx.abs() <= w && dy.abs() <= h
}
