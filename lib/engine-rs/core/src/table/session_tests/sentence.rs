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

// @Uat("TBL-464")
#[test]
fn a_space_on_a_part_with_nothing_left_to_pick_lists_the_sentence_again() {
    type Empties = fn(&mut Typing);
    let whole = [&TABLE[..], &["trwq 我你"]].concat();
    // (why, the part's code, the user's word of it, a phrase under it, what leaves it no word to pick)
    let rows: [(&str, &str, bool, bool, Empties); 3] = [
        ("its only word blocked", "gkih", false, false, |t| drop(t.act(Action::Block(0)))),
        ("and a phrase alone listed", "gkih", false, true, |t| {
            let at = listed(t).iter().position(|w| w == "事").expect("listed");
            t.act(Action::Block(at as i32));
        }),
        ("the user's only word forgotten", "ggkk", true, false, |t| drop(t.act(Action::Forget(0)))),
    ];
    for (why, code, saved, phrase, empties) in rows {
        let typist = Typist::new();
        let table = dictionary(&whole);
        let mut parts = typist.parts(&table, sentences());
        if saved {
            parts.saved.remember(&u16s(code), &u16s("五叫"));
        }
        if phrase {
            let mine = CustomPhrases::parse("gkih,1=顺颂商祺");
            parts.phrases = PhraseBook::new(mine, CustomPhrases::empty(), Box::new(|_| Ok(())));
        }
        let mut t = typist.with(&table, parts);
        t.keys(&format!("{code}wqvb"));
        hold(&mut t, 0);
        empties(&mut t);
        assert_eq!(listed(&mut t), if phrase { vec!["顺颂商祺".to_string()] } else { vec![] }, "{why}");
        let s = t.keys(" ");
        assert_eq!((lossy(&s.commit), s.handled, s.syllable_listed), (String::new(), true, -1), "{why}");
        assert_eq!(row(&s).replace(' ', ""), format!("{code}wqvb"), "{why}");
        assert_eq!(lossy(&t.act(Action::CommitRaw).commit), format!("{code}wqvb"), "{why}");
    }
}

const EIGHTEEN: [&str; 18] =
    ["qw", "er", "ty", "u", "io", "p", "as", "df", "gh", "jk", "l", "z", "xc", "v", "bn", "m", "", ""];
const SEVENTEEN: [&str; 17] =
    ["qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "z", "x", "cv", "b", "n", "m", ""];
const FOURTEEN: [&str; 14] = ["qw", "er", "ty", "ui", "op", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"];

fn on_keys(typist: &Typist, groups: &[&str]) -> (Typing, NineKeyLetters) {
    let groups: Vec<&str> = groups.iter().copied().filter(|g| !g.is_empty()).collect();
    let letters = NineKeyLetters::custom(&groups);
    let grouping = Grouping { letters: letters.clone(), by_place: false, picked_char: None };
    // letters to tell apart, on the nine keys and on two to a key
    let entries: Vec<&str> = TABLE.into_iter().chain(["b 了", "s 本"]).collect();
    let options = TableOptions { grouping: Some(Arc::new(grouping)), ..sentences() };
    (typist.session(&dictionary(&entries), options), letters)
}

fn tell(t: &mut Typing, shown: &Snapshot, letter: &str) -> Snapshot {
    let index = shown.syllables.iter().position(|l| lossy(l) == letter).expect("on the strip") as i32;
    t.act(Action::Syllable { index, of: Action::ANY })
}

#[test]
fn a_letter_told_of_a_part_listed_is_the_parts() {
    let typist = Typist::new();
    for groups in [&NINE[..], &FOURTEEN[..]] {
        let (mut t, letters) = on_keys(&typist, groups);
        for c in u16s("gkih") {
            t.act(Action::key(letters.key(c)));
        }
        t.act(Action::key(CUT));
        t.act(Action::key(letters.key(u16::from(b'a'))));
        let s = hold(&mut t, 1);
        let last = lossy(s.syllables.last().expect("a strip"));
        let s = tell(&mut t, &s, &last);
        assert_eq!((row(&s), s.syllable_listed), (format!("gkih'{last}"), 1));
    }
    let (mut t, letters) = on_keys(&typist, &NINE);
    let s = t.act(Action::key(letters.key(u16::from(b'a'))));
    tell(&mut t, &s, "b");
    t.act(Action::key(CUT));
    for c in u16s("gkih") {
        t.act(Action::key(letters.key(c)));
    }
    let s = hold(&mut t, 0);
    assert_eq!((row(&s).as_str(), s.syllable_listed), ("b'gkih", 0));
}

#[test]
fn whatever_is_pressed_on_keys_of_several_letters_the_rows_places_are_in_it() {
    let boards: [&[&str]; 4] = [&NINE, &FOURTEEN, &SEVENTEEN, &EIGHTEEN];
    let mut random = crate::util::JavaRandom::new(81);
    let mut below = move |n: usize| (random.next_double() * n as f64) as usize;
    let mut told = [0; 4];
    for session in 0..1200 {
        let typist = Typist::new();
        let board = session % boards.len();
        let (mut t, letters) = on_keys(&typist, boards[board]);
        let mut s = t.act(Action::Reset);
        let mut pressed = Vec::new();
        for _ in 0..24 {
            let listed = s.syllable_listed >= 0 && !s.syllables.is_empty();
            let action = match if listed { 5 + below(11) } else { below(16) } {
                0..=5 => Action::key(letters.key(u16s("wqvbgkihatr")[below(11)])),
                6 => Action::key(CUT),
                7 => Action::Step(below(3) as i32 - 1),
                8..=10 if !listed && !s.preedit_syllables.is_empty() => {
                    Action::Tap(s.preedit_syllables[below(s.preedit_syllables.len())].0)
                }
                8..=13 if !s.syllables.is_empty() => {
                    told[board] += i32::from(listed);
                    Action::Syllable { index: below(s.syllables.len()) as i32, of: s.syllables_id }
                }
                14 if s.total > 0 => Action::Pick(below(s.total.min(5) as usize) as i32),
                _ => Action::Backspace,
            };
            pressed.push(action.clone());
            s = t.act(action);
            let places = &s.preedit_syllables;
            assert!(places.iter().all(|&(a, b)| 0 <= a && a <= b && (b as usize) < s.preedit.len()), "{pressed:?}");
            assert!(s.syllable_listed < places.len() as i32 && s.cursor <= s.preedit.len() as i32, "{pressed:?}");
        }
    }
    assert!(told.iter().all(|&n| n > 20), "letters told in a part: {told:?}");
}

#[test]
fn a_full_wildcard_code_no_word_reads_gives_way_to_the_next_key() {
    let typist = Typist::new();
    let mut t = typing(&typist, sentences());
    let s = t.keys("gzva");
    assert_eq!((row(&s).as_str(), listed(&mut t).len()), ("gzva", 0));
    let s = t.keys("g");
    assert_eq!((lossy(&s.commit).as_str(), row(&s).as_str(), first(&mut t).as_str()), ("", "g", "一"));
    // a key put in the middle of it mends nothing, and 分词 has no word to part it from
    let mut t = typing(&typist, sentences());
    t.keys("gzva");
    assert_eq!(row(&t.keys("'")), "gzva");
    t.act(Action::Step(-1));
    assert_eq!(row(&t.keys("g")), "gzva");
}
