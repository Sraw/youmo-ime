// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 按键 z: a swipe or a long press that taps another key of the keyboard.

use youmo_board::glide::Ways;
use youmo_board::key_lists::{First, ItemMark, KeyLists, UserList};
use youmo_board::key_resolver::{KeyPopup, KeyResolver, KeyState};
use youmo_board::key_swipe::{Lift, Outcome, SwipedKey, decide, guard};
use youmo_board::pet_stores::{Gesture, PetActions};
use youmo_board::popup_editor::PopupEditor;
use youmo_board::scroll_list_store::ScrollListStore;
use youmo_board::shortcut::{KeyCommand, KeyShortcut, offers_press, press_key, press_of};
use youmo_board::swipe_slots::{SwipeSlot, SwipeSlots, Way};
use youmo_engine::phrase::Now;
use youmo_scene::built_in;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::{Commit, Form, KeyId, KeyboardVariant, default_marks};
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;

fn now() -> Now {
    Now::new(2026, 12, 23, 9, 0, 0)
}

fn resolver(lists: &str, swipes: &str) -> KeyResolver {
    let Parsed::Ok { value: layout, .. } = reader::layout(built_in::layout("qwerty").unwrap()) else { panic!() };
    KeyResolver::new(
        KeyboardVariant::new(Form::Full),
        KeyLists::parse(lists, true).unwrap_or_default(),
        SwipeSlots::parse(swipes),
        default_marks::nodes(&layout, &Vec::new()),
        Box::new(now),
    )
}

#[test]
fn a_character_has_one_name_and_only_those_a_code_is_typed_with_have_any() {
    for (c, name) in
        [('z', "press_z"), (';', "press_u003b"), ('\'', "press_u0027"), ('*', "press_u002a"), ('/', "press_u002f")]
    {
        assert_eq!((press_key(c).as_str(), press_of(name)), (name, Some(c)));
    }
    for not in ["press_", "press_Z", "press_1", "press_zz", "press_u007a", "press_u003B", "press_u0040", "z", "press_;"]
    {
        assert_eq!(press_of(not), None, "{not}");
    }
}

#[test]
fn a_swipe_set_to_a_key_is_stored_and_read_back() {
    let stored = "@1\tfirst-up\nfull/x.up\tpress_z\nfull/m.left\tpress_u003b";
    let slots = SwipeSlots::parse(stored);
    assert_eq!(slots.resolve("full/x", true), SwipeSlot::Press('z'));
    assert_eq!(slots.resolve_way("full/m", Way::Left), SwipeSlot::Press(';'));
    assert_eq!(slots.serialize(), stored);
}

/// 0.8.0, which knows neither 按键 nor 重复上屏, keeps a command it does not know as this version keeps a later one's.
// @Uat("KB-496")
#[test]
fn a_version_that_knows_neither_gives_both_back_whole() {
    let stored = "@1\tfirst-up\nfull/x.up\tpress_z\nfull/q.down\trepeat_commit\nfull/w.up\tcopy";
    let command = |command| SwipeSlot::Command { command, as_text: false, label: None };
    let here = SwipeSlots::parse(stored);
    assert_eq!(here.resolve("full/x", true), SwipeSlot::Press('z'));
    assert_eq!(here.resolve("full/q", false), command(KeyCommand::RepeatCommit));
    // what that version reads: commands of no name it has
    let unknown = |s: &str| s.replace("press_z", "later_z").replace("repeat_commit", "later_commit");
    let mut there = SwipeSlots::parse(&unknown(stored));
    assert_eq!(there.resolve("full/x", true), SwipeSlots::parse("@1\tfirst-up").resolve("full/x", true));
    assert!(there.holds_later("full/x") && there.holds_later("full/q"));
    there.set("full/w", true, command(KeyCommand::Paste));
    let back = there.serialize().replace("later_z", "press_z").replace("later_commit", "repeat_commit");
    let back = SwipeSlots::parse(&back);
    assert_eq!(back.resolve("full/x", true), SwipeSlot::Press('z'));
    assert_eq!(back.resolve("full/q", false), command(KeyCommand::RepeatCommit));
    assert_eq!(back.resolve("full/w", true), command(KeyCommand::Paste));
}

#[test]
fn a_long_presss_key_is_stored_with_its_mark_and_dropped_from_what_is_no_key() {
    let marked = |items: &[&str]| {
        let mut e = PopupEditor::new(&[], None, &[], 24);
        for i in items {
            e.add(i, Some(ItemMark::Press), &Default::default());
        }
        e.marks()
    };
    assert_eq!(marked(&["z", ";", "Z", "zz", "中"]), [("z".into(), ItemMark::Press), (";".into(), ItemMark::Press)]);
}

// @Uat("KB-491")
#[test]
fn it_goes_on_while_something_is_typed() {
    let empty = || SwipeSlot::Empty;
    let (up, down, left, right) = (SwipeSlot::Press('z'), empty(), empty(), empty());
    let key = SwipedKey { char: true, sideways: false, up, down, left, right, has_first: false };
    let up = Ways { up: true, down: true, ..Default::default() };
    let lift = Lift { total_y: -3, swiped: true, ..Lift::default() };
    let outcome = decide(&key, up, lift, false, &now);
    assert_eq!(outcome, Outcome::Shortcut(KeyShortcut::Press('z')));
    assert_eq!(guard(outcome.clone(), true), outcome);
}

#[test]
fn the_keyboard_knows_the_keys_it_is_set_to_press_and_draws_their_letter() {
    let mut r = resolver("", "@1\tfirst-up\nfull/x.up\tpress_z\nfull/m.left\tpress_u003b");
    let state = KeyState::default();
    let on = |left| KeyState { ways: Ways { up: true, down: true, left, right: false }, ..state.clone() };
    assert_eq!(r.pressed(&on(false)), "z", "a way that is off presses nothing");
    assert_eq!(r.pressed(&on(true)), ";z");
    assert_eq!(r.resolve(&KeyId::of("full/x"), &state).up_mark, MarkContent::Symbol("z".into()));
}

#[test]
fn a_long_press_item_marked_so_taps_the_key() {
    let mut lists = KeyLists::parse("", true).unwrap_or_default();
    let mut e = PopupEditor::new(&[], None, &[], 24);
    e.add("z", Some(ItemMark::Press), &Default::default());
    e.add("Z", None, &Default::default());
    let list = UserList { marks: e.marks().into_iter().collect(), ..UserList::set(e.items().to_vec(), First::Default) };
    lists.put(KeyId::of("full/x"), &list);
    let stored = lists.serialize();
    assert_eq!(KeyLists::parse(&stored, true).unwrap(), lists, "{stored}");
    let mut r = resolver(&stored, "");
    let resolved = r.resolve(&KeyId::of("full/x"), &KeyState::default());
    let Some(KeyPopup::Items { items, labels, .. }) = &resolved.popup else { panic!() };
    assert_eq!(labels[..], ["z", "Z"]);
    assert_eq!(items[0].commit, Commit::Action("shortcut:press_z".into()));
    assert_eq!(items[1].commit, Commit::AsKey);
    assert_eq!(r.pressed(&KeyState::default()), "z");
}

// @Uat("TBL-131")
#[test]
fn a_tables_own_marks_stay_on_a_key_whatever_a_swipe_types() {
    use youmo_board::letter_keys::table_extra;
    // 二笔's codes, 仓颉's; a key set to press one stands in for it, a swipe that types it does not
    for (codes, name) in [(";',./", "semicolon"), ("*", "star")] {
        assert_eq!(table_extra(codes, "", false), Some(name));
        assert_eq!(table_extra(codes, &codes[..1], false), None);
    }
    assert_eq!(table_extra("abc", "", false), None);
}

// long presses and swipes are 按键字符和快捷键's alone: what a layout's file writes for a way down is nothing
#[test]
fn a_swipe_down_a_layouts_file_writes_does_nothing() {
    let file = built_in::layout("qwerty").unwrap().replace("\"full/q\"", "\"mine/q\" swipe-down=\"~\"");
    let Parsed::Ok { value: layout, .. } = reader::layout(&file) else { panic!() };
    let nodes = default_marks::nodes(&layout, &Vec::new());
    let slots = |stored| SwipeSlots::parse(stored);
    let of = |slots| {
        let form = KeyboardVariant::new(Form::Full);
        let mut r = KeyResolver::new(form, KeyLists::default(), slots, nodes.clone(), Box::new(now));
        r.resolve(&KeyId::of("mine/q"), &KeyState::default()).swipe.down.clone()
    };
    assert_eq!(of(slots("")), SwipeSlot::Empty);
    assert_eq!(of(slots("@1\tfirst-up\nmine/q.down\tpress_z")), SwipeSlot::Press('z'));
}

// @Uat("KB-491")
#[test]
fn a_letters_keyboards_keys_offer_it_the_users_layouts_too() {
    let of = |text: &str| {
        let layout = youmo_scene::layout::reader::layout(text).or_null().unwrap();
        youmo_board::shortcut_pages::of(&layout.id, "", &layout, &Default::default()).letters
    };
    let wubi3 = of(include_str!("../../../../uat/fixtures/layouts/uat-wubi3.layout"));
    let k17 = of(include_str!("../../../../uat/fixtures/layouts/uat-k17-1.0.layout"));
    assert!(offers_press("uat-wubi3/x", wubi3) && !offers_press("uat-k17/hjk", k17));
    // an app's name is the app's key on any tab
    assert!(offers_press("full/x", k17) && offers_press("fn/enter", k17) && !offers_press("t9/2", wubi3));
}

/// 0.8.0 reading a 0.8.1 backup: every command of 0.8.1 is one it does not know, kept, doing nothing and none of its own.
// @Uat("KB-515")
#[test]
fn a_command_not_known_does_nothing_and_goes_back_whole() {
    let new = ["candidate_2", "new_line", "delete_word", "switch_language", "im_wubi", "one_handed", "key_sound"];
    for key in new {
        let unknown = format!("x_{key}");
        let mut pet = PetActions::parse(&format!("@1\ntap\t{unknown}"));
        assert_eq!(pet.get(Gesture::Tap), None, "{key}");
        pet.set(Gesture::Double, Some(KeyCommand::Copy));
        assert!(pet.serialize().contains(&format!("tap\t{unknown}")), "{key}: {}", pet.serialize());
        let mut lists = ScrollListStore::parse(&format!("@1\nt9\tt|a\tc|{unknown}"));
        assert_eq!(lists.get("t9").len(), 1, "{key}: not shown");
        lists.to_front("t9", 0);
        assert!(lists.serialize().contains(&format!("c|{unknown}")), "{key}: {}", lists.serialize());
        assert_eq!(KeyCommand::of_key(key).map(KeyCommand::key), Some(key));
        // as that version sees it: a name it has not
        let stored = format!("@1\tfirst-up\nfull/q.up\tx_{key}");
        assert_eq!(KeyCommand::of_key(&format!("x_{key}")), None);
        let mut there = SwipeSlots::parse(&stored);
        assert!(!matches!(there.resolve("full/q", true), SwipeSlot::Command { .. }), "{key}");
        there.set("full/w", true, SwipeSlot::Empty);
        assert!(there.serialize().contains(&format!("full/q.up\tx_{key}")), "{key}");
    }
}
