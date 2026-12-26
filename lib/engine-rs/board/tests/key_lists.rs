// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's list of a key's long press, as the keyboard it shows on has it.

use std::sync::Arc;
use youmo_board::key_lists::{First, ItemMark, KeyLists, UserList};
use youmo_board::key_lists_migration::migrate;
use youmo_board::key_resolver::{KeyPopup, KeyResolver, KeyState, ResolvedKey};
use youmo_board::popup_editor::{PopupEditor, too_long_in};
use youmo_board::scroll_list_store::editor_item;
use youmo_board::swipe_slots::SwipeSlots;
use youmo_engine::phrase::Now;
use youmo_scene::built_in;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::keys::{Commit, Form, KeyId, KeyboardVariant, default_marks};
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;

fn ok<T>(parsed: Parsed<T>) -> T {
    match parsed {
        Parsed::Ok { value, .. } => value,
        _ => panic!("a layout not read"),
    }
}

/// [key] on [board] with [list] for it, or as built in.
fn resolved(board: &str, variant: KeyboardVariant, key: &str, list: Option<(&[&str], First)>) -> Arc<ResolvedKey> {
    let read = |name: &str| built_in::layout(name).expect("a built-in layout");
    let fragments = vec![("grouped-bottom".to_string(), ok(reader::fragment(read("grouped-bottom"))))];
    let nodes = default_marks::nodes(&ok(reader::layout(read(board))), &fragments);
    let list = list
        .map(|(items, first)| (KeyId::of(key), UserList::set(items.iter().map(|i| i.to_string()).collect(), first)));
    let clock = Box::new(|| Now::new(2026, 12, 8, 9, 0, 0));
    let mut resolver = KeyResolver::new(variant, KeyLists::new(list), SwipeSlots::default(), nodes, clock);
    resolver.resolve(&KeyId::of(key), &KeyState::default())
}

fn items(key: &ResolvedKey) -> Vec<&str> {
    match &key.popup {
        Some(KeyPopup::Items { labels, .. }) => labels.iter().map(String::as_str).collect(),
        _ => Vec::new(),
    }
}

fn first(key: &ResolvedKey) -> Option<&str> {
    key.first.as_ref().map(|i| i.text.as_str())
}

// @Uat("KB-84")
#[test]
fn the_eighteen_keys_l_shows_its_colon_only_on_a_scheme_that_types_the_semicolon() {
    let list = ["L", ":", "-", "l", ";", ")", "]"];
    let l = |semicolon, first: &str| {
        let variant = KeyboardVariant { semicolon, ..KeyboardVariant::new(Form::Grouped18) };
        resolved("k18", variant, "g18/l", Some((&list, First::Literal(first.into()))))
    };
    let pinyin = l(false, "-");
    assert_eq!(["L", "-", "l", ";", ")", "]"], items(&pinyin)[..]);
    assert_eq!(Some("-"), first(&pinyin));
    assert_eq!(list, items(&l(true, "-"))[..]);
    // its colon put first gives way to the first item shown
    assert_eq!(Some("L"), first(&l(false, ":")));
    assert_eq!(Some(":"), first(&l(true, ":")));
}

// @Uat("LS-29")
#[test]
fn in_halves_ls_own_list_presses_the_semicolon_and_the_users_types_it() {
    let commit = |split_semicolon, user: Option<(&[&str], First)>| {
        let variant = KeyboardVariant { semicolon: true, split_semicolon, ..KeyboardVariant::new(Form::Full) };
        match &resolved("qwerty", variant, "full/l", user).popup {
            Some(KeyPopup::Items { items, .. }) => items.iter().find(|i| i.text == ";").map(|i| i.commit.clone()),
            _ => None,
        }
    };
    let press = format!("shortcut:{}", youmo_board::shortcut::press_key(';'));
    assert_eq!(Some(Commit::AsKey), commit(false, None));
    assert_eq!(Some(Commit::Action(press)), commit(true, None));
    assert_eq!(Some(Commit::AsKey), commit(true, Some((&["L", ";"], First::Default))));
}

// @Uat("KB-80")
#[test]
fn a_zhuyin_key_has_no_long_press_till_the_user_gives_it_one() {
    let key = |list| resolved("zhuyin", KeyboardVariant::new(Form::ZhuyinFull), "zyfull/1", list);
    let as_built_in = key(None);
    assert!(as_built_in.popup.is_none());
    assert_eq!(MarkContent::Empty, as_built_in.up_mark);
    let set = key(Some((&["1"], First::Default)));
    assert_eq!((vec!["1"], Some("1")), (items(&set), first(&set)));
    assert_eq!(MarkContent::Symbol("1".into()), set.up_mark);
}

// @Uat("ST-108")
#[test]
fn the_long_presses_of_older_versions_migrate() {
    let samples = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/keys-migration");
    for version in ["v0.5.2", "v0.6.0-beta1"] {
        let read = |name| std::fs::read_to_string(format!("{samples}/{version}/{name}")).expect("a sample's file");
        let migrated = migrate(&read("popup_overrides"), &read("t9_symbols"));
        assert_eq!(read("key_lists").trim_end(), migrated.text, "{version}");
        assert_eq!(read("lost").lines().collect::<Vec<_>>(), migrated.lost, "{version}");
    }
}

// @Uat("ST-22")
#[test]
fn a_first_is_cut_as_its_item_is() {
    for line in include_str!("data/long_press_firsts.tsv").lines().filter(|l| !l.starts_with('#')) {
        let (stored, kept) = line.split_once('\t').unwrap();
        let of = |l: &str| format!("@2\n{}", l.replace('|', "\t"));
        let lists = KeyLists::parse(&of(stored), true).unwrap();
        let mut clean = KeyLists::parse("@2", true).unwrap();
        clean.put(KeyId::of("full/q"), lists.get(&KeyId::of("full/q")).unwrap());
        assert_eq!(of(kept), clean.serialize(), "{stored}");
    }
}

// @Uat("ST-22")
#[test]
fn an_item_too_long_is_said_and_not_added() {
    let none = Default::default();
    let mut e = PopupEditor::new(&["q".into()], None, &[], 24);
    let typed = "a zhangsan1990@gmail.com";
    assert_eq!(Some("zhangsan1990@gmail.com"), too_long_in(typed, None));
    assert_eq!(None, too_long_in(typed, Some(ItemMark::Variables)));
    assert_eq!(None, too_long_in("一二三四五六七八九十一二三四五六", None));
    assert!(e.add(typed, None, &none));
    assert_eq!(["q", "a"], e.items());
    // a command's name in a scroll list is no text
    let command = editor_item(&ScrollItem::Command("choose_input_method".into()));
    assert!(e.add(&command, None, &none));
    assert_eq!(3, e.items().len());
}
