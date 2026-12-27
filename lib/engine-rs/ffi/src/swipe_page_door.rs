// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 按键字符和快捷键's page (`swipe_editor`) for Android's `RustKeyPage`: Kotlin keeps the settings and the step to take back,
//! each call given what is stored now.

use jni_sys::jint;
use youmo_board::key_lists::{ItemMark, UserList};
use youmo_board::key_resolver::KeyEdit;
use youmo_board::popup_editor::PopupEditor;
use youmo_board::swipe_editor::{LongPress, Step, Stored, SwipePage};
use youmo_board::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way};
use youmo_scene::keys::KeyId;

use crate::keys_door::AT;
use crate::policy_door::{In, Out};

impl In<'_> {
    fn stored(&mut self) -> Stored {
        Stored {
            swipes: self.text(),
            lists: self.maybe(),
            up: self.flag(),
            down: self.flag(),
            up_at: AT[self.number() as usize],
            down_at: AT[self.number() as usize],
            scroll: self.text(),
            pet: self.text(),
        }
    }

    fn page(&mut self) -> SwipePage {
        SwipePage::open(self.stored(), None)
    }

    fn way(&mut self) -> Option<Way> {
        Way::of_index(self.number() as i32)
    }
}

impl Out {
    fn stored(self, s: &Stored) -> Self {
        let at = |p| AT.iter().position(|a| *a == p).unwrap_or_default() as i32;
        let o = self.text(&s.swipes).maybe(s.lists.as_deref()).flag(s.up).flag(s.down);
        o.number(at(s.up_at)).number(at(s.down_at)).text(&s.scroll).text(&s.pet)
    }
}

/// `RustKeyPage`'s ops, 1010 to 1018: too long, then the settings as they are after.
pub(crate) fn answer(op: jint, i: &mut In) -> Out {
    if op == 1018 {
        return undone(i);
    }
    let mut page = i.page();
    let keys = |i: &mut In| i.texts();
    fn refs(keys: &[String]) -> Vec<&str> {
        keys.iter().map(String::as_str).collect()
    }
    match op {
        1010 => page.apply_preset(if i.flag() { SwipeOrientation::FirstUp } else { SwipeOrientation::FirstDown }),
        1011 => page.flip_all(),
        1012 => page.flip(&refs(&keys(i))),
        1013 => page.reset_keys(&refs(&keys(i))),
        1014 | 1015 => {
            let slot = if op == 1014 { SwipeSlot::First } else { SwipeSlot::Empty };
            let up = i.way().map(|w| w == Way::Up);
            page.set_all(&refs(&keys(i)), up, &slot)
        }
        1016 => page.reset_key(&i.text(), i.maybe().map(KeyId).as_ref()),
        _ => page.reset_all(),
    };
    said(&page)
}

/// A key's dialog's OK; [editor] the long press's, where the key has one it may change.
pub(crate) fn saved(i: &mut In, editor: Option<&PopupEditor>) -> Out {
    let mut page = i.page();
    let key = i.text();
    let slots = SwipeSlots::parse(&i.text());
    let ways = i.many(In::way).into_iter().flatten().map(|w| (w, slots.resolve_way(&key, w))).collect();
    let Some(editor) = editor else {
        page.save_key(&key, ways, None);
        return said(&page);
    };
    let id = KeyId(i.text());
    let (items, first) = (i.texts(), i.maybe());
    let marks: Vec<(String, ItemMark)> =
        i.many(|i| (i.text(), i.item_mark())).into_iter().filter_map(|(t, m)| Some((t, m?))).collect();
    let start = KeyEdit { items, first, user: Some(UserList { marks, ..Default::default() }) };
    let default = i.default_list();
    page.save_key(&key, ways, Some(LongPress { id, start: &start, editor, default: default.as_ref() }));
    said(&page)
}

fn said(page: &SwipePage) -> Out {
    Out::default().flag(page.too_long()).stored(page.stored())
}

// the step's settings before, after and whether it reset the cards of no keys, then those now: none where something changed them since
fn undone(i: &mut In) -> Out {
    let step = Step::of(i.stored(), i.stored(), i.flag());
    match step.undone(&i.stored()) {
        Some(back) => Out::default().flag(true).stored(&back),
        None => Out::default().flag(false),
    }
}
