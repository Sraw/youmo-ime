// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The menus picked by a finger's travel (ime-core's `EditMenuLayout` and `InputMethodMenu`): 编辑菜单 and 选输入法, placed where
//! notices go, not under the finger.

use crate::notice_place::{Place, Slide};
use crate::shortcut::KeyCommand;
use youmo_scene::engine::popups::MenuCell;

/// 编辑菜单: in a fixed order, 粘贴 over the finger's key, learnt without looking.
pub const CELLS: [KeyCommand; 5] =
    [KeyCommand::SelectAll, KeyCommand::Cut, KeyCommand::Copy, KeyCommand::Paste, KeyCommand::Undo];

/// 粘贴's.
pub const START: usize = 3;

/// A password's field gives nothing to copy or cut.
pub fn disabled(command: KeyCommand, password: bool) -> bool {
    password && command.reads_field()
}

/// A menu's cell of [label], what it does [commit] as the shells write it (`command:copy`): an icon as Android's, 选输入法's
/// and what has none in words.
pub fn cell(label: String, commit: &str) -> MenuCell {
    let icon = match commit.strip_prefix("command:").unwrap_or_default() {
        "select_all" => Some("select-all"),
        "cut" => Some("content-cut"),
        "copy" => Some("content-copy"),
        "paste" => Some("content-paste"),
        "undo" => Some("undo"),
        "newline" => Some("enter"),
        "emoji" => Some("emoji"),
        _ => None,
    };
    MenuCell { label, icon: icon.map(Into::into) }
}

/// The cells of a row, each its label and what it does ([cell]).
pub fn cells(labels: Vec<String>, commits: &[String]) -> Vec<MenuCell> {
    let commit = |i: usize| commits.get(i).map_or("", String::as_str);
    labels.into_iter().enumerate().map(|(i, l)| cell(l, commit(i))).collect()
}

/// A row of `count` cells, `start`'s centred over the key, kept within `outer`'s left and right where it fits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MenuRow {
    pub key_center: i32,
    pub cell: i32,
    pub outer: (i32, i32),
    pub count: i32,
    pub start: i32,
}

impl MenuRow {
    pub fn left(&self) -> i32 {
        let left = self.key_center - self.cell / 2 - self.cell * self.start;
        // too narrow a window to fit: its left edge kept, the row's right end cut off
        left.min(self.outer.1 - self.cell * self.count).max(self.outer.0)
    }

    /// Its left and top, where `notice` goes; above `room_top` nothing shows, so over the bar at `bar_middle`. Picking is by
    /// finger travel, not place.
    pub fn place(&self, notice: &Place, room_top: i32, bar_middle: i32) -> (i32, i32) {
        let across = matches!(notice.slide, Slide::Up | Slide::Down);
        let left = if across { self.left() } else { notice.left };
        // over the bar, but not off the view's top either (a bar shorter than a cell, high up)
        let over_bar = || (bar_middle - self.cell / 2).max(room_top);
        (left, if notice.top >= room_top { notice.top } else { over_bar() })
    }
}

/// 选输入法: the `methods` enabled in the list's order, 🌐's, then a cell for 更多… (🌐's long press: other apps' keyboards too).
/// The `current` one's cell is disabled; the finger starts on the one 🌐 would switch to, so a lift straight away is 🌐's tap.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputMethodMenu {
    pub methods: Vec<String>,
    pub start: usize,
    pub current: Option<usize>,
}

impl InputMethodMenu {
    /// At most `fit` cells, two at least. Too many: the current one and those 🌐 reaches after it, wrapping, so the next few
    /// are a step away; the rest through 更多….
    pub fn of(enabled: &[String], current: &str, fit: usize) -> Self {
        let room = fit.max(2) - 1;
        let at = enabled.iter().position(|m| m == current);
        let methods: Vec<String> = match at {
            Some(at) if enabled.len() > room => enabled.iter().cycle().skip(at).take(room).cloned().collect(),
            _ => enabled.iter().take(room).cloned().collect(),
        };
        let cell = |m: &str| methods.iter().position(|s| s == m);
        let next = at.filter(|_| enabled.len() > 1).map(|at| &enabled[(at + 1) % enabled.len()]);
        let start = next.and_then(|n| cell(n)).unwrap_or(methods.len());
        let current = cell(current);
        Self { methods, start, current }
    }

    /// The finger on `to`, where 🌐 goes now ([crate::quick_switch]) when that is not the list's next; one left out of a
    /// full row takes the last method cell, the current one kept.
    pub fn toward(mut self, to: Option<&str>) -> Self {
        let Some(to) = to else { return self };
        let at = match self.methods.iter().position(|m| m == to) {
            Some(at) => at,
            None => {
                let Some(last) = (0..self.methods.len()).rev().find(|&i| Some(i) != self.current) else { return self };
                self.methods[last] = to.into();
                last
            }
        };
        self.start = at;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_edit_cell_has_an_icon_the_app_draws_and_a_method_its_name() {
        for c in CELLS {
            let icon = cell("x".into(), &format!("command:{}", c.key())).icon.unwrap();
            assert!(youmo_scene::icons::COMMANDS.contains(&icon.as_str()), "{icon}");
        }
        assert_eq!(cell("拼音".into(), "method:engine-pinyin").icon, None);
        assert_eq!(cell("更多…".into(), "command:choose_input_method").icon, None);
    }

    fn list(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn toward_moves_the_finger_to_where_the_globe_goes() {
        let all = list(&["pinyin", "english", "wubi"]);
        let menu = InputMethodMenu::of(&all, "pinyin", 4).toward(Some("wubi"));
        assert_eq!((menu.methods, menu.start, menu.current), (all.clone(), 2, Some(0)));
        assert_eq!(InputMethodMenu::of(&all, "pinyin", 4).toward(None), InputMethodMenu::of(&all, "pinyin", 4));
    }

    #[test]
    fn toward_one_left_out_takes_the_last_cell() {
        let all = list(&["pinyin", "english", "wubi", "stroke", "cangjie"]);
        let menu = InputMethodMenu::of(&all, "pinyin", 4).toward(Some("cangjie"));
        assert_eq!(menu.methods, list(&["pinyin", "english", "cangjie"]));
        assert_eq!((menu.start, menu.current), (2, Some(0)));
    }
}
