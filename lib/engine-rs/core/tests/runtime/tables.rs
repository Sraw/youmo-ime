// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The tables through the engines: their keyboards, slips, pinyin lookups, predictions and blocks, and 五笔's two
//! versions.

use crate::small::*;
use youmo_engine::handwriting::InkReading;
use youmo_engine::learn::control::Span;
use youmo_engine::learn::control::backup_ops::{BackupOp, BackupResult};
use youmo_engine::learn::control::learning_op::{
    BlockScope, CandidateAct, LearningOp, LearningResult, Listed, ListedItem, MenuItem, OnCandidate, WordKind,
};
use youmo_engine::learn::record::{Code, kinds};
use youmo_engine::learn::records::{FORMAT, SnapshotWriter};
use youmo_engine::learn::{LearnRecord, log};
use youmo_engine::pinyin::{GROUP_SYMBOLS, Near, Touch, ZhuyinKeys};
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{CANGJIE, ENGLISH, STROKE, WUBI98, ZHUYIN_NINE};
use youmo_engine::runtime::keyboard::{AGAIN, INK, LOOKUP, event};
use youmo_engine::runtime::settings::{EngineSettings, TableSettings};
use youmo_engine::runtime::{Engines, UserWord, UserWordKind};
use youmo_engine::session::{Action, Context, Offer, Snapshot};
use youmo_engine::table::{KeyLabels, TableRoots};
use youmo_engine::text::u16s;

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

#[test]
fn a_clear_of_everything_the_disk_refused_keeps_the_words_a_table_remembered() {
    let disk = Disk::new();
    disk.remembered(&[("wqvb", "你好")]);
    world(false).on(disk.files()).wubi_shown().run(|e| {
        assert!(types(e, "wqvb", "你好") && e.add_word("妮浩", "ni hao"));
        let writable = std::fs::metadata(&disk.dir).unwrap().permissions();
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&disk.dir, read_only).unwrap();
        // a user who may write anywhere is refused nothing
        let refused = std::fs::write(disk.dir.join("new"), "").is_err();
        let cleared = e.apply(None, &LearningOp::ClearLearned(true));
        std::fs::set_permissions(&disk.dir, writable).unwrap();
        if refused {
            assert_eq!(cleared, LearningResult::Failed);
            assert!(types(e, "wqvb", "你好"));
            assert_eq!(e.words(UserWordKind::Added), ["妮浩"]);
        }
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
    let touch = Touch { dx, dy: 0.0, width_dp: 36.0, height_dp: 50.0, near: vec![near] };
    Action::Key { char: 'e' as u16, glided: false, at: 0.0, touch: Some(touch), caps_lock: false }
}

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
                let touch = Some(Touch { dx, dy: 0.0, width_dp: 100.0, height_dp: 50.0, near });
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
    disk.earlier(|l| {
        l.delete(&u16s("你们"));
        l.delete(&u16s("好你"));
    });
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

#[test]
fn an_old_table_word_removed_from_the_users_words_goes_from_every_table_and_is_not_learned_back() {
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
        disk.refusing.full.store(true, std::sync::atomic::Ordering::SeqCst);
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
    // the word before as the lexicon reads it
    let mut w = World::of(Pinyin::new().word("白", -2.0, "bai").word("要", -2.0, "yao"));
    w.put_table("wbx.data", wubi(&[("fcu", "去"), ("fcu", "云"), ("b", "了"), ("b", "子")]));
    w.run(|e| {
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
/// [then]: whether 山水 came to be the user's, and whether 甜王 was staged.
fn run_learned(first: bool, then: bool) -> (bool, bool) {
    let disk = Disk::new();
    let data = Pinyin::new().word("山", -2.0, "shan").word("水", -2.0, "shui").word("山水", -3.0, "shan shui");
    let mut w = World::of(data.word("甜", -6.0, "tian").word("王", -6.0, "wang").after("甜", "王", -0.5));
    let chars = [("mmmm", "山"), ("iiii", "水"), ("tttt", "甜"), ("gggg", "王")];
    w.put_table("wbx.data", wubi(&chars));
    let w = w.on(disk.files());
    let learned = w.run(|e| {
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
        e.words(UserWordKind::Learned).contains(&"山水".to_string())
    });
    let staged = std::fs::read(disk.dir.join(format!("{}.staged", log::FILE))).unwrap_or_default();
    (learned, String::from_utf8_lossy(&staged).contains("甜王"))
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
    const RUN: [&str; 4] = ["mmmm", "iiii", "tttt", "gggg"];
    assert_eq!(run_then_erased(&RUN, "山水甜王", 0), (true, 1));
    assert_eq!(run_then_erased(&RUN, "山水甜王", 1), (true, 0), "甜王 broken, 山水 as it was typed");
    assert_eq!(run_then_erased(&RUN, "山水甜王", 3), (false, 0));
}

#[test]
fn a_word_learned_from_a_run_is_taken_back_though_a_word_of_the_table_is_before_it() {
    const RUN: [&str; 4] = ["tttt", "gggg", "mmmm", "iiii"];
    assert_eq!(run_then_erased(&RUN, "甜王山水", 0), (true, 1));
    assert_eq!(run_then_erased(&RUN, "甜王山水", 1), (false, 1));
    assert_eq!(run_then_erased(&RUN, "甜王山水", 3), (false, 0));
}

#[test]
fn a_word_learned_from_a_run_a_word_ended_is_taken_back() {
    const RUN: [&str; 3] = ["mmmm", "iiii", "ttgg"];
    assert_eq!(run_then_erased(&RUN, "山水甜王", 0), (true, 1));
    assert_eq!(run_then_erased(&RUN, "山水甜王", 3), (false, 0));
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
fn a_word_added_by_hand_and_deleted_at_a_long_press_is_not_learned_back() {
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

/// As 0.7.3's 清空学到的 rewrites the record: rows it does not know, the tombstones and the firsts-moved mark, gone.
fn cleared_by_073(disk: &Disk) {
    let mut out = FORMAT.header();
    disk.earlier(|l| {
        let (mut sink, kinds) = (|b: Vec<u8>| out.extend(b), std::collections::HashMap::new());
        let mut writer = SnapshotWriter::new(&mut sink, &kinds);
        for r in l.state().snapshot(0) {
            if !matches!(r, LearnRecord::FirstsMovedRow | LearnRecord::BuriedRow { .. }) {
                writer.write(&r);
            }
        }
    });
    // written past this build's log: 0.7.3 leaves the files beside it as they are
    std::fs::write(disk.dir.join(log::FILE), out).unwrap();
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
    let disk = Disk::new();
    disk.earlier(|l| l.delete(&u16s("山水")));
    cleared_by_073(&disk);
    let mut w =
        World::of(Pinyin::new().word("山", -2.0, "shan").word("水", -2.0, "shui").word("山水", -3.0, "shan shui"));
    w.put_table("wbx.data", wubi(&[("mmmm", "山"), ("iiii", "水")]));
    w.on(disk.files()).run(|e| {
        e.keys(WUBI, "mmmm");
        e.keys(WUBI, "iiii");
        e.reset(WUBI);
        assert!(!e.words(UserWordKind::Learned).contains(&"山水".to_string()));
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

/// Whether 甜王, no word of the model's, is the user's after [runs], each typed a character at a time; [holds]: the
/// model has 王 follow 甜.
fn stretch_learned(holds: bool, runs: &[&str]) -> bool {
    let chars = [("mmmm", "山"), ("iiii", "水"), ("tttt", "甜"), ("gggg", "王")];
    let data = Pinyin::new().word("山", -2.0, "shan").word("水", -2.0, "shui").word("山水", -3.0, "shan shui");
    let data = data.word("甜", -6.0, "tian").word("王", -6.0, "wang");
    let mut w = World::of(if holds { data.after("甜", "王", -0.5) } else { data });
    w.put_table("wbx.data", wubi(&chars));
    w.run(|e| {
        for run in runs {
            for c in run.chars() {
                let (code, word) = chars.iter().find(|(_, t)| t.starts_with(c)).unwrap();
                assert_eq!(text(&e.keys(WUBI, code).commit), *word);
            }
            e.reset(WUBI);
        }
        e.words(UserWordKind::Learned).contains(&"甜王".to_string())
    })
}

#[test]
fn a_stretch_is_learned_once_it_holds_together_and_was_seen_twice_between_different_characters() {
    assert!(stretch_learned(true, &["山水甜王", "甜王山水"]));
    assert!(!stretch_learned(true, &["山水甜王"]), "seen once");
    assert!(!stretch_learned(true, &["山水甜王", "山水甜王"]), "between the same characters");
    assert!(!stretch_learned(false, &["山水甜王", "甜王山水"]), "not held together");
}
