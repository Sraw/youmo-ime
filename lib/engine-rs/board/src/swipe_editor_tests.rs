// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

// The answers are Android's: PopupOverridesFragmentTest and ScrollListStoreTest, the same steps through the model.
use std::collections::HashSet;

use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::{DefaultList, Item, KeyId};
use youmo_scene::rules::key_marks::At;

use super::*;
use crate::key_lists::{ItemMark, UserList};
use crate::key_resolver::KeyEdit;
use crate::pet_stores::{Gesture, PetActions};
use crate::popup_editor::PopupEditor;
use crate::scroll_list_store::{self, MAX_ITEMS, ScrollListStore};
use crate::shortcut::KeyCommand;
use crate::swipe_slots::{SwipeOrientation, SwipeSlot, SwipeSlots};

fn fresh() -> Stored {
    Stored {
        swipes: String::new(),
        lists: None,
        up: true,
        down: true,
        up_at: At::TopLeft,
        down_at: At::TopRight,
        scroll: String::new(),
        pet: String::new(),
    }
}

fn page(stored: Stored) -> SwipePage {
    SwipePage::open(stored, None)
}

fn text(t: &str) -> ScrollItem {
    ScrollItem::Text { text: t.into(), as_is: false }
}

fn stored_list(p: &SwipePage, id: &str) -> Option<UserList> {
    p.lists().get(&KeyId::of(id)).cloned()
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn flipping_all_swaps_the_ways_and_their_places() {
    let mut p = page(fresh());
    assert!(p.flip_all());
    assert_eq!(SwipeOrientation::FirstDown, p.slots().orientation());
    let select_all = SwipeSlot::Command { command: KeyCommand::SelectAll, as_text: false, label: None };
    assert_eq!(select_all, p.slots().resolve("full/a", true));
    assert_eq!((At::TopRight, At::TopLeft), (p.stored().up_at, p.stored().down_at));
    p.flip_all();
    assert_eq!(SwipeSlots::default(), p.slots());
    assert_eq!((At::TopLeft, At::TopRight), (p.stored().up_at, p.stored().down_at));
}

#[test]
fn flipping_all_swaps_the_ways_switches() {
    let mut p = page(Stored { down: false, ..fresh() });
    p.flip_all();
    assert_eq!((false, true), (p.stored().up, p.stored().down));
}

#[test]
fn a_preset_resets_every_key_and_can_be_taken_back() {
    let mut slots = SwipeSlots::default();
    slots.set("full/q", false, SwipeSlot::text("Q".into(), false, None));
    let mut p = page(Stored { swipes: slots.serialize(), ..fresh() });
    let edited = p.slots();
    assert!(p.apply_preset(SwipeOrientation::FirstDown));
    let mut preset = SwipeSlots::default();
    preset.apply(SwipeOrientation::FirstDown);
    assert_eq!(preset, p.slots());
    assert_eq!(
        (At::TopRight, At::TopLeft),
        (p.stored().up_at, p.stored().down_at),
        "a new orientation swaps the places"
    );
    assert!(p.undo());
    assert_eq!(edited, p.slots());
    assert!(!p.can_undo());
}

#[test]
fn the_step_back_outlives_the_page() {
    let mut p = page(fresh());
    p.flip_all();
    let step = p.undo_step().cloned();
    let mut again = SwipePage::open(p.stored().clone(), step.clone());
    assert!(again.can_undo());
    again.undo();
    assert_eq!(SwipeSlots::default(), again.slots());
    // with no page at all, as Android's snackbar after the page is left
    let back = step.unwrap().undone(p.stored()).unwrap();
    assert_eq!(fresh(), back);
}

#[test]
fn a_step_changed_since_elsewhere_is_no_longer_taken_back() {
    let mut p = page(fresh());
    p.flip_all();
    let flipped = p.stored().clone();
    let step = p.undo_step().cloned();
    let elsewhere = Stored { down: false, ..flipped.clone() };
    assert_eq!(None, step.as_ref().unwrap().undone(&elsewhere));
    let mut again = SwipePage::open(elsewhere.clone(), step);
    assert!(!again.can_undo());
    assert!(!again.undo());
    assert_eq!(&elsewhere, again.stored());
}

#[test]
fn selected_keys_are_set_at_once() {
    let mut p = page(fresh());
    let keys = ["full/q", "full/w"];
    p.set_all(&keys, None, &SwipeSlot::Empty);
    for key in keys {
        for up in [true, false] {
            assert_eq!(SwipeSlot::Empty, p.slots().resolve(key, up));
        }
    }
    assert_eq!(SwipeSlot::First, p.slots().resolve("full/e", true), "others as they were");
    p.flip(&keys);
    assert_eq!(SwipeSlot::Empty, p.slots().resolve("full/q", true));
    p.set_all(&keys, Some(false), &SwipeSlot::First);
    assert_eq!(SwipeSlot::First, p.slots().resolve("full/w", false));
    p.reset_keys(&keys);
    assert_eq!(SwipeSlots::default(), p.slots());
}

const FIVE: [&str; 10] = ["J", "K", "L", "5", "j", "k", "l", "#", "(", ")"];

fn five_default() -> DefaultList {
    DefaultList {
        row: FIVE.iter().map(|t| Item::new(*t)).collect(),
        symbols: vec![],
        first: Some(Item::new("J")),
        focus: 0,
    }
}

// as KeyResolver::edit starts the editor: the user's list where set and on, else the default
fn five_start(p: &SwipePage) -> KeyEdit {
    let user = stored_list(p, "t9/5");
    match user.as_ref().filter(|u| !u.off) {
        Some(u) => {
            KeyEdit { items: u.items.clone(), first: u.first.of(&u.items).map(String::from), user: user.clone() }
        }
        None => KeyEdit { items: strings(&FIVE), first: Some("J".into()), user },
    }
}

fn editor(start: &KeyEdit) -> PopupEditor {
    let marks: Vec<_> = start.user.as_ref().map(|u| u.marks.clone()).unwrap_or_default();
    PopupEditor::new(&start.items, start.first.as_deref(), &marks, crate::key_lists::MAX_ITEMS)
}

fn save_five(p: &mut SwipePage, edit: impl FnOnce(&mut PopupEditor)) {
    let start = five_start(p);
    let mut e = editor(&start);
    edit(&mut e);
    let default = five_default();
    let lp = LongPress { id: KeyId::of("t9/5"), start: &start, editor: &e, default: Some(&default) };
    let slots = p.slots();
    let ways = vec![(Way::Up, slots.resolve("t9/5", true)), (Way::Down, slots.resolve("t9/5", false))];
    p.save_key("t9/5", ways, Some(lp));
}

#[test]
fn a_list_back_to_the_editors_default_stores_nothing() {
    let none = HashSet::new();
    let mut p = page(fresh());
    save_five(&mut p, |e| {
        e.tap(1);
        e.shift(1, 0);
        e.shift(0, 1);
    });
    assert_eq!(None, stored_list(&p, "t9/5"), "moved back");
    save_five(&mut p, |e| assert!(e.add("①", None, &none)));
    let mut added = strings(&FIVE);
    added.push("①".into());
    assert_eq!(added, stored_list(&p, "t9/5").unwrap().items);
    save_five(&mut p, |e| {
        e.tap(10);
        e.delete();
    });
    assert_eq!(None, stored_list(&p, "t9/5"), "edited back to the default");
    save_five(&mut p, |e| assert!(e.add("①", None, &none)));
    let id = KeyId::of("t9/5");
    assert!(p.can_reset_key("t9/5", Some(&id)));
    p.reset_key("t9/5", Some(&id));
    assert_eq!(None, stored_list(&p, "t9/5"), "重置这个键");
    assert!(!p.can_reset_key("t9/5", Some(&id)));
}

#[test]
fn an_undo_leaves_key_lists_unstored_as_it_was() {
    let mut p = page(fresh());
    save_five(&mut p, |e| assert!(e.add("①", None, &HashSet::new())));
    assert!(p.stored().lists.is_some());
    p.undo();
    assert_eq!(None, p.stored().lists);
}

#[test]
fn a_slot_alone_changed_writes_no_list() {
    let mut p = page(fresh());
    let start = five_start(&p);
    let e = editor(&start);
    let lp = LongPress { id: KeyId::of("t9/5"), start: &start, editor: &e, default: Some(&five_default()) };
    assert!(p.save_key("t9/5", vec![(Way::Up, SwipeSlot::Empty), (Way::Down, SwipeSlot::Empty)], Some(lp)));
    assert_eq!(None, p.stored().lists);
    assert_eq!(SwipeSlot::Empty, p.slots().resolve("t9/5", true));
}

// q's dialog shows a later version's command as the preset: its OK keeps the line while that way is as it was opened
// @Uat("KB-393")
#[test]
fn a_dialogs_ok_writes_the_ways_changed_alone() {
    let stored = "@1\tfirst-up\nfull/q.down\tnext_thing";
    let mut p = page(Stored { swipes: stored.into(), ..fresh() });
    let shown = |p: &SwipePage| [true, false].map(|up| p.slots().resolve("full/q", up));
    let [up, down] = shown(&p);
    assert!(!p.save_key("full/q", vec![(Way::Up, up), (Way::Down, down.clone())], None), "nothing changed");
    assert_eq!(stored, p.stored().swipes);
    assert!(p.save_key("full/q", vec![(Way::Up, SwipeSlot::Empty), (Way::Down, down)], None));
    assert_eq!("@1\tfirst-up\nfull/q.up\tnone\nfull/q.down\tnext_thing", p.stored().swipes);
    p.undo();
    assert!(p.can_reset_key("full/q", None), "the way back to the preset");
    assert!(p.reset_key("full/q", None));
    assert_eq!("@1\tfirst-up", p.stored().swipes);
}

#[test]
fn a_saved_left_is_taken_back_and_a_function_key_keeps_no_side() {
    let mut p = page(fresh());
    let left = SwipeSlot::text("左".into(), false, None);
    let mut ways = vec![(Way::Up, SwipeSlot::First), (Way::Down, p.slots().resolve("full/q", false))];
    ways.push((Way::Left, left.clone()));
    assert!(p.save_key("full/q", ways, None));
    assert_eq!(left, p.slots().resolve_way("full/q", Way::Left));
    assert!(p.undo());
    assert_eq!(fresh(), *p.stored());
    p.save_key("fn/comma", vec![(Way::Right, left)], None);
    assert!(!p.slots().is_set_way("fn/comma", Way::Right), "a function key has no sides");
}

#[test]
fn a_key_with_its_right_alone_set_is_reset() {
    let right = SwipeSlot::text("右".into(), false, None);
    let mut slots = SwipeSlots::default();
    slots.set_way("full/q", Way::Right, right);
    let mut p = page(Stored { swipes: slots.serialize(), ..fresh() });
    assert!(p.can_reset_key("full/q", None));
    assert!(p.reset_key("full/q", None));
    assert!(!p.slots().is_set_way("full/q", Way::Right));
    assert!(!p.can_reset_key("full/q", None));
}

#[test]
fn an_off_key_added_to_and_back_stays_off() {
    let mut p = page(Stored { lists: Some(format!("{}\nt9/5\toff", crate::key_lists::HEADER)), ..fresh() });
    save_five(&mut p, |e| {
        assert!(e.add("①", None, &HashSet::new()));
        e.tap(10);
        e.delete();
    });
    assert_eq!(Some(UserList::off()), stored_list(&p, "t9/5"));
}

#[test]
fn a_newer_versions_lists_are_never_written() {
    let newer = "@4\nfull/q\tsomething".to_string();
    let mut p = page(Stored { lists: Some(newer.clone()), ..fresh() });
    assert!(p.lists_newer());
    assert!(p.lists().lists().is_empty());
    save_five(&mut p, |e| assert!(e.add("①", None, &HashSet::new())));
    p.reset_all();
    p.undo();
    assert_eq!(Some(newer), p.stored().lists);
    assert_eq!(ResetAllSays::ScrollLists, p.reset_all_says());
}

// @Uat("ST-97")
#[test]
fn a_newer_versions_swipes_are_never_written() {
    let newer = "@2\tfirst-up\nfull/q.up\tsomething".to_string();
    let mut p = page(Stored { swipes: newer.clone(), ..fresh() });
    assert!(p.swipes_newer());
    let was = p.stored().clone();
    p.apply_preset(SwipeOrientation::FirstDown);
    p.flip_all();
    p.flip(&["full/q"]);
    p.reset_key("full/q", None);
    p.save_key("full/q", vec![(Way::Up, SwipeSlot::Empty)], None);
    assert!(was == *p.stored(), "the ways' places too");
    assert!(!p.can_undo());
}

// @Uat("ST-652")
#[test]
fn ok_with_nothing_changed_is_no_change_before_anything_was_stored() {
    let mut p = page(Stored { swipes: String::new(), ..fresh() });
    let up = p.slots().resolve_way("full/q", Way::Up);
    assert!(!p.save_key("full/q", vec![(Way::Up, up)], None));
    assert!(!p.apply_preset(SwipeSlots::default().orientation()));
    assert!(!p.can_undo());
    assert!(p.save_key("full/q", vec![(Way::Up, SwipeSlot::Empty)], None));
}

#[test]
fn undo_after_reset_all_brings_the_scroll_lists_back_too() {
    let mut store = ScrollListStore::default();
    store.set(scroll_defaults::NUMBER, vec![text("#")]);
    let scroll = store.serialize();
    let lists = Some(format!("{}\nfull/q\toff", crate::key_lists::HEADER));
    let mut p = page(Stored { scroll: scroll.clone(), lists: lists.clone(), ..fresh() });
    assert!(p.can_reset_all());
    assert_eq!(ResetAllSays::All, p.reset_all_says());
    assert!(p.reset_all());
    assert!(!p.scroll_lists().is_set(scroll_defaults::NUMBER));
    assert!(p.lists().lists().is_empty());
    assert!(!p.can_reset_all());
    p.undo();
    assert_eq!(scroll, p.stored().scroll);
    assert_eq!(lists, p.stored().lists);
    // the scroll lists alone changed: a step too
    let mut p = page(Stored { scroll: scroll.clone(), lists: Some(crate::key_lists::HEADER.into()), ..fresh() });
    assert!(p.reset_all());
    assert!(p.can_undo());
    p.undo();
    assert_eq!(scroll, p.stored().scroll);
}

#[test]
fn reset_all_puts_the_pets_gestures_back() {
    let mut pet = PetActions::default();
    pet.set(Gesture::Tap, Some(KeyCommand::Copy));
    let mut p = page(Stored { pet: pet.serialize(), ..fresh() });
    assert!(p.can_reset_all());
    p.reset_all();
    assert!(PetActions::parse(&p.stored().pet).is_empty());
    p.undo();
    assert_eq!(pet.serialize(), p.stored().pet);
}

#[test]
fn a_list_is_put_back_alone_or_with_everything_by_reset_all() {
    let mut store = ScrollListStore::default();
    store.set(scroll_defaults::URL, vec![text("/")]);
    store.set(scroll_defaults::EMAIL, vec![text("@")]);
    let mut p = page(Stored { scroll: store.serialize(), ..fresh() });
    assert!(p.reset_scroll(scroll_defaults::URL));
    assert!(!p.scroll_lists().is_set(scroll_defaults::URL));
    assert!(p.scroll_lists().is_set(scroll_defaults::EMAIL));
    assert!(!p.can_undo(), "a scroll list's edit takes no step");
    // the long presses are all default: still offered, for the scroll list
    assert!(p.can_reset_all());
    p.reset_all();
    assert!(!p.scroll_lists().is_set(scroll_defaults::EMAIL));
}

#[test]
fn a_scroll_lists_edit_leaves_an_earlier_step_to_take_back() {
    let mut p = page(fresh());
    p.flip_all();
    let (items, marks) = scroll_list_store::editing(&p.scroll_items(scroll_defaults::URL));
    let mut e = PopupEditor::new(&items, None, &marks, MAX_ITEMS);
    assert!(e.add("~", None, &HashSet::new()));
    assert!(p.save_scroll(scroll_defaults::URL, &e));
    assert!(p.scroll_lists().is_set(scroll_defaults::URL));
    let scroll = p.stored().scroll.clone();
    assert!(p.undo());
    assert_eq!(SwipeSlots::default(), p.slots());
    assert_eq!(scroll, p.stored().scroll, "the undo is the flip's alone");
}

#[test]
fn an_emptied_scroll_list_is_not_saved_and_a_newer_one_never() {
    let mut p = page(fresh());
    let e = PopupEditor::new(&[], None, &[], MAX_ITEMS);
    assert!(!p.save_scroll(scroll_defaults::URL, &e));
    let mut p = page(Stored { scroll: "@2\nurl\tt|x".into(), ..fresh() });
    let e = PopupEditor::new(&strings(&["a"]), None, &[], MAX_ITEMS);
    assert!(!p.save_scroll(scroll_defaults::URL, &e));
    assert!(!p.reset_scroll(scroll_defaults::URL));
    assert_eq!("@2\nurl\tt|x", p.stored().scroll);
    assert_eq!(ResetAllSays::LongPresses, p.reset_all_says());
}

#[test]
fn the_editor_keeps_a_text_and_a_command_of_one_name_apart() {
    let items = vec![
        text("copy"),
        ScrollItem::Command("copy".into()),
        ScrollItem::Text { text: ",".into(), as_is: true },
        text("."),
    ];
    let (strings, marks) = scroll_list_store::editing(&items);
    assert_eq!(4, strings.iter().collect::<HashSet<_>>().len());
    assert_eq!(Some("copy"), scroll_list_store::command_in(&strings[1]));
    assert_eq!(None, scroll_list_store::command_in(&strings[0]));
    assert_eq!(vec![(",".to_string(), ItemMark::AsIs)], marks);
    assert_eq!(items, scroll_list_store::edited(&strings, &marks));
    // a variables mark is not a scroll list's
    assert_eq!(vec![text("x")], scroll_list_store::edited(&["x".into()], &[("x".into(), ItemMark::Variables)]));
}

#[test]
fn only_the_nine_keys_lists_keep_as_is_and_no_stroke_is_offered() {
    let keeping: Vec<_> = scroll_defaults::IDS.into_iter().filter(|id| scroll_list_store::keeps_as_is(id)).collect();
    assert_eq!(vec!["nine", "nine-english"], keeping);
    let commands = scroll_list_store::commands();
    for c in [KeyCommand::Copy, KeyCommand::SwitchInputMethod, KeyCommand::SelectToStart, KeyCommand::SelectToEnd] {
        assert!(commands.contains(&c), "{c:?}");
    }
    assert!(commands.iter().all(|c| c.group() != crate::shortcut::Group::Stroke && *c != KeyCommand::SwipeSelect));
}

#[test]
fn a_function_keys_slot_key_is_its_tabs() {
    assert_eq!("fn/space", function_key("space"));
}

#[test]
fn nothing_changed_is_no_step() {
    let mut p = page(Stored { swipes: SwipeSlots::default().serialize(), ..fresh() });
    assert!(!p.reset_keys(&["full/q"]));
    assert!(!p.can_undo());
}

// @Uat("MN-76")
#[test]
fn the_pets_card_sets_a_gesture_with_no_step_and_never_over_a_newer_one() {
    let mut p = page(fresh());
    p.flip_all();
    assert!(p.set_pet(Gesture::Double, Some(KeyCommand::Paste)));
    assert_eq!(p.pet_actions().get(Gesture::Double), Some(KeyCommand::Paste));
    let pet = p.stored().pet.clone();
    assert!(p.undo());
    assert_eq!(pet, p.stored().pet, "the undo is the flip's alone");
    assert!(p.set_pet(Gesture::Double, None));
    assert!(p.pet_actions().is_empty());
    let mut p = page(Stored { pet: "@2\ntap\tx".into(), ..fresh() });
    assert!(!p.set_pet(Gesture::Tap, Some(KeyCommand::Copy)));
    assert_eq!("@2\ntap\tx", p.stored().pet);
}

#[test]
fn a_save_past_what_a_backup_restores_is_refused_and_said() {
    let mut p = page(fresh());
    let long = SwipeSlot::Text { text: "长".repeat(crate::shortcut::MAX_TEXT), variables: false, label: None };
    let ways = || Way::ALL.into_iter().map(|w| (w, long.clone())).collect::<Vec<_>>();
    let keys: Vec<String> =
        ["full", "luan17", "own"].iter().flat_map(|b| ('a'..='z').map(move |c| format!("{b}/{c}"))).collect();
    let mut saved = 0;
    for key in &keys {
        let before = p.stored().clone();
        if !p.save_key(key, ways(), None) {
            assert!(p.too_long(), "{key}");
            assert_eq!(&before, p.stored());
            break;
        }
        assert!(!p.too_long());
        saved += 1;
    }
    assert!((1..keys.len()).contains(&saved), "{saved}");
    assert!(p.stored().swipes.len() <= LONG_TEXT_MAX);
    // the step before the refused one is still there to take back; the flag is the last action's
    assert!(p.can_undo());
    let shorter = SwipeSlot::Text { text: "长".repeat(crate::shortcut::MAX_TEXT - 1), variables: false, label: None };
    assert!(p.save_key("full/a", vec![(Way::Up, shorter)], None));
    assert!(!p.too_long());
    assert!(!p.save_key(&keys[saved], ways(), None) && p.too_long(), "refused again");
    assert!(p.undo() && !p.too_long(), "an undo is an action too");
}

// key_lists' room is its own: long presses alone fill it, no swipe set
// @Uat("ST-493")
#[test]
fn long_presses_past_what_a_backup_restores_are_refused_and_said() {
    let mut p = page(fresh());
    let start = KeyEdit { items: Vec::new(), first: None, user: None };
    let save = |p: &mut SwipePage, key: &str, items: usize| {
        let mut e = editor(&start);
        for i in 0..items {
            assert!(e.add(&format!("{key}{i:02}{}", "长".repeat(8)), None, &HashSet::new()));
        }
        p.save_key(key, Vec::new(), Some(LongPress { id: KeyId::of(key), start: &start, editor: &e, default: None }))
    };
    let keys: Vec<String> = (0..12).flat_map(|b| ('a'..='z').map(move |c| format!("own{b}/{c}"))).collect();
    let refused = keys.iter().position(|k| {
        let before = p.stored().clone();
        let saved = save(&mut p, k, crate::key_lists::MAX_ITEMS);
        assert_eq!(saved, !p.too_long(), "{k}");
        if !saved {
            assert_eq!(&before, p.stored());
        }
        !saved
    });
    let refused = refused.expect("the lists reached what a backup restores");
    let size = p.stored().lists.as_ref().unwrap().len();
    assert!((4097..=LONG_TEXT_MAX).contains(&size), "{size}");
    assert!(refused > 0 && save(&mut p, &keys[0], 1) && !p.too_long(), "a shorter one is saved");
}
