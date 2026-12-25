// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The user's phrases and the built-in dates among pinyin's candidates: offered, pinned beside, deleted.

use crate::typist::{Learner, Typist, few_words, shown};
use std::cell::RefCell;
use std::rc::Rc;
use youmo_engine::learn::LearnTo;
use youmo_engine::phrase::{CustomPhrases, PhraseBook};
use youmo_engine::session::{Action, Clock, Offer, PinyinParts, Session};
use youmo_engine::text::lossy;

type Saved = Rc<RefCell<Vec<String>>>;

// what each save holds, a phrase's texts apart by a space
fn book(text: &str, built_in: CustomPhrases) -> (PhraseBook, Saved) {
    let saved = Saved::default();
    let to = saved.clone();
    let save = move |p: &CustomPhrases| {
        to.borrow_mut().push(p.all().iter().map(|p| p.value.as_str()).collect::<Vec<_>>().join(" "));
        Ok(())
    };
    (PhraseBook::new(CustomPhrases::parse(text), built_in, Box::new(save)), saved)
}

fn phrased(l: &Learner, text: &str) -> (Typist, Saved) {
    let (book, saved) = book(text, CustomPhrases::empty());
    let s = l.letters(|p| {
        p.prediction = true;
        p.phrase_book = book;
        p.clock.now.set([2026, 9, 30, 0, 0, 0]);
    });
    (s, saved)
}

// 2026-10-17, a Saturday, 9:05
fn dated(p: &mut PinyinParts<'static>, book: &PhraseBook) {
    p.phrase_book = book.clone();
    p.clock.now.set([2026, 10, 17, 9, 5, 0]);
}

fn at(all: &[String], text: &str) -> i32 {
    all.iter().position(|t| t == text).unwrap_or_else(|| panic!("{text} in {all:?}")) as i32
}

fn has(all: &[String], text: &str) -> bool {
    all.iter().any(|t| t == text)
}

#[test]
fn a_candidate_pinned_goes_in_front_till_unpinned_and_the_phrases_are_untouched() {
    let (mut s, saved) = phrased(&Learner::new(few_words()), "nizai,2=你在哪儿");
    let page = s.keys("nizai");
    let before = shown(&page);
    let pinned = s.act(Action::Pin(2));
    let mut expected = vec![before[2].clone()];
    expected.extend(before.iter().filter(|t| **t != before[2]).cloned());
    assert_eq!(shown(&pinned), expected);
    assert_eq!((&pinned.preedit, pinned.commit.len()), (&page.preedit, 0));
    assert!(s.s.offers(0).has(Offer::Unpin));
    let phrase = s.s.offers(at(&expected, "你在哪儿"));
    assert!(!phrase.has(Offer::Pin) && !phrase.has(Offer::Unpin));
    assert!(s.s.offers(at(&expected, &before[0])).has(Offer::Pin));
    let unpinned = s.act(Action::Unpin(0));
    assert_eq!(shown(&unpinned), before);
    assert_eq!(s.act(Action::Unpin(0)), unpinned);
    assert_eq!(s.act(Action::Pin(99)), unpinned);
    assert!(saved.borrow().is_empty());
}

#[test]
fn a_phrase_is_filled_in_with_the_date_and_not_pinned() {
    let (mut s, saved) = phrased(&Learner::new(few_words()), "zai,1=再\nzai,2=#$day日");
    let page = s.keys("nizai");
    let mut rest = s.act(Action::Select(at(&shown(&page), "拟")));
    assert_eq!(shown(&rest)[..2], ["再", "30日"]);
    assert!(!s.s.offers(1).has(Offer::Pin));
    rest.commit.clear();
    assert_eq!(s.act(Action::Pin(1)), rest);
    assert!(saved.borrow().is_empty());
}

/// No learning record, as in a password: nowhere to keep a pin.
#[test]
fn where_nothing_is_kept_nothing_may_be_pinned() {
    let (book, saved) = book("", CustomPhrases::empty());
    let mut s = Learner::new(few_words()).letters(|p| {
        p.prediction = true;
        p.phrase_book = book;
        p.learn_to = LearnTo::default();
    });
    for keys in ["nihao", "xi'an"] {
        let page = s.keys(keys);
        for index in 0..page.candidates.len() as i32 {
            assert!(s.s.offers(index).is_empty(), "{keys} {index}");
            assert_eq!(s.act(Action::Pin(index)), page, "{keys} {index}");
        }
        s.act(Action::Reset);
    }
    s.keys("wo");
    let mut predicted = s.act(Action::Select(0));
    assert!(predicted.predicting && s.s.offers(0).is_empty());
    predicted.commit.clear();
    assert_eq!(s.act(Action::Pin(0)), predicted);
    assert_eq!(s.act(Action::Unpin(0)), predicted);
    assert!(saved.borrow().is_empty());
}

#[test]
fn a_phrase_is_offered_for_its_key_where_its_order_says() {
    let (mut s, _) = phrased(&Learner::new(few_words()), "nizai,2=你在哪儿\nzai,1=#$month月$day日\nnizai,-1=不要");
    let page = shown(&s.keys("nizai"));
    assert_eq!(page[..2], ["你在", "你在哪儿"]);
    assert!(!has(&page, "不要") && !has(&page, "9月30日"));
    assert_eq!(lossy(&s.act(Action::Select(1)).commit), "你在哪儿");
    // what is left of the input after a piece picked is a key too
    let page = s.keys("nizai");
    let rest = s.act(Action::Select(at(&shown(&page), "拟")));
    assert_eq!(shown(&rest)[0], "9月30日");
    assert_eq!(s.first(), "拟9月30日");
}

/// 你 reads ni only: the phrase is what nihao means, and takes it all.
#[test]
fn a_candidate_of_a_phrases_text_that_reads_less_gives_way_to_it() {
    let (mut s, _) = phrased(&Learner::new(few_words()), "nihao,1=你");
    let page = shown(&s.keys("nihao"));
    assert_eq!((page[0].as_str(), page.iter().filter(|t| *t == "你").count()), ("你", 1));
    assert!(s.first() == "你" && s.act(Action::Backspace).preedit.is_empty());
}

#[test]
fn a_phrase_is_not_learned_though_a_word_has_its_text_but_the_word_after_it_is() {
    let l = Learner::new(few_words());
    let (mut s, _) = phrased(&l, "nizai,1=你在哪儿\nni,1=拟");
    s.keys("nizai");
    assert_eq!(s.first(), "你在哪儿");
    assert_eq!(shown(&s.keys("ni"))[0], "拟");
    s.first();
    assert!(l.commits().is_empty());
    s.keys("zai");
    let after = s.first();
    assert!(l.rows()[0].contains(&after), "{:?}", l.rows());
    assert!(l.rows().iter().all(|r| !r.contains('拟')), "{:?}", l.rows());
}

/// Ranked after the decoder's of the same text, the phrase stands for it; ranked before, it stays a word.
#[test]
fn no_text_is_listed_twice_beside_a_phrase() {
    let l = Learner::new(few_words());
    let (mut s, _) = phrased(&l, "ni,2=拟");
    let page = shown(&s.keys("ni"));
    assert_eq!((&page[..2], page.iter().filter(|t| *t == "拟").count()), (&["你".into(), "拟".into()][..], 1));
    assert!(!s.s.offers(1).has(Offer::Pin));
    let mut plain = l.letters(|_| {});
    for _ in 0..2 {
        plain.pick("ni", "拟");
        plain.act(Action::Reset);
    }
    let (mut s, _) = phrased(&l, "ni,2=拟");
    let page = shown(&s.keys("ni"));
    assert_eq!((page[0].as_str(), page.iter().filter(|t| *t == "拟").count()), ("拟", 1));
    assert!(s.s.offers(0).has(Offer::Pin));
}

/// In 双拼 sj and xq are syllables; the user's own there are theirs.
#[test]
fn the_built_in_dates_are_full_pinyins_and_go_with_their_switch() {
    let l = Learner::new(few_words());
    let built_in = book("", CustomPhrases::built_in()).0;
    let page = |s: &mut Typist, keys: &str| {
        s.act(Action::Reset);
        shown(&s.keys(keys))
    };
    let mut full = l.letters(|p| dated(p, &built_in));
    let mut off = l.letters(|p| {
        dated(p, &built_in);
        p.built_in_phrases = false;
    });
    let mut shuangpin = l.ziranma(|p| dated(p, &built_in));
    for (keys, text) in [("sj", "09:05"), ("xq", "星期六")] {
        assert!(has(&page(&mut full, keys), text), "{keys}");
        assert!(!has(&page(&mut off, keys), text), "{keys}");
        assert!(!has(&page(&mut shuangpin, keys), text), "{keys}");
    }
    let own = book("sj,1=三家\nrq,1=日前", CustomPhrases::built_in()).0;
    assert_eq!(page(&mut l.ziranma(|p| dated(p, &own)), "sj")[0], "三家");
    let mut off = l.letters(|p| {
        dated(p, &own);
        p.built_in_phrases = false;
    });
    assert_eq!(page(&mut off, "rq")[0], "日前");
}

/// 日期 itself, in either pinyin: its dates after the first two, as its emoji would be.
#[test]
fn the_word_date_brings_the_dates_once_and_as_the_switch_has_it() {
    let l = Learner::new(few_words());
    let built_in = book("", CustomPhrases::built_in()).0;
    let dates = ["2026年10月17日", "2026-10-17", "二〇二六年十月十七日", "农历丙午年九月初八"];
    for mut s in [l.letters(|p| dated(p, &built_in)), l.ziranma(|p| dated(p, &built_in))] {
        let page = shown(&s.keys("riqi"));
        assert_eq!(page[0], "日期");
        assert_eq!(page.iter().filter(|t| dates.contains(&t.as_str())).collect::<Vec<_>>(), dates);
        assert_eq!(at(&page, dates[0]) as usize, (page.len() - dates.len()).min(2));
    }
    let mut s = l.letters(|p| dated(p, &built_in));
    assert_eq!(shown(&s.keys("rq")).iter().filter(|t| *t == dates[1]).count(), 1);
    let mut off = l.ziranma(|p| {
        dated(p, &built_in);
        p.built_in_phrases = false;
    });
    assert!(!has(&shown(&off.keys("riqi")), dates[1]));
    let less = book("", CustomPhrases::built_in()).0;
    less.remove("rq", "#$year-$month_mm-$day_dd");
    let page = shown(&l.ziranma(|p| dated(p, &less)).keys("riqi"));
    assert!(!has(&page, dates[1]) && has(&page, dates[0]), "{page:?}");
}

#[test]
fn a_long_press_deletes_a_phrase_the_users_or_a_built_in_date() {
    let l = Learner::new(few_words());
    let (built_in, saved) = book("", CustomPhrases::built_in());
    let mut s = l.letters(|p| dated(p, &built_in));
    let date = at(&shown(&s.keys("rq")), "2026-10-17");
    assert_eq!(s.s.offers(date).iter().collect::<Vec<_>>(), [Offer::DeletePhrase]);
    assert!(!s.s.offers(0).has(Offer::DeletePhrase));
    let left = shown(&s.act(Action::Unpin(date)));
    assert!(!has(&left, "2026-10-17") && has(&left, "2026年10月17日"), "{left:?}");
    assert_eq!(saved.borrow().len(), 1);

    let (mut s, saved) = phrased(&l, "nizai,2=你在哪儿");
    let phrase = at(&shown(&s.keys("nizai")), "你在哪儿");
    assert!(s.s.offers(phrase).has(Offer::DeletePhrase));
    assert!(!has(&shown(&s.act(Action::Unpin(phrase))), "你在哪儿"));
    assert_eq!(*saved.borrow(), [""]);
}

// @Uat("QU-330")
#[test]
fn a_phrase_of_variables_is_typed_and_told_as_at_the_pick() {
    let l = Learner::new(few_words());
    let (book, _) = book("nihao,1=#$fullhour:$minute:$second", CustomPhrases::empty());
    let clock = Clock::shared();
    clock.now.set([2026, 12, 25, 14, 5, 59]);
    let at = clock.clone();
    let mut s = l.letters(|p| {
        p.phrase_book = book;
        p.clock = at;
    });
    let page = s.keys("nihao");
    assert_eq!(shown(&page)[0], "14:05:59");
    assert_eq!(s.s.template(0).as_deref(), Some("$fullhour:$minute:$second"));
    assert_eq!(s.s.template(1), None);
    clock.now.set([2026, 12, 25, 14, 6, 1]);
    assert_eq!(lossy(&s.act(Action::Select(0)).commit), "14:06:01");
    // what is learnt of it is what was typed, never the value listed
    let told = format!("{:?}", l.commits());
    assert!(!told.contains("14:05:59"), "{told}");
}
