// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A coarse word waits past the first page, unless it is the user's.

use crate::boards::{on, plain};
use crate::typist::{Learner, Lexicon, Typist, lexicon, shown};
use youmo_engine::lattice::{CoarseWords, DEFAULT_WORDS};
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::{Code, Habits, Row, Words};
use youmo_engine::pinyin::PinyinSegmenter;
use youmo_engine::runtime::factory::coarse_list;
use youmo_engine::session::{Action, PinyinParts, Session};
use youmo_engine::text::{Text, lossy, u16s};

fn words() -> Lexicon {
    let words = [
        ("小穴", -1.0, "xiao xue"),
        ("小学", -3.0, "xiao xue"),
        ("小雪", -3.5, "xiao xue"),
        ("小", -2.0, "xiao"),
        ("学", -3.0, "xue"),
        ("穴", -1.0, "xue"),
    ];
    lexicon(&words, &[])
}

// the list shipped, two a page
fn holding(l: Lexicon, p: &mut PinyinParts<'static>) {
    p.page_size = 2;
    p.coarse = CoarseWords::of(coarse_list(), |w| l.index.find(&u16s(w)));
}

fn learner(l: &Learner) -> Typist {
    l.letters(|p| holding(l.lexicon, p))
}

fn session(set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    let l = words();
    on(l, plain(PinyinSegmenter::new()), |p| {
        holding(l, p);
        p.prediction = false;
        set(p);
    })
}

fn has(page: &[String], text: &str) -> bool {
    page.iter().any(|c| c == text)
}

// nor 小 then 穴, each likelier than the word: the same text
#[test]
fn a_candidate_with_a_coarse_word_waits_past_the_first_page() {
    let mut s = session(|_| {});
    assert_eq!(shown(&s.keys("xiaoxue")), ["小学", "小雪"]);
    assert_eq!(shown(&s.act(Action::NextPage))[0], "小穴");
}

#[test]
fn the_emoji_are_not_those_of_a_reading_held_past_the_first_page() {
    let emoji = |w: &str| match w {
        "小穴" => vec!["🍑".into()],
        "小学" => vec!["🏫".into()],
        _ => Vec::new(),
    };
    let mut s = session(|p| p.emoji = Box::new(emoji));
    let mut page = shown(&s.keys("xiaoxue"));
    page.extend(shown(&s.act(Action::NextPage)));
    assert!(has(&page, "🏫") && !has(&page, "🍑"), "{page:?}");
}

// 小 and 穴 each far likelier than the word: read as the two, whatever the user typed
#[test]
fn once_the_user_typed_it_it_is_theirs_spelt_by_words_in_turn_too() {
    let split = [
        ("小穴", -9.0, "xiao xue"),
        ("小学", -3.0, "xiao xue"),
        ("小雪", -3.5, "xiao xue"),
        ("小", -0.1, "xiao"),
        ("穴", -0.1, "xue"),
    ];
    for l in [lexicon(&split, &[]), words()] {
        let typed = Learner::new(l);
        let mut s = learner(&typed);
        assert!(!has(&s.all("xiaoxue")[..2], "小穴"));
        s.keys("xiaoxue");
        s.take("小穴");
        s.act(Action::Reset);
        assert!(has(&s.all("xiaoxue")[..2], "小穴"));
        // typed on the nine keys, with no habit under the letters' keys
        let typed = Learner::new(l);
        let row = Row {
            flags: Row::PICK | Row::WHOLE,
            code: Code::new(u16s(&typed.nine_kind()), u16s("9426983")),
            prev: Text::new(),
            words: Words::of(u16s("小穴"), u16s("xiao xue")),
            how: Row::HOW_FIRST,
            origin: Row::DICTIONARY,
            shown: Text::new(),
        };
        typed.habits.record(vec![row], &[]).expect("a commit");
        assert!(has(&learner(&typed).all("xiaoxue")[..2], "小穴"));
    }
}

// moved, a tap would pick its neighbour
#[test]
fn a_coarse_word_past_the_first_page_keeps_its_place_and_moves_nothing() {
    let many: Vec<String> = (0..100).map(|i| char::from_u32(0x4e00 + i).unwrap().to_string().repeat(2)).collect();
    let mut all: Vec<_> =
        many.iter().enumerate().map(|(i, w)| (w.as_str(), -1.0 - i as f32 / 8.0, "xiao xue")).collect();
    // among the words read at first; and last, read only as the list is shown that far
    all.extend([("小穴", -2.06, "xiao xue"), ("骚穴", -9.5, "xiao xue")]);
    let l = Learner::new(lexicon(&all, &[]));
    let mut s = l.letters(|p| {
        holding(l.lexicon, p);
        p.page_size = 10;
    });
    s.keys("xiaoxue");
    let mut list = |n: i32| -> Vec<String> { s.s.candidates(0, n).iter().map(|c| lossy(&c.text)).collect() };
    let (shown, all) = (list(40), list(200));
    assert_eq!(all[..40], shown);
    let at = |w: &str| all.iter().position(|c| c == w).unwrap();
    assert!(at("小穴") > 10, "{}", at("小穴"));
    assert!(at("骚穴") >= DEFAULT_WORDS, "{}", at("骚穴"));
}

#[test]
fn a_coarse_word_pinned_is_first() {
    let l = Learner::new(words());
    let code = Code::new(u16s(kinds::FULL), u16s("xiaoxue"));
    l.habits.pin(&code, &u16s("小穴"), &u16s("xiao xue"), true);
    assert_eq!(learner(&l).all("xiaoxue")[0], "小穴");
}

#[test]
fn a_coarse_word_of_their_own_unused_is_not_held() {
    // 小 then 穴, put together by the user
    let apart = [("小学", -3.0, "xiao xue"), ("小雪", -3.5, "xiao xue"), ("小", -2.0, "xiao"), ("穴", -4.0, "xue")];
    let l = Learner::new(lexicon(&apart, &[]));
    let mut s = learner(&l);
    for _ in 0..2 {
        s.keys("xiaoxue");
        s.take("小");
        s.take("穴");
        s.act(Action::Reset);
    }
    assert!(l.log.lock().unwrap().state().mine.contains_key(&u16s("小穴")));
    for _ in 0..32 {
        l.clock.minutes(24 * 60);
        s.picks("xiao", "小");
    }
    s.model();
    assert!(has(&s.all("xiaoxue"), "小穴"));
}
