// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 使用变量 on the keys and in the sliding columns: which texts in sight change, and what a column's editor keeps.

use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

use youmo_board::glide::Ways;
use youmo_board::key_lists::{First, ItemMark, KeyLists, UserList};
use youmo_board::key_resolver::{KeyResolver, KeyState};
use youmo_board::key_slots::now_of;
use youmo_board::menu_editor::ListEditing;
use youmo_board::popup_editor::PopupEditor;
use youmo_board::scroll_list_store::{MAX_ITEMS, ScrollListStore, edited, editing, editor_item, filled};
use youmo_board::swipe_slots::SwipeSlots;
use youmo_engine::phrase::Rate;
use youmo_scene::built_in;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::keys::{Form, KeyId, KeyboardVariant, default_marks};
use youmo_scene::kt::OMap;
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;

const AT: i64 = 20_261_225_140_559;

fn resolver(list: Option<&str>, swipes: &str, clock: &Arc<AtomicI64>) -> KeyResolver {
    let Parsed::Ok { value: layout, .. } = reader::layout(built_in::layout("qwerty").unwrap()) else { panic!() };
    let list = list.map(|t| {
        let set = UserList::set(vec![t.into(), "q".into()], First::Literal(t.into()));
        (KeyId::of("full/q"), UserList { marks: vec![(t.into(), ItemMark::Variables)], ..set })
    });
    let clock = clock.clone();
    KeyResolver::new(
        KeyboardVariant::new(Form::Full),
        KeyLists::new(list),
        SwipeSlots::parse(swipes),
        default_marks::nodes(&layout, &Vec::new()),
        Box::new(move || now_of(clock.load(Ordering::Relaxed))),
    )
}

// @Uat("KB-540")
#[test]
fn the_keys_are_current_by_what_their_marks_show_and_no_more() {
    let clock = Arc::new(AtomicI64::new(AT));
    let shown = |list, swipes: &str, ways| {
        let mut r = resolver(list, swipes, &clock);
        let state = KeyState { ways, moment: r.rate().moment(AT), ..Default::default() };
        (r.rate(), r.drawn_templates(&state))
    };
    let none = Vec::<String>::new();
    assert_eq!((Rate::Still, none.clone()), shown(None, "", Ways::BOTH));
    assert_eq!((Rate::Second, vec!["$second".to_string()]), shown(Some("$second"), "", Ways::BOTH));
    let slot = "@1\tfirst-up\nfull/a.down\tvtext:$minute";
    assert_eq!((Rate::Minute, vec!["$minute".to_string()]), shown(None, slot, Ways::BOTH));
    // the way off, its mark is not drawn: the value is still made at each touch
    let up = Ways { down: false, ..Ways::BOTH };
    assert_eq!((Rate::Minute, none), shown(None, slot, up));
    let labelled = "@1\tfirst-up\nfull/a.down\tvtext:$year-$minute\nfull/a.down.label\t$fullhour";
    assert_eq!((Rate::Minute, vec!["$fullhour".to_string()]), shown(None, labelled, Ways::BOTH));
}

// @Uat("KB-541")
#[test]
fn a_corner_says_the_new_second_and_the_key_types_it() {
    let clock = Arc::new(AtomicI64::new(AT));
    let mut r = resolver(Some("$second"), "", &clock);
    let corner = |r: &mut KeyResolver, at: i64| {
        clock.store(at, Ordering::Relaxed);
        let state = KeyState { moment: r.rate().moment(at), ..Default::default() };
        r.resolve(&KeyId::of("full/q"), &state).corner.clone()
    };
    assert_eq!(Some("59".into()), corner(&mut r, AT));
    assert_eq!(Some("00".into()), corner(&mut r, 20_261_225_140_600));
    let state = KeyState { moment: 20_261_225_140_600, ..Default::default() };
    let marks = r.marks(&state);
    let up = marks.shortcuts.iter().find(|(name, _)| name == "full/q:up").map(|(_, m)| m.clone());
    assert_eq!(Some(MarkContent::Symbol("00".into())), up);
}

// @Uat("ST-692")
#[test]
fn a_columns_editor_ticks_variables_where_there_are_any() {
    let mut store = ScrollListStore::parse("@1\nnine\tt|，\tt|$minute 分\tc|copy");
    let (items, marks) = editing(&store.get("nine"));
    let mut e = ListEditing::Scroll(PopupEditor::new(&items, None, &marks, MAX_ITEMS));
    let none = HashSet::new();
    let can = |e: &mut ListEditing, i| {
        e.tap(i);
        let can = e.can_mark(ItemMark::Variables, &none);
        if can {
            e.toggle(ItemMark::Variables);
        }
        e.tap(i);
        can
    };
    assert_eq!([false, true, false], [0, 1, 2].map(|i| can(&mut e, i)));
    // typed with the tick: one item of up to 64, spaces kept; with none in it, texts as ever
    let long = "到 $year年$month月$day日 $fullhour:$minute:$second";
    assert_eq!(None, e.too_long_in(long, Some(ItemMark::Variables)));
    assert!(e.add(long, Some(ItemMark::Variables), &none) && e.add("甲 乙", Some(ItemMark::Variables), &none));
    let plain = "一二三四五六七八九十一二三四五六七";
    assert_eq!(Some(plain), e.too_long_in(plain, Some(ItemMark::Variables)));
    let marks: Vec<_> = e.editor().items().iter().filter_map(|t| Some((t.clone(), e.editor().mark(t)?))).collect();
    store.set("nine", edited(e.editor().items(), &marks));
    let text = |t: &str| ScrollItem::Text { text: t.into(), as_is: false };
    let variables = |t: &str| ScrollItem::Variables(t.into());
    let all = vec![
        text("，"),
        variables("$minute 分"),
        ScrollItem::Command("copy".into()),
        variables(long),
        text("甲"),
        text("乙"),
    ];
    assert_eq!(all, store.get("nine"));
    let written = store.serialize();
    assert!(written.starts_with("@2\nnine\tt|，\tv|$minute 分\tc|copy\tv|到 $year"), "{written}");
    assert_eq!(store, ScrollListStore::parse(&written));
    let labels: Vec<String> = filled(&store.get("nine"), &now_of(AT)).iter().map(editor_item).collect();
    assert_eq!(["，", "05 分"], labels[..2]);
    assert_eq!("到 2026年12月25日 14:05:59", labels[3]);
}

// @Uat("KB-542")
#[test]
fn a_columns_item_types_what_it_says_in_every_column() {
    use youmo_scene::keys::scroll_lists::{Typed, label, typed};
    let marks: OMap<String, String> = vec![("5".into(), "五".into())];
    for id in youmo_scene::keys::scroll_defaults::IDS {
        for ime in [None, Some("english")] {
            let item = &filled(&[ScrollItem::Variables("$weekday".into())], &now_of(AT))[0];
            assert_eq!(Some("5".to_string()), label(id, item, ime, &marks), "{id}");
            let said = typed(id, item, ime, &marks);
            let plain = matches!(&said, Typed::Commit { text, .. } | Typed::English(text) if text == "5");
            assert!(plain, "{id} {ime:?} {said:?}");
        }
    }
}
