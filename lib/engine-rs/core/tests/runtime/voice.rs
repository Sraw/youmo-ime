// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 语音先问再记 through the engines: voice's commits and the Backspaces after them followed, the word asked about added
//! and taken off.

use crate::small::*;
use std::collections::HashSet;
use youmo_engine::handwriting::InkReading;
use youmo_engine::learn::LearnRecord;
use youmo_engine::learn::control::learning_control::Span;
use youmo_engine::learn::control::learning_op::{CandidateAct, LearningOp, LearningResult};
use youmo_engine::runtime::keyboard::{INK, event};
use youmo_engine::runtime::voice::{Judged, clause_at, stretch_at};
use youmo_engine::runtime::{Engines, UserWord, UserWordKind};
use youmo_engine::session::{Action, Context};
use youmo_engine::text::u16s;
use youmo_engine::voice::edits::Ask;

use UserWordKind::{Added, Learned};

// 单, read dan, and shan as a surname: what is added is read as typed; 攻势 far less likely than 公式
fn world() -> World {
    World::of(
        gong_shi()
            .word("我", -2.0, "wo")
            .word("找", -3.0, "zhao")
            .word("徐", -4.0, "xu")
            .word("婧", -4.0, "jing")
            .word("靖", -4.5, "jing")
            .word("敬", -4.6, "jing")
            .word("单", -4.0, "dan")
            .read("单", "shan", 0.0)
            .listed('我', "wo", 3)
            .listed('找', "zhao", 3)
            .listed('徐', "xu", 2)
            .listed('许', "xu", 3)
            .listed('静', "jing", 4)
            .listed('婧', "jing", 4)
            .listed('靖', "jing", 4)
            .listed('敬', "jing", 4)
            .listed('单', "dan", 1)
            .listed('单', "shan", 4),
    )
}

fn gong_shi() -> Pinyin {
    Pinyin::new()
        .word("公式", -4.7, "gong shi")
        .word("攻势", -9.0, "gong shi")
        .listed('公', "gong", 1)
        .listed('攻', "gong", 1)
        .listed('式', "shi", 4)
        .listed('势', "shi", 4)
}

fn started(e: &mut Engines<'_>) {
    e.context(PINYIN, &Context { said: true, ..Context::of(Vec::new()) }, true);
}

fn cut(text: &str, n: usize) -> String {
    text.chars().take(text.chars().count() - n).collect()
}

/// [keys] typed after [kept], [word] picked a candidate at a time: what is asked.
fn typed_again(e: &mut Engines<'_>, kept: &str, keys: &str, word: &str, learning: bool) -> Option<Ask> {
    e.keys(PINYIN, keys);
    let mut rest = word.to_string();
    let commit = loop {
        let shown = e.listed(PINYIN);
        let at = shown.iter().position(|t| *t == rest);
        let at = at.or_else(|| shown.iter().position(|t| !t.is_empty() && rest.starts_with(t.as_str())));
        let at = at.unwrap_or_else(|| panic!("{rest} in {shown:?}"));
        rest = rest[shown[at].len()..].to_string();
        let commit = e.on_event(PINYIN, event::PICK, at as i32, learning, None).commit;
        if !commit.is_empty() {
            break commit;
        }
    };
    assert_eq!(text(&commit), word);
    put_in(e, kept, word)
}

fn put_in(e: &mut Engines<'_>, kept: &str, word: &str) -> Option<Ask> {
    e.voice_put_in(&u16s(word)).ask?;
    e.voice_confirm(Some(&u16s(&format!("{kept}{word}"))), Some(&[]))
}

fn deleted(e: &mut Engines<'_>, n: usize) {
    for _ in 0..n {
        assert!(!e.press(PINYIN, event::BACKSPACE, 0).handled, "the app's to delete");
    }
}

fn said(e: &mut Engines<'_>, text: &str) {
    e.voice_said(&u16s(text), Some(&u16s(text)), false);
}

/// Voice's [heard], its last characters deleted and [word] typed by [keys] in their place: what is asked.
fn retyped(e: &mut Engines<'_>, heard: &str, keys: &str, word: &str) -> Option<Ask> {
    said(e, heard);
    let n = word.chars().count();
    deleted(e, n);
    typed_again(e, &cut(heard, n), keys, word, true)
}

fn xu_jing(e: &mut Engines<'_>) -> Option<Ask> {
    retyped(e, "我找徐静", "xujing", "徐婧")
}

fn marked(e: &mut Engines<'_>) -> Vec<(String, bool)> {
    e.user_words(Added).iter().map(|w| (text(&w.text), w.voice_always)).collect()
}

fn always(e: &mut Engines<'_>, word: &str, on: bool) {
    e.apply(None, &LearningOp::VoiceAlways { text: u16s(word), on });
}

#[test]
fn a_word_typed_again_is_asked_about_added_as_typed_and_taken_off_by_its_undo() {
    for (heard, keys, word, pinyin) in
        [("我找徐静", "xujing", "徐婧", "xu jing"), ("我找单静", "shanjing", "单婧", "shan jing")]
    {
        // 许静, read xu3 jing4, has no part in 徐静
        for before in [vec![], vec!["许静"]] {
            let disk = Disk::new();
            world().on(disk.files()).run(|e| {
                before.iter().for_each(|w| assert!(e.add_word(w, "xu jing")));
                started(e);
                let ask = retyped(e, heard, keys, word).expect("asked");
                assert_eq!((text(&ask.word).as_str(), text(&ask.pinyin).as_str()), (word, pinyin));
                assert!(e.voice_remember(&ask));
                assert_eq!(e.words(Added), [&before[..], &[word]].concat());
                assert_eq!(text(&e.user_words(Added).last().unwrap().pinyin), pinyin);
                e.voice_forget(&ask);
                assert_eq!(e.words(Added), before);
            });
            let forgets = |r: &LearnRecord| matches!(r, LearnRecord::Forget { text, .. } if *text == u16s(word));
            assert!(!disk.records().iter().any(forgets), "what typing it learned is kept");
        }
    }
}

#[test]
fn a_word_written_again_on_the_pad_is_asked_about_read_as_its_characters_are() {
    world().run(|e| {
        started(e);
        said(e, "我找徐静");
        deleted(e, 2);
        for (piece, c) in ["徐", "婧"].iter().enumerate() {
            let reading = Some(InkReading::new(vec![u16s(c)], vec![0.0]));
            e.sent(PINYIN, INK, &Action::Ink { piece: piece as i32, reading });
        }
        assert_eq!(text(&e.keys(PINYIN, " ").commit), "徐婧");
        let ask = put_in(e, "我找", "徐婧").expect("asked");
        assert_eq!((text(&ask.word).as_str(), text(&ask.pinyin).as_str()), ("徐婧", "xu jing"));
    });
}

// @Uat("VO-44")
#[test]
fn asked_again_at_the_place_the_first_word_added_gives_way_to_one_that_adds_till_its_undo() {
    world().run(|e| {
        assert!(e.add_word("许静", "xu jing"));
        started(e);
        let first = xu_jing(e).expect("asked");
        assert!(e.voice_remember(&first));
        let bad = Ask { word: u16s("徐靖"), pinyin: u16s("xu"), replaces: Some(u16s("徐婧")), ..first };
        assert!(!e.voice_remember(&Ask { cells: HashSet::new(), ..bad }), "its pinyin does not read it");
        assert_eq!(e.words(Added), ["许静", "徐婧"]);
        let was = marked(e);
        deleted(e, 2);
        let second = typed_again(e, "我找", "xujing", "徐靖", true).expect("asked");
        assert!(e.voice_remember(&second));
        assert_eq!(e.words(Added), ["许静", "徐靖"]);
        e.voice_forget(&second);
        assert_eq!(marked(e), was);
    });
}

#[test]
fn one_character_typed_again_is_told_how_to_have_the_word_remembered_once() {
    for (hinted, hint) in [(false, Some(true)), (true, None)] {
        world().run(|e| {
            started(e);
            e.voice_said(&u16s("我找徐静"), Some(&u16s("我找徐静")), hinted);
            deleted(e, 1);
            assert_eq!(typed_again(e, "我找徐", "jing", "婧", true).map(|a| a.hint), hint, "told before: {hinted}");
        });
    }
}

#[test]
fn corrected_where_the_model_would_not_put_it_in_asked_whether_always_to() {
    world().run(|e| {
        started(e);
        // 攻势 heard already in the first clause: no reason to ask about the second's
        let ask = retyped(e, "敌人的攻势很猛，推导这个公式", "gongshi", "攻势").expect("asked");
        assert_eq!((ask.always, text(&ask.heard).as_str(), ask.added), (true, "公式", false));
        assert!(e.voice_remember(&ask));
        assert_eq!(marked(e), [("攻势".into(), true)]);
        assert_eq!(voiced(e, "推导这个公式"), "推导这个攻势");
        e.voice_forget(&ask);
        assert!(marked(e).is_empty());
    });
}

fn voiced(e: &mut Engines<'_>, heard: &str) -> String {
    let words = e.all_user_words();
    let h = e.voice_homophones(&words);
    text(&e.voice_pick(&h, &u16s(heard), &[], &[]))
}

#[test]
fn an_added_word_the_model_left_is_asked_about_always_and_taking_that_back_keeps_it() {
    for marked_meanwhile in [false, true] {
        world().run(|e| {
            assert!(e.add_word("攻势", "gong shi"));
            started(e);
            let ask = retyped(e, "推导这个公式", "gongshi", "攻势").expect("asked");
            assert_eq!((ask.always, ask.added), (true, true));
            assert_eq!(voiced(e, "推导这个公式"), "推导这个公式", "added alone");
            if marked_meanwhile {
                always(e, "攻势", true);
            }
            assert!(e.voice_remember(&ask));
            assert_eq!(marked(e), [("攻势".into(), true)]);
            if !marked_meanwhile {
                e.voice_forget(&ask);
                assert_eq!(marked(e), [("攻势".into(), false)]);
            }
        });
    }
}

// one unmarked meanwhile stays so: only the deleted word's comes back
// @Uat("WD-82")
#[test]
fn always_goes_with_a_deleted_word_and_comes_back_with_its_undo() {
    let on_the_list = |e: &mut Engines<'_>| {
        e.apply(None, &LearningOp::RemoveWords(vec![UserWord::new(u16s("徐婧"), u16s("xu jing"), Added)]))
    };
    let on_the_bar = |e: &mut Engines<'_>| {
        e.afresh(PINYIN, "xujing");
        let at = e.at(PINYIN, "徐婧");
        e.act(PINYIN, CandidateAct::Delete, at, "徐婧")
    };
    // one word to the user, gone as a text
    let as_learned = |e: &mut Engines<'_>| {
        e.apply(None, &LearningOp::RemoveWords(vec![UserWord::new(u16s("徐婧"), u16s("xu jing"), Learned)]))
    };
    type Delete<'a> = (&'a str, &'a dyn Fn(&mut Engines<'_>) -> LearningResult);
    let deletes: [Delete<'_>; 3] =
        [("on the word list", &on_the_list), ("from a candidate", &on_the_bar), ("as a learned one", &as_learned)];
    let sorted = |e: &mut Engines<'_>| {
        let mut all = marked(e);
        all.sort();
        all
    };
    // each: what is marked and on the two lists before, after the deletion and after its undo
    let told = deletes.map(|(which, delete)| {
        let disk = Disk::new();
        world().on(disk.files()).run(|e| {
            // learned before it is added: picks of an added word do not make it a learned one
            for _ in 0..2 {
                e.afresh(PINYIN, "xujing");
                e.pick(PINYIN, "徐婧");
            }
            e.reset(PINYIN);
            for (word, pinyin) in [("徐婧", "xu jing"), ("攻势", "gong shi")] {
                assert!(e.add_word(word, pinyin));
                always(e, word, true);
            }
            let lists = |e: &mut Engines<'_>| (sorted(e), e.words(Added).len(), e.words(Learned));
            let before = lists(e);
            let LearningResult::Done(undo) = delete(e) else { return (which, vec![before]) };
            let after = lists(e);
            always(e, "攻势", false);
            e.apply(Some(PINYIN), &LearningOp::Undo(undo));
            (which, vec![before, after, lists(e)])
        })
    });
    let (xu_jing, gong_shi) = (|| "徐婧".to_string(), || "攻势".to_string());
    let expected = vec![
        (vec![(xu_jing(), true), (gong_shi(), true)], 2, vec![xu_jing()]),
        (vec![(gong_shi(), true)], 1, vec![]),
        (vec![(xu_jing(), true), (gong_shi(), false)], 2, vec![xu_jing()]),
    ];
    assert_eq!(told, deletes.map(|d| (d.0, expected.clone())));
}

#[test]
fn undone_what_typing_the_word_learned_stays() {
    let learned = |undone: bool, more: usize| {
        world().run(|e| {
            started(e);
            let ask = xu_jing(e).expect("asked");
            if undone {
                assert!(e.voice_remember(&ask));
                e.voice_forget(&ask);
            }
            for _ in 0..more {
                assert_eq!(e.afresh(PINYIN, "xujing")[0], "徐婧");
                e.press(PINYIN, event::PICK, 0);
            }
            e.user_words(Learned).iter().map(|w| (text(&w.text), w.count)).collect::<Vec<_>>()
        })
    };
    for more in 0..4 {
        assert_eq!(learned(true, more), learned(false, more), "typed {more} more");
    }
    assert!(!learned(true, 3).is_empty());
}

#[test]
fn a_word_a_table_remembered_is_not_asked_about_yet_voice_keeps_it_as_the_users() {
    for (word, n, keys, typed, hint) in [
        // one character typed again into it: only the hint, as for a word not the user's
        ("徐婧", 1, "jing", "婧", Some(true)),
        // heard and corrected: voice would keep it, so nothing is asked
        ("徐静", 2, "xujing", "徐婧", None),
    ] {
        let disk = Disk::new();
        disk.remembered(&[("ttpp", word)]);
        world().on(disk.files()).run(|e| {
            assert!(e.user_words(Learned).iter().any(|w| w.text == u16s(word) && !w.table.is_empty()));
            started(e);
            said(e, "我找徐静");
            deleted(e, n);
            let ask = typed_again(e, &cut("我找徐静", n), keys, typed, true);
            assert_eq!(ask.map(|a| (a.hint, a.word.len())), hint.map(|h| (h, 0)), "{word}");
        });
    }
}

#[test]
fn nothing_is_asked_where_nothing_would_be_learned() {
    type Between<'a> = (&'a str, bool, bool, &'a dyn Fn(&mut Engines<'_>));
    let rows: [Between<'_>; 7] = [
        ("as it is", true, true, &|_| {}),
        ("a letter typed and deleted on the way", true, true, &|e| {
            e.keys(PINYIN, "w");
            assert!(e.press(PINYIN, event::BACKSPACE, 0).handled);
        }),
        ("the habits turned off while followed", true, false, &|e| e.set_use_habits(false)),
        ("a commit not learned from", false, false, &|_| {}),
        ("a field cleared", true, false, &|e| {
            e.context(PINYIN, &Context { cleared: true, ..Context::of(u16s("我找徐静")) }, true);
        }),
        ("input finished", true, false, &|e| e.voice_edits_end()),
        ("a field that does not learn", true, false, &|e| {
            e.context(PINYIN, &Context::of(u16s("我找徐静")), false);
        }),
    ];
    for (which, learning, asked, between) in rows {
        world().run(|e| {
            started(e);
            said(e, "我找徐静");
            deleted(e, 2);
            between(e);
            assert_eq!(typed_again(e, "我找", "xujing", "徐婧", learning).is_some(), asked, "{which}");
        });
    }
    world().run(|e| {
        e.set_use_habits(false);
        started(e);
        assert_eq!(xu_jing(e), None, "the habits not used");
    });
    for (heard, ask) in [("我找许静", Some((u16s("徐婧"), false))), ("我找许金", None)] {
        world().run(|e| {
            started(e);
            assert_eq!(retyped(e, heard, "xujing", "徐婧").map(|a| (a.word, a.always)), ask, "{heard}");
        });
    }
}

#[test]
fn the_users_words_read_for_an_edit_are_let_go_when_its_window_closes() {
    let context = |before: &str| Context::of(u16s(before));
    type Closing<'a> = (&'a str, &'a dyn Fn(&mut Engines<'_>));
    let rows: [Closing<'_>; 6] = [
        ("input finished", &|e| e.voice_edits_end()),
        ("the habits turned off", &|e| e.set_use_habits(false)),
        ("a commit not learned from", &|e| {
            e.keys(PINYIN, "wo");
            e.on_event(PINYIN, event::PICK, 0, false, None);
        }),
        ("a field cleared", &|e| {
            e.context(PINYIN, &Context { cleared: true, ..Context::of(Vec::new()) }, true);
        }),
        ("a field that does not learn", &|e| {
            e.context(PINYIN, &context("我找徐婧"), false);
        }),
        // a paste tells the engines nothing: the next context does
        ("a paste, then the next context", &|e| {
            assert!(!e.voice_put_in(&u16s("，")).open);
            e.context(PINYIN, &context("我找徐婧，"), true);
        }),
    ];
    for (which, closing) in rows {
        world().run(|e| {
            assert!(e.add_word("许静", "xu jing"));
            started(e);
            assert!(xu_jing(e).is_some() && e.voice_edits_hold_words(), "{which}");
            closing(e);
            assert!(!e.voice_edits_hold_words(), "{which}");
        });
    }
}

// 攻势 far likelier than 公式 after 这个: on the clause 推导这个公式 the model takes it, on voice's stretch 公式 never
fn talks() -> World {
    World::of(gong_shi().word("推导", -5.0, "tui dao").word("这个", -3.0, "zhe ge").after("这个", "攻势", -0.5))
}

// voice said 推导这个, then 公式 in a talk of its own: whether the word corrected is asked about always
fn judged_on_its_stretch(e: &mut Engines<'_>, told: bool, between: &dyn Fn(&mut Engines<'_>)) -> bool {
    started(e);
    for (heard, before) in [("推导这个", "推导这个"), ("公式", "推导这个公式")] {
        if told {
            e.voice_stretches(&[u16s(heard)]);
        }
        e.voice_said(&u16s(heard), Some(&u16s(before)), false);
    }
    between(e);
    deleted(e, 2);
    let ask = typed_again(e, "推导这个", "gongshi", "攻势", true).expect("asked");
    assert_eq!(text(&ask.word), "攻势");
    ask.always
}

#[test]
fn a_word_corrected_is_judged_on_the_stretch_voice_told_the_oldest_talks_going_first() {
    let long = [u16s(&"嗯".repeat(3999))];
    let nothing: &dyn Fn(&mut Engines<'_>) = &|_| {};
    talks().run(|e| assert!(judged_on_its_stretch(e, true, nothing)));
    talks().run(|e| assert!(!judged_on_its_stretch(e, false, nothing), "none told: the clause"));
    talks().run(|e| {
        e.voice_stretches(&long);
        assert!(judged_on_its_stretch(e, true, nothing), "a long talk before");
    });
    talks().run(|e| assert!(!judged_on_its_stretch(e, true, &|e| e.voice_stretches(&long)), "a long talk after"));
}

#[test]
fn what_voice_said_is_kept_only_while_learning_goes_on_and_forgotten_as_it_ends() {
    let unlearned = |e: &mut Engines<'_>| {
        e.context(PINYIN, &Context::of(Vec::new()), false);
    };
    type Around<'a> = &'a dyn Fn(&mut Engines<'_>);
    let nothing: Around<'_> = &|_| {};
    let rows: [(&str, Around<'_>, Around<'_>, bool); 7] = [
        ("as it is", nothing, nothing, true),
        ("another field", nothing, &|e| e.voice_edits_end(), false),
        ("learning cleared", nothing, &|e| drop(e.apply(None, &LearningOp::ClearLearned(true))), false),
        (
            "the last minutes cleared",
            nothing,
            &|e| drop(e.apply(None, &LearningOp::ClearRecent(Span::TenMinutes))),
            false,
        ),
        ("a field that does not learn after", nothing, &unlearned, false),
        ("told in a field that does not learn", &unlearned, nothing, false),
        ("told with the habits off", &|e| e.set_use_habits(false), &|e| e.set_use_habits(true), false),
    ];
    for (which, before, after, kept) in rows {
        let disk = Disk::new();
        talks().on(disk.files()).run(|e| {
            before(e);
            e.voice_stretches(&[u16s("公式")]);
            after(e);
            assert_eq!(judged_on_its_stretch(e, false, &|_| {}), kept, "{which}");
        });
    }
}

#[test]
fn a_place_is_found_in_the_stretch_voice_judged_whatever_marks_the_text_has() {
    let judged = |talks: &[&[&str]], text: &str, word: &str, last: bool| {
        let talks: Vec<Vec<_>> = talks.iter().map(|t| t.iter().map(|s| u16s(s)).collect()).collect();
        let at = if last { text.rfind(word) } else { text.find(word) }.unwrap();
        let at = text[..at].encode_utf16().count();
        stretch_at(talks.iter(), &u16s(text), at, word.encode_utf16().count())
    };
    let of = |text: &str, at: usize, before: &str| Some(Judged { text: u16s(text), at, before: u16s(before) });
    let twice: &[&[&str]] = &[&["公式"], &["推导", "公式"]];
    let wrote: &[&[&str]] = &[&["发微信给他", "推导公式"]];
    for (talks, text, word, last, found) in [
        (&[&["这个公式很猛"][..]][..], "这个公式，很猛。", "公式", false, of("这个公式很猛", 2, "")),
        (
            &[&["敌人的攻势很猛", "推导这个公式"]],
            "敌人的攻势很猛，推导这个公式。",
            "公式",
            false,
            of("推导这个公式", 4, "敌人的攻势很猛"),
        ),
        // the same words in an earlier talk: the latest talk last in the field
        (twice, "公式。推导公式", "公式", true, of("公式", 0, "推导")),
        (twice, "公式。推导公式", "公式", false, of("公式", 0, "")),
        // across two stretches, or written otherwise by the polish
        (&[&["这个公", "式很猛"]], "这个公式很猛", "公式", false, None),
        (&[&["十一点开会"]], "11点开会", "开会", false, None),
        // the stretches after one written otherwise still found
        (wrote, "发WeChat给他，推导公式", "给他", false, None),
        (wrote, "发WeChat给他，推导公式", "公式", false, of("推导公式", 2, "发微信给他")),
        // a place holding a mark the stretch has not
        (&[&["推导这个公式"]], "推导这个，公式", "这个，公式", false, of("推导这个公式", 2, "")),
    ] {
        assert_eq!(judged(talks, text, word, last), found, "{word} in {text}");
    }
    let clause = clause_at(&u16s("敌人的攻势很猛，推导这个公式"), 12, 2);
    assert_eq!(Some(clause), of("推导这个公式", 4, "敌人的攻势很猛，"));
}

// its keys are no reading to add it by
#[test]
fn a_word_typed_again_by_a_table_is_not_asked_about() {
    let mut w = world().wubi_shown();
    w.put_table("wbx.data", wubi(&[("ttpp", "徐婧")]));
    w.run(|e| {
        started(e);
        said(e, "我找徐静");
        deleted(e, 2);
        e.keys(WUBI, "ttpp");
        assert_eq!(e.pick(WUBI, "徐婧"), "徐婧");
        assert!(put_in(e, "我找", "徐婧").is_none());
    });
}

#[test]
fn what_voice_may_type_in_a_words_place_leaves_out_what_is_blocked() {
    world().run(|e| {
        let alike = |e: &mut Engines<'_>| e.voice_alike(&u16s("攻势")).iter().map(|t| text(t)).collect::<Vec<_>>();
        assert!(alike(e).contains(&"公式".to_string()));
        assert!(e.block_word("公式", "gong shi"));
        assert!(!alike(e).contains(&"公式".to_string()));
    });
}

/// 徐静 said and corrected at one place by [steps]: a word typed over what is there (`徐婧`), the last ask answered 记住
/// (`+`) and that taken back (`-`), a word's 总是换 turned on by hand (`!徐婧`), the field left for another where 徐静 is
/// said again (`/`). Told: each word with what it would take the place of (`徐靖<徐婧`), or `·` where nothing is asked,
/// and the added words after each other step, `!` on those always put in.
fn life(before: &[&str], steps: &str) -> String {
    world().run(|e| {
        for w in before {
            assert!(e.add_word(w, "xu jing"));
        }
        started(e);
        said(e, "我找徐静");
        let mut asked: Option<Ask> = None;
        let mut told = Vec::new();
        for step in steps.split(' ') {
            match step {
                "+" => assert!(e.voice_remember(asked.as_ref().expect("asked"))),
                "-" => e.voice_forget(asked.as_ref().expect("asked")),
                "/" => {
                    e.voice_edits_end();
                    started(e);
                    said(e, "我找徐静");
                }
                _ if step.starts_with('!') => always(e, &step[1..], true),
                word => {
                    deleted(e, 2);
                    let ask = typed_again(e, "我找", "xujing", word, true);
                    let over = |a: &Ask| a.replaces.as_ref().map_or(String::new(), |r| format!("<{}", text(r)));
                    told.push(format!("{word}{}", ask.as_ref().map_or("·".into(), over)));
                    asked = ask.or(asked);
                    continue;
                }
            }
            let words: Vec<_> = marked(e).into_iter().map(|(w, on)| if on { format!("{w}!") } else { w }).collect();
            told.push(format!("{step}[{}]", words.join(" ")));
        }
        told.join(" ")
    })
}

// @Uat("VO-44")
#[test]
fn a_word_a_correction_added_is_known_as_that_till_its_undo_or_the_field_is_left() {
    let rows: [(&str, &[&str], &str, &str); 17] = [
        (
            "each takes the last one's place",
            &[],
            "徐婧 + 徐靖 + 徐敬 +",
            "徐婧 +[徐婧] 徐靖<徐婧 +[徐靖] 徐敬<徐靖 +[徐敬]",
        ),
        (
            "undone, the one before is the place's again",
            &[],
            "徐婧 + 徐靖 + - 徐敬 +",
            "徐婧 +[徐婧] 徐靖<徐婧 +[徐靖] -[徐婧] 徐敬<徐婧 +[徐敬]",
        ),
        (
            "undone and the next undone too",
            &[],
            "徐婧 + 徐靖 + - 徐敬 + -",
            "徐婧 +[徐婧] 徐靖<徐婧 +[徐靖] -[徐婧] 徐敬<徐婧 +[徐敬] -[徐婧]",
        ),
        (
            "always put in comes back and goes again",
            &[],
            "徐婧 + !徐婧 徐靖 + - 徐敬 + -",
            "徐婧 +[徐婧] !徐婧[徐婧!] 徐靖<徐婧 +[徐靖] -[徐婧!] 徐敬<徐婧 +[徐敬] -[徐婧!]",
        ),
        ("the first undone", &[], "徐婧 + - 徐靖 + 徐敬 +", "徐婧 +[徐婧] -[] 徐靖 +[徐靖] 徐敬<徐靖 +[徐敬]"),
        (
            "the last of three undone",
            &[],
            "徐婧 + 徐靖 + 徐敬 + -",
            "徐婧 +[徐婧] 徐靖<徐婧 +[徐靖] 徐敬<徐靖 +[徐敬] -[徐靖]",
        ),
        (
            "not answered, it takes no place",
            &[],
            "徐婧 + 徐靖 徐敬 + -",
            "徐婧 +[徐婧] 徐靖<徐婧 徐敬<徐婧 +[徐敬] -[徐婧]",
        ),
        (
            "asked about once",
            &[],
            "徐婧 + 徐靖 + - 徐婧 徐靖 徐敬 +",
            "徐婧 +[徐婧] 徐靖<徐婧 +[徐靖] -[徐婧] 徐婧· 徐靖· 徐敬<徐婧 +[徐敬]",
        ),
        (
            "back to the first",
            &[],
            "徐婧 + 徐靖 + 徐婧 徐敬 +",
            "徐婧 +[徐婧] 徐靖<徐婧 +[徐靖] 徐婧· 徐敬<徐靖 +[徐敬]",
        ),
        // one the user had added before is no word of the prompt's to take off, its 总是换 is
        (
            "one of the user's undone, the next takes no place",
            &["徐婧"],
            "徐婧 + - 徐靖 + -",
            "徐婧 +[徐婧!] -[徐婧] 徐靖 +[徐婧 徐靖!] -[徐婧]",
        ),
        (
            "one of the user's stays",
            &["徐婧"],
            "徐婧 + 徐靖 + - 徐敬 + -",
            "徐婧 +[徐婧!] 徐靖<徐婧 +[徐婧 徐靖] -[徐婧!] 徐敬<徐婧 +[徐婧 徐敬] -[徐婧!]",
        ),
        (
            "one of the user's put back is not the prompt's",
            &["徐婧"],
            "徐婧 + 徐靖 + 徐敬 + -",
            "徐婧 +[徐婧!] 徐靖<徐婧 +[徐婧 徐靖] 徐敬<徐靖 +[徐婧 徐敬!] -[徐婧 徐靖]",
        ),
        (
            "another field: the user's from before",
            &[],
            "徐婧 + / 徐靖 + -",
            "徐婧 +[徐婧] /[徐婧] 徐靖 +[徐婧 徐靖!] -[徐婧]",
        ),
        (
            "undone in another field",
            &[],
            "徐婧 + 徐靖 + / - 徐敬 +",
            "徐婧 +[徐婧] 徐靖<徐婧 +[徐靖] /[徐靖] -[徐婧] 徐敬 +[徐婧 徐敬!]",
        ),
        (
            "undone in another field once always put in",
            &[],
            "徐婧 + !徐婧 徐靖 + / - 徐敬",
            "徐婧 +[徐婧] !徐婧[徐婧!] 徐靖<徐婧 +[徐靖] /[徐靖] -[徐婧!] 徐敬·",
        ),
        (
            "kept in one field, the user's own in the next",
            &[],
            "徐婧 + / 徐婧 + 徐靖 +",
            "徐婧 +[徐婧] /[徐婧] 徐婧 +[徐婧!] 徐靖<徐婧 +[徐婧 徐靖]",
        ),
        (
            "put back in another field, the user's own there",
            &[],
            "徐婧 + 徐靖 + / - 徐婧 + 徐靖 +",
            "徐婧 +[徐婧] 徐靖<徐婧 +[徐靖] /[徐靖] -[徐婧] 徐婧 +[徐婧!] 徐靖<徐婧 +[徐婧 徐靖]",
        ),
    ];
    let wrong: Vec<String> = rows
        .iter()
        .filter_map(|(why, before, steps, expected)| {
            let told = life(before, steps);
            (told != *expected).then(|| format!("{why}: {steps}\n  told     {told}\n  expected {expected}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
