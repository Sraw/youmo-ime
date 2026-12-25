// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The long presses and swipes 0.8.0 took from a user's layout, moved once into the user's own settings of those keys,
//! where alone they are set now; never over the user's.

use youmo_scene::keys::key_defaults::item_of;
use youmo_scene::keys::{Commit, Item, KeyId};
use youmo_scene::layout::user::{self, Written};
use youmo_settings::schema::LONG_TEXT_MAX;

use crate::key_lists::{First, HEADER, ItemMark, KeyLists, UserList};
use crate::shortcut::{KeyCommand, press_of, presses};
use crate::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots, Way, preset_of, way_name};
use std::collections::HashSet;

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
/// up. `layouts`: the texts of the user's, those in use first; what is past [MOVED_MAX] stays behind. None where done
/// before, or of a later version. A backup of 0.8.0 has no mark, so what it brings is moved again.
pub fn moved(lists: &str, swipes: &str, layouts: &[String]) -> Option<(String, String)> {
    if done(lists, swipes) {
        return None;
    }
    let mut to = Moving::new(KeyLists::parse(stored(lists), true)?, SwipeSlots::parse(swipes));
    // one at a time: a full text reads no more of them
    layouts.iter().filter_map(|t| user::read(t)).flat_map(|l| user::written(&l)).all(|key| to.put(&key));
    let Moving { mut lists, mut swipes, more_lists, more_ways, .. } = to;
    lists.add_new(more_lists);
    swipes.add_new(more_ways);
    lists.mark_copied(MARK);
    swipes.mark_copied(MARK);
    Some((lists.serialize(), swipes.serialize()))
}

/// The most bytes a text has after it: the rest of what a backup carries is left for the user's own.
const MOVED_MAX: usize = LONG_TEXT_MAX - (16 << 10);

/// The two texts and what is to be added, hashed and counted: 100 layouts of 300 keys are 30,000 keys.
struct Moving {
    lists: KeyLists,
    swipes: SwipeSlots,
    new_lists: bool,
    new_swipes: bool,
    listed: HashSet<KeyId>,
    ways: HashSet<String>,
    later: HashSet<String>,
    more_lists: Vec<(KeyId, UserList)>,
    more_ways: Vec<(String, SwipeSlot)>,
    // no less than they come to
    lists_len: usize,
    swipes_len: usize,
}

impl Moving {
    fn new(lists: KeyLists, swipes: SwipeSlots) -> Self {
        let (ways, later) = swipes.taken();
        Self {
            new_lists: !lists.is_copied(MARK),
            new_swipes: !swipes.is_copied(MARK),
            listed: lists.lists().iter().map(|(id, _)| id.clone()).collect(),
            lists_len: lists.serialize().len() + lists.lists().iter().map(|(_, l)| l.items.len()).sum::<usize>(),
            swipes_len: swipes.serialize().len(),
            more_lists: Vec::new(),
            more_ways: Vec::new(),
            ways,
            later,
            lists,
            swipes,
        }
    }

    /// False, and nothing of it added, where it no longer fits.
    fn put(&mut self, key: &Written) -> bool {
        let users = self.listed.contains(&key.id);
        let list = list_of(key).filter(|_| self.new_lists && !users);
        let ways = self.ways_of(key, users, list.as_ref());
        let lists_len = self.lists_len + list.as_ref().map_or(0, |l| list_len(&key.id, l));
        let swipes_len = self.swipes_len + ways_len(&ways);
        if lists_len > MOVED_MAX || swipes_len > MOVED_MAX {
            return list.is_none() && ways.is_empty();
        }
        (self.lists_len, self.swipes_len) = (lists_len, swipes_len);
        if let Some(l) = list {
            self.listed.insert(key.id.clone());
            self.more_lists.push((key.id.clone(), l));
        }
        self.ways.extend(ways.iter().map(|(name, _)| name.clone()));
        self.more_ways.extend(ways);
        true
    }

    fn ways_of(&self, key: &Written, users: bool, list: Option<&UserList>) -> Vec<(String, SwipeSlot)> {
        if !self.new_swipes || self.later.contains(&key.id.0) {
            return Vec::new();
        }
        let first = match list {
            Some(l) => l.first.of(&l.items).map(str::to_string),
            None => key.now.as_ref().and_then(|l| l.first.as_ref()).map(|i| i.text.clone()),
        };
        let orientation = self.swipes.orientation();
        let first_up = orientation == SwipeOrientation::FirstUp;
        // the user's own first is what the swipe reached before, whatever the file wrote
        let up = key.up.as_ref().filter(|a| !users && first.as_deref() != Some(&item_of(a).text));
        [(up, Way::of_up(first_up)), (key.down.as_ref(), Way::of_up(!first_up))]
            .into_iter()
            .filter_map(|(action, way)| {
                let (name, slot) = (way_name(&key.id.0, way), slot_of(action?)?);
                (!self.ways.contains(&name) && slot != preset_of(&key.id.0, way, orientation)).then_some((name, slot))
            })
            .collect()
    }
}

// a mark on any item of any list puts a byte before every one
fn list_len(id: &KeyId, list: &UserList) -> usize {
    KeyLists::new([(id.clone(), list.clone())]).serialize().len() - HEADER.len() + list.items.len()
}

fn ways_len(ways: &[(String, SwipeSlot)]) -> usize {
    let mut alone = SwipeSlots::default();
    let empty = alone.serialize().len();
    alone.add_new(ways.to_vec());
    alone.serialize().len() - empty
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

    // the keys of layout [n], each with a long press and a swipe of its own
    fn many(n: usize, keys: usize) -> String {
        let row: String = (0..keys)
            .map(|k| {
                format!(r#"<key id="k{k}" label="k" send="k" shortcut="l{n}/k{k}" long-press="commit:长{k}" swipe-up="commit:上{k}"/>"#)
            })
            .collect();
        file(&row)
    }

    // @Uat("ST-603")
    #[test]
    fn ten_full_layouts_are_moved_whole_and_the_user_can_add_more() {
        let texts: Vec<String> = (0..10).map(|n| many(n, 300)).collect();
        let (lists, swipes) = moved("", "", &texts).unwrap();
        let (l, s) = (KeyLists::parse(&lists, true).unwrap(), SwipeSlots::parse(&swipes));
        assert_eq!((l.lists().len(), s.keys().len()), (3000, 3000));
        assert!(lists.len().max(swipes.len()) <= MOVED_MAX, "{} {}", lists.len(), swipes.len());
    }

    // @Uat("ST-603")
    #[test]
    fn past_the_room_the_layouts_in_use_are_moved_and_the_users_own_still_fit() {
        let texts: Vec<String> = (0..40).map(|n| many(n, 300)).collect();
        let (lists, swipes) = moved("@2\nfull/q\tset\t*\t9", "", &texts).unwrap();
        let (l, s) = (KeyLists::parse(&lists, true).unwrap(), SwipeSlots::parse(&swipes));
        for n in 0..10 {
            for k in [0, 299] {
                assert_eq!(items(&l, &format!("l{n}/k{k}")), [format!("长{k}")]);
                assert!(s.is_set(&format!("l{n}/k{k}"), true));
            }
        }
        assert_eq!(items(&l, "full/q"), ["9"]);
        assert!(l.get(&KeyId("l39/k0".into())).is_none());
        for text in [&lists, &swipes] {
            assert!(text.len() <= MOVED_MAX && text.contains("#copied\tlayouts"), "{}", text.len());
        }
        // short of it by the byte an item kept for a mark
        assert!(lists.len().max(swipes.len()) > MOVED_MAX - 6000, "filled: {} {}", lists.len(), swipes.len());
    }

    #[test]
    #[ignore = "a measurement: cargo test --release -p youmo-board --lib -- --ignored --nocapture what_the_move_costs"]
    fn what_the_move_costs() {
        for keys in [40, 300] {
            for n in [1, 5, 100] {
                let texts: Vec<String> = (0..n).map(|n| many(n, keys)).collect();
                let from = std::time::Instant::now();
                let (lists, swipes) = moved("", "", &texts).unwrap();
                let took = from.elapsed();
                let from = std::time::Instant::now();
                assert!(done(&lists, &swipes));
                let read = from.elapsed();
                let slots = SwipeSlots::parse(&swipes);
                let from = std::time::Instant::now();
                (0..1000).for_each(|_| drop(std::hint::black_box(slots.resolve("none/none", true))));
                let press = from.elapsed() / 1000;
                println!(
                    "{n} of {keys}: {took:?}, {} {} bytes, read {read:?}, a key's swipe {press:?}",
                    lists.len(),
                    swipes.len()
                );
            }
        }
    }
}
