// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 整句连打 and the learning record: what a sentence teaches its codes, and what it reads by them.

use super::learning::one_import;
use super::sentence::{TABLE, first, hold, listed, pick, row, sentences, typing};
use super::*;
use crate::text::code_point_count;

fn put_in(t: &mut Typing, keys: &str) -> String {
    let s = t.keys(&format!("{keys} "));
    t.act(Action::Reset);
    lossy(&s.commit)
}

// [keys] typed, the [k]th part's word changed to [text], the sentence put in
fn put_changed(t: &mut Typing, keys: &str, k: usize, text: &str) -> String {
    t.keys(keys);
    hold(t, k);
    pick(t, text);
    put_in(t, "")
}

fn codes_list(t: &mut Typing, keys: &str) -> String {
    t.keys(keys);
    let f = first(t);
    t.act(Action::Reset);
    f
}

// what is counted of the words here, what is first, which follows which, whose they are
fn record(typist: &Typist) -> (Vec<i32>, Vec<String>, Vec<bool>) {
    let coded = [("gkih", "事"), ("aaaa", "工"), ("aaaa", "恭恭敬敬"), ("wqvb", "你好"), ("trnt", "我")];
    let uses = coded.map(|(keys, text)| typist.uses(keys, text)).to_vec();
    let words = ["事", "工", "恭恭敬敬", "你好", "我"];
    let mine = words.map(|w| typist.habits.mine_order(&u16s(w)) >= 0);
    let log = typist.log.lock().unwrap();
    let s = log.state();
    let mut firsts: Vec<String> = s
        .firsts
        .iter()
        .filter(|(_, f)| f.first.is_some() || !f.set.is_empty())
        .map(|(k, _)| lossy(&k.code.keys))
        .collect();
    firsts.sort();
    let paired = |w: &str| s.pairs.iter().any(|(p, c)| (p.prev == u16s(w) || p.next == u16s(w)) && c.count > 0);
    let known = words.iter().zip(mine).map(|(w, mine)| mine || paired(w)).collect();
    (uses, firsts, known)
}

#[test]
fn a_sentences_words_are_counted_each_under_its_own_code_and_after_the_one_before() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    assert_eq!(put_in(&mut t, "wqvbgkih"), "你好事");
    assert_eq!((typist.uses("wqvb", "你好"), typist.uses("gkih", "事")), (1, 1));
    assert_eq!(typist.uses("wqvbgkih", "你好事"), 0);
    assert!(typist.pair("你好", "事"));
}

// @Uat("TBL-465")
#[test]
fn a_word_changed_in_a_sentence_goes_first_by_itself_and_one_picked_by_itself_first_in_a_sentence() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    assert_eq!(codes_list(&mut t, "aaaa"), "工");
    for _ in 0..2 {
        assert_eq!(put_changed(&mut t, "gkihaaaa", 1, "恭恭敬敬"), "事恭恭敬敬");
    }
    assert_eq!(codes_list(&mut t, "gkihaaaa"), "事恭恭敬敬");
    // after the same word, as learned
    t.keys("gkih ");
    assert_eq!(codes_list(&mut t, "aaaa"), "恭恭敬敬");

    let other = Typist::new();
    let mut t = typing(&other, sentences());
    for _ in 0..2 {
        t.keys("gkih aaaa");
        pick(&mut t, "恭恭敬敬");
        t.act(Action::Reset);
    }
    assert_eq!(codes_list(&mut t, "gkihaaaa"), "事恭恭敬敬");
}

#[test]
fn a_word_pinned_under_its_code_is_the_sentences_too_till_unpinned() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("aaaa");
    let at = listed(&mut t).iter().position(|l| l == "恭恭敬敬").expect("listed") as i32;
    t.act(Action::Pin(at));
    t.act(Action::Reset);
    assert_eq!(codes_list(&mut t, "gkihaaaa"), "事恭恭敬敬");
    t.keys("aaaa");
    t.act(Action::Unpin(0));
    t.act(Action::Reset);
    assert_eq!(codes_list(&mut t, "gkihaaaa"), "事工");
}

#[test]
fn where_the_user_parted_the_keys_after_a_word_they_are_parted_so_again() {
    // wqvb is 你好 and, parted, 你 and 好
    let mut entries = TABLE.to_vec();
    entries.push("vb 好");
    let typist = Typist::new();
    let mut t = typist.session(&dictionary(&entries), sentences());
    assert_eq!(codes_list(&mut t, "gkihwqvb"), "事你好");
    let parted = "gkihwq'vb";
    t.keys(parted);
    assert_eq!(row(&t.act(Action::Step(0))), "gkih wq'vb");
    t.act(Action::Reset);
    for _ in 0..2 {
        assert_eq!(put_in(&mut t, parted), "事你好");
    }
    t.keys("gkihwqvb");
    assert_eq!(row(&t.act(Action::Step(0))), "gkih wq vb");
}

// @Uat("TBL-465")
#[test]
fn a_sentence_deleted_leaves_the_record_as_before() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    let before = record(&typist);
    t.keys("wqvbgkihaaaa");
    hold(&mut t, 2);
    pick(&mut t, "恭恭敬敬");
    t.keys(" ");
    assert_ne!(record(&typist), before);
    t.delete("你好事恭恭敬敬".chars().count());
    // the field is read as the next key comes
    t.act(Action::Reset);
    assert_eq!(record(&typist), before);
}

// @Uat("TBL-465")
#[test]
fn a_field_that_learns_nothing_is_taught_nothing_by_a_sentence() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    let before = record(&typist);
    t.session.set_learning(false);
    put_changed(&mut t, "wqvbgkihaaaa", 2, "恭恭敬敬");
    assert_eq!(record(&typist), before);
}

#[test]
fn a_wildcards_word_is_learned_after_the_one_before_it_and_not_under_the_keys_typed() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    assert_eq!(put_in(&mut t, "gzihwqvb"), "事你好");
    assert_eq!((typist.uses("gzih", "事"), typist.uses("gkih", "事"), typist.uses("wqvb", "你好")), (0, 0, 1));
    assert!(typist.pair("事", "你好"));
}

#[test]
fn a_word_put_last_under_its_code_is_read_only_where_no_other_is() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    let code = |keys: &str| Code::new(kinds::table(&u16s("wubi")), u16s(keys));
    typist.habits.demote(&code("aaaa"), &u16s("工"), &[], true);
    typist.habits.demote(&code("gkih"), &u16s("事"), &[], true);
    assert_eq!(codes_list(&mut t, "gkihaaaa"), "事式式");
}

fn names() -> Dictionary {
    dictionary(&[
        "wa 乵",
        "vb 交",
        "hh 乭",
        "ps 人",
        "kkkk 乵亵",
        "xx 丁",
        "yy 訂",
        "qq 亵",
        "ll 山",
        "hhps 乭人",
        "yyxx 訂丁",
    ])
}

fn typing_names(typist: &Typist, shared: Given, options: TableOptions) -> Typing {
    let table = names();
    let mut parts = TableParts { shared: Rc::new(shared), ..typist.parts(&table, options) };
    let l = parts.language.as_mut().unwrap();
    l.pinyin = Box::new(|t| Some(u16s(&vec!["ren"; code_point_count(t)].join(" "))));
    l.simplify = Box::new(|t| u16s(&lossy(t).replace('訂', "交").replace('丁', "乵")));
    typist.with(&table, parts)
}

fn mine(typist: &Typist, text: &str) -> bool {
    typist.habits.mine_order(&u16s(text)) >= 0
}

// a new field the app says is empty: what is deleted there is known
fn empty_field(t: &mut Typing) {
    let after = Some(Text::new());
    t.act(Action::Context(Context { host: true, started: true, said: true, after, ..Context::of(Text::new()) }));
}

// the words told of that are the user's after each of [times] the [keys] are put in
fn learned(typist: &Typist, t: &mut Typing, keys: &str, word: &str, times: usize) -> Vec<bool> {
    let each = |_| {
        put_in(t, keys);
        mine(typist, word)
    };
    (0..times).map(each).collect()
}

// @Uat("TBL-466")
#[test]
fn what_is_put_in_twice_whole_is_the_users_word_as_in_pinyin() {
    type Before = fn(&Typist);
    type Row = (&'static str, Before, Given, &'static str, &'static str, [bool; 2]);
    let nothing: Before = |_| {};
    let delete: Before = |t| t.habits.delete(&u16s("乭乵亵"));
    let block: Before = |t| {
        let code = Code::new(kinds::table(&u16s("wubi")), names().encode(&u16s("乭乵亵")).unwrap());
        t.habits.block_under(&code, &u16s("乭乵亵"), true);
    };
    let none = Given::default;
    // (why, before, the other input methods' words, keys, the word, whether it is the user's after each time)
    let rows: [Row; 12] = [
        ("a character and a word", nothing, none(), "hh'kkkk", "乭乵亵", [false, true]),
        ("characters alone, parted or not", nothing, none(), "wavb", "乵交", [false, true]),
        ("the same parted", nothing, none(), "wa'vb", "乵交", [false, true]),
        ("two words", nothing, none(), "kkkk'kkkk", "乵亵乵亵", [false, true]),
        ("five characters", nothing, none(), "kkkk'kkkk'ps", "乵亵乵亵人", [false, false]),
        ("a new word inside a longer sentence", nothing, none(), "kkkk'wa'vb'ps", "乵交", [false, false]),
        ("the table's own", nothing, none(), "hh'ps", "乭人", [false, false]),
        ("deleted", delete, none(), "hh'kkkk", "乭乵亵", [false, false]),
        ("blocked", nothing, Given { blocked: vec!["乭乵亵"], ..none() }, "hh'kkkk", "乭乵亵", [false, false]),
        ("blocked under its code", block, none(), "hh'kkkk", "乭乵亵", [false, false]),
        ("traditional, learned simplified", nothing, none(), "xx'yy", "乵交", [false, true]),
        ("traditional, the table's own", nothing, none(), "yy'xx", "交乵", [false, false]),
    ];
    agree(rows.map(|(why, before, shared, keys, word, expected)| {
        let typist = Typist::new();
        before(&typist);
        let mut t = typing_names(&typist, shared, sentences());
        (why, learned(&typist, &mut t, keys, word, 2), expected.to_vec())
    }));
}

// @Uat("TBL-466")
#[test]
fn what_is_deleted_or_typed_where_nothing_is_learned_is_no_time_it_was_put_in() {
    let word = "乭乵亵";
    let typist = Typist::new();
    let mut t = typing_names(&typist, Given::default(), sentences());
    let pending = || typist.habits.pending_reading(&u16s(word)).map(|r| lossy(&r));
    for _ in 0..2 {
        empty_field(&mut t);
        t.keys("hh'kkkk ");
        assert_eq!(pending().as_deref(), Some("ren ren ren"));
        t.delete(3);
        t.act(Action::Reset);
        assert_eq!((pending(), mine(&typist, word)), (None, false));
    }
    t.session.set_learning(false);
    assert_eq!(learned(&typist, &mut t, "hh'kkkk", word, 2), [false, false]);
    assert_eq!(pending(), None);
    t.session.set_learning(true);
    put_in(&mut t, "hh'kkkk");
    // the time that made it a word taken back, the one before stands
    empty_field(&mut t);
    t.keys("hh'kkkk ");
    assert!(mine(&typist, word));
    t.delete(3);
    t.act(Action::Reset);
    assert_eq!((pending().is_some(), mine(&typist, word)), (true, false));
}

// @Uat("TBL-466")
#[test]
fn nothing_is_cut_out_of_what_is_typed_code_by_code_either() {
    for (options, expected) in [(sentences(), false), (kept(), true)] {
        let typist = Typist::new();
        let mut t = typing_names(&typist, Given::default(), options);
        t.keys("wa vb ");
        t.act(Action::Reset);
        assert_eq!(mine(&typist, "乵交"), expected);
    }
}

#[test]
fn an_import_put_in_a_part_at_a_time_is_the_users_the_second_time_too() {
    let typist = Typist::new();
    one_import(&typist);
    let mut t = typing_names(&typist, Given::default(), sentences());
    assert_eq!(learned(&typist, &mut t, "ps'll", "人山", 2), [false, true]);
}
