// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Where the keyboard's notice and the floating code strip go, in window pixels (ime-core's `UndoChipPlacement` and
//! `CodeStripPlacement`).

/// It goes back the other way, into the keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slide {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Frame {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Frame {
    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }
}

/// Sliding out of the keyboard toward the screen's middle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    pub left: i32,
    pub top: i32,
    pub slide: Slide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip {
    pub width: i32,
    pub height: i32,
    pub gap: i32,
}

/// `below`: the keyboard's bottom where there may be room under it, and how far down a chip may reach.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Docked {
    pub window_width: i32,
    pub candidates: bool,
    pub bar_top: i32,
    pub above_top: i32,
    pub below: Option<(i32, i32)>,
    /// The floating code strip's, which the chip goes above too.
    pub strip_top: Option<i32>,
}

impl Docked {
    /// With no candidates, over the bar near its top; with candidates, above the keyboard over the app (over the bar it hid
    /// the second candidate). No room above: below if the chip fits, else over the bar after all.
    fn top(&self, chip: &Chip) -> (i32, Slide) {
        let over_bar = (self.bar_top + chip.gap, Slide::Up);
        if !self.candidates {
            return over_bar;
        }
        let above = self.strip_top.map_or(self.above_top, |s| s.min(self.above_top)) - chip.gap - chip.height;
        match self.below {
            _ if above >= 0 => (above, Slide::Up),
            Some((bottom, limit)) if bottom + chip.gap + chip.height <= limit => (bottom + chip.gap, Slide::Down),
            _ => over_bar,
        }
    }

    /// Across the middle; up out of the keyboard, or down when below.
    pub fn place(&self, chip: &Chip) -> Place {
        let (top, slide) = self.top(chip);
        Place { left: (self.window_width - chip.width) / 2, top, slide }
    }
}

/// Floating: on the side of the keyboard toward `screen`'s middle, the axis it is further off on winning (up and down on a
/// tie); not fitting, the opposite side, then the other axis's, then over the keyboard's top. The floating code `strip`
/// counts as the keyboard's.
pub fn floating(screen: &Frame, board: &Frame, chip: &Chip, strip: Option<&Frame>) -> Place {
    let keyboard = strip.map_or(*board, |s| Frame {
        left: board.left.min(s.left),
        top: board.top.min(s.top),
        right: board.right.max(s.right),
        bottom: board.bottom.max(s.bottom),
    });
    let dx = off(keyboard.left + keyboard.right, screen.left + screen.right, screen.width());
    let dy = off(keyboard.top + keyboard.bottom, screen.top + screen.bottom, screen.height());
    let vertical = if dy >= 0.0 { [Slide::Up, Slide::Down] } else { [Slide::Down, Slide::Up] };
    let horizontal = if dx > 0.0 { [Slide::Left, Slide::Right] } else { [Slide::Right, Slide::Left] };
    let order = if dx.abs() > dy.abs() { [horizontal, vertical] } else { [vertical, horizontal] };
    let beside = order.into_iter().flatten().find_map(|slide| beside(slide, screen, &keyboard, chip));
    beside.unwrap_or_else(|| Place {
        left: centred((keyboard.left, keyboard.right), chip.width, (screen.left, screen.right)),
        top: keyboard.top + chip.gap,
        slide: Slide::Down,
    })
}

// -1 to 1 on the screen
fn off(twice_centre: i32, twice_middle: i32, size: i32) -> f32 {
    if size <= 0 { 0.0 } else { (twice_centre - twice_middle) as f32 / size as f32 }
}

fn beside(slide: Slide, screen: &Frame, keyboard: &Frame, chip: &Chip) -> Option<Place> {
    let Chip { width, height, gap } = *chip;
    let (left, top, fits) = match slide {
        Slide::Up | Slide::Down => {
            let left = centred((keyboard.left, keyboard.right), width, (screen.left, screen.right));
            let top = if slide == Slide::Up { keyboard.top - gap - height } else { keyboard.bottom + gap };
            let clear = if slide == Slide::Up { top >= screen.top } else { top + height <= screen.bottom };
            (left, top, clear && width <= screen.width())
        }
        Slide::Left | Slide::Right => {
            let top = centred((keyboard.top, keyboard.bottom), height, (screen.top, screen.bottom));
            let left = if slide == Slide::Left { keyboard.left - gap - width } else { keyboard.right + gap };
            let clear = if slide == Slide::Left { left >= screen.left } else { left + width <= screen.right };
            (left, top, clear && height <= screen.height())
        }
    };
    fits.then_some(Place { left, top, slide })
}

// kept within `room` while it fits
fn centred(over: (i32, i32), size: i32, room: (i32, i32)) -> i32 {
    ((over.0 + over.1 - size) / 2).min(room.1 - size).max(room.0)
}

/// `below`: hanging under the board, its rounded corners then the bottom two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripPlace {
    pub x: i32,
    pub y: i32,
    pub below: bool,
}

/// The floating code strip: outside the board's top-left, left-aligned with it; no room above, below; neither, over the
/// board's top. Never wider than the board. `room`: the screen less the status bar.
pub fn strip(board: &Frame, room: &Frame, width: i32, height: i32) -> StripPlace {
    let below = board.top - height < room.top && board.bottom + height <= room.bottom;
    // a keyboard as tall as the room: over its top keys rather than under the status bar or off the screen
    let y = if below { board.bottom } else { (board.top - height).max(room.top) };
    StripPlace { x: board.left.min(room.right - width).max(room.left), y, below }
}

/// The strip's top where it holds the input method's label alone and a `notice` is up, which never makes way for it: as
/// placed (`at`) if clear of the notice, else past it, away from the board; None, not shown, with no room there.
pub fn label_top(at: &StripPlace, width: i32, height: i32, notice: &Frame, gap: i32, room: &Frame) -> Option<i32> {
    let beside = at.x + width + gap <= notice.left || notice.right + gap <= at.x;
    if beside || at.y + height <= notice.top || notice.bottom <= at.y {
        return Some(at.y);
    }
    let y = if at.below { notice.bottom + gap } else { notice.top - gap - height };
    (room.top <= y && y + height <= room.bottom).then_some(y)
}

/// The strip's left and right over `left..right` with a `pet` standing at its left and right where the strip goes: after a
/// pet on the left half, before one on the right.
pub fn strip_beside(left: i32, right: i32, pet: (i32, i32)) -> (i32, i32) {
    if pet.1 <= left || pet.0 >= right {
        (left, right)
    } else if pet.0 + pet.1 < left + right {
        (pet.1.min(right), right)
    } else {
        (left, pet.0.max(left))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Frame = Frame { left: 0, top: 60, right: 1000, bottom: 2000 };

    fn up(left: i32, right: i32, top: i32) -> Frame {
        Frame { left, top, right, bottom: top + 110 }
    }

    // @Uat("MN-05")
    #[test]
    fn a_label_keeps_off_the_notice_which_stays() {
        let at = StripPlace { x: 0, y: 1134, below: false };
        let top = |notice: &Frame| label_top(&at, 80, 66, notice, 10, &ROOM);
        assert_eq!(top(&up(300, 700, 1080)), Some(1134), "a short one: beside it");
        assert_eq!(top(&up(85, 915, 1080)), Some(1004), "too near: over it");
        assert_eq!(top(&up(40, 960, 1080)), Some(1004));
        assert_eq!(top(&up(40, 960, 1210)), Some(1134), "over the bar, the label above it");
        assert_eq!(top(&up(40, 960, 130)), Some(1134), "elsewhere");
    }

    // @Uat("MN-05")
    #[test]
    fn with_no_room_past_the_notice_no_label() {
        let notice = up(40, 960, 130);
        let at = StripPlace { x: 0, y: 184, below: false };
        assert_eq!(label_top(&at, 80, 66, &notice, 10, &ROOM), None);
        assert_eq!(label_top(&at, 80, 60, &notice, 10, &ROOM), Some(60));
    }

    // @Uat("MN-05")
    #[test]
    fn under_a_board_at_the_top_the_label_goes_under_the_notice() {
        let at = StripPlace { x: 0, y: 800, below: true };
        assert_eq!(label_top(&at, 80, 66, &up(40, 960, 810), 10, &ROOM), Some(930));
        assert_eq!(label_top(&at, 80, 66, &up(40, 960, 810), 10, &Frame { bottom: 950, ..ROOM }), None);
    }
}
