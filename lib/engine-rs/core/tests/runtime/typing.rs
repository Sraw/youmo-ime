// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What is typed, picked, kept and read again through the engines.

use crate::small::*;
use std::cell::RefCell;
use std::rc::Rc;
use youmo_engine::learn::control::learning_op::{CandidateAct, LearningResult, NO_UNDO};
use youmo_engine::learn::record::{Code, kinds};
use youmo_engine::learn::{LearnRecord, log};
use youmo_engine::phrase::{CommonWords, CustomPhrases};
use youmo_engine::pinyin::{Fuzzy, Near, NineKeyLetters, Touch, ZhuyinKeys};
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::{ENGLISH, SHUANGPIN, SHUANGPIN_KEYS18, T9, ZHUYIN};
use youmo_engine::runtime::keyboard::{event, pinyin_nine_key, syllable_key};
use youmo_engine::runtime::lexicon::{Additions, Save};
use youmo_engine::runtime::settings::{EngineSettings, ModelLevel, TableSettings};
use youmo_engine::runtime::{Engines, UserWordKind};
use youmo_engine::session::{Action, Offer};
use youmo_engine::text::u16s;

const NI: [&str; 2] = ["你", "拟"];

/// 拟 picked till it leads ni's.
fn pick_until_first(e: &mut Engines<'_>) {
    for _ in 0..10 {
        if e.afresh(PINYIN, "ni")[0] == "拟" {
            break;
        }
        e.pick(PINYIN, "拟");
    }
    assert_eq!(e.afresh(PINYIN, "ni")[0], "拟");
    e.reset(PINYIN);
}

// a host's log of what to type again ends at a pick
#[test]
fn a_key_that_picks_says_so_and_one_that_types_does_not() {
    World::new().run(|e| {
        for (event, key, picked) in [(event::CHAR, ' ', "你"), (event::CHAR, '2', "拟"), (event::KEYPAD, '1', "你")]
        {
            e.reset(PINYIN);
            assert!(!e.keys(PINYIN, "ni").picked);
            let s = e.press(PINYIN, event, key as i32);
            assert_eq!((s.picked, text(&s.commit).as_str()), (true, picked), "{key}");
        }
        e.reset(PINYIN);
        assert!(!e.press(PINYIN, event::CHAR, '1' as i32).picked, "nothing typed: the app's digit");
        e.reset(PINYIN);
        let typed = e.codes(PINYIN, &['6', '4'].map(|c| pinyin_nine_key(c as u16)));
        assert!(!typed.syllables.is_empty() && !typed.picked);
        assert!(
            e.press(PINYIN, event::CHAR, syllable_key(0, typed.syllables_id) as i32).picked,
            "a syllable off the bar"
        );
    });
}

#[test]
fn english_words_learned_added_and_forgotten_are_so_at_the_next_start() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    let listed = |e: &mut Engines<'_>| -> Vec<(String, bool, f32)> {
        e.english_words().iter().map(|w| (text(&w.text), w.never_corrected, w.count)).collect()
    };
    w.run(|e| {
        e.reset(ENGLISH);
        e.keys(ENGLISH, "the");
        assert_eq!(text(&e.keys(ENGLISH, " ").commit), "the ");
        assert!(e.add_english_word(&u16s("Youmo")));
        assert!(!e.add_english_word(&u16s("you mo")) && !e.add_english_word(&u16s("'em")));
        assert_eq!(listed(e), [("Youmo".into(), true, 2.0), ("the".into(), false, 1.0)]);
        assert!(e.afresh(ENGLISH, "you").contains(&"Youmo".to_string()));
    });
    w.run(|e| {
        assert!(e.afresh(ENGLISH, "you").contains(&"Youmo".to_string()));
        e.forget_english_words(&[u16s("Youmo")]);
    });
    w.run(|e| assert_eq!(listed(e), [("the".into(), false, 1.0)]));
}

#[test]
fn the_candidates_past_those_shown_are_asked_for_and_picked_by_their_place() {
    let mut w = World::new();
    w.settings.page_size = 3;
    w.run(|e| {
        assert!(e.candidates(PINYIN, 0, 5).is_empty());
        e.reset(WUBI);
        e.keys(WUBI, "va");
        let page = e.press(WUBI, event::PAGE_DOWN, 0);
        assert_eq!(page.first, 3);
        let asked: Vec<_> = e.candidates(WUBI, page.first, 3).into_iter().map(|c| c.text).collect();
        assert_eq!(page.candidates, asked);
        assert_eq!(text(&e.press(WUBI, event::PICK, page.first + 1).commit), "五");
    });
}

#[test]
fn each_input_method_keeps_its_own_input() {
    World::new().run(|e| {
        e.keys(PINYIN, "ni");
        e.keys(WUBI, "vb");
        assert_eq!(text(&e.keys(PINYIN, "h").preedit), "ni h");
    });
}

#[test]
fn what_is_picked_leads_at_the_next_start_but_not_where_the_app_says_not_to_learn() {
    let (kept, not) = (Disk::new(), Disk::new());
    World::new().on(kept.files()).run(pick_until_first);
    World::new().on(kept.files()).run(|e| assert_eq!(e.afresh(PINYIN, "ni")[0], "拟"));
    World::new().on(not.files()).run(|e| {
        for _ in 0..10 {
            e.afresh(PINYIN, "ni");
            e.on_event(PINYIN, event::PICK, 1, false, None);
        }
        assert_eq!(e.afresh(PINYIN, "ni"), NI);
    });
    let commits = if not.files().file(log::FILE).exists() { not.records() } else { Vec::new() };
    assert!(!commits.iter().any(|r| matches!(r, LearnRecord::Commit(_))), "{commits:?}");
}

#[test]
fn what_the_user_added_is_read_anew_on_reload_what_was_learned_kept() {
    for disk in [None, Some(Disk::new())] {
        let mut w = World::new();
        w.files = disk.as_ref().map(Disk::files);
        let phrases = Additions { phrases: "ni,1=呢\n".into(), ..w.dictionary("a", &["泥 ni 0", "nonsense"]) };
        let only = w.dictionary("b", &["泥 ni 0"]);
        let other = w.dictionary("c", &["尼 ni 0"]);
        w.additions = Some(phrases);
        w.run(|e| {
            assert_eq!(e.afresh(PINYIN, "ni"), ["呢", "你", "拟", "泥"]);
            e.reload(only.clone());
            assert!(e.candidates(PINYIN, 0, 1).is_empty(), "what was typed is dropped");
            assert_eq!(e.afresh(PINYIN, "ni"), ["你", "拟", "泥"]);
            e.reload(Additions::default());
            assert_eq!(e.afresh(PINYIN, "ni"), NI);
            e.reload(only.clone());
            pick_until_first(e);
            e.reload(other.clone());
            assert_eq!(e.afresh(PINYIN, "ni"), ["拟", "你", "尼"], "kept on disk: {}", disk.is_some());
        });
    }
}

// the words listed into the user's model, not added one by one: 五笔, loaded still, codes them all again
#[test]
fn a_dictionary_changed_is_coded_in_the_tables_in_use() {
    let mut w = World::new();
    w.put_table("wbx.data", wubi(&[("wqiy", "你"), ("vbg", "好")]));
    let (one, two) = (w.dictionary("a", &["你好 ni'hao 0"]), w.dictionary("b", &["你好 ni'hao 0", "好你 hao'ni 0"]));
    w.additions = Some(one);
    w.run(|e| {
        assert_eq!(e.afresh(WUBI, "wqv"), ["你好"]);
        e.reload(two);
        assert_eq!(e.afresh(WUBI, "vbw"), ["好你"]);
    });
}

#[test]
fn a_word_added_after_a_table_coded_the_listed_ones_is_offered_there_once() {
    let mut w = World::new();
    w.additions = Some(w.dictionary("d", &["你好 ni'hao 0"]));
    w.run(|e| {
        // a code's one candidate commits itself
        assert_eq!(text(&e.keys(WUBI, "wqvb").commit), "你好");
        assert!(e.add_word("好你", "hao ni"));
        assert_eq!(text(&e.keys(WUBI, "vbwq").commit), "好你");
        assert!(e.add_word("你好", "li hao"), "listed before in another reading");
        assert_eq!(text(&e.keys(WUBI, "wqvb").commit), "你好");
    });
}

#[test]
fn a_pick_in_one_pinyin_leaves_anothers_short_input_and_is_forgotten_in_both() {
    let words = "你拟泥尼逆腻昵倪妮霓".chars().enumerate();
    let data = words.fold(Pinyin::new(), |d, (i, c)| d.word(&c.to_string(), -2.0 - i as f32 * 0.4, "ni"));
    let mut w = World::of(data);
    w.settings.model_level = ModelLevel::Low;
    w.run(|e| {
        let fresh = e.afresh(SHUANGPIN, "n");
        e.afresh(PINYIN, "ni");
        e.pick(PINYIN, "昵");
        assert_eq!(e.afresh(SHUANGPIN, "n"), fresh);
        e.afresh(PINYIN, "ni");
        let at = e.at(PINYIN, "昵");
        e.press(PINYIN, event::FORGET, at);
        let forgotten = ["你", "拟", "泥", "尼", "逆", "腻", "昵"];
        for im in [PINYIN, SHUANGPIN] {
            e.reset(im);
            assert_eq!(listed(&e.keys(im, "n")), forgotten, "{im}");
        }
    });
}

#[test]
fn a_candidate_pinned_is_so_under_its_own_code_the_phrases_untouched() {
    let saved: Rc<RefCell<usize>> = Rc::default();
    let count = saved.clone();
    let save: Save<CustomPhrases> = Rc::new(move |_| {
        *count.borrow_mut() += 1;
        Ok(())
    });
    let mut w = World::new();
    w.additions = Some(Additions { save_phrases: Some(save), ..Additions::default() });
    w.run(|e| {
        assert!(Offer::ALL.iter().all(|&o| !e.offered(PINYIN, 0, o)), "nothing typed");
        e.reset(PINYIN);
        assert!(e.keys(PINYIN, "ni").actionable);
        let offered: Vec<Offer> = Offer::ALL.into_iter().filter(|&o| e.offered(PINYIN, 1, o)).collect();
        assert_eq!(offered, [Offer::Pin, Offer::Block, Offer::Demote]);
        assert_eq!(listed(&e.press(PINYIN, event::PIN, 1)), ["拟", "你"]);
        // n is read alone for typed words only, which the pinned one is and 你 is not
        assert_eq!(e.afresh(SHUANGPIN, "ni"), ["你", "拟", "拟i"]);
        e.afresh(PINYIN, "ni");
        assert!(e.offered(PINYIN, 0, Offer::Unpin));
        assert_eq!(listed(&e.press(PINYIN, event::UNPIN, 0)), NI);
    });
    assert_eq!((*saved.borrow(), w.told().len()), (0, 0));
}

// @Uat("WD-42")
#[test]
fn common_words_lead_their_word_in_pinyin_and_are_off_with_the_habits() {
    let saved: Rc<RefCell<Vec<String>>> = Rc::default();
    let into = saved.clone();
    let save: Save<CommonWords> = Rc::new(move |c| {
        into.borrow_mut().push(c.format());
        Ok(())
    });
    let of = |file: &str| Additions {
        common_words: file.into(),
        save_common_words: Some(save.clone()),
        ..Additions::default()
    };
    let mut w = World::new();
    w.additions = Some(of("# youmo-common-words 1\n你[ni]\t泥\n"));
    w.run(|e| {
        for im in [PINYIN, SHUANGPIN] {
            assert_eq!(e.afresh(im, "ni")[0], "泥", "{im}");
            e.reset(im);
        }
        // zhuyin's keys are no pinyin the user knows the words by
        let ni: String = ['ㄋ', 'ㄧ']
            .iter()
            .map(|&c| char::from_u32(ZhuyinKeys::symbol_code(c as u16).unwrap().into()).unwrap())
            .collect();
        let zhuyin = e.afresh(ZHUYIN, &ni);
        assert!(zhuyin.contains(&"你".to_string()) && !zhuyin.contains(&"泥".to_string()), "{zhuyin:?}");
        e.reset(ZHUYIN);
        e.set_use_habits(false);
        assert_eq!(e.afresh(PINYIN, "ni"), NI);
        e.reset(PINYIN);
        e.set_use_habits(true);
        e.afresh(PINYIN, "ni");
        assert!(e.offered(PINYIN, 0, Offer::DeleteCommonWord) && !e.offered(PINYIN, 0, Offer::Pin));
        assert_eq!(listed(&e.press(PINYIN, event::UNPIN, 0)), NI);
        assert_eq!(*saved.borrow(), ["# youmo-common-words 1\n"]);
        assert!(!e.afresh(SHUANGPIN, "ni").contains(&"泥".to_string()), "one file for all");
        e.reset(SHUANGPIN);
        e.reload(of("你[ni]\t妮\n"));
        assert_eq!(e.afresh(PINYIN, "ni")[0], "妮");
    });
}

#[test]
fn a_phrase_of_the_pins_text_is_shown_once() {
    let disk = Disk::new();
    disk.earlier(|l| l.pin(&Code::new(u16s(kinds::FULL), u16s("nh")), &u16s("你好"), &[], true));
    let mut w = World::new().on(disk.files());
    w.additions = Some(Additions { phrases: "nh,1=你会\nnh,2=你好\n".into(), ..Additions::default() });
    let shown = w.run(|e| e.afresh(PINYIN, "nh"));
    assert_eq!((shown[0].as_str(), shown.iter().filter(|t| *t == "你好").count()), ("你好", 1), "{shown:?}");
}

#[test]
fn a_record_that_does_not_open_is_told_of_once_and_leaves_pinyin_working() {
    let disk = Disk::new();
    std::fs::create_dir(disk.dir.join(log::FILE)).unwrap();
    let w = World::new().on(disk.files());
    w.run(|e| {
        assert_eq!(e.afresh(PINYIN, "ni"), NI);
        let told = w.told().len();
        assert!(told > 0);
        assert_eq!(e.pick(PINYIN, "拟"), "拟");
        e.afresh(PINYIN, "ni");
        assert_eq!(w.told().len(), told);
    });
}

#[test]
fn what_a_table_learned_outlives_the_switch_0_7_3_had_and_a_start() {
    let by_use = |on: bool| EngineSettings {
        page_size: 3,
        ..wubi_settings(TableSettings { order_by_use: Some(on), ..TableSettings::default() })
    };
    let last = |e: &mut Engines<'_>, on: bool| {
        e.set_settings(by_use(on));
        let shown = e.afresh(WUBI, "kkkk");
        e.reset(WUBI);
        shown
    };
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        e.set_settings(by_use(false));
        e.afresh(WUBI, "va");
        assert!(e.offered(WUBI, 1, Offer::Pin));
        assert_eq!(listed(&e.press(WUBI, event::PIN, 1))[..3], ["二", "一", "三"]);
        for _ in 0..2 {
            e.afresh(WUBI, "kkkk");
            e.pick(WUBI, "员");
        }
        assert_eq!(last(e, false), ["员", "叫"]);
        e.afresh(WUBI, "kkkk");
        assert!(e.offered(WUBI, 0, Offer::Forget), "what was learned can be forgotten");
    });
    w.run(|e| {
        assert_eq!(last(e, true), ["员", "叫"]);
        e.afresh(WUBI, "kkkk");
        assert!(e.offered(WUBI, 0, Offer::Forget));
        assert_eq!(e.afresh(WUBI, "va")[0], "二");
        assert!(e.offered(WUBI, 0, Offer::Unpin));
    });
}

// each key 36 by 52, tapped at the side of the one to its left
fn toward(left: u16) -> Touch {
    Touch {
        dx: -0.45,
        dy: 0.0,
        width_dp: 36.0,
        height_dp: 52.0,
        near: vec![Near { char: left, nx: -1.0, ny: 0.0, nw: 1.0, nh: 1.0, stacked: false }],
    }
}

// 小鹤's [JK] tapped toward [GH] then [XC], 大千's ㄒ toward ㄏ then ㄠ: hao
#[test]
fn slips_are_read_as_meant_unless_they_are_off_on_the_grouped_and_zhuyin_keys_too() {
    let g18 = NineKeyLetters::g18();
    let symbol = |c: char| ZhuyinKeys::symbol_code(c as u16).unwrap();
    let rows = [
        (PINYIN, 'p' as u16, None),
        (SHUANGPIN_KEYS18, g18.key('c' as u16), Some((g18.key('j' as u16), g18.key('h' as u16)))),
        (ZHUYIN, symbol('ㄠ'), Some((symbol('ㄒ'), symbol('ㄏ')))),
    ];
    for typos in [true, false] {
        let mut w = World::new();
        w.settings = EngineSettings { typos, shuangpin: "Xiaohe".into(), ..EngineSettings::default() };
        w.run(|e| {
            for (im, last, slip) in &rows {
                e.reset(im);
                if let Some((key, meant)) = slip {
                    let touch = Some(toward(*meant));
                    let tap = Action::Key { char: *key, glided: false, at: 0.0, touch, caps_lock: false };
                    e.sent(im, *key as i32, &tap);
                } else {
                    e.keys(im, "ha");
                }
                e.press(im, event::CHAR, *last as i32);
                assert_eq!(e.listed(im).contains(&"好".to_string()), typos, "{im}");
            }
        });
    }
}

#[test]
fn settings_shape_what_is_typed_after_them_and_setting_them_again_changes_nothing() {
    World::new().run(|e| {
        assert_eq!(e.afresh(PINYIN, "li"), ["li"]);
        let set = EngineSettings { page_size: 3, fuzzy: vec![Fuzzy::LN], ..EngineSettings::default() };
        e.set_settings(set.clone());
        assert_eq!(listed(&e.keys(WUBI, "va")), ["一", "二", "三"]);
        assert_eq!(e.afresh(PINYIN, "li"), NI);
        e.set_settings(set);
        assert_eq!(text(&e.keys(PINYIN, " ").commit), "你", "still typed");
    });
}

#[test]
fn a_word_added_and_picked_is_not_typed_once_removed_but_what_was_learned_of_a_known_one_stays() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        assert!(e.add_word("妮浩", "nihao"));
        e.afresh(PINYIN, "nihao");
        assert_eq!(e.pick(PINYIN, "妮浩"), "妮浩");
        e.remove_words(&[user_word("妮浩", "ni hao", UserWordKind::Added)]);
        assert!(e.all_user_words().is_empty());
        assert!(!e.afresh(PINYIN, "nihao").contains(&"妮浩".to_string()));
        assert!(e.add_word("拟", "ni"));
        pick_until_first(e);
        e.remove_words(&[user_word("拟", "ni", UserWordKind::Added)]);
        assert_eq!(e.afresh(PINYIN, "ni")[0], "拟");
    });
    w.run(|e| {
        assert!(e.all_user_words().is_empty());
        assert_eq!(e.afresh(PINYIN, "ni")[0], "拟");
    });
}

#[test]
fn without_the_strokes_data_u_is_pinyins() {
    let mut w = World::new();
    w.blobs.0.remove(files::STROKE_DATA);
    w.run(|e| assert_eq!(text(&e.keys(PINYIN, "u").preedit), "u"));
}

#[test]
fn a_character_found_by_its_strokes_is_read_after_the_text_before_it() {
    let data = Pinyin::new().word("你", -2.0, "ni").word("拟", -3.0, "ni").word("好", -2.5, "hao").with(|b| {
        b.model.ngram(&["你", "好"], -1.0, -2.0).unwrap();
        b.model.ngram(&["好", "拟"], -0.5, 0.0).unwrap();
        b.model.ngram(&["你", "好", "你"], -0.2, 0.0).unwrap();
    });
    let mut w = World::of(data);
    w.settings.model_level = ModelLevel::Low;
    w.run(|e| {
        e.reset(PINYIN);
        e.before(PINYIN, "你");
        e.keys(PINYIN, "uz");
        assert_eq!(text(&e.keys(PINYIN, " ").commit), "好");
        assert_eq!(listed(&e.keys(PINYIN, "ni"))[0], "你");
    });
}

// listed, it has no count to say it is the user's
// @Uat("PY-37")
#[test]
fn a_coarse_word_the_user_adds_comes_on_the_first_page_and_in_predictions() {
    // 性药 is coarse alone
    let rows = [("小穴", "xiao xue", ["小学", "小雪"]), ("性药", "xing yao", ["杏药", "醒药"])];
    let got = rows.map(|(word, reading, others)| {
        let data = Pinyin::new().word(word, -1.0, reading).word(others[0], -3.0, reading);
        let data = data.word(others[1], -3.5, reading).word("好", -2.0, "hao").after("好", word, -0.1);
        let mut w = World::of(data.after("好", others[0], -0.5));
        w.settings =
            EngineSettings { page_size: 2, model_level: ModelLevel::Low, typos: false, ..EngineSettings::default() };
        w.run(|e| {
            let has = |shown: Vec<String>| shown.contains(&word.to_string());
            let shown = |e: &mut Engines<'_>| {
                e.reset(PINYIN);
                let first_page = has(listed(&e.keys(PINYIN, &reading.replace(' ', ""))));
                e.afresh(PINYIN, "hao");
                e.pick(PINYIN, "好");
                (first_page, has(e.listed(PINYIN)))
            };
            let before = shown(e);
            assert!(e.add_word(word, reading));
            (word, before, shown(e))
        })
    });
    assert_eq!(got, rows.map(|(word, ..)| (word, (false, false), (true, true))));
}

// the first held past the page leaves its place to the dictionary's next, not to an import
#[test]
fn an_import_is_not_first_where_a_coarse_first_is_held() {
    let data =
        Pinyin::new().word("小穴", -1.0, "xiao xue").word("小学", -3.0, "xiao xue").word("小雪", -3.5, "xiao xue");
    let mut w = World::of(data);
    w.settings = EngineSettings { model_level: ModelLevel::Low, typos: false, ..EngineSettings::default() };
    w.run(|e| {
        assert_eq!(e.import_words(&["消雪 xiao'xue".into()], "a.txt").imported, 1);
        assert_eq!(listed(&e.keys(PINYIN, "xiaoxue"))[..3], ["小学", "消雪", "小雪"]);
    });
}

#[test]
fn a_learned_word_removed_is_appended_to_the_record_not_the_record_rewritten() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    w.run(|e| {
        for _ in 0..2 {
            e.reset(PINYIN);
            e.keys(PINYIN, "nihao");
            e.pick(PINYIN, "拟");
            e.press(PINYIN, event::PICK, 0);
        }
        let learned = e.all_user_words();
        assert_eq!(learned.len(), 1);
        let before = disk.record();
        // and one whose pinyin does not read: one word forgotten all the same
        e.remove_words(&[learned[0].clone(), user_word("拟好", "zz", UserWordKind::Learned)]);
        assert!(e.all_user_words().is_empty());
        let after = disk.record();
        assert!(after.len() > before.len() && after.starts_with(&before));
    });
    w.run(|e| assert!(e.all_user_words().is_empty()));
}

#[test]
fn a_word_forgotten_in_any_pinyin_goes_from_the_table_that_remembered_it() {
    let nine: Vec<i32> = "64426".chars().map(|c| pinyin_nine_key(c as u16)).collect();
    let keys = |s: &str| s.chars().map(|c| c as i32).collect::<Vec<_>>();
    for (im, typed) in [(PINYIN, keys("nihao")), (PINYIN, nine), (T9, keys("64426")), (SHUANGPIN, keys("nihk"))] {
        let disk = Disk::new();
        disk.remembered(&[("abcd", "你好")]);
        let w = World::new().on(disk.files()).wubi_shown();
        w.run(|e| {
            e.reset(im);
            e.codes(im, &typed);
            assert_eq!(e.pick(im, "你好"), "你好", "{im}");
            e.reset(im);
            e.codes(im, &typed);
            let at = e.at(im, "你好");
            assert!(e.offered(im, at, Offer::Forget), "{im}");
            e.press(im, event::FORGET, at);
        });
        w.run(|e| {
            assert!(e.afresh(WUBI, "abcd").is_empty(), "{im}");
            assert!(e.afresh(WUBI, "wqvb").iter().all(|t| t != "你好"), "{im}");
            assert!(e.all_user_words().is_empty(), "{im}");
        });
    }
}

#[test]
fn the_nine_keys_start_over_is_theirs_with_nothing_typed_and_pinyins_separator_the_apps() {
    World::new().run(|e| {
        assert!(e.press(T9, event::ESCAPE, 0).handled);
        for im in [PINYIN, SHUANGPIN] {
            assert!(!e.keys(im, "'").handled, "{im}");
            e.keys(im, "ni");
            assert!(e.keys(im, "'").handled, "{im}");
        }
    });
}

#[test]
fn what_a_setting_turned_off_adds_is_not_offered() {
    let on = EngineSettings { symbols: true, ..EngineSettings::default() };
    let year = |shown: &[String]| shown.iter().any(|t| t.contains('年'));
    type Shown<'a> = &'a dyn Fn(&[String]) -> bool;
    let rows: [(&str, &str, Shown<'_>, EngineSettings); 6] = [
        (PINYIN, "ni", &|s| s.contains(&"😀".into()), EngineSettings { emoji: false, ..on.clone() }),
        (PINYIN, "iphone", &|s| s.contains(&"iPhone".into()), EngineSettings { latin_words: false, ..on.clone() }),
        (PINYIN, "jiahao", &|s| s.contains(&"+".into()), EngineSettings { symbols: false, ..on.clone() }),
        (PINYIN, "rq", &year, EngineSettings { built_in_phrases: false, ..on.clone() }),
        (PINYIN, "upingdao", &|s| s.contains(&"渆".into()), EngineSettings { chaizi: false, ..on.clone() }),
        (SHUANGPIN, "Upydk", &|s| s.contains(&"渆".into()), EngineSettings { chaizi: false, ..on.clone() }),
    ];
    let mut w = World::of(pinyin().word("加号", -3.0, "jia hao").word("iPhone", -5.0, "I P H O N E"));
    w.put(files::EMOJI_DATA, "你\t😀\n".into());
    w.put(files::CHAIZI_DATA, "pingdao\t渆\n".into());
    w.run(|e| {
        for (im, keys, adds, off) in rows {
            e.set_settings(on.clone());
            let shown = e.afresh(im, keys);
            assert!(adds(&shown), "{im} {keys}: {shown:?}");
            e.set_settings(off);
            let shown = e.afresh(im, keys);
            assert!(!adds(&shown), "{im} {keys}, off: {shown:?}");
        }
    });
}

#[test]
fn a_space_takes_what_is_predicted_only_by_the_setting() {
    let mut w = World::new();
    w.put_table("wbx.data", wubi(&[("vbg", "好"), ("wqn", "拟")]));
    for on in [false, true] {
        let shown = wubi_settings(TableSettings { auto_select: Some(false), ..TableSettings::default() });
        w.settings = EngineSettings { space_picks_prediction: on, ..shown };
        w.run(|e| {
            for (im, keys) in [(PINYIN, "hao"), (WUBI, "vbg")] {
                e.reset(im);
                e.keys(im, keys);
                let at = e.at(im, "好");
                let s = e.press(im, event::PICK, at);
                assert!(listed(&s).contains(&"拟".into()), "{im}: {:?}", listed(&s));
                assert_eq!(s.space_marks, on, "{im}");
            }
        });
    }
}

#[test]
fn a_phrase_deleted_on_one_keyboard_is_gone_from_the_others_unless_it_is_not_saved() {
    for saves in [true, false] {
        let save: Save<CustomPhrases> =
            Rc::new(move |_| if saves { Ok(()) } else { Err(std::io::Error::other("phrases not saved")) });
        let mut w = World::new();
        w.additions =
            Some(Additions { phrases: "nh,1=你会\n".into(), save_phrases: Some(save), ..Additions::default() });
        w.run(|e| {
            let has = |e: &mut Engines<'_>, im: &str| {
                let found = e.afresh(im, "nh").contains(&"你会".into());
                e.reset(im);
                found
            };
            assert!(has(e, PINYIN) && has(e, SHUANGPIN));
            e.set_use_habits(false);
            assert!(!has(e, PINYIN), "the user's own");
            e.set_use_habits(true);
            assert!(has(e, SHUANGPIN));
            e.afresh(PINYIN, "nh");
            let at = e.at(PINYIN, "你会");
            assert!(e.offered(PINYIN, at, Offer::DeletePhrase));
            assert_eq!(e.act(PINYIN, CandidateAct::Unpin, at, "你会"), LearningResult::Done(NO_UNDO));
            assert_eq!([has(e, PINYIN), has(e, SHUANGPIN)], [!saves; 2], "saved: {saves}");
        });
        assert_eq!(w.told(), if saves { vec![] } else { vec!["phrases not saved"] });
    }
}

#[test]
fn a_word_taken_off_at_one_reading_keeps_what_was_learned_of_it_at_another() {
    World::new().on(Disk::new().files()).run(|e| {
        // 拟 is the dictionary's at ni, 妮浩 the user's at two readings
        assert!(e.add_word("拟", "nin"));
        pick_until_first(e);
        e.remove_words(&[user_word("拟", "nin", UserWordKind::Added)]);
        assert_eq!(e.afresh(PINYIN, "ni")[0], "拟");
        assert!(e.add_word("妮浩", "ni hao") && e.add_word("妮浩", "ni gao"));
        for _ in 0..3 {
            e.afresh(PINYIN, "nihao");
            e.pick(PINYIN, "妮浩");
        }
        assert_eq!(e.afresh(PINYIN, "nihao")[0], "妮浩");
        e.remove_words(&[user_word("妮浩", "ni gao", UserWordKind::Added)]);
        assert_eq!(e.afresh(PINYIN, "nihao")[0], "妮浩");
    });
}

#[test]
fn what_a_setting_turned_off_adds_to_a_tables_word_is_not_offered() {
    let on = EngineSettings { symbols: true, ..World::new().wubi_shown().settings };
    let mut w = World::of(pinyin().word("加号", -3.0, "jia hao"));
    w.put(files::EMOJI_DATA, "你\t😀\n".into());
    w.put_table("wbx.data", wubi(&[("wqiy", "你"), ("lkkg", "加号"), ("jjad", "日期")]));
    w.run(|e| {
        for (keys, word, adds, off) in [
            ("wqiy", "你", "😀", EngineSettings { emoji: false, ..on.clone() }),
            ("lkkg", "加号", "+", EngineSettings { symbols: false, ..on.clone() }),
            ("jjad", "日期", "年", EngineSettings { built_in_phrases: false, ..on.clone() }),
        ] {
            for (settings, offered) in [(on.clone(), true), (off, false)] {
                e.set_settings(settings);
                let mut shown = e.afresh(WUBI, keys);
                e.pick(WUBI, word);
                shown.extend(e.listed(WUBI));
                assert_eq!(shown.iter().any(|t| t.contains(adds)), offered, "{word}: {shown:?}");
            }
        }
    });
}
