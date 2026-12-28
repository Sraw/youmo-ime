// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A key's popups over it, in window pixels: where a long press's keys, a menu's cells and the preview bubble go, and which
//! of them the finger starts on (ime-core's `PopupLayout`).

use youmo_scene::engine::popups::{EDIT, edit_height};

use crate::notice_place::Frame;
use crate::popup_focus::{Cancel, PopupFocus, own_first};

/// Keys in a row before another is made.
const ROW: usize = 5;

/// Keys up over the trigger, from its top left; `rows` from the bottom, each slot's key, -1 empty, then the pencil's own row
/// ([EDIT] alone, [edit_height] high) where it is there; the finger on
/// `start`'s row and column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placed {
    pub x: i32,
    pub y: i32,
    pub rows: Vec<Vec<i32>>,
    pub start: (usize, usize),
    key: (i32, i32),
}

impl Placed {
    pub fn first(&self) -> i32 {
        self.rows[self.start.0][self.start.1]
    }

    fn focus(&self, cancel: Cancel) -> PopupFocus {
        let mut rows = self.rows.clone();
        if rows.last().is_some_and(|top| *top == [EDIT]) {
            rows.pop();
            return PopupFocus::new(rows, self.start, self.key, cancel).with_pencil();
        }
        PopupFocus::new(rows, self.start, self.key, cancel)
    }
}

/// A long press's `count` keys (one at least) in rows, those from `split` in rows of their own above the others.
/// `in_row`: the key's own among those before `split` (one row), in focus first, the rest round it; -1, the first.
/// `outer` empty: not laid out yet.
#[derive(Clone, Debug)]
pub struct PopupKeysLayout {
    outer: Frame,
    trigger: Frame,
    key_height: i32,
    lift: i32,
    in_row: i32,
    pencil: bool,
    centred: bool,
    /// The columns before the room above asked for more.
    even: usize,
    /// Each group's first key and how many, from the bottom.
    groups: Vec<(usize, usize)>,
    pub columns: usize,
}

/// `lift`: how far above the trigger's top the popup's bottom is.
#[derive(Clone, Copy, Debug)]
pub struct PopupKeysSize {
    pub key_height: i32,
    pub lift: i32,
}

impl PopupKeysLayout {
    pub fn new(outer: Frame, trigger: Frame, size: PopupKeysSize, count: usize, split: usize, in_row: i32) -> Self {
        let PopupKeysSize { key_height, lift } = size;
        // a row of the key's own alone (九键's 1) goes in with the rest, which fill their rows (10 as 5×2, not 9 with a gap
        // over a lone 1)
        let own_row = in_row >= 0 && !(split == 1 && count > 1);
        let at = if own_row || in_row < 0 { split.min(count) } else { count };
        let parts: Vec<(usize, usize)> = [(0, at), (at, count - at)].into_iter().filter(|g| g.1 > 0).collect();
        let evenly = |n: usize| n.div_ceil(n.div_ceil(ROW));
        // the rest no narrower than they would be (a key of one letter would stack its symbols one a row)
        let own = if own_row { parts.first().map_or(0, |g| g.1) } else { 0 };
        // no keys (no caller sends none) still a column, one empty slot: a door's slip is no panic in a keyboard
        let rest = parts.get(own_row as usize..).unwrap_or_default();
        let even = rest.iter().map(|g| evenly(g.1)).fold(own, usize::max).max(1);
        let mut columns = even;
        let above = if is_empty(&outer) { i32::MAX } else { trigger.top - outer.top - lift };
        let rows = |columns: usize| parts.iter().map(|g| g.1.div_ceil(columns)).sum::<usize>() as i32;
        // rows too tall for the room above the key (16 items in landscape): wider rows till they fit
        while rows(columns) * key_height > above && columns < count {
            columns += 1;
        }
        Self { outer, trigger, key_height, lift, in_row, pencil: false, centred: false, even, groups: parts, columns }
    }

    /// With `on` (九键's 1, which shows what pops up), the same keys left to right on every screen: the middle column stays
    /// over the key, the keys narrower where one side has less room, and rows with no room above go on at the lower one's end.
    pub fn centred(self, on: bool) -> Self {
        Self { centred: on, ..self }
    }

    fn middle(&self) -> usize {
        (self.even - 1) / 2
    }

    /// With `on`, the pencil that edits the list over its keys, where there is room for it above them; they stay as they are.
    pub fn pencil(self, on: bool) -> Self {
        Self { pencil: on, ..self }
    }

    /// What its keys share, for the engine to size them.
    pub fn room(&self) -> Option<i32> {
        let Self { outer, trigger, .. } = self;
        if is_empty(outer) {
            return None;
        }
        if !self.centred {
            return Some(outer.width());
        }
        // twice each side of the key's centre, for the half column and the whole ones there
        let (before, after) =
            (trigger.left + trigger.right - 2 * outer.left, 2 * outer.right - trigger.left - trigger.right);
        let (left, all) = (self.middle() as i32, self.columns as i32);
        Some(all * (before / (2 * left + 1)).min(after / (2 * (all - left) - 1)).max(1))
    }

    /// `opens_on`: the key under the finger, its group's first row in focus; -1 as `in_row` says. By the screen's edge the
    /// key's own is at that end, and keys wider than the trigger there are moved in.
    ///
    /// ```text
    ///     ┌───┬───┬───┐
    ///     │   │ 4 │ 5 │
    ///     ├───┼───┼───┤
    ///     │ 3 │ 1 │ 2 │
    ///     └───┴───┴───┘ ─┐lift
    ///         ┌──┐      ─┘
    ///         │a │
    /// ```
    pub fn place(&self, key_width: i32, opens_on: i32) -> Placed {
        let Self { outer, trigger, columns, .. } = self;
        let column = if self.centred { self.middle() } else { first_column(*columns, key_width, outer, trigger) };
        let mut x = (trigger.width() - key_width) / 2 - key_width * column as i32;
        if !is_empty(outer) {
            let most = outer.right - *columns as i32 * key_width;
            x = (trigger.left + x).min(most).max(outer.left) - trigger.left;
        }
        let (mut rows, mut start) = self.filled(*columns, column, opens_on);
        if self.centred && self.even < *columns {
            let (few, at) = self.filled(self.even, column, opens_on);
            let keys: Vec<i32> = few.concat().into_iter().filter(|k| *k >= 0).collect();
            // not where a short row or one above leaves another key in the middle
            if keys.get(column) == Some(&few[at][column]) {
                rows = keys.chunks(*columns).map(|r| [r, &vec![-1; columns - r.len()]].concat()).collect();
                start = 0;
            }
        }
        let mut y = -self.lift - self.key_height * rows.len() as i32;
        let strip = edit_height(self.key_height);
        if self.pencil && !is_empty(outer) && trigger.top + y - strip >= outer.top {
            y -= strip;
            rows.push(vec![EDIT]);
        }
        Placed { x, y, rows, start: (start, column), key: (key_width, self.key_height) }
    }

    // the rows of `columns` round `column`, and the one in focus
    fn filled(&self, columns: usize, column: usize, opens_on: i32) -> (Vec<Vec<i32>>, usize) {
        let order = column_order(columns, column);
        let mut rows = Vec::new();
        let mut start = 0;
        for (g, &(from, n)) in self.groups.iter().enumerate() {
            let opens = usize::try_from(opens_on).ok().and_then(|i| i.checked_sub(from)).filter(|i| *i < n);
            if opens.is_some() {
                start = rows.len();
            }
            // each group round the column in focus, nearest first, its own key first
            let own = opens.or((g == 0).then(|| usize::try_from(self.in_row).ok()).flatten());
            let keys = own.map_or_else(|| (0..n).collect(), |own| own_first(n, own));
            let key = |at: usize| keys.get(at).map_or(-1, |k| (from + k) as i32);
            let count = n.div_ceil(columns);
            rows.extend((0..count).map(|r| order.iter().map(|o| key(r * columns + o)).collect::<Vec<i32>>()));
        }
        if rows.is_empty() {
            rows.push(vec![-1; columns]);
        }
        (rows, start)
    }

    /// Down off the trigger picks none.
    pub fn focus(&self, placed: &Placed) -> PopupFocus {
        placed.focus(Cancel::Below((self.trigger.height() - placed.y) as f32))
    }
}

/// A row of `count` cells `cell` wide and high. `fixed`: cells that stay where they are, the start one over the finger.
#[derive(Clone, Copy, Debug)]
pub struct PopupMenuLayout {
    pub count: usize,
    pub cell: (i32, i32),
    /// Its top above the trigger's.
    pub lift: i32,
    pub fixed: Option<FixedMenu>,
}

/// 编辑菜单's and 选输入法's. Opened by a swipe up, the finger already above the key: back down onto the key cancels it; by a
/// swipe `down`, back up onto it does. `at`: its left and top; None just over the key.
#[derive(Clone, Copy, Debug)]
pub struct FixedMenu {
    pub start: usize,
    pub at: Option<(i32, i32)>,
    pub down: bool,
}

impl PopupMenuLayout {
    pub fn place(&self, outer: &Frame, trigger: &Frame) -> Placed {
        let Self { cell, .. } = *self;
        // no cells, or a start past them (no caller sends either): one empty slot, the start on the last
        let count = self.count.max(1);
        let fixed = self.fixed.map(|f| FixedMenu { start: f.start.min(count - 1), ..f });
        let (x, y, column) = match fixed {
            None => {
                let column = first_column(count, cell.0, outer, trigger);
                ((trigger.width() - cell.0) / 2 - cell.0 * column as i32, -self.lift, column)
            }
            Some(FixedMenu { start, at: Some((left, top)), .. }) => (left - trigger.left, top - trigger.top, start),
            Some(FixedMenu { start, at: None, .. }) => {
                let row = crate::finger_menu::MenuRow {
                    key_center: (trigger.left + trigger.right) >> 1,
                    cell: cell.0,
                    outer: (outer.left, outer.right),
                    count: count as i32,
                    start: start as i32,
                };
                (row.left() - trigger.left, -self.lift, start)
            }
        };
        let order = if fixed.is_some() { (0..count).collect() } else { column_order(count, column) };
        let slot = |o: &usize| if *o < self.count { *o as i32 } else { -1 };
        Placed { x, y, rows: vec![order.iter().map(slot).collect()], start: (0, column), key: cell }
    }

    pub fn focus(&self, placed: &Placed, trigger: &Frame) -> PopupFocus {
        let bottom = (trigger.height() - placed.y) as f32;
        placed.focus(match self.fixed {
            None => Cancel::Below(bottom),
            // a finger going on down from a swipe down is no going back
            Some(f) if f.down => Cancel::Above(bottom),
            // the key's top, the finger above it as it opens
            Some(_) => Cancel::Below(-placed.y as f32),
        })
    }
}

fn is_empty(f: &Frame) -> bool {
    f.left >= f.right || f.top >= f.bottom
}

/// The one nearest the middle that leaves every column inside `outer`, else the one past it least: keys wider than the
/// trigger may leave none that fits.
fn first_column(count: usize, width: i32, outer: &Frame, trigger: &Frame) -> usize {
    let middle = (count - 1) / 2;
    if is_empty(outer) {
        return middle;
    }
    let left = trigger.left + (trigger.width() - width) / 2;
    let (before, after) = (left - outer.left, outer.right - (left + width));
    let past = |c: usize| (width * c as i32 - before).max(width * (count - c - 1) as i32 - after).max(0);
    (0..count).min_by_key(|c| (past(*c), c.abs_diff(middle))).unwrap_or(middle)
}

/// Each column's place in the filling: `first`, then right and left of it by turns, no place past an end.
fn column_order(count: usize, first: usize) -> Vec<usize> {
    let mut columns: Vec<usize> = (0..count).collect();
    columns.sort_by_key(|c| (c.abs_diff(first), *c < first));
    let mut order = vec![0; count];
    for (at, column) in columns.into_iter().enumerate() {
        order[column] = at;
    }
    order
}

/// The preview bubble's left and top: centred over the `key`, its bottom on the key's face's, kept inside the keyboard (a
/// table's roots over A were wider than the half of it left of A). `gap`: a key's bottom margin.
pub fn preview_at(key: &Frame, (width, height): (i32, i32), gap: i32, keyboard: i32) -> (i32, i32) {
    let left = (key.left + key.right - width) / 2;
    let left = if keyboard > width { left.clamp(0, keyboard - width) } else { left };
    (left, key.bottom - height - gap)
}

/// A bubble stays at least so long.
pub const PREVIEW_MS: i64 = 100;

/// How long still to show one last shown `since` ms ago as its key lifts; None: gone now.
pub fn preview_left(since: i64) -> Option<i64> {
    Some(PREVIEW_MS - since).filter(|left| *left > 0)
}

/// One sooner after the last than its motion takes does not move (as a key typed fast).
pub fn preview_moves(since: i64, appear_ms: Option<i32>, going_ms: Option<i32>) -> bool {
    since >= appear_ms.unwrap_or(0).max(going_ms.unwrap_or(0)).into()
}

/// A list's keys as shown, each `mapped` where it [maps].
pub fn labels(items: &[String], symbols_from: usize, as_is: bool, mapped: impl Fn(&str) -> String) -> Vec<String> {
    let shown =
        |(i, item): (usize, &String)| if maps(i, item, symbols_from, as_is) { mapped(item) } else { item.clone() };
    items.iter().enumerate().map(shown).collect()
}

/// Those from `symbols_from` are shown as the engine will type them, so is a mark in the row before them (the 14 keys'
/// corner); letters and digits are as they are, and all of them where committed `as_is`.
pub fn maps(i: usize, item: &str, symbols_from: usize, as_is: bool) -> bool {
    !as_is && (i >= symbols_from || !item.encode_utf16().any(is_letter_or_digit))
}

// `Char.isLetterOrDigit`: no half of a pair is
fn is_letter_or_digit(unit: u16) -> bool {
    use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};
    char::from_u32(unit.into()).is_some_and(|c| {
        c.general_category_group() == GeneralCategoryGroup::Letter
            || c.general_category() == GeneralCategory::DecimalNumber
    })
}

/// One character goes through the engine like any key; anything longer (a word, or "Tab") is committed as text.
pub fn types_as_key(item: &str) -> bool {
    let mut chars = item.chars();
    chars.next().is_some() && chars.next().is_none()
}
