// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What comes among the words: emoji, words in Latin letters; and a code changed on the bar read as typed afresh.

use crate::boards::{code, codes, first, keyed, letters, on, plain, shuangpin, with_words, word};
use crate::typist::{Learner, Lexicon, Typist, agree, lexicon, shown};
use youmo_engine::phrase::{CustomPhrases, PhraseBook};
use youmo_engine::pinyin::{LatinSource, LatinWords, NineKeyLetters, PinyinSegmenter, T9Segmenter, UserLatinWords};
use youmo_engine::session::{Action, Keys, PinyinParts, Session};
use youmo_engine::text::{lossy, u16s};

fn emoji_of(word: &str) -> Vec<String> {
    let of: &[&str] = match word {
        "你好" => &["👋", "🙋", "🤝"],
        "你" => &["🫵"],
        "嗨" => &["🙌"],
        "拟" => &["🤖"],
        _ => &[],
    };
    of.iter().map(|e| e.to_string()).collect()
}

fn with_emoji(set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    letters(|p| {
        p.page_size = 20;
        p.emoji = Box::new(emoji_of);
        set(p);
    })
}

pub fn phrases(text: &str) -> PhraseBook {
    PhraseBook::new(CustomPhrases::parse(text), CustomPhrases::empty(), Box::new(|_| Ok(())))
}

#[test]
fn the_first_readings_emoji_follow_the_second_and_are_put_in_as_text() {
    let mut s = with_emoji(|_| {});
    let page = shown(&s.keys("nihao"));
    assert_eq!((page[0].as_str(), &page[2..4]), ("你好", &["👋".to_string(), "🙋".into()][..]));
    // two at most, and none of a word over only a part
    assert!(!page.contains(&"🤝".into()) && !page.contains(&"🫵".into()), "{page:?}");
    assert!(s.s.offers(2).is_empty());
    assert_eq!(lossy(&s.act(Action::Select(2)).commit), "👋");
}

#[test]
fn a_phrase_is_where_its_order_says_the_emoji_aside() {
    let page = shown(&with_emoji(|p| p.phrase_book = phrases("nihao,3=你好呀")).keys("nihao"));
    assert_eq!(page[2..5], ["你好呀", "👋", "🙋"]);
}

// 你好 the only whole reading, the rest parts of it
// @Uat("WD-83")
#[test]
fn a_phrase_and_the_emoji_keep_their_places_among_words_over_a_part_of_the_keys() {
    let words =
        [("你好", -3.0, "ni hao"), ("你", -2.0, "ni"), ("拟", -3.0, "ni"), ("泥", -3.5, "ni"), ("妮", -4.0, "ni")];
    let rows = [
        ("right after the only whole reading", 2, "呀", 1),
        ("among the words over a part", 4, "呀", 3),
        ("after the last of them", 5, "呀", 4),
    ];
    agree(rows.map(|(why, order, phrase, at)| {
        let mut s = on(lexicon(&words, &[]), plain(PinyinSegmenter::new()), |p| {
            p.page_size = 20;
            p.phrase_book = phrases(&format!("nihao,{order}={phrase}"));
        });
        let page = shown(&s.keys("nihao"));
        assert!(page.len() > 5, "{page:?}");
        (format!("{why}, {page:?}"), page.iter().position(|c| c == phrase), Some(at))
    }));
    let mut s = on(lexicon(&words, &[]), plain(PinyinSegmenter::new()), |p| {
        p.page_size = 20;
        p.emoji = Box::new(emoji_of);
    });
    let page = shown(&s.keys("nihao"));
    assert_eq!((page[0].as_str(), &page[2..4]), ("你好", &["👋".to_string(), "🙋".into()][..]), "{page:?}");
}

#[test]
fn no_emoji_without_the_setting() {
    assert!(!shown(&letters(|p| p.page_size = 20).keys("nihao")).contains(&"👋".into()));
}

#[test]
fn the_emoji_go_by_the_place_of_the_candidates_they_are_of() {
    let page = shown(&with_emoji(|p| p.phrase_book = phrases("nihao,1=嗨")).keys("nihao"));
    assert_eq!(page[0], "嗨");
    assert_eq!(page[3..5], ["🙌", "👋"]);
    assert!(!page.contains(&"🙋".into()), "{page:?}");
}

#[test]
fn a_name_not_first_still_brings_its_emoji() {
    let only = |w: &str| if w == "拟" { vec!["🤖".into()] } else { Vec::new() };
    let page = shown(
        &letters(|p| {
            p.page_size = 20;
            p.emoji = Box::new(only);
        })
        .keys("ni"),
    );
    assert_eq!((page[0].as_str(), page[2].as_str()), ("你", "🤖"));
}

// words in Latin letters, mixed with pinyin

fn latin_words() -> Lexicon {
    let words = [
        ("我", -2.0, "wo"),
        ("的", -1.5, "de"),
        ("爱", -3.0, "ai"),
        ("iPhone", -5.0, "I P H O N E"),
        ("app", -4.5, "A P P"),
        ("APP", -4.7, "A P P"),
        ("AI", -5.5, "A I"),
        ("啧啧啧", -5.0, "ze ze ze"),
        ("ZZZ", -6.0, "Z Z Z"),
        ("你好", -3.0, "ni hao"),
    ];
    lexicon(&words, &[("我", "的", -0.5)])
}

fn latin_of(l: Lexicon) -> &'static dyn LatinSource {
    Box::leak(Box::new(LatinWords::of(&l.data.dictionary)))
}

fn letter_keys(l: Lexicon, mixed: bool) -> Keys<'static> {
    let latin = if mixed { vec![latin_of(l)] } else { Vec::new() };
    plain(PinyinSegmenter::new().with_latin(latin))
}

fn mixed() -> Typist {
    let l = latin_words();
    on(l, letter_keys(l, true), |_| {})
}

#[test]
fn the_words_spelt_in_letters_are_found_where_they_are_typed() {
    let l = latin_words();
    let words = LatinWords::of(&l.data.dictionary);
    let lengths = |input: &str, at: usize| {
        let mut found = Vec::new();
        words.for_each_at(&u16s(input), at, &mut |n| found.push(n));
        found
    };
    assert_eq!(lengths("wodeiphone", 4), [6]);
    assert!(lengths("wodeiphone", 0).is_empty());
    // what auto-capitalisation touched is pinyin's to read as letters
    assert!(lengths("Iphone", 0).is_empty());
}

#[test]
fn a_latin_word_typed_in_lower_case_is_offered_as_written() {
    let mut s = mixed();
    let page = s.keys("wodeiphone");
    assert_eq!((first(&page), code(&page)), ("我的iPhone".into(), "wo de iphone".into()));
    assert_eq!(s.first(), "我的iPhone");
    assert_eq!(first(&mixed().keys("iphone")), "iPhone");
    let l = latin_words();
    assert_ne!(first(&on(l, letter_keys(l, false), |_| {}).keys("iphone")), "iPhone");
}

#[test]
fn each_writing_is_a_candidate_and_pinyin_comes_first_where_it_is_commoner() {
    assert_eq!(shown(&mixed().keys("app"))[..2], ["app", "APP"]);
    let ai = shown(&mixed().keys("ai"));
    assert_eq!(ai[0], "爱");
    assert!(ai.contains(&"AI".into()), "{ai:?}");
}

fn keyboards() -> [(&'static str, &'static NineKeyLetters); 3] {
    [("nine keys", NineKeyLetters::standard()), ("14 keys", NineKeyLetters::g14()), ("18 keys", NineKeyLetters::g18())]
}

fn t9(letters: &NineKeyLetters, latin: Vec<&'static dyn LatinSource>) -> Keys<'static> {
    keyed(T9Segmenter::new(&[], false, letters, false).with_latin(latin))
}

// its letters cost nothing, 简拼 an initial each: the word picked is first all the same
#[test]
fn a_word_picked_over_a_latin_word_twice_is_first_thereafter() {
    let l = latin_words();
    let letter_keys = ("26 keys", None, letter_keys(l, true));
    let grouped = keyboards().map(|(name, k)| (name, Some(k), t9(k, vec![latin_of(l)])));
    for (name, board, keys) in [letter_keys].into_iter().chain(grouped) {
        let mut s = Learner::new(l).letters(|p| {
            p.segmenter = keys;
            p.spell = board.is_some();
        });
        let zzz = codes(board, "zzz");
        for _ in 0..2 {
            assert_eq!(s.page(&zzz)[0], "ZZZ", "{name}");
            s.picks(&zzz, "啧啧啧");
        }
        assert_eq!(s.page(&zzz)[0], "啧啧啧", "{name}");
    }
}

fn on_keys(l: Lexicon, keys: Keys<'static>) -> Typist {
    with_words(l, keys, |p| {
        p.spell = true;
        p.prediction = false;
    })
}

#[test]
fn a_latin_word_is_typed_on_every_pinyin_keyboard_as_on_the_full_one() {
    let l = latin_words();
    for (name, k) in keyboards() {
        let with = || on_keys(l, t9(k, vec![latin_of(l)]));
        let without = || on_keys(l, t9(k, Vec::new()));
        let typed = |word: &str| codes(Some(k), word);
        assert_eq!(first(&with().keys(&typed("iphone"))), "iPhone", "{name}");
        let mut s = with();
        let page = s.keys(&typed("wodeiphone"));
        assert_eq!((first(&page), code(&page)), ("我的iPhone".into(), "wo de iphone".into()), "{name}");
        assert_eq!(s.first(), "我的iPhone", "{name}");
        s.keys(&typed("iphone"));
        assert_eq!(s.raw(), "iphone", "{name}");
        assert!(!without().all(&typed("iphone")).contains(&"iPhone".into()), "{name}: 中英混输 off");
        assert_eq!(with().all(&typed("nihao")), without().all(&typed("nihao")), "{name}");
    }
}

#[test]
fn a_word_english_learned_is_typed_on_the_pinyin_keys() {
    let l = latin_words();
    let mut users = UserLatinWords::default();
    users.set(["youmo".to_string()]);
    let users: &'static UserLatinWords = Box::leak(Box::new(users));
    for (name, k) in keyboards() {
        let page = |latin: Vec<&'static dyn LatinSource>| {
            let mut s = on_keys(l, t9(k, latin));
            s.s.user.as_mut().unwrap().model.own(&word("youmo", "Y O U M O"));
            s.all(&codes(Some(k), "youmo"))
        };
        assert!(page(vec![latin_of(l), users]).contains(&"youmo".into()), "{name}");
        assert!(!page(vec![latin_of(l)]).contains(&"youmo".into()), "{name}");
    }
}

// 连按 or a glide puts the letter itself: a word must have it there
// @Uat("T9-77")
#[test]
fn a_letter_typed_as_itself_on_the_nine_keys_keeps_only_words_with_it() {
    let l = latin_words();
    for (letter, found) in [('i', true), ('h', false)] {
        let mut s = on_keys(l, t9(NineKeyLetters::standard(), vec![latin_of(l)]));
        s.act(Action::Letter { letter: letter as u16, again: false, glided: false });
        assert_eq!(shown(&s.keys("74663")).contains(&"iPhone".into()), found, "{letter}");
    }
}

// a syllable taken puts its letters and a separator for its keys, a Backspace gives them back: the code longer, then
// shorter, by several characters at once
#[test]
fn a_syllable_taken_and_given_back_reads_as_the_keys_typed_afresh() {
    let words = [
        ("你", -2.0, "ni"),
        ("米", -3.0, "mi"),
        ("好", -2.5, "hao"),
        ("高", -3.0, "gao"),
        ("你好", -2.5, "ni hao"),
        ("米糕", -5.0, "mi gao"),
        ("我", -2.0, "wo"),
        ("中国", -3.0, "zhong guo"),
        ("知道", -3.0, "zhi dao"),
        ("小", -2.5, "xiao"),
        ("iPhone", -5.0, "I P H O N E"),
    ];
    let l = lexicon(&words, &[]);
    let (nine, g14, g18) = (NineKeyLetters::standard(), NineKeyLetters::g14(), NineKeyLetters::g18());
    let nine_sp = NineKeyLetters::nine_sp();
    type Made = Box<dyn Fn() -> Keys<'static>>;
    let rows: [(&str, Made, _, [&str; 3]); 5] = [
        ("nine keys", Box::new(move || t9(nine, vec![latin_of(l)])), None, ["96", "64426", "4"]),
        ("nine keys, an initial", Box::new(move || t9(nine, vec![latin_of(l)])), None, ["9", "4664486", "3"]),
        ("14 keys", Box::new(move || t9(g14, vec![latin_of(l)])), Some(g14), ["wo", "nihao", "h"]),
        (
            "双拼 on nine keys",
            Box::new(|| shuangpin("ZIRANMA", Some(nine_sp), &[])),
            Some(nine_sp),
            ["wo", "nihk", "x"],
        ),
        ("双拼 on 18 keys", Box::new(|| shuangpin("ZIRANMA", Some(g18), &[])), Some(g18), ["wo", "nihk", "x"]),
    ];
    for (name, keys, board, [before, typed, after]) in rows {
        let session = || on_keys(l, keys());
        let read = |s: &youmo_engine::session::Snapshot| {
            let mut page = shown(s);
            page.truncate(5);
            (code(s), page)
        };
        let after = codes(board, after);
        let mut typed = codes(board, before) + &codes(board, typed);
        let mut s = session();
        let bar = s.keys(&typed).syllables.len();
        assert!(bar > 2, "{name}");
        for i in 0..3 {
            s.act(Action::Syllable { index: i, of: Action::ANY });
            assert_eq!(read(&s.backspace()), read(&session().keys(&typed)), "{name}: given back, {i}");
            typed += &after;
            assert_eq!(read(&s.keys(&after)), read(&session().keys(&typed)), "{name}: a key after, {i}");
        }
    }
}
