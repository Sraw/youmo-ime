// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The long presses and swipes 0.8.0 took from a user's layout, moved once into the user's own settings of those keys,
//! where alone they are set now; never over the user's.

use youmo_scene::keys::key_defaults::item_of;
use youmo_scene::keys::{Commit, Item};
use youmo_scene::layout::user::{self, Written};
use youmo_settings::schema::LONG_TEXT_MAX;

use crate::key_lists::{First, HEADER, ItemMark, KeyLists, UserList};
use crate::shortcut::{KeyCommand, press_of, presses};
use crate::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way};

const MARK: &str = "layouts";

// a setting never stored is its default
fn stored(lists: &str) -> &str {
    if lists.is_empty() { HEADER } else { lists }
}

/// Whether [moved] has nothing to do, the files not to be read.
pub fn done(lists: &str, swipes: &str) -> bool {
    let lists = stored(lists);
    let later = KeyLists::is_version_1(lists) || SwipeSlots::is_later(swipes);
    let Some(l) = KeyLists::parse(lists, true).filter(|_| !later) else { return true };
    l.is_copied(MARK) && SwipeSlots::parse(swipes).is_copied(MARK)
}

/// `key_lists` and `key_swipes` to store together, marked even with nothing moved: a later import's file is not taken
/// up. `layouts`: the texts of the user's, those in use first. None where done before, or of a later version. A backup
/// of 0.8.0 has no mark, so what it brings is moved again.
pub fn moved(lists: &str, swipes: &str, layouts: &[String]) -> Option<(String, String)> {
    if done(lists, swipes) {
        return None;
    }
    let mut to = (KeyLists::parse(stored(lists), true)?, SwipeSlots::parse(swipes));
    let (new_lists, new_swipes) = (!to.0.is_copied(MARK), !to.1.is_copied(MARK));
    to.0.mark_copied(MARK);
    to.1.mark_copied(MARK);
    for layout in layouts.iter().filter_map(|t| user::read(t)) {
        for key in user::written(&layout) {
            let mut next = to.clone();
            put(&mut next, &key, new_lists, new_swipes);
            // past it a backup would not restore them
            let fits = [next.0.serialize(), next.1.serialize()].iter().all(|t| t.len() <= LONG_TEXT_MAX);
            if fits {
                to = next;
            }
        }
    }
    Some((to.0.serialize(), to.1.serialize()))
}

fn put((lists, swipes): &mut (KeyLists, SwipeSlots), key: &Written, new_lists: bool, new_swipes: bool) {
    let users = lists.get(&key.id).is_some();
    let list = list_of(key).filter(|_| new_lists && !users);
    let first = match &list {
        Some(l) => l.first.of(&l.items).map(str::to_string),
        None => key.now.as_ref().and_then(|l| l.first.as_ref()).map(|i| i.text.clone()),
    };
    if let Some(l) = &list {
        lists.put(key.id.clone(), l);
    }
    if !new_swipes || swipes.holds_later(&key.id.0) {
        return;
    }
    let first_up = swipes.orientation() == SwipeOrientation::FirstUp;
    // the user's own first is what the swipe reached before, whatever the file wrote
    let up = key.up.as_ref().filter(|a| !users && first.as_deref() != Some(&item_of(a).text));
    for (action, way) in [(up, Way::of_up(first_up)), (key.down.as_ref(), Way::of_up(!first_up))] {
        if let Some(slot) = action.and_then(|a| slot_of(a))
            && !swipes.is_set_way(&key.id.0, way)
        {
            swipes.set_way(&key.id.0, way, slot);
        }
    }
}

// a long press written on the key was typed in its popup's place; a command cannot be in a list
fn list_of(key: &Written) -> Option<UserList> {
    if let Some(item) = key.long_press.as_ref().map(|a| item_of(a)).filter(textual) {
        return Some(list(&[item], None));
    }
    if key.was == key.now {
        return None;
    }
    let Some(was) = &key.was else { return Some(UserList::off()) };
    let items: Vec<Item> = was.items().into_iter().map(typed).filter(textual).collect();
    let first = was.first.clone().map(typed).filter(textual);
    (!items.is_empty()).then(|| list(&items, first.as_ref()))
}

// a list keeps what an item types, not another text shown for it
fn typed(item: Item) -> Item {
    match &item.commit {
        Commit::Action(a) => a.strip_prefix("commit:").map(Item::new).unwrap_or(item),
        _ => item,
    }
}

fn textual(item: &Item) -> bool {
    !matches!(item.commit, Commit::Action(_)) && !item.text.is_empty()
}

fn list(items: &[Item], first: Option<&Item>) -> UserList {
    let texts: Vec<String> = items.iter().map(|i| i.text.clone()).collect();
    let as_is = items.iter().filter(|i| i.commit == Commit::AsIs).map(|i| (i.text.clone(), ItemMark::AsIs)).collect();
    let first = first.map_or(First::Default, |f| First::to_store(Some(&f.text), &texts));
    UserList { marks: as_is, ..UserList::set(texts, first) }
}

fn slot_of(action: &str) -> Option<SwipeSlot> {
    let named = match action {
        "layout:Symbol" => Some(KeyCommand::Symbols),
        "layout:Number" => Some(KeyCommand::NumberPad),
        "quickphrase" => Some(KeyCommand::QuickInput),
        "lang" => Some(KeyCommand::SwitchInputMethod),
        "ime-picker" => Some(KeyCommand::ChooseInputMethod),
        _ => None,
    };
    let command = |command| SwipeSlot::Command { command, as_text: false, label: None };
    if let Some(c) = named {
        return Some(command(c));
    }
    if let Some(name) = action.strip_prefix("shortcut:") {
        return press_of(name).map(SwipeSlot::Press).or_else(|| KeyCommand::of_key(name).map(command));
    }
    let item = Some(item_of(action)).filter(textual)?;
    let mut chars = item.text.chars();
    let pressed = chars.next().filter(|c| chars.next().is_none() && item.commit == Commit::AsKey && presses(*c));
    Some(pressed.map_or_else(|| SwipeSlot::text(item.text.clone(), false, None), SwipeSlot::Press))
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::keys::KeyId;

    fn file(keys: &str) -> String {
        format!(
            r#"<keyboard xmlns="https://youmo-ime/layout/1" id="mine" name="m" family="letters" based-on="qwerty" columns="10"><row>{keys}</row></keyboard>"#
        )
    }

    fn key(id: &str, does: &str) -> String {
        format!(r#"<key id="{id}" label="{id}" send="{id}" shortcut="mine/{id}" {does}/>"#)
    }

    fn moved_of(lists: &str, swipes: &str, keys: &str) -> (KeyLists, SwipeSlots) {
        let (l, s) = moved(lists, swipes, &[file(keys)]).unwrap();
        (KeyLists::parse(&l, true).unwrap(), SwipeSlots::parse(&s))
    }

    fn items(lists: &KeyLists, id: &str) -> Vec<String> {
        lists.get(&KeyId(id.into())).map(|l| l.items.clone()).unwrap_or_default()
    }

    // @Uat("ST-600")
    #[test]
    fn a_files_long_press_and_swipes_are_the_users_once() {
        let keys = key("q", r#"long-press="Q" swipe-up="1""#)
            + &key("w", r#"swipe-up="layout:Symbol" swipe-down="commit:我们""#)
            + &key("x", r#"long-press="X" swipe-up="z""#)
            + &key("e", "");
        let (lists, swipes) = moved_of("", "", &keys);
        assert_eq!(items(&lists, "mine/q"), ["Q"]);
        assert_eq!(swipes.resolve("mine/q", true), SwipeSlot::text("1".into(), false, None));
        assert_eq!(swipes.resolve("mine/x", true), SwipeSlot::Press('z'));
        let symbols = SwipeSlot::Command { command: KeyCommand::Symbols, as_text: false, label: None };
        assert_eq!(swipes.resolve("mine/w", true), symbols);
        assert_eq!(swipes.resolve("mine/w", false), SwipeSlot::text("我们".into(), false, None));
        assert!(lists.get(&KeyId("mine/e".into())).is_none() && !swipes.is_set("mine/e", true));
        assert_eq!(moved(&lists.serialize(), &swipes.serialize(), &[file(&keys)]), None, "never twice");
    }

    #[test]
    fn a_files_first_leads_the_list_its_swipe_reaches() {
        let (lists, swipes) = moved_of("", "", &key("q", r#"swipe-up="？""#));
        assert_eq!(items(&lists, "mine/q").first().map(String::as_str), Some("？"));
        assert!(!swipes.is_set("mine/q", true), "the swipe is the first's still");
        let listed = r#"<key id="q" label="q" send="q" shortcut="mine/q"><popup from="list"><item text="甲"/><item text="乙" send="commit:乙乙"/></popup></key>"#;
        let (lists, _) = moved_of("", "", listed);
        assert_eq!(items(&lists, "mine/q"), ["甲", "乙乙"]);
    }

    // @Uat("ST-601")
    #[test]
    fn nothing_of_the_users_is_written_over() {
        let keys = key("q", r#"long-press="Q" swipe-up="1" swipe-down="2""#);
        let (lists, swipes) = moved_of("@2\nmine/q\tset\t*\t9", "@1\tfirst-up\nmine/q.down\tcopy", &keys);
        assert_eq!(items(&lists, "mine/q"), ["9"]);
        assert!(!swipes.is_set("mine/q", true), "the swipe reached the user's first before");
        assert!(matches!(swipes.resolve("mine/q", false), SwipeSlot::Command { command: KeyCommand::Copy, .. }));
    }

    #[test]
    fn a_text_of_a_later_version_is_left() {
        assert_eq!(moved("@9\nx", "", &[]), None);
        assert_eq!(moved("", "@9\tfirst-up", &[]), None);
        assert!(moved("", "", &[]).is_some(), "marked with no layout");
    }
}
