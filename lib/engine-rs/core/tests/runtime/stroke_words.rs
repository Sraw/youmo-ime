// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画's words ready ranked: the text pack's file, or the cache made where an older pack has none.

use crate::small::*;
use std::sync::atomic::Ordering::SeqCst;
use youmo_engine::PinyinData;
use youmo_engine::data::{CodeTable, WordIndex};
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::STROKE;
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::lexicon::Additions;
use youmo_engine::stroke::{Strokes, char_score, rank_words};

const CACHE: &str = "stroke-words.ymc";

fn words(more: &[(&str, f32, &str)]) -> Vec<u8> {
    let all = [("你好", -3.0, "ni hao"), ("拟好", -4.0, "ni hao"), ("你你", -5.0, "ni ni")];
    all.iter().chain(more).fold(pinyin(), |p, &(text, score, read)| p.word(text, score, read)).bytes()
}

/// An older pack's world, what it makes kept on [disk].
fn older(disk: &Disk) -> World {
    let mut w = World::new();
    w.put(files::PINYIN_DATA, words(&[]));
    w.put(files::STROKE_DATA, strokes(&[("你", "psnpzsn"), ("好", "zphzsh"), ("拟", "hsh")]));
    w.additions = Some(Additions { indexes: Some(disk.files()), ..Additions::default() });
    w
}

fn split(e: &mut Engines<'_>) -> Vec<String> {
    e.reset(STROKE);
    e.press(STROKE, event::HARD_CHAR, 'p' as i32);
    e.press(STROKE, event::HARD_CHAR, '\'' as i32);
    listed(&e.press(STROKE, event::HARD_CHAR, 'z' as i32))
}

/// 你好 first, by a key alone or after every piece of the warm-up.
fn types(w: &World) {
    w.run(|e| assert_eq!(split(e).first().map(String::as_str), Some("你好")));
    w.run(|e| {
        e.reset(STROKE);
        while e.warm_up() {}
        assert_eq!(split(e).first().map(String::as_str), Some("你好"));
    });
}

fn left(disk: &Disk) -> Vec<String> {
    disk.files().files()
}

fn ranked(w: &World) -> Vec<u8> {
    let data = PinyinData::open(&w.blobs.0[files::PINYIN_DATA], true).unwrap();
    let index = WordIndex::new(&data.vocabulary, data.model.vocabulary_size as usize);
    let table = CodeTable::open(&w.blobs.0[files::STROKE_DATA], true).unwrap();
    rank_words(&Strokes::new(table, char_score(&data, &index)).unwrap(), &data, &index)
}

#[test]
fn an_older_packs_words_are_ranked_once_and_read_from_the_cache_after() {
    let disk = Disk::new();
    let w = older(&disk);
    types(&w);
    assert_eq!(left(&disk), [CACHE]);
    let path = disk.dir.join(CACHE);
    let made = std::fs::read(&path).unwrap();
    assert_eq!(made, ranked(&w), "as the pack's build makes it");
    // no file is made again: one refused would be told by its absence
    disk.refusing.full.store(true, SeqCst);
    types(&w);
    assert_eq!(std::fs::read(&path).unwrap(), made);
    assert!(w.told().is_empty());
}

#[test]
fn a_full_disk_leaves_the_words_ranked_for_this_time() {
    let disk = Disk::new();
    let w = older(&disk);
    disk.refusing.full.store(true, SeqCst);
    types(&w);
    assert!(left(&disk).is_empty());
    disk.refusing.full.store(false, SeqCst);
    types(&w);
    assert_eq!(left(&disk), [CACHE]);
}

#[test]
fn a_build_killed_on_the_way_leaves_no_cache_and_the_next_sweeps_what_it_left() {
    let disk = Disk::new();
    let w = older(&disk);
    disk.refusing.killed_at_rename.store(true, SeqCst);
    let killed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| types(&w)));
    assert!(killed.is_err());
    let unfinished = left(&disk);
    assert!(matches!(&unfinished[..], [f] if f.starts_with(CACHE) && f.ends_with(".ymc.tmp")), "{unfinished:?}");
    disk.refusing.killed_at_rename.store(false, SeqCst);
    types(&w);
    assert_eq!(left(&disk), [CACHE]);
}

#[test]
fn a_damaged_cache_or_another_packs_is_made_again() {
    let disk = Disk::new();
    let mut w = older(&disk);
    types(&w);
    let path = disk.dir.join(CACHE);
    let made = std::fs::read(&path).unwrap();
    for damage in [
        |b: &mut Vec<u8>| *b.last_mut().unwrap() ^= 1,
        |b: &mut Vec<u8>| b.truncate(b.len() / 2),
        |b: &mut Vec<u8>| b.clear(),
    ] {
        let mut bytes = made.clone();
        damage(&mut bytes);
        std::fs::write(&path, bytes).unwrap();
        types(&w);
        assert_eq!(std::fs::read(&path).unwrap(), made);
    }
    // the pack changed under it, its words ranked otherwise
    w.put(files::PINYIN_DATA, words(&[("拟你", -1.0, "ni ni")]));
    types(&w);
    let now = std::fs::read(&path).unwrap();
    assert!(now != made && now == ranked(&w));
}

#[test]
fn a_packs_own_file_is_read_where_it_is_and_the_cache_let_go() {
    let disk = Disk::new();
    let mut w = older(&disk);
    types(&w);
    let ranked = ranked(&w);
    w.put(files::STROKE_WORDS, ranked.clone());
    types(&w);
    assert!(left(&disk).is_empty());
    // of other data, or in a later form: as with a pack that has none
    w.put(files::PINYIN_DATA, words(&[("拟你", -1.0, "ni ni")]));
    types(&w);
    assert_eq!(left(&disk), [CACHE]);
    w.put(files::PINYIN_DATA, words(&[]));
    let mut later = ranked;
    later[20] += 1;
    w.put(files::STROKE_WORDS, later);
    types(&w);
    assert_eq!(left(&disk), [CACHE]);
}

// two keyboards, or the app and the keyboard
#[test]
fn builds_at_once_each_leave_a_whole_file() {
    let disk = Disk::new();
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                for _ in 0..10 {
                    let _ = std::fs::remove_file(disk.dir.join(CACHE));
                    types(&older(&disk));
                }
            });
        }
    });
    types(&older(&disk));
    assert_eq!(left(&disk), [CACHE]);
}
