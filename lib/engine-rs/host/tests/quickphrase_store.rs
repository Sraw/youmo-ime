// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The changes to the user's quick phrases as Kotlin's ime-core makes them (parity/panels/).

#[path = "../../board/tests/keys/mod.rs"]
mod keys;

use keys::{or_null, said, same};
use youmo_host::quickphrase_book::{QuickPhraseEntry, files};
use youmo_host::quickphrase_store::{MAX_ENTRIES, QuickPhraseStore, Removed};

fn entry(s: &str) -> QuickPhraseEntry {
    let p: Vec<&str> = s.split(' ').collect();
    let (key, note) = files::split(p[0]);
    QuickPhraseEntry { key, content: p[1].into(), note, folder: p[2].into(), ..Default::default() }
}

#[test]
fn changes_as_kotlin() {
    same("panels/quick-phrase-store", |f| {
        let mut store = QuickPhraseStore::read(Some(f[1].as_bytes()), Some(f[2]));
        let old = (!f[3].is_empty()).then(|| entry(f[3]));
        let new = entry(f[4]);
        let (first, second) = f[5].split_once(' ').unwrap_or((f[5], ""));
        let mut told = String::new();
        let changed = match f[0] {
            "put" => store.put(old.as_ref(), new, first.parse().unwrap()),
            "restore" => {
                store.restore(Removed { entry: new, index: first.parse().unwrap(), used_at: second.parse().ok() })
            }
            "remove" => store.remove(&new).is_some_and(|r| {
                told = format!("{} {} {} {}", files::joined(&r.entry), r.entry.folder, r.index, or_null(r.used_at));
                true
            }),
            "used" => store.mark_used(&new, first.parse().unwrap()),
            "add" => store.add_folder(first),
            "rename" => store.rename_folder(first, second),
            "delete" => store.delete_folder(first).is_some_and(|n| {
                told = n.to_string();
                true
            }),
            _ => {
                let i = store.import(f[5].as_bytes()).unwrap();
                told =
                    format!("{} {} {} {} {} {}", i.added, i.duplicates, i.too_long, i.bad_key, i.keyless, i.over_limit);
                i.changed
            }
        };
        let texts = [store.mine_text(), store.used_text()].map(|t| or_null(changed.then_some(t)));
        said![changed, told, texts[0], texts[1]]
    });
}

// QuickPhraseManagerTest's: an import past the limit; a list already past it is kept whole
#[test]
fn an_import_stops_at_the_limit() {
    let lines = |name: &str, n: usize| (0..n).map(|i| format!("{name} {name}{i}\n")).collect::<String>();
    let mut store = QuickPhraseStore::read(Some(lines("a", MAX_ENTRIES - 1).as_bytes()), None);
    let i = store.import(lines("b", 3).as_bytes()).unwrap();
    assert_eq!((true, 1, 2, MAX_ENTRIES), (i.changed, i.added, i.over_limit, store.mine.entries.len()));
    let mut store = QuickPhraseStore::read(Some(lines("a", MAX_ENTRIES + 2).as_bytes()), None);
    let i = store.import(lines("b", 3).as_bytes()).unwrap();
    assert_eq!((false, 0, 3, MAX_ENTRIES + 2), (i.changed, i.added, i.over_limit, store.mine.entries.len()));
}
