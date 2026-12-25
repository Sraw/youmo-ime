// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's words, one list for pinyin and the tables: where each is typed, whose it is, and what taking it off
//! leaves.

use crate::indexing::Later;
use crate::small::*;
use std::sync::Arc;
use youmo_engine::learn::LearnRecord;
use youmo_engine::learn::control::Span;
use youmo_engine::learn::control::learning_op::{CandidateAct, LearningOp, LearningResult, MenuItem, WordKind};
use youmo_engine::pinyin::letter_syllable;
use youmo_engine::runtime::im::WUBI_PINYIN;
use youmo_engine::runtime::keyboard::{AGAIN, event};
use youmo_engine::runtime::lexicon::{Additions, MergedRef};
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel, TableSettings};
use youmo_engine::runtime::{Engines, UserWordKind};
use youmo_engine::session::Offer;
use youmo_engine::text::u16s;
use youmo_engine::user::Entry;
use youmo_engine::user::word_list_files::EXPORT_MARK;

fn has(shown: &[String], text: &str) -> bool {
    shown.iter().any(|t| t == text)
}

fn done(r: LearningResult) -> i64 {
    let LearningResult::Done(undo) = r else { panic!("{r:?}") };
    undo
}

/// What [code] commits in 五笔, and lists if it does not.
fn wubi_types(e: &mut Engines<'_>, code: &str) -> (String, Vec<String>) {
    e.reset(WUBI);
    let s = e.keys(WUBI, code);
    let shown = (text(&s.commit), listed(&s));
    e.reset(WUBI);
    shown
}

fn offers(e: &mut Engines<'_>, code: &str) -> Vec<String> {
    let (commit, shown) = wubi_types(e, code);
    assert_eq!(commit, "", "{code}");
    shown
}

/// Whether [word] is typed by [code] in 五笔.
fn types(e: &mut Engines<'_>, code: &str, word: &str) -> bool {
    let (commit, shown) = wubi_types(e, code);
    commit == word || has(&shown, word)
}

/// [parts] picked one by one of [keys], twice: the user's word then.
fn put_together(e: &mut Engines<'_>, keys: &str, parts: &[&str]) {
    for _ in 0..2 {
        e.afresh(PINYIN, keys);
        for part in parts {
            e.pick(PINYIN, part);
        }
        e.reset(PINYIN);
    }
}

/// The kinds of [word] in the user's list, pinyin's and 五笔's: with its reading or code.
fn listed_as(e: &mut Engines<'_>, word: &str) -> Vec<(String, String)> {
    let words = e.all_user_words();
    let of = words.iter().filter(|w| text(&w.text) == word).map(|w| (text(&w.table), text(&w.pinyin)));
    let mut of: Vec<_> = of.collect();
    of.sort();
    of
}

fn pinyins(e: &mut Engines<'_>, word: &str) -> Vec<youmo_engine::runtime::UserWord> {
    e.all_user_words().into_iter().filter(|w| text(&w.text) == word && w.table.is_empty()).collect()
}

/// 你好 pinyin's word and not the table's, whose codes are [more] beside 你 and 好.
fn known_to_pinyin(more: &[(&str, &str)]) -> World {
    let data = Pinyin::new().word("你", -2.0, "ni").word("好", -2.5, "hao").word("你好", -3.0, "ni hao");
    let mut w = World::of(data);
    let table = [&[("wqiy", "你"), ("vbg", "好")], more].concat();
    w.put_table("wbx.data", wubi(&table));
    w
}

#[test]
fn a_word_put_together_in_pinyin_is_typed_in_wubi_and_blocked_there_is_so_everywhere() {
    World::new().run(|e| {
        put_together(e, "nihao", &["你", "好"]);
        assert_eq!(wubi_types(e, "wqvb").0, "你好");
        e.keys(WUBI, "wqv");
        assert_eq!(e.listed(WUBI), ["你好"]);
        assert!(e.offered(WUBI, 0, Offer::Block));
        assert!(listed(&e.press(WUBI, event::BLOCK, 0)).is_empty());
        assert_eq!(e.words(UserWordKind::Blocked), ["你好"]);
        assert_eq!(wubi_types(e, "wqvb").0, "");
        assert!(e.block_word("好", "hao"));
        assert!(e.afresh(PINYIN, "uzphzsh").is_empty());
    });
}

#[test]
fn a_word_deleted_in_a_table_or_in_pinyin_is_gone_from_both() {
    let disk = Disk::new();
    disk.remembered(&[("vbwq", "好你"), ("wqvb", "你好")]);
    let w = World::new().on(disk.files()).wubi_shown();
    w.run(|e| {
        put_together(e, "haoni", &["好", "你"]);
        put_together(e, "nihao", &["你", "好"]);
        e.keys(WUBI, "vbwq");
        // one copy of the user's words: the table's old word, read, is pinyin's too
        assert_eq!(listed_as(e, "你好"), [("".into(), "ni hao".into())]);
        let at = e.at(WUBI, "好你");
        assert!(e.offered(WUBI, at, Offer::Forget));
        e.press(WUBI, event::FORGET, at);
        assert!(listed_as(e, "好你").is_empty());
        assert!(!types(e, "vbwq", "好你"));
        let of_pinyin = pinyins(e, "你好");
        e.remove_words(&of_pinyin);
    });
    w.run(|e| {
        assert!(!types(e, "wqvb", "你好"));
        assert!(listed_as(e, "你好").is_empty());
    });
}

#[test]
fn a_word_added_blocked_or_taken_off_is_so_in_the_tables_at_once() {
    World::new().wubi_shown().run(|e| {
        offers(e, "vbg");
        assert!(e.add_word("好你", "hao ni"));
        assert_eq!(offers(e, "vbw"), ["好你"]);
        assert!(e.block_word("好你", "hao ni"));
        assert!(!types(e, "vbw", "好你"));
        e.remove_words(&[user_word("好你", "hao ni", UserWordKind::Blocked)]);
        assert_eq!(offers(e, "vbw"), ["好你"]);
        e.remove_words(&[user_word("好你", "hao ni", UserWordKind::Added)]);
        assert!(!types(e, "vbw", "好你"));
    });
}

#[test]
fn an_undo_in_a_table_shows_its_list_anew_for_the_code_typed() {
    let disk = Disk::new();
    known_to_pinyin(&[("wqvb", "仰泳"), ("wqvb", "伛")]).on(disk.files()).run(|e| {
        assert!(e.add_word("你好", "ni hao"));
        e.keys(WUBI, "wqvb");
        let at = e.at(WUBI, "你好");
        let undo = done(e.act(WUBI, CandidateAct::Block, at, "你好"));
        assert!(!has(&e.listed(WUBI), "你好"));
        done(e.apply(Some(WUBI), &LearningOp::Undo(undo)));
        assert!(has(&listed(&e.press(WUBI, event::CHAR, AGAIN)), "你好"));
        e.act(WUBI, CandidateAct::Block, at, "你好");
        assert!(!has(&e.afresh(PINYIN, "nihao"), "你好"));
    });
}

// a code the table gives one word commits it, as typed blind, unless the user's own is there too
#[test]
fn a_word_from_outside_the_table_comes_after_its_first_and_only_the_users_own_stops_a_lone_code() {
    let added = |e: &mut Engines<'_>| assert!(e.add_word("你好", "ni hao"));
    let dictionary = |_: &mut Engines<'_>| {};
    // one pinyin's dictionary has is not imported
    let imported = |e: &mut Engines<'_>| assert_eq!(e.import_words(&["好你 hao'ni".into()], "a.txt").imported, 1);
    type Given<'a> = (&'a str, &'a dyn Fn(&mut Engines<'_>), (&'a str, &'a str), bool);
    let rows: [Given<'_>; 3] = [
        ("added", &added, ("wqvb", "你好"), true),
        ("a dictionary's", &dictionary, ("wqvb", "你好"), false),
        ("imported", &imported, ("vbwq", "好你"), false),
    ];
    for (why, give, (code, word), own) in rows {
        for another in [true, false] {
            let mut w = known_to_pinyin(&[(code, "仰泳"), (code, "伛")][..1 + another as usize]);
            if why == "a dictionary's" {
                w.additions = Some(w.dictionary("d", &["你好 ni'hao 0"]));
            }
            w.run(|e| {
                give(e);
                let (commit, shown) = wubi_types(e, code);
                if another {
                    // the user's and an import's right after the table's first, a dictionary's after all of its own
                    let shown: Vec<&str> = shown.iter().map(String::as_str).collect();
                    let last = why == "a dictionary's";
                    let expected = if last { ["伛", "仰泳", word] } else { ["伛", word, "仰泳"] };
                    assert_eq!((commit.as_str(), shown), ("", expected.to_vec()), "{why}");
                } else if own {
                    assert_eq!((commit.as_str(), shown), ("", vec!["仰泳".into(), word.into()]), "{why}");
                } else {
                    assert_eq!(commit, "仰泳", "{why}");
                }
            });
        }
    }
}

#[test]
fn a_word_the_table_has_added_by_hand_goes_where_a_learned_one_does() {
    for added in [false, true] {
        let w = known_to_pinyin(&[("vbwq", "你"), ("vbwq", "好"), ("vbwq", "好你")]);
        w.run(|e| {
            let before = wubi_types(e, "vbwq").1;
            assert_eq!(before.last().map(String::as_str), Some("好你"), "{before:?}");
            if added {
                assert!(e.add_word("好你", "hao ni"));
            } else {
                for _ in 0..2 {
                    e.keys(PINYIN, "haoni");
                    e.pick(PINYIN, "好你");
                    e.reset(PINYIN);
                }
            }
            assert_eq!(wubi_types(e, "vbwq").1, [&before[0], "好你", &before[1]], "added {added}");
        });
    }
}

#[test]
fn an_imported_word_put_in_twice_is_the_users_own_at_the_reading_typed() {
    let table = [("vbwq", "妁"), ("vbwq", "妃")];
    let in_wubi = |e: &mut Engines<'_>| {
        e.keys(WUBI, "vbwq");
        assert_eq!(e.pick(WUBI, "好你"), "好你");
        e.reset(WUBI);
    };
    let in_pinyin = |e: &mut Engines<'_>| {
        e.keys(PINYIN, "haoni");
        assert_eq!(e.pick(PINYIN, "好你"), "好你");
        e.reset(PINYIN);
    };
    let one: &[String] = &["好你 hao'ni".into()];
    let two: &[String] = &["好你 hao'ne".into(), "好你 hao'ni".into()];
    type Puts<'a> = (&'a [String], &'a dyn Fn(&mut Engines<'_>));
    let puts: [Puts<'_>; 2] = [(one, &in_wubi), (two, &in_pinyin)];
    for (lines, put_in) in puts {
        known_to_pinyin(&table).run(|e| {
            assert_eq!(e.import_words(lines, "a.txt").imported, lines.len());
            put_in(e);
            assert!(e.words(UserWordKind::Learned).is_empty(), "once");
            in_wubi(e);
            let own = e.user_words(UserWordKind::Learned);
            let own: Vec<_> = own.iter().map(|w| (text(&w.text), text(&w.pinyin), text(&w.table))).collect();
            assert_eq!(own, [("好你".into(), "hao ni".into(), "".into())], "{lines:?}");
        });
    }
}

#[test]
fn pinyins_word_shown_in_a_table_is_blocked_there_never_deleted() {
    let mut w = known_to_pinyin(&[("wqvb", "仰泳"), ("wqvb", "伛")]);
    w.additions = Some(w.dictionary("d", &["你好 ni'hao 0"]));
    w.run(|e| {
        for typed_in_pinyin in [false, true] {
            if typed_in_pinyin {
                e.keys(PINYIN, "nihao");
                e.pick(PINYIN, "你好");
                e.reset(PINYIN);
            }
            e.keys(WUBI, "wqvb");
            let at = e.at(WUBI, "你好");
            assert!(!e.offered(WUBI, at, Offer::Forget), "typed in pinyin: {typed_in_pinyin}");
            assert!(e.offered(WUBI, at, Offer::Block));
            e.reset(WUBI);
        }
    });
}

// an emoji or a lone character blocked in pinyin is blocked there by its reading: none of a table's words
#[test]
fn what_pinyin_blocks_is_left_out_of_a_table_only_where_it_is_a_word() {
    World::new().run(|e| {
        let blocked = [("👍🏻", "hao"), ("你好", "ni hao"), ("ao", "a o"), ("好", "hao")];
        let blocked: Vec<_> = blocked.iter().map(|&(t, p)| (t.to_string(), p.to_string())).collect();
        let lexicon = e.lexicon().clone();
        let mut lexicon = lexicon.borrow_mut();
        lexicon.add_listed(&[], &blocked);
        for (text, in_a_table) in [("👍🏻", false), ("你好", true), ("ao", true), ("好", false)] {
            assert!(lexicon.is_blocked(&u16s(text)), "{text}");
            assert_eq!(lexicon.is_blocked_word(&u16s(text)), in_a_table, "{text}");
        }
    });
}

/// 86's table where wqj alone commits 体, and vava is 七上八下's alone.
const CUT_SHORT: &[(&str, &str)] =
    &[("wqiy", "你"), ("jjjj", "日"), ("wqj", "体"), ("vava", "七上八下"), ("vaaa", "一"), ("vaba", "二")];

/// Of 一二 (vava), 你日 (wqjj) and 一, those 五笔 cannot type, with the word it commits first.
fn cut_short(e: &mut Engines<'_>) -> Vec<(String, String)> {
    let told = e.same_codes(&["一二", "你日", "一"].map(u16s), &[WUBI]).unwrap();
    told.iter().map(|(t, by)| (text(t), text(&by[0].1))).collect()
}

#[test]
fn a_word_a_shorter_lone_code_commits_before_is_told_unless_that_code_commits_itself_no_more() {
    let you_ri = [("你日".to_string(), "体".to_string())];
    let typed: [(String, String); 0] = [];
    let block = |disk: &Disk, word: &str| {
        let of = |minute, _| LearnRecord::TableBlock {
            minute,
            im: u16s(WUBI),
            code: u16s("wqj"),
            text: u16s(word),
            on: true,
        };
        disk.earlier(|l| assert!(l.event(of)));
    };
    let world = |disk: &Disk| {
        let mut w = World::new();
        w.put_table("wbx.data", wubi(CUT_SHORT));
        w.on(disk.files())
    };
    let disk = Disk::new();
    world(&disk).run(|e| {
        assert_eq!(cut_short(e), you_ri, "nothing learned");
        e.set_settings(wubi_settings(TableSettings { auto_select: Some(false), ..TableSettings::default() }));
        assert_eq!(cut_short(e), typed, "no code commits itself");
    });
    let disk = Disk::new();
    block(&disk, "体");
    world(&disk).run(|e| assert_eq!(cut_short(e), typed, "体 blocked under wqj"));
    let disk = Disk::new();
    disk.remembered(&[("wqj", "仁")]);
    world(&disk).run(|e| assert_eq!(cut_short(e), typed, "a word remembered beside it"));
    block(&disk, "仁");
    world(&disk).run(|e| assert_eq!(cut_short(e), you_ri, "and blocked there"));
    let disk = Disk::new();
    disk.remembered(&[("wqj", "仁人")]);
    world(&disk).run(|e| {
        assert!(e.block_word("仁人", "ren ren"));
        assert_eq!(cut_short(e), you_ri, "a word remembered there but blocked");
    });
}

// a word of two characters is three keys here: 你日 is wqj, beside 体, so 你去日's wqjj is typed
#[test]
fn the_users_word_under_the_shorter_code_lets_the_longer_be_typed() {
    let mut w = World::new();
    let entries = [("wqiy", "你"), ("jjjj", "日"), ("qaaa", "去"), ("wqj", "体")];
    let rules = [("e2", "p11+p12+p21"), ("e3", "p11+p21+p31+p32")];
    w.put_table("wbx.data", table("abcdefghijklmnopqrstuvwxy", 4, &rules, &entries));
    w.run(|e| {
        let told = |e: &mut Engines<'_>| e.same_codes(&[u16s("你去日")], &[WUBI]).unwrap().len();
        assert_eq!(told(e), 1);
        assert!(e.add_word("你日", "ni ri"));
        assert_eq!(told(e), 0);
    });
}

#[test]
fn a_lone_code_follows_the_added_word_deleted_put_back_and_cleared_and_the_habits() {
    let disk = Disk::new();
    let w = known_to_pinyin(&[("vbwq", "妈")]).on(disk.files());
    let both = (String::new(), vec!["妈".to_string(), "好你".into()]);
    w.run(|e| {
        let alone = wubi_types(e, "vbwq");
        assert_eq!(alone.0, "妈");
        assert!(e.add_word("好你", "hao ni"));
        assert_eq!(wubi_types(e, "vbwq"), both);
        e.set_use_habits(false);
        assert_eq!(wubi_types(e, "vbwq"), alone, "none of the user's own with the habits off");
        e.set_use_habits(true);
        let delete = |e: &mut Engines<'_>| {
            e.afresh(PINYIN, "haoni");
            let at = e.at(PINYIN, "好你");
            done(e.act(PINYIN, CandidateAct::Delete, at, "好你"))
        };
        delete(e);
        assert_eq!(wubi_types(e, "vbwq"), alone);
        assert!(e.add_word("好你", "hao ni"));
        let undo = delete(e);
        done(e.apply(Some(PINYIN), &LearningOp::Undo(undo)));
        assert_eq!(wubi_types(e, "vbwq"), both);
    });
    w.run(|e| {
        // at a start too, at its first key
        assert_eq!(wubi_types(e, "vbwq"), both);
        e.lexicon().borrow_mut().clear_lists();
        assert_eq!(wubi_types(e, "vbwq").0, "妈");
    });
}

#[test]
fn the_users_words_coded_as_they_change_are_those_coded_all_anew() {
    // 你 and 拟 start alike: their words share a code
    let data = Pinyin::new().word("你", -2.0, "ni").word("拟", -3.0, "ni").word("好", -2.5, "hao");
    let mut w = World::of(data);
    w.put_table("wbx.data", wubi(&[("wqiy", "你"), ("wqiz", "拟"), ("vbg", "好")]));
    let settings = w.settings.clone();
    w.run(|e| {
        let codes = ["wqvb", "vbwq", "wq", "vb"];
        let same = |e: &mut Engines<'_>, what: &str| {
            let types = |e: &mut Engines<'_>| codes.iter().map(|c| wubi_types(e, c)).collect::<Vec<_>>();
            let now = types(e);
            // left and come back to
            e.on_event(WUBI, event::RESET, event::RESET_LEAVE, true, None);
            assert_eq!(types(e), now, "{what}");
            coded_anew(e, &settings);
            assert_eq!(types(e), now, "{what}, anew");
            now
        };
        same(e, "none");
        put_together(e, "nihao", &["拟", "好"]);
        put_together(e, "nihao", &["你", "好"]);
        put_together(e, "haoni", &["好", "拟"]);
        let made = same(e, "made");
        assert!(made[0].0.is_empty() && has(&made[0].1, "你好") && has(&made[0].1, "拟好"), "{made:?}");
        e.keys(WUBI, "wqvb");
        let at = e.at(WUBI, "拟好");
        e.press(WUBI, event::FORGET, at);
        e.reset(WUBI);
        assert!(!has(&same(e, "forgotten")[0].1, "拟好"));
        put_together(e, "nihao", &["拟", "好"]);
        same(e, "made again");
        assert!(e.block_word("你好", "ni hao"));
        same(e, "blocked");
        e.remove_words(&[user_word("你好", "ni hao", UserWordKind::Blocked)]);
        same(e, "unblocked");
        assert!(matches!(e.apply(None, &LearningOp::ClearLearned(false)), LearningResult::Cleared(_)));
        assert!(!has(&same(e, "cleared")[1].1, "好拟"));
    });
}

/// 五笔's tables read again, and the user's words coded for them, as its other version was chosen between.
fn coded_anew(e: &mut Engines<'_>, settings: &EngineSettings) {
    e.set_settings(EngineSettings { wubi98: !settings.wubi98, ..settings.clone() });
    e.set_settings(settings.clone());
}

#[test]
fn the_users_words_stay_coded_for_a_table_left_and_follow_every_change_made_meanwhile() {
    let data = Pinyin::new().word("你", -2.0, "ni").word("拟", -3.0, "ni").word("好", -2.5, "hao");
    let disk = Disk::new();
    let mut w = World::of(data).on(disk.files());
    w.put_table("wbx.data", wubi(&[("wqiy", "你"), ("wqiz", "拟"), ("vbg", "好"), ("wqvb", "你好")]));
    let settings = w.settings.clone();
    let mut seen = std::collections::HashSet::new();
    w.run(|e| {
        let mut seed = 81u32;
        let mut any = |n: u32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) % n
        };
        let parts = [("你", "ni"), ("拟", "ni"), ("好", "hao")];
        let (mut batches, mut undos) = (Vec::new(), Vec::new());
        for step in 0..160 {
            let all: Vec<(&str, &str)> = (0..2 + any(2)).map(|_| parts[any(3) as usize]).collect();
            let word: String = all.iter().map(|p| p.0).collect();
            let read = |by: &str| all.iter().map(|p| p.1).collect::<Vec<_>>().join(by);
            let what = any(12);
            match what {
                0..3 => put_together(e, &read(""), &all.iter().map(|p| p.0).collect::<Vec<_>>()),
                3 => _ = e.add_word(&word, &read(" ")),
                4 => _ = e.block_word(&word, &read(" ")),
                5 => {
                    let kind = [UserWordKind::Added, UserWordKind::Learned, UserWordKind::Blocked][any(3) as usize];
                    let gone = LearningOp::RemoveWords(vec![user_word(&word, &read(" "), kind)]);
                    if let LearningResult::Done(undo) = e.apply(None, &gone) {
                        undos.push(undo);
                    }
                }
                6 => undos.pop().map(|u| e.apply(None, &LearningOp::Undo(u))).map_or((), drop),
                7..9 => {
                    let lines = [format!("{word} {}", read("'")), "好拟你 hao'ni'ni".into()];
                    e.import_words(&lines, "a.txt");
                    batches = e.import_batches().iter().map(|b| b.id).collect();
                }
                9 => batches.pop().map(|b| e.drop_import(b)).map_or((), drop),
                10 if any(3) == 0 => _ = e.apply(None, &LearningOp::ClearRecent(Span::TenMinutes)),
                11 if any(4) == 0 => _ = e.apply(None, &LearningOp::ClearLearned(any(2) == 0)),
                _ => {}
            }
            let codes = ["w", "v", "wq", "vb", "wqvb", "wqwq", "vbwq", "vwwq", "vwwv"];
            // learning nothing: what one typing taught would be there for the next
            let types = |e: &mut Engines<'_>| {
                let shown = |code: &&str| {
                    e.reset(WUBI);
                    let typed = code.chars().map(|c| e.on_event(WUBI, event::CHAR, c as i32, false, None));
                    let s = typed.last().unwrap();
                    (text(&s.commit), listed(&s))
                };
                codes.iter().map(shown).collect::<Vec<_>>()
            };
            // words added while the table is up stay after the others till it is left
            let mut up = types(e);
            e.on_event(WUBI, event::RESET, event::RESET_LEAVE, true, None);
            let now = types(e);
            coded_anew(e, &settings);
            let mut anew = types(e);
            assert_eq!(now, anew, "step {step}: {what} {word}");
            up.iter_mut().chain(&mut anew).for_each(|(_, offered)| offered.sort());
            assert_eq!(up, anew, "step {step}: {what} {word}, the table up");
            seen.extend(anew.into_iter().flat_map(|a| a.1));
            if step % 3 > 0 {
                e.on_event(WUBI, event::RESET, event::RESET_LEAVE, true, None);
            }
        }
    });
    assert!(seen.len() >= 12, "{seen:?}");
}

/// A world whose tables' indexes are made only as [Later] is told.
fn queued(w: World) -> (World, Arc<Later>) {
    let later = Arc::new(Later::default());
    w.start.borrow_mut().warm_ups = Some(later.clone());
    (w, later)
}

#[test]
fn a_dictionarys_words_are_coded_in_the_background_from_when_a_table_comes_up() {
    let mut w = World::new().wubi_shown();
    let (one, two) = (w.dictionary("a", &["你好 ni'hao 0"]), w.dictionary("b", &["好你 hao'ni 0"]));
    w.additions = Some(one);
    let (w, later) = queued(w);
    w.run(|e| {
        e.before(WUBI, "");
        assert_eq!(later.queued(), 0, "no table up, none coded");
        e.reset(WUBI);
        assert_eq!(later.queued(), 1, "before its first key");
        assert!(!types(e, "wqvb", "你好"));
        // till then those added by hand alone
        assert!(e.add_word("好你", "hao ni"));
        assert_eq!(offers(e, "vbwq"), ["好你"]);
        later.run_all();
        assert_eq!((offers(e, "wqvb"), offers(e, "vbwq")), (vec!["你好".into()], vec!["好你".into()]));
        assert_eq!(later.queued(), 0);
        // the dictionaries changed: coded as the next field starts
        e.remove_words(&[user_word("好你", "hao ni", UserWordKind::Added)]);
        e.reload(two);
        e.reset(WUBI);
        assert_eq!(later.queued(), 1);
        later.run_all();
        assert!(!types(e, "wqvb", "你好") && types(e, "vbwq", "好你"));
    });
}

#[test]
fn a_tables_index_of_a_dictionary_is_kept_for_the_next_start_and_made_again_for_another() {
    let kept = Disk::new();
    let index = kept.dir.join(format!("merged.{WUBI}.ymc"));
    let mut w = World::new().wubi_shown();
    let indexed = |a: Additions| Additions { indexes: Some(kept.files()), ..a };
    w.additions = Some(indexed(w.dictionary("a", &["好你 hao'ni 0.5"])));
    w.run(|e| {
        assert_eq!(offers(e, "vbwq"), ["好你"]);
        assert!(e.add_word("好你", "hao ni"));
        assert_eq!(offers(e, "vbwq"), ["好你"], "in both, offered once");
    });
    let long_ago = std::time::SystemTime::UNIX_EPOCH;
    std::fs::File::options().write(true).open(&index).unwrap().set_modified(long_ago).unwrap();
    let modified = || std::fs::metadata(&index).unwrap().modified().unwrap();
    w.run(|e| assert_eq!(offers(e, "vbwq"), ["好你"]));
    assert_eq!(modified(), long_ago);
    w.additions = Some(indexed(w.dictionary("b", &["你好 ni'hao 0.5"])));
    w.run(|e| assert!(!types(e, "vbwq", "好你") && types(e, "wqvb", "你好")));
    assert!(modified() != long_ago);
}

#[test]
fn a_word_added_by_hand_that_a_dictionary_has_is_offered_with_no_index_made() {
    let mut w = World::new().wubi_shown();
    let a = w.dictionary("d", &["好你 hao'ni 0.5"]);
    w.additions = Some(Additions { indexes: None, ..a });
    w.run(|e| {
        assert!(!types(e, "vbwq", "好你"));
        assert!(e.add_word("好你", "hao ni"));
        assert_eq!(offers(e, "vbwq"), ["好你"]);
    });
}

#[test]
fn a_word_a_table_remembered_is_offered_deletion_and_goes_with_all_that_was_learned() {
    let disk = Disk::new();
    disk.remembered(&[("wqvb", "你好")]);
    let w = World::new().on(disk.files()).wubi_shown();
    w.run(|e| {
        e.keys(WUBI, "wqvb");
        let at = e.at(WUBI, "你好");
        let LearningResult::Menu(menu) = e.act(WUBI, CandidateAct::Menu, at, "你好") else { panic!() };
        assert!(menu.kind == WordKind::Mine && menu.items.contains(&MenuItem::Delete), "{menu:?}");
        assert!(matches!(e.apply(None, &LearningOp::ClearLearned(true)), LearningResult::Cleared(_)));
    });
    w.run(|e| assert!(!types(e, "wqvb", "你好")));
}

/// 五笔 of three codes: 你 ab, 好 cd, and [lone] at the two's word's.
fn three_codes(lone: &str, first: &str, second: &str) -> Vec<u8> {
    let entries = [("ab", first), ("abcd", lone), ("cd", second)];
    table("abcd", 4, &[("e2", "p11+p12+p21+p22")], &entries)
}

#[test]
fn a_word_added_and_picked_in_a_table_is_not_made_the_tables_own() {
    let disk = Disk::new();
    let mut w = World::new().on(disk.files()).wubi_shown();
    w.put_table("wbx.data", three_codes("妤", "你", "好"));
    w.run(|e| {
        assert!(e.add_word("你好", "ni hou"));
        assert_eq!(offers(e, "abcd"), ["妤", "你好"]);
        e.keys(WUBI, "abcd");
        assert_eq!(e.pick(WUBI, "你好"), "你好");
        e.remove_words(&[user_word("你好", "ni hou", UserWordKind::Added)]);
        assert_eq!(offers(e, "abcd"), ["妤"]);
    });
    w.run(|e| {
        assert_eq!(offers(e, "abcd"), ["妤"]);
        assert!(e.all_user_words().is_empty());
    });
}

/// 了 read le alone, 了解 liao jie.
fn liao_jie() -> World {
    let data = Pinyin::new().word("了", -2.0, "le").word("解", -2.5, "jie").word("了解", -3.0, "liao jie");
    let mut w = World::of(data).wubi_shown();
    w.put_table("wbx.data", three_codes("妤", "了", "解"));
    w
}

#[test]
fn a_word_imported_with_no_reading_is_read_as_the_dictionary_reads_it_whole() {
    liao_jie().run(|e| {
        let read = e.import_words(&[EXPORT_MARK.into(), "了解".into()], "a.txt");
        assert_eq!((read.added, read.blocked, read.unread), (1, 0, 0));
        assert_eq!(e.user_words(UserWordKind::Added)[0].pinyin, u16s("liao jie"));
    });
}

#[test]
fn a_word_blocked_in_a_table_is_so_at_the_next_start_too_and_in_the_list() {
    let disk = Disk::new();
    disk.remembered(&[("abcd", "了解")]);
    let w = liao_jie().on(disk.files());
    w.run(|e| {
        e.keys(WUBI, "abcd");
        let at = e.at(WUBI, "了解");
        assert!(e.offered(WUBI, at, Offer::Block));
        e.press(WUBI, event::BLOCK, at);
        assert_eq!(offers(e, "abcd"), ["妤"]);
        // as the remembered word was read, a character at a time, and as the lexicon reads it
        let mut read: Vec<_> = e.user_words(UserWordKind::Blocked).iter().map(|w| text(&w.pinyin)).collect();
        read.sort();
        assert_eq!(read, ["le jie", "liao jie"]);
    });
    w.run(|e| assert_eq!(offers(e, "abcd"), ["妤"]));
}

fn pick_until_first(e: &mut Engines<'_>, keys: &str, word: &str) {
    for _ in 0..10 {
        if e.afresh(PINYIN, keys)[0] != word {
            e.pick(PINYIN, word);
        }
    }
    assert_eq!(e.afresh(PINYIN, keys)[0], word);
    e.reset(PINYIN);
}

#[test]
fn a_dictionarys_word_taken_off_while_blocked_keeps_what_was_learned_of_it() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        assert!(e.add_word("拟", "ni"));
        pick_until_first(e, "ni", "拟");
        assert!(e.block_word("拟", "ni"));
        for kind in [UserWordKind::Added, UserWordKind::Blocked] {
            e.remove_words(&[user_word("拟", "ni", kind)]);
        }
        assert_eq!(e.afresh(PINYIN, "ni")[0], "拟");
    });
    w.run(|e| assert_eq!(e.afresh(PINYIN, "ni")[0], "拟"));
}

// which dictionaries the user has is not known then: the word may be one's
#[test]
fn a_word_taken_off_while_the_dictionaries_do_not_read_keeps_what_was_learned_of_it() {
    let pending: Box<dyn Fn() -> bool> = Box::new(|| true);
    let gone = MergedRef { path: "gone".into(), stamp: "gone".into() };
    let rows = [
        ("the merged file does not open", 1, Additions { dictionary: Some(gone), ..Additions::default() }),
        ("it is still being made", 0, Additions { dictionary_pending: Some(pending.into()), ..Additions::default() }),
        ("the additions do not read", 0, Additions { unread: true, ..Additions::default() }),
    ];
    for (why, told, unknown) in rows {
        let disk = Disk::new();
        let mut w = World::new().on(disk.files());
        // the sentence model would weigh the readings again
        w.settings.model_level = ModelLevel::Low;
        // 拟好 beside it: a word added alone over its keys is first at once, with no picks to keep
        let known = w.dictionary("d", &["妮浩 ni'hao 0", "拟好 ni'hao 0"]);
        w.additions = Some(known.clone());
        w.run(|e| {
            assert!(e.add_word("妮浩", "nihao"));
            pick_until_first(e, "nihao", "妮浩");
        });
        w.additions = Some(Additions { dictionaries: "d".into(), ..unknown });
        w.run(|e| {
            e.afresh(PINYIN, "nihao");
            e.remove_words(&[user_word("妮浩", "ni hao", UserWordKind::Added)]);
            e.afresh(PINYIN, "nihao");
        });
        let errors = w.told();
        assert_eq!(errors.iter().filter(|t| t.contains("gone")).count(), told, "{why}: {errors:?}");
        w.additions = Some(known);
        w.run(|e| assert_eq!(e.afresh(PINYIN, "nihao")[0], "妮浩", "{why}"));
    }
}

#[test]
fn a_word_taken_off_before_anything_is_typed_is_forgotten_at_once_and_at_the_next_start() {
    for dictionary in [None, Some("你好 ni'hao 0")] {
        let disk = Disk::new();
        let mut w = World::new().on(disk.files());
        w.additions = dictionary.map(|line| w.dictionary("d", &[line]));
        w.run(|e| {
            assert!(e.add_word("妮浩", "nihao"));
            // picked till the record itself would have it as the user's word
            for _ in 0..3 {
                e.afresh(PINYIN, "nihao");
                e.pick(PINYIN, "妮浩");
            }
        });
        w.run(|e| {
            e.remove_words(&[user_word("妮浩", "ni hao", UserWordKind::Added)]);
            assert!(e.all_user_words().is_empty());
            assert!(!has(&e.afresh(PINYIN, "nihao"), "妮浩"));
        });
        w.run(|e| assert!(e.all_user_words().is_empty()));
    }
}

// coding them all again at each English word learned took as long as the list is
#[test]
fn englishs_words_listed_for_pinyin_are_not_the_tables_to_code() {
    World::new().run(|e| {
        let (lexicon, learner) = (e.lexicon().clone(), e.learner().clone());
        let (mut lexicon, mut learner) = (lexicon.borrow_mut(), learner.borrow_mut());
        let home = lexicon.user(&mut learner);
        let told = || {
            let side = home.borrow();
            let model = &side.as_ref().unwrap().model;
            (model.listings, model.listed_texts().contains(&u16s("GitHub")), model.knows_text(&u16s("GitHub")))
        };
        let listings = told().0;
        lexicon.list_latin(&[u16s("GitHub")], &mut learner);
        assert_eq!(told(), (listings, false, true));
        lexicon.list_latin(&[], &mut learner);
        assert_eq!(told(), (listings, false, false));
    });
}

#[test]
fn englishs_words_listed_for_pinyin_are_those_given_last_and_no_other_word_is_unlisted() {
    World::new().run(|e| {
        let (lexicon, learner) = (e.lexicon().clone(), e.learner().clone());
        let (mut lexicon, mut learner) = (lexicon.borrow_mut(), learner.borrow_mut());
        let home = lexicon.user(&mut learner);
        let words: Vec<_> = (b'a'..=b'p').map(|c| u16s(&format!("{}t", char::from(c)))).collect();
        let spelt = |w: &[u16]| Entry::new(w.to_vec(), w.iter().map(|&c| letter_syllable(c)).collect());
        // the user's otherwise
        words[..3].iter().for_each(|w| _ = home.borrow_mut().as_mut().unwrap().model.list(&spelt(w)));
        let mut seed = 5u32;
        for step in 0..300 {
            let mut given = words.clone();
            given.retain(|_| {
                seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (seed >> 16) % 3 > step % 2
            });
            let by = step as usize % given.len().max(1);
            given.rotate_left(by);
            lexicon.list_latin(&given, &mut learner);
            let side = home.borrow();
            let model = &side.as_ref().unwrap().model;
            for (i, w) in words.iter().enumerate() {
                assert_eq!(model.knows_text(w), i < 3 || given.contains(w), "step {step}: {i}");
            }
            assert_eq!(model.listed_texts(), words[..3]);
        }
    });
}

#[test]
fn sessions_dropped_leave_nothing_typed_and_type_anew() {
    World::new().run(|e| {
        assert_eq!(text(&e.keys(PINYIN, "ni").preedit), "ni");
        e.drop_sessions();
        assert!(e.listed(PINYIN).is_empty());
        assert_eq!(text(&e.keys(PINYIN, "h").preedit), "h");
    });
}

#[test]
fn a_word_added_by_hand_comes_next_after_the_lexicons_first_till_deleted_from_the_keyboard() {
    let disk = Disk::new();
    let mut w = known_to_pinyin(&[]).on(disk.files());
    w.settings.model_level = ModelLevel::Low;
    w.run(|e| {
        assert!(e.add_word("拟好", "ni hao"));
        e.keys(PINYIN, "nihao");
        let at = e.at(PINYIN, "拟好");
        assert_eq!(at, 1);
        done(e.act(PINYIN, CandidateAct::Delete, at, "拟好"));
        assert!(e.words(UserWordKind::Added).is_empty());
        let after = e.afresh(PINYIN, "nihao");
        assert!(after[0] == "你好" && !has(&after, "拟好"), "{after:?}");
    });
}

#[test]
fn a_word_cut_short_is_told_of_each_table_that_does_it() {
    let mut w = World::new();
    for file in ["wbx.data", "wbpy.data"] {
        w.put_table(file, wubi(CUT_SHORT));
    }
    w.run(|e| {
        let told = e.same_codes(&[u16s("你日")], &[WUBI, WUBI_PINYIN]).unwrap();
        let by: Vec<(&str, String)> = told[0].1.iter().map(|(im, word)| (im.as_str(), text(word))).collect();
        assert_eq!((told.len(), by), (1, vec![(WUBI, "体".to_string()), (WUBI_PINYIN, "体".to_string())]));
    });
}

// a word added by hand under a table's code goes as one learned does: after the table's first, first once picked twice
#[test]
fn the_users_word_under_a_tables_code_leaves_its_first_till_picked_twice() {
    known_to_pinyin(&[("wqvb", "仰泳"), ("wqvb", "伛")]).run(|e| {
        assert!(e.add_word("你好", "ni hao"));
        let table = offers(e, "wqvb");
        assert_eq!(table[1], "你好");
        let mut seen = Vec::new();
        for _ in 0..2 {
            e.keys(WUBI, "wqvb");
            e.pick(WUBI, "你好");
            e.reset(WUBI);
            seen.push(offers(e, "wqvb"));
        }
        assert_eq!(seen[0], [&table[0], "你好", &table[2]]);
        assert_eq!(seen[1], ["你好", &table[0], &table[2]]);
    });
}
