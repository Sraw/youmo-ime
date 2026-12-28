// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A long press's keys or a finger's menu, laid out and followed by [popup_focus](crate::popup_focus) and [popup_layout](crate::popup_layout). All in px of the page.

use youmo_scene::engine::popups::{EDIT, EDIT_SAID};

use crate::notice_place::Frame;
use crate::popup_focus::PopupFocus;
use crate::popup_layout::{FixedMenu, Placed, PopupKeysLayout, PopupKeysSize, PopupMenuLayout};

/// A key's list: its items' count, its own row's, the swipe-up's item (-1: none) and the one in focus.
#[derive(Clone, Copy, Debug)]
pub struct Listed {
    pub count: usize,
    pub row: usize,
    pub first: i32,
    pub focus: usize,
}

impl Listed {
    /// The items of a [centred](PopupKeysLayout::centred) popup, left to right from the row by the finger up.
    pub fn seen(self) -> Vec<usize> {
        let none = Frame { left: 0, top: 0, right: 0, bottom: 0 };
        let rows =
            KeysLayout::new(self, PopupKeysSize { key_height: 1, lift: 0 }, none, none).centred(true).place(1).rows;
        rows.concat().into_iter().filter_map(|i| usize::try_from(i).ok()).collect()
    }

    /// The row's column under the key (-1 with no row) and the item in focus, every item of the list kept.
    fn places(self) -> (i32, i32) {
        let focus = usize::try_from(self.first).unwrap_or(if self.focus < self.count { self.focus } else { 0 });
        let own = if self.focus < self.row { self.focus } else { self.row / 2 };
        let in_row = if focus < self.row { focus } else { own };
        (if self.row == 0 { -1 } else { in_row as i32 }, focus as i32)
    }
}

pub struct KeysLayout(PopupKeysLayout, i32);

impl KeysLayout {
    pub fn new(list: Listed, size: PopupKeysSize, outer: Frame, trigger: Frame) -> Self {
        let (in_row, focus) = list.places();
        KeysLayout(PopupKeysLayout::new(outer, trigger, size, list.count, list.row, in_row), focus)
    }

    /// [PopupKeysLayout::pencil].
    pub fn pencil(self, on: bool) -> Self {
        KeysLayout(self.0.pencil(on), self.1)
    }

    pub fn columns(&self) -> usize {
        self.0.columns
    }

    /// [PopupKeysLayout::centred].
    pub fn centred(self, on: bool) -> Self {
        KeysLayout(self.0.centred(on), self.1)
    }

    /// [PopupKeysLayout::room].
    pub fn room(&self) -> Option<i32> {
        self.0.room()
    }

    /// Where its keys go, for what draws them with no finger on them.
    pub fn place(&self, key_width: i32) -> Placed {
        self.0.place(key_width, self.1)
    }

    pub fn open(&self, key_width: i32, trigger: Frame) -> Popup {
        let placed = self.place(key_width);
        Popup::new(self.0.focus(&placed), placed, trigger, Vec::new())
    }
}

pub struct Popup {
    focus: PopupFocus,
    placed: Placed,
    pub left: i32,
    pub top: i32,
    disabled: Vec<i32>,
    /// None: let go here, nothing is picked.
    pub selected: Option<i32>,
}

impl Popup {
    fn new(focus: PopupFocus, placed: Placed, trigger: Frame, disabled: Vec<i32>) -> Self {
        let (left, top) = (trigger.left + placed.x, trigger.top + placed.y);
        Popup { selected: Some(placed.first()), focus, placed, left, top, disabled }
    }

    /// A menu over the key, `start`'s cell the first; `down`: opened by a swipe down.
    pub fn menu(menu: PopupMenuLayout, outer: Frame, trigger: Frame, disabled: Vec<i32>) -> Self {
        let placed = menu.place(&outer, &trigger);
        Popup::new(menu.focus(&placed, &trigger), placed, trigger, disabled)
    }

    /// The finger in the page; whether another item is in focus now.
    pub fn moved(&mut self, x: f32, y: f32) -> bool {
        let at = self.focus.move_to(x - self.left as f32, y - self.top as f32);
        std::mem::replace(&mut self.selected, at) != at
    }

    pub fn picked(&self) -> Option<i32> {
        self.selected.filter(|s| !self.disabled.contains(s))
    }

    /// What a screen reader is told of where the finger is, `labels` the items'.
    pub fn said(&self, labels: &[String]) -> String {
        let on = match self.selected {
            Some(EDIT) => Some(EDIT_SAID),
            at => at.and_then(|i| labels.get(usize::try_from(i).ok()?)).map(String::as_str),
        };
        crate::a11y_words::popup_said(on, self.picked().is_some())
    }

    /// Bottom first, the pencil's ([EDIT] alone) last.
    pub fn rows(&self) -> &[Vec<i32>] {
        &self.placed.rows
    }
}

pub fn fixed(count: usize, cell: (i32, i32), lift: i32, start: usize, down: bool) -> PopupMenuLayout {
    PopupMenuLayout { count, cell, lift, fixed: Some(FixedMenu { start, at: None, down }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OUTER: Frame = Frame { left: 0, top: 0, right: 1000, bottom: 600 };
    const KEY: Frame = Frame { left: 480, top: 500, right: 520, bottom: 550 };

    // 九键's 2: A B C 2 a b c, the digit first in focus; @ ! " above
    #[test]
    fn a_list_opens_on_its_first_over_the_key() {
        let list = Listed { count: 10, row: 7, first: 3, focus: 3 };
        let keys = KeysLayout::new(list, PopupKeysSize { key_height: 50, lift: 10 }, OUTER, KEY);
        assert_eq!(keys.columns(), 7);
        let mut popup = keys.open(40, KEY);
        assert_eq!((popup.selected, popup.left, popup.top), (Some(3), 360, 390));
        assert!(!popup.moved(500.0, 520.0));
        assert!(popup.moved(530.0, 520.0));
        assert!(popup.picked().is_some_and(|i| i != 3));
        assert!(popup.moved(500.0, 600.0));
        assert_eq!(popup.picked(), None);
    }

    // one row over a key 40 high from its top: the pencil's 25 over it, the list where it was
    #[test]
    fn the_pencil_is_a_row_and_a_half_over_the_top_one_wherever_across() {
        let list = Listed { count: 4, row: 0, first: -1, focus: 0 };
        let size = || PopupKeysSize { key_height: 50, lift: 10 };
        let keys = |on: bool, outer: Frame| KeysLayout::new(list, size(), outer, KEY).pencil(on).open(40, KEY);
        let (mut popup, plain) = (keys(true, OUTER), keys(false, OUTER));
        assert_eq!((popup.top, popup.left), (plain.top - 25, plain.left));
        assert_eq!(popup.rows(), [plain.rows(), &[vec![EDIT]]].concat());
        assert_eq!((popup.selected, popup.picked()), (Some(0), Some(0)));
        popup.moved(500.0, 540.0);
        // a row's way is 30
        for y in [520.0, 505.0, 496.0] {
            assert!(!popup.moved(500.0, y), "{y}");
        }
        assert!(popup.moved(500.0, 494.0));
        assert_eq!((popup.picked(), popup.said(&[])), (Some(EDIT), EDIT_SAID.to_string()));
        assert!(!popup.moved(900.0, 494.0) && !popup.moved(10.0, 300.0) && !popup.moved(500.0, 499.0));
        assert!(popup.moved(500.0, 500.0));
        assert_eq!(popup.picked(), Some(0));
        assert!(popup.moved(500.0, 700.0));
        assert_eq!(popup.picked(), None);

        let mut without = plain;
        without.moved(500.0, 540.0);
        without.moved(500.0, 300.0);
        assert_eq!(without.picked(), Some(0));
        // its room to the px: 10 of lift, a row, its own half
        let above = |top: i32| keys(true, Frame { top, ..OUTER }).rows().len();
        assert_eq!((above(415), above(416)), (2, 1));
        assert_eq!(keys(true, Frame { left: 0, top: 0, right: 0, bottom: 0 }).rows().len(), 1, "not laid out yet");
    }

    #[test]
    fn over_two_rows_the_second_comes_before_the_pencil() {
        let list = Listed { count: 10, row: 7, first: 3, focus: 3 };
        let mut popup =
            KeysLayout::new(list, PopupKeysSize { key_height: 50, lift: 10 }, OUTER, KEY).pencil(true).open(40, KEY);
        assert_eq!(popup.rows().len(), 3);
        popup.moved(500.0, 540.0);
        for (y, pencil) in [(510.0, false), (480.0, false), (466.0, false), (464.0, true)] {
            popup.moved(500.0, y);
            assert_eq!(popup.picked() == Some(EDIT), pencil, "{y}");
        }
    }

    #[test]
    fn the_pencil_is_as_far_from_the_keys_top_as_from_its_bottom() {
        let list = Listed { count: 4, row: 0, first: -1, focus: 0 };
        for y in [501.0, 549.0] {
            let mut popup = KeysLayout::new(list, PopupKeysSize { key_height: 50, lift: 10 }, OUTER, KEY)
                .pencil(true)
                .open(40, KEY);
            popup.moved(500.0, y);
            assert!(!popup.moved(500.0, y - 44.0) && popup.moved(500.0, y - 46.0), "{y}");
            assert_eq!(popup.picked(), Some(EDIT));
        }
    }

    // 九键's 1 at the left edge, its digit with it: upright, one-handed, landscape
    #[test]
    fn every_one_of_eight_marks_is_on_the_keyboard_and_reached() {
        for (width, high, cell, height) in [(1080, 130, 216, 130), (800, 130, 160, 130), (2340, 90, 468, 90)] {
            let outer = Frame { left: 0, top: 0, right: width, bottom: 900 };
            let trigger = Frame { left: width / 6, top: 300, right: width / 6 + width / 5, bottom: 300 + high };
            for (count, row, first) in [(8, 0, -1), (9, 1, 0)] {
                let list = Listed { count, row, first, focus: 0 };
                let keys = KeysLayout::new(list, PopupKeysSize { key_height: height, lift: 10 }, outer, trigger);
                let mut popup = keys.open(cell.min(width / keys.columns() as i32), trigger);
                let (wide, rows) = (cell.min(width / keys.columns() as i32), popup.placed.rows.clone());
                assert!(popup.left >= 0 && popup.left + wide * keys.columns() as i32 <= width && popup.top >= 0);
                // by how far the finger goes from where it pressed, a key a little less than its size
                let (x0, y0, column) = (trigger.left + 10, 310, popup.placed.start.1 as i32);
                popup.moved(x0 as f32, y0 as f32);
                let mut reached: Vec<i32> = Vec::new();
                for (r, row) in rows.iter().enumerate() {
                    for (c, slot) in row.iter().enumerate().filter(|(_, s)| **s >= 0) {
                        let (x, y) = (x0 + wide * 6 / 10 * (c as i32 - column), y0 - height * 6 / 10 * r as i32);
                        assert!(x >= 0 && x < width && y >= 0);
                        popup.moved(x as f32, y as f32);
                        assert_eq!(popup.picked(), Some(*slot));
                        reached.push(*slot);
                    }
                }
                reached.sort_unstable();
                assert_eq!(reached, (0..count as i32).collect::<Vec<_>>());
            }
        }
    }

    #[test]
    fn places_as_the_key_resolver_has_them() {
        let places = |count, row, first, focus| Listed { count, row, first, focus }.places();
        assert_eq!(places(5, 0, -1, 9), (-1, 0));
        assert_eq!(places(5, 0, 2, 0), (-1, 2));
        assert_eq!(places(6, 3, -1, 1), (1, 1));
        assert_eq!(places(6, 3, 4, 1), (1, 4));
        assert_eq!(places(6, 3, 4, 5), (1, 4));
    }

    #[test]
    fn a_menus_greyed_cell_is_shown_but_not_picked() {
        let mut menu = Popup::menu(fixed(4, (100, 100), 120, 3, false), OUTER, KEY, vec![2]);
        assert_eq!((menu.picked(), menu.left, menu.top), (Some(3), 150, 380));
        menu.moved(500.0, 460.0);
        assert!(menu.moved(430.0, 460.0));
        assert_eq!((menu.selected, menu.picked()), (Some(2), None));
    }
}
