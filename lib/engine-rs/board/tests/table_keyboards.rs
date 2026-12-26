// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A keyboard for each code table: what is stored, what an older version stored, 用在… and what is drawn.

use youmo_board::im_keyboards::{self, EACH, ImKeyboard, Layout, TABLE};
use youmo_board::layout_page::{self, Ask, Entry, Here, Page, Puts, Settings};
use youmo_board::offered_layouts::OfferedLayouts;
use youmo_engine::runtime::im::{self, CANGJIE, ERBI, WUBI, WUBI_PINYIN, ZIRANMA};

const EACH_TABLE: Here =
    Here { each_table: true, keyboard: "这个键盘", has: |_, _| true, acts: |_| true, lacks: &[] };
const ALIKE: Here = Here { each_table: false, ..EACH_TABLE };

const ALL_FOUR: [ImKeyboard; 4] = [ImKeyboard::Full, ImKeyboard::Keys18, ImKeyboard::Keys14, ImKeyboard::NineKeys];

fn example(id: &str) -> String {
    let path = format!("{}/../../../web/theme-maker/examples/layouts/{id}.layout", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(path).unwrap()
}

/// 17 键, with keys for `;` and `*` where a table has them.
fn k17_whole() -> String {
    let more = r#"<key id="semicolon" send=";" label=";"/><key id="star" send="*" label="*"/></row>"#;
    example("k17").replacen("id=\"k17\"", "id=\"whole\"", 1).replacen("</row>", more, 1)
}

fn entry(id: &str, text: &str) -> Entry {
    let e = Entry::of(id, Some(text.into()), "1", "0.8.1");
    assert!(e.choice.as_ref().is_some_and(|c| c.drawn), "{id}: {:?}", e.problems);
    e
}

fn entries() -> Vec<Entry> {
    vec![entry("azerty", &example("azerty")), entry("k17", &example("k17")), entry("whole", &k17_whole())]
}

fn settings(set: &[(&str, &str)]) -> Settings {
    set.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn page(set: &Settings) -> Page<'static> {
    Page::new(entries(), set.clone(), "XIAOHE", "0.8.1", &EACH_TABLE)
}

fn put(set: &mut Settings, puts: Puts) {
    set.extend(puts.into_iter().map(|(k, v)| (k.to_string(), v)));
}

fn of_each(set: &Settings) -> [String; 5] {
    let p = page(set);
    im::TABLES.map(|t| p.keyboards(t).expect("every table chooses").1)
}

fn drawn(set: &Settings, im: &str) -> (Layout, Option<String>) {
    let layouts = entries();
    let custom = |id: &str| layouts.iter().find(|e| e.id == id)?.choice.clone();
    let chosen = layout_page::chosen(set, true, custom);
    let shown = im_keyboards::shown(im, &chosen, "XIAOHE", false);
    (shown.layout, shown.custom.map(|c| c.id.clone()))
}

#[test]
fn every_table_has_the_18_14_and_nine_keys_and_a_choice_of_its_own() {
    let mut set = Settings::new();
    assert_eq!(of_each(&set), ["Full"; 5]);
    for t in im::TABLES {
        assert_eq!(im_keyboards::choices(t, "XIAOHE"), ALL_FOUR);
        let names: Vec<String> = page(&set).keyboards(t).unwrap().0.into_iter().map(|(_, n)| n).collect();
        assert_eq!(names, ["全键盘", "18 键", "14 键", "九键"], "no word of how well it works");
    }
    let told = page(&set).choose(WUBI, "Keys14");
    put(&mut set, told);
    let told = page(&set).choose(ERBI, "NineKeys");
    put(&mut set, told);
    let told = page(&set).choose(CANGJIE, "Keys18");
    put(&mut set, told);
    assert_eq!(of_each(&set), ["Keys14", "Keys18", "Full", "NineKeys", "Full"]);
    assert_eq!(drawn(&set, WUBI), (Layout::Table14, None));
    assert_eq!(drawn(&set, CANGJIE), (Layout::Table18, None));
    assert_eq!(drawn(&set, ERBI), (Layout::TableNine, None));
    assert_eq!(drawn(&set, ZIRANMA), (Layout::Text, None));
    assert!(!set.contains_key("table_keyboard_layout"), "0.8.0's is not written");
}

#[test]
fn what_an_older_version_stored_for_all_of_them_is_read_till_a_table_chooses() {
    let mut set = settings(&[("table_keyboard_layout", "azerty"), ("keyboard_layouts_offered", "@1\ntable azerty")]);
    assert_eq!(of_each(&set), ["custom:azerty"; 5]);
    for t in im::TABLES {
        assert_eq!(drawn(&set, t), (Layout::Text, Some("azerty".into())), "{t}");
    }
    // a store that writes its defaults back
    set.extend(settings(&[("wubi_keyboard", ""), ("wubi_keyboard_layout", "")]));
    assert_eq!(of_each(&set), ["custom:azerty"; 5]);
    let told = page(&set).choose(WUBI, "Full");
    put(&mut set, told);
    let told = page(&set).choose(ZIRANMA, "Keys18");
    put(&mut set, told);
    assert_eq!(of_each(&set), ["Full", "custom:azerty", "Keys18", "custom:azerty", "custom:azerty"]);
    assert_eq!(set["table_keyboard_layout"], "azerty", "0.8.0 finds what it had");
}

#[test]
fn a_value_not_known_or_damaged_is_the_full_keyboard() {
    for (keyboard, layout) in [("Keys99", "k17"), ("ZhuyinFull", ""), ("Custom", ""), ("Custom", "../x"), ("full", "")]
    {
        let old = ("table_keyboard_layout", "azerty");
        let set = settings(&[old, ("wubi_keyboard", keyboard), ("wubi_keyboard_layout", layout)]);
        assert_eq!(drawn(&set, WUBI), (Layout::Text, None), "{keyboard} {layout}");
        assert_eq!(drawn(&set, CANGJIE).1.as_deref(), Some("azerty"));
    }
    // a layout gone: its own choice kept, the full keyboard meanwhile
    let set = settings(&[("wubi_keyboard", "Custom"), ("wubi_keyboard_layout", "gone")]);
    assert_eq!(drawn(&set, WUBI), (Layout::Text, None));
    assert_eq!(of_each(&set)[0], "custom:gone");
}

fn asked(p: &Page, id: &str) -> Vec<(&'static str, String)> {
    let Ask::Many { slots, .. } = p.ask(id, false) else { panic!("{id} not asked") };
    slots.into_iter().map(|s| (s.id, s.refused)).collect()
}

#[test]
fn a_layout_is_offered_each_table_it_has_the_keys_of_and_says_what_it_lacks_for_the_others() {
    let p = page(&Settings::new());
    let ok = |slots: &[&'static str]| slots.iter().map(|s| (*s, String::new())).collect::<Vec<_>>();
    let mut k17 = ok(&[im::PINYIN, im::SHUANGPIN, WUBI, ZIRANMA, WUBI_PINYIN]);
    k17.extend([(CANGJIE, "缺 * 键".to_string()), (ERBI, "缺 * 键".into())]);
    assert_eq!(asked(&p, "k17"), k17);
    assert_eq!(asked(&p, "whole"), ok(&EACH.into_iter().filter(|s| *s != im::ENGLISH).collect::<Vec<_>>()));
    assert_eq!(asked(&p, "azerty"), ok(&EACH));
    assert!(p.info("k17").1.contains("能用在：拼音、双拼、五笔、自然码、五笔拼音的键盘"), "{}", p.info("k17").1);
    // the platforms till they draw them: the tables alike, on layouts for letters alone, nothing said of grouped ones
    let p = Page::new(entries(), Settings::new(), "XIAOHE", "0.8.1", &ALIKE);
    assert_eq!(asked(&p, "k17"), ok(&[im::PINYIN, im::SHUANGPIN]));
    assert_eq!(asked(&p, "azerty"), ok(&[im::PINYIN, im::SHUANGPIN, im::ENGLISH, TABLE]));
    assert!(p.keyboards(WUBI).is_none());
}

#[test]
fn a_layout_of_several_letters_a_key_is_used_deleted_and_replaced_for_one_table() {
    let mut set = Settings::new();
    let told = page(&set).ticked("k17", &[WUBI, ZIRANMA], &[WUBI, ZIRANMA], false);
    put(&mut set, told);
    assert_eq!(of_each(&set), ["custom:k17", "Full", "custom:k17", "Full", "Full"]);
    assert_eq!(drawn(&set, WUBI), (Layout::Table14, Some("k17".into())), "typed by its own groups");
    let p = page(&set);
    assert_eq!(p.card(p.entry("k17").unwrap()).used, "用在：五笔、自然码");
    // the next file of its id has no q: neither can type on it
    let change = p.saved("k17", &example("k17").replacen("letters=\"q\"", "send=\"commit:q\"", 1));
    let mut replaced = set.clone();
    put(&mut replaced, change.puts);
    assert_eq!(of_each(&replaced), ["Keys18", "Full", "Keys18", "Full", "Full"]);
    // 用在… unticked for one of them
    put(&mut set, p.ticked("k17", &[WUBI, ZIRANMA], &[ZIRANMA], false));
    assert_eq!(of_each(&set), ["Keys18", "Full", "custom:k17", "Full", "Full"]);
    let told = page(&set).deleted("k17");
    put(&mut set, told);
    assert_eq!(of_each(&set), ["Keys18", "Full", "Keys18", "Full", "Full"]);
    assert!(!set["keyboard_layouts_offered"].contains("k17"));
}

#[test]
fn a_layout_all_of_them_had_deleted_leaves_none_on_it() {
    let mut set = settings(&[("table_keyboard_layout", "azerty")]);
    let puts = page(&set).deleted("azerty");
    put(&mut set, puts);
    assert_eq!(of_each(&set), ["Full"; 5]);
}

#[test]
fn the_layouts_listed_are_each_tables_own_and_an_older_versions_line_stays() {
    let old = "@1\npinyin k17\ntable azerty";
    let mut o = OfferedLayouts::parse(old).unwrap();
    assert_eq!(o.serialize(), old);
    o.add(CANGJIE, "whole");
    o.remove(WUBI, "azerty");
    assert_eq!((o.of(WUBI).len(), o.of(ERBI)), (0, &["azerty".to_string()][..]));
    let text = o.serialize();
    assert_eq!(text, "@1\npinyin k17\ntable azerty\nwubi\ncangjie azerty whole");
    assert_eq!(OfferedLayouts::parse(&text).unwrap(), o, "an empty list of its own is not the tables'");
    o.remove_anywhere("azerty");
    assert_eq!(o.serialize(), "@1\npinyin k17\nwubi\ncangjie whole");
}
