// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 使用变量 in the three stores that did not tell it before: what 0.7.3 and 0.8.0 wrote (`data/variables/<version>`, by
//! those versions' own code, of texts with `$`, `#`, `##` and 「【变量】」) stays byte for byte what it was, and what is
//! ticked now is written so that 0.8.0 types it as it is written or keeps it unread.

use std::path::PathBuf;

use youmo_board::scroll_list_store::ScrollListStore;
use youmo_engine::phrase::{CustomPhrases, Phrase};
use youmo_host::quickphrase_book::QuickPhraseEntry;
use youmo_host::quickphrase_store::QuickPhraseStore;
use youmo_scene::keys::scroll_defaults::ScrollItem;

fn stored(version: &str, file: &str) -> String {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/variables").join(version);
    std::fs::read_to_string(dir.join(file)).unwrap()
}

const OLD: [&str; 2] = ["0.7.3", "0.8.0"];

// @Uat("ST-690")
#[test]
fn quick_input_entries_of_older_versions_stay_as_they_are() {
    for version in OLD {
        let was = stored(version, "mine.mb");
        let store = QuickPhraseStore::read(Some(was.as_bytes()), None);
        assert_eq!(10, store.mine.entries.len());
        assert!(store.mine.entries.iter().all(|e| !e.variables), "{version}");
        assert_eq!(was, store.mine_text(), "{version}");
    }
}

// @Uat("ST-690")
#[test]
fn custom_phrases_of_older_versions_stay_as_they_are_opened_and_saved_in_the_editor() {
    for version in OLD {
        let was = stored(version, "customphrase");
        let all = CustomPhrases::parse(&was).all();
        assert_eq!(was, CustomPhrases::format(&all), "{version}");
        let edited: Vec<Phrase> = all
            .iter()
            .map(|p| {
                let (text, ticked) = Phrase::form_of(&p.value);
                Phrase { value: Phrase::value_of(&text, ticked), ..p.clone() }
            })
            .collect();
        assert_eq!(was, CustomPhrases::format(&edited), "{version}");
    }
}

// @Uat("ST-690")
#[test]
fn sliding_columns_of_older_versions_stay_as_they_are() {
    for version in OLD {
        let was = stored(version, "scroll_lists");
        let mut store = ScrollListStore::parse(&was);
        assert!(store.is_set("nine") && store.is_set("url"));
        assert_eq!(was, store.serialize(), "{version}");
        let items = store.get("nine");
        assert!(!items.iter().any(|i| matches!(i, ScrollItem::Variables(_))), "{version}");
        store.set("nine", items);
        assert_eq!(was, store.serialize(), "{version}");
    }
}

fn new_files() -> (String, String, String) {
    let mut quick = QuickPhraseStore::read(Some(stored("0.8.0", "mine.mb").as_bytes()), None);
    let entry = QuickPhraseEntry { key: "sj".into(), content: "$month月$day日到".into(), ..Default::default() };
    assert!(quick.put(None, entry.ticked(true), 1));
    let mut phrases = CustomPhrases::parse(&stored("0.8.0", "customphrase")).all();
    let more = [("sja", "$fullhour:$minute", true), ("sjb", "#标签", false), ("sjc", "#$minute", false)];
    phrases.extend(more.map(|(k, text, on)| Phrase { key: k.into(), order: 1, value: Phrase::value_of(text, on) }));
    let mut lists = ScrollListStore::parse(&stored("0.8.0", "scroll_lists"));
    let mut nine = lists.get("nine");
    nine.push(ScrollItem::Variables("$fullhour:$minute".into()));
    lists.set("nine", nine);
    (quick.mine_text(), CustomPhrases::format(&phrases), lists.serialize())
}

// `data/variables/new`: what 0.8.0's own reader was run on
#[test]
fn what_is_ticked_is_written_as_the_files_older_versions_were_shown() {
    let (quick, phrases, lists) = new_files();
    if let Some(dir) = std::env::var_os("VARIABLES_OUT").map(PathBuf::from) {
        for (name, text) in [("mine.mb", &quick), ("customphrase", &phrases), ("scroll_lists", &lists)] {
            std::fs::write(dir.join(name), text).unwrap();
        }
    }
    assert_eq!(stored("new", "mine.mb"), quick);
    assert_eq!(stored("new", "customphrase"), phrases);
    assert_eq!(stored("new", "scroll_lists"), lists);

    let store = QuickPhraseStore::read(Some(quick.as_bytes()), None);
    let ticked: Vec<_> = store.mine.entries.iter().filter(|e| e.variables).map(|e| e.content.as_str()).collect();
    assert_eq!(vec!["$month月$day日到"], ticked);
    assert_eq!(quick, store.mine_text());
    let read = ScrollListStore::parse(&lists);
    assert!(!read.newer() && read.get("nine").contains(&ScrollItem::Variables("$fullhour:$minute".into())));
    assert_eq!(lists, read.serialize());
    // the last item of variables gone, older versions read the lists again
    let mut read = read;
    let plain = read.get("nine").into_iter().filter(|i| !matches!(i, ScrollItem::Variables(_))).collect();
    read.set("nine", plain);
    assert_eq!(stored("0.8.0", "scroll_lists"), read.serialize());
}

// @Uat("ST-691")
#[test]
fn an_import_and_a_folder_change_leave_the_tick_and_a_mark_without_its_entry_is_nothing() {
    let e =
        |key: &str, content: &str| QuickPhraseEntry { key: key.into(), content: content.into(), ..Default::default() };
    let mut mine = QuickPhraseStore::read(None, None);
    assert!(mine.put(None, e("a", "$day").ticked(true), 1));
    assert!(!mine.put(None, e("a", "$day"), 2), "one entry, ticked or not");
    let file = "#youmo-quickphrase-v2\na $day\n【变量】\nb $year\n【变量】\n【目录】甲\nc $year\n【变量】\nd 无\n";
    let told = mine.import(file.as_bytes()).unwrap();
    assert_eq!((3, 1), (told.added, told.duplicates));
    let ticks: Vec<_> = mine.mine.entries.iter().map(|e| (e.key.as_str(), e.variables)).collect();
    assert_eq!(vec![("a", true), ("b", true), ("c", false), ("d", false)], ticks);
    // unticked in the editor
    assert!(mine.put(Some(&e("a", "$day").ticked(true)), e("a", "$day"), 3));
    assert!(!mine.mine.entries[0].variables);
}
