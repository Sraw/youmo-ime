// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A tap off a key's middle read as the key beside it, and what the code so read then does.

use super::super::slips::SLIPS;
use super::*;
use crate::pinyin::{Near, Touch};

// 仓颉's and 二笔's way: a key leading nowhere goes into the code
fn no_topping() -> TableOptions {
    TableOptions { no_match_auto_select_length: 0, ..TableOptions::default() }
}

fn full(length: i32) -> TableOptions {
    TableOptions { auto_select_length: length, ..no_topping() }
}

// a QWERTY key 36 by 50 dp tapped [dx], [dy] of it off its middle, [near] beside it
fn touch(dx: f32, dy: f32, near: &[(char, f32, f32)]) -> Touch {
    let near = near.iter().map(|&(c, nx, ny)| Near { char: c as u16, nx, ny, nw: 1.0, nh: 1.0, stacked: false });
    Touch { dx, dy, width_dp: 36.0, height_dp: 50.0, stacked: false, near: near.collect() }
}

// w left of e, r right of it, d below
fn e(dx: f32, dy: f32) -> Touch {
    touch(dx, dy, &[('w', -1.0, 0.0), ('r', 1.0, 0.0), ('d', 0.25, 1.0)])
}

fn o_toward_i(dx: f32) -> Touch {
    touch(dx, 0.0, &[('i', -1.0, 0.0), ('p', 1.0, 0.0)])
}

fn slipping(table: &Dictionary, options: TableOptions) -> Typing {
    let typist = Typist::new();
    let parts = TableParts { slips: Some(SLIPS), language: None, ..typist.parts(table, options) };
    typist.with(table, parts)
}

impl Typing {
    /// [keys] on target, then [last] tapped at [touch]: what was committed and what the last key left.
    fn tap(&mut self, keys: &str, last: char, touch: Touch) -> (String, Snapshot) {
        let mut commit = String::new();
        for k in keys.chars() {
            commit += &lossy(&self.keys(&k.to_string()).commit);
        }
        let key = Action::Key { char: last as u16, glided: false, at: f32::NAN, touch: Some(touch), caps_lock: false };
        let s = self.act(key);
        (commit + &lossy(&s.commit), s)
    }
}

#[test]
fn a_key_leading_nowhere_is_read_as_the_key_its_tap_leans_to_where_that_leads_on() {
    let table = || {
        dictionary(&[
            "a 工",
            "ab 丙",
            "abr 甲",
            "abrr 甲甲",
            "abw 乙",
            "abww 乙乙",
            "abd 丁",
            "abdd 丁丁",
            "r 白",
            "e 月",
            "ee 朋",
        ])
    };
    let keys = TableOptions { selection_keys: u16s("r"), end_keys: u16s("w"), ..no_topping() };
    let wild = TableOptions { matching_key: Some(b'z' as u16), ..no_topping() };
    let wild_near = TableOptions { matching_key: Some(b'r' as u16), ..no_topping() };
    let pinyin_near = TableOptions { pinyin_key: Some(b'r' as u16), ..no_topping() };
    type Row<'a> = (&'a str, Dictionary, TableOptions, &'a str, Touch, (&'a str, &'a str));
    let rows: Vec<Row> = vec![
        ("toward r", table(), no_topping(), "ab", e(0.45, 0.0), ("", "abr")),
        ("toward w", table(), no_topping(), "ab", e(-0.45, 0.0), ("", "abw")),
        ("toward d", table(), no_topping(), "ab", e(0.1, 0.45), ("", "abd")),
        ("in its middle", table(), no_topping(), "ab", e(0.0, 0.0), ("", "abe")),
        (
            "the nearest leads nowhere: the next that does",
            dictionary(&["ab 丙", "abw 乙", "abww 乙乙", "abd 丁", "abdd 丁丁"]),
            no_topping(),
            "ab",
            e(0.45, 0.35),
            ("", "abd"),
        ),
        ("none beside it leads on", dictionary(&["ab 丙", "abc 甲"]), no_topping(), "ab", e(0.45, 0.0), ("", "abe")),
        (
            "the code as typed has entries",
            dictionary(&["ab 丙", "abe 月", "abee 月月", "abr 甲", "abrr 甲甲"]),
            no_topping(),
            "ab",
            e(0.49, 0.0),
            ("", "abe"),
        ),
        ("a code's first key", dictionary(&["r 白", "ra 白白"]), no_topping(), "", e(0.49, 0.0), ("", "")),
        ("after a full code", table(), no_topping(), "abrr", e(0.49, 0.0), ("甲甲", "e")),
        ("after the wildcard", table(), wild, "az", e(0.49, 0.0), ("", "aze")),
        ("toward the wildcard", table(), wild_near, "ab", e(0.45, 0.0), ("", "abe")),
        ("toward the pinyin key", table(), pinyin_near, "ab", e(0.45, 0.0), ("", "abe")),
        ("toward a selection key", table(), keys.clone(), "ab", e(0.45, 0.0), ("", "abe")),
        ("toward a key ending codes", table(), keys, "ab", e(-0.45, 0.0), ("", "abe")),
    ];
    agree(rows.into_iter().map(|(why, table, options, keys, touch, (commit, preedit))| {
        let (c, s) = slipping(&table, options).tap(keys, 'e', touch);
        (why, (c, lossy(&s.preedit)), (commit.to_string(), preedit.to_string()))
    }));
}

#[test]
fn a_key_that_would_commit_is_read_as_its_neighbour_only_at_the_edge() {
    // wq is 你's whole code; wqii leads on from wqi
    let wubi = dictionary(&["w 人", "wq 你", "wqiu 们", "wqii 他", "o 火", "oo 炎", "u 立"]);
    let no_top = || TableOptions { top_on_next: false, ..TableOptions::wubi() };
    let rows = [
        ("off-centre: the next code's", TableOptions::wubi(), "wq", -0.3, ("你", "o")),
        ("off-centre, 顶字 off: it would commit nothing", no_top(), "wq", -0.3, ("", "wqi")),
        ("nearer", TableOptions::wubi(), "wq", -0.44, ("", "wqi")),
        ("the edge", TableOptions::wubi(), "wq", -0.49, ("", "wqi")),
        ("a part of a code, its first committed all the same", TableOptions::wubi(), "wqi", -0.3, ("他", "o")),
    ];
    agree(rows.map(|(why, options, keys, dx, (commit, preedit))| {
        let (c, s) = slipping(&wubi, options).tap(keys, 'o', o_toward_i(dx));
        (why, (c, lossy(&s.preedit)), (commit.to_string(), preedit.to_string()))
    }));
    // u at y's edge leads to 你, which it would commit anyway: nothing gained
    let same = dictionary(&["w 人", "wq 你", "wqiy 你", "wqvb 你好", "u 立", "uu 闭", "y 主"]);
    let u = touch(-0.49, 0.0, &[('y', -1.0, 0.0), ('i', 1.0, 0.0)]);
    let (commit, s) = slipping(&same, TableOptions::wubi()).tap("wqi", 'u', u);
    assert_eq!((commit.as_str(), lossy(&s.preedit)), ("你", "u".into()));
}

#[test]
fn a_key_is_never_read_as_one_leading_to_pinyin_alone_nor_the_pinyin_key_as_another() {
    let spelt = made(
        &format!("header.键码=abcdefghijklmnopqrstuvwxy\nheader.码长=4\nheader.拼音=@\n{RULES}"),
        &["ab 丙", "@abr 甲", "e 月", "ee 朋"],
    );
    let (commit, s) = slipping(&spelt, TableOptions::wubi_pinyin()).tap("ab", 'e', e(0.49, 0.0));
    assert_eq!((commit.as_str(), lossy(&s.preedit)), ("丙", "e".into()));

    let erbi = dictionary(&["ab 丙", "abr 甲", "abp 乙", "r 白", "e 月", "ee 朋"]);
    let bracket = touch(-0.49, 0.0, &[('p', -1.0, 0.0), (']', 1.0, 0.0)]);
    let (commit, s) = slipping(&erbi, TableOptions::erbi()).tap("ab", '[', bracket);
    assert_eq!((commit.as_str(), s.handled), ("丙", false));
    // ab is a whole code, but 二笔 tops nothing: read at an empty code's floor
    assert_eq!(lossy(&slipping(&erbi, TableOptions::erbi()).tap("ab", 'e', e(0.3, 0.0)).1.preedit), "abr");
}

#[test]
fn a_code_with_a_key_so_read_waits_to_be_committed() {
    let lone = dictionary(&["a 工", "ab 丙", "abw 乙", "abd 丁", "abdd 丁丁", "r 白", "re 白月"]);
    let waiting = |table: &Dictionary, options| {
        let mut t = slipping(table, options);
        let (commit, s) = t.tap("ab", 'e', e(-0.45, 0.0));
        assert_eq!((commit.as_str(), lossy(&s.preedit)), ("", "abw".into()));
        t
    };
    let next = |t: &mut Typing, k: &str| {
        let s = t.keys(k);
        (lossy(&s.commit), lossy(&s.preedit), s.handled)
    };
    let mut t = waiting(&lone, full(3));
    // deleted and typed on target, it commits itself again
    t.act(Action::Backspace);
    assert_eq!(lossy(&t.keys("w").commit), "乙");

    let digits = TableOptions { selection_keys: u16s("123"), ..full(3) };
    let no_top = TableOptions { auto_select: false, top_on_next: false, ..full(3) };
    let no_auto = TableOptions { auto_select: false, ..full(3) };
    let two = dictionary(&["ab 丙", "abw 乙", "abw 乚", "r 白"]);
    let on = dictionary(&["ab 丙", "abw 乙", "abwd 乙丁", "d 丁"]);
    type Row<'a> = (&'static str, &'a Dictionary, TableOptions, &'static str, (&'static str, &'static str, bool));
    let rows: Vec<Row> = vec![
        ("a key that cannot go on commits it", &lone, full(3), "r", ("乙", "r", true)),
        ("a space", &lone, full(3), " ", ("乙", "", true)),
        ("a mark, then the app's", &lone, full(3), ",", ("乙", "", false)),
        ("a selection key", &lone, digits, "1", ("乙", "", true)),
        ("a key that goes on", &on, full(3), "d", ("", "abwd", true)),
        ("two candidates: it would not have committed itself", &two, full(3), "r", ("", "abwr", true)),
        ("顶字 off", &lone, no_top, "r", ("", "abwr", true)),
        ("shorter than a code that commits itself", &lone, full(4), "r", ("", "abwr", true)),
        ("only 自动上屏 off: every lone code waits so", &lone, no_auto, "r", ("乙", "r", true)),
    ];
    agree(rows.into_iter().map(|(why, table, options, key, (commit, preedit, handled))| {
        (why, next(&mut waiting(table, options), key), (commit.into(), preedit.into(), handled))
    }));

    // 五笔: wqiu's lone 们 waits, committed once by the key that cannot go on
    let wubi = dictionary(&["w 人", "wq 你", "wqiu 们", "o 火", "oo 炎", "u 立"]);
    let mut t = slipping(&wubi, TableOptions::wubi());
    t.tap("wq", 'o', o_toward_i(-0.49));
    assert_eq!(next(&mut t, "u"), ("".into(), "wqiu".into(), true));
    assert_eq!(next(&mut t, "o"), ("们".into(), "o".into(), true));
}

#[test]
fn the_key_after_a_waiting_code_is_read_as_one_that_would_commit_it() {
    let table = dictionary(&["ab 丙", "abw 梢", "abwe 鬱", "r 白", "e 月"]);
    let waiting = || {
        let typist = Typist::new();
        let mut language = TableLanguage::of(typist.model.words);
        // 生僻字屏蔽 holds 鬱 back, so 梢 is alone; abwe leads on all the same
        language.held = Box::new(|t| t == u16s("鬱"));
        let parts = TableParts { slips: Some(SLIPS), language: Some(language), ..typist.parts(&table, full(3)) };
        let mut t = typist.with(&table, parts);
        t.tap("ab", 'e', e(-0.45, 0.0));
        t
    };
    let r = |dx| touch(dx, 0.0, &[('e', -1.0, 0.0), ('t', 1.0, 0.0)]);
    let (commit, s) = waiting().tap("", 'r', r(-0.3));
    assert_eq!((commit.as_str(), lossy(&s.preedit)), ("梢", "r".into()));
    let (commit, s) = waiting().tap("", 'r', r(-0.49));
    assert_eq!((commit.as_str(), lossy(&s.preedit)), ("", "abwe".into()));
}

#[test]
fn every_key_so_read_is_marked_and_keeps_its_mark_as_others_come_and_go() {
    let table = dictionary(&["ab 丙", "abr 甲", "abrr 甲甲", "abrw 甲乙", "aebr 乙"]);
    let mut t = slipping(&table, full(0));
    assert_eq!(t.keys("ab").preedit_marks, []);
    assert_eq!(t.tap("", 'e', e(0.45, 0.0)).1.preedit_marks, [(2, 2)]);
    assert_eq!(t.tap("", 'e', e(-0.45, 0.0)).1.preedit_marks, [(2, 2), (3, 3)]);
    assert_eq!(t.act(Action::Backspace).preedit_marks, [(2, 2)]);
    assert_eq!(lossy(&t.act(Action::Select(0)).commit), "甲");
    assert_eq!(t.keys("ab").preedit_marks, []);

    let mut mid = slipping(&table, full(0));
    mid.tap("ab", 'e', e(0.45, 0.0));
    mid.act(Action::Cursor(1));
    assert_eq!(mid.keys("e").preedit_marks, [(3, 3)]);
    mid.act(Action::Cursor(4));
    assert_eq!(mid.act(Action::Backspace).preedit_marks, []);
}

#[test]
fn of_two_keys_as_near_the_one_whose_word_is_likelier_is_read() {
    // 一 is likelier than 乱 in the model
    let typist = Typist::new();
    let table = dictionary(&["a 工", "aw 乱", "ar 一"]);
    for [first, second] in [['w', 'r'], ['r', 'w']] {
        let parts = TableParts { slips: Some(SLIPS), ..typist.parts(&table, kept()) };
        let between = touch(0.45, 0.0, &[(first, 1.0, 0.0), (second, 1.0, 0.0)]);
        let (_, s) = typist.with(&table, parts).tap("a", 'e', between);
        assert_eq!(lossy(&s.preedit), "ar", "{first} before {second}");
    }
}
