// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 往后排, and what a glide ranks by: the word goes past the first page under the keys typed till it is picked there.

use crate::boards::{keyed, plain, scheme};
use crate::typist::{Learner, Typist, agree, few_words, lexicon, shown};
use std::collections::BTreeMap;
use youmo_engine::glide::session::{GlideSession, glided_key};
use youmo_engine::learn::habit_ranker::Tier;
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::{Code, Habits, LearnTo};
use youmo_engine::pinyin::{NineKeyLetters, SEPARATOR, ShuangpinSegmenter, T9Segmenter};
use youmo_engine::session::{Action, GlidePath, GlideReading, Offer, PinyinParts, Session, Snapshot};
use youmo_engine::text::{lossy, u16s};

fn session(l: &Learner, set: impl FnOnce(&mut PinyinParts<'static>)) -> Typist {
    l.letters(|p| {
        p.page_size = 5;
        set(p);
    })
}

fn learning() -> (Learner, Typist) {
    let l = Learner::new(few_words());
    let s = session(&l, |_| {});
    (l, s)
}

fn ni() -> Code {
    Code::new(u16s(kinds::FULL), u16s("ni"))
}

// the words put past the first page, by code
fn demoted(l: &Learner) -> BTreeMap<String, Vec<String>> {
    let log = l.log.lock().unwrap();
    let words = |w: &[youmo_engine::learn::Words]| {
        w.iter().map(|w| format!("{}({})", lossy(&w.text), lossy(&w.reading))).collect()
    };
    let all = log.state().demoted.iter();
    all.map(|(c, w)| (format!("{}:{}", lossy(&c.kind), lossy(&c.keys)), words(w))).collect()
}

fn under_ni(word: &str) -> BTreeMap<String, Vec<String>> {
    BTreeMap::from([("qp:ni".into(), vec![word.into()])])
}

fn at(page: &[String], text: &str) -> usize {
    page.iter().position(|c| c == text).unwrap_or_else(|| panic!("{text} in {page:?}"))
}

fn demote(s: &mut Typist, index: usize, on: bool) -> Vec<String> {
    shown(&s.act(Action::Demote { index: index as i32, on }))
}

// @Uat("PY-180")
#[test]
fn a_demoted_word_goes_past_the_first_page_till_picked() {
    let (l, mut s) = learning();
    let fresh = shown(&s.keys("ni"));
    assert_eq!(fresh[0], "你");
    assert!(s.s.offers(0).has(Offer::Demote));
    let moved = demote(&mut s, 0, true);
    assert_eq!(moved.len(), fresh.len());
    assert!(at(&moved, "你") > at(&moved, "拟"), "{moved:?}");
    assert_eq!(demoted(&l), under_ni("你(ni)"));
    let there = at(&moved, "你") as i32;
    let offers = s.s.offers(there);
    assert!(offers.has(Offer::Undemote) && !offers.has(Offer::Demote));
    assert!(s.s.why(there).unwrap().demoted);
    s.act(Action::Reset);
    let again = s.keys("ni");
    assert_eq!(shown(&again), moved);
    assert_eq!(s.tap(&again, "你"), "你");
    s.act(Action::Reset);
    assert_eq!(shown(&s.keys("ni"))[0], "你");
    assert!(demoted(&l).is_empty());
}

#[test]
fn undemoted_it_comes_back() {
    let (l, mut s) = learning();
    let fresh = shown(&s.keys("ni"));
    let moved = demote(&mut s, 0, true);
    assert_eq!(demote(&mut s, at(&moved, "你"), false), fresh);
    assert!(demoted(&l).is_empty());
}

// as if it had been on the page: not where its rank is, but first after the page
// @Uat("PY-180")
#[test]
fn one_ranked_right_past_the_page_goes_first_after_it_too() {
    let words: Vec<String> = ('甲'..).take(12).map(String::from).collect();
    let many: Vec<_> = words.iter().enumerate().map(|(i, w)| (w.as_str(), -1.0 - i as f32 / 4.0, "ni")).collect();
    let l = Learner::new(lexicon(&many, &[]));
    let list = |l: &Learner| -> Vec<String> {
        let mut s = session(l, |_| {});
        s.keys("ni");
        s.s.candidates(0, 12).iter().map(|c| lossy(&c.text)).collect()
    };
    let fresh = list(&l);
    let rows = [
        ("alone, the first past the page stays", vec![5], vec![0, 1, 2, 3, 4, 5, 6]),
        ("one off the page goes first after it", vec![1], vec![0, 2, 3, 4, 5, 1, 6]),
        ("the next does not move up onto the page", vec![1, 5], vec![0, 2, 3, 4, 6, 1, 5, 7]),
        ("nor the one after it", vec![1, 5, 6], vec![0, 2, 3, 4, 7, 1, 5, 6, 8]),
        ("one further past the page keeps its rank", vec![1, 8], vec![0, 2, 3, 4, 5, 1, 6, 7, 8]),
    ];
    agree(rows.map(|(why, of, expected)| {
        let l = Learner::new(lexicon(&many, &[]));
        for &i in &of {
            l.log.lock().unwrap().demote(&ni(), &u16s(&fresh[i]), &u16s("ni"), true);
        }
        let expected: Vec<String> = expected.iter().map(|&i: &usize| fresh[i].clone()).collect();
        (why, list(&l)[..expected.len()].to_vec(), expected)
    }));
}

// a page of one: the second is past the first page already
// @Uat("PY-180")
#[test]
fn only_the_first_page_is_offered_it() {
    let l = Learner::new(few_words());
    let mut s = session(&l, |p| p.page_size = 1);
    s.keys("ni");
    let other = s.find("拟");
    assert!(s.s.offers(0).has(Offer::Demote) && !s.s.offers(other).has(Offer::Demote));
    assert_eq!(demote(&mut s, 0, true)[0], "拟");
}

#[test]
fn a_pinned_word_is_not_demoted_another_still_is() {
    let (l, mut s) = learning();
    s.keys("ni");
    s.act(Action::Pin(0));
    assert!(!s.s.offers(0).has(Offer::Demote));
    assert_eq!(demote(&mut s, 0, true)[0], "你");
    assert!(demoted(&l).is_empty());
    s.act(Action::Reset);
    let page = shown(&s.keys("ni"));
    demote(&mut s, at(&page, "拟"), true);
    assert_eq!(demoted(&l), under_ni("拟(ni)"));
}

// both at once, as an undone pick that had ended the demotion leaves it
#[test]
fn pinned_and_demoted_the_pin_wins_and_why_says_so() {
    let (l, mut s) = learning();
    s.keys("ni");
    s.act(Action::Pin(0));
    l.log.lock().unwrap().demote(&ni(), &u16s("你"), &u16s("ni"), true);
    assert_eq!(demoted(&l), under_ni("你(ni)"));
    let mut s = session(&l, |_| {});
    assert_eq!(shown(&s.keys("ni"))[0], "你");
    let offers = s.s.offers(0);
    assert!(offers.has(Offer::Unpin) && !offers.has(Offer::Undemote));
    let why = s.s.why(0).unwrap();
    assert_eq!((why.tier, why.demoted), (Some(Tier::Pinned), false));
}

#[test]
fn the_space_puts_in_another_word_than_the_demoted() {
    let (_, mut s) = learning();
    s.keys("ni");
    let first = demote(&mut s, 0, true).remove(0);
    s.act(Action::Reset);
    s.keys("ni");
    assert_eq!(s.first(), first);
    assert_ne!(first, "你");
}

fn glide(s: &mut Typist, keys: &str) -> Snapshot {
    keys.encode_utf16().map(|c| s.act(glided_key(c))).last().expect("a key")
}

fn glide_picks(s: &mut Typist, keys: &str, text: &str) {
    let page = glide(s, keys);
    s.tap(&page, text);
    s.act(Action::Reset);
}

// @Uat("PY-182")
#[test]
fn a_glide_ranks_by_what_tapping_full_pinyin_learned() {
    let (l, mut s) = learning();
    let fresh = shown(&glide(&mut s, "xian"));
    assert_eq!(fresh[0], "先");
    let mut off = session(&l, |p| p.learn_to = LearnTo::default());
    assert_eq!(shown(&glide(&mut off, "xian")), fresh);
    s.act(Action::Reset);
    for _ in 0..2 {
        s.picks("xian", "西安");
    }
    assert_eq!(shown(&glide(&mut s, "xian"))[0], "西安");
    assert_eq!(s.s.why(0).unwrap().code, Some(Code::new(u16s(kinds::FULL), u16s("xian"))));
}

#[test]
fn picks_on_a_glide_rank_tapping_and_gliding_alike() {
    let (_, mut s) = learning();
    for _ in 0..2 {
        glide_picks(&mut s, "xian", "西安");
    }
    assert_eq!(shown(&glide(&mut s, "xian"))[0], "西安");
    s.act(Action::Reset);
    assert_eq!(s.page("xian")[0], "西安");
}

#[test]
fn a_pin_made_on_a_glide_is_full_pinyins_and_shown_there() {
    let (l, mut s) = learning();
    let page = shown(&glide(&mut s, "ni"));
    assert_eq!(shown(&s.act(Action::Pin(at(&page, "拟") as i32)))[0], "拟");
    let pinned = l.habits.pinned(&ni()).unwrap();
    assert_eq!((lossy(&pinned.text), lossy(&pinned.reading)), ("拟".into(), "ni".into()));
    s.act(Action::Reset);
    assert_eq!(s.page("ni")[0], "拟");
    glide(&mut s, "ni");
    assert!(s.s.offers(0).has(Offer::Unpin));
    assert_eq!(shown(&s.act(Action::Unpin(0)))[0], "你");
}

// @Uat("PY-182")
#[test]
fn a_glided_word_is_demoted_for_taps_too_till_picked() {
    let (l, mut s) = learning();
    let fresh = shown(&glide(&mut s, "ni"));
    assert!(s.s.offers(0).has(Offer::Demote));
    let moved = demote(&mut s, 0, true);
    assert!(at(&moved, "你") > at(&moved, "拟"), "{moved:?}");
    assert_eq!(demoted(&l), under_ni("你(ni)"));
    assert!(s.s.offers(at(&moved, "你") as i32).has(Offer::Undemote));
    s.act(Action::Reset);
    assert_eq!(s.all("ni"), moved);
    glide_picks(&mut s, "ni", "你");
    assert_eq!(shown(&glide(&mut s, "ni")), fresh);
    assert!(demoted(&l).is_empty());
}

// they type other letters, yet spell the same full pinyin
#[test]
fn shuangpin_and_nine_key_glides_rank_as_full_pinyin() {
    let (l, mut full) = learning();
    full.pins("ni", "拟", true);
    let mut sp = l.ziranma(|p| {
        p.segmenter = plain(ShuangpinSegmenter::new(scheme("ZIRANMA"), &[], true, true));
        p.page_size = 5;
    });
    assert_eq!(shown(&glide(&mut sp, "ni"))[0], "拟");
    sp.act(Action::Reset);
    // 双拼's own keys tapped are theirs
    assert_eq!(sp.page("ni")[0], "你");
    let kind = l.nine_kind();
    let mut nine = l.nine_keys(|p| {
        p.segmenter = keyed(T9Segmenter::new(&[], false, NineKeyLetters::standard(), false));
        p.page_size = 5;
        p.learn_to = l.learn_to(&kind);
    });
    for c in ['n', 'i'] {
        nine.act(Action::Letter { letter: c as u16, again: false, glided: true });
    }
    assert_eq!(nine.find("拟"), 0);
}

// those put after the first are no keys' words; the session's own after them have it
#[test]
fn a_glides_other_readings_are_not_demoted() {
    let (l, s) = learning();
    let reading = |keys: &str, word: &str, score: f32| GlideReading {
        keys: u16s(keys),
        word: u16s(word),
        score,
        pinyin: u16s(keys),
    };
    let readings = move |_: &GlidePath, _: usize| vec![reading("ni", "你", 0.0), reading("xian", "先", -1.0)];
    let mut s = GlideSession::new(s.s, Action::key(SEPARATOR), Box::new(readings));
    let path = GlidePath { path: vec![0.0, 0.0], keys: Vec::new(), shift: false, caps_lock: false };
    let read = s.read_glide(path);
    assert_eq!(shown(&s.apply(&read))[..3], ["你", "先", "拟"]);
    assert!(!s.offers(1).has(Offer::Demote) && s.offers(2).has(Offer::Demote));
    s.apply(&Action::Demote { index: 2, on: true });
    assert_eq!(demoted(&l), under_ni("拟(ni)"));
}
