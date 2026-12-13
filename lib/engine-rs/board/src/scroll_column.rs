// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A scroll column's touches and its list read again (ime-core's `ScrollColumnTouch` and `ScrollRefresh`).

use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::keys::scroll_lists::Shown;

use crate::hold::KeyHoldClock;

/// A finger on a scroll column, whose own view scrolls and clicks its items: when the press opens an item's menu, and
/// what still goes to the view. `scrolled` is how far the view is, `T` what a menu is for. The platform calls
/// [wake](Self::wake) at [wake_at](Self::wake_at).
pub struct ScrollColumnTouch<T> {
    slop: f32,
    hold: KeyHoldClock,
    down: (f32, f32),
    scrolled: i32,
    pressed: Option<(usize, T)>,
    gone: bool,
    // the menu stays after the finger lifts, picked by a tap: its moves and lift until then do nothing
    menu_shown: bool,
}

impl<T: PartialEq> ScrollColumnTouch<T> {
    pub fn new(slop: i32) -> Self {
        Self {
            slop: slop as f32,
            hold: KeyHoldClock::default(),
            down: (0.0, 0.0),
            scrolled: 0,
            pressed: None,
            gone: false,
            menu_shown: false,
        }
    }

    /// `NEVER` for none.
    pub fn wake_at(&self) -> i64 {
        self.hold.wake_at()
    }

    /// Whether its events go on to the view.
    pub fn live(&self) -> bool {
        !self.gone && !self.menu_shown
    }

    /// Before the view has it. `pressed`: the item and its place; None for none and for a syllable, which is the typing's
    /// and no list's.
    pub fn down(&mut self, now_ms: i64, x: f32, y: f32, scrolled: i32, pressed: Option<(usize, T)>, delay_ms: i64) {
        self.down = (x, y);
        self.scrolled = scrolled;
        if pressed.is_some() {
            self.hold.down(now_ms, delay_ms, true, false);
        }
        self.pressed = pressed;
    }

    /// After the view had it. Held still: a drag stopped would pick the item it started on.
    pub fn moved(&mut self, x: f32, y: f32, scrolled: i32) {
        let far = (x - self.down.0).abs() > self.slop || (y - self.down.1).abs() > self.slop;
        if far || scrolled != self.scrolled {
            self.hold.cancel_long_press();
        }
    }

    pub fn up(&mut self) {
        self.hold.cancel_long_press();
    }

    /// The place whose menu is due: `now` has another item there if the list changed under the finger.
    pub fn wake(&mut self, now_ms: i64, now: impl FnOnce(usize) -> Option<T>) -> Option<usize> {
        if !self.hold.tick(now_ms).long_press {
            return None;
        }
        let (item, held) = self.pressed.as_ref()?;
        (now(*item).as_ref() == Some(held)).then_some(*item)
    }

    pub fn menu_opened(&mut self) {
        self.menu_shown = true;
    }

    /// Another finger landed on the column: two are no tap. Whether the view's press goes too, not from a column moved:
    /// the drag goes on.
    pub fn crowded(&mut self, scrolled: i32) -> bool {
        if self.menu_shown || scrolled != self.scrolled {
            return false;
        }
        self.gone = true;
        self.cancel()
    }

    /// Whether the view is told: a menu opened told it already.
    pub fn cancel(&mut self) -> bool {
        self.hold.cancel_long_press();
        !self.menu_shown
    }
}

/// The item `at` px from the list's start.
pub fn item_at(at: f32, item_size: i32, count: usize) -> Option<usize> {
    if item_size <= 0 || at < 0.0 {
        return None;
    }
    Some((at / item_size as f32) as usize).filter(|i| *i < count)
}

/// The item a column comes to rest on, its first in view, `scrolled` px into `count` items of `item_size` with `show`
/// in view: the nearest whole one, so neither end shows half an item, and a place kept as an item stays one when the
/// items change size.
pub fn rest_item(scrolled: f32, item_size: f32, count: usize, show: usize) -> usize {
    if item_size.is_nan() || item_size <= 0.0 {
        return 0;
    }
    // f32::max takes the number over a NaN
    ((scrolled / item_size).round().max(0.0) as usize).min(count.saturating_sub(show))
}

/// A column's list read again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScrollRefresh {
    /// Another list, from its start.
    pub anew: bool,
    /// The syllables, from their start when they change.
    pub typing: bool,
    /// Only how they read may have changed (the marks), so a press keeps its item.
    pub same_items: bool,
    pub closes_menu: bool,
}

impl ScrollRefresh {
    pub fn of(was: &Shown, items_were: &[ScrollItem], shown: &Shown, items: &[ScrollItem]) -> Self {
        let same = shown == was && items == items_were;
        let typing = *shown == Shown::Syllables;
        Self { anew: shown != was, typing, same_items: same && !typing, closes_menu: !same }
    }

    /// `changed`: what it shows.
    pub fn cancels_press(&self, changed: bool) -> bool {
        self.anew || changed && !self.same_items
    }

    /// A list edited in place keeps its place.
    pub fn to_start(&self, changed: bool) -> bool {
        self.anew || self.typing && changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_rests_on_the_nearest_whole_item() {
        // 56 px items, four in view of ten: the user's half-item stop (34 px up) goes to the next item
        assert_eq!(rest_item(34.0, 56.0, 10, 4), 1);
        assert_eq!(rest_item(27.0, 56.0, 10, 4), 0);
        assert_eq!(rest_item(28.0, 56.0, 10, 4), 1);
        assert_eq!(rest_item(3.0 * 56.0 + 20.0, 56.0, 10, 4), 3);
    }

    #[test]
    fn neither_end_is_passed() {
        assert_eq!(rest_item(-30.0, 56.0, 10, 4), 0);
        // the last four in view: no further, though the view clamps a few px short of it
        assert_eq!(rest_item(6.0 * 56.0 - 3.0, 56.0, 10, 4), 6);
        assert_eq!(rest_item(900.0, 56.0, 10, 4), 6);
        // fewer than fit: the start
        assert_eq!(rest_item(10.0, 56.0, 3, 4), 0);
    }

    #[test]
    fn a_place_kept_by_item_survives_a_new_size() {
        let at = rest_item(2.0 * 56.0, 56.0, 10, 4);
        assert_eq!(at as f32 * 48.0, 96.0);
        assert_eq!(rest_item(at as f32 * 48.0, 48.0, 10, 4), 2);
    }

    #[test]
    fn no_size_rests_at_the_start() {
        assert_eq!(rest_item(100.0, 0.0, 10, 4), 0);
        assert_eq!(rest_item(100.0, f32::NAN, 10, 4), 0);
        assert_eq!(rest_item(f32::NAN, 56.0, 10, 4), 0);
    }
}
