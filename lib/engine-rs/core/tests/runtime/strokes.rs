// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画 through the engines, and full pinyin's 笔画查字.

use crate::small::*;
use youmo_engine::handwriting::InkReading;
use youmo_engine::learn::control::learning_op::{
    BlockScope, CandidateAct, LearningOp, LearningResult, Listed, ListedItem, MenuItem, WordKind,
};
use youmo_engine::learn::record::{Code, kinds};
use youmo_engine::runtime::assets::files;
use youmo_engine::runtime::im::STROKE;
use youmo_engine::runtime::keyboard::{AGAIN, INK, STROKE_KEYS, STROKE_ZERO, event, filter_key};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::runtime::{Engines, UserWordKind};
use youmo_engine::session::{Action, Context, Snapshot};
use youmo_engine::stroke::FilterAct;
use youmo_engine::text::u16s;

fn blocked(e: &mut Engines<'_>) -> Vec<ListedItem> {
    match e.apply(None, &LearningOp::ListItems(Listed::TableBlocks)) {
        LearningResult::Listed(items) => items,
        r => panic!("{r:?}"),
    }
}

#[test]
fn a_character_blocked_under_its_strokes_is_shown_again_from_the_settings() {
    let disk = Disk::new();
    let w = World::new().on(disk.files());
    let found = |e: &mut Engines<'_>, keys: &str| e.afresh(PINYIN, keys).contains(&"好".to_string());
    w.run(|e| {
        assert!(found(e, "uzp"));
        let at = e.at(PINYIN, "好");
        let LearningResult::Menu(menu) = e.act(PINYIN, CandidateAct::Menu, at, "好") else { panic!() };
        assert_eq!((menu.items, menu.scope), (vec![MenuItem::Block], BlockScope::UnderCode));
        let LearningResult::Done(undo) = e.act(PINYIN, CandidateAct::Block, at, "好") else { panic!() };
        assert!(!e.listed(PINYIN).contains(&"好".to_string()));
        e.apply(Some(PINYIN), &LearningOp::Undo(undo));
        assert!(found(e, "uzp"));
        let at = e.at(PINYIN, "好");
        e.press(PINYIN, event::BLOCK, at);
        assert_eq!(["uzp", "uzph", "hao"].map(|keys| found(e, keys)), [false, true, true], "under those strokes alone");
    });
    w.run(|e| {
        assert!(!found(e, "uzp"));
        let items = blocked(e);
        assert_eq!(items.len(), 1);
        let code = Code::new(kinds::table(&u16s("strokes")), u16s("zp"));
        assert_eq!((items[0].code.as_ref(), &items[0].text, items[0].blocked), (Some(&code), &u16s("好"), true));
        e.apply(None, &LearningOp::RemoveItems(items));
        assert!(blocked(e).is_empty() && found(e, "uzp"));
    });
}

#[test]
fn a_hardware_keyboard_types_strokes_and_the_wildcard_and_split_only_while_typing() {
    World::new().run(|e| {
        e.reset(STROKE);
        let mut hard = |c: char| e.press(STROKE, event::HARD_CHAR, c as i32);
        assert!(!hard('\'').handled && !hard('*').handled, "idle they are the app's to type");
        hard('z');
        hard('p');
        assert_eq!(text(&hard('*').preedit), "乛丿＊");
        assert_eq!(text(&hard('\'').preedit), "乛丿＊'");
        assert_eq!(text(&e.press(STROKE, event::ENTER, 0).commit), "乛丿＊'");
        e.press(STROKE, event::HARD_CHAR, 'p' as i32);
        assert!(e.press(STROKE, event::ESCAPE, 0).preedit.is_empty());
        for c in "zphzsh".chars() {
            e.press(STROKE, event::HARD_CHAR, c as i32);
        }
        let ended = e.press(STROKE, event::HARD_CHAR, 'a' as i32);
        assert_eq!((text(&ended.commit).as_str(), ended.handled), ("好", false));
    });
}

#[test]
fn the_screens_zero_ends_the_input_each_parts_first_going_in_before_it() {
    use youmo_engine::stroke::{StrokeKeys, Strokes};
    World::new().run(|e| {
        e.reset(STROKE);
        let key = |c: u16| STROKE_KEYS.0 + StrokeKeys::CHARS.iter().position(|&k| k == c).unwrap() as i32;
        let stroked = |keys: &str| -> Vec<i32> {
            let at = |c: u16| Strokes::KEYS.iter().position(|&k| k == c).unwrap();
            keys.encode_utf16().map(|c| STROKE_KEYS.0 + at(c) as i32).collect()
        };
        let idle = e.press(STROKE, event::CHAR, STROKE_ZERO);
        assert_eq!((text(&idle.commit).as_str(), idle.handled), ("0", true));
        e.codes(STROKE, &stroked("zphzsh"));
        // the second part led by 通配, so that no word is composed
        e.codes(STROKE, &[key(StrokeKeys::SPLIT), key(StrokeKeys::ANY)]);
        assert!(text(&e.codes(STROKE, &stroked("snpzsn")).preedit).contains('\''));
        let ended = e.press(STROKE, event::CHAR, STROKE_ZERO);
        assert_eq!((text(&ended.commit).as_str(), ended.preedit.len(), ended.handled), ("好你0", 0, true));
    });
}

fn screen(name: &str) -> i32 {
    STROKE_KEYS.0 + ["h", "s", "p", "n", "z", "any", "split", "clear"].iter().position(|n| *n == name).unwrap() as i32
}

fn write(e: &mut Engines<'_>, texts: &[&str]) -> Snapshot {
    let reading = InkReading::new(texts.iter().map(|t| u16s(t)).collect(), vec![0.0; texts.len()]);
    let piece = e.ink_ended() + 1;
    e.sent(STROKE, INK, &Action::Ink { piece, reading: Some(reading) })
}

// as pinyin half typed is: the first candidate in, then the character by itself
// @Uat("HW-66")
#[test]
fn strokes_half_typed_go_in_as_writing_begins_and_the_written_goes_in_before_a_stroke_typed() {
    World::new().run(|e| {
        e.reset(STROKE);
        e.codes(STROKE, &["z", "p", "h"].map(screen));
        let written = write(e, &["你"]);
        assert_eq!((text(&written.commit).as_str(), text(&written.preedit).as_str()), ("好", "你"));
        assert_eq!(e.listed(STROKE), ["你"], "none of the strokes' candidates");
        assert!(written.inking);
        let stroke = e.press(STROKE, event::CHAR, screen("p"));
        assert_eq!((text(&stroke.commit).as_str(), text(&stroke.preedit).as_str()), ("你", "丿"));
        assert!(!stroke.inking);
    });
}

// @Uat("HW-71")
#[test]
fn what_is_written_is_still_ink_as_the_list_is_read_again() {
    World::new().run(|e| {
        e.reset(STROKE);
        write(e, &["你", "好"]);
        let again = e.press(STROKE, event::CHAR, AGAIN);
        assert_eq!((text(&again.preedit).as_str(), again.inking), ("你", true));
        assert_eq!(text(&e.press(STROKE, event::CHAR, screen("any")).commit), "你*");
        // the strokes' own
        e.press(STROKE, event::CHAR, screen("p"));
        assert!(!e.press(STROKE, event::CHAR, AGAIN).inking);
    });
}

// @Uat("HW-63")
#[test]
fn retype_drops_what_is_written_as_the_nine_keys_does() {
    World::new().run(|e| {
        e.reset(STROKE);
        assert_eq!(text(&write(e, &["好"]).preedit), "好");
        let clear = e.press(STROKE, event::CHAR, screen("clear"));
        assert_eq!((text(&clear.commit).as_str(), clear.preedit.len(), clear.handled), ("", 0, true));
        assert!(e.listed(STROKE).is_empty());
    });
}

#[test]
fn a_word_typed_split_twice_is_the_users_and_pinyin_types_it_one_typed_a_character_at_a_time_is_not() {
    for (split, mine) in [(true, true), (false, false)] {
        let disk = Disk::new();
        let mut w = World::new().on(disk.files());
        w.put(files::STROKE_DATA, strokes(&[("你", "psnpzsn"), ("好", "zphzsh"), ("拟", "hshnpn")]));
        w.run(|e| {
            e.reset(STROKE);
            e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
            if split {
                for _ in 0..2 {
                    e.keys(STROKE, "zphzsh'hshnpn");
                    assert_eq!(e.pick(STROKE, "好拟"), "好拟");
                }
            } else {
                e.keys(STROKE, "zphzsh");
                assert_eq!(e.pick(STROKE, "好"), "好");
                e.keys(STROKE, "hshnpn");
                assert_eq!(e.pick(STROKE, "拟"), "拟");
            }
            // recalled by 分词 either way, the last typed apart too; 好拟 is in no dictionary
            e.keys(STROKE, "zp'h");
            assert!(e.listed(STROKE).contains(&"好拟".to_string()), "split: {split}");
            e.reset(STROKE);
            // the model has it too, so it is listed and the tables type it
            let learned = e.user_words(UserWordKind::Learned);
            assert_eq!(learned.iter().any(|w| text(&w.text) == "好拟"), mine, "split: {split}");
            e.reset(PINYIN);
            e.keys(PINYIN, "haoni");
            let at = e.at(PINYIN, "好拟");
            let LearningResult::Menu(menu) = e.act(PINYIN, CandidateAct::Menu, at, "好拟") else { panic!() };
            assert_eq!(menu.kind == WordKind::Mine, mine, "split: {split}: {menu:?}");
        });
    }
}

// @Uat("TBL-105")
#[test]
fn a_word_deleted_or_blocked_in_strokes_goes_from_every_input_method_whatever_strokes_it_is_typed_by() {
    let disk = Disk::new();
    let mut w = World::new().on(disk.files());
    w.put(files::STROKE_DATA, strokes(&[("你", "psnpzsn"), ("好", "zphzsh"), ("拟", "hshnpn")]));
    w.run(|e| {
        let shown = |e: &mut Engines<'_>, im: &str, keys: &str, text: &str| {
            let found = e.afresh(im, keys).contains(&text.to_string());
            e.reset(im);
            found
        };
        let learn = |e: &mut Engines<'_>| {
            e.reset(STROKE);
            e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
            e.keys(STROKE, "zphzsh'hshnpn");
            e.pick(STROKE, "好拟");
            e.reset(STROKE);
        };
        learn(e);
        let learned = |e: &mut Engines<'_>| e.words(UserWordKind::Learned).contains(&"好拟".to_string());
        learn(e);
        assert!(learned(e));
        // offered and done under strokes it was not typed by
        e.keys(STROKE, "z'h");
        let at = e.at(STROKE, "好拟");
        let LearningResult::Menu(menu) = e.act(STROKE, CandidateAct::Menu, at, "好拟") else { panic!() };
        assert!(menu.items.contains(&MenuItem::Delete) && menu.scope == BlockScope::Everywhere, "{menu:?}");
        let LearningResult::Done(undo) = e.act(STROKE, CandidateAct::Delete, at, "好拟") else { panic!() };
        e.reset(STROKE);
        assert!(!learned(e));
        e.apply(Some(STROKE), &LearningOp::Undo(undo));
        assert!(learned(e));
        e.keys(STROKE, "z'h");
        let at = e.at(STROKE, "好拟");
        e.act(STROKE, CandidateAct::Delete, at, "好拟");
        learn(e);
        assert!(!learned(e), "a word deleted is learned back no sooner than a new one");

        assert!(shown(e, STROKE, "p'z", "你好") && shown(e, PINYIN, "nihao", "你好"));
        e.keys(STROKE, "psn'zph");
        let at = e.at(STROKE, "你好");
        let LearningResult::Done(undo) = e.act(STROKE, CandidateAct::Block, at, "你好") else { panic!() };
        e.reset(STROKE);
        assert_eq!(e.words(UserWordKind::Blocked), ["你好"]);
        assert!(blocked(e).is_empty());
        assert!(!shown(e, STROKE, "p'z", "你好") && !shown(e, PINYIN, "nihao", "你好"));
        e.apply(Some(STROKE), &LearningOp::Undo(undo));
        assert!(shown(e, STROKE, "p'z", "你好") && shown(e, PINYIN, "nihao", "你好"));
    });
}

// no prediction shown after the commit, so nothing but the key passed on ends the context
#[test]
fn enter_passed_on_to_the_app_drops_what_was_committed_before() {
    let mut w = World::new();
    w.settings = EngineSettings { prediction: false, ..EngineSettings::default() };
    for (enter, want) in [(false, ["拟", "你"]), (true, ["你", "拟"])] {
        w.run(|e| {
            e.reset(PINYIN);
            e.keys(PINYIN, "hao");
            assert_eq!(text(&e.keys(PINYIN, " ").commit), "好");
            if enter {
                e.press(PINYIN, event::ENTER, 0);
            }
            assert_eq!(listed(&e.keys(PINYIN, "ni")), want, "Enter: {enter}");
        });
    }
}

/// Ten words a 木 begins are the lexicon's, 木甲 on by their frequency; four characters more that it does not follow, and
/// 木辰 so rare that its characters apart are likelier.
fn ten_words() -> World {
    let mut data = Pinyin::new().word("木", -2.0, "mu");
    let (firsts, others) = ("甲乙丙丁戊己庚辛壬癸", "子丑寅卯辰");
    let mut orders = vec![("木".to_string(), "hspn".to_string())];
    for (i, c) in firsts.chars().chain(others.chars()).enumerate() {
        data = data.word(&c.to_string(), -3.0, "jia");
        orders.push((c.to_string(), format!("s{}", "h".repeat(i + 1))));
        if i < 10 || c == '辰' {
            let p = if c == '辰' { -9.0 } else { -3.0 - i as f32 / 10.0 };
            data = data.word(&format!("木{c}"), p, "mu jia");
        }
    }
    let mut w = World::of(data.word("丙丁", -4.0, "jia jia").after("卯", "丙丁", -0.5));
    let orders: Vec<(&str, &str)> = orders.iter().map(|(c, o)| (&c[..], &o[..])).collect();
    w.put(files::STROKE_DATA, strokes(&orders));
    w
}

fn typed_apart(e: &mut Engines<'_>, word: &str) {
    e.reset(STROKE);
    e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
    for c in word.chars() {
        e.keys(STROKE, if c == '木' { "h" } else { "s" });
        assert_eq!(e.pick(STROKE, &c.to_string()), c.to_string());
    }
    e.reset(STROKE);
}

// @Uat("TBL-107")
#[test]
fn recalled_words_never_picked_wait_for_the_lexicons_first_five_then_for_its_next_four() {
    ten_words().run(|e| {
        for word in ["木子", "木丑", "木寅", "木卯"] {
            typed_apart(e, word);
        }
        let places = |e: &mut Engines<'_>| {
            let shown = e.afresh(STROKE, "h's").concat();
            e.reset(STROKE);
            shown.replace('木', "")[..13 * 3].to_string()
        };
        assert_eq!(places(e), "甲乙丙丁戊卯己庚辛壬寅丑子");
        e.afresh(STROKE, "h's");
        e.pick(STROKE, "木丑");
        e.reset(STROKE);
        assert_eq!(places(e), "丑甲乙丙丁戊卯己庚辛壬寅子", "picked: the user's own");
    });
}

// @Uat("TBL-107")
#[test]
fn of_the_words_typed_the_same_day_the_last_is_first_on_the_days_after_too() {
    let disk = Disk::new();
    let w = ten_words().on(disk.files());
    w.run(|e| ["木子", "木丑"].iter().for_each(|word| typed_apart(e, word)));
    // picked whole, 丑's use as one typed apart before
    w.run(|e| {
        for word in ["木卯", "木寅"] {
            e.afresh(STROKE, "h's");
            assert_eq!(e.pick(STROKE, word), word);
            e.reset(STROKE);
        }
    });
    for day in 0..3 {
        w.run(|e| {
            let shown = e.afresh(STROKE, "h's");
            assert_eq!(shown[..2], ["木寅", "木卯"], "day {day}");
            let at = |text: &str| shown.iter().position(|t| t == text);
            assert_eq!((at("木丑"), at("木子")), (Some(7), Some(12)), "day {day}: {shown:?}");
            e.reset(STROKE);
            // the day's first commit folds the days before
            e.keys(PINYIN, "mu");
            e.pick(PINYIN, "木");
        });
        w.now.0.fetch_add(DAY, std::sync::atomic::Ordering::SeqCst);
    }
}

#[test]
fn a_word_the_lexicon_has_keeps_its_place_though_typed_a_character_at_a_time() {
    ten_words().run(|e| {
        let at = |e: &mut Engines<'_>| {
            let shown = e.afresh(STROKE, "h's");
            e.reset(STROKE);
            shown.iter().position(|t| t == "木辰")
        };
        let before = at(e);
        typed_apart(e, "木辰");
        assert_eq!((before, at(e)), (Some(10), Some(10)));
    });
}

// @Uat("TBL-106")
#[test]
fn a_word_recalled_from_a_run_a_prediction_ended_is_taken_back_with_its_last_character() {
    for (erased, recalled) in [(0, true), (2, true), (3, false), (4, false)] {
        ten_words().run(|e| {
            e.reset(STROKE);
            e.context(STROKE, &Context { started: true, after: Some(Vec::new()), ..Context::of(Vec::new()) }, true);
            for (key, c) in [("h", "木"), ("s", "卯")] {
                e.keys(STROKE, key);
                assert_eq!(e.pick(STROKE, c), c);
            }
            assert_eq!(e.pick(STROKE, "丙丁"), "丙丁", "联想");
            let field = Context { after: Some(Vec::new()), ..Context::of(u16s("木卯丙丁")) };
            e.context(STROKE, &field, true);
            for _ in 0..erased {
                e.on_event(STROKE, event::BACKSPACE, 0, true, None);
            }
            // deletions are settled by the next action
            e.reset(STROKE);
            let shown = e.afresh(STROKE, "h's");
            // recalled after five of the lexicon's, else made of the two characters after them all
            assert_eq!(shown[5] == "木卯", recalled, "erased {erased}: {shown:?}");
        });
    }
}

// 你 and 好 as [World::new] has them, and 拟, which no word has after 好
fn nihao_ni(disk: &Disk) -> World {
    let mut w = World::new().on(disk.files());
    w.put(files::STROKE_DATA, strokes(&[("你", "psnpzsn"), ("好", "zphzsh"), ("拟", "hshnpn")]));
    w
}

fn learned(e: &mut Engines<'_>) -> Vec<String> {
    e.words(UserWordKind::Learned)
}

// @Uat("TBL-116")
#[test]
fn strokes_put_in_by_enter_and_deleted_leave_the_word_before_them_learned() {
    for (erased, kept) in [(0, true), (2, true), (3, true), (4, false)] {
        nihao_ni(&Disk::new()).run(|e| {
            e.reset(STROKE);
            e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
            e.keys(STROKE, "zphzsh'hshnpn");
            assert_eq!(e.pick(STROKE, "好拟"), "好拟");
            e.reset(STROKE);
            e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
            e.keys(STROKE, "zphzsh'hshnpn");
            assert_eq!(e.pick(STROKE, "好拟"), "好拟");
            e.keys(STROKE, "hs");
            assert_eq!(text(&e.press(STROKE, event::ENTER, 0).commit), "一丨");
            for _ in 0..erased {
                e.press(STROKE, event::BACKSPACE, 0);
            }
            // deletions are settled by the next action
            e.keys(STROKE, "h");
            assert_eq!(learned(e) == ["好拟"], kept, "erased {erased}");
        });
    }
}

// @Uat("TBL-117")
#[test]
fn parts_put_in_from_a_list_never_shown_are_no_word_of_the_users() {
    // the second part led by 通配, so that no word is composed
    let keys = "zphzsh'*shnpn";
    let typed = |e: &mut Engines<'_>| {
        e.reset(STROKE);
        e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
        for c in keys.chars() {
            e.press(STROKE, event::HARD_CHAR, c as i32);
        }
        e.listed(STROKE)
    };
    nihao_ni(&Disk::new()).run(|e| {
        for _ in 0..2 {
            assert_eq!(typed(e), ["好"]);
            assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "好拟");
            assert!(learned(e).is_empty(), "{:?}", learned(e));
        }
        // 拟 was shown once 好 was picked by hand: put in twice so, it is
        for after in [&[][..], &["好拟"]] {
            typed(e);
            assert_eq!(e.pick(STROKE, "好"), "");
            assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "好拟");
            assert_eq!(learned(e), after);
        }
    });
}

// @Uat("TBL-117")
#[test]
fn five_parts_put_in_at_once_are_no_word_of_the_users() {
    nihao_ni(&Disk::new()).run(|e| {
        e.reset(STROKE);
        // too few strokes for the sentence to go first: it goes in from further down
        e.keys(STROKE, "zp'hs'zp'hs'zp");
        assert_eq!(e.listed(STROKE), ["好", "好拟好拟好"]);
        assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "好拟好拟好");
        assert!(learned(e).is_empty(), "{:?}", learned(e));
        // first and seen, it is still the finder's
        e.keys(STROKE, "zphz'hshn'zphz'hshn'zphz");
        assert_eq!(e.listed(STROKE), ["好拟好拟好", "好"]);
        assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "好拟好拟好");
        assert!(learned(e).is_empty(), "{:?}", learned(e));
        assert_eq!(e.afresh(STROKE, "zp'hs'zp'hs'zp")[0], "好", "nor recalled at fewer strokes");
    });
}

// 回家吃饭 and 呆头呆脑, whose characters start alike, the second as likely as [idiom]
fn going_home(idiom: f32) -> World {
    let orders = [("回", "shsh"), ("呆", "shhs"), ("家", "npzh"), ("头", "npnh"), ("吃", "shzp"), ("饭", "pzhp")];
    let orders = [&orders[..], &[("脑", "pzsh"), ("去", "hshz")]].concat();
    let data = orders.iter().fold(Pinyin::new(), |data, (c, _)| data.word(c, -7.0, "jia"));
    let data = data.word("回家", -2.0, "jia jia").word("吃饭", -2.0, "jia jia").word("回家去", -2.5, "jia jia jia");
    let mut w = World::of(data.word("呆头呆脑", idiom, "jia jia jia jia"));
    w.put(files::STROKE_DATA, strokes(&orders));
    w
}

// @Uat("TBL-121")
#[test]
fn the_first_parts_words_go_before_a_word_of_all_the_parts_a_sentence_is_much_likelier_than() {
    let keys = "sh'np'sh'pz";
    going_home(-9.0).run(|e| {
        assert_eq!(e.afresh(STROKE, keys)[..3], ["回家", "回家吃饭", "呆头呆脑"]);
        // by a key after it, and by a symbol of a panel
        assert_eq!(text(&e.press(STROKE, event::HARD_CHAR, ',' as i32).commit), "回家吃饭");
        e.keys(STROKE, keys);
        assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "回家吃饭");
        // one picked here before stays in front
        e.keys(STROKE, keys);
        e.pick(STROKE, "呆头呆脑");
        assert_eq!(e.afresh(STROKE, keys)[..2], ["呆头呆脑", "回家"]);
    });
    going_home(-5.0).run(|e| assert_eq!(e.afresh(STROKE, keys)[..2], ["呆头呆脑", "回家"], "nearly as likely"));
}

// @Uat("TBL-121")
#[test]
fn a_split_after_a_word_leaves_it_first() {
    going_home(-9.0).run(|e| {
        for keys in ["sh'np'", "shsh'npzh'"] {
            let before = e.afresh(STROKE, &keys[..keys.len() - 1]);
            let after = e.afresh(STROKE, keys);
            assert_eq!((&before[0][..], &after[0][..]), ("回家", "回家"), "{keys}");
            assert!(after.contains(&"回家去".into()), "{keys}: {after:?}");
        }
    });
}

// @Uat("TBL-128")
#[test]
fn an_imported_word_is_typed_by_strokes_after_the_dictionarys_and_the_users_once_put_in_twice() {
    ten_words().run(|e| {
        assert_eq!(e.import_words(&["木子 mu'jia".into(), "木丑 mu'jia".into()], "a.txt").imported, 2);
        e.reset(STROKE);
        e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
        // the strokes begin 木子's: it waits for the dictionary's, before what is only composed
        e.keys(STROKE, "h's");
        let listed = e.listed(STROKE);
        let at = |t: &str| listed.iter().position(|c| c == t).unwrap_or_else(|| panic!("{t} in {listed:?}"));
        assert!(at("木子") > at("木癸") && at("木丑") == at("木子") + 1, "{listed:?}");
        e.reset(STROKE);
        // each character written out: right after the dictionary's first
        let whole = "hspn'shhhhhhhhhhh";
        let typed = |e: &mut Engines<'_>| {
            e.keys(STROKE, whole);
            e.listed(STROKE)
        };
        assert_eq!(typed(e)[..2], ["木辰", "木子"]);
        let LearningResult::Menu(menu) = e.act(STROKE, CandidateAct::Menu, 1, "木子") else { panic!() };
        assert!(menu.kind == WordKind::Imported && menu.items.contains(&MenuItem::Delete), "{menu:?}");
        assert_eq!(e.pick(STROKE, "木子"), "木子");
        assert!(learned(e).is_empty(), "once: {:?}", learned(e));
        typed(e);
        e.pick(STROKE, "木子");
        assert_eq!(learned(e), ["木子"]);
        // one blocked is no longer listed
        e.keys(STROKE, "h's");
        let at = e.at(STROKE, "木丑");
        e.act(STROKE, CandidateAct::Block, at, "木丑");
        e.reset(STROKE);
        e.keys(STROKE, "h's");
        assert!(!e.listed(STROKE).contains(&"木丑".into()));
    });
}

// @Uat("TBL-124")
#[test]
fn strokes_nothing_reads_are_dropped_by_a_comma_and_a_panels_symbol_alike() {
    let puts = |put: fn(&mut Engines<'_>) -> Snapshot| {
        let mut all = Vec::new();
        going_home(-2.0).run(|e| {
            for (keys, picked) in [
                ("sh'np'zzz", None),
                ("sh'np'zzz", Some("呆")),
                ("sh'np'zzz", Some("回家")),
                ("sh'zzz'np", None),
                ("zzz", None),
            ] {
                for singles in [false, true] {
                    e.reset(STROKE);
                    e.keys(STROKE, keys);
                    if let Some(t) = picked {
                        assert_eq!(e.pick(STROKE, t), "");
                    }
                    // a key under 首字 picks its first alone
                    if singles && picked != Some("回家") && keys != "zzz" {
                        continue;
                    }
                    e.press(STROKE, event::CHAR, filter_key(FilterAct::Singles(singles)));
                    let s = put(e);
                    assert!(s.preedit.is_empty() || s.inking, "{keys} {picked:?} {}", text(&s.preedit));
                    all.push(text(&s.commit));
                }
            }
        });
        all
    };
    let comma = puts(|e| e.press(STROKE, event::HARD_CHAR, ',' as i32));
    assert_eq!(comma, ["回家", "呆头", "回家", "回家", "呆", "", ""]);
    assert_eq!(puts(|e| e.press(STROKE, event::COMMIT_FIRST, 0)), comma);
    // as the first stroke written does
    assert_eq!(puts(|e| write(e, &["你"])), comma);
}

// @Uat("TBL-124")
#[test]
fn what_a_filter_kept_goes_in_before_a_symbol_not_what_reads_all_the_parts() {
    let orders = [("好", "zphzsh"), ("回", "shsh"), ("呆", "shhs"), ("家", "npzh"), ("头", "npnh")];
    let data = Pinyin::new().word("好", -7.0, "jia").word("回", -9.0, "jia").word("家", -9.0, "jia");
    let mut w = World::of(data.word("呆", -7.0, "jia").word("头", -7.0, "jia").word("回家", -2.0, "jia jia"));
    w.put(files::STROKE_DATA, strokes(&orders));
    w.run(|e| {
        for (singles, first, put) in [(false, "好", "好回家"), (true, "好", "好呆头")] {
            e.reset(STROKE);
            e.keys(STROKE, "zp'sh'np");
            e.press(STROKE, event::CHAR, filter_key(FilterAct::Singles(singles)));
            assert_eq!(e.listed(STROKE)[0], first);
            assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), put, "{singles}");
        }
        // at a pick gone back to, the filter keeps the rest's as with the cursor at the end
        e.reset(STROKE);
        e.keys(STROKE, "zp'sh'np");
        assert_eq!(e.pick(STROKE, "好"), "");
        e.press(STROKE, event::CURSOR, 1);
        e.press(STROKE, event::CHAR, filter_key(FilterAct::Singles(true)));
        assert_eq!(e.listed(STROKE)[0], "好");
        assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "好呆头");
    });
}

// @Uat("TBL-126")
#[test]
fn a_symbol_with_the_cursor_at_a_pick_takes_the_picks_after_it_and_the_rest() {
    let mut w = going_home(-9.0);
    w.put(files::STROKE_DATA, strokes(&[("回", "shsh"), ("呆", "shhs"), ("家", "npzh"), ("去", "hshz")]));
    w.run(|e| {
        let picked = |e: &mut Engines<'_>, keys: &str| {
            e.reset(STROKE);
            e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
            e.keys(STROKE, keys);
            assert_eq!((e.pick(STROKE, "呆"), e.pick(STROKE, "家")), ("".into(), "".into()));
            e.press(STROKE, event::CURSOR, 1);
            assert_eq!(e.listed(STROKE)[0], "呆");
        };
        picked(e, "sh'np'shsh");
        assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "呆家回");
        picked(e, "sh'np'shsh");
        assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "呆家回");
        assert_eq!(learned(e), ["呆家回"], "as with the cursor at the end");
        // the rest read with the imported words, as where it is typed
        assert_eq!(e.import_words(&["去回 mu'jia".into()], "a.txt").imported, 1);
        picked(e, "sh'np'hs'sh");
        assert_eq!(text(&e.press(STROKE, event::COMMIT_FIRST, 0).commit), "呆家去回");
    });
}

// @Uat("TBL-123")
#[test]
fn a_long_word_of_the_dictionary_or_imported_is_a_piece_as_any_other() {
    let orders = [("回", "shsh"), ("家", "npzh"), ("吃", "shzp"), ("饭", "pzhp"), ("去", "hshz")];
    // (imported, the strokes, what is picked of them)
    let rows = [
        (false, "shsh'npzh'shzp'pzhp'hshz'npzh", ["回家吃饭去", "家"]),
        (false, "npzh'shsh'npzh'shzp'pzhp'hshz", ["家", "回家吃饭去"]),
        (true, "npzh'shsh'npzh'shzp'pzhp'hshz", ["家", "回家吃饭去"]),
    ];
    for (import, keys, [first, last]) in rows {
        let data = orders.iter().fold(Pinyin::new(), |data, (c, _)| data.word(c, -7.0, "jia"));
        let long = "jia jia jia jia jia";
        let mut w = World::of(if import { data } else { data.word("回家吃饭去", -2.0, long) });
        w.put(files::STROKE_DATA, strokes(&orders));
        w.run(|e| {
            if import {
                assert_eq!(e.import_words(&["回家吃饭去 jia'jia'jia'jia'jia".into()], "a.txt").imported, 1);
            }
            e.reset(STROKE);
            e.context(STROKE, &Context { started: true, ..Context::of(Vec::new()) }, true);
            e.keys(STROKE, keys);
            let whole = [first, last].concat();
            assert_eq!((e.pick(STROKE, first), e.pick(STROKE, last)), ("".into(), whole.clone()));
            assert_eq!(learned(e), [whole], "imported {import}");
        });
    }
}

// @Uat("TBL-128")
#[test]
fn an_imported_word_its_strokes_only_begin_waits_for_sixteen_of_the_dictionarys() {
    let others: Vec<char> = "甲乙丙丁戊己庚辛壬癸子丑寅卯辰巳午未申酉".chars().collect();
    let mut data = Pinyin::new().word("木", -2.0, "mu").word("戌", -9.0, "jia");
    let mut orders = vec![("木".to_string(), "hspn".to_string()), ("戌".into(), "szz".into())];
    for (i, c) in others.iter().enumerate() {
        data = data.word(&c.to_string(), -3.0, "jia").word(&format!("木{c}"), -3.0 - i as f32 / 10.0, "mu jia");
        orders.push((c.to_string(), format!("s{}", "h".repeat(i + 1))));
    }
    let mut w = World::of(data);
    let orders: Vec<(&str, &str)> = orders.iter().map(|(c, o)| (&c[..], &o[..])).collect();
    w.put(files::STROKE_DATA, strokes(&orders));
    w.run(|e| {
        assert_eq!(e.import_words(&["木戌 mu'jia".into()], "a.txt").imported, 1);
        let shown = e.afresh(STROKE, "h's");
        assert_eq!((&shown[15][..], &shown[16][..], &shown[17][..]), ("木巳", "木戌", "木午"), "{shown:?}");
    });
}

// @Uat("TBL-66")
#[test]
fn what_enter_puts_in_after_picks_is_no_word_as_in_pinyin() {
    for by in [(PINYIN, "haoni", "hao"), (STROKE, "zphz'hshn", "'h")] {
        hao_ni(&Disk::new()).run(|e| {
            (0..3).for_each(|_| _ = put_in(e, by, Put::PiecesThenEnter));
            assert!(learned(e).is_empty(), "{by:?}");
        });
    }
}

/// How 好拟, which no dictionary has, is put in: whole, a character at a time, or by a symbol or Enter after them.
#[derive(Clone, Copy, Debug)]
enum Put {
    PiecesThenEnter,
    Whole,
    Pieces,
    PieceThenSymbol,
    Symbol,
}

// 好 and 拟 alone
fn hao_ni(disk: &Disk) -> World {
    let mut w = World::of(Pinyin::new().word("好", -2.0, "hao").word("拟", -3.0, "ni")).on(disk.files());
    w.put(files::STROKE_DATA, strokes(&[("好", "zphzsh"), ("拟", "hshnpn")]));
    w
}

/// The characters put in.
fn put_in(e: &mut Engines<'_>, (im, keys, more): (&str, &str, &str), how: Put) -> usize {
    e.context(im, &Context { started: true, ..Context::of(Vec::new()) }, true);
    e.keys(im, keys);
    let commit = match how {
        Put::Whole => e.pick(im, "好拟"),
        Put::Symbol => text(&e.press(im, event::COMMIT_FIRST, 0).commit),
        _ => {
            if matches!(how, Put::PiecesThenEnter) {
                e.keys(im, more);
            }
            assert_eq!(e.pick(im, "好"), "");
            match how {
                Put::PieceThenSymbol => text(&e.press(im, event::COMMIT_FIRST, 0).commit),
                Put::Pieces => e.pick(im, "拟"),
                _ => {
                    assert_eq!(e.pick(im, "拟"), "");
                    text(&e.press(im, event::ENTER, 0).commit)
                }
            }
        }
    };
    assert!(commit.starts_with("好拟"), "{im} {how:?} {commit}");
    commit.chars().count()
}

// @Uat("TBL-66")
#[test]
fn a_short_word_the_dictionary_lacks_is_learned_as_pinyin_learns_it_put_in_twice() {
    let (strokes_typed, pinyin_typed) = ((STROKE, "zphz'hshn", "'h"), (PINYIN, "haoni", "hao"));
    let twice = [Put::Whole, Put::Pieces, Put::PieceThenSymbol, Put::Symbol].map(|how| [how; 2]);
    let deleted = |e: &mut Engines<'_>, im: &str, characters: usize| {
        for _ in 0..characters {
            e.press(im, event::BACKSPACE, 0);
        }
        // settled by the next action
        e.reset(im);
    };
    for each in twice.into_iter().chain([[Put::Whole, Put::Pieces]]) {
        // (first, second): pinyin alone, strokes alone, one after the other
        for by in [[pinyin_typed; 2], [strokes_typed; 2], [pinyin_typed, strokes_typed], [strokes_typed, pinyin_typed]]
        {
            let disk = Disk::new();
            let run = |f: &mut dyn FnMut(&mut Engines<'_>)| hao_ni(&disk).run(|e| f(e));
            run(&mut |e| {
                put_in(e, by[0], each[0]);
                e.reset(by[0].0);
                assert!(learned(e).is_empty(), "once: {by:?} {each:?}");
            });
            // the keyboard started anew between
            run(&mut |e| {
                let characters = put_in(e, by[1], each[1]);
                assert_eq!(learned(e), ["好拟"], "twice: {by:?} {each:?}");
                deleted(e, by[1].0, characters);
                assert!(learned(e).is_empty(), "the second taken back: {by:?} {each:?}");
                put_in(e, by[1], each[1]);
                assert_eq!(learned(e), ["好拟"], "and typed again: {by:?} {each:?}");
            });
        }
    }
}

// @Uat("TBL-66")
#[test]
fn a_short_word_deleted_from_the_users_is_not_theirs_again_put_in_twice_as_in_pinyin() {
    for by in [(PINYIN, "haoni", ""), (STROKE, "zphz'hshn", "")] {
        hao_ni(&Disk::new()).run(|e| {
            let mut then = Vec::new();
            for _ in 0..2 {
                put_in(e, by, Put::Whole);
            }
            then.push(learned(e).len());
            e.keys(by.0, by.1);
            let at = e.at(by.0, "好拟");
            let LearningResult::Done(_) = e.act(by.0, CandidateAct::Delete, at, "好拟") else { panic!() };
            e.reset(by.0);
            then.push(learned(e).len());
            for _ in 0..2 {
                put_in(e, by, Put::Whole);
                then.push(learned(e).len());
            }
            assert_eq!(then, [1, 0, 0, 0], "{by:?}");
        });
    }
}

// @Uat("TBL-66")
#[test]
fn a_word_put_in_once_in_pinyin_then_in_strokes_is_the_users_as_pinyin_read_it() {
    let data = Pinyin::new().word("单", -2.0, "dan").read("单", "shan", -5.0).word("婧", -3.0, "jing");
    let mut w = World::of(data);
    w.put(files::STROKE_DATA, strokes(&[("单", "npshh"), ("婧", "zphhh")]));
    for (first, reading) in [(true, "shan jing"), (false, "dan jing")] {
        w.run(|e| {
            if first {
                e.keys(PINYIN, "shanjing");
                assert_eq!(e.pick(PINYIN, "单婧"), "单婧");
            }
            for _ in 0..2 - first as usize {
                e.reset(STROKE);
                e.keys(STROKE, "npsh'zphh");
                assert_eq!(e.pick(STROKE, "单婧"), "单婧");
            }
            let read: Vec<String> = e.user_words(UserWordKind::Learned).iter().map(|w| text(&w.pinyin)).collect();
            assert_eq!(read, [reading]);
        });
    }
}

#[test]
fn what_a_pick_leaves_reads_after_it_as_typed_after_the_same_text() {
    let orders = [("回", "shsh"), ("呆", "shhs"), ("家", "npzh"), ("头", "npnh")];
    let data = [("回", -4.0), ("呆", -7.0), ("家", -4.0), ("头", -7.0)];
    let data = data.iter().fold(Pinyin::new(), |data, (c, p)| data.word(c, *p, "jia"));
    let mut w = World::of(data.after("回", "呆", -0.1));
    w.put(files::STROKE_DATA, strokes(&orders));
    w.run(|e| {
        let after = |e: &mut Engines<'_>, text: &str, keys: &str| {
            e.reset(STROKE);
            e.context(STROKE, &Context { started: true, ..Context::of(u16s(text)) }, true);
            e.keys(STROKE, keys);
            e.listed(STROKE)
        };
        let typed = after(e, "回", "sh'np'sh");
        assert!(typed.contains(&"呆家回".into()), "{typed:?}");
        // the parts left start as those before the pick did
        after(e, "", "sh'sh'np'sh");
        assert_eq!(e.pick(STROKE, "回"), "");
        assert_eq!(e.listed(STROKE), typed);
    });
}
