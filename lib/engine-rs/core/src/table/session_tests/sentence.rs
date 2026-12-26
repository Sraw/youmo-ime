// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 整句连打: codes typed on end, 分词, a part's word changed alone, and what Backspace takes back.

use super::*;
use crate::pinyin::NineKeyLetters;
use crate::text::code_point_count;

pub(super) const TABLE: [&str; 18] = [
    "a 工",
    "aa 式",
    "aaaa 工",
    "aaaa 恭恭敬敬",
    "g 一",
    "gg 五",
    "gggg 王",
    "gkih 事",
    "t 和",
    "tr 我",
    "trnt 我",
    "w 人",
    "wq 你",
    "wqiy 你",
    "wqvb 你好",
    "wu 们",
    "wun 们",
    "yygy 言",
];
const NINE: [&str; 9] = ["abc", "def", "ghi", "jkl", "mno", "pqrs", "tuv", "wx", "y"];

pub(super) fn sentences() -> TableOptions {
    TableOptions::wubi().in_sentences()
}

pub(super) fn typing(typist: &Typist, options: TableOptions) -> Typing {
    typist.session(&dictionary(&TABLE), options)
}

pub(super) fn listed(t: &mut Typing) -> Vec<String> {
    t.session.candidates(0, 10_000).into_iter().map(|c| lossy(&c.text)).collect()
}

pub(super) fn first(t: &mut Typing) -> String {
    listed(t).into_iter().next().unwrap_or_default()
}

pub(super) fn row(s: &Snapshot) -> String {
    lossy(&s.preedit)
}

// lists the word at place [k] of the row
pub(super) fn hold(t: &mut Typing, k: usize) -> Snapshot {
    let shown = t.act(Action::Step(0));
    t.act(Action::Tap(shown.preedit_syllables[k].0))
}

pub(super) fn pick(t: &mut Typing, text: &str) -> Snapshot {
    let at = listed(t).iter().position(|l| l == text).expect("listed");
    t.act(Action::Pick(at as i32))
}

#[test]
fn one_code_lists_what_it_lists_with_the_option_off() {
    let off = TableOptions { auto_select: false, top_on_next: false, ..TableOptions::wubi() };
    let grouping = |o: TableOptions| {
        let letters = NineKeyLetters::custom(&NINE);
        TableOptions { grouping: Some(Arc::new(Grouping { letters, by_place: false, picked_char: None })), ..o }
    };
    let typist = Typist::new();
    let mut codes: Vec<String> = TABLE.iter().map(|e| e.split_once(' ').unwrap().0.to_string()).collect();
    codes.extend(["w", "wqv", "z", "wz", "gzih", "zzzz"].map(String::from));
    for by_group in [false, true] {
        let of = |o: TableOptions| if by_group { grouping(o) } else { o };
        let (mut on, mut off) = (typing(&typist, of(sentences())), typing(&typist, of(off.clone())));
        let letters = NineKeyLetters::custom(&NINE);
        for code in codes.iter().filter(|c| !by_group || !c.contains('z')) {
            let (mut a, mut b) = (on.act(Action::Reset), off.act(Action::Reset));
            for c in u16s(code) {
                let key = Action::key(if by_group { letters.key(c) } else { c });
                (a, b) = (on.act(key.clone()), off.act(key));
            }
            assert_eq!(a, b, "{code}");
            assert_eq!(listed(&mut on), listed(&mut off), "{code}");
            let (a, b) = (on.act(Action::Pick(0)), off.act(Action::Pick(0)));
            assert_eq!((a.commit, a.preedit), (b.commit, b.preedit), "{code}");
            on.act(Action::Reset);
            off.act(Action::Reset);
        }
    }
}

// @Uat("TBL-464")
#[test]
fn codes_typed_on_end_are_a_sentence_put_in_whole() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    let s = t.keys("wqvbgkih");
    assert_eq!((lossy(&s.commit), row(&s).as_str(), first(&mut t).as_str()), (String::new(), "wqvb gkih", "你好事"));
    assert_eq!(s.preedit_syllables, [(0, 3), (5, 8)]);
    // after the sentences, the words it may start with
    assert!(listed(&mut t).contains(&"你".to_string()));
    let s = t.keys(" ");
    assert_eq!((lossy(&s.commit), s.preedit.is_empty()), ("你好事".into(), true));
    // and Enter puts the letters in
    t.keys("wqvbg");
    assert_eq!(lossy(&t.act(Action::CommitRaw).commit), "wqvbg");
}

#[test]
fn a_sentence_whose_last_code_is_not_done_says_what_is_left() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("wqvbgki");
    let choices = t.session.candidates(0, 10);
    let done = choices.iter().find(|c| lossy(&c.text) == "你好事").expect("the word it goes on to");
    assert_eq!(lossy(&done.hint), "h");
}

// @Uat("TBL-464")
#[test]
fn no_word_goes_over_a_cut() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    assert_eq!(
        first(&mut {
            t.keys("aa");
            t
        }),
        "式"
    );
    let mut t = typing(&typist, sentences());
    let s = t.keys("a'a");
    assert_eq!((row(&s).as_str(), first(&mut t).as_str()), ("a'a", "工工"));
    assert!(!listed(&mut t).contains(&"式".to_string()));
    // one at a place, none before the first key
    assert_eq!(row(&t.keys("''")), "a'a'");
    t.act(Action::Reset);
    assert!(!t.act(Action::key(CUT)).handled);
    // the cut goes before the keys around it do
    t.keys("a'a");
    t.act(Action::Backspace);
    assert_eq!(row(&t.act(Action::Backspace)), "a");
    assert_eq!(first(&mut t), "工");
}

#[test]
fn every_cut_holds_wherever_it_is_put_in() {
    let typist = Typist::new();
    for at in 1..8 {
        let mut t = typing(&typist, sentences());
        t.keys("wqvbgggg");
        for _ in 0..8 - at {
            t.act(Action::Step(-1));
        }
        let s = t.act(Action::key(CUT));
        assert!(s.handled);
        let row = row(&s);
        let keys = row.split_once('\'').map(|(before, _)| before.replace(' ', "").len());
        // a place no word ends at has no sentence, its keys shown as typed
        assert!(keys == Some(at) || listed(&mut t).iter().all(|l| l != "你好王"), "{at}: {row}");
    }
}

// @Uat("TBL-464")
#[test]
fn a_parts_word_chosen_stays_whatever_is_typed_after() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("gkihaaaa");
    let k = t.act(Action::Step(0)).preedit_syllables.len() - 1;
    let s = hold(&mut t, k);
    assert_eq!((s.syllable_listed, listed(&mut t)), (k as i32, vec!["工".into(), "恭恭敬敬".into()]));
    let s = pick(&mut t, "恭恭敬敬");
    assert!(s.commit.is_empty());
    assert_eq!((row(&s).as_str(), first(&mut t).as_str(), s.syllable_listed), ("gkih 恭恭敬敬", "事恭恭敬敬", -1));
    for c in "wqwutrg".chars() {
        t.keys(&c.to_string());
        assert!(first(&mut t).starts_with("事恭恭敬敬"), "{c}: {}", first(&mut t));
    }
    for _ in 0..7 {
        t.act(Action::Backspace);
    }
    // the choice goes first, the keys after it
    let s = t.act(Action::Backspace);
    assert!(!row(&s).contains('恭'), "{}", row(&s));
    assert_eq!(row(&t.act(Action::Backspace)).replace(' ', ""), "gkihaaa");
}

#[test]
fn a_sentence_with_every_part_chosen_is_listed_whole() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("aaaagkih");
    for (k, text) in [(1, "事"), (0, "恭恭敬敬")] {
        hold(&mut t, k);
        pick(&mut t, text);
    }
    assert_eq!(first(&mut t), "恭恭敬敬事");
    let s = t.keys(" ");
    assert_eq!((lossy(&s.commit), s.preedit.is_empty()), ("恭恭敬敬事".into(), true));
}

#[test]
fn a_part_listed_is_left_by_a_tap_a_key_or_a_backspace() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    let whole = t.keys("gkihwqvb");
    let all = listed(&mut t);
    let held = hold(&mut t, 0);
    assert_eq!((held.syllable_listed, listed(&mut t)), (0, vec!["事".to_string()]));
    let s = t.act(Action::Tap(held.preedit_syllables[0].0));
    assert_eq!((s.syllable_listed, listed(&mut t)), (-1, all.clone()));
    hold(&mut t, 1);
    let s = t.act(Action::Backspace);
    assert_eq!((s.preedit, listed(&mut t)), (whole.preedit, all));
    hold(&mut t, 0);
    assert_eq!(row(&t.keys("g")), "gkih wqvb g");
}

#[test]
fn the_first_words_picked_one_by_one_put_the_sentence_in() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("wqvbgkih");
    let s = pick(&mut t, "你好");
    assert_eq!((lossy(&s.commit), row(&s).as_str()), (String::new(), "你好 gkih"));
    // what is chosen is not listed again
    assert_eq!(first(&mut t), "事");
    let s = pick(&mut t, "事");
    assert_eq!((lossy(&s.commit), s.preedit.is_empty()), ("你好事".into(), true));
}

#[test]
fn a_wildcard_is_one_in_a_code_and_none_in_a_sentence() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    let s = t.keys("gzih");
    assert_eq!((row(&s).as_str(), first(&mut t).as_str()), ("gzih", "事"));
    // the next code makes it the word shown
    let s = t.keys("g");
    assert_eq!((row(&s).as_str(), first(&mut t).as_str()), ("事 g", "一"));
    assert_eq!(row(&t.keys("z")), "事 g");
    // and it is a code to mend once that is gone
    assert_eq!(row(&t.act(Action::Backspace)), "gzih");
}

#[test]
fn a_mark_puts_the_sentence_in_before_it() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("wqvbgkih");
    let s = t.keys(",");
    assert!(lossy(&s.commit).starts_with("你好事"), "{}", lossy(&s.commit));
}

#[test]
fn keys_of_several_letters_read_a_sentence_too() {
    let typist = Typist::new();
    let letters = NineKeyLetters::custom(&NINE);
    let grouping = Grouping { letters: letters.clone(), by_place: false, picked_char: None };
    let mut t = typing(&typist, TableOptions { grouping: Some(Arc::new(grouping)), ..sentences() });
    let mut s = t.act(Action::Reset);
    for c in u16s("wqvbgkih") {
        s = t.act(Action::key(letters.key(c)));
        assert!(s.commit.is_empty() && s.syllables.is_empty() || s.preedit_syllables.is_empty());
    }
    // the letters are those of the words shown
    assert_eq!((row(&s).as_str(), first(&mut t).as_str()), ("wqvb gkih", "你好事"));
    let s = hold(&mut t, 1);
    assert_eq!((s.syllable_listed, first(&mut t).as_str()), (1, "事"));
    assert_eq!(lossy(&t.act(Action::CommitRaw).commit), "wqvbgkih");
}

#[test]
fn a_cursor_put_among_the_codes_types_and_deletes_there() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("wqvbgki");
    // over the space between the two, to the start of the second
    let s = t.act(Action::Cursor(4));
    assert_eq!(s.cursor, 4);
    t.act(Action::Backspace);
    let s = t.keys("b");
    assert_eq!(row(&s).replace(' ', ""), "wqvbgki");
    t.act(Action::Step(i32::MAX));
    assert_eq!(row(&t.keys("h")), "wqvb gkih");
}

#[test]
fn a_choice_undone_from_its_list_leaves_the_cursor_and_the_cuts() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("aaaa'gkih");
    hold(&mut t, 0);
    pick(&mut t, "恭恭敬敬");
    hold(&mut t, 0);
    let s = t.act(Action::Backspace);
    assert_eq!((row(&s).as_str(), s.syllable_listed), ("aaaa'gkih", -1));
    assert_eq!(row(&t.keys("g")).replace(' ', ""), "aaaa'gkihg");
}

#[test]
fn a_sentence_takes_so_many_keys_and_no_more() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    let s = t.keys(&"g".repeat(70));
    assert!(s.handled);
    assert_eq!(row(&s).replace(' ', "").len(), 64);
    let put = t.keys(" ");
    assert!(code_point_count(&put.commit) >= 16 && put.preedit.is_empty());
}

#[test]
fn a_part_picked_with_the_cursor_left_in_it_is_whole_for_a_key_a_backspace_and_a_space() {
    let typist = Typist::new();
    let picked = || {
        let mut t = typing(&typist, sentences());
        t.keys("gkihaaaa");
        t.act(Action::Step(-2));
        hold(&mut t, 1);
        let s = pick(&mut t, "恭恭敬敬");
        assert_eq!((row(&s).as_str(), s.cursor), ("gkih 恭恭敬敬", -1));
        t
    };
    let mut t = picked();
    assert_eq!((row(&t.keys("g")).as_str(), first(&mut t).as_str()), ("gkih 恭恭敬敬 g", "事恭恭敬敬一"));
    let mut t = picked();
    assert_eq!(row(&t.act(Action::Backspace)).replace(' ', ""), "gkihaaaa");
    assert_eq!(first(&mut t), "事工");
    assert_eq!(lossy(&picked().keys(" ").commit), "事恭恭敬敬");
}

#[test]
fn a_wildcards_word_picked_again_goes_with_its_keys_all_the_same() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("gzihwqvb");
    hold(&mut t, 0);
    let s = pick(&mut t, "事");
    assert_eq!(row(&s), "事 wqvb");
    hold(&mut t, 0);
    let s = t.act(Action::Backspace);
    assert_eq!((row(&s).as_str(), first(&mut t).as_str()), ("wqvb", "你好"));
}

#[test]
fn what_no_word_reads_is_put_in_as_typed_before_a_mark_and_by_a_space() {
    let typist = Typist::new();
    // q and v start no code here
    let mut t = typing(&typist, sentences());
    let s = t.keys("wqvbqqg");
    assert_eq!((lossy(&s.commit), s.handled), (String::new(), true));
    let s = t.keys(",");
    assert_eq!((lossy(&s.commit).as_str(), s.handled, row(&s).as_str()), ("你好qqg", false, ""));
    // nothing left to choose from
    let mut t = typing(&typist, sentences());
    t.keys("gqqgg");
    pick(&mut t, "一");
    assert_eq!(listed(&mut t), Vec::<String>::new());
    let s = t.keys(" ");
    assert_eq!((lossy(&s.commit).as_str(), row(&s).as_str()), ("一qqgg", ""));
}

#[test]
fn a_code_with_a_cut_after_it_goes_on_to_no_longer_one() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    t.keys("wqvbgki");
    assert!(listed(&mut t).contains(&"你好事".to_string()));
    t.keys("'");
    assert!(!listed(&mut t).contains(&"你好事".to_string()));
}
