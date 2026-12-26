// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A key's long press (or a scroll list) as settings edit it (ime-core's `PopupEditor`): every item alike; one selected, its
//! first, marks moving with items.

use std::collections::{HashMap, HashSet};

use youmo_scene::kt::trim;

use crate::key_lists::{First, ItemMark, can_press, clip, rejects};
use crate::scroll_list_store::command_in;

#[derive(Clone, Debug)]
pub struct PopupEditor {
    items: Vec<String>,
    marks: HashMap<String, ItemMark>,
    first: Option<String>,
    selected: Option<usize>,
    /// Items at most.
    max: usize,
}

impl PopupEditor {
    pub fn new(items: &[String], first: Option<&str>, marks: &[(String, ItemMark)], max: usize) -> Self {
        let items = distinct(items.iter().map(String::as_str));
        let marks = marks.iter().filter(|(t, _)| items.contains(t)).cloned().collect();
        let first = first.map(String::from).filter(|f| items.contains(f));
        Self { items, marks, first, selected: None, max }
    }

    pub fn items(&self) -> &[String] {
        &self.items
    }

    pub fn mark(&self, item: &str) -> Option<ItemMark> {
        self.marks.get(item).copied()
    }

    /// In the items' order.
    pub fn marks(&self) -> Vec<(String, ItemMark)> {
        self.items.iter().filter_map(|i| self.mark(i).map(|m| (i.clone(), m))).collect()
    }

    /// None with no first.
    pub fn first(&self) -> Option<&str> {
        self.first.as_deref()
    }

    pub fn selected(&self) -> Option<usize> {
        self.selected
    }

    fn chosen(&self) -> Option<&String> {
        self.selected.map(|i| &self.items[i])
    }

    /// Selects it, or nothing if it was selected already.
    pub fn tap(&mut self, index: usize) {
        self.selected = Some(index).filter(|i| self.selected != Some(*i) && *i < self.items.len());
    }

    pub fn can_make_first(&self) -> bool {
        self.chosen().is_some_and(|item| Some(item) != self.first.as_ref())
    }

    pub fn can_move_left(&self) -> bool {
        self.selected.is_some_and(|i| i > 0)
    }

    pub fn can_move_right(&self) -> bool {
        self.selected.is_some_and(|i| i + 1 < self.items.len())
    }

    /// One mark per item; 不转中文标点 only on an English mark `keys` convert. A variables item longer than [crate::key_lists::MAX_ITEM] keeps its
    /// mark, or it would be cut.
    pub fn can_mark(&self, mark: ItemMark, keys: &HashSet<String>) -> bool {
        let Some(item) = self.chosen() else { return false };
        let has = self.mark(item);
        if has.is_some_and(|m| m != mark) || has == Some(ItemMark::Variables) && clip(item, None).len() < item.len() {
            return false;
        }
        match mark {
            ItemMark::Variables => command_in(item).is_none(),
            ItemMark::AsIs => can_keep_as_is(item, keys),
            ItemMark::Press => can_press(item),
        }
    }

    /// Or off where it has it.
    pub fn toggle(&mut self, mark: ItemMark) {
        let Some(item) = self.chosen().cloned() else { return };
        match self.mark(&item) {
            Some(m) if m == mark => _ = self.marks.remove(&item),
            Some(_) => {}
            None => _ = self.marks.insert(item, mark),
        }
    }

    pub fn make_first(&mut self) {
        if let Some(item) = self.chosen() {
            self.first = Some(item.clone());
        }
    }

    /// The same items in another order, `first` one of them; what was selected stays selected.
    pub(crate) fn arrange(&mut self, items: Vec<String>, first: Option<String>) {
        let was = self.chosen().cloned();
        self.selected = was.and_then(|w| items.iter().position(|i| *i == w));
        (self.items, self.first) = (items, first);
    }

    pub(crate) fn select(&mut self, item: Option<&str>) {
        self.selected = item.and_then(|item| self.items.iter().position(|i| i == item));
    }

    /// Dragged (or a step left or right): `from` put at `to`; whatever was selected stays selected.
    pub fn shift(&mut self, from: usize, to: usize) {
        if from.max(to) >= self.items.len() {
            return;
        }
        let was = self.chosen().cloned();
        let item = self.items.remove(from);
        self.items.insert(to, item);
        self.selected = self.items.iter().position(|i| Some(i) == was.as_ref());
    }

    /// The selected one; the first, if it was, falls back to the list's first (none with none).
    pub fn delete(&mut self) {
        let Some(at) = self.selected else { return };
        let gone = self.items.remove(at);
        self.marks.remove(&gone);
        if self.first.as_ref() == Some(&gone) {
            self.first = First::Default.of(&self.items).map(String::from);
        }
        // the next item: none left, nothing selected
        self.selected = self.items.len().checked_sub(1).map(|last| at.min(last));
    }

    /// Adds `text`'s items not there yet, up to the most; false when some did not fit. One [too_long_in] is not added,
    /// which the page says before it asks. [ItemMark::Variables]: one item
    /// ([template]), marked whether it holds a variable or not (the user's mark, drawn as 「变量」); [ItemMark::AsIs]: those
    /// [can_keep_as_is]; [ItemMark::Press]: those [can_press]. An unmarked item already there takes `mark`.
    pub fn add(&mut self, text: &str, mark: Option<ItemMark>, keys: &HashSet<String>) -> bool {
        let template = template(text);
        let typed = match mark {
            Some(ItemMark::Variables) => distinct(Some(template.as_str()).filter(|t| !t.is_empty()).into_iter()),
            _ => distinct(tokens(text).filter(|t| !too_long(t))),
        };
        let new: Vec<&String> = typed.iter().filter(|t| !self.items.contains(t)).collect();
        let room = self.max.saturating_sub(self.items.len());
        let fits = new.len() <= room;
        let added: Vec<String> = new.into_iter().take(room).cloned().collect();
        if self.items.is_empty() {
            self.first = added.first().cloned();
        }
        self.items.extend(added);
        if let Some(mark) = mark {
            for item in typed {
                let marks = match mark {
                    ItemMark::Variables => true,
                    ItemMark::AsIs => can_keep_as_is(&item, keys),
                    ItemMark::Press => can_press(&item),
                };
                if marks && self.items.contains(&item) {
                    self.marks.entry(item).or_insert(mark);
                }
            }
        }
        fits
    }
}

fn distinct<'a>(items: impl Iterator<Item = &'a str>) -> Vec<String> {
    let mut seen = HashSet::new();
    items.filter(|i| seen.insert(*i)).map(String::from).collect()
}

/// `text`'s items: apart by whitespace, full-width and no-break spaces too, as typed by accident.
pub fn tokens(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace()
}

/// The first of `text`'s items no list keeps; within longer text a key code is text.
pub fn key_code_in(text: &str) -> Option<&str> {
    tokens(text).find(|t| rejects(t))
}

/// The first item [PopupEditor::add] of `text` leaves out as longer than one may be; none with [ItemMark::Variables],
/// whose one item the field shows cut.
pub fn too_long_in(text: &str, mark: Option<ItemMark>) -> Option<&str> {
    tokens(text).find(|t| mark != Some(ItemMark::Variables) && too_long(t))
}

// a command as `scroll_list_store` marks it off is no text
fn too_long(item: &str) -> bool {
    clip(item, None).len() < item.len() && command_in(item).is_none()
}

/// One character a Chinese punctuation table of `keys` converts.
pub fn can_keep_as_is(text: &str, keys: &HashSet<String>) -> bool {
    text.chars().count() == 1 && keys.contains(text)
}

/// Line breaks as spaces (the field is one line), trimmed, [crate::key_lists::MAX_TEMPLATE] code points at most.
pub fn template(text: &str) -> String {
    let line = text.replace("\r\n", " ").replace(['\n', '\r'], " ");
    clip(trim(&line), Some(ItemMark::Variables)).into()
}
