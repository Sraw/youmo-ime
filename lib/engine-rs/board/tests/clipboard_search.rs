// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The clipboard searched by letters: pinyin, first letters and English, over the recent and the favourites.

use youmo_board::clipboard_search::{ClipboardSearch, LIMIT};
use youmo_engine::pinyin::syllables;

fn search() -> ClipboardSearch {
    let readings = [
        ('去', "qu"),
        ('公', "gong"),
        ('园', "yuan"),
        ('散', "san"),
        ('步', "bu"),
        ('北', "bei"),
        ('京', "jing"),
        ('会', "hui"),
    ];
    ClipboardSearch::of(&readings.map(|(c, r)| (c.into(), vec![syllables().id(r)])).into())
}

/// The entries found, each with what matched of it.
fn found(query: &str) -> Vec<(&'static str, String)> {
    // the recent, latest first, then the favourite
    let texts = ["散会", "my Gmail", "去公园散步", "北京"];
    let units = texts.map(|t| t.encode_utf16().collect::<Vec<_>>());
    let hits = search().search(units.iter().map(Vec::as_slice), query, LIMIT, || true);
    hits.into_iter().map(|(i, at)| (texts[i], String::from_utf16(&units[i][at]).unwrap())).collect()
}

// @Uat("TB-80")
#[test]
fn first_letters_and_english_find_what_they_match_in_both_pages() {
    for (query, entry, matched) in [
        ("gy", "去公园散步", "公园"),
        ("bj", "北京", "北京"),
        ("gmail", "my Gmail", "Gmail"),
        ("gongyuan", "去公园散步", "公园"),
    ] {
        assert_eq!(vec![(entry, matched.to_string())], found(query), "{query}");
    }
}

// @Uat("TB-81")
#[test]
fn letters_nothing_is_read_by_find_nothing() {
    assert!(found("zz").is_empty());
}
