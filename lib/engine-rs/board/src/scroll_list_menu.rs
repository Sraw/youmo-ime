// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A scroll column's long press menu (ime-core's `ScrollListMenu`): what it offers and what a pick does.

use youmo_scene::keys::scroll_defaults::ScrollItem;

use crate::scroll_list_store::ScrollListStore;

/// On `item`, `index` of `list` when it opened. Every pick checks `item` is still at `index`: the menu stays open after
/// the finger lifts, and the list may change meanwhile (another field's list, settings saved elsewhere).
#[derive(Clone, Debug, PartialEq)]
pub struct ScrollListMenu {
    pub list: String,
    pub index: usize,
    pub item: ScrollItem,
}

/// In the order shown: removing last, as the clipboard's menu has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    ToFront,
    Edit,
    Remove,
}

/// `enabled` false: shown faded, where nothing may be written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub op: Op,
    pub enabled: bool,
}

impl ScrollListMenu {
    /// One doing nothing left out: no `ToFront` for the first, no `Remove` for the only one. `read_only` (a later
    /// version's lists, or not yet unlocked): all three, none enabled, or the user would not know why no menu came.
    /// None where `item` is no longer at `index`.
    pub fn entries(&self, store: &ScrollListStore, read_only: bool) -> Option<Vec<Entry>> {
        let items = store.get(&self.list);
        if items.get(self.index) != Some(&self.item) {
            return None;
        }
        let does = |op: &Op| match op {
            Op::ToFront => self.index > 0,
            Op::Edit => true,
            Op::Remove => items.len() > 1,
        };
        let ops = [Op::ToFront, Op::Edit, Op::Remove].into_iter().filter(|op| read_only || does(op));
        Some(ops.map(|op| Entry { op, enabled: !read_only }).collect())
    }

    /// `op` done on `store`, and how to undo it; None, nothing done, where the column no longer `shows` `list`, `item`
    /// moved, or `op` is not one [ScrollListMenu::entries] offers. `Edit` changes nothing here.
    pub fn change(&self, store: &mut ScrollListStore, shows: Option<&str>, op: Op, read_only: bool) -> Option<Undo> {
        if shows != Some(&self.list) || read_only || store.newer() {
            return None;
        }
        self.entries(store, false)?.iter().find(|e| e.op == op)?;
        let before = store.stored(&self.list);
        match op {
            Op::ToFront => store.to_front(&self.list, self.index),
            Op::Remove => store.remove(&self.list, self.index),
            Op::Edit => return None,
        }
        Some(Undo { list: self.list.clone(), before, after: store.stored(&self.list) })
    }
}

/// `list`'s stored items, hidden commands included, `before` and `after` a change.
#[derive(Clone, Debug, PartialEq)]
pub struct Undo {
    pub list: String,
    pub before: Vec<ScrollItem>,
    pub after: Vec<ScrollItem>,
}

impl Undo {
    /// `before` again, every item where it was; false, nothing done, where the list changed since.
    pub fn undo(&self, store: &mut ScrollListStore, read_only: bool) -> bool {
        let same = !read_only && !store.newer() && store.stored(&self.list) == self.after;
        if same {
            store.restore(&self.list, self.before.clone());
        }
        same
    }
}
