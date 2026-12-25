// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::*;

fn row(text: &str, pinyin: &str) -> WordRow {
    WordRow { text: text.into(), pinyin: pinyin.into(), last_used: UNKNOWN, idle: UNKNOWN, ..WordRow::default() }
}

fn texts(rows: &WordRows, ask: Ask) -> Vec<String> {
    rows.listed(ask).places.iter().map(|&p| rows.row(p).unwrap().text.clone()).collect()
}

const ALL: Ask = Ask { query: "", recent_first: false, unused_only: false };

// @Uat("WD-21")
#[test]
fn the_latest_learned_first_where_asked_a_word_of_unknown_order_last() {
    let of = |text: &str, order| WordRow { order, ..row(text, "a") };
    let rows = WordRows::new(WordKind::Learned, vec![of("汪小明", 1), of("旧", 0), of("鲸喵屿", 2), of("早", 0)]);
    assert_eq!(texts(&rows, ALL), ["汪小明", "旧", "鲸喵屿", "早"]);
    assert_eq!(texts(&rows, Ask { recent_first: true, ..ALL }), ["鲸喵屿", "汪小明", "旧", "早"]);
}

// @Uat("WD-124")
#[test]
fn long_unused_is_sixty_typing_days_and_never_a_word_of_unknown_use() {
    let of = |text: &str, idle| WordRow { idle, ..row(text, "a") };
    let words = vec![of("五十九", 59), of("六十", 60), of("不知道", UNKNOWN), of("一百", 100)];
    let rows = WordRows::new(WordKind::Added, words.clone());
    let unused = Ask { unused_only: true, ..ALL };
    assert_eq!(texts(&rows, unused), ["六十", "一百"]);
    assert_eq!(rows.listed(unused).said, "共 2 个");
    assert_eq!(rows.listed(Ask { query: "百", ..unused }).said, "找到 1 个，共 2 个");
    let none = WordRows::new(WordKind::Added, vec![of("五十九", 59)]);
    assert_eq!(none.listed(unused).said, "没有很久没用的 · 共 1 个");
    // the blocked are not dated: the page has neither check for them
    assert_eq!(WordRows::new(WordKind::Blocked, words).listed(unused).places.len(), 4);
}

// @Uat("WD-30")
#[test]
fn a_search_reads_text_and_pinyin_without_spaces_those_starting_with_it_first() {
    let words = vec![row("安好", "an hao"), row("你好", "ni hao"), row("好人", "hao ren"), row("Don't", "")];
    let rows = WordRows::new(WordKind::Added, words);
    assert_eq!(texts(&rows, Ask { query: "hao", ..ALL }), ["好人", "安好", "你好"]);
    assert_eq!(texts(&rows, Ask { query: " Ni H ", ..ALL }), ["你好"]);
    assert_eq!(texts(&rows, Ask { query: "dont", ..ALL }), ["Don't"]);
    assert_eq!(rows.listed(Ask { query: "hao", ..ALL }).said, "找到 3 个，共 4 个");
    assert_eq!(rows.listed(ALL).said, "共 4 个");
    assert_eq!(WordRows::new(WordKind::Added, vec![]).listed(ALL).said, "还没有词");
}

// @Uat("WD-21")
#[test]
fn a_row_says_its_uses_the_day_and_a_tables_code() {
    let words = vec![
        WordRow { count: 2.4, last_used: 20_750, ..row("汪小明", "wang xiao ming") },
        WordRow { count: 0.2, ..row("鲸喵屿", "jing miao yu") },
        WordRow { table: "engine-wubi".into(), last_used: 0, ..row("李明", "sbje") },
    ];
    let rows = WordRows::new(WordKind::Learned, words);
    assert_eq!(rows.detail(0, &[]), "wang xiao ming · 打过 2 次 · 最近用于 2026年10月24日");
    assert_eq!(rows.detail(1, &[]), "jing miao yu · 打过 1 次");
    assert_eq!(rows.detail(2, &[]), "五笔 · sbje · 最近用于 1970年1月1日");
    assert!(rows.editable(0) && !rows.editable(2) && !rows.editable(9));
    let blocked = WordRows::new(WordKind::Blocked, vec![row("the", ""), row("The", ""), row("是", "shi")]);
    assert_eq!(blocked.detail(0, &[]), "英文 · 全小写的词不分大小写屏蔽");
    assert_eq!(blocked.detail(1, &[]), "英文 · 只屏蔽这样写的大小写");
    assert_eq!(blocked.detail(2, &[]), "shi");
    assert!(!blocked.editable(2));
}

// @Uat("WD-56", "WD-125")
#[test]
fn a_row_says_why_its_word_cannot_be_typed() {
    let mut rows = WordRows::new(WordKind::Added, vec![row("㐂乐", "xi le"), row("澜境", "lan jing")]);
    let by = |im: &str, w: &str| (im.to_string(), w.to_string());
    rows.set_cut_short(vec![("㐂乐".into(), vec![by("engine-erbi", "喜"), by("engine-wubi", "七")])]);
    assert_eq!(
        rows.detail(0, &["㐂".into()]),
        "xi le\n二笔：打不出，前面几码就上屏了 喜\n五笔：打不出，前面几码就上屏了 七\n含屏蔽的字：㐂"
    );
    assert_eq!(rows.detail(1, &[]), "lan jing");
    assert_eq!(held_said(&["㐂".into(), "龘".into()]), "“㐂、龘” 是屏蔽的生僻字，加了也打不出");
    assert_eq!(held_said(&[]), "");
}

#[test]
fn a_selection_follows_its_words_into_the_list_read_again() {
    let before = WordRows::new(WordKind::Learned, vec![row("行", "xing"), row("行", "hang"), row("你", "ni")]);
    let now = vec![row("新", "xin"), WordRow { count: 9.0, ..row("行", "hang") }, row("行", "xing")];
    let now = WordRows::new(WordKind::Learned, now);
    assert_eq!(now.followed(&before, &[1, 2, 7]), [1]);
    assert_eq!(before.picked(&[2, 7]), [row("你", "ni")]);
}

#[test]
#[ignore = "a measurement: cargo test --release -p youmo-typist twenty_thousand -- --ignored --nocapture"]
fn twenty_thousand_words_are_listed_at_once() {
    let word =
        |i: i64| WordRow { order: i * 7919 % 20_000, idle: i as i32 % 200, ..row(&format!("词{i}"), "ci yi er") };
    let words: Vec<WordRow> = (0..20_000).map(word).collect();
    let at = std::time::Instant::now();
    let rows = WordRows::new(WordKind::Learned, words);
    let made = at.elapsed();
    let listed = rows.listed(Ask { query: "yier", recent_first: true, unused_only: true });
    println!("made in {made:?}, {} listed in {:?}", listed.places.len(), at.elapsed() - made);
}

#[test]
fn english_words_say_whether_they_are_corrected_and_are_neither_dated_nor_edited() {
    let word = |text: &str, count, never_corrected| EnglishRow {
        text: text.into(),
        count,
        never_corrected,
        added: never_corrected,
    };
    let rows = WordRows::english(vec![word("don't", 3.0, false), word("youmo", 0.0, true), word("dot", 0.2, false)]);
    let said: Vec<_> = (0..3).map(|p| rows.detail(p, &[])).collect();
    assert_eq!(said, ["打过 3 次", "不再自动改", "打过 1 次"]);
    assert_eq!((0..3).map(|p| rows.never_corrected(p)).collect::<Vec<_>>(), [false, true, false]);
    assert!((0..3).all(|p| !rows.editable(p)));
    assert_eq!(texts(&rows, Ask { query: "DO", recent_first: true, unused_only: true }), ["don't", "dot"]);
    assert_eq!(rows.listed(ALL).said, "共 3 个");
    assert_eq!(WordRows::english(vec![]).listed(ALL).said, "还没有词");
}
