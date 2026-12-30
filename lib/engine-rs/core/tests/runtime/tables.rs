// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The tables through the engines: their keyboards, slips, pinyin lookups, predictions and blocks, and 五笔's two
//! versions.

use crate::small::*;
use std::sync::atomic::Ordering::SeqCst;
use youmo_engine::handwriting::InkReading;
use youmo_engine::learn::control::Span;
use youmo_engine::learn::control::backup_ops::{BackupOp, BackupResult};
use youmo_engine::learn::control::learning_op::{
    BlockScope, CandidateAct, LearningOp, LearningResult, Listed, ListedItem, MenuItem, OnCandidate, WordKind,
};
use youmo_engine::learn::record::{Code, kinds, words};
use youmo_engine::learn::records::{FORMAT, SnapshotWriter};
use youmo_engine::learn::testing::{firsts_in, folded_record_of_073, forgets_of_073, record_of_073};
use youmo_engine::learn::{LearnLog, LearnRecord, Row, log};
use youmo_engine::pinyin::{GROUP_SYMBOLS, Near, Touch, ZhuyinKeys};
use youmo_engine::runtime::EngineHost;
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{CANGJIE, ENGLISH, STROKE, T9, WUBI_PINYIN, WUBI98, ZHUYIN_NINE, ZIRANMA};
use youmo_engine::runtime::keyboard::{AGAIN, GLIDE, INK, LOOKUP, event};
use youmo_engine::runtime::settings::{EngineSettings, TableSettings};
use youmo_engine::runtime::{Engines, UserWord, UserWordKind};
use youmo_engine::session::{Action, Context, GlideReading, Offer, Snapshot};
use youmo_engine::table::{KeyLabels, TableRoots};
use youmo_engine::text::{Text, u16s};

/// 你好 follows 好, and is offered after it; [nin]: 你 read nin too, likelier than ni.
fn world(nin: bool) -> World {
    let mut data = Pinyin::new().scored("你", -2.0).read("你", "ni", if nin { -1.0 } else { 0.0 });
    if nin {
        data = data.read("你", "nin", 0.0);
    }
    let data = data.word("好", -2.5, "hao").word("你好", -3.0, "ni hao").after("好", "你好", -0.5);
    let mut w = World::of(data);
    w.put_table("wbx.data", wubi(&[("wqiy", "你"), ("vbg", "好"), ("vbgf", "妤")]));
    w
}

fn has(shown: &[String], text: &str) -> bool {
    shown.iter().any(|t| t == text)
}

fn types(e: &mut Engines<'_>, keys: &str, text: &str) -> bool {
    let found = has(&e.afresh(WUBI, keys), text);
    e.reset(WUBI);
    found
}

fn done(r: LearningResult) -> i64 {
    let LearningResult::Done(undo) = r else { panic!("{r:?}") };
    undo
}

fn items(e: &mut Engines<'_>, list: Listed) -> Vec<ListedItem> {
    let LearningResult::Listed(items) = e.apply(None, &LearningOp::ListItems(list)) else { panic!() };
    items
}

/// What [e] shows after 好 written on pinyin's pad.
fn after_hao_written(e: &mut Engines<'_>) {
    let reading = InkReading::new(vec![u16s("好")], vec![0.0]);
    let ink = Action::Ink { piece: e.ink_ended() + 1, reading: Some(reading) };
    e.sent(PINYIN, INK, &ink);
    e.press(PINYIN, event::PICK, 0);
}

#[test]
fn a_tables_prediction_blocked_is_the_lexicons() {
    world(false).run(|e| {
        assert_eq!(text(&e.keys(WUBI, "vbg ").commit), "好");
        let at = e.at(WUBI, "你好");
        assert!(e.offered(WUBI, at, Offer::Block));
        e.press(WUBI, event::BLOCK, at);
        assert_eq!(e.words(UserWordKind::Blocked), ["你好"]);
    });
}

#[test]
fn a_tables_prediction_is_turned_off_after_its_word_and_on_again_by_its_undo() {
    world(false).run(|e| {
        e.keys(WUBI, "vbg ");
        let at = e.at(WUBI, "你好");
        let LearningResult::Menu(menu) = e.act(WUBI, CandidateAct::Menu, at, "你好") else { panic!() };
        assert!(menu.items.contains(&MenuItem::NoPredict) && menu.scope == BlockScope::Everywhere, "{menu:?}");
        let undo = done(e.act(WUBI, CandidateAct::NoPredict, at, "你好"));
        let off = items(e, Listed::NoPredict);
        // no code: what pinyin and handwriting turn off after 好 too
        let item = |i: &ListedItem| (i.code.clone(), text(&i.prev), text(&i.text));
        assert_eq!(off.iter().map(item).collect::<Vec<_>>(), [(None, "好".into(), "你好".into())]);
        assert!(!has(&listed(&e.press(WUBI, event::CHAR, AGAIN)), "你好"));
        e.apply(Some(WUBI), &LearningOp::Undo(undo));
        assert!(has(&listed(&e.press(WUBI, event::CHAR, AGAIN)), "你好"));
        let at = e.at(WUBI, "你好");
        e.act(WUBI, CandidateAct::NoPredict, at, "你好");
        e.reset(WUBI);
        assert!(!has(&listed(&e.keys(WUBI, "vbg ")), "你好"));
    });
}

// in a table and on the handwriting pad
#[test]
fn a_prediction_forgotten_is_so_by_its_text_and_the_word_a_table_remembered_goes() {
    let on_wubi = |e: &mut Engines<'_>| {
        e.reset(WUBI);
        e.keys(WUBI, "vbg ");
    };
    type Rows<'a> = (&'a str, &'a dyn Fn(&mut Engines<'_>));
    let rows: [Rows<'_>; 2] = [(WUBI, &on_wubi), (PINYIN, &after_hao_written)];
    for (im, after_hao) in rows {
        let disk = Disk::new();
        disk.remembered(&[("wqvb", "你好")]);
        world(false).on(disk.files()).wubi_shown().run(|e| {
            assert!(types(e, "wqvb", "你好"));
            after_hao(e);
            assert_eq!(e.pick(im, "你好"), "你好", "{im}");
            after_hao(e);
            let at = e.at(im, "你好");
            assert!(e.offered(im, at, Offer::Forget), "{im}");
            e.press(im, event::FORGET, at);
            e.reset(im);
            assert!(!types(e, "wqvb", "你好"), "{im}");
        });
        let forgotten = disk.records().into_iter().filter_map(|r| match r {
            LearnRecord::Forget { text: t, .. } => Some(text(&t)),
            _ => None,
        });
        assert_eq!(forgotten.collect::<Vec<_>>(), ["你好"], "{im}");
    }
}

#[test]
fn a_prediction_forgotten_on_the_pad_is_so_however_it_reads() {
    world(true).run(|e| {
        for _ in 0..2 {
            e.afresh(PINYIN, "ninhao");
            e.pick(PINYIN, "你");
            e.press(PINYIN, event::PICK, 0);
            e.reset(PINYIN);
        }
        let nin_hao = |e: &mut Engines<'_>| {
            e.user_words(UserWordKind::Learned).iter().any(|w| w.text == u16s("你好") && w.pinyin == u16s("nin hao"))
        };
        assert!(nin_hao(e));
        after_hao_written(e);
        e.pick(PINYIN, "你好");
        after_hao_written(e);
        let at = e.at(PINYIN, "你好");
        e.press(PINYIN, event::FORGET, at);
        assert!(!nin_hao(e));
    });
}

#[test]
fn a_code_typed_is_blocked_under_it_alone_kept_by_the_clear_of_what_was_learned() {
    let disk = Disk::new();
    disk.remembered(&[("wqvb", "你好")]);
    world(false).on(disk.files()).wubi_shown().run(|e| {
        let block = |e: &mut Engines<'_>| {
            e.reset(WUBI);
            e.keys(WUBI, "vbg");
            let at = e.at(WUBI, "好");
            let LearningResult::Menu(menu) = e.act(WUBI, CandidateAct::Menu, at, "好") else { panic!() };
            assert_eq!(menu.scope, BlockScope::UnderCode);
            done(e.act(WUBI, CandidateAct::Block, at, "好"));
            assert!(!types(e, "vbg", "好"));
        };
        block(e);
        let blocks = items(e, Listed::TableBlocks);
        let code = Code::new(kinds::table(&u16s(WUBI)), u16s("vbg"));
        assert_eq!(blocks.len(), 1);
        assert_eq!(
            (blocks[0].code.as_ref(), text(&blocks[0].text).as_str(), blocks[0].blocked),
            (Some(&code), "好", true)
        );
        e.apply(None, &LearningOp::RemoveItems(blocks));
        assert!(items(e, Listed::TableBlocks).is_empty() && types(e, "vbg", "好"));
        block(e);
        for (all, good, remembered) in [(false, false, true), (true, true, false)] {
            assert!(matches!(e.apply(None, &LearningOp::ClearLearned(all)), LearningResult::Cleared(_)));
            assert_eq!((types(e, "vbg", "好"), types(e, "wqvb", "你好")), (good, remembered), "everything: {all}");
        }
    });
}

// @Uat("TBL-104")
#[test]
fn a_word_blocked_in_pinyin_or_in_a_table_is_shown_by_neither_though_it_is_the_tables_own() {
    let rows: [(&str, &[(&str, &str)]); 2] =
        [("alone", &[("wqvb", "你好")]), ("beside another", &[("wqvb", "你好"), ("wqvb", "拟好")])];
    for (why, coded) in rows {
        for im in [PINYIN, WUBI] {
            let mut w = world(false);
            let entries = [&[("wqiy", "你"), ("vbg", "好")], coded].concat();
            w.put_table("wbx.data", wubi(&entries));
            w.run(|e| {
                let shown = |e: &mut Engines<'_>, im: &str, keys: &str| {
                    let found = has(&e.afresh(im, keys), "你好");
                    e.reset(im);
                    found
                };
                // a code of one word commits itself: read one key before
                let keys = |im: &str| if im == PINYIN { "nihao" } else { "wqv" };
                e.afresh(im, keys(im));
                let at = e.at(im, "你好");
                let LearningResult::Menu(menu) = e.act(im, CandidateAct::Menu, at, "你好") else { panic!() };
                assert_eq!(menu.scope, BlockScope::Everywhere, "{why} {im}");
                let undo = done(e.act(im, CandidateAct::Block, at, "你好"));
                assert_eq!(e.words(UserWordKind::Blocked), ["你好"], "{why} {im}");
                assert!(items(e, Listed::TableBlocks).is_empty(), "{why} {im}");
                assert_eq!([PINYIN, WUBI].map(|im| shown(e, im, keys(im))), [false, false], "{why} {im}");
                // the code commits nothing by itself that it did not before
                e.reset(WUBI);
                let full = e.keys(WUBI, "wqvb");
                assert_eq!(text(&full.commit), "", "{why} {im}");
                assert_eq!(has(&listed(&full), "拟好"), coded.len() > 1, "{why} {im}");
                e.reset(WUBI);
                e.apply(Some(im), &LearningOp::Undo(undo));
                assert_eq!([PINYIN, WUBI].map(|im| shown(e, im, keys(im))), [true, true], "{why} {im}");
            });
        }
    }
}

// 大夫 reads da fu and dai fu, and the user has it read da hu too
// @Uat("TBL-105")
#[test]
fn a_word_blocked_in_a_table_or_in_strokes_is_shown_by_none_of_its_readings() {
    const READINGS: [&str; 3] = ["dafu", "daifu", "dahu"];
    for (im, keys) in [(WUBI, "dfu"), (STROKE, "h'h")] {
        let data = Pinyin::new().word("大", -2.0, "da").read("大", "dai", -1.0).word("夫", -2.0, "fu");
        let data = data.word("大夫", -3.0, "dai fu").read("大夫", "da fu", -1.0).word("虎", -2.0, "hu");
        let mut w = World::of(data);
        w.put(files::STROKE_DATA, strokes(&[("大", "hpn"), ("夫", "hhpn")]));
        w.put_table("wbx.data", wubi(&[("dddd", "大"), ("fufu", "夫"), ("dfuf", "大夫")]));
        w.run(|e| {
            assert!(e.add_word("大夫", "da hu"));
            let shown = |e: &mut Engines<'_>| {
                READINGS.map(|keys| {
                    let found = has(&e.afresh(PINYIN, keys), "大夫");
                    e.reset(PINYIN);
                    found
                })
            };
            assert_eq!(shown(e), [true; 3], "{im}");
            e.afresh(im, keys);
            let at = e.at(im, "大夫");
            let undo = done(e.act(im, CandidateAct::Block, at, "大夫"));
            e.reset(im);
            assert_eq!(shown(e), [false; 3], "{im}");
            e.apply(Some(im), &LearningOp::Undo(undo));
            assert_eq!(shown(e), [true; 3], "{im}");
            assert!(e.words(UserWordKind::Blocked).is_empty(), "{im}");
            // any of its readings off the blocked words unblocks it
            e.afresh(im, keys);
            done(e.act(im, CandidateAct::Block, at, "大夫"));
            let listed = e.user_words(UserWordKind::Blocked);
            assert_eq!(listed.len(), 3, "{im}");
            let undo = done(e.apply(None, &LearningOp::RemoveWords(listed[..1].to_vec())));
            assert!(e.words(UserWordKind::Blocked).is_empty(), "{im}");
            assert!(has(&e.afresh(im, keys), "大夫"), "{im}");
            e.reset(im);
            e.apply(None, &LearningOp::Undo(undo));
            assert_eq!(e.words(UserWordKind::Blocked).len(), 3, "{im}");
        });
    }
}

// neither says which reading it shows
// @Uat("TBL-105")
#[test]
fn a_word_blocked_in_handwriting_or_as_a_prediction_is_shown_by_none_of_its_readings() {
    const WORD: [&str; 2] = ["dafu", "daifu"];
    const CHARACTER: [&str; 2] = ["da", "dai"];
    let write = |e: &mut Engines<'_>, texts: [&str; 2]| {
        let reading = Some(InkReading::new(texts.map(u16s).to_vec(), vec![0.0; 2]));
        e.sent(PINYIN, INK, &Action::Ink { piece: 0, reading });
    };
    type Shows<'a> = &'a dyn Fn(&mut Engines<'_>);
    let typed: Shows = &|e| {
        e.afresh(PINYIN, "hao");
        e.pick(PINYIN, "好");
    };
    let written: Shows = &|e| {
        write(e, ["好", "夫"]);
        e.pick(PINYIN, "好");
    };
    let character: Shows = &|e| write(e, ["大", "夫"]);
    let cases = [
        ("pinyin's prediction", typed, "大夫", WORD),
        ("handwriting's prediction", written, "大夫", WORD),
        ("written", character, "大", CHARACTER),
    ];
    for (why, show, blocked, readings) in cases {
        let data = Pinyin::new().word("大", -2.0, "da").read("大", "dai", -1.0).word("夫", -2.0, "fu");
        let data = data.word("大夫", -3.0, "dai fu").read("大夫", "da fu", -1.0).word("好", -2.0, "hao");
        World::of(data.after("好", "大夫", -0.1)).run(|e| {
            let shown = |e: &mut Engines<'_>| {
                readings.map(|keys| {
                    let found = has(&e.afresh(PINYIN, keys), blocked);
                    e.reset(PINYIN);
                    found
                })
            };
            assert_eq!(shown(e), [true; 2], "{why}");
            show(e);
            let at = e.at(PINYIN, blocked);
            let undo = done(e.act(PINYIN, CandidateAct::Block, at, blocked));
            assert!(!has(&e.listed(PINYIN), blocked), "{why}");
            // what is left put in would end the undo
            e.press(PINYIN, event::RESET, event::RESET_DROP);
            assert_eq!(shown(e), [false; 2], "{why}");
            e.apply(Some(PINYIN), &LearningOp::Undo(undo));
            assert_eq!(shown(e), [true; 2], "{why}");
            assert!(e.words(UserWordKind::Blocked).is_empty(), "{why}");
        });
    }
}

// @Uat("WD-81")
#[test]
fn a_word_blocked_however_read_and_added_by_hand_as_one_reading_is_typed_in_the_tables_and_strokes_again() {
    let data = Pinyin::new().word("大", -2.0, "da").word("夫", -2.0, "fu");
    let mut w = World::of(data.word("大夫", -3.0, "dai fu").read("大夫", "da fu", -1.0));
    w.put(files::STROKE_DATA, strokes(&[("大", "hps"), ("夫", "hhps")]));
    w.put_table("wbx.data", wubi(&[("dddd", "大"), ("fwfw", "夫"), ("ddfw", "大夫")]));
    w.wubi_shown().run(|e| {
        let shown = |e: &mut Engines<'_>| {
            let typed = [(PINYIN, "dafu"), (PINYIN, "daifu"), (WUBI, "ddf"), (STROKE, "h'h")];
            typed.map(|(im, keys)| {
                let found = has(&e.afresh(im, keys), "大夫");
                e.reset(im);
                found
            })
        };
        assert_eq!(shown(e), [true; 4]);
        e.afresh(WUBI, "ddf");
        let at = e.at(WUBI, "大夫");
        done(e.act(WUBI, CandidateAct::Block, at, "大夫"));
        assert_eq!((shown(e), e.words(UserWordKind::Blocked).len()), ([false; 4], 2));
        assert!(e.add_word("大夫", "da fu"));
        assert_eq!(shown(e), [true; 4]);
        assert!(e.words(UserWordKind::Blocked).is_empty());
    });
}

#[test]
fn a_clear_of_everything_the_disk_refused_keeps_the_words_a_table_remembered() {
    let disk = Disk::new();
    disk.remembered(&[("wqvb", "你好")]);
    world(false).on(disk.files()).wubi_shown().run(|e| {
        assert!(types(e, "wqvb", "你好") && e.add_word("妮浩", "ni hao"));
        disk.refusing.creates.store(true, SeqCst);
        assert_eq!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Failed);
        disk.refusing.creates.store(false, SeqCst);
        assert!(types(e, "wqvb", "你好"));
        assert_eq!(e.words(UserWordKind::Added), ["妮浩"]);
    });
}

#[test]
fn what_a_table_looks_up_by_pinyin_is_learned_and_blocked_as_pinyins() {
    let disk = Disk::new();
    world(false).on(disk.files()).run(|e| {
        let found = |e: &mut Engines<'_>| types(e, "zni", "你");
        e.keys(WUBI, "zni");
        assert_eq!(e.pick(WUBI, "你"), "你");
        let codes: Vec<Code> = disk
            .records()
            .into_iter()
            .filter_map(|r| if let LearnRecord::Commit(c) = r { Some(c.rows) } else { None })
            .flatten()
            .map(|row| row.code)
            .collect();
        assert!(codes.contains(&Code::new(u16s(kinds::FULL), u16s("ni"))), "{codes:?}");
        assert!(codes.iter().all(|c| c.kind != kinds::table(&u16s(WUBI))), "{codes:?}");

        e.afresh(WUBI, "zni");
        let at = e.at(WUBI, "你");
        assert!(e.offered(WUBI, at, Offer::Block) && !e.offered(WUBI, at, Offer::Pin));
        let LearningResult::Menu(menu) = e.act(WUBI, CandidateAct::Menu, at, "你") else { panic!() };
        assert_eq!(menu.scope, BlockScope::Everywhere);
        let undo = done(e.act(WUBI, CandidateAct::Block, at, "你"));
        let blocked = e.user_words(UserWordKind::Blocked);
        assert_eq!((blocked.len(), &blocked[0].text, &blocked[0].pinyin), (1, &u16s("你"), &u16s("ni")));
        assert!(items(e, Listed::TableBlocks).is_empty() && !found(e));
        e.apply(Some(WUBI), &LearningOp::Undo(undo));
        assert!(found(e));
        e.afresh(WUBI, "zni");
        let at = e.at(WUBI, "你");
        e.press(WUBI, event::BLOCK, at);
        assert!(!found(e));
        e.remove_words(&blocked);
        assert!(found(e));
    });
}

#[test]
fn a_look_up_by_pinyin_with_the_habits_off_learns_nothing_and_offers_nothing_to_forget() {
    let disk = Disk::new();
    let commits = || disk.records().iter().filter(|r| matches!(r, LearnRecord::Commit(_))).count();
    world(false).on(disk.files()).run(|e| {
        for (habits, learned) in [(true, 1), (false, 1)] {
            e.set_use_habits(habits);
            e.afresh(WUBI, "zni");
            let at = e.at(WUBI, "你");
            assert!(habits || !e.offered(WUBI, at, Offer::Forget));
            assert_eq!(e.pick(WUBI, "你"), "你");
            assert_eq!(commits(), learned, "the habits used: {habits}");
        }
    });
}

#[test]
fn a_table_tells_its_roots_what_they_show_and_whether_it_looks_up_by_pinyin() {
    let mut w = World::new();
    w.put_table("cj.data", table("abcdefghijklmnopqrstuvwxyz", 5, &[], &[("onf", "你")]));
    let told = |e: &mut Engines<'_>, im: &str| e.table_keyboard(im).map(|k| (k.roots, k.labels, k.looking_up));
    w.run(|e| {
        // before its session, so without its table read
        assert_eq!(told(e, CANGJIE), Some((Some(TableRoots::cangjie()), KeyLabels::Names, false)));
        assert_eq!(told(e, WUBI), Some((Some(TableRoots::wubi86()), KeyLabels::None, false)));
        assert!(e.table_keyboard(WUBI).unwrap().keys.is_empty());
        assert_eq!(told(e, PINYIN), None);
        // 五笔 has no 拼 key: its z looks up
        e.press(WUBI, event::CHAR, LOOKUP);
        assert!(!told(e, WUBI).unwrap().2);
        e.press(CANGJIE, event::CHAR, LOOKUP);
        assert!(told(e, CANGJIE).unwrap().2);
        assert!(has(&listed(&e.keys(CANGJIE, "ni")), "你"));
        e.reset(CANGJIE);
        e.set_settings(wubi_settings(TableSettings { key_labels: Some("Roots".into()), ..TableSettings::default() }));
        assert!(told(e, CANGJIE).unwrap().2, "on still for the next keyboard");
        assert_eq!(told(e, WUBI).unwrap().1, KeyLabels::Roots);
    });
    assert!(World::new().run(|e| e.table_keyboard(CANGJIE)).is_some(), "its table missing");
}

// e tapped at its edge toward [side]
fn e_toward(side: char, dx: f32) -> Action {
    let near = Near { char: side as u16, nx: dx.signum(), ny: 0.0, nw: 1.0, nh: 1.0, stacked: false };
    let touch = Touch { dx, dy: 0.0, width_dp: 36.0, height_dp: 50.0, stacked: false, near: vec![near] };
    Action::Key { char: 'e' as u16, glided: false, at: 0.0, touch: Some(touch), caps_lock: false }
}

// @Uat("TBL-88")
#[test]
fn a_tap_into_an_empty_code_is_read_as_the_key_beside_it_and_marked_unless_slips_are_off() {
    let words = [("ab", "丙"), ("abr", "甲"), ("abrr", "甲甲"), ("abw", "乙"), ("x", "难"), ("xa", "难难")];
    let mut w = World::new();
    w.put_table("cj.data", table("abcdefghijklmnopqrstuvwxyz", 5, &[], &words));
    let after_ab = |e: &mut Engines<'_>, tap: &Action| -> Snapshot {
        e.reset(CANGJIE);
        e.keys(CANGJIE, "ab");
        e.sent(CANGJIE, 'e' as i32, tap)
    };
    let (toward_r, toward_w) = (e_toward('r', 0.45), e_toward('w', -0.45));
    w.run(|e| {
        let read = after_ab(e, &toward_r);
        assert_eq!(listed(&read), ["甲", "甲甲"]);
        assert_eq!((text(&read.preedit).as_str(), &read.preedit_marks[..]), ("日月口", &[(2, 2)][..]));
        // one candidate, yet read from a slip: the next key that cannot go on commits it
        let read = after_ab(e, &toward_w);
        assert_eq!((text(&read.commit).as_str(), listed(&read)), ("", vec!["乙".to_string()]));
        let next = e.keys(CANGJIE, "x");
        assert_eq!((text(&next.commit).as_str(), listed(&next)), ("乙", vec!["难".to_string(), "难难".into()]));
    });
    w.settings = EngineSettings { typos: false, ..EngineSettings::default() };
    w.run(|e| {
        assert!(after_ab(e, &toward_r).candidates.is_empty());
        after_ab(e, &toward_w);
        assert!(e.keys(CANGJIE, "x").commit.is_empty());
    });
}

// [ㄅㄉㄚ][ㄖㄥㄩ][ㄈㄌㄝ] spells nothing; the first's very right edge reads ㄐㄩㄝ, 角
#[test]
fn zhuyins_nine_keys_read_a_slip_unless_slips_are_off() {
    let group = |c: char| ZhuyinKeys::group_code(GROUP_SYMBOLS.iter().position(|g| g.contains(c)).unwrap());
    let keys = ['ㄅ', 'ㄩ', 'ㄝ'].map(group);
    let beside = Near { char: group('ㄐ'), nx: 1.0, ny: 0.0, nw: 1.0, nh: 1.0, stacked: false };
    for (dx, typos, read) in [(0.49, true, true), (0.0, true, false), (0.49, false, false)] {
        let mut w = World::new();
        w.settings.typos = typos;
        w.run(|e| {
            e.reset(ZHUYIN_NINE);
            for (i, &c) in keys.iter().enumerate() {
                let (dx, near) = if i == 0 { (dx, vec![beside.clone()]) } else { (0.0, vec![]) };
                let touch = Some(Touch { dx, dy: 0.0, width_dp: 100.0, height_dp: 50.0, stacked: false, near });
                e.sent(
                    ZHUYIN_NINE,
                    c as i32,
                    &Action::Key { char: c, glided: false, at: 0.0, touch, caps_lock: false },
                );
            }
            assert_eq!(has(&e.listed(ZHUYIN_NINE), "角"), read, "{dx} {typos}");
        });
    }
}

fn version(v98: bool) -> EngineSettings {
    let table = TableSettings { auto_select: Some(false), order_by_use: Some(true), ..TableSettings::default() };
    EngineSettings { page_size: 3, wubi98: v98, ..wubi_settings(table) }
}

fn shown_in(e: &mut Engines<'_>, v98: bool, code: &str) -> Vec<String> {
    e.set_settings(version(v98));
    let shown = e.afresh(WUBI, code);
    e.reset(WUBI);
    shown
}

#[test]
fn wubi_types_the_chosen_versions_codes_with_its_roots_and_looks_up_with_them() {
    World::new().run(|e| {
        for (v98, year, roots, hint) in
            [(true, true, TableRoots::wubi98(), "wqi"), (false, false, TableRoots::wubi86(), "wqiy")]
        {
            assert_eq!(has(&shown_in(e, v98, "tgj"), "年"), year);
            assert_eq!(e.table_keyboard(WUBI).unwrap().roots, Some(roots));
            e.reset(WUBI);
            let s = e.keys(WUBI, "zni");
            let at = listed(&s).iter().position(|t| t == "你").unwrap();
            assert_eq!(text(&s.hints[at]), hint);
        }
    });
}

#[test]
fn what_is_learned_and_blocked_under_a_code_is_each_versions() {
    let disk = Disk::new();
    World::new().on(disk.files()).run(|e| {
        e.set_settings(version(true));
        e.afresh(WUBI, "kkkk");
        e.pick(WUBI, "员");
        e.set_settings(version(false));
        e.afresh(WUBI, "kkkk");
        let at = e.at(WUBI, "叫");
        done(e.act(WUBI, CandidateAct::Block, at, "叫"));
        assert_eq!(shown_in(e, false, "kkkk"), ["员"]);
        assert!(has(&shown_in(e, true, "kkkk"), "叫"));
    });
    let of = |r: LearnRecord| match r {
        LearnRecord::Commit(c) => Some(("picked", c.rows[0].code.kind.clone())),
        LearnRecord::TableBlock { im, .. } => Some(("blocked", im)),
        _ => None,
    };
    let told: Vec<_> = disk.records().into_iter().filter_map(of).collect();
    assert_eq!(told, [("picked", kinds::table(&u16s(WUBI98))), ("blocked", u16s(WUBI))]);
}

#[test]
fn a_word_remembered_in_one_version_is_the_users_under_each_versions_own_code() {
    let disk = Disk::new();
    let row = |im: &str, text: &str| LearnRecord::TableWordRow {
        im: u16s(im),
        code: u16s("tgtr"),
        text: u16s(text),
        since: 1,
    };
    disk.earlier(|l| assert!(l.absorb(&[row(WUBI98, "年我"), row(WUBI, "你好")])));
    World::new().on(disk.files()).run(|e| {
        // 86's rule codes 你好 wqvb, not where it was kept: it stays there, a table word; 98 cannot code 好
        assert_eq!(shown_in(e, false, "tgtr"), ["你好"]);
        assert_eq!(shown_in(e, true, "tgtr"), ["年我"]);
        e.afresh(WUBI, "tgtr");
        let LearningResult::Menu(menu) = e.act(WUBI, CandidateAct::Menu, 0, "年我") else { panic!() };
        assert_eq!(menu.kind, WordKind::Mine);
    });
}

// @Uat("PR-72", "TBL-103")
#[test]
fn an_old_backups_table_words_are_the_users_once_restored_but_not_one_deleted_here() {
    let old = Disk::new();
    let row = |text: &str| LearnRecord::TableWordRow { im: u16s(WUBI), code: u16s("wqvb"), text: u16s(text), since: 1 };
    old.earlier(|l| {
        assert!(l.absorb(&[row("你好"), row("你们")]));
        l.make_mine(&u16s("好你"), &u16s("hao ni"));
    });
    let copy = World::new().on(old.files()).run(|e| backup(e, BackupOp::Copy).bytes.expect("a copy"));
    let disk = Disk::new();
    disk.earlier(|l| l.delete_all(&["你们", "好你"].map(u16s)));
    World::new().on(disk.files()).run(|e| {
        assert!(!shown_in(e, false, "wqvb").contains(&"你好".to_string()));
        assert!(backup(e, BackupOp::Restore(copy)).ok);
        assert_eq!(shown_in(e, false, "wqvb"), ["你好"]);
        assert!(!shown_in(e, false, "vbwq").contains(&"好你".to_string()));
        e.afresh(WUBI, "wqvb");
        let LearningResult::Menu(menu) = e.act(WUBI, CandidateAct::Menu, 0, "你好") else { panic!() };
        assert_eq!(menu.kind, WordKind::Mine);
    });
}

/// The day each word added by hand was last used, as 手动添加的词 shows it.
fn last_used(e: &mut Engines) -> Vec<(String, i32)> {
    e.user_words(UserWordKind::Added).iter().map(|w| (text(&w.text), w.last_used)).collect()
}

/// What [l] has of [word] but the words added by hand: imported, waiting for a second commit, how many times used
/// whole.
fn had(l: &LearnLog, word: &str) -> [i32; 3] {
    let (s, t) = (l.state(), u16s(word));
    let uses = s
        .word_uses
        .get(&t)
        .map_or(0, |readings| readings.values().map(|c| (0..c.len()).map(|i| c.count(i)).sum::<i32>()).sum());
    [i32::from(!s.imports.places_of(&t).is_empty()), i32::from(s.pending.contains_key(&t)), uses]
}

// @Uat("PR-113")
#[test]
fn what_was_learned_of_a_word_deleted_here_is_not_back_with_a_backup_unless_the_user_has_it_again() {
    const IMPORTED: [i32; 3] = [1, 0, 0];
    const WAITING: [i32; 3] = [0, 1, 1];
    // used twice: a count restored short fails
    const USED: [i32; 3] = [0, 0, 2];
    const NONE: [i32; 3] = [0; 3];
    // (why, the word, what the backup has of it, what there is once it is restored)
    let rows = [
        ("an import not deleted", "尼好", IMPORTED, IMPORTED),
        ("an import deleted", "妮浩", IMPORTED, NONE),
        ("one deleted, imported again and that batch taken back", "你尼", IMPORTED, IMPORTED),
        ("one waiting for its second commit, deleted", "好拟", WAITING, NONE),
        ("one used whole, deleted", "你拟", USED, NONE),
        ("deleted, the backup's added by hand", "拟好", USED, USED),
        ("deleted, then added by hand here", "好好", USED, USED),
        ("deleted, then imported here", "你你", USED, [1, 0, 2]),
    ];
    let old = Disk::new();
    old.earlier(|l| {
        let whole = |text: &str, reading: &str, origin| Row {
            flags: Row::WHOLE,
            code: Code::new(Text::new(), Text::new()),
            prev: Text::new(),
            words: words(text, reading),
            how: Row::HOW_PICKED,
            origin,
            shown: Text::new(),
        };
        l.record(vec![whole("好拟", "hao ni", Row::NONE)], &[], &[]).unwrap();
        for (text, reading) in [("你拟", "ni ni"), ("拟好", "ni hao"), ("好好", "hao hao"), ("你你", "ni ni")] {
            for _ in 0..2 {
                l.record(vec![whole(text, reading, Row::DICTIONARY)], &[], &[]).unwrap();
            }
        }
    });
    let (copy, saved) = World::new().on(old.files()).run(|e| {
        let list = ["妮浩 ni'hao", "尼好 ni'hao", "你尼 ni'ni"].map(String::from);
        assert_eq!(e.import_words(&list, "list.txt").imported, 3);
        assert!(e.add_word("拟好", "ni hao"));
        // 拟好's day in the backup is the one both words are restored to
        let [(_, day)] = last_used(e)[..] else { panic!("{:?}", last_used(e)) };
        (backup(e, BackupOp::Copy).bytes.expect("a copy"), day)
    });
    assert_ne!(saved, UserWord::NEVER);
    old.earlier(|l| assert_eq!(rows.map(|r| (r.0, had(l, r.1))), rows.map(|r| (r.0, r.2)), "in the backup"));
    let disk = Disk::new();
    disk.earlier(|l| l.delete_all(&rows[1..].iter().map(|r| u16s(r.1)).collect::<Vec<_>>()));
    World::new().on(disk.files()).run(|e| {
        assert!(e.add_word("好好", "hao hao"));
        assert_eq!(e.import_words(&["你尼 ni'ni".into()], "taken back.txt").imported, 1);
        let batch = e.import_batches()[0].id;
        assert_eq!(e.drop_import(batch), Some(1));
        assert_eq!(e.import_words(&["你你 ni'ni".into()], "again.txt").imported, 1);
        // what 手动添加的词 shows of a use: its day, none for one added again
        assert_eq!(last_used(e), [("好好".to_string(), UserWord::NEVER)]);
    });
    // restored days later: a day of its own would be that one
    let later = World::new().on(disk.files());
    later.now.0.fetch_add(3 * DAY, SeqCst);
    later.run(|e| {
        assert!(backup(e, BackupOp::Restore(copy)).ok);
        let mut added = e.words(UserWordKind::Added);
        added.sort();
        assert_eq!(added, ["好好", "拟好"]);
        assert!(last_used(e).iter().all(|(_, day)| *day == saved), "{saved}: {:?}", last_used(e));
    });
    disk.earlier(|l| assert_eq!(rows.map(|r| (r.0, had(l, r.1))), rows.map(|r| (r.0, r.3)), "once restored"));
}

#[test]
fn an_old_table_word_removed_from_the_users_words_goes_from_every_table_and_is_kept_as_deleted() {
    let disk = Disk::new();
    let row = |im: &str| LearnRecord::TableWordRow { im: u16s(im), code: u16s("tgtr"), text: u16s("你好"), since: 1 };
    disk.earlier(|l| assert!(l.absorb(&[row(WUBI), row(WUBI98)])));
    World::new().on(disk.files()).run(|e| {
        let word = UserWord { table: u16s(WUBI), ..UserWord::new(u16s("你好"), u16s("tgtr"), UserWordKind::Learned) };
        assert!(matches!(e.apply(None, &LearningOp::RemoveWords(vec![word])), LearningResult::Done(_)));
    });
    disk.earlier(|l| {
        assert!(l.state().table_words.is_empty());
        assert!(l.state().buried.contains(&u16s("你好")));
    });
}

// 98's wqj commits 体 alone, cutting 你日 (wqjj) short
#[test]
fn a_word_a_shorter_code_cuts_short_is_told_by_the_version_chosen_and_its_blocks() {
    let cut = vec![(u16s("你日"), vec![(WUBI.to_string(), u16s("体"))])];
    for (v98, blocked_in, told) in [
        (true, None, true),
        // 86's table cannot code 日
        (false, None, false),
        (true, Some(WUBI98), false),
        (true, Some(WUBI), true),
    ] {
        let disk = Disk::new();
        if let Some(im) = blocked_in {
            let (im, code, text) = (u16s(im), u16s("wqj"), u16s("体"));
            disk.earlier(|l| {
                assert!(l.event(|minute, _| LearnRecord::TableBlock { minute, im, code, text, on: true }))
            });
        }
        let mut w = World::new().on(disk.files());
        w.put_table("wbx98.data", wubi(&[("wqi", "你"), ("jjjj", "日"), ("wqj", "体")]));
        w.settings.wubi98 = v98;
        let found = w.run(|e| e.same_codes(&[u16s("你日")], &[WUBI])).unwrap();
        assert_eq!(found, if told { cut.clone() } else { vec![] }, "98: {v98}, blocked in {blocked_in:?}");
    }
}

#[test]
fn a_long_press_says_whose_word_it_is_and_what_may_be_done_by_the_habits() {
    World::new().wubi_shown().on(Disk::new().files()).run(|e| {
        let menu = |e: &mut Engines<'_>, im: &str, keys: &str, word: &str| {
            e.afresh(im, keys);
            let at = e.at(im, word);
            let LearningResult::Menu(menu) = e.act(im, CandidateAct::Menu, at, word) else { panic!() };
            e.reset(im);
            menu
        };
        assert!(e.add_word("拟好", "ni hao"));
        assert_eq!(e.import_words(&["妮浩 ni'hao".into()], "list.txt").imported, 1);
        e.keys(WUBI, "kkkk");
        e.pick(WUBI, "员");
        for (im, keys, word, kind) in [
            (PINYIN, "ni", "你", WordKind::Dictionary),
            (PINYIN, "nihao", "拟好", WordKind::Added),
            (PINYIN, "nihao", "妮浩", WordKind::Imported),
            (PINYIN, "ni", "拟", WordKind::Dictionary),
        ] {
            assert_eq!(menu(e, im, keys, word).kind, kind, "{word}");
        }
        e.keys(ENGLISH, "youmo ");
        let english = menu(e, ENGLISH, "youm", "youmo");
        assert!(!english.items.is_empty() && !english.items.contains(&MenuItem::Why), "{:?}", english.items);
    });
}

#[test]
fn a_prediction_is_turned_off_only_while_the_habits_are_used() {
    World::new().run(|e| {
        for habits in [true, false] {
            e.set_use_habits(habits);
            e.afresh(PINYIN, "hao");
            e.pick(PINYIN, "好");
            let at = e.at(PINYIN, "拟");
            let LearningResult::Menu(menu) = e.act(PINYIN, CandidateAct::Menu, at, "拟") else { panic!() };
            assert_eq!(menu.items.contains(&MenuItem::NoPredict), habits);
            let off = e.act(PINYIN, CandidateAct::NoPredict, at, "拟");
            assert_eq!(matches!(off, LearningResult::Done(_)), habits, "{off:?}");
            if let LearningResult::Done(undo) = off {
                e.apply(Some(PINYIN), &LearningOp::Undo(undo));
            }
        }
    });
}

#[test]
fn a_hardware_keyboards_long_press_is_of_the_page_shown() {
    let mut w = World::new();
    w.settings.page_size = 3;
    w.run(|e| {
        e.keys(WUBI, "va");
        e.press(WUBI, event::PAGE_DOWN, 0);
        let op = LearningOp::OnPage(OnCandidate::new(CandidateAct::Menu, 1, u16s("五")));
        let LearningResult::Menu(menu) = e.apply(Some(WUBI), &op) else { panic!("not 五") };
        assert_eq!(text(&menu.text), "五");
    });
}

#[test]
fn what_is_taken_off_a_list_stays_there_where_the_disk_refuses() {
    let disk = Disk::new();
    World::new().wubi_shown().on(disk.files()).run(|e| {
        e.keys(WUBI, "vbg");
        let at = e.at(WUBI, "好");
        done(e.act(WUBI, CandidateAct::Block, at, "好"));
        let blocks = items(e, Listed::TableBlocks);
        assert_eq!(blocks.len(), 1);
        disk.refusing.full.store(true, SeqCst);
        assert_eq!(e.apply(None, &LearningOp::RemoveItems(blocks)), LearningResult::Failed);
        assert_eq!(items(e, Listed::TableBlocks).len(), 1);
        assert!(!types(e, "vbg", "好"));
    });
}

#[test]
fn a_look_up_by_pinyin_in_a_field_that_does_not_learn_learns_nothing() {
    let disk = Disk::new();
    World::new().on(disk.files()).run(|e| {
        let press = |e: &mut Engines<'_>, ev: i32, arg: i32| e.on_event(WUBI, ev, arg, false, None);
        "zni".chars().for_each(|c| drop(press(e, event::CHAR, c as i32)));
        let at = e.at(WUBI, "拟");
        assert_eq!(text(&press(e, event::PICK, at).commit), "拟");
    });
    assert!(!disk.records().iter().any(|r| matches!(r, LearnRecord::Commit(_))), "{:?}", disk.records());
}

/// What a table shows first for [code] typed after [before].
fn first_after(e: &mut Engines<'_>, before: &str, code: &str) -> String {
    e.reset(WUBI);
    e.before(WUBI, before);
    e.keys(WUBI, code);
    e.listed(WUBI)[0].clone()
}

fn picked_after(e: &mut Engines<'_>, before: &str, code: &str, word: &str) {
    e.reset(WUBI);
    e.before(WUBI, before);
    e.keys(WUBI, code);
    e.pick(WUBI, word);
}

#[test]
fn a_table_word_picked_twice_after_a_word_is_first_after_it_alone_short_codes_too() {
    fcu_world().run(|e| {
        e.set_settings(wubi_settings(TableSettings { auto_select: Some(false), ..TableSettings::default() }));
        assert_eq!((first_after(e, "白", "fcu"), first_after(e, "白", "b")), ("去".into(), "了".into()));
        for _ in 0..2 {
            picked_after(e, "白", "fcu", "云");
            picked_after(e, "白", "b", "子");
        }
        assert_eq!((first_after(e, "白", "fcu"), first_after(e, "要", "fcu")), ("云".into(), "去".into()));
        assert_eq!((first_after(e, "白", "b"), first_after(e, "要", "b")), ("子".into(), "了".into()));
    });
}

#[test]
fn wubis_codes_typed_on_end_are_a_sentence_where_told_a_glide_among_them() {
    let of = |on| wubi_settings(TableSettings { sentence: on, ..TableSettings::default() });
    fcu_world().run(|e| {
        for on in [None, Some(false)] {
            e.set_settings(of(on));
            assert_eq!(text(&e.keys(WUBI, "fcub").commit), "去", "{on:?}: as it is without");
            e.reset(WUBI);
        }
        e.set_settings(of(Some(true)));
        let s = e.keys(WUBI, "fcub");
        assert_eq!(
            (text(&s.commit), text(&s.preedit), e.listed(WUBI)[0].clone()),
            ("".into(), "fcu b".into(), "去了".into())
        );
        let s = e.sent(WUBI, GLIDE, &glide_of(&[("fcu", "去")]));
        assert_eq!((text(&s.commit), text(&s.preedit)), ("".into(), "fcu b'fcu".into()));
        assert_eq!(text(&e.keys(WUBI, " ").commit), "去了去");
        // after one code too, which would run on into the glide's
        e.keys(WUBI, "b");
        let s = e.sent(WUBI, GLIDE, &glide_of(&[("fcu", "去")]));
        assert_eq!((text(&s.preedit), text(&e.keys(WUBI, " ").commit)), ("b'fcu".into(), "了去".into()));
    });
}

/// 五笔's switch is not 五笔拼音's nor the reverse, each for the version typed.
// @Uat("TBL-467")
#[test]
fn wubi_and_wubi_pinyin_are_typed_in_sentences_each_by_its_own_switch() {
    let codes = [("fcu", "去"), ("b", "了"), ("b", "子")];
    let mut w = fcu_world();
    let spelt = [&codes[..], &[("@bai", "白")]].concat();
    for (wubi_file, pinyin_file) in [("wbx.data", "wbpy.data"), ("wbx98.data", "wbpy98.data")] {
        w.put_table(wubi_file, wubi(&codes));
        w.put_table(pinyin_file, wubi_pinyin(&spelt));
    }
    w.run(|e| {
        for wubi98 in [false, true] {
            for (group, at) in [("Wubi", 0), ("WubiPinyin", 1)] {
                let on = TableSettings { sentence: Some(true), ..TableSettings::default() };
                let tables = [(group.to_string(), on)].into();
                e.set_settings(EngineSettings { tables, wubi98, ..EngineSettings::default() });
                let whole = [WUBI, WUBI_PINYIN].map(|im| {
                    e.reset(im);
                    let s = e.keys(im, "fcub");
                    s.commit.is_empty() && e.listed(im)[0] == "去了"
                });
                assert_eq!(whole, [at == 0, at == 1], "98 {wubi98}: {group}");
            }
        }
        // 五笔拼音's takes pinyin among the codes
        e.reset(WUBI_PINYIN);
        e.keys(WUBI_PINYIN, "fcubaib");
        assert_eq!(e.listed(WUBI_PINYIN)[0], "去白了");
        assert_eq!(e.keys(WUBI_PINYIN, " ").commit, u16s("去白了"));
    });
}

// 家家 the table's, 甜 after it no dictionary's; the two versions code them otherwise
fn sweet_home(wubi98: bool, sentence: bool) -> (World, EngineSettings) {
    let mut w = sweet_king();
    let rules = [("e2", "p11+p12+p21+p22"), ("e3", "p11+p21+p31+p32"), ("a4", "p11+p21+p31+n11")];
    let coded = |file: &str, entries: &[(&str, &str)], w: &mut World| {
        w.put_table(file, table("abcdefghijklmnopqrstuvwxy", 4, &rules, entries));
    };
    coded("wbx.data", &[SWEET, KING, HOME, ("ppqq", "家家")], &mut w);
    coded("wbx98.data", &[("aaaa", "甜"), ("bbbb", "王"), ("cccc", "家"), ("ccdd", "家家")], &mut w);
    (w, in_sentences(wubi98, sentence))
}

fn in_sentences(wubi98: bool, sentence: bool) -> EngineSettings {
    let table = TableSettings { sentence: Some(sentence), auto_select: Some(false), ..TableSettings::default() };
    EngineSettings { wubi98, ..wubi_settings(table) }
}

#[test]
fn what_goes_in_for_the_user_is_the_sentence_where_the_part_shown_has_no_word_left() {
    let (mut w, settings) = sweet_home(false, true);
    let entries = [SWEET, KING, ("gg", "五")];
    w.put_table("wbx.data", table("abcdefghijklmnopqrstuvwxy", 4, &[], &entries));
    w.settings = settings;
    w.run(|e| {
        e.keys(WUBI, "ggggtttt");
        assert_eq!(e.press(WUBI, event::TAP, 0).syllable_listed, 0);
        e.press(WUBI, event::BLOCK, 0);
        assert_eq!(e.listed(WUBI), Vec::<String>::new());
        assert_eq!(text(&e.press(WUBI, event::COMMIT_FIRST, 0).commit), "五五甜");
    });
}

// @Uat("TBL-466")
#[test]
fn a_word_put_in_twice_in_a_sentence_is_typed_by_its_code_in_both_versions_and_in_pinyin() {
    for (wubi98, keys) in [(false, "ppqqtttt "), (true, "ccddaaaa ")] {
        let (mut w, settings) = sweet_home(wubi98, true);
        w.settings = settings;
        w.run(|e| {
            let new = "家家甜";
            for time in 1..=2 {
                assert_eq!(text(&e.keys(WUBI, keys).commit), new);
                e.reset(WUBI);
                assert_eq!(e.words(UserWordKind::Learned) == [new], time == 2, "{time}");
                assert_eq!(has(&e.afresh(PINYIN, "jiajiatian"), new) && types(e, "pptt", new), time == 2 && !wubi98);
                e.reset(PINYIN);
            }
            // one word of a sentence now
            for (version, code, sentence) in [(false, "pptt", "ggggpptt"), (true, "ccaa", "bbbbccaa")] {
                e.set_settings(in_sentences(version, true));
                assert!(types(e, code, new), "{version}");
                let s = e.keys(WUBI, sentence);
                assert_eq!(
                    (e.listed(WUBI)[0].as_str(), text(&s.preedit)),
                    ("王家家甜", format!("{} {code}", &sentence[..4]))
                );
                e.reset(WUBI);
            }
            e.keys(PINYIN, "jiajiatian");
            assert!(has(&e.listed(PINYIN), new));
        });
    }
}

// @Uat("TBL-466")
#[test]
fn turned_on_or_off_or_the_table_changed_in_a_run_nothing_of_it_is_learned() {
    let changes = [
        ("on", (false, false), (false, true)),
        ("off", (false, true), (false, false)),
        ("another table", (false, false), (true, false)),
    ];
    for (why, before, after) in changes {
        let (mut w, settings) = sweet_home(before.0, before.1);
        w.settings = settings;
        w.run(|e| {
            typed_from_a_start(e, WUBI, &[SWEET]);
            e.set_settings(in_sentences(after.0, after.1));
            let king = if after.0 { ("bbbb", "王") } else { KING };
            assert_eq!(text(&e.keys(WUBI, &format!("{} ", king.0)).commit), "王", "{why}");
            e.reset(WUBI);
            e.context(WUBI, &Context { started: true, after: Some(Vec::new()), ..Context::of(Vec::new()) }, true);
            assert!(e.words(UserWordKind::Learned).is_empty(), "{why}");
        });
    }
}

#[test]
fn a_glide_a_long_sentence_has_no_room_for_types_nothing() {
    let mut w = fcu_world();
    w.settings = wubi_settings(TableSettings { sentence: Some(true), ..TableSettings::default() });
    w.run(|e| {
        e.keys(WUBI, &"fcub".repeat(15));
        let glide = |e: &mut Engines<'_>| e.sent(WUBI, GLIDE, &glide_of(&[("fcu", "去")]));
        // 63 keys of the 64 there may be
        let full = text(&glide(e).preedit);
        assert!(full.ends_with("'fcu"), "{full}");
        let s = glide(e);
        assert_eq!((text(&s.preedit), s.commit.is_empty(), s.handled), (full, true, true));
        assert_eq!(text(&e.keys(WUBI, " ").commit), "去了".repeat(15) + "去");
        // nor with one of its parts listed, whose keys are few
        let row = text(&e.keys(WUBI, &("fcu".repeat(20) + "bb")).preedit);
        assert_eq!(e.press(WUBI, event::TAP, 5).syllable_listed, 1);
        let s = glide(e);
        assert_eq!((text(&s.preedit), s.commit.is_empty(), s.handled), (row, true, true));
    });
}

// 白 and 要: the word before, as the lexicon reads it
fn fcu_world() -> World {
    let mut w = World::of(Pinyin::new().word("白", -2.0, "bai").word("要", -2.0, "yao"));
    w.put_table("wbx.data", wubi(&[("fcu", "去"), ("fcu", "云"), ("b", "了"), ("b", "子")]));
    w
}

fn order_by_use(on: bool) -> EngineSettings {
    wubi_settings(TableSettings { auto_select: Some(false), order_by_use: Some(on), ..TableSettings::default() })
}

// as 0.7.3 learned firsts: with no word before, before the settings name the tables'
fn learned_as_of_old(e: &mut Engines<'_>) {
    for _ in 0..2 {
        picked_after(e, "", "fcu", "云");
        picked_after(e, "", "b", "子");
    }
}

fn backup(e: &mut Engines<'_>, op: BackupOp) -> BackupResult {
    match e.apply(None, &LearningOp::Backup(op)) {
        LearningResult::Backup(b) => b,
        r => panic!("{r:?}"),
    }
}

// @Uat("TBL-103")
#[test]
fn an_old_table_first_is_first_after_any_word_where_its_order_by_use_was_on_till_another_is_picked() {
    for on in [true, false] {
        fcu_world().run(|e| {
            learned_as_of_old(e);
            e.set_settings(order_by_use(on));
            let first = if on { "云" } else { "去" };
            assert_eq!((first_after(e, "要", "fcu"), first_after(e, "", "fcu")), (first.into(), first.into()), "{on}");
            // 五笔's one- and two-key codes were never sorted
            assert_eq!(first_after(e, "要", "b"), "了");
            picked_after(e, "白", "fcu", "去");
            assert_eq!(first_after(e, "要", "fcu"), "去");
        });
    }
}

// @Uat("TBL-103")
// contract: what 0.7.3 wrote itself
#[test]
fn the_firsts_of_a_record_0_7_3_wrote_move_where_its_order_by_use_was_on() {
    for (why, record) in [("as typed", record_of_073 as fn(&std::path::Path)), ("folded", folded_record_of_073)] {
        for on in [true, false] {
            let disk = Disk::new();
            record(&disk.dir);
            assert_eq!(firsts_in(&disk.dir), (Some("云".into()), None, false), "{why}");
            fcu_world().on(disk.files()).run(|e| {
                e.set_settings(order_by_use(on));
                assert_eq!(first_after(e, "要", "fcu"), if on { "云" } else { "去" }, "{why}, {on}");
                assert_eq!(e.order_notice_due(WUBI), !on, "{why}, {on}");
            });
            assert_eq!(firsts_in(&disk.dir), (None, on.then(|| "云".into()), true), "{why}, {on}");
        }
    }
}

#[test]
fn a_notice_of_the_order_not_written_is_told_in_the_run_that_moved_it() {
    let disk = Disk::new();
    record_of_073(&disk.dir);
    fcu_world().on(disk.files()).run(|e| {
        disk.refusing.creates.store(true, SeqCst);
        e.set_settings(order_by_use(false));
        assert!(e.order_notice_due(WUBI));
        e.order_notice_told();
        assert!(!e.order_notice_due(WUBI));
    });
}

// @Uat("TBL-110")
#[test]
fn a_clear_of_everything_takes_the_notice_of_the_order_too() {
    let disk = Disk::new();
    record_of_073(&disk.dir);
    let due = |clear: bool| {
        fcu_world().on(disk.files()).run(|e| {
            e.set_settings(order_by_use(false));
            if clear {
                assert!(matches!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Cleared(_)));
            }
            e.order_notice_due(WUBI)
        })
    };
    assert_eq!([due(false), due(true), due(false)], [true, false, false]);
}

#[test]
fn clearing_what_was_learned_puts_a_tables_order_back() {
    fcu_world().run(|e| {
        e.set_settings(order_by_use(false));
        for _ in 0..2 {
            picked_after(e, "要", "fcu", "云");
        }
        assert_eq!(first_after(e, "要", "fcu"), "云");
        assert!(matches!(e.apply(None, &LearningOp::ClearLearned(false)), LearningResult::Cleared(_)));
        assert_eq!(first_after(e, "要", "fcu"), "去");
    });
}

// @Uat("TBL-103")
#[test]
fn the_old_firsts_move_once_and_a_backup_of_before_by_the_settings_restored_with_it() {
    let old = Disk::new();
    let copy = fcu_world().on(old.files()).run(|e| {
        learned_as_of_old(e);
        backup(e, BackupOp::Copy).bytes.expect("a copy")
    });
    fcu_world().on(old.files()).run(|e| {
        e.set_settings(order_by_use(true));
        assert_eq!(first_after(e, "要", "fcu"), "云");
        picked_after(e, "要", "fcu", "去");
        // learned now with no word before: a first there alone
        for _ in 0..2 {
            picked_after(e, "", "fcu", "云");
        }
    });
    fcu_world().on(old.files()).run(|e| {
        e.set_settings(order_by_use(true));
        assert_eq!((first_after(e, "", "fcu"), first_after(e, "要", "fcu")), ("云".into(), "去".into()));
    });
    for on in [true, false] {
        let disk = Disk::new();
        fcu_world().on(disk.files()).run(|e| {
            e.set_settings(order_by_use(on));
            assert_eq!(first_after(e, "要", "fcu"), "去");
            assert!(backup(e, BackupOp::Restore(copy.clone())).ok);
            assert_eq!(first_after(e, "要", "fcu"), if on { "云" } else { "去" }, "{on}");
        });
    }
}

/// 山水甜王 typed a character at a time in a field that learns [first], then the field changes to one that learns
/// [then]: whether 山水 and 甜王 came to be the user's.
fn run_learned(first: bool, then: bool) -> (bool, bool) {
    let data = Pinyin::new().word("山", -2.0, "shan").word("水", -2.0, "shui").word("山水", -3.0, "shan shui");
    let mut w = World::of(data.word("甜", -6.0, "tian").word("王", -6.0, "wang").after("甜", "王", -0.5));
    let chars = [("mmmm", "山"), ("iiii", "水"), ("tttt", "甜"), ("gggg", "王")];
    w.put_table("wbx.data", wubi(&chars));
    w.run(|e| {
        e.context(WUBI, &Context { started: true, after: Some(Vec::new()), ..Context::of(u16s("")) }, first);
        for (code, word) in chars {
            let typed = code.chars().map(|c| e.on_event(WUBI, event::CHAR, c as i32, first, None)).last().unwrap();
            let commit = if typed.commit.is_empty() {
                let at = e.at(WUBI, word);
                e.on_event(WUBI, event::PICK, at, first, None).commit
            } else {
                typed.commit
            };
            assert_eq!(text(&commit), word);
        }
        // the next field's first key, before its context
        e.on_event(WUBI, event::CHAR, 'w' as i32, then, None);
        e.reset(WUBI);
        e.context(WUBI, &Context { started: true, ..Context::of(u16s("")) }, then);
        let words = e.words(UserWordKind::Learned);
        (words.contains(&"山水".into()), words.contains(&"甜王".into()))
    })
}

#[test]
fn a_run_typed_where_nothing_is_learned_is_not_learned_from_in_the_field_after() {
    assert_eq!(run_learned(true, true), (true, true), "a run where learning is on is learned from");
    // 无痕, a password shown and a terminal all reach the engine as a field that does not learn
    assert_eq!(run_learned(false, true), (false, false));
    assert_eq!(run_learned(true, false), (true, true), "a run is learned from as it was typed");
}

/// [codes] typed one after another in one field, then the last [erased] characters of [field] deleted one at a time:
/// whether 山水 is learned, and the uses the record has of the table's own 甜王.
fn run_then_erased(codes: &[&str], field: &str, erased: usize) -> (bool, i32) {
    let disk = Disk::new();
    let data = Pinyin::new().word("山", -2.0, "shan").word("水", -2.0, "shui").word("山水", -3.0, "shan shui");
    let mut w = World::of(data.word("甜", -2.0, "tian").word("王", -2.0, "wang").word("甜王", -3.0, "tian wang"));
    w.put_table("wbx.data", wubi(&[("mmmm", "山"), ("iiii", "水"), ("tttt", "甜"), ("gggg", "王"), ("ttgg", "甜王")]));
    let learned = w.on(disk.files()).run(|e| {
        e.context(WUBI, &Context { started: true, after: Some(Vec::new()), ..Context::of(u16s("")) }, true);
        for code in codes {
            let typed = code.chars().map(|c| e.on_event(WUBI, event::CHAR, c as i32, true, None)).last().unwrap();
            if typed.commit.is_empty() {
                e.on_event(WUBI, event::PICK, 0, true, None);
            }
        }
        // the cursor moved away and back: the run ends if it has not
        e.context(WUBI, &Context { after: Some(Vec::new()), ..Context::of(u16s(field)) }, true);
        for _ in 0..erased {
            e.on_event(WUBI, event::BACKSPACE, 0, true, None);
        }
        // deletions are settled by the next action
        e.on_event(WUBI, event::RESET, 0, true, None);
        e.words(UserWordKind::Learned).contains(&"山水".to_string())
    });
    let mut uses = 0;
    disk.earlier(|l| {
        let of = l.state().stats().iter().filter(|(k, _)| k.text == u16s("甜王"));
        uses = of.map(|(_, s)| s.uses.sum_from(i32::MIN)).sum();
    });
    (learned, uses)
}

#[test]
fn a_word_learned_from_a_run_is_taken_back_with_its_last_character() {
    let apart: &[&str] = &["mmmm", "iiii", "tttt", "gggg"];
    let after = "taken back though a word of the table is before it";
    let after_run: &[&str] = &["tttt", "gggg", "mmmm", "iiii"];
    let ended = "a run a word ended";
    let ended_run: &[&str] = &["mmmm", "iiii", "ttgg"];
    let rows = [
        ("a run", apart, "山水甜王", 0, (true, 1)),
        ("甜王 broken, 山水 as it was typed", apart, "山水甜王", 1, (true, 0)),
        ("a run", apart, "山水甜王", 3, (false, 0)),
        (after, after_run, "甜王山水", 0, (true, 1)),
        (after, after_run, "甜王山水", 1, (false, 1)),
        (after, after_run, "甜王山水", 3, (false, 0)),
        (ended, ended_run, "山水甜王", 0, (true, 1)),
        (ended, ended_run, "山水甜王", 3, (false, 0)),
    ];
    let wrong: Vec<String> = rows
        .into_iter()
        .filter_map(|(why, run, field, erased, expected)| {
            let got = run_then_erased(run, field, erased);
            (got != expected).then(|| format!("{why}, {erased} of {field} erased: {got:?}, not {expected:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_act_is_undone_after_a_word_was_learned_from_a_run_which_stays() {
    let disk = Disk::new();
    sweet_king().on(disk.files()).run(|e| {
        let text = e.afresh(PINYIN, "jiajia")[1].clone();
        let undo = done(e.act(PINYIN, CandidateAct::Pin, 1, &text));
        e.reset(PINYIN);
        typed_alone(e, WUBI, &[SWEET, KING]);
        assert!(has_sweet_king(e)[0], "learned");
        assert!(e.undo_holds(undo));
        assert_eq!(e.apply(Some(WUBI), &LearningOp::Undo(undo)), LearningResult::Done(0));
        assert!(has_sweet_king(e)[0], "still learned");
        assert!(!e.undo_holds(undo));
    });
}

// 水 looked up and ended by a mark, which the app did not put in (a full field): the word goes with 水's commit, not
// 山's before it
#[test]
fn a_word_learned_from_a_run_a_lookup_ended_is_taken_back_with_the_character_looked_up() {
    let rows = [("as typed", 0, true), ("水 deleted", 1, false)];
    let got = rows.map(|(why, deleted, _)| {
        let data = Pinyin::new().word("山", -2.0, "shan").word("水", -2.0, "shui").word("山水", -3.0, "shan shui");
        let mut w = World::of(data);
        w.put_table("wbx.data", wubi(&[("mmmm", "山"), ("iiii", "水")]));
        let learned = w.run(|e| {
            e.context(WUBI, &Context { started: true, after: Some(Vec::new()), ..Context::of(u16s("")) }, true);
            assert_eq!(text(&e.keys(WUBI, "mmmm").commit), "山");
            let s = e.keys(WUBI, "zshui,");
            assert_eq!((text(&s.commit).as_str(), s.handled), ("水", false));
            e.context(WUBI, &Context { after: Some(Vec::new()), ..Context::of(u16s("山水")) }, true);
            (0..deleted).for_each(|_| _ = e.press(WUBI, event::BACKSPACE, 0));
            // deletions are settled by the next action
            e.reset(WUBI);
            e.words(UserWordKind::Learned).contains(&"山水".to_string())
        });
        (why, learned)
    });
    assert_eq!(got, rows.map(|(why, _, learned)| (why, learned)));
}

/// 甜 and 王, which nothing has together, by 五笔, 笔画 and pinyin.
pub fn sweet_king() -> World {
    let data = Pinyin::new().word("甜", -6.0, "tian").word("王", -6.0, "wang").word("家", -5.0, "jia");
    let data = data.word("家家", -3.0, "jia jia").word("好吃", -5.0, "hao chi").after("王", "好吃", -0.1);
    let mut w = World::of(data);
    w.put(files::STROKE_DATA, strokes(&[("甜", "phspnhsshh"), ("王", "hhsh"), ("家", "nnzhpzpppn")]));
    let rules = [("e2", "p11+p12+p21+p22"), ("e3", "p11+p21+p31+p32"), ("a4", "p11+p21+p31+n11")];
    w.put_table("wbx.data", table("abcdefghijklmnopqrstuvwxy", 4, &rules, &[SWEET, KING, HOME]));
    w
}

/// [chars] typed by [im] one at a time from a new field's start.
fn typed_from_a_start(e: &mut Engines<'_>, im: &str, chars: &[(&str, &str)]) {
    e.context(im, &Context { started: true, after: Some(Vec::new()), ..Context::of(Vec::new()) }, true);
    for (code, c) in chars {
        let typed = text(&e.keys(im, code).commit);
        assert_eq!(if typed.is_empty() { e.pick(im, c) } else { typed }, *c, "{im}");
    }
}

/// [chars] typed by [im] one at a time in a field of their own.
fn typed_alone(e: &mut Engines<'_>, im: &str, chars: &[(&str, &str)]) {
    typed_from_a_start(e, im, chars);
    // as the host leaves a field with 联想 shown
    e.reset(im);
    e.context(im, &Context { started: true, after: Some(Vec::new()), ..Context::of(Vec::new()) }, true);
}

pub const SWEET: (&str, &str) = ("tttt", "甜");
pub const KING: (&str, &str) = ("gggg", "王");
pub const HOME: (&str, &str) = ("pppp", "家");

/// 甜王 put in each way it is learned: alone and in a longer run by 五笔, whole and apart by 笔画, twice in pinyin.
fn put_in_every_way(e: &mut Engines<'_>) {
    typed_alone(e, WUBI, &[SWEET, KING]);
    typed_alone(e, WUBI, &[HOME, HOME, SWEET, KING, HOME, HOME]);
    for _ in 0..2 {
        typed_alone(e, STROKE, &[("phspnhsshh", "甜"), ("hhsh", "王")]);
        for (im, keys) in [(STROKE, "ph'hh"), (PINYIN, "tianwang")] {
            e.context(im, &Context { started: true, ..Context::of(Vec::new()) }, true);
            e.keys(im, keys);
            assert_eq!((e.pick(im, "甜"), e.pick(im, "王")), ("".into(), "甜王".into()), "{im}");
        }
    }
}

fn has_sweet_king(e: &mut Engines<'_>) -> [bool; 4] {
    let [strokes, pinyin] = [(STROKE, "ph'hh"), (PINYIN, "tianwang")].map(|(im, keys)| {
        let shown = e.afresh(im, keys).contains(&"甜王".to_string());
        e.reset(im);
        shown
    });
    // the code's one entry, so put in as it is full
    e.reset(WUBI);
    let wubi = text(&e.keys(WUBI, "ttgg").commit) == "甜王";
    e.reset(WUBI);
    [e.words(UserWordKind::Learned).contains(&"甜王".to_string()), wubi, strokes, pinyin]
}

// @Uat("TBL-11")
#[test]
fn the_first_characters_typed_since_the_keyboard_started_are_learned_whole_too() {
    sweet_king().run(|e| {
        // 家家 and 甜 to the model
        typed_alone(e, WUBI, &[HOME, HOME, SWEET]);
        assert_eq!(e.words(UserWordKind::Learned), ["家家甜"]);
    });
}

// @Uat("TBL-11", "TBL-66")
// 家家甜王, 家家|甜|王 to the model: 甜王 however the run ends, and the whole where nothing is known to follow it; by
// 笔画 nothing
#[test]
fn what_was_typed_one_at_a_time_is_learned_however_the_run_ends() {
    type Ends = fn(&World, &mut Engines<'_>, &str);
    const RESET: (i32, i32) = (event::RESET, 0);
    // [event], and the field's text told [im] after
    fn told(e: &mut Engines<'_>, im: &str, (event, arg): (i32, i32), before: &str, cleared: bool, started: bool) {
        e.on_event(im, event, arg, true, None);
        let im = if arg == event::RESET_LEAVE { PINYIN } else { im };
        e.context(im, &Context { cleared, started, after: Some(Vec::new()), ..Context::of(u16s(before)) }, true);
    }
    // (how, whether the whole is learned)
    let rows: [(&str, Ends, bool); 14] = [
        ("Enter, which sends", |_, e, im| told(e, im, (event::ENTER, 0), "", true, false), true),
        ("Enter, a new line", |_, e, im| told(e, im, (event::ENTER, 0), "家家甜王\n", false, false), true),
        ("the send button", |_, e, im| told(e, im, RESET, "", true, false), true),
        ("another field", |_, e, im| told(e, im, RESET, "", false, true), true),
        (
            "another field, which learns nothing",
            |_, e, im| {
                e.reset(im);
                e.context(im, &Context { started: true, ..Context::of(Vec::new()) }, false);
            },
            true,
        ),
        ("the keyboard closed", |_, e, im| e.reset(im), false),
        ("shown in the field again", |_, e, im| told(e, im, RESET, "家家甜王", false, true), true),
        (
            "another input method, then sent",
            |_, e, im| {
                e.reset(im);
                told(e, PINYIN, RESET, "", true, false);
            },
            true,
        ),
        (
            "another input method, typed on in",
            |_, e, im| {
                e.reset(im);
                e.keys(PINYIN, "wang");
                assert_eq!(e.pick(PINYIN, "王"), "王");
                told(e, PINYIN, RESET, "", true, false);
            },
            false,
        ),
        (
            "another input method for good",
            |_, e, im| told(e, im, (event::RESET, event::RESET_LEAVE), "", true, false),
            false,
        ),
        (
            "hours later sent",
            |w, e, im| {
                w.now.0.fetch_add(DAY / 8, SeqCst);
                told(e, im, RESET, "", true, false);
            },
            true,
        ),
        (
            "a prediction picked",
            |_, e, im| {
                assert_eq!(e.pick(im, "好吃"), "好吃");
                told(e, im, RESET, "", true, false);
            },
            false,
        ),
        ("an emoji put in", |_, e, im| told(e, im, RESET, "家家甜王😀", false, false), true),
        ("a phrase or what voice heard put in", |_, e, im| told(e, im, RESET, "家家甜王今晚到。", false, false), false),
    ];
    let mut wrong = Vec::new();
    for (how, ends, whole) in rows {
        let w = sweet_king();
        w.run(|e| {
            typed_from_a_start(e, WUBI, &[HOME, HOME, SWEET, KING]);
            ends(&w, e, WUBI);
            let words = e.words(UserWordKind::Learned);
            let has = ["甜王", "家家甜王"].map(|word| words.contains(&word.to_string()));
            if has != [true, whole] {
                wrong.push(format!("五笔, {how}: {words:?}"));
            }
        });
        let w = sweet_king();
        w.run(|e| {
            typed_from_a_start(e, STROKE, &[("nnzh", "家"), ("nnzh", "家"), ("phspnhsshh", "甜"), ("hhsh", "王")]);
            ends(&w, e, STROKE);
            let words = e.words(UserWordKind::Learned);
            if !words.is_empty() {
                wrong.push(format!("笔画, {how}: {words:?}"));
            }
        });
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

// @Uat("TBL-11")
#[test]
fn a_run_typed_on_in_another_input_method_is_no_word_of_the_password_field_come_to_next() {
    for (more, whole) in [(true, false), (false, true)] {
        sweet_king().run(|e| {
            typed_from_a_start(e, WUBI, &[HOME, HOME, SWEET, KING]);
            e.reset(WUBI);
            if more {
                e.keys(PINYIN, "wang");
                assert_eq!(e.pick(PINYIN, "王"), "王");
                e.reset(PINYIN);
            }
            e.context(PINYIN, &Context { started: true, ..Context::of(Vec::new()) }, false);
            let words = e.words(UserWordKind::Learned);
            assert_eq!(words.contains(&"家家甜王".to_string()), whole, "typed on: {more}, {words:?}");
        });
    }
}

// @Uat("TBL-11", "TBL-66", "TBL-103")
#[test]
fn a_learned_word_the_user_deleted_is_not_learned_back_however_it_is_typed_after_but_added_by_hand_is_theirs() {
    let disk = Disk::new();
    let run = |f: &mut dyn FnMut(&mut Engines<'_>)| sweet_king().on(disk.files()).run(|e| f(e));
    run(&mut |e| {
        typed_alone(e, WUBI, &[SWEET, KING]);
        assert_eq!(has_sweet_king(e)[..2], [true, true], "typed once");
        e.afresh(WUBI, "ttg");
        let at = e.at(WUBI, "甜王");
        done(e.act(WUBI, CandidateAct::Delete, at, "甜王"));
        e.reset(WUBI);
        put_in_every_way(e);
        assert!(!has_sweet_king(e)[0], "deleted");
    });
    let mut copy = None;
    run(&mut |e| {
        put_in_every_way(e);
        assert!(!has_sweet_king(e)[0], "the keyboard started anew");
        copy = Some(backup(e, BackupOp::Copy).bytes.expect("a copy"));
    });
    written_anew(&disk, |_| true);
    run(&mut |e| {
        put_in_every_way(e);
        assert_eq!(has_sweet_king(e)[..2], [false, false], "the record written anew");
    });
    let other = Disk::new();
    sweet_king().on(other.files()).run(|e| {
        assert!(backup(e, BackupOp::Restore(copy.clone().unwrap())).ok);
        put_in_every_way(e);
        assert_eq!(has_sweet_king(e)[..2], [false, false], "another phone, from the backup");
    });
    run(&mut |e| {
        assert!(e.add_word("甜王", "tian wang"));
        assert_eq!(has_sweet_king(e), [false, true, true, true], "added by hand");
        put_in_every_way(e);
        assert_eq!(has_sweet_king(e)[1..], [true; 3], "and typed again");
        assert_eq!(e.words(UserWordKind::Added), ["甜王"]);
    });
    disk.earlier(|l| assert!(l.state().mine.contains_key(&u16s("甜王")), "learned as any other then"));
}

// 甜王 is the lexicon's and the table's own: forgotten, only its order goes
#[test]
fn a_lexicon_word_forgotten_in_pinyin_or_strokes_still_counts_as_typed_in_a_table() {
    for (im, keys) in [(PINYIN, "tianwang"), (STROKE, "p'h")] {
        let disk = Disk::new();
        let data = Pinyin::new().word("甜", -2.0, "tian").word("王", -2.0, "wang").word("甜王", -3.0, "tian wang");
        let mut w = World::of(data);
        w.put(files::STROKE_DATA, strokes(&[("甜", "phspnhsshh"), ("王", "hhsh")]));
        w.put_table("wbx.data", wubi(&[("tttt", "甜"), ("gggg", "王"), ("ttgg", "甜王")]));
        let w = w.on(disk.files());
        w.run(|e| {
            e.afresh(im, keys);
            assert_eq!(e.pick(im, "甜王"), "甜王");
            e.afresh(im, keys);
            let at = e.at(im, "甜王");
            done(e.act(im, CandidateAct::Delete, at, "甜王"));
            e.reset(im);
        });
        let used = |disk: &Disk| {
            let (mut uses, mut buried) = (0, false);
            disk.earlier(|l| {
                let of = l.state().stats().iter().filter(|(k, _)| k.text == u16s("甜王"));
                uses = of.map(|(_, s)| s.uses.sum_from(i32::MIN)).sum();
                buried = l.state().buried.contains(&u16s("甜王"));
            });
            (uses, buried)
        };
        assert_eq!(used(&disk), (0, false), "{im}");
        w.run(|e| {
            e.context(WUBI, &Context { started: true, ..Context::of(Vec::new()) }, true);
            for code in ["tttt", "gggg"] {
                e.keys(WUBI, code);
            }
            e.reset(WUBI);
            e.context(WUBI, &Context { started: true, ..Context::of(Vec::new()) }, true);
        });
        assert_eq!(used(&disk), (1, false), "{im}");
    }
}

#[test]
fn a_word_added_by_hand_and_deleted_at_a_long_press_is_kept_as_deleted() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        assert!(e.add_word("拟好", "ni hao"));
        e.afresh(PINYIN, "nihao");
        let at = e.at(PINYIN, "拟好");
        done(e.act(PINYIN, CandidateAct::Delete, at, "拟好"));
        assert!(e.words(UserWordKind::Added).is_empty());
    });
    disk.earlier(|l| assert!(l.state().buried.contains(&u16s("拟好"))));
}

// @Uat("TBL-08")
// 我de, its pick taken back by a Backspace at the start of de: no key of it is deleted
#[test]
fn a_backspace_that_takes_a_lookups_pick_back_leaves_every_key_for_the_ones_after() {
    let mut w = World::of(Pinyin::new().word("我", -2.0, "wo").word("的", -2.0, "de").word("我的", -9.0, "wo de"));
    w.put_table("wbx.data", wubi(WUBI86));
    w.put_table("cj.data", table("abcdefghijklmnopqrstuvwxyz", 5, &[], &[("onf", "你")]));
    let picked = |e: &mut Engines<'_>, im: &str| {
        // 仓颉's lookup is on till its key is pressed again
        e.keys(im, if im == WUBI { "zwode" } else { "wode" });
        let at = e.at(im, "我");
        assert_eq!(text(&e.press(im, event::PICK, at).preedit), "我de");
    };
    // the keys left, one Backspace after another
    let left = |e: &mut Engines<'_>, im: &str| text(&e.press(im, event::BACKSPACE, 0).preedit);
    w.run(|e| {
        e.press(CANGJIE, event::CHAR, LOOKUP);
        for im in [WUBI, CANGJIE] {
            picked(e, im);
            e.press(im, event::CURSOR, 1);
            assert_eq!(left(e, im), "wo de", "{im}");
            e.press(im, event::CURSOR, 99);
            assert_eq!([(); 3].map(|_| left(e, im)), ["wo d", "wo", "w"], "{im}");
            e.press(im, event::RESET, 0);
            // the last letter after a pick deleted takes the pick back with it: two keys are left
            picked(e, im);
            assert_eq!([(); 3].map(|_| left(e, im)), ["我d", "wo", "w"], "{im}");
            e.press(im, event::RESET, 0);
        }
        picked(e, WUBI);
        e.press(WUBI, event::CURSOR, 1);
        e.press(WUBI, event::BACKSPACE, 0);
        assert_eq!(text(&e.press(WUBI, event::ENTER, 0).commit), "zwode");
        // a second 分词 is none
        e.keys(WUBI, "zwo''");
        assert_eq!(text(&e.press(WUBI, event::ENTER, 0).commit), "zwo'");
    });
}

/// The record written anew from its state, less what [keeps] leaves out.
fn written_anew(disk: &Disk, keeps: fn(&LearnRecord) -> bool) {
    let mut out = FORMAT.header();
    disk.earlier(|l| {
        let (mut sink, kinds) = (|b: Vec<u8>| out.extend(b), std::collections::HashMap::new());
        let mut writer = SnapshotWriter::new(&mut sink, &kinds);
        for r in l.state().snapshot(0).iter().filter(|r| keeps(r)) {
            writer.write(r);
        }
    });
    // written past this build's log: 0.7.3 leaves the files beside it as they are
    std::fs::write(disk.dir.join(log::FILE), out).unwrap();
}

/// As 0.7.3's 清空学到的 rewrites the record: rows it does not know, the tombstones and the firsts-moved mark, gone.
fn cleared_by_073(disk: &Disk) {
    written_anew(disk, |r| !matches!(r, LearnRecord::FirstsMovedRow | LearnRecord::BuriedRow { .. }));
}

#[test]
fn the_firsts_move_once_though_0_7_3_cleared_the_mark_away() {
    let world = || {
        let mut w = fcu_world();
        w.put_table(
            "wbx.data",
            wubi(&[("fcu", "去"), ("fcu", "云"), ("b", "了"), ("b", "子"), ("abc", "甲"), ("abc", "乙")]),
        );
        w
    };
    let disk = Disk::new();
    world().on(disk.files()).run(|e| {
        learned_as_of_old(e);
        e.set_settings(order_by_use(true));
        // learned with no word before after the move: first there alone
        for _ in 0..2 {
            picked_after(e, "", "abc", "乙");
        }
    });
    cleared_by_073(&disk);
    world().on(disk.files()).run(|e| {
        e.set_settings(order_by_use(true));
        assert_eq!((first_after(e, "", "abc"), first_after(e, "要", "abc")), ("乙".into(), "甲".into()));
        assert_eq!(first_after(e, "要", "fcu"), "云");
    });
}

#[test]
fn a_word_deleted_is_not_learned_back_though_0_7_3_cleared_its_tombstone() {
    for deleted in [false, true] {
        let disk = Disk::new();
        if deleted {
            disk.earlier(|l| l.delete(&u16s("山水")));
            cleared_by_073(&disk);
        }
        let mut w =
            World::of(Pinyin::new().word("山", -2.0, "shan").word("水", -2.0, "shui").word("山水", -3.0, "shan shui"));
        w.put_table("wbx.data", wubi(&[("mmmm", "山"), ("iiii", "水")]));
        w.on(disk.files()).run(|e| {
            e.keys(WUBI, "mmmm");
            e.keys(WUBI, "iiii");
            e.reset(WUBI);
            assert_eq!(e.words(UserWordKind::Learned).contains(&"山水".to_string()), !deleted, "deleted: {deleted}");
        });
    }
}

// 山 and 水, and the two together
fn mountains() -> World {
    let words = Pinyin::new().word("山", -2.0, "shan").word("水", -2.0, "shui");
    let mut w = World::of(words.word("山水", -3.0, "shan shui").word("水山", -3.0, "shui shan"));
    w.put_table("wbx.data", wubi(&[("mmmm", "山"), ("iiii", "水")]));
    w.settings = wubi_settings(TableSettings { auto_select: Some(false), ..TableSettings::default() });
    w
}

// @Uat("TBL-103")
// contract: what 0.7.3 wrote itself
#[test]
fn a_word_forgotten_in_0_7_3s_pinyin_stays_a_tables_and_a_dictionarys_is_no_deletion() {
    let disk = Disk::new();
    forgets_of_073(&disk.dir);
    // the second start reads what the first wrote
    for start in 1..=2 {
        mountains().on(disk.files()).run(|e| {
            assert_eq!([types(e, "mmii", "山水"), types(e, "iimm", "水山")], [true, true], "start {start}");
            let mut learned = e.words(UserWordKind::Learned);
            learned.sort();
            assert_eq!(learned, ["山水", "水山"], "start {start}");
        });
    }
    // 水水 was the user's: typed again, it is not learned back
    disk.earlier(|l| assert_eq!(l.state().buried.iter().map(|t| text(t)).collect::<Vec<_>>(), ["水水"]));
}

#[test]
fn a_word_deleted_that_0_7_3_put_back_over_it_then_had_a_table_remember_is_the_users() {
    let disk = Disk::new();
    disk.earlier(|l| {
        l.make_mine(&u16s("山水"), &u16s("shan shui"));
        l.forget(&u16s("山水"));
    });
    // 0.7.3's, which leaves the file beside the record as it is
    let kept = disk.dir.join(format!("{}.kept", log::FILE));
    let beside = std::fs::read(&kept).unwrap();
    disk.earlier(|l| l.remember_table_word(&u16s(WUBI), &u16s("mmii"), &u16s("山水")));
    std::fs::write(&kept, beside).unwrap();
    mountains().on(disk.files()).run(|e| {
        assert!(types(e, "mmii", "山水"));
        assert_eq!(e.words(UserWordKind::Learned), ["山水"]);
    });
}

#[test]
fn what_0_7_3_cleared_away_is_in_the_record_again_through_a_clear_of_the_recent_and_without_the_file_beside_it() {
    let disk = Disk::new();
    disk.earlier(|l| {
        l.delete(&u16s("山水"));
        l.move_firsts(&(Vec::new(), Vec::new()));
    });
    cleared_by_073(&disk);
    World::new().on(disk.files()).run(|e| {
        e.keys(PINYIN, "ni");
        e.pick(PINYIN, "你");
        let r = e.apply(None, &LearningOp::ClearRecent(Span::TenMinutes));
        assert!(matches!(r, LearningResult::Cleared(_)), "{r:?}");
    });
    std::fs::remove_file(disk.dir.join(format!("{}.kept", log::FILE))).unwrap();
    disk.earlier(|l| {
        assert!(l.state().buried.contains(&u16s("山水")));
        assert!(l.state().firsts_moved);
    });
}

#[test]
fn a_clear_of_everything_takes_the_words_deleted_beside_the_record_too() {
    let disk = Disk::new();
    let kept = disk.dir.join(format!("{}.kept", log::FILE));
    disk.earlier(|l| l.delete(&u16s("山水")));
    assert!(std::fs::read_to_string(&kept).unwrap().contains("山水"));
    World::new().on(disk.files()).run(|e| {
        let r = e.apply(None, &LearningOp::ClearLearned(true));
        assert!(matches!(r, LearningResult::Cleared(_)), "{r:?}");
    });
    assert!(!kept.exists());
}

fn glide_of(readings: &[(&str, &str)]) -> Action {
    let readings = readings.iter().map(|&(keys, word)| GlideReading {
        keys: u16s(keys),
        word: u16s(word),
        score: 0.0,
        pinyin: Text::new(),
    });
    Action::Glide { glide: None, readings: Some(readings.collect()) }
}

// @Uat("PY-362")
#[test]
fn another_reading_of_a_glide_replaces_it_wherever_the_cursor_is() {
    world(false).wubi_shown().run(|e| {
        for (im, best, other) in [
            (PINYIN, ("nihao", "你好"), ("hao", "好")),
            (T9, ("nihao", "你好"), ("hao", "好")),
            (WUBI, ("wqiy", "你"), ("vbg", "好")),
        ] {
            for cursor in [None, Some(2), Some(0)] {
                e.reset(im);
                let s = e.sent(im, GLIDE, &glide_of(&[best, other]));
                assert_eq!(listed(&s)[1], "好", "{im}: {:?}", listed(&s));
                if let Some(at) = cursor {
                    e.press(im, event::CURSOR, at);
                }
                let s = e.press(im, event::PICK, 1);
                assert_eq!(
                    (text(&s.commit).as_str(), text(&s.preedit).as_str()),
                    ("好", ""),
                    "{im}, cursor {cursor:?}"
                );
            }
        }
    });
}

// @Uat("TBL-119")
#[test]
fn another_reading_whose_code_commits_itself_is_followed_by_what_the_code_typed_is() {
    let disk = Disk::new();
    let data = pinyin().word("日期", -3.0, "ri qi").after("日期", "好", -0.3).after("日期", "日期", -0.4);
    let mut w = World::of(data).on(disk.files());
    w.settings = EngineSettings { prediction: true, ..EngineSettings::default() };
    let after = |act: &dyn Fn(&mut Engines<'_>) -> Snapshot| {
        w.run(|e| {
            e.reset(WUBI);
            let s = act(e);
            assert_eq!(text(&s.commit), "日期");
            (listed(&s), e.listed(WUBI))
        })
    };
    let typed = after(&|e| e.keys(WUBI, "jjad"));
    let records = disk.records().len();
    let picked = after(&|e| {
        e.sent(WUBI, GLIDE, &glide_of(&[("wqi", "你"), ("jjad", "日期")]));
        e.press(WUBI, event::PICK, 1)
    });
    assert!(typed.1.contains(&"日期".to_string()), "{typed:?}");
    assert_eq!(picked, typed);
    assert_eq!(disk.records().len(), records * 2, "learned once");
}

// @Uat("TBL-119")
#[test]
fn a_space_after_another_reading_tapped_is_the_users_own() {
    let data = pinyin().word("日期", -3.0, "ri qi").after("日期", "好", -0.3);
    let mut w = World::of(data);
    let space = |e: &mut Engines<'_>| {
        let s = e.press(WUBI, event::CHAR, ' ' as i32);
        (s.handled, text(&s.commit))
    };
    for takes in [false, true] {
        w.settings = EngineSettings { prediction: true, space_picks_prediction: takes, ..EngineSettings::default() };
        w.run(|e| {
            e.reset(WUBI);
            assert_eq!(text(&e.keys(WUBI, "jjad").commit), "日期");
            assert_eq!(space(e), (true, String::new()), "typed full, the space of habit is taken");
            e.reset(WUBI);
            e.sent(WUBI, GLIDE, &glide_of(&[("wqi", "你"), ("jjad", "日期")]));
            let s = e.press(WUBI, event::PICK, 1);
            assert_eq!(
                (text(&s.commit).as_str(), s.space_picks >= 0),
                ("日期", takes),
                "the bar marks what a space takes"
            );
            assert!(!space(e).0, "typed, the prediction too new to be taken");
        });
    }
}

// @Uat("TBL-120")
#[test]
fn a_glide_with_the_pinyin_key_on_is_read_as_pinyin() {
    let mut w = World::of(pinyin().word("高", -4.5, "gao"));
    w.put_table(
        "zrm.data",
        table("abcdefghijklmnopqrstuvwxyz", 4, &[], &[("hc", "毫"), ("hco", "号"), ("nihk", "你")]),
    );
    w.run(|e| {
        e.reset(ZIRANMA);
        assert_ne!(text(&e.glided(ZIRANMA, "hao").preedit), "hao");
        e.reset(ZIRANMA);
        e.press(ZIRANMA, event::CHAR, LOOKUP);
        let s = e.glided(ZIRANMA, "hao");
        assert!(text(&s.preedit).ends_with("hao") && listed(&s)[0] == "好", "{:?} {:?}", text(&s.preedit), listed(&s));
        // another of the glide's is under pinyin's keys, no code of the table's to block it under
        let at = e.at(ZIRANMA, "高");
        let LearningResult::Menu(menu) = e.act(ZIRANMA, CandidateAct::Menu, at, "高") else { panic!() };
        assert!(!menu.items.contains(&MenuItem::Block), "{:?}", menu.items);
        e.press(ZIRANMA, event::BLOCK, at);
        assert!(items(e, Listed::TableBlocks).is_empty());
        assert_eq!(e.words(UserWordKind::Blocked), [""; 0]);
        assert_eq!(e.pick(ZIRANMA, "好"), "好");
        e.press(ZIRANMA, event::CHAR, LOOKUP);
    });
}

// @Uat("TBL-461")
#[test]
fn a_look_up_read_again_still_shows_the_codes() {
    world(false).run(|e| {
        e.afresh(WUBI, "zni");
        let shown = e.keys(WUBI, "h");
        assert!(shown.looking_up && !shown.hints.iter().all(|h| h.is_empty()), "{shown:?}");
        let again = e.press(WUBI, event::CHAR, AGAIN);
        assert_eq!((again.looking_up, &again.hints, &again.candidates), (true, &shown.hints, &shown.candidates));
    });
}

#[test]
fn a_mark_in_a_look_up_puts_in_what_follows_a_picked_word_as_words_too() {
    world(false).run(|e| {
        e.afresh(WUBI, "znihao");
        let at = e.at(WUBI, "你");
        e.press(WUBI, event::PICK, at);
        // back in the word picked
        e.press(WUBI, event::CURSOR, 0);
        let s = e.keys(WUBI, ",");
        assert_eq!(text(&s.commit), "你好");
    });
}

#[test]
fn a_word_picked_in_a_look_up_whose_rest_went_in_as_letters_is_taken_back_as_it_is_deleted() {
    let disk = Disk::new();
    let undone = || disk.records().iter().filter(|r| matches!(r, LearnRecord::Undo { .. })).count();
    world(false).on(disk.files()).run(|e| {
        e.context(WUBI, &Context { started: true, after: Some(Vec::new()), ..Context::of(Vec::new()) }, true);
        e.keys(WUBI, "znihao");
        let at = e.at(WUBI, "你");
        e.press(WUBI, event::PICK, at);
        assert_eq!(text(&e.press(WUBI, event::ENTER, 0).commit), "你hao");
        e.context(WUBI, &Context { after: Some(Vec::new()), ..Context::of(u16s("你hao")) }, true);
        (0..4).for_each(|_| _ = e.press(WUBI, event::BACKSPACE, 0));
        // deletions are settled by the next action
        e.reset(WUBI);
        assert_eq!(undone(), 1);
    });
}
