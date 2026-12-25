// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A long press's menu and acts, the clears, and the lexicon page's lists.

use crate::fixture::{DAY, Dir, Files, With, World, done, menu, record, run, shown};
use std::collections::HashSet;
use std::fs;
use youmo_engine::learn::control::backup_ops::BackupOp;
use youmo_engine::learn::control::learning_control::TakenBack;
use youmo_engine::learn::control::learning_menu::{Reason, reason};
use youmo_engine::learn::control::learning_op::{
    BlockScope, CandidateAct, Listed, ListedItem, MenuItem, OnCandidate, WordKind,
};
use youmo_engine::learn::control::{LearningOp, LearningResult, Span};
use youmo_engine::learn::habit_ranker::Tier;
use youmo_engine::learn::log::{FILE, replay};
use youmo_engine::learn::record::{Code, kinds};
use youmo_engine::pinyin::{NineKeyLetters, ZhuyinKeys};
use youmo_engine::runtime::im::{ENGLISH, PINYIN, SHUANGPIN, T9, WUBI};
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::runtime::upkeep::Start;
use youmo_engine::runtime::{UserWord, UserWordKind};
use youmo_engine::session::Context;
use youmo_engine::text::{lossy, u16s};

// 拟 picked under ni twice after nothing: first there
fn learn_ni(w: &mut World<'_, '_>) {
    (0..2).for_each(|_| w.picked(PINYIN, "ni", "拟"));
    w.afresh(PINYIN);
}

fn code(kind: &str, keys: &str) -> Code {
    Code::new(u16s(kind), u16s(keys))
}

fn listed(code: Option<Code>, prev: &str, text: &str, reading: &str) -> ListedItem {
    let (prev, text, reading) = (u16s(prev), u16s(text), u16s(reading));
    ListedItem { code, prev, text, reading, blocked: false, demoted: false }
}

fn on(act: CandidateAct, index: i32, text: &str) -> OnCandidate {
    OnCandidate::new(act, index, u16s(text))
}

#[test]
fn the_menu_says_what_the_word_is_and_what_may_be_done() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.keys(PINYIN, "ni");
        let m = w.menu(PINYIN, "你");
        assert_eq!((m.kind, m.scope), (WordKind::Dictionary, BlockScope::Everywhere));
        assert_eq!(m.items, [MenuItem::Block, MenuItem::Pin, MenuItem::Demote, MenuItem::Why]);
        let plain = m.why.clone().unwrap();
        assert_eq!((plain.tier, &plain.code), (Some(Tier::Dictionary), &Some(code(kinds::FULL, "ni"))));
        let on_page = LearningOp::OnPage(on(CandidateAct::Menu, 0, "你"));
        assert_eq!(menu(w.learning(PINYIN, &on_page)), m);
        let first = |text| LearningOp::OnCandidate(on(CandidateAct::Menu, 0, text));
        assert_eq!(w.learning(PINYIN, &first("拟")), LearningResult::Unavailable);
        assert_eq!(w.learning(SHUANGPIN, &first("你")), LearningResult::Unavailable);
        learn_ni(w);
        w.keys(PINYIN, "ni");
        let m = w.menu(PINYIN, "拟");
        assert_eq!(m.items[0], MenuItem::Delete);
        let why = m.why.unwrap();
        assert_eq!((why.tier, why.uses, why.code), (Some(Tier::FirstHere), 2, plain.code));
    });
}

#[test]
fn a_tables_menu_says_the_code_and_nothing_of_a_longer_codes_word() {
    run(&Files::default(), With::default(), |w| {
        assert_eq!(w.typed(WUBI, "vbg"), ["好", "妤"]);
        let m = w.menu(WUBI, "好");
        assert_eq!(lossy(&m.why.unwrap().code.unwrap().keys), "vbg");
        let longer = w.menu(WUBI, "妤");
        assert!(longer.why.is_none() && !longer.items.contains(&MenuItem::Why));
    });
}

// 自然码 js is jiong whole, and j and s alone
#[test]
fn a_word_read_by_its_keys_alone_is_said_so() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.picked(SHUANGPIN, "jtse", "角色");
        w.afresh(SHUANGPIN);
        w.keys(SHUANGPIN, "js");
        let why = w.menu(SHUANGPIN, "角色").why;
        assert_eq!(why.as_ref().unwrap().tier, Some(Tier::Alone));
        assert_eq!(reason(why.as_ref()), Reason::Alone);
    });
}

#[test]
fn a_word_added_by_hand_is_deleted_and_comes_back_where_it_was() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        for (text, reading) in [("你们", "ni men"), ("泥好", "ni hao"), ("好的", "hao de")] {
            assert!(w.engines.add_word(text, reading));
        }
        w.learning(PINYIN, &LearningOp::VoiceAlways { text: u16s("泥好"), on: true });
        w.keys(PINYIN, "nihao");
        assert_eq!(w.menu(PINYIN, "泥好").kind, WordKind::Added);
        let token = done(w.press(PINYIN, CandidateAct::Delete, "泥好"));
        assert_eq!(w.words(UserWordKind::Added), ["你们", "好的"]);
        assert!(!w.again(PINYIN).contains(&"泥好".to_string()));
        w.undo(PINYIN, token);
        assert_eq!(w.words(UserWordKind::Added), ["你们", "泥好", "好的"]);
        let always: Vec<bool> = w.engines.user_words(UserWordKind::Added).iter().map(|w| w.voice_always).collect();
        assert_eq!(always, [false, true, false]);
        assert!(w.offered(PINYIN, "nihao").contains(&"泥好".to_string()));
    });
}

#[test]
fn a_forget_taken_back_leaves_what_was_learned_and_the_keys_typed() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        learn_ni(w);
        let was = record(&dir).snapshot(0);
        w.keys(PINYIN, "ni");
        let token = done(w.press(PINYIN, CandidateAct::Delete, "拟"));
        assert_ne!(record(&dir).snapshot(0), was);
        w.undo(PINYIN, token);
        assert_eq!(record(&dir).snapshot(0), was);
        assert!(w.again(PINYIN).contains(&"拟".to_string()));
    });
}

#[test]
fn a_block_taken_back_shows_the_word_again() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.keys(PINYIN, "ni");
        let token = done(w.press(PINYIN, CandidateAct::Block, "拟"));
        assert_eq!(w.words(UserWordKind::Blocked), ["拟"]);
        assert!(!w.again(PINYIN).contains(&"拟".to_string()));
        w.undo(PINYIN, token);
        assert!(w.words(UserWordKind::Blocked).is_empty());
        w.afresh(PINYIN);
        w.keys(PINYIN, "ni");
        // nothing pinned to take off
        assert_eq!(w.press(PINYIN, CandidateAct::Unpin, "拟"), LearningResult::Unavailable);
    });
}

#[test]
fn a_pin_is_listed_put_back_after_another_and_taken_off_the_list() {
    let dir = Dir::new();
    let ni = || Some(code(kinds::FULL, "ni"));
    run(&Files::default(), With::dir(&dir), |w| {
        w.keys(PINYIN, "ni");
        w.press(PINYIN, CandidateAct::Pin, "拟");
        assert_eq!(w.all(PINYIN)[..2], ["拟", "你"]);
        assert_eq!(w.listed(Listed::Pins), [listed(ni(), "", "拟", "ni")]);
        assert_eq!(w.overview().pinned, 1);
        let token = done(w.press(PINYIN, CandidateAct::Pin, "你"));
        assert_eq!(w.listed(Listed::Pins), [listed(ni(), "", "你", "ni")]);
        w.undo(PINYIN, token);
        assert_eq!(w.again(PINYIN)[0], "拟");
        let pins = w.listed(Listed::Pins);
        assert_eq!(pins, [listed(ni(), "", "拟", "ni")]);
        w.learning(PINYIN, &LearningOp::RemoveItems(pins));
        assert!(record(&dir).pins.is_empty());
        assert_eq!(w.again(PINYIN)[0], "你");
    });
}

// @Uat("PY-372")
#[test]
fn a_word_of_the_users_deleted_takes_its_pins_and_comes_back_with_them() {
    let delete: fn(&mut World) -> i64 = |w| {
        w.keys(PINYIN, "nihao");
        done(w.press(PINYIN, CandidateAct::Delete, "拟好"))
    };
    let page: fn(&mut World) -> i64 = |w| {
        let words = w.engines.user_words(UserWordKind::Learned);
        done(w.learning(PINYIN, &LearningOp::RemoveWords(words)))
    };
    for act in [delete, page] {
        let dir = Dir::new();
        run(&Files::default(), With::dir(&dir), |w| {
            w.typed_ni_hao();
            w.keys(PINYIN, "nihao");
            done(w.press(PINYIN, CandidateAct::Pin, "拟好"));
            w.afresh(PINYIN);
            let was = record(&dir).snapshot(0);
            let token = act(w);
            assert!(record(&dir).pins.is_empty() && w.listed(Listed::Pins).is_empty());
            assert_eq!(w.offered(PINYIN, "nihao")[0], "你好");
            w.undo(PINYIN, token);
            assert_eq!(record(&dir).snapshot(0), was);
            assert_eq!(w.offered(PINYIN, "nihao")[0], "拟好");
            act(w);
        });
        run(&Files::default(), With::dir(&dir), |w| assert_eq!(w.offered(PINYIN, "nihao")[0], "你好"));
    }
}

// @Uat("PY-372")
#[test]
fn a_word_deleted_does_not_come_back_as_a_backups_pin() {
    run(&Files::default(), With::dir(&Dir::new()), |w| {
        w.typed_ni_hao();
        w.keys(PINYIN, "nihao");
        done(w.press(PINYIN, CandidateAct::Pin, "拟好"));
        let bytes = w.backup(BackupOp::Copy).bytes.unwrap();
        done(w.press(PINYIN, CandidateAct::Delete, "拟好"));
        assert!(w.backup(BackupOp::Restore(bytes)).ok);
        assert!(w.words(UserWordKind::Learned).is_empty());
        assert_eq!(w.offered(PINYIN, "nihao")[0], "你好");
    });
}

// @Uat("PY-372")
#[test]
fn a_dictionary_word_forgotten_stays_pinned() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        learn_ni(w);
        w.keys(PINYIN, "ni");
        done(w.press(PINYIN, CandidateAct::Pin, "拟"));
        done(w.press(PINYIN, CandidateAct::Delete, "拟"));
        assert_eq!(record(&dir).pins.len(), 1);
        assert_eq!(w.offered(PINYIN, "ni")[0], "拟");
    });
}

// a scheme this build no longer has: its keys are read as 自然码's, the pin kept under its own name
#[test]
fn a_pin_under_a_dropped_scheme_is_listed_and_taken_off() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.engines.set_settings(EngineSettings { shuangpin: "Ziguang".into(), ..shown() });
        w.keys(SHUANGPIN, "ni");
        w.press(SHUANGPIN, CandidateAct::Pin, "拟");
        w.engines.set_settings(EngineSettings { shuangpin: "Xiaohe".into(), ..shown() });
        let pins = w.listed(Listed::Pins);
        assert_eq!(pins, [listed(Some(Code::new(kinds::shuangpin(&u16s("Ziguang")), u16s("ni"))), "", "拟", "ni")]);
        w.learning(PINYIN, &LearningOp::RemoveItems(pins));
        assert!(record(&dir).pins.is_empty());
    });
}

#[test]
fn a_demotion_is_listed_and_taken_off_from_the_list() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.keys(PINYIN, "ni");
        assert!(w.menu(PINYIN, "你").items.contains(&MenuItem::Demote));
        let token = done(w.press(PINYIN, CandidateAct::Demote, "你"));
        assert!(w.at(PINYIN, "你") > w.at(PINYIN, "拟"));
        let m = w.menu(PINYIN, "你");
        assert!(m.items.contains(&MenuItem::Undemote) && !m.items.contains(&MenuItem::Demote), "{m:?}");
        assert!(m.why.unwrap().demoted);
        let items = w.listed(Listed::Demoted);
        let one = ListedItem { demoted: true, ..listed(Some(code(kinds::FULL, "ni")), "", "你", "ni") };
        assert_eq!(items, [one]);
        assert_eq!(w.overview().demoted, 1);
        w.undo(PINYIN, token);
        assert_eq!(w.again(PINYIN)[0], "你");
        w.press(PINYIN, CandidateAct::Demote, "你");
        w.learning(PINYIN, &LearningOp::RemoveItems(items));
        assert!(record(&dir).demoted.is_empty());
        assert_eq!(w.again(PINYIN)[0], "你");
    });
}

// what the user wrote of their own goes to the developers as its length alone
#[test]
fn a_report_says_a_sentence_of_the_users_by_its_length() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        assert!(w.engines.add_word("你好你好你好", "ni hao ni hao ni hao"));
        w.keys(PINYIN, "nihaoni");
        let at = w.at(PINYIN, "你好你好你好");
        let LearningResult::Text(report) = w.press(PINYIN, CandidateAct::Report, "你好你好你好") else {
            panic!()
        };
        let report = lossy(&report);
        assert!(report.contains(&format!("{} （长句 6 字）", at + 1)) && !report.contains("你好你好你好"), "{report}");
    });
}

// 好 picked: 拟 follows it
fn after_hao(w: &mut World<'_, '_>) -> Vec<String> {
    w.afresh(PINYIN);
    w.keys(PINYIN, "hao");
    w.event(PINYIN, event::CHAR, ' ' as i32);
    w.all(PINYIN)
}

#[test]
fn a_prediction_turned_off_is_not_offered_after_that_word_till_taken_off_the_list() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        assert_eq!(after_hao(w), ["拟"]);
        let m = w.menu(PINYIN, "拟");
        assert!(m.items.contains(&MenuItem::NoPredict));
        assert_eq!(reason(m.why.as_ref()), Reason::Prediction);
        let LearningResult::Text(report) = w.press(PINYIN, CandidateAct::Report, "拟") else { panic!() };
        // the word before is the user's own writing
        assert!(lossy(&report).contains("拟") && !lossy(&report).contains("好"));
        done(w.press(PINYIN, CandidateAct::NoPredict, "拟"));
        assert!(!w.again(PINYIN).contains(&"拟".to_string()));
        let off = w.listed(Listed::NoPredict);
        assert_eq!(off, [listed(None, "好", "拟", "")]);
        w.learning(PINYIN, &LearningOp::RemoveItems(off));
        assert_eq!(after_hao(w), ["拟"]);
    });
}

// 你好 committed whole: 联想 goes on from it, not from 好
fn after_nihao(w: &mut World<'_, '_>) -> Vec<String> {
    w.cleared(PINYIN);
    w.keys(PINYIN, "nihao");
    let at = w.at(PINYIN, "你好");
    w.pick(PINYIN, at);
    w.all(PINYIN)
}

#[test]
fn a_learned_prediction_turned_off_after_a_longer_commit_is_off_till_put_back() {
    let dir = Dir::new();
    let you = "你".to_string();
    run(&Files::default(), With::dir(&dir), |w| {
        assert!(!after_nihao(w).contains(&you));
        for _ in 0..4 {
            after_nihao(w);
            w.keys(PINYIN, "ni");
            let at = w.at(PINYIN, "你");
            w.pick(PINYIN, at);
        }
        assert!(after_nihao(w).contains(&you));
        let token = done(w.press(PINYIN, CandidateAct::NoPredict, "你"));
        assert!(!w.again(PINYIN).contains(&you));
        w.undo(PINYIN, token);
        assert!(w.again(PINYIN).contains(&you));
        done(w.press(PINYIN, CandidateAct::NoPredict, "你"));
        assert!(!after_nihao(w).contains(&you));
        let off = w.listed(Listed::NoPredict);
        assert_eq!(off, [listed(None, "你好", "你", "")]);
        w.learning(PINYIN, &LearningOp::RemoveItems(off));
        assert!(after_nihao(w).contains(&you));
    });
}

// 你 and 好 each picked after 你好, then one of them picked and deleted, picked and kept
#[test]
fn a_prediction_deleted_at_once_is_not_counted_and_a_cleared_one_not_offered() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        for (keys, text) in [("ni", "你"), ("hao", "好")].repeat(4) {
            after_nihao(w);
            w.keys(PINYIN, keys);
            let at = w.at(PINYIN, text);
            w.pick(PINYIN, at);
        }
        let first = after_nihao(w);
        let second = first[1].clone();
        let mut pick_second = |deleted: bool| {
            assert_eq!(w.pick(PINYIN, 1), second);
            if deleted {
                assert!(!w.event(PINYIN, event::BACKSPACE, 0).handled);
            }
            w.keys(PINYIN, "ni");
            w.event(PINYIN, event::ESCAPE, 0);
            after_nihao(w)
        };
        pick_second(true);
        assert_eq!(pick_second(true), first);
        pick_second(false);
        assert_eq!(pick_second(false)[0], second);
        let off = done(w.press(PINYIN, CandidateAct::NoPredict, &second));
        assert!(!w.again(PINYIN).contains(&second));
        w.undo(PINYIN, off);
        assert_eq!(w.again(PINYIN)[0], second);
        let hour = w.learning(PINYIN, &LearningOp::ClearRecent(Span::Hour));
        assert!(matches!(hour, LearningResult::Cleared(_)), "{hour:?}");
        assert_eq!(after_nihao(w), ["拟"]);
    });
}

#[test]
fn an_act_on_the_second_page_is_on_its_word() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        assert!(w.engines.add_word("泥", "ni") && w.engines.add_word("逆", "ni"));
        w.engines.set_settings(EngineSettings { page_size: 1, ..shown() });
        for act in [CandidateAct::Delete, CandidateAct::Block] {
            w.afresh(PINYIN);
            w.keys(PINYIN, "ni");
            let all = w.all(PINYIN);
            let second = w.event(PINYIN, event::PAGE_DOWN, 0).candidates;
            assert_eq!([lossy(&second[0])], all[1..2]);
            done(w.learning(PINYIN, &LearningOp::OnPage(on(act, 0, &all[1]))));
            let left = w.offered(PINYIN, "ni");
            let now = {
                w.keys(PINYIN, "ni");
                w.all(PINYIN)
            };
            assert!(left[0] == all[0] && !now.contains(&all[1]), "{act:?} of {all:?}: {now:?}");
        }
    });
}

#[test]
fn a_table_delete_is_under_its_code_and_taken_back() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        for _ in 0..2 {
            w.keys(WUBI, "vbg");
            let at = w.at(WUBI, "妤");
            w.pick(WUBI, at);
        }
        w.keys(WUBI, "vbg");
        let m = w.menu(WUBI, "妤");
        assert_eq!(m.scope, BlockScope::UnderCode);
        assert!(m.items.contains(&MenuItem::Delete));
        let was = record(&dir).snapshot(0);
        let token = done(w.press(WUBI, CandidateAct::Delete, "妤"));
        assert_ne!(record(&dir).snapshot(0), was);
        w.undo(WUBI, token);
        assert_eq!(record(&dir).snapshot(0), was);
    });
}

#[test]
fn on_the_fourteen_keys_a_long_press_acts_on_what_they_show() {
    let dir = Dir::new();
    let g14 = NineKeyLetters::g14();
    let ni = String::from_utf16(&g14.typings(&u16s("ni"))[0]).unwrap();
    run(&Files::default(), With::dir(&dir), |w| {
        (0..2).for_each(|_| w.picked(PINYIN, &ni, "拟"));
        // the full keyboard's pinyin learned nothing of it
        w.afresh(PINYIN);
        assert_eq!(w.typed(PINYIN, "ni")[0], "你");
        w.afresh(PINYIN);
        w.keys(PINYIN, &ni);
        let why = w.menu(PINYIN, "拟").why.unwrap();
        assert_eq!(why.code.unwrap().kind, kinds::keys(&u16s(&g14.tag())));
        let LearningResult::Text(report) = w.press(PINYIN, CandidateAct::Report, "拟") else { panic!() };
        // the keys by their letters, not by the codes the keyboard sends
        assert!(lossy(&report).contains(" bn ui\n"), "{}", lossy(&report));
        assert!(!report.iter().any(|c| g14.codes.contains(c)));
        let at = w.at(PINYIN, "拟") as usize;
        done(w.press(PINYIN, CandidateAct::Delete, "拟"));
        assert_ne!(w.again(PINYIN).get(at).map(String::as_str), Some("拟"));
    });
}

#[test]
fn on_the_fourteen_keys_a_commit_deleted_at_once_is_not_learned() {
    let dir = Dir::new();
    let ni = String::from_utf16(&NineKeyLetters::g14().typings(&u16s("ni"))[0]).unwrap();
    run(&Files::default(), With::dir(&dir), |w| {
        for _ in 0..2 {
            w.reset(PINYIN);
            // what is deleted of a commit can be taken back only in a field whose text is known
            w.context(PINYIN, "给");
            w.keys(PINYIN, &ni);
            let at = w.at(PINYIN, "拟");
            assert_eq!(w.pick(PINYIN, at), "拟");
            assert!(!w.event(PINYIN, event::BACKSPACE, 0).handled);
        }
        w.afresh(PINYIN);
        assert_eq!(w.typed(PINYIN, &ni)[0], "你");
    });
    assert!(record(&dir).stats().is_empty());
}

// @Uat("WD-47")
#[test]
fn a_clear_takes_the_copies_of_the_record_kept_aside() {
    use LearningOp::{ClearLearned, ClearRecent};
    for (op, older_left) in [
        (ClearLearned(true), false),
        (ClearLearned(false), false),
        (ClearRecent(Span::Today), false),
        // a copy cannot lose a time alone, so it goes whole; an older build's file only with a day or more
        (ClearRecent(Span::TenMinutes), true),
        (ClearRecent(Span::Hour), true),
    ] {
        let dir = Dir::new();
        let names = ["learn.log.unreadable", "learn.log.unreadable.1", "learn.log.unreadable.x", "pinyin.user"];
        names.iter().for_each(|n| fs::write(dir.path().join(n), "x").unwrap());
        run(&Files::default(), With::dir(&dir), |w| {
            learn_ni(w);
            assert!(matches!(w.learning(PINYIN, &op), LearningResult::Cleared(_)));
        });
        assert_eq!(names.map(|n| dir.path().join(n).exists()), [false, false, true, older_left], "{op:?}");
    }
}

#[test]
fn a_copy_kept_aside_that_a_killed_clear_left_renamed_is_gone_at_the_next_start() {
    let dir = Dir::new();
    let names = [
        "learn.log.unreadable.cleared",
        "learn.log.unreadable.1.cleared",
        "learn.log.unreadable.x.cleared",
        // the copies alone may be a clear of ten minutes, which takes no older build's file
        "pinyin.user",
    ];
    names.iter().for_each(|n| fs::write(dir.path().join(n), "x").unwrap());
    run(&Files::default(), With::dir(&dir), learn_ni);
    assert_eq!(names.map(|n| dir.path().join(n).exists()), [false, false, true, true]);
}

#[test]
fn an_older_builds_files_go_with_a_clear_a_tables_log_only_once_read() {
    let older = Dir::new();
    let legacy: Vec<_> = ["user.dict", "user.history"].map(|n| (older.path().join(n), older.files().file(n))).into();
    // what is left of wubi.user, its marks and the pinyin ones after each clear
    for (read, op, table_left) in [
        (false, LearningOp::ClearLearned(true), false),
        (false, LearningOp::ClearRecent(Span::Today), true),
        (true, LearningOp::ClearRecent(Span::Today), false),
    ] {
        let dir = Dir::new();
        let names = ["wubi.user", "cangjie.user", "pinyin.user"];
        names.iter().for_each(|n| fs::write(dir.path().join(n), "x").unwrap());
        legacy.iter().for_each(|(path, _)| fs::write(path, "x").unwrap());
        if read {
            fs::write(dir.path().join("learn.table-logs-read"), "").unwrap();
        }
        let start = Start { legacy_files: legacy.iter().map(|l| l.1.clone()).collect(), ..Start::default() };
        run(&Files::default(), With { start, ..With::dir(&dir) }, |w| {
            assert!(matches!(w.learning(PINYIN, &op), LearningResult::Cleared(_)));
        });
        let left = names.map(|n| dir.path().join(n).exists());
        assert_eq!(left, [table_left, table_left, false], "read {read}, {op:?}");
        assert!(legacy.iter().all(|(path, _)| !path.exists()), "{op:?}");
        let names = fs::read_dir(dir.path()).unwrap().map(|f| f.unwrap().file_name().to_string_lossy().into_owned());
        let renamed: Vec<String> = names.filter(|n| n.ends_with(".cleared")).collect();
        assert!(renamed.is_empty(), "{renamed:?}");
    }
}

// @Uat("WD-25")
#[test]
fn a_clear_of_everything_empties_the_lists_of_the_lines_this_build_does_not_read() {
    let dir = Dir::new();
    let lists = [
        ("words.added", "拟好 ni'hao\n幽默 you'mo 2 later\n"),
        ("words.blocked", "你好 ni'hao 1.5 later\n"),
        ("words.en.blocked", "the\n!later form\n"),
    ];
    lists.iter().for_each(|(n, text)| fs::write(dir.path().join(n), text).unwrap());
    run(&Files::default(), With::dir(&dir), |w| {
        learn_ni(w);
        w.learning(PINYIN, &LearningOp::ClearLearned(true));
    });
    for (name, _) in lists {
        assert_eq!(fs::read_to_string(dir.path().join(name)).unwrap(), "", "{name}");
    }
}

#[test]
fn the_clears_forget_what_was_learned_and_all_of_them_the_lists_too() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        learn_ni(w);
        w.engines.add_word("拟好", "ni hao");
        w.engines.block_word("好", "hao");
        assert!(matches!(w.learning(PINYIN, &LearningOp::ClearRecent(Span::Hour)), LearningResult::Cleared(_)));
        assert_eq!(w.offered(PINYIN, "ni")[0], "你");
        assert!(record(&dir).stats().is_empty());
        learn_ni(w);
        w.learning(PINYIN, &LearningOp::ClearLearned(false));
        assert!(record(&dir).stats().is_empty());
        assert_eq!((w.overview().added, w.overview().blocked), (1, 1));
        w.learning(PINYIN, &LearningOp::ClearLearned(true));
        let o = w.overview();
        assert_eq!([o.mine, o.added, o.pinned, o.blocked, o.no_predict], [0; 5]);
        assert!(o.habits);
    });
}

#[test]
fn a_clear_leaves_one_fresh_backup_with_none_of_what_it_cleared() {
    let (dir, install) = (Dir::new(), Dir::new());
    let start = Start { install_file: Some(install.files().file("learn.install")), ..Start::default() };
    run(&Files::default(), With { start, ..With::dir(&dir) }, |w| {
        w.backup(BackupOp::SetAuto(true));
        // one is made every seven typing days
        for _ in 0..8 {
            learn_ni(w);
            w.pass(DAY);
        }
        assert_eq!(w.backup(BackupOp::Kept).backups.len(), 2);
        w.learning(PINYIN, &LearningOp::ClearLearned(false));
        let kept = w.backup(BackupOp::Kept).backups;
        assert_eq!(kept.len(), 1);
        assert!(w.backup(BackupOp::RestoreKept(kept[0].name.clone())).ok);
        assert!(record(&dir).stats().is_empty());
    });
}

#[test]
fn with_habits_off_it_types_as_installed_but_for_the_blocks_and_learns_nothing() {
    let dir = Dir::new();
    let log = dir.path().join("learn.log");
    run(&Files::default(), With::dir(&dir), |w| {
        learn_ni(w);
        w.engines.add_word("拟好", "ni hao");
        w.engines.block_word("好", "hao");
        assert_eq!(w.offered(PINYIN, "ni")[0], "拟");
        w.afresh(PINYIN);
        let logged = fs::metadata(&log).unwrap().len();
        w.learning(PINYIN, &LearningOp::UseHabits(false));
        assert!(!w.engines.use_habits());
        assert_eq!(w.typed(PINYIN, "ni")[0], "你");
        let at = w.at(PINYIN, "拟");
        w.pick(PINYIN, at);
        w.afresh(PINYIN);
        assert!(!w.offered(PINYIN, "nihao").contains(&"拟好".to_string()));
        assert!(!w.offered(PINYIN, "hao").contains(&"好".to_string()));
        w.keys(ENGLISH, "the ");
        w.reset(ENGLISH);
        assert_eq!(fs::metadata(&log).unwrap().len(), logged);
        w.learning(PINYIN, &LearningOp::UseHabits(true));
        assert_eq!(w.offered(PINYIN, "ni")[0], "拟");
    });
}

#[test]
fn with_habits_off_a_table_offers_none_of_the_users_words() {
    let dir = Dir::new();
    let word = "好你".to_string();
    run(&Files::default(), With::dir(&dir), |w| {
        assert!(w.engines.add_word("好你", "hao ni"));
        assert!(w.offered(WUBI, "vbwq").contains(&word));
        w.learning(WUBI, &LearningOp::UseHabits(false));
        assert!(!w.offered(WUBI, "vbwq").contains(&word));
    });
}

#[test]
fn words_removed_together_come_back_together() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.engines.add_word("泥好", "ni hao");
        w.learning(PINYIN, &LearningOp::VoiceAlways { text: u16s("泥好"), on: true });
        w.engines.block_word("好", "hao");
        let both: Vec<UserWord> =
            [UserWordKind::Added, UserWordKind::Blocked].map(|k| w.engines.user_words(k)).concat();
        let token = done(w.engines.apply(None, &LearningOp::RemoveWords(both.clone())));
        assert!(w.words(UserWordKind::Added).is_empty() && w.words(UserWordKind::Blocked).is_empty());
        assert!(!w.offered(PINYIN, "nihao").contains(&"泥好".to_string()));
        w.undo(PINYIN, token);
        let back = [UserWordKind::Added, UserWordKind::Blocked].map(|k| w.engines.user_words(k)).concat();
        assert_eq!(back, both);
        assert!(w.offered(PINYIN, "nihao").contains(&"泥好".to_string()));
    });
}

// the record no longer ends in the removal: it comes back beside what is there now, and not over a clear
#[test]
fn a_removal_is_undone_though_something_was_learned_since() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.engines.add_word("泥好", "ni hao");
        w.picked(PINYIN, "nihao", "泥好");
        let before = w.engines.user_words(UserWordKind::Added);
        let token = done(w.engines.apply(None, &LearningOp::RemoveWords(before.clone())));
        w.picked(PINYIN, "ni", "拟");
        assert_eq!(w.engines.apply(None, &LearningOp::Undo(token)), LearningResult::Done(0));
        assert_eq!(w.engines.user_words(UserWordKind::Added), before);
        assert_eq!(w.engines.apply(None, &LearningOp::Undo(token)), LearningResult::Unavailable, "once");
    });
}

// @Uat("WD-126")
#[test]
fn a_removal_is_not_held_once_its_undo_is_gone_or_the_callers() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        for text in ["泥好", "拟好"] {
            w.engines.add_word(text, "ni hao");
        }
        let words = w.engines.user_words(UserWordKind::Added);
        let token = done(w.engines.apply(None, &LearningOp::RemoveWords(words[..1].to_vec())));
        done(w.engines.apply(None, &LearningOp::UndoGone(token - 1)));
        w.undo(PINYIN, token);
        let token = done(w.engines.apply(None, &LearningOp::RemoveWords(words[..1].to_vec())));
        done(w.engines.apply(None, &LearningOp::UndoGone(token)));
        assert_eq!(w.engines.apply(None, &LearningOp::Undo(token)), LearningResult::Unavailable);
        let removal = w.engines.remove_kept(&words[1..]).unwrap();
        // its own token, the next, takes nothing back: the caller alone has it
        assert_eq!(w.engines.apply(None, &LearningOp::Undo(token + 1)), LearningResult::Unavailable);
        assert!(w.words(UserWordKind::Added).is_empty());
        assert_eq!(w.engines.put_back(&removal), TakenBack::Done);
        assert_eq!(w.words(UserWordKind::Added), ["拟好"]);
    });
}

// @Uat("WD-126")
#[test]
fn an_unblock_whose_undo_the_disk_refuses_leaves_a_pin_put_on_since() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.engines.block_word("拟", "ni");
        let blocked = w.engines.user_words(UserWordKind::Blocked);
        let removal = w.engines.remove_kept(&blocked).unwrap();
        w.keys(PINYIN, "ni");
        w.press(PINYIN, CandidateAct::Pin, "拟");
        w.reset(PINYIN);
        let full = dir.path().join("words.blocked.new");
        fs::create_dir_all(full.join("x")).unwrap();
        assert_eq!(w.engines.put_back(&removal), TakenBack::Failed);
        assert_eq!((w.listed(Listed::Pins).len(), w.offered(PINYIN, "ni")[0].as_str()), (1, "拟"));
        fs::remove_dir_all(&full).unwrap();
        assert_eq!(w.engines.put_back(&removal), TakenBack::Done);
        assert_eq!((w.listed(Listed::Pins).len(), w.engines.user_words(UserWordKind::Blocked)), (0, blocked));
    });
}

// @Uat("WD-127")
#[test]
fn a_word_edited_to_itself_is_left_as_it_was() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.engines.add_word("泥好", "ni hao");
        w.picked(PINYIN, "nihao", "泥好");
        let was = w.engines.user_words(UserWordKind::Added);
        let edit = LearningOp::EditWord { word: was[0].clone(), text: u16s("泥好"), pinyin: u16s("ni'hao") };
        done(w.engines.apply(None, &edit));
        assert_eq!(w.engines.user_words(UserWordKind::Added), was);
    });
}

#[test]
fn a_word_added_says_when_it_was_last_used() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        w.engines.add_word("拟好", "ni hao");
        assert_eq!(w.engines.user_words(UserWordKind::Added)[0].last_used, UserWord::NEVER);
        w.picked(PINYIN, "nihao", "拟好");
        assert_ne!(w.engines.user_words(UserWordKind::Added)[0].last_used, UserWord::NEVER);
    });
}

#[test]
fn with_no_user_directory_it_learns_in_memory_and_clears_whole() {
    run(&Files::default(), With::default(), |w| {
        learn_ni(w);
        assert_eq!(w.offered(PINYIN, "ni")[0], "拟");
        assert_eq!(w.learning(PINYIN, &LearningOp::ClearRecent(Span::Today)), LearningResult::Unavailable);
        assert!(matches!(w.learning(PINYIN, &LearningOp::ClearLearned(true)), LearningResult::Cleared(_)));
        w.afresh(PINYIN);
        assert_eq!(w.offered(PINYIN, "ni")[0], "你");
        assert_eq!(w.learning(PINYIN, &LearningOp::Undo(1)), LearningResult::Unavailable);
        let menu = LearningOp::OnCandidate(on(CandidateAct::Menu, 0, "你"));
        assert_eq!(w.engines.apply(None, &menu), LearningResult::Unavailable);
    });
}

// 莫 then 猴 picked apart make 猴 the first after 莫 and pair them: left after a delete, 莫猴 comes first again
#[test]
fn a_word_learned_and_deleted_round_after_round_no_longer_comes_first() {
    let files = Files::with_words(&[
        ("莫", -4.3, "mo"),
        ("末", -4.4, "mo"),
        ("膜", -4.72, "mo"),
        ("后", -2.87, "hou"),
        ("厚", -4.44, "hou"),
        ("猴", -4.92, "hou"),
        ("膜厚", -5.78, "mo hou"),
    ]);
    let dir = Dir::new();
    run(&files, With::dir(&dir), |w| {
        let before = w.offered(PINYIN, "mohou")[0].clone();
        for round in 1..=5 {
            w.keys(PINYIN, "mohou");
            for text in ["莫", "猴"] {
                let at = w.at(PINYIN, text);
                w.pick(PINYIN, at);
            }
            if round == 1 {
                w.keys(PINYIN, "mohou");
                let at = w.at(PINYIN, "莫猴");
                w.pick(PINYIN, at);
            }
            w.reset(PINYIN);
            let learned: Vec<UserWord> = w.engines.user_words(UserWordKind::Learned);
            let learned: Vec<UserWord> = learned.into_iter().filter(|l| lossy(&l.text) == "莫猴").collect();
            // once deleted, not learned back
            assert_eq!(learned.len(), usize::from(round == 1), "round {round}");
            w.engines.remove_words(&learned);
            assert_eq!(w.offered(PINYIN, "mohou")[0], before, "round {round}");
        }
    });
}

#[test]
fn a_press_for_a_keyboard_never_made_is_not_sent_nor_makes_it() {
    run(&Files::default(), With::default(), |w| {
        w.loaded();
        assert!(!w.engines.press_shown(WUBI, event::UNPIN, 0));
        assert!(w.loaded().is_empty());
    });
}

#[test]
fn a_commit_is_recorded_under_its_keys_and_after_the_text_before() {
    let dir = Dir::new();
    run(&Files::default(), With::dir(&dir), |w| {
        for _ in 0..2 {
            w.context(PINYIN, "拟");
            assert_eq!(w.commit(PINYIN, "ni"), "你");
        }
    });
    let state = record(&dir);
    let keys: HashSet<(Code, String)> = state.stats().keys().map(|k| (k.code.clone(), lossy(&k.text))).collect();
    assert_eq!(keys, HashSet::from([(code(kinds::FULL, "ni"), "你".to_string())]));
    assert_eq!(state.pairs.keys().filter(|p| lossy(&p.prev) == "拟" && lossy(&p.next) == "你").count(), 1);
}

// a long press's acts too, which the host sends with learning on
#[test]
fn nothing_is_learned_in_a_sensitive_field() {
    let (dir, install) = (Dir::new(), Dir::new());
    // the install claims the record once
    let start = || Start { install_file: Some(install.files().file("learn.install")), ..Start::default() };
    run(&Files::default(), With { start: start(), ..With::dir(&dir) }, |w| w.picked(PINYIN, "ni", "拟"));
    let before = fs::read(dir.path().join(FILE)).unwrap();
    run(&Files::default(), With { start: start(), ..With::dir(&dir) }, |w| {
        let quiet = |w: &mut World<'_, '_>, im: &str, e: i32, arg: i32| w.engines.on_event(im, e, arg, false, None);
        let keys = |w: &mut World<'_, '_>, im: &str, keys: &str| {
            keys.chars().for_each(|c| drop(quiet(w, im, event::CHAR, c as i32)));
        };
        let start = |w: &mut World<'_, '_>, im: &str| {
            w.engines.context(im, &Context { started: true, ..Context::of(Vec::new()) }, false);
        };
        start(w, PINYIN);
        keys(w, PINYIN, "ni ni");
        quiet(w, PINYIN, event::PICK, 1);
        keys(w, PINYIN, "haoni");
        quiet(w, PINYIN, event::BACKSPACE, 0);
        keys(w, PINYIN, " ni");
        for (act, index) in
            [(CandidateAct::Pin, 1), (CandidateAct::Delete, 0), (CandidateAct::NoPredict, 0), (CandidateAct::Block, 1)]
        {
            let text = w.all(PINYIN)[index].clone();
            let done = w.learning(PINYIN, &LearningOp::OnCandidate(on(act, index as i32, &text)));
            assert!(!matches!(done, LearningResult::Done(_)), "{act:?}");
        }
        keys(w, PINYIN, " ");
        for (im, typed) in [(T9, "64"), (SHUANGPIN, "ni"), (WUBI, "wqiy"), (ENGLISH, "the")] {
            start(w, im);
            keys(w, im, typed);
            assert!(!quiet(w, im, event::PICK, 0).commit.is_empty(), "{im}");
        }
        assert!(w.words(UserWordKind::Blocked).is_empty());
    });
    let after = fs::read(dir.path().join(FILE)).unwrap();
    assert_eq!(replay(&after).snapshot(0), replay(&before).snapshot(0));
}

// before 0.6.3 a pin was filed with the tone typed; those are read no more, and taken off alone
#[test]
fn an_old_toned_zhuyin_pin_is_listed_beside_its_word_pinned_again_and_taken_off() {
    let dir = Dir::new();
    let ni: Vec<u16> = "ㄋㄧ".encode_utf16().map(|c| ZhuyinKeys::symbol_code(c).unwrap()).collect();
    let again = Code::new(u16s(kinds::ZHUYIN_DACHEN), ni.clone());
    let old = Code::new(u16s(kinds::ZHUYIN_DACHEN), [ni, vec![ZhuyinKeys::tone_code(3)]].concat());
    run(&Files::default(), With::dir(&dir), |w| {
        let log = w.engines.learner().borrow_mut().log();
        for code in [&old, &again] {
            log.lock().unwrap().pin(code, &u16s("拟"), &u16s("ni"), true);
        }
    });
    run(&Files::default(), With::dir(&dir), |w| {
        let (toned, plain): (Vec<_>, Vec<_>) =
            w.listed(Listed::Pins).into_iter().partition(|p| p.code.as_ref() == Some(&old));
        assert_eq!((toned.len(), plain.len()), (1, 1));
        assert_eq!(plain[0].code.as_ref(), Some(&again));
        w.learning(PINYIN, &LearningOp::RemoveItems(toned));
        assert_eq!(record(&dir).pins.keys().collect::<Vec<_>>(), [&again]);
    });
}

#[test]
fn a_blocked_word_added_by_hand_is_blocked_no_more() {
    run(&Files::default(), With::default(), |w| {
        let word = "拟好".to_string();
        assert!(w.engines.block_word(&word, "ni hao"));
        assert!(!w.offered(PINYIN, "nihao").contains(&word));
        assert!(w.engines.add_word(&word, "ni hao"));
        assert!(w.offered(PINYIN, "nihao").contains(&word));
        assert!(w.words(UserWordKind::Blocked).is_empty());
    });
}

#[test]
fn a_word_of_two_readings_blocked_and_added_again_by_a_list_is_blocked_at_neither() {
    run(&Files::default(), With::default(), |w| {
        for reading in ["ni hao", "ni hao'"] {
            w.engines.block_word("拟好", reading.trim_end_matches('\''));
        }
        assert!(w.engines.block_word("拟好", "ni he"));
        let lines = ["# youmo-words 1", "拟好 ni'hao"].map(str::to_string);
        w.engines.import_words(&lines, "");
        assert!(w.words(UserWordKind::Blocked).is_empty(), "{:?}", w.words(UserWordKind::Blocked));
    });
}

// what a key alone stands for is the model's, not the words typed in full
#[test]
fn an_initial_keeps_the_models_order_whatever_words_were_typed_in_full() {
    let files =
        Files::with_words(&[("你", -2.2, "ni"), ("拟", -2.4, "ni"), ("好", -2.5, "hao"), ("拟好", -2.6, "ni hao")]);
    run(&files, With::default(), |w| {
        let first = |w: &mut World<'_, '_>| w.offered(PINYIN, "n")[..2].to_vec();
        assert_eq!(first(w), ["你", "拟"]);
        (0..20).for_each(|_| w.picked(PINYIN, "nihao", "拟好"));
        assert_eq!(first(w), ["你", "拟"]);
        assert!(w.engines.add_word("号", "hao"));
        assert_eq!(first(w), ["你", "拟"]);
    });
}
