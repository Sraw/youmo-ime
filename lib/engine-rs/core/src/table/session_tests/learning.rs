// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What a table's commits teach, what deleting them takes back, and how 重码 are ordered by it.

use super::*;
use crate::learn::LearnRecord;
use crate::learn::habit_ranker::Tier;
use crate::learn::simplifier::Simplifier;
use crate::pinyin::syllables;
use crate::session::UserSide;
use crate::user::Entry;

fn wubi() -> Dictionary {
    dictionary(&[
        "a 工",
        "a 戈",
        "aa 式",
        "aaaa 工",
        "aaaa 恭恭敬敬",
        "wqiy 你",
        "wun 们",
        "kkkk 叫",
        "kkkk 员",
        "kkkk 天",
        "g 高",
        "hhhh 话",
    ])
}

fn end_run(t: &mut Typing) {
    t.act(Action::Ink { piece: -1, reading: None });
}

fn pick(t: &mut Typing, keys: &str, text: &str) -> Snapshot {
    let shown = texts(&t.keys(keys).candidates);
    let at = shown.iter().position(|c| c == text).unwrap_or_else(|| panic!("{text} in {shown:?}"));
    t.act(Action::Select(at as i32))
}

#[test]
fn the_tables_own_first_picked_under_a_pin_is_first_again_once_unpinned() {
    let typist = Typist::new();
    let mut t = typist.session(&wubi(), kept());
    let first =
        || typist.habits.first(&Code::new(kinds::table(&u16s("wubi")), u16s("kkkk")), &[]).map(|w| lossy(&w.text));
    pick(&mut t, "kkkk", "员");
    t.keys("kkkk");
    assert_eq!(texts(&t.act(Action::Pin(1)).candidates)[..2], ["员", "叫"]);
    t.act(Action::Reset);
    pick(&mut t, "kkkk", "叫");
    t.keys("kkkk");
    assert_eq!(texts(&t.act(Action::Unpin(0)).candidates)[..2], ["叫", "员"]);
    t.act(Action::Reset);
    // 叫 between, so 员's streak starts again: twice more to be first
    pick(&mut t, "kkkk", "员");
    assert_eq!(first(), None);
    assert_eq!(texts(&t.keys("kkkk").candidates)[..2], ["叫", "员"]);
    t.act(Action::Reset);
    pick(&mut t, "kkkk", "员");
    assert_eq!(first(), Some("员".into()));
}

#[test]
fn a_code_with_the_wildcard_is_not_learned_under() {
    let typist = Typist::new();
    let mut t = typist.session(&wubi(), kept());
    let picked = pick(&mut t, "kzkk", "天");
    assert_eq!((lossy(&picked.commit), typist.uses("kzkk", "天")), ("天".into(), 0));
}

#[test]
fn nothing_is_learned_offered_or_changed_where_learning_is_off() {
    let typist = Typist::new();
    let mut t = typist.session(&wubi(), kept());
    t.keys("aaaa");
    t.act(Action::Pin(1));
    t.act(Action::Reset);
    t.session.set_learning(false);
    assert_eq!(texts(&t.keys("aaaa").candidates), ["恭恭敬敬", "工"]);
    assert_eq!(t.session.offers(0), Offers::NONE);
    for action in
        [Action::Unpin(0), Action::Block(0), Action::Block(1), Action::Forget(0), Action::Demote { index: 1, on: true }]
    {
        assert_eq!(texts(&t.act(action.clone()).candidates), ["恭恭敬敬", "工"], "{action:?}");
    }
    t.act(Action::Select(1));
    assert_eq!(typist.uses("aaaa", "工"), 0);
}

#[test]
fn a_block_hides_a_candidate_under_its_code_alone_its_pin_gone() {
    let typist = Typist::new();
    let mut t = typist.session(&wubi(), kept());
    t.keys("aaaa");
    t.act(Action::Pin(1));
    assert_eq!(texts(&t.act(Action::Block(0)).candidates), ["工"]);
    let code = Code::new(kinds::table(&u16s("wubi")), u16s("aaaa"));
    assert!(typist.habits.pinned(&code).is_none());
    t.act(Action::Reset);
    assert!(texts(&t.keys("aaa").candidates).contains(&"恭恭敬敬".to_string()));
}

// @Uat("TBL-104")
#[test]
fn a_word_blocked_everywhere_is_hidden_the_tables_own_too() {
    let typist = Typist::new();
    let table = wubi();
    let shared = Given {
        words: vec![("aaaa", "恭工"), ("aaaa", "工恭")],
        blocked: vec!["恭恭敬敬", "恭工"],
        ..Given::default()
    };
    let mut t = typist.with(&table, TableParts { shared: Rc::new(shared), ..typist.parts(&table, kept()) });
    assert_eq!(texts(&t.keys("aaaa").candidates), ["工", "工恭"]);
}

// @Uat("TBL-104")
#[test]
fn a_lone_whole_code_commits_itself_but_for_a_word_of_the_users_own() {
    let given = |own, longer: &[(&'static str, &'static str)]| Given {
        words: vec![("wqiy", "你们")],
        own,
        longer: longer.to_vec(),
        ..Given::default()
    };
    let twice = || dictionary(&["wqiy 他", "wqiy 他"]);
    let everywhere = |g: Given| Given { blocked: vec!["你"], words: Vec::new(), ..g };
    // (why, the table, the others' words, what is blocked under wqiy, committed, shown)
    type Row<'a> = (&'a str, Dictionary, Given, Option<&'a str>, &'a str, &'a [&'a str]);
    let rows: Vec<Row> = vec![
        ("an import never takes its place", wubi(), given(false, &[]), None, "你", &[]),
        ("nor does one under a longer code", wubi(), given(false, &[("wqiyy", "你们呢")]), None, "你", &[]),
        ("the user's own joins it, which then waits", wubi(), given(true, &[]), None, "", &["你", "你们"]),
        ("the table's blocked: the other one is alone", wubi(), given(false, &[]), Some("你"), "你们", &[]),
        ("a row the table has twice is one", twice(), given(false, &[]), None, "他", &[]),
        // blocked in pinyin, it is still the code's: what is left does not start to commit itself
        ("the table's blocked everywhere", wubi(), everywhere(given(false, &[])), None, "", &[]),
        ("one of two so", dictionary(&["wqiy 你", "wqiy 他"]), everywhere(given(false, &[])), None, "", &["他"]),
        (
            "the table's blocked everywhere, an import shown and left to pick",
            wubi(),
            Given { blocked: vec!["你"], ..given(false, &[("wqiyy", "你们呢")]) },
            None,
            "",
            &["你们", "你们呢"],
        ),
    ];
    agree(rows.into_iter().map(|(why, table, shared, blocked, commit, shown)| {
        let typist = Typist::new();
        let code = Code::new(kinds::table(&u16s("wubi")), u16s("wqiy"));
        if let Some(text) = blocked {
            typist.habits.block_under(&code, &u16s(text), true);
        }
        let parts = TableParts { shared: Rc::new(shared), ..typist.parts(&table, TableOptions::wubi()) };
        let s = typist.with(&table, parts).keys("wqiy");
        let typing = if s.predicting { vec![] } else { texts(&s.candidates) };
        (why, (lossy(&s.commit), typing), (commit.to_string(), shown.iter().map(|t| t.to_string()).collect()))
    }));
}

#[test]
fn the_table_learns_its_order() {
    let typist = Typist::new();
    let table = wubi();
    let shared = Given { words: vec![("kkkk", "叫员"), ("kkkk", "员叫")], ..Given::default() };
    let mut t = typist.with(&table, TableParts { shared: Rc::new(shared), ..typist.parts(&table, kept()) });
    pick(&mut t, "kkkk", "天");
    pick(&mut t, "kkkk", "天");
    // 天 picked twice is first; 员叫 picked twice after nothing takes its place
    let placed = [(); 2].map(|_| {
        pick(&mut t, "kkkk", "员叫");
        let shown = texts(&t.keys("kkkk").candidates);
        t.act(Action::Reset);
        shown
    });
    assert_eq!(placed, [["天", "员叫", "叫", "员", "叫员"], ["员叫", "天", "叫", "员", "叫员"]]);
}

#[test]
fn a_word_used_under_the_start_of_its_code_comes_up_there_till_blocked_there() {
    let typist = Typist::new();
    let mut t = typist.session(&wubi(), kept());
    pick(&mut t, "aaa", "恭恭敬敬");
    pick(&mut t, "aaa", "恭恭敬敬");
    assert_eq!(texts(&t.keys("aaa").candidates)[0], "恭恭敬敬");
    assert!(!texts(&t.act(Action::Block(0)).candidates).contains(&"恭恭敬敬".to_string()));
}

#[test]
fn an_imported_word_put_in_twice_by_a_table_becomes_the_users_own() {
    let typist = Typist::new();
    typist.log.lock().unwrap().imports(vec![
        LearnRecord::ImportBatch { id: 1, file: u16s("词.txt"), local_day: 0, count: 1 },
        LearnRecord::Imported { batch: 1, order: 0, text: u16s("人山"), reading: u16s("ren shan") },
    ]);
    let table = wubi();
    let shared = Given { words: vec![("kkkk", "人山")], ..Given::default() };
    let mut t = typist.with(&table, TableParts { shared: Rc::new(shared), ..typist.parts(&table, kept()) });
    let own = [(); 2].map(|_| {
        pick(&mut t, "kkkk", "人山");
        typist.habits.is_word(&u16s("人山"))
    });
    assert_eq!(own, [false, true]);
}

#[test]
fn an_imported_word_comes_after_the_tables_first_and_the_users_own() {
    let typist = Typist::new();
    typist.log.lock().unwrap().imports(vec![
        LearnRecord::ImportBatch { id: 1, file: u16s("词.txt"), local_day: 0, count: 1 },
        LearnRecord::Imported { batch: 1, order: 0, text: u16s("人山"), reading: u16s("ren shan") },
    ]);
    let table = wubi();
    // 山人 a merged dictionary's: after the table's other words
    let shared = || Given {
        words: vec![("kkkk", "山人"), ("kkkk", "人山"), ("zzzz", "山人"), ("zzzz", "人山")],
        ..Given::default()
    };
    let mut t = typist.with(&table, TableParts { shared: Rc::new(shared()), ..typist.parts(&table, kept()) });
    assert_eq!(texts(&t.keys("kkkk").candidates), ["叫", "人山", "员", "天", "山人"]);
    assert_eq!(t.session.why(1).and_then(|w| w.tier), Some(Tier::Imported));
}

pub(super) fn one_import(typist: &Typist) {
    typist.log.lock().unwrap().imports(vec![
        LearnRecord::ImportBatch { id: 1, file: u16s("词.txt"), local_day: 0, count: 1 },
        LearnRecord::Imported { batch: 1, order: 0, text: u16s("人山"), reading: u16s("ren shan") },
    ]);
}

// the ways the table's first goes away: blocked everywhere, a rare character held, blocked under the code, 往后排
fn with_its_first_gone(own: bool, options: TableOptions, gone: &[&'static str], way: usize) -> Typing {
    let typist = Typist::new();
    if !own {
        one_import(&typist);
    }
    let table = wubi();
    let blocked = if way == 0 { gone.to_vec() } else { Vec::new() };
    let shared = Given { words: vec![("kkkk", "人山")], own, blocked, ..Given::default() };
    let mut parts = TableParts { shared: Rc::new(shared), ..typist.parts(&table, options) };
    if way == 1 {
        let gone: Vec<Text> = gone.iter().map(|t| u16s(t)).collect();
        parts.language.as_mut().unwrap().held = Box::new(move |t| gone.iter().any(|g| g == t));
    }
    let mut t = typist.with(&table, parts);
    if way > 1 {
        t.keys("kkk");
        for text in gone {
            let shown = texts(&t.keys("k").candidates);
            let index = shown.iter().position(|c| c == text).unwrap() as i32;
            t.act(if way == 2 { Action::Block(index) } else { Action::Demote { index, on: true } });
            t.act(Action::Backspace);
        }
        t.act(Action::Reset);
    }
    t
}

#[test]
fn where_the_tables_first_is_gone_its_next_is_the_first_and_what_is_put_in_blind() {
    for own in [false, true] {
        for way in 0..4 {
            let typed = |keys: &str| with_its_first_gone(own, kept(), &["叫"], way).keys(keys);
            let shown = if way == 3 { vec!["员", "人山", "天", "叫"] } else { vec!["员", "人山", "天"] };
            assert_eq!(texts(&typed("kkkk").candidates), shown, "own {own}, way {way}");
            assert_eq!(lossy(&typed("kkkk ").commit), "员", "space; own {own}, way {way}");
            let mut t = with_its_first_gone(own, TableOptions::wubi(), &["叫"], way);
            assert_eq!(lossy(&t.keys("kkkk").commit), "", "several: none by itself; own {own}, way {way}");
            assert_eq!(lossy(&t.keys("h").commit), "员", "the fifth key; own {own}, way {way}");
        }
    }
}

#[test]
fn where_the_table_has_no_word_left_one_from_outside_is_first() {
    for own in [false, true] {
        for way in 0..3 {
            let mut t = with_its_first_gone(own, kept(), &["叫", "员", "天"], way);
            assert_eq!(texts(&t.keys("kkkk").candidates), ["人山"], "own {own}, way {way}");
        }
    }
}

#[test]
fn a_word_added_by_hand_the_table_has_too_is_second_as_a_learned_one() {
    let typist = Typist::new();
    let table = wubi();
    let shared = Given { added: vec!["天"], ..Given::default() };
    let mut t = typist.with(&table, TableParts { shared: Rc::new(shared), ..typist.parts(&table, kept()) });
    assert_eq!(texts(&t.keys("kkkk").candidates), ["叫", "天", "员"]);
    assert_eq!(t.session.why(1).and_then(|w| w.tier), Some(Tier::Mine));
}

#[test]
fn a_saved_word_comes_after_the_tables_first_of_its_code() {
    let typist = Typist::new();
    let table = wubi();
    let parts = typist.parts(&table, kept());
    parts.saved.remember(&u16s("kkkk"), &u16s("工工"));
    assert_eq!(texts(&typist.with(&table, parts).keys("kkkk").candidates), ["叫", "工工", "员", "天"]);
}

#[test]
fn a_pinyin_entry_is_never_first_however_often_the_tables_own_is_picked() {
    let typist = Typist::new();
    let meta = format!("header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\nheader.拼音=@\n{RULES}");
    let table = made(&meta, &["kkkl 呈", "kkkm 叫", "@kkka 卡"]);
    let options = TableOptions { auto_select_length: 3, auto_select: false, ..TableOptions::wubi_pinyin() };
    let mut t = typist.session(&table, options);
    let mut after = |text| {
        pick(&mut t, "kkk", text);
        let shown = texts(&t.keys("kkk").candidates);
        t.act(Action::Reset);
        shown
    };
    let once = after("叫");
    assert!(once[0] != "卡", "{once:?}");
    assert_eq!(after("叫")[0], "叫");
    after("卡");
    assert_ne!(after("卡")[0], "卡");
}

#[test]
fn the_text_before_orders_a_codes_candidates_till_a_key_the_app_takes_or_the_cursor_moves() {
    // the model weighs 亇 after 事
    type Before = fn(&mut Typing);
    let context = |t: &mut Typing, before: &str| {
        t.act(Action::Context(Context::of(u16s(before))));
    };
    let rows: Vec<(&str, Before, bool)> = vec![
        ("nothing before", |_| {}, false),
        (
            "事 typed",
            |t| {
                t.keys("g ");
            },
            true,
        ),
        (
            "a mark after it",
            |t| {
                t.keys("g ,");
            },
            false,
        ),
        (
            "the cursor still after it",
            |t| {
                t.keys("g ");
                t.act(Action::Context(Context::of(u16s("说事"))));
            },
            true,
        ),
        (
            "the cursor elsewhere",
            |t| {
                t.keys("g ");
                t.act(Action::Context(Context::of(u16s("天"))));
            },
            false,
        ),
        (
            "Enter, not passed on",
            |t| {
                t.keys("g ");
                t.act(Action::CommitRaw);
            },
            true,
        ),
        (
            "Enter the app took",
            |t| {
                t.keys("g ");
                t.act(Action::CommitRaw);
                t.session.passed_on();
            },
            false,
        ),
    ];
    let table = dictionary(&["g 事", "g 高", "abcd 丨", "abcd 亇"]);
    agree(rows.into_iter().map(|(why, before, after)| {
        let mut t = Typist::new().session(&table, kept());
        before(&mut t);
        (why, texts(&t.keys("abcd").candidates)[0] == "亇", after)
    }));
    let typist = Typist::new();
    let code = Code::new(kinds::table(&u16s("wubi")), u16s("abcd"));
    typist.habits.block_under(&code, &u16s("亇"), true);
    let mut t = typist.session(&table, kept());
    context(&mut t, "事");
    assert_eq!(texts(&t.keys("abcd").candidates), ["丨"]);
}

#[test]
fn what_is_deleted_right_after_is_taken_back() {
    type Typed = fn(&mut Typing);
    let glided = |t: &mut Typing, c: char| {
        assert!(
            !t.act(Action::Key { char: c as u16, glided: true, at: f32::NAN, touch: None, caps_lock: false }).handled
        )
    };
    // (why, typed after 天 is picked, Backspaces, the uses of 天 and of 叫 under kkkk after); no code starts with x
    let rows: Vec<(&str, Typed, usize, (i32, i32))> = vec![
        ("the pick deleted", |_| {}, 1, (0, 0)),
        (
            "a mark typed after it is what goes",
            |t| {
                t.keys(",");
            },
            1,
            (1, 0),
        ),
        (
            "so is a letter no code starts",
            |t| {
                t.keys("x");
            },
            1,
            (1, 0),
        ),
        (
            "a mark that ended a code",
            |t| {
                t.keys("kkkk,");
            },
            1,
            (1, 1),
        ),
        (
            "a letter that topped one",
            |t| {
                t.keys("kkkkx");
            },
            1,
            (1, 1),
        ),
        (
            "the code put in as typed",
            |t| {
                t.keys("kk");
                t.act(Action::CommitRaw);
            },
            2,
            (1, 0),
        ),
        ("a word the glide held back", |t| t.session.held_back(&u16s("话")), 1, (1, 0)),
        ("that and the pick before it", |t| t.session.held_back(&u16s("话")), 2, (0, 0)),
    ];
    // a glide's key no code takes is dropped, nothing in the field: the pick is still what goes
    let dropped = [("", ',', (0, 0)), ("", 'x', (0, 0)), ("kkkk", ',', (1, 0)), ("kkkk", 'x', (1, 0))];
    let table = wubi();
    let uses = |typed: &dyn Fn(&mut Typing), deletes| {
        let typist = Typist::new();
        let mut t = typist.session(&table, kept());
        pick(&mut t, "kkkk", "天");
        typed(&mut t);
        t.delete(deletes);
        end_run(&mut t);
        (typist.uses("kkkk", "天"), typist.uses("kkkk", "叫"))
    };
    agree(rows.into_iter().map(|(why, typed, deletes, left)| (why, uses(&typed, deletes), left)));
    for (keys, c, left) in dropped {
        let typed = |t: &mut Typing| {
            keys.chars().for_each(|k| drop(t.keys(&k.to_string())));
            glided(t, c);
        };
        assert_eq!(uses(&typed, 1), left, "{keys} {c}");
    }
}

#[test]
fn the_word_picked_by_the_same_keys_after_a_deletion_is_the_only_use_and_a_correction() {
    let typist = Typist::new();
    let mut t = typist.session(&dictionary(&["kkkk 人", "kkkk 山"]), kept());
    pick(&mut t, "kkkk", "人");
    t.delete(1);
    pick(&mut t, "kkkk", "山");
    assert_eq!((typist.uses("kkkk", "人"), typist.uses("kkkk", "山")), (0, 1));
    let code = Code::new(kinds::table(&u16s("wubi")), u16s("kkkk"));
    assert_eq!(typist.habits.corrections(&code, &Words::of(u16s("山"), Text::new())), 1);
}

#[test]
fn with_predictions_off_a_pick_is_learned_after_the_word_still_before_it() {
    // (why, the text before the cursor as 亇 is picked after 事, whether the two are learned as a pair)
    let rows = [
        ("the cursor where it was", None, true),
        ("after more text", Some("说事"), true),
        ("elsewhere", Some("天"), false),
    ];
    let table = dictionary(&["g 事", "g 高", "abcd 丨", "abcd 亇"]);
    agree(rows.map(|(why, before, learned)| {
        let typist = Typist::new();
        let mut parts = typist.parts(&table, kept());
        parts.language.as_mut().unwrap().predictor = None;
        let mut t = typist.with(&table, parts);
        t.keys("g ");
        if let Some(b) = before {
            t.act(Action::Context(Context::of(u16s(b))));
        }
        pick(&mut t, "abcd", "亇");
        (why, typist.pair("事", "亇"), learned)
    }));
}

#[test]
fn a_remembered_word_the_user_made_in_pinyin_is_the_word_before_the_next() {
    let typist = Typist::new();
    let table = dictionary(&["g 高", "g 事", "abcd 丨"]);
    let m = &typist.model;
    let mut user = UserModel::new(&m.data.dictionary, &m.data.vocabulary, Some(m.index), None, false);
    let reading = ["ren", "shan"].map(|s| syllables().id(s));
    user.own(&Entry::new(u16s("人山"), reading.to_vec()));
    let mut parts = typist.parts(&table, kept());
    let language = parts.language.as_mut().unwrap();
    language.predictor = None;
    language.user = TableUser::Held(Box::leak(Box::new(user)));
    parts.saved.remember(&u16s("abcd"), &u16s("人山"));
    let mut t = typist.with(&table, parts);
    pick(&mut t, "abcd", "人山");
    pick(&mut t, "g", "高");
    assert!(typist.pair("人山", "高"));
}

#[test]
fn a_word_of_the_tables_own_the_model_lacks_is_learned_by_its_text_never_made_the_users() {
    let typist = Typist::new();
    let mut t = typist.session(&dictionary(&["g 人", "g 事", "abcd 人山"]), kept());
    pick(&mut t, "g", "人");
    pick(&mut t, "abcd", "人山");
    assert!(typist.pair("人", "人山") && !typist.habits.is_word(&u16s("人山")));
}

#[test]
fn a_wildcards_commit_is_learned_whole_and_taken_back() {
    let typist = Typist::new();
    let mut t = typist.session(&wubi(), kept());
    pick(&mut t, "kzkk", "天");
    let used = || typist.log.lock().unwrap().state().word_uses.contains_key(&u16s("天"));
    assert!(used());
    t.delete(1);
    end_run(&mut t);
    assert!(!used());
}

#[test]
fn a_traditional_tables_characters_are_learned_simplified() {
    let typist = Typist::new();
    let table = dictionary(&["ig 說", "iggg 說", "ih 訂", "ihty 訂", "ihjx 尖", "igix 水"]);
    let mut parts = typist.parts(&table, TableOptions::wubi());
    parts.language.as_mut().unwrap().simplify = Box::new(|t| u16s(&lossy(t).replace('說', "说").replace('訂', "订")));
    let mut t = typist.with(&table, parts);
    t.keys("ig ih ");
    let learned = |text: &str| typist.log.lock().unwrap().state().word_uses.contains_key(&u16s(text));
    assert!(learned("说") && !learned("說"));
}

// 乵交, 乵亵 and 乭人 are the model's words; with [listed] the table has 乵交 too, second of its code
fn apart(listed: bool) -> Dictionary {
    let mut entries = vec!["wa 乵", "vb 交", "hh 乭", "ps 人", "kkkk 乵亵"];
    if listed {
        entries.extend(["wavb 天", "wavb 乵交"]);
    }
    dictionary(&entries)
}

// the codes typed each by itself, then the run of them ended
fn typed_apart(t: &mut Typing, codes: &str) {
    codes.split(' ').for_each(|c| _ = t.keys(&format!("{c} ")));
    t.act(Action::Reset);
}

fn reading_any(parts: &mut TableParts<'static>) {
    parts.language.as_mut().unwrap().pinyin = Box::new(|_| Some(u16s("ren ren")));
}

// @Uat("TBL-101")
#[test]
fn a_word_typed_a_character_at_a_time_is_learned_but_where_blocked_or_deleted_and_not_the_users_again() {
    type Before = fn(&Typist);
    let delete: Before = |t| t.habits.delete(&u16s("乵交"));
    let nothing = Given::default;
    // (why, what was done before, the other input methods' words, learned)
    let rows: [(&str, Before, Given, bool); 6] = [
        ("new", |_| {}, nothing(), true),
        (
            "blocked under its code",
            |t| {
                let code = Code::new(kinds::table(&u16s("wubi")), u16s("wavb"));
                t.habits.block_under(&code, &u16s("乵交"), true);
            },
            nothing(),
            false,
        ),
        ("blocked everywhere", |_| {}, Given { blocked: vec!["乵交"], ..nothing() }, false),
        ("deleted", delete, nothing(), false),
        (
            "deleted, then the user's again",
            |t| {
                t.habits.delete(&u16s("乵交"));
                t.log.lock().unwrap().make_mine(&u16s("乵交"), &u16s("ren ren"));
            },
            nothing(),
            true,
        ),
        ("deleted, then added by hand", delete, Given { added: vec!["乵交"], ..nothing() }, true),
    ];
    agree(rows.into_iter().map(|(why, before, shared, learned)| {
        let shared = Rc::new(shared);
        // its uses and whether it is the user's: where the table has it, where not
        let each = [true, false].map(|listed| {
            let typist = Typist::new();
            before(&typist);
            let table = apart(listed);
            let mut parts = TableParts { shared: shared.clone(), ..typist.parts(&table, kept()) };
            reading_any(&mut parts);
            let already = typist.habits.mine_order(&u16s("乵交")) >= 0;
            typed_apart(&mut typist.with(&table, parts), "wa vb");
            // a use of one the table has or the user's, another the user's now
            let expected = (i32::from(learned && (listed || already)), already || learned && !listed);
            ((typist.uses("wavb", "乵交"), typist.habits.mine_order(&u16s("乵交")) >= 0), expected)
        });
        (why, each.map(|e| e.0), each.map(|e| e.1))
    }));
}

fn field(t: &mut Typing) {
    t.act(Action::Context(Context { started: true, after: Some(Text::new()), ..Context::of(Text::new()) }));
}

// 乵交 and 人 to the model
// @Uat("TBL-11")
#[test]
fn a_run_typed_alone_is_learned_whole_at_once() {
    type Done = fn(&Typist, &mut Typing);
    // (why, before, typed, after, whether 乵交人 and 乵交 are the user's)
    let nothing: Done = |_, _| {};
    let rows: [(&str, Done, &str, Done, [bool; 2]); 6] = [
        ("alone", nothing, "wa vb ps ", nothing, [true, true]),
        ("after a word picked", |_, t| _ = pick(t, "kkkk", "乵亵"), "wa vb ps ", nothing, [false, true]),
        ("deleted before", |l, _| l.habits.delete(&u16s("乵交人")), "wa vb ps ", nothing, [false, true]),
        ("where nothing is learned", |_, t| t.session.set_learning(false), "wa vb ps ", nothing, [false, false]),
        (
            "left for a field that learns nothing",
            nothing,
            "wa vb ps ",
            |_, t| t.session.set_learning(false),
            [true, true],
        ),
        ("more than four", nothing, "wa vb ps ps ps ", nothing, [false, true]),
    ];
    agree(rows.map(|(why, before, codes, after, expected)| {
        let typist = Typist::new();
        let table = apart(false);
        let mut parts = typist.parts(&table, kept());
        reading_any(&mut parts);
        let mut t = typist.with(&table, parts);
        field(&mut t);
        before(&typist, &mut t);
        t.keys(codes);
        after(&typist, &mut t);
        // as a field left: the reset, then the next one's context
        t.act(Action::Reset);
        field(&mut t);
        (why, ["乵交人", "乵交"].map(|w| typist.habits.mine_order(&u16s(w)) >= 0), expected)
    }));
}

// each copy is the whole record's again, and there was one a word
#[test]
fn learning_from_a_run_copies_no_state() {
    let typist = Typist::new();
    let table = apart(true);
    let mut parts = typist.parts(&table, kept());
    reading_any(&mut parts);
    typed_apart(&mut typist.with(&table, parts), "hh ps wa vb");
    assert!(typist.habits.mine_order(&u16s("乭人")) >= 0 && typist.uses("wavb", "乵交") == 1);
    assert_eq!(typist.user.borrow().as_ref().map(UserSide::states_copied), Some(0));
}

// @Uat("TBL-113")
#[test]
fn a_word_typed_a_character_at_a_time_is_first_after_the_word_it_followed() {
    // (why, what is typed before, the word before)
    let rows = [("after a word picked", "kkkk", "乵亵"), ("after one typed so too", "hh ps", "乭人")];
    agree(rows.map(|(why, before, prev)| {
        let typist = Typist::new();
        let mut t = typist.session(&apart(true), kept());
        (0..2).for_each(|_| typed_apart(&mut t, &format!("{before} wa vb")));
        let code = Code::new(kinds::table(&u16s("wubi")), u16s("wavb"));
        let first = |prev: &str| typist.habits.first(&code, &u16s(prev)).map(|w| lossy(&w.text));
        (why, [prev, "", "人"].map(first), [Some("乵交".into()), None, None])
    }));
}

// 丁訂 is 乵交 simplified: 丁, which simplified text has too, only beside 訂
// @Uat("TBL-115")
#[test]
fn a_traditional_word_typed_a_character_at_a_time_is_a_use_where_the_table_has_it_and_never_the_users() {
    type Before = fn(&Typist);
    type Blocked = &'static [&'static str];
    let delete: Before = |t| t.habits.delete(&u16s("乵交"));
    // (why, whether the table has 丁訂, what is blocked everywhere, what was done before, its uses, whether 乵交 is the
    // user's after)
    let rows: [(&str, bool, Blocked, Before, i32, bool); 7] = [
        ("the table's own", true, &[], |_| {}, 1, false),
        ("blocked everywhere as the table writes it", true, &["丁訂"], |_| {}, 0, false),
        ("blocked everywhere simplified, in pinyin", true, &["乵交"], |_| {}, 0, false),
        (
            "blocked under its code",
            true,
            &[],
            |t| {
                let code = Code::new(kinds::table(&u16s("wubi")), u16s("wavb"));
                t.habits.block_under(&code, &u16s("丁訂"), true);
            },
            0,
            false,
        ),
        ("deleted as it is simplified", true, &[], delete, 0, false),
        ("not the table's: its code would never offer it", false, &[], |_| {}, 0, false),
        (
            "nor is it a use of the user's, simplified",
            false,
            &[],
            |t| t.log.lock().unwrap().make_mine(&u16s("乵交"), &u16s("ren ren")),
            0,
            true,
        ),
    ];
    agree(rows.map(|(why, listed, blocked, before, uses, mine)| {
        let typist = Typist::new();
        before(&typist);
        let table = dictionary(&["wa 丁", "vb 訂", "wavb 丁訂"][..if listed { 3 } else { 2 }]);
        let shared = Rc::new(Given { blocked: blocked.to_vec(), ..Given::default() });
        let mut parts = TableParts { shared, ..typist.parts(&table, kept()) };
        let simplifier = Simplifier::read("訂\t交\n丁\t乵 丁\n".as_bytes(), b"");
        parts.language.as_mut().unwrap().simplify = Box::new(move |t| simplifier.simplify(t));
        reading_any(&mut parts);
        typed_apart(&mut typist.with(&table, parts), "wa vb");
        let is_mine = |text: &str| typist.habits.mine_order(&u16s(text)) >= 0;
        let got = (typist.uses("wavb", "丁訂"), is_mine("乵交"), is_mine("丁訂") || is_mine("丁交"));
        (why, got, (uses, mine, false))
    }));
}

// @Uat("TBL-111")
#[test]
fn a_word_of_the_users_can_be_deleted_in_a_table_a_merged_dictionarys_only_blocked() {
    let rows = [
        ("added by hand", vec!["人山"], false, true),
        ("imported", vec![], true, true),
        ("a merged dictionary's", vec![], false, false),
    ];
    agree(rows.map(|(why, added, imported, deletes)| {
        let typist = Typist::new();
        if imported {
            one_import(&typist);
        }
        let table = wubi();
        let shared = Given { words: vec![("wqiy", "人山")], added, blockable: true, ..Given::default() };
        let mut t = typist.with(&table, TableParts { shared: Rc::new(shared), ..typist.parts(&table, kept()) });
        let shown = texts(&t.keys("wqiy").candidates);
        let at = shown.iter().position(|c| c == "人山").unwrap_or_else(|| panic!("{shown:?}")) as i32;
        (why, [Offer::Forget, Offer::Block].map(|o| t.session.offers(at).has(o)), [deletes, true])
    }));
}

// 五笔拼音: one character by its code, the next by its pinyin
// @Uat("TBL-114")
#[test]
fn a_word_typed_by_its_codes_and_by_pinyin_in_turn_is_the_users_under_its_code() {
    let meta = format!("header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\nheader.拼音=@\n{RULES}");
    let table = made(&meta, &["wa 乵", "vb 交", "@jiao 交"]);
    agree(["wa vb", "wa jiao", "wa"].map(|codes| {
        let typist = Typist::new();
        let mut parts = typist.parts(&table, TableOptions { auto_select: false, ..TableOptions::wubi_pinyin() });
        reading_any(&mut parts);
        typed_apart(&mut typist.with(&table, parts), codes);
        (codes, typist.habits.mine_order(&u16s("乵交")) >= 0, codes != "wa")
    }));
}

// 陈 and 礴 have codes ending ai, which 五笔拼音's zai matches with its z a wildcard
fn zai(options: impl Fn() -> TableOptions, mut check: impl FnMut(&mut Typing)) {
    let typist = Typist::new();
    let meta = format!("header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\nheader.拼音=@\n{RULES}");
    let entries = ["bai 陈", "dai 礴", "da 左", "@zai 再", "@zai 在", "@zaijian 再见", "@zhong 中", "@zhong 重"];
    let table = made(&meta, &entries);
    check(&mut typist.session(&table, options()));
}

// @Uat("TBL-118")
#[test]
fn a_z_in_what_pinyin_spells_is_a_letter_not_the_wildcard() {
    zai(TableOptions::wubi_pinyin, |t| {
        let mut listed = |keys: &str| {
            let shown = texts(&t.keys(keys).candidates);
            t.act(Action::Reset);
            shown
        };
        assert_eq!(listed("zai"), ["再", "在", "陈", "礴", "再见"]);
        assert_eq!(listed("dz"), ["左"], "no pinyin starts so: the wildcard");
        for _ in 0..2 {
            pick(t, "zai", "在");
            pick(t, "zhong", "重");
        }
        let first = |t: &mut Typing, keys: &str| {
            let shown = texts(&t.keys(keys).candidates)[0].clone();
            let offers = t.session.offers(0);
            t.act(Action::Reset);
            (shown, [Offer::Forget, Offer::Pin, Offer::Demote, Offer::Block].map(|o| offers.has(o)))
        };
        assert_eq!(first(t, "zai"), ("在".into(), [true; 4]));
        assert_eq!(first(t, "zhong"), ("重".into(), [true; 4]));
        assert_eq!(first(t, "dz"), ("左".into(), [false; 4]));
    });
}

// @Uat("TBL-118")
#[test]
fn a_wildcards_guess_at_what_pinyin_spells_keeps_its_whole_code_as_the_hint() {
    zai(TableOptions::wubi_pinyin, |t| {
        let s = t.keys("zai");
        assert_eq!(lossy(&s.hints[2]), "bai", "{:?}", texts(&s.candidates));
    });
}

#[test]
fn the_end_of_a_text_read_begins_no_word_before_the_next() {
    // 万亾 is a word of the model's
    let table = dictionary(&["g 亾", "abcd 丨", "abcd 亇"]);
    let (whole, own) = (("万亾", "亾"), ("亾", "万亾"));
    let rows = [
        ("there still", false, 0, whole),
        ("a phone's, cleared", true, 0, whole),
        ("a computer's, read", true, 1, own),
    ];
    agree(rows.map(|(why, cleared, read_to, (prev, not))| {
        let typist = Typist::new();
        let mut t = typist.with(&table, typist.parts(&table, kept()));
        t.act(Action::Context(Context { cleared, read_to, ..Context::of(u16s("万")) }));
        t.keys("g ");
        pick(&mut t, "abcd", "亇");
        (why, (typist.pair(prev, "亇"), typist.pair(not, "亇")), (true, false))
    }));
}
