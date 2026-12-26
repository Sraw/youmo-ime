// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which of the user's layouts each slot's keyboard choice lists (ime-core's `OfferedLayouts`: ⋯ → 切键盘, an input method's
//! 键盘): those 用在… turned on for it, its current one whatever is stored. Stored as [HEADER] then a line a slot, `pinyin id
//! id…`; a table's own line, `cangjie id…`, once it differs from the tables' one.

use youmo_engine::runtime::im;
use youmo_scene::kt::trim;

use crate::custom_layouts::valid_id;
use crate::im_keyboards::{self, Chosen, CustomChoice, ImKeyboard, SLOTS, TABLE};

pub const HEADER: &str = "@1";

/// Whose lists are stored as up to 0.8.0, the tables' one with them; a table's own are beside.
const LISTS: [&str; 4] = [im::PINYIN, im::SHUANGPIN, im::ENGLISH, TABLE];

// LISTS' stored names, never the engine's ids, which may be renamed
const NAMES: [&str; 4] = ["pinyin", "shuangpin", "english", "table"];

// a table alone; 0.8.0 keeps such a line as it was written
const TABLES: [(&str, &str); 5] = [
    (im::WUBI, "wubi"),
    (im::CANGJIE, "cangjie"),
    (im::ZIRANMA, "ziranma"),
    (im::ERBI, "erbi"),
    (im::WUBI_PINYIN, "wubipinyin"),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfferedLayouts {
    // as LISTS
    slots: [Vec<String>; 4],
    // as TABLES, None: the tables' one
    tables: [Option<Vec<String>>; 5],
    // a later version's slot under this head, written back as it was
    unknown: Vec<String>,
}

fn index(slot: &str) -> Option<usize> {
    LISTS.iter().position(|s| *s == slot)
}

fn table(slot: &str) -> Option<usize> {
    TABLES.iter().position(|(im, _)| *im == slot)
}

impl OfferedLayouts {
    /// `slot`: one of [SLOTS], or [TABLE].
    pub fn of(&self, slot: &str) -> &[String] {
        let Some(i) = table(slot) else { return index(slot).map_or(&[], |i| &self.slots[i]) };
        self.tables[i].as_deref().unwrap_or_else(|| self.of(TABLE))
    }

    fn lists(&self, slot: &str, id: &str) -> bool {
        self.of(slot).iter().any(|i| i == id)
    }

    // a table's own from here on
    fn list(&mut self, slot: &str) -> Option<&mut Vec<String>> {
        let Some(i) = table(slot) else { return index(slot).map(|i| &mut self.slots[i]) };
        let shared = self.of(slot).to_vec();
        Some(self.tables[i].get_or_insert(shared))
    }

    pub fn add(&mut self, slot: &str, id: &str) {
        if !self.lists(slot, id)
            && let Some(list) = self.list(slot)
        {
            list.push(id.into());
        }
    }

    pub fn remove(&mut self, slot: &str, id: &str) {
        if self.lists(slot, id)
            && let Some(list) = self.list(slot)
        {
            list.retain(|i| i != id);
        }
    }

    /// Deleted, or a file new under an id left behind (a restore that could not bring its file): on nowhere.
    pub fn remove_anywhere(&mut self, id: &str) {
        self.slots.iter_mut().chain(self.tables.iter_mut().flatten()).for_each(|list| list.retain(|i| i != id));
    }

    /// Those of `all` (in its order) `im`'s keyboard choice lists: on for it, or its current one. Not held to
    /// [im_keyboards::usable].
    pub fn listed<'a>(&self, im: &str, chosen: &Chosen, all: &'a [CustomChoice]) -> Vec<&'a CustomChoice> {
        let current = chosen.layout_of(im);
        all.iter().filter(|c| self.lists(im, &c.id) || current == Some(&c.id)).collect()
    }

    /// 用在：… under `id`'s card, and 用在…'s ticks: the slots listing it now (`layout` None: one that does not read).
    pub fn used_by(&self, chosen: &Chosen, id: &str, layout: Option<&CustomChoice>, scheme: &str) -> Vec<&'static str> {
        let usable = |im: &str| layout.is_some_and(|l| im_keyboards::usable(im, l, scheme));
        let used = |im: &&str| chosen.layout_of(im) == Some(id) || (self.lists(im, id) && usable(im));
        SLOTS.into_iter().filter(used).collect()
    }

    /// 用在… confirmed for `layout` over `asked` with `ticked` on: one ticked anew is on and used; one left ticked stays as
    /// it is; one unticked is off, back on its base where it was in use. `ask` (an import's question): only adds. What
    /// each slot's keyboard is to be set to ([ImKeyboard::Custom]: `layout`).
    pub fn after_ticks<'a>(
        &mut self,
        chosen: &Chosen,
        layout: &CustomChoice,
        scheme: &str,
        asked: &[&'a str],
        ticked: &[&str],
        ask: bool,
    ) -> Vec<(&'a str, ImKeyboard)> {
        let before = self.used_by(chosen, &layout.id, Some(layout), scheme);
        let mut keyboards = Vec::new();
        for &slot in asked {
            let was = before.contains(&slot) && !ask;
            let to = if ticked.contains(&slot) {
                // its current one not stored (a stale backup's): kept listed once it is left
                self.add(slot, &layout.id);
                (!was).then_some(ImKeyboard::Custom)
            } else if was {
                self.remove(slot, &layout.id);
                im_keyboards::ticked(chosen, slot, layout, false, scheme)
            } else {
                None
            };
            keyboards.extend(to.map(|k| (slot, k)));
        }
        keyboards
    }

    pub fn serialize(&self) -> String {
        let mut out = HEADER.to_owned();
        for (name, ids) in NAMES.iter().zip(&self.slots).filter(|(_, ids)| !ids.is_empty()) {
            out += &format!("\n{name} {}", ids.join(" "));
        }
        // a list of its own that is empty is not the tables' one
        for ((_, name), ids) in TABLES.iter().zip(&self.tables).filter_map(|(t, ids)| Some((t, ids.as_ref()?))) {
            out += &format!("\n{}", [&[name.to_string()], &ids[..]].concat().join(" "));
        }
        for line in &self.unknown {
            out += &format!("\n{line}");
        }
        out
    }

    /// None where nothing is stored or under another head (a later version's backup): [migrate](Self::migrate)d then, and
    /// written as [HEADER] at the next change. An id no file can have is dropped.
    pub fn parse(text: &str) -> Option<Self> {
        let mut lines = text.split('\n').map(trim);
        if lines.next() != Some(HEADER) {
            return None;
        }
        let mut out = Self::default();
        for line in lines {
            let mut words = line.split(' ').filter(|w| !w.is_empty());
            let Some(name) = words.next() else { continue };
            let ids = words.filter(|id| valid_id(id));
            if let Some(i) = NAMES.iter().position(|n| *n == name) {
                ids.for_each(|id| out.add(LISTS[i], id));
            } else if let Some(i) = TABLES.iter().position(|(_, n)| *n == name) {
                let own = out.tables[i].get_or_insert_default();
                ids.for_each(|id| {
                    if own.iter().all(|i| i != id) {
                        own.push(id.into());
                    }
                });
            } else {
                out.unknown.push(line.into());
            }
        }
        Some(out)
    }

    /// Before any was stored (an upgrade, an older backup restored): each slot's current one alone.
    pub fn migrate(chosen: &Chosen) -> Self {
        let mut out = Self::default();
        // the tables' one first: a table still on it is listed by it
        for slot in [TABLE].into_iter().chain(SLOTS) {
            if let Some(id) = chosen.layout_of(slot).filter(|id| valid_id(id)) {
                out.add(slot, id);
            }
        }
        out
    }

    pub fn read(text: &str, chosen: &Chosen) -> Self {
        Self::parse(text).unwrap_or_else(|| Self::migrate(chosen))
    }
}
