// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The editing model of the swipe and long-press settings page, for the pages the platforms draw themselves (Android's,
//! `PopupOverridesFragment`, asks for its keys' actions, `RustKeyPage`). The page reads its settings into [Stored], opens
//! a [SwipePage] on them, and after each action writes back what [SwipePage::stored] now holds. One action is one undo
//! [Step]; the step outlives the page (the user leaves to try the keys and comes back to undo), so the platform keeps
//! [SwipePage::undo_step] and hands it to the next [SwipePage::open].

use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::{DefaultList, FUNCTION, KeyId};
use youmo_scene::rules::key_marks::At;
use youmo_settings::schema::LONG_TEXT_MAX;

use crate::key_lists::{First, KeyLists, UserList};
use crate::key_resolver::KeyEdit;
use crate::pet_stores::PetActions;
use crate::popup_editor::PopupEditor;
use crate::scroll_list_store::{self, ScrollListStore};
use crate::shortcut_pages::FUNCTION_KEYS;
use crate::swipe_slots::{self, SwipeOrientation, SwipeSlot, SwipeSlots, Way};

/// The settings the page edits, as stored: `swipes` is `key_swipes` (empty for none), `lists`
/// `key_lists` (None where not stored), `up`/`down` the two ways' switches, `up_at`/`down_at` where their marks go,
/// `scroll` `scroll_lists`, `pet` `pet_actions`.
#[derive(Clone, Debug, PartialEq)]
pub struct Stored {
    pub swipes: String,
    pub lists: Option<String>,
    pub up: bool,
    pub down: bool,
    pub up_at: At,
    pub down_at: At,
    pub scroll: String,
    pub pet: String,
}

impl Stored {
    // only a step that reset the keyless cards holds them: an edit of a scroll list or the pet takes no step
    fn same(&self, other: &Stored, cards: bool) -> bool {
        self.swipes == other.swipes
            && self.lists == other.lists
            && (self.up, self.down, self.up_at, self.down_at) == (other.up, other.down, other.up_at, other.down_at)
            && (!cards || (self.scroll == other.scroll && self.pet == other.pet))
    }
}

/// One action, to take back.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    before: Stored,
    after: Stored,
    cards: bool,
}

impl Step {
    /// One a platform keeps as its settings `before` and `after`; `cards`: it reset the keyless cards too.
    pub fn of(before: Stored, after: Stored, cards: bool) -> Self {
        Self { before, after, cards }
    }

    /// Whether `now` is still what the step left: changed since elsewhere, undoing would silently undo that too.
    pub fn holds(&self, now: &Stored) -> bool {
        self.after.same(now, self.cards)
    }

    /// What 撤销 writes over `now`, with the page gone too; None where [holds] does not. A step that did not reset the
    /// keyless cards leaves `scroll` and `pet` as they are now.
    pub fn undone(&self, now: &Stored) -> Option<Stored> {
        if !self.holds(now) {
            return None;
        }
        let mut back = self.before.clone();
        if !self.cards {
            back.scroll.clone_from(&now.scroll);
            back.pet.clone_from(&now.pet);
        }
        Some(back)
    }
}

/// The long press half of a key's dialog: `start` and `default` as the key's resolver gave them
/// (`KeyResolver::edit`, `default_of`), `editor` opened on `start` and edited.
pub struct LongPress<'a> {
    pub id: KeyId,
    pub start: &'a KeyEdit,
    pub editor: &'a PopupEditor,
    pub default: Option<&'a DefaultList>,
}

impl LongPress<'_> {
    /// `lists` with this one as it is edited; none where it is as it started.
    pub fn lists(&self, mut lists: KeyLists) -> Option<KeyLists> {
        let LongPress { id, start, editor, default } = self;
        let start_marks: Vec<(String, _)> = start
            .user
            .as_ref()
            .map(|u| u.marks.iter().filter(|(t, _)| start.items.contains(t)).cloned().collect())
            .unwrap_or_default();
        let mut marks = editor.marks();
        let mut kept = start_marks;
        marks.sort_by(|a, b| a.0.cmp(&b.0));
        kept.sort_by(|a, b| a.0.cmp(&b.0));
        if editor.items() == start.items.as_slice() && editor.first() == start.first.as_deref() && marks == kept {
            return None;
        }
        let items = editor.items().to_vec();
        let list = UserList {
            off: false,
            first: First::to_store(editor.first(), &items),
            items,
            marks: editor.marks().into_iter().collect(),
        };
        lists.set(id.clone(), Some(&list), *default);
        Some(lists)
    }
}

/// What 全部重置 says it puts back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResetAllSays {
    /// The long presses, the scroll lists and the pet's gestures.
    All,
    /// A later version's long presses are left: the scroll lists and the pet.
    ScrollLists,
    /// A later version's scroll lists are left.
    LongPresses,
}

#[derive(Clone, Debug)]
pub struct SwipePage {
    now: Stored,
    undo: Option<Step>,
    too_long: bool,
}

impl SwipePage {
    /// `undo`: the step kept from an earlier visit, dropped where something else changed since.
    pub fn open(now: Stored, undo: Option<Step>) -> Self {
        let undo = undo.filter(|s| s.holds(&now));
        Self { now, undo, too_long: false }
    }

    /// The last action was refused: `key_swipes` or `key_lists` would have gone past what a backup restores
    /// ([LONG_TEXT_MAX]), so nothing changed and the page says so.
    pub fn too_long(&self) -> bool {
        self.too_long
    }

    /// What to write back after each action.
    pub fn stored(&self) -> &Stored {
        &self.now
    }

    /// To keep past the page, for the next [open].
    pub fn undo_step(&self) -> Option<&Step> {
        self.undo.as_ref()
    }

    pub fn slots(&self) -> SwipeSlots {
        if self.now.swipes.is_empty() { SwipeSlots::default() } else { SwipeSlots::parse(&self.now.swipes) }
    }

    /// A later version's `key_lists`: read as none, never written over; the long presses are read-only.
    pub fn lists_newer(&self) -> bool {
        self.now.lists.as_deref().is_some_and(KeyLists::newer)
    }

    /// A later version's `key_swipes`: read as the preset, never written over.
    pub fn swipes_newer(&self) -> bool {
        SwipeSlots::is_later(&self.now.swipes)
    }

    /// The user's long presses; none where not stored or a later version's.
    pub fn lists(&self) -> KeyLists {
        self.now.lists.as_deref().and_then(|t| KeyLists::parse(t, true)).unwrap_or_default()
    }

    pub fn scroll_lists(&self) -> ScrollListStore {
        ScrollListStore::parse(&self.now.scroll)
    }

    pub fn can_undo(&self) -> bool {
        self.undo.is_some()
    }

    /// False where there was nothing to take back.
    pub fn undo(&mut self) -> bool {
        self.too_long = false;
        let Some(step) = self.undo.take() else { return false };
        match step.undone(&self.now) {
            Some(back) => {
                self.now = back;
                true
            }
            None => false,
        }
    }

    /// 预设: every slot back to the preset of `orientation`; the ways' places swap with it, so marks stay put.
    pub fn apply_preset(&mut self, orientation: SwipeOrientation) -> bool {
        self.change(false, |p| {
            let mut slots = p.slots();
            let was = slots.orientation();
            slots.apply(orientation);
            p.write_slots(&slots);
            if orientation != was && !p.swipes_newer() {
                p.swap_places();
            }
        })
    }

    /// 全部上下对调: the ways' switches and places swap too, so marks stay put.
    pub fn flip_all(&mut self) -> bool {
        if self.swipes_newer() {
            return false;
        }
        self.change(false, |p| {
            let mut slots = p.slots();
            let functions: Vec<String> = FUNCTION_KEYS.iter().map(|k| function_key(k)).collect();
            slots.flip_all(&functions.iter().map(String::as_str).collect::<Vec<_>>());
            p.write_slots(&slots);
            p.swap_places();
            std::mem::swap(&mut p.now.up, &mut p.now.down);
        })
    }

    /// 多选's 上下对调.
    pub fn flip(&mut self, keys: &[&str]) -> bool {
        self.change_slots(|s| s.flip(keys))
    }

    /// 多选's 设为长按首选 (`slot` First, one way) and 设为空 (Empty, `up` None for both).
    pub fn set_all(&mut self, keys: &[&str], up: Option<bool>, slot: &SwipeSlot) -> bool {
        self.change_slots(|s| s.set_all_ways(keys, up.map(Way::of_up), slot))
    }

    /// 多选's 恢复默认.
    pub fn reset_keys(&mut self, keys: &[&str]) -> bool {
        self.change_slots(|s| s.reset(keys))
    }

    /// Whether a key's dialog offers 重置这个键: a slot of `slot_key` set, a later version's too, or `long_press`'s list.
    pub fn can_reset_key(&self, slot_key: &str, long_press: Option<&KeyId>) -> bool {
        let slots = self.slots();
        let listed = !self.lists_read_only() && long_press.is_some_and(|id| self.lists().get(id).is_some());
        listed || slots.holds_later(slot_key) || Way::ALL.into_iter().any(|w| slots.is_set_way(slot_key, w))
    }

    pub fn reset_key(&mut self, slot_key: &str, long_press: Option<&KeyId>) -> bool {
        self.change(false, |p| {
            if let Some(id) = long_press {
                let mut lists = p.lists();
                lists.reset(std::slice::from_ref(id));
                p.write_lists(&lists);
            }
            let mut slots = p.slots();
            slots.reset(&[slot_key]);
            p.write_slots(&slots);
        })
    }

    /// A key's dialog's OK: the slots of the ways it shows that are not as they were (left and right taken only where
    /// [sideways]), as a later version's command shows as the preset; and, where the key has one, its long press. The list is untouched while the editor holds what it started with, and none is kept
    /// where it equals the key's default.
    pub fn save_key(&mut self, slot_key: &str, ways: Vec<(Way, SwipeSlot)>, long_press: Option<LongPress>) -> bool {
        self.change(false, |p| {
            if let Some(lp) = long_press {
                p.save_list(&lp);
            }
            let mut slots = p.slots();
            for (way, slot) in ways {
                if (way.vertical() || sideways(slot_key)) && slots.resolve_way(slot_key, way) != slot {
                    slots.set_way(slot_key, way, slot);
                }
            }
            p.write_slots(&slots);
        })
    }

    /// Whether 全部重置 has something to put back.
    pub fn can_reset_all(&self) -> bool {
        let scroll = self.scroll_lists();
        (!self.lists_read_only() && !self.lists().lists().is_empty())
            || scroll_defaults::IDS.iter().any(|id| scroll.is_set(id))
            || !PetActions::parse(&self.now.pet).is_empty()
    }

    pub fn reset_all_says(&self) -> ResetAllSays {
        if self.lists_read_only() {
            ResetAllSays::ScrollLists
        } else if self.scroll_lists().newer() {
            ResetAllSays::LongPresses
        } else {
            ResetAllSays::All
        }
    }

    /// 全部重置: the long presses, the scroll lists and the pet's gestures, one step; a later version's are left.
    pub fn reset_all(&mut self) -> bool {
        self.change(true, |p| {
            let mut lists = p.lists();
            lists.clear();
            p.write_lists(&lists);
            let mut scroll = p.scroll_lists();
            if !scroll.newer() {
                scroll.reset(&scroll_defaults::IDS);
                p.now.scroll = scroll.serialize();
            }
            if !PetActions::parse(&p.now.pet).newer() {
                p.now.pet = PetActions::default().serialize();
            }
        })
    }

    /// The scroll lists as `stored` now, before one is edited over them: a keyboard may have moved an item meanwhile.
    pub fn take_scroll(&mut self, stored: &str) {
        self.now.scroll = stored.into();
    }

    /// A scroll list's editor, opened on `scroll_list_store::editing(&self.scroll_lists().get(id))` with
    /// `scroll_list_store::MAX_ITEMS`: its OK, no undo step. False where the list is a later version's or the editor
    /// is empty (OK is not offered then).
    pub fn save_scroll(&mut self, id: &str, editor: &PopupEditor) -> bool {
        let mut store = self.scroll_lists();
        if store.newer() || editor.items().is_empty() {
            return false;
        }
        store.set(id, scroll_list_store::edited(editor.items(), &editor.marks()));
        self.now.scroll = store.serialize();
        true
    }

    /// A scroll list's 恢复默认, no undo step.
    pub fn reset_scroll(&mut self, id: &str) -> bool {
        let mut store = self.scroll_lists();
        if store.newer() {
            return false;
        }
        store.reset(&[id]);
        self.now.scroll = store.serialize();
        true
    }

    /// The pet's gestures as stored.
    pub fn pet_actions(&self) -> PetActions {
        PetActions::parse(&self.now.pet)
    }

    /// What the pet's `gesture` runs, picked on its card: no undo step; false where they are a later version's.
    pub fn set_pet(
        &mut self,
        gesture: crate::pet_stores::Gesture,
        command: Option<crate::shortcut::KeyCommand>,
    ) -> bool {
        let mut actions = self.pet_actions();
        if actions.newer() {
            return false;
        }
        actions.set(gesture, command);
        self.now.pet = actions.serialize();
        true
    }

    /// The items a scroll list's editor shows: commands as `scroll_list_store::command_in` tells.
    pub fn scroll_items(&self, id: &str) -> Vec<ScrollItem> {
        self.scroll_lists().get(id)
    }

    fn lists_read_only(&self) -> bool {
        self.lists_newer()
    }

    fn write_slots(&mut self, slots: &SwipeSlots) {
        let text = slots.serialize();
        // never stored: as the preset, no change
        let same = self.now.swipes.is_empty() && text == SwipeSlots::default().serialize();
        if !self.swipes_newer() && !same {
            self.now.swipes = text;
        }
    }

    fn write_lists(&mut self, lists: &KeyLists) {
        if !self.lists_read_only() {
            self.now.lists = Some(lists.serialize());
        }
    }

    fn save_list(&mut self, lp: &LongPress) {
        if let Some(lists) = lp.lists(self.lists()) {
            self.write_lists(&lists);
        }
    }

    fn swap_places(&mut self) {
        std::mem::swap(&mut self.now.up_at, &mut self.now.down_at);
    }

    fn change_slots(&mut self, edit: impl FnOnce(&mut SwipeSlots)) -> bool {
        self.change(false, |p| {
            let mut slots = p.slots();
            edit(&mut slots);
            p.write_slots(&slots);
        })
    }

    // one step where anything changed; true then (Android shows 已更改 with 撤销)
    fn change(&mut self, cards: bool, edit: impl FnOnce(&mut Self)) -> bool {
        let before = self.now.clone();
        edit(self);
        let grown = |was: &str, now: &str| now.len() > LONG_TEXT_MAX && now.len() > was.len();
        let lists = |s: &Stored| s.lists.clone().unwrap_or_default();
        self.too_long = grown(&before.swipes, &self.now.swipes) || grown(&lists(&before), &lists(&self.now));
        if self.too_long {
            self.now = before;
            return false;
        }
        if before.same(&self.now, cards) {
            return false;
        }
        self.undo = Some(Step { before, after: self.now.clone(), cards });
        true
    }
}

/// Whether a key has a left and a right swipe: it types a character and is no function key (not the comma or stop).
pub fn sideways(slot_key: &str) -> bool {
    swipe_slots::types_a_char(slot_key) && !swipe_slots::is_function(slot_key)
}

/// A function key's slot key, as the page's 功能键 tab names it (`SwipeSlots.functionKey`).
pub fn function_key(name: &str) -> String {
    format!("{FUNCTION}/{name}")
}

#[cfg(test)]
#[path = "swipe_editor_tests.rs"]
mod tests;
