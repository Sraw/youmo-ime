// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Tables and long presses over more than one word: the keys an address field leaves them, the merged dictionaries'
//! words, candidates shown alike under 繁體, and whole phrases.

use crate::fixture::{Dir, Files, With, World, done, run, shown, strings, strokes, table, table_on};
use crate::ink::ink;
use std::cell::RefCell;
use std::sync::Arc;
use std::sync::atomic::AtomicI64;
use youmo_engine::learn::control::learning_op::{CandidateAct, Listed, MenuItem, OnCandidate};
use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::learn::log::FILE;
use youmo_engine::learn::{LearnLog, LearnRecord, LogOptions};
use youmo_engine::runtime::UserWordKind::{Added, Blocked, Learned};
use youmo_engine::runtime::assets::files::STROKE_DATA;
use youmo_engine::runtime::im::{PINYIN, WUBI};
use youmo_engine::runtime::keyboard::{INK, event};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::runtime::shelf::TABLE_DIR;
use youmo_engine::text::{Text, lossy, u16s};

const ERBI: &str = "engine-erbi";

/// 二笔: its punctuation is in its codes, `/` a code of its own.
fn with_erbi() -> Files {
    let mut f = Files::default();
    let erbi = table_on("abcdefghijklmnopqrstuvwxyz;',./", &[("a;", "了"), ("ab", "的"), ("/", "、")]);
    f.put(&format!("{TABLE_DIR}/erbi.data"), erbi);
    f
}

impl World<'_, '_> {
    fn reads(&mut self, im: &str, key: char) -> bool {
        self.engines.table_keys(im).contains(&(key as u16))
    }
}

#[test]
fn a_tables_punctuation_is_its_key_while_a_code_is_typed() {
    run(&with_erbi(), With::default(), |w| {
        for (key, taken) in [(';', true), ('*', true), ('[', false), ('_', false)] {
            w.reset(ERBI);
            w.keys(ERBI, "a");
            assert_eq!(w.reads(ERBI, key), taken, "{key}");
            assert_eq!(w.event(ERBI, event::CHAR, key as i32).handled, taken, "{key}");
        }
        w.reset(ERBI);
        let told = w.engines.table_keyboard(ERBI).unwrap().keys;
        assert_eq!(told.into_iter().collect::<Vec<u16>>(), u16s("'*,./;"));
    });
}

// 五笔's pinyin lookup reads ' as pinyin does; a code hands it on, as with nothing typed
#[test]
fn the_lookups_separator_is_a_key_there_alone() {
    run(&Files::default(), With::default(), |w| {
        for (typed, taken) in [("", false), ("vb", false), ("zni", true)] {
            w.reset(WUBI);
            typed.chars().for_each(|c| drop(w.event(WUBI, event::CHAR, c as i32)));
            assert_eq!(w.reads(WUBI, '\''), taken, "{typed}");
            assert_eq!(w.event(WUBI, event::CHAR, '\'' as i32).handled, taken, "{typed}");
        }
    });
}

// the keyboard waits on this answer
#[test]
fn no_table_is_read_to_say_which_keys_one_not_typed_with_takes() {
    run(&with_erbi(), With::default(), |w| {
        w.keys(PINYIN, "ni");
        w.loaded();
        assert!(w.engines.table_keys(PINYIN).is_empty() && w.engines.table_keys(ERBI).is_empty());
        assert!(w.loaded().is_empty());
    });
}

#[test]
fn a_merged_dictionarys_word_is_picked_whole() {
    run(&Files::default(), With { merged: &["妮好 ni'hao 0.5"], ..With::default() }, |w| {
        w.keys(PINYIN, "nihao");
        let at = w.at(PINYIN, "妮好");
        assert_eq!(w.pick(PINYIN, at), "妮好");
    });
}

// the dictionaries turned on are a setting, not a habit
#[test]
fn with_habits_off_a_table_still_offers_the_merged_words_and_none_of_the_users() {
    let dir = Dir::new();
    let merged = ["好你 hao'ni 0.5", "你你 ni'ni 0.5"];
    run(&Files::default(), With { merged: &merged, ..With::dir(&dir) }, |w| {
        assert!(w.engines.add_word("你好", "ni hao"));
        assert_eq!(w.engines.import_words(&["好好 hao'hao 3".to_string()], "a.txt").imported, 1);
        w.keys(WUBI, "wqwq");
        done(w.press(WUBI, CandidateAct::Block, "你你"));
        let has = |w: &mut World, code, word: &str| w.offered(WUBI, code).iter().any(|t| t == word);
        assert!(has(w, "wqvb", "你好") && has(w, "vbvb", "好好") && !has(w, "wqwq", "你你"));
        for on in [true, false] {
            w.engines.set_use_habits(on);
            // the first ask has the index built
            w.offered(WUBI, "vbw");
            assert!(has(w, "vbw", "好你") && has(w, "vbwq", "好你"), "{on}");
        }
        assert!(!has(w, "wqvb", "你好") && !has(w, "vbvb", "好好") && !has(w, "wqwq", "你你"));
        assert!(w.offered(PINYIN, "haoni").contains(&"好你".to_string()));
    });
}

/// The text as 繁體 shows it.
fn traditional(t: &[u16]) -> Text {
    u16s(&lossy(t).replace('国', "國").replace('过', "過"))
}

/// A long press's [act] on [text] at [index], the candidates shown in 繁體; the acts of the index [refused] not done.
fn press(w: &mut World, act: CandidateAct, index: i32, text: &str, refused: i32) -> (LearningResult, Vec<String>) {
    let sent = RefCell::new(Vec::new());
    let op = LearningOp::OnCandidate(OnCandidate::new(act, index, u16s(text)));
    let out = w.engines.learning_with(Some(PINYIN), &op, &|_, t| traditional(t), &mut |e, event, i, t| {
        sent.borrow_mut().push(lossy(t));
        i != refused && e.press_shown(PINYIN, event, i)
    });
    (out, sent.into_inner())
}

fn pressed(w: &mut World, act: CandidateAct, index: i32, text: &str) -> LearningResult {
    press(w, act, index, text, -1).0
}

fn guo_jia() -> Files {
    Files::with_words(&[("国家", -2.0, "guo jia"), ("过家", -4.0, "guo jia"), ("國家", -5.0, "guo jia")])
}

#[test]
fn a_candidate_shown_converted_is_blocked_with_those_shown_alike_and_comes_back_with_them() {
    let dir = Dir::new();
    run(&guo_jia(), With::dir(&dir), |w| {
        w.keys(PINYIN, "guojia");
        let at = w.at(PINYIN, "国家");
        let LearningResult::Menu(m) = pressed(w, CandidateAct::Menu, at, "國家") else { panic!() };
        assert!(m.items.contains(&MenuItem::Block));
        assert_eq!(lossy(&m.text), "国家");
        // an act names the engine's own text: the one shown alike, or another, is not it
        for act in [CandidateAct::Block, CandidateAct::Delete, CandidateAct::Pin] {
            for text in ["國家", "過家"] {
                assert_eq!(pressed(w, act, at, text), LearningResult::Unavailable, "{act:?} {text}");
            }
        }
        assert!(w.words(Blocked).is_empty());
        let token = done(pressed(w, CandidateAct::Block, at, "国家"));
        let shown = w.offered(PINYIN, "guojia");
        assert!(!shown.iter().any(|t| t == "国家" || t == "國家"), "{shown:?}");
        let mut blocked = w.words(Blocked);
        blocked.sort();
        assert_eq!(blocked, ["国家", "國家"]);
        w.undo(PINYIN, token);
        let shown = w.offered(PINYIN, "guojia");
        assert!(["国家", "國家"].iter().all(|t| shown.contains(&t.to_string())), "{shown:?}");
        assert!(w.words(Blocked).is_empty());
        // without the host's conversion a converted text names nothing
        w.keys(PINYIN, "guojia");
        let op = LearningOp::OnCandidate(OnCandidate::new(CandidateAct::Menu, at, u16s("國家")));
        assert_eq!(w.learning(PINYIN, &op), LearningResult::Unavailable);
    });
}

// the dictionary's own 國家 pressed: 国家 is shown as it
#[test]
fn blocking_the_dictionarys_traditional_word_takes_the_simplified_one_shown_as_it() {
    run(&guo_jia(), With::default(), |w| {
        w.keys(PINYIN, "guojia");
        let at = w.at(PINYIN, "國家");
        done(pressed(w, CandidateAct::Block, at, "國家"));
        assert!(!w.offered(PINYIN, "guojia").iter().any(|t| t == "国家" || t == "國家"));
    });
}

#[test]
fn a_pin_is_the_pressed_ones_alone_a_delete_every_one_shown_alike() {
    run(&guo_jia(), With::default(), |w| {
        w.keys(PINYIN, "guojia");
        let at = w.at(PINYIN, "國家");
        done(pressed(w, CandidateAct::Pin, at, "國家"));
        assert_eq!(w.offered(PINYIN, "guojia")[..3], ["國家", "国家", "过家"]);
    });
    let dir = Dir::new();
    run(&Files::with_words(&[("国", -2.0, "guo"), ("度", -2.0, "du")]), With::dir(&dir), |w| {
        assert!(w.engines.add_word("国度", "guo du") && w.engines.add_word("國度", "guo du"));
        w.keys(PINYIN, "guodu");
        let at = w.at(PINYIN, "国度");
        let LearningResult::Menu(m) = pressed(w, CandidateAct::Menu, at, "國度") else { panic!() };
        assert!(m.items.contains(&MenuItem::Delete));
        let token = done(pressed(w, CandidateAct::Delete, at, "国度"));
        assert!(w.words(Added).is_empty());
        w.undo(PINYIN, token);
        let mut back = w.words(Added);
        back.sort();
        assert_eq!(back, ["国度", "國度"]);
    });
}

const TENS: &str = "甲乙丙丁戊己庚辛壬癸国國";

/// Ten characters, then 国 and 國, under one reading and the same first strokes.
fn past_a_page() -> Files {
    let chars: Vec<String> = TENS.chars().map(String::from).collect();
    let words: Vec<(&str, f32, &str)> =
        chars.iter().enumerate().map(|(i, c)| (c.as_str(), -2.0 - i as f32 * 0.1, "guo")).collect();
    let mut f = Files::with_words(&words);
    f.put(STROKE_DATA, strokes(&chars.iter().map(|c| (c.as_str(), "zpsss")).collect::<Vec<_>>()));
    f
}

fn under_code(w: &mut World) -> Vec<String> {
    let mut all: Vec<String> = w.listed(Listed::TableBlocks).iter().map(|i| lossy(&i.text)).collect();
    all.sort();
    all
}

#[test]
fn a_block_takes_the_one_shown_alike_past_the_page_too() {
    run(&past_a_page(), With::default(), |w| {
        w.keys(PINYIN, "uzps");
        let at = w.at(PINYIN, "国");
        assert!(at >= 7);
        let token = done(pressed(w, CandidateAct::Block, at, "国"));
        assert_eq!(under_code(w), ["国", "國"]);
        w.reset(PINYIN);
        w.keys(PINYIN, "uzps");
        assert_eq!(w.all(PINYIN).len(), 10);
        w.undo(PINYIN, token);
        assert!(under_code(w).is_empty());
        // one blocked in pinyin is in no lookup either
        assert!(w.engines.block_word("甲", "guo"));
        w.reset(PINYIN);
        w.keys(PINYIN, "uzps");
        assert!(!w.all(PINYIN).contains(&"甲".to_string()));
    });
    run(&past_a_page(), With::default(), |w| {
        let texts: Vec<String> = TENS.chars().map(String::from).collect();
        let read = ink(0, &texts.iter().map(String::as_str).collect::<Vec<_>>());
        w.engines.on_event(PINYIN, event::CHAR, INK, true, Some(&read));
        let at = w.at(PINYIN, "国");
        assert!(at >= 7);
        done(pressed(w, CandidateAct::Block, at, "国"));
        let mut blocked = w.words(Blocked);
        blocked.sort();
        assert_eq!(blocked, ["国", "國"]);
    });
}

#[test]
fn an_act_refused_on_the_one_pressed_is_taken_back_from_those_shown_alike() {
    run(&past_a_page(), With::default(), |w| {
        w.keys(PINYIN, "uzps");
        let at = w.at(PINYIN, "国");
        let (out, sent) = press(w, CandidateAct::Block, at, "国", at);
        assert_eq!(out, LearningResult::Unavailable);
        assert!(sent.contains(&"國".to_string()), "{sent:?}");
        assert!(under_code(w).is_empty());
    });
    let dir = Dir::new();
    run(&Files::with_words(&[("国", -2.0, "guo"), ("甲", -2.0, "jia")]), With::dir(&dir), |w| {
        assert!(w.engines.add_word("国甲", "guo jia") && w.engines.add_word("國甲", "guo jia"));
        w.keys(PINYIN, "guojia");
        let at = w.at(PINYIN, "国甲");
        let (out, sent) = press(w, CandidateAct::Delete, at, "国甲", at);
        assert_eq!(out, LearningResult::Unavailable);
        assert!(sent.contains(&"國甲".to_string()), "{sent:?}");
        let mut kept = w.words(Added);
        kept.sort();
        assert_eq!(kept, ["国甲", "國甲"]);
    });
}

const PHRASE: &str = "张小明同学";

fn xiao_ming() -> Files {
    let mut f = Files::with_words(&[
        ("张", -2.0, "zhang"),
        ("张小明", -3.0, "zhang xiao ming"),
        ("小明", -2.5, "xiao ming"),
        ("同学", -3.0, "tong xue"),
    ]);
    f.put(&format!("{TABLE_DIR}/wbx.data"), table(&[("xtay", "张")]));
    f
}

/// The whole phrase put in from nothing.
fn whole(w: &mut World) {
    w.picked(PINYIN, "zhangxiaomingtongxue", PHRASE);
    w.reset(PINYIN);
}

/// What follows 张小明 put in from nothing.
fn after_zhang_xiao_ming(w: &mut World) -> Vec<String> {
    w.picked(PINYIN, "zhangxiaoming", "张小明");
    w.all(PINYIN)
}

/// What follows 张 put in by 五笔.
fn after_zhang(w: &mut World) -> Vec<String> {
    w.afresh(WUBI);
    w.typed(WUBI, "xtay ")
}

/// Where the phrase's text is a word of the user's.
fn homes(w: &mut World) -> [bool; 4] {
    // a table's remembered word is listed with pinyin's, its table told
    let mut on = |kind| w.engines.user_words(kind).iter().any(|u| lossy(&u.text) == PHRASE && u.table.is_empty());
    let (added, learned) = (on(Added), on(Learned));
    let imported = w.engines.imported_words(None).iter().any(|i| lossy(&i.text) == PHRASE);
    [added, learned, imported, w.offered(WUBI, "xtiy").iter().any(|t| t == PHRASE)]
}

/// The phrase a table remembers, as an older build left it.
fn remembered(dir: &Dir) {
    let time = Arc::new(crate::fixture::At(AtomicI64::new(1_764_000_000_000)));
    let mut log = LearnLog::new(Some(dir.files().file(FILE)), time, LogOptions::default());
    log.open();
    let row = LearnRecord::TableWordRow { im: u16s(WUBI), code: u16s("xtiy"), text: u16s(PHRASE), since: 1 };
    assert!(log.absorb(&[row]));
    log.close();
}

#[test]
fn a_whole_phrase_deleted_loses_its_count_and_the_words_of_its_text_stay() {
    for by_hand in [true, false] {
        for in_table in [false, true] {
            let dir = Dir::new();
            remembered(&dir);
            run(&xiao_ming(), With::dir(&dir), |w| {
                if by_hand {
                    assert!(w.engines.add_word(PHRASE, "zhang xiao ming tong xue"));
                } else {
                    let line = format!("{PHRASE} zhang'xiao'ming'tong'xue 5");
                    assert_eq!(w.engines.import_words(&[line], "a.txt").imported, 1);
                }
                (0..3).for_each(|_| whole(w));
                let homes_before = homes(w);
                assert_eq!(homes_before, [by_hand, !by_hand, false, true]);
                let (im, rest) = if in_table { (WUBI, "小明同学") } else { (PINYIN, "同学") };
                let after = |w: &mut World| if in_table { after_zhang(w) } else { after_zhang_xiao_ming(w) };
                assert_eq!(after(w)[0], rest);
                let token = done(w.press(im, CandidateAct::Delete, rest));
                assert_eq!(homes(w), homes_before);
                w.undo(im, token);
                assert_eq!(after(w)[0], rest);
                done(w.press(im, CandidateAct::Delete, rest));
                // 同学 may follow 张小明 as a pair learned, no longer as the rest of a phrase
                let left = after(w).iter().any(|t| t == rest) && {
                    let why = w.menu(im, rest).why;
                    why.is_some_and(|y| !y.whole.is_empty())
                };
                assert!(!left, "{by_hand} {in_table}");
                assert_eq!(homes(w), homes_before);
            });
        }
    }
}

#[test]
fn a_whole_phrase_deleted_is_offered_again_after_three_more() {
    run(&xiao_ming(), With::default(), |w| {
        assert!(w.engines.add_word(PHRASE, "zhang xiao ming tong xue"));
        (0..3).for_each(|_| whole(w));
        assert_eq!(after_zhang_xiao_ming(w)[0], "同学");
        done(w.press(PINYIN, CandidateAct::Delete, "同学"));
        (0..2).for_each(|_| whole(w));
        assert_ne!(after_zhang_xiao_ming(w).first().map(String::as_str), Some("同学"));
        w.reset(PINYIN);
        whole(w);
        assert_eq!(after_zhang_xiao_ming(w)[0], "同学");
    });
}

#[test]
fn a_coarse_word_is_offered_unasked_in_no_input_method_till_the_user_adds_it() {
    let mut b = crate::fixture::words(&[("好", -2.0, "hao"), ("小穴", -3.0, "xiao xue"), ("小学", -3.5, "xiao xue")]);
    b.model.ngram(&["好", "小穴"], -0.5, 0.0).unwrap();
    b.model.ngram(&["好", "小学"], -1.0, 0.0).unwrap();
    let mut files = Files::default();
    files.pinyin(b);
    // a table's glide on to 好 leaves it out of the other readings
    files.table("wbx.data", &[("vbg", "小穴"), ("vbgf", "好")]);
    run(&files, With::default(), |w| {
        let follows = |w: &mut World| {
            w.picked(PINYIN, "hao", "好");
            w.all(PINYIN)
        };
        let glided = |w: &mut World| w.glides(WUBI, "vbgf").contains(&"小穴".to_string());
        let written = |w: &mut World, piece| {
            w.engines.on_event(PINYIN, event::CHAR, INK, true, Some(&ink(piece, &["好"])));
            strings(&w.event(PINYIN, event::PICK, 0).candidates)
        };
        assert_eq!(written(w, 0), ["小学"]);
        w.reset(WUBI);
        w.keys(WUBI, "vbgf");
        assert_eq!(strings(&w.event(WUBI, event::PICK, 0).candidates), ["小学"]);
        assert_eq!(follows(w), ["小学"]);
        assert!(!glided(w));
        assert!(w.engines.add_word("小穴", "xiao xue"));
        assert_eq!(follows(w), ["小穴", "小学"]);
        assert!(glided(w));
        assert_eq!(written(w, 1), ["小穴", "小学"]);
        w.reset(WUBI);
        w.keys(WUBI, "vbgf");
        assert_eq!(strings(&w.event(WUBI, event::PICK, 0).candidates), ["小穴", "小学"]);
    });
}

#[test]
fn a_table_predicts_only_while_predictions_are_on() {
    for prediction in [true, false] {
        run(&Files::default(), With::settings(EngineSettings { prediction, ..shown() }), |w| {
            // 拟 follows 好
            assert_eq!(w.typed(WUBI, "vbg ").contains(&"拟".to_string()), prediction);
        });
    }
}
