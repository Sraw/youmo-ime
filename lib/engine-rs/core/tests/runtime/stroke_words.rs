// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画's words ready ranked: the text pack's file, or the cache made where an older pack has none.

use super::indexing::Later;
use crate::small::*;
use std::sync::Arc;
use std::sync::atomic::Ordering::SeqCst;
use youmo_engine::PinyinData;
use youmo_engine::data::{CodeTable, WordIndex};
use youmo_engine::runtime::Engines;
use youmo_engine::runtime::UserWordKind;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::STROKE;
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::lexicon::Additions;
use youmo_engine::stroke::{Strokes, char_score, rank_words};

const CACHE: &str = "stroke-words.ymc";
const INDEX: &str = "merged.strokes.ymc";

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

#[test]
fn what_is_ranked_is_typed_at_once_and_written_on_the_background_thread() {
    let disk = Disk::new();
    let w = older(&disk);
    let later = Arc::new(Later::default());
    w.start.borrow_mut().warm_ups = Some(later.clone());
    w.run(|e| {
        assert_eq!(split(e).first().map(String::as_str), Some("你好"));
        assert!(left(&disk).is_empty() && later.queued() == 1, "no key waits for the disk");
        later.run_all();
        assert_eq!(left(&disk), [CACHE]);
        assert_eq!(std::fs::read(disk.dir.join(CACHE)).unwrap(), ranked(&w));
    });
    // read from there after, nothing written again
    disk.refusing.full.store(true, SeqCst);
    types(&w);
    assert!(w.told().is_empty());
}

// 笔画's world with [merged] merged into the base, its index in [disk]: made by the app or here
fn with_merged(disk: &Disk, stamp: &str, merged: &[&str], by_app: bool) -> World {
    let mut w = older(disk);
    w.put(files::STROKE_DATA, strokes(&[("你", "psnpzsn"), ("好", "zphzsh"), ("拟", "hsh"), ("妤", "zphzzh")]));
    let additions = w.dictionary(stamp, merged);
    w.additions = Some(Additions { indexes: Some(disk.files()), indexes_made: by_app, ..additions });
    w
}

fn has(listed: &[String], word: &str) -> bool {
    listed.iter().any(|t| t == word)
}

fn list(w: &World, keys: &str) -> Vec<String> {
    w.run(|e| {
        e.reset(STROKE);
        let last = keys.chars().map(|k| e.press(STROKE, event::HARD_CHAR, k as i32)).last().unwrap();
        listed(&last)
    })
}

const MERGED: [&str; 4] = ["你妤 ni'yu 5", "你好 ni'hao 9", "好你 hao'ni 2", "妤拟你妤妤 yu'ni'ni'yu'yu 1"];

// typed, 妤拟你妤妤 is listed: no sentence the model would put among its few
fn types_merged(e: &mut Engines<'_>) -> bool {
    e.reset(STROKE);
    let last = "z'h'p'z'z".chars().map(|k| e.press(STROKE, event::HARD_CHAR, k as i32)).last().unwrap();
    has(&listed(&last), "妤拟你妤妤")
}

// @Uat("TBL-144")
#[test]
fn a_merged_dictionarys_words_come_after_the_dictionarys_with_a_split_alone() {
    let disk = Disk::new();
    let w = with_merged(&disk, "a", &MERGED, false);
    // 你好 is the dictionary's, once and first
    let both = list(&w, "p'z");
    assert_eq!(both[..2], ["你好", "你妤"], "{both:?}");
    assert_eq!(both.iter().filter(|t| *t == "你好").count(), 1);
    assert_eq!(list(&w, "z'p").first().map(String::as_str), Some("好你"));
    assert!(w.run(types_merged));
    assert!(!has(&list(&w, "psn"), "你妤"));
    assert_eq!(left(&disk), [INDEX, CACHE]);
    // the same file again, no other made
    disk.refusing.full.store(true, SeqCst);
    assert_eq!(list(&w, "p'z"), both);
    assert!(w.told().is_empty(), "{:?}", w.told());
}

#[test]
fn a_merged_dictionary_made_again_or_its_index_damaged_is_indexed_again() {
    let disk = Disk::new();
    assert!(with_merged(&disk, "a", &MERGED, false).run(types_merged));
    let path = disk.dir.join(INDEX);
    let made = std::fs::read(&path).unwrap();
    std::fs::write(&path, &made[..made.len() / 2]).unwrap();
    assert!(with_merged(&disk, "a", &MERGED, false).run(types_merged));
    assert_eq!(std::fs::read(&path).unwrap(), made);
    assert!(!with_merged(&disk, "b", &MERGED[..3], false).run(types_merged));
    assert_ne!(std::fs::read(&path).unwrap(), made);
}

// the iPhone's keyboard: neither the memory to make one nor a directory it may write
#[test]
fn a_keyboard_whose_app_makes_the_indexes_only_opens_a_whole_one_that_fits() {
    let disk = Disk::new();
    let w = with_merged(&disk, "a", &MERGED, true);
    assert_eq!(list(&w, "p'z").first().map(String::as_str), Some("你好"));
    assert!(!w.run(types_merged));
    assert!(left(&disk).is_empty() && w.told().is_empty());
    with_merged(&disk, "a", &MERGED, false).run(types_merged);
    std::fs::remove_file(disk.dir.join(CACHE)).unwrap();
    assert!(w.run(types_merged));
    // of the dictionary before the last import
    assert!(!with_merged(&disk, "b", &MERGED, true).run(types_merged));
    // made while the keyboard was open: there once told
    let index = std::fs::read(disk.dir.join(INDEX)).unwrap();
    std::fs::remove_file(disk.dir.join(INDEX)).unwrap();
    w.run(|e| {
        assert!(!types_merged(e));
        std::fs::write(disk.dir.join(INDEX), &index).unwrap();
        e.reload(w.additions.clone().unwrap());
        assert!(types_merged(e));
    });
    assert_eq!(left(&disk), [INDEX]);
}

#[test]
fn a_merged_word_blocked_is_listed_no_more() {
    let disk = Disk::new();
    let user = Disk::new();
    let w = with_merged(&disk, "a", &MERGED, false).on(user.files());
    w.run(|e| {
        split(e);
        let at = e.at(STROKE, "你妤");
        e.press(STROKE, event::BLOCK, at);
        assert!(!has(&split(e), "你妤"));
        assert!(e.all_user_words().iter().any(|u| u.kind == UserWordKind::Blocked));
    });
    assert!(!has(&list(&w, "p'z"), "你妤"));
}

#[test]
fn an_index_there_was_no_room_for_is_made_as_the_strokes_come_up_again() {
    let disk = Disk::new();
    let w = with_merged(&disk, "a", &MERGED, false);
    w.run(|e| {
        disk.refusing.full.store(true, SeqCst);
        assert!(!types_merged(e) && !w.told().is_empty());
        disk.refusing.full.store(false, SeqCst);
        assert!(!types_merged(e), "not at each key");
        assert!(e.block_word("你你", "ni'ni"));
        assert!(types_merged(e));
    });
}
