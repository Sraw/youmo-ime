// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 整句连打 and the learning record: what a sentence teaches its codes, and what it reads by them.

use super::sentence::{TABLE, first, hold, listed, pick, row, sentences, typing};
use super::*;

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

// characters typed on end make the word they make typed one by one
#[test]
fn characters_of_a_sentence_make_a_word_as_typed_apart() {
    let table = dictionary(&["wa 乵", "vb 交", "hh 乭", "ps 人", "kkkk 乵亵"]);
    // parted by 分词 or not
    for keys in ["wavb ", "wa'vb "] {
        let typist = Typist::new();
        let mut parts = typist.parts(&table, sentences());
        parts.language.as_mut().unwrap().pinyin = Box::new(|_| Some(u16s("ren ren")));
        let mut t = typist.with(&table, parts);
        t.keys(keys);
        t.act(Action::Reset);
        assert!(typist.habits.mine_order(&u16s("乵交")) >= 0, "{keys}");
    }
}
