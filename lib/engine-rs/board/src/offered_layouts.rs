// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which of the user's layouts each slot's keyboard choice lists (ime-core's `OfferedLayouts`: ⋯ → 切键盘, an input method's
//! 键盘): those 用在… turned on for it, its current one whatever is stored. Stored as [HEADER] then a line a slot, `pinyin id
//! id…`.

use youmo_scene::kt::trim;

use crate::custom_layouts::valid_id;
use crate::im_keyboards::{self, Chosen, CustomChoice, ImKeyboard, SLOTS, im_of, slot};

pub const HEADER: &str = "@1";

// SLOTS' stored names, never the engine's ids, which may be renamed
const NAMES: [&str; 4] = ["pinyin", "shuangpin", "english", "table"];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OfferedLayouts {
    // as SLOTS
    slots: [Vec<String>; 4],
    // a later version's slot under this head, written back as it was
    unknown: Vec<String>,
}

fn index(slot: &str) -> Option<usize> {
    SLOTS.iter().position(|s| *s == slot)
}

impl OfferedLayouts {
    pub fn of(&self, slot: &str) -> &[String] {
        index(slot).map_or(&[], |i| &self.slots[i])
    }

    fn lists(&self, slot: &str, id: &str) -> bool {
        self.of(slot).iter().any(|i| i == id)
    }

    pub fn add(&mut self, slot: &str, id: &str) {
        if let Some(i) = index(slot).filter(|_| !self.lists(slot, id)) {
            self.slots[i].push(id.into());
        }
    }

    pub fn remove(&mut self, slot: &str, id: &str) {
        if let Some(i) = index(slot) {
            self.slots[i].retain(|i| i != id);
        }
    }

    /// Deleted, or a file new under an id left behind (a restore that could not bring its file): on nowhere.
    pub fn remove_anywhere(&mut self, id: &str) {
        SLOTS.iter().for_each(|slot| self.remove(slot, id));
    }

    /// Those of `all` (in its order) `im`'s keyboard choice lists: on for it, or its current one. Not held to
    /// [im_keyboards::usable].
    pub fn listed<'a>(&self, im: &str, chosen: &Chosen, all: &'a [CustomChoice]) -> Vec<&'a CustomChoice> {
        let current = chosen.layout_of(im);
        all.iter().filter(|c| self.lists(slot(im), &c.id) || current == Some(&c.id)).collect()
    }

    /// 用在：… under `id`'s card, and 用在…'s ticks: the slots listing it now (`layout` None: one that does not read).
    pub fn used_by(&self, chosen: &Chosen, id: &str, layout: Option<&CustomChoice>, scheme: &str) -> Vec<&'static str> {
        let usable = |im: &str| layout.is_some_and(|l| im_keyboards::usable(im, l, scheme));
        let used = |slot: &&str| {
            let im = im_of(slot);
            chosen.layout_of(im) == Some(id) || (self.lists(slot, id) && usable(im))
        };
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
            match NAMES.iter().position(|n| *n == name) {
                Some(i) => words.filter(|id| valid_id(id)).for_each(|id| out.add(SLOTS[i], id)),
                None => out.unknown.push(line.into()),
            }
        }
        Some(out)
    }

    /// Before any was stored (an upgrade, an older backup restored): each slot's current one alone.
    pub fn migrate(chosen: &Chosen) -> Self {
        let mut out = Self::default();
        for slot in SLOTS {
            if let Some(id) = chosen.layout_of(im_of(slot)).filter(|id| valid_id(id)) {
                out.add(slot, id);
            }
        }
        out
    }

    pub fn read(text: &str, chosen: &Chosen) -> Self {
        Self::parse(text).unwrap_or_else(|| Self::migrate(chosen))
    }
}
