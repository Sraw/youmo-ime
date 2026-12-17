// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the user picks comes sooner next time, and what they forget or block goes.

use crate::typist::{Learner, Typist, few_words, lexicon, shown, strings};
use std::cell::RefCell;
use std::rc::Rc;
use youmo_engine::lattice::CoarseWords;
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::state::MAX_FORMED;
use youmo_engine::learn::{Habits, Row, Word, keyed_rows};
use youmo_engine::pinyin::PinyinSegmenter;
use youmo_engine::session::{Action, Context, Keys, Offer, PinyinParts, PinyinSession, Session, prediction_order};
use youmo_engine::text::{lossy, u16s};
use youmo_engine::user::habit_counts::PAIRS;
use youmo_engine::user::learning_use::Counts;
use youmo_engine::user::{Entry, LearningUse, UserModel};

fn learning() -> (Learner, Typist) {
    let l = Learner::new(few_words());
    let s = l.letters(|p| p.prediction = true);
    (l, s)
}

fn offers(s: &mut Typist, index: i32) -> Vec<&'static str> {
    s.s.offers(index).iter().map(Offer::name).collect()
}

#[test]
fn a_password_teaches_nothing_and_nothing_is_predicted_after_it() {
    let (_, mut s) = learning();
    s.s.set_learning(false);
    s.keys("nizai");
    s.take("拟");
    let done = s.act(Action::Select(0));
    assert_eq!((lossy(&done.commit), done.predicting), ("拟再".into(), false));
    assert_eq!((s.counted().len(), s.model().size()), (0, 0));
}

/// 拟 is far less likely than 你.
#[test]
fn a_word_picked_over_the_first_twice_comes_first() {
    let (_, mut s) = learning();
    for _ in 0..2 {
        let page = s.keys("ni");
        assert_eq!(shown(&page)[0], "你");
        assert_eq!(s.tap(&page, "拟"), "拟");
        s.act(Action::Reset);
    }
    assert_eq!(shown(&s.keys("ni"))[0], "拟");
}

#[test]
fn pieces_put_together_twice_are_a_word_offered_first_and_predicted_after() {
    let (_, mut s) = learning();
    let pieces = |s: &mut Typist| {
        let page = s.keys("nizai");
        s.tap(&page, "拟");
        s.act(Action::Select(0))
    };
    assert_eq!(lossy(&pieces(&mut s).commit), "拟再");
    assert_eq!(s.model().size(), 0);
    s.act(Action::Reset);
    let committed = pieces(&mut s);
    assert_eq!(lossy(&committed.commit), "拟再");
    assert_eq!(s.model().size(), 1);
    // the model never saw the user's word: what follows is what follows its end, 再
    assert!(committed.predicting);
    assert_eq!(shown(&committed), ["见"]);
    s.act(Action::Reset);
    let again = s.keys("nizai");
    assert_eq!((shown(&again)[0].as_str(), lossy(&again.preedit)), ("拟再", "ni zai".into()));
    assert_eq!(s.first(), "拟再");
    assert_eq!(s.model().size(), 1);
}

#[test]
fn a_run_of_pieces_too_long_for_a_word_is_learned_as_its_words() {
    let (_, mut s) = learning();
    let n = MAX_FORMED + 1;
    let mut page = s.keys(&"ni".repeat(n));
    for _ in 0..n {
        let at = shown(&page).iter().position(|c| c == "拟").unwrap();
        page = s.act(Action::Select(at as i32));
    }
    assert_eq!(lossy(&page.commit), "拟".repeat(n));
    assert_eq!(s.model().size(), 0);
    assert_eq!(s.counted(), ["拟(ni)", "拟(ni) 拟(ni)"]);
}

#[test]
fn a_prediction_taken_is_learned_after_its_word_and_text_as_typed_is_not() {
    let (_, mut s) = learning();
    s.keys("wo");
    s.first();
    assert_eq!(s.first(), "再");
    assert_eq!(s.counted(), ["我(wo)"]);
    assert_eq!(s.predicted("我", "再"), 1.0);
    s.keys("vvv");
    s.act(Action::CommitRaw);
    let page = s.keys("nivvv");
    assert_eq!(s.tap(&page, "你vvv"), "你vvv");
    assert_eq!(s.counted(), ["我(wo)"]);
}

#[test]
fn what_a_table_often_put_in_after_a_word_is_predicted_after_it_in_pinyin() {
    let (l, mut s) = learning();
    for _ in 0..PAIRS {
        let words = [Word::new(u16s("你"), u16s(""))];
        l.habits.record(keyed_rows::of(&kinds::table(&u16s("wubi")), &[], &words, &u16s("我"), Row::NONE), &[]);
    }
    s.keys("wo");
    assert_eq!(shown(&s.act(Action::Select(0)))[..2], ["再", "你"]);
}

#[test]
fn a_prediction_taken_is_learned_with_no_user_model() {
    let l = Learner::new(few_words());
    let mut p = PinyinParts::new(l.lexicon.data, l.lexicon.index, Keys::Plain(Box::new(PinyinSegmenter::new())));
    p.learn_to = l.learn_to(kinds::FULL);
    let mut s = Typist { s: PinyinSession::new(p, None) };
    s.keys("wo");
    assert_eq!(shown(&s.act(Action::Select(0)))[0], "再");
    assert_eq!(s.first(), "再");
    let (code, words) = (prediction_order::code(&u16s("我")), prediction_order::words(&u16s("再")));
    assert_eq!(l.habits.uses(&code, &words), 1);
}

/// The decoder read 你|好; the text ends with 你好, and what follows, why, and 不再联想 are that word's.
#[test]
fn what_follows_a_word_read_in_pieces_is_the_whole_words() {
    let (_, mut s) = learning();
    for _ in 0..PAIRS {
        s.keys("nihao");
        assert_eq!(s.first(), "你好");
        s.keys("zai");
        s.take("再");
        s.act(Action::Reset);
    }
    let offered = |s: &mut Typist, off: &'static str| {
        s.model().set_predictions_off(Box::new(move |prev, next| *prev == u16s(off) && *next == u16s("再")));
        s.keys("nihao");
        let page = s.act(Action::Select(0));
        let at = shown(&page).iter().position(|c| c == "再");
        let code = at.and_then(|i| s.s.why(i as i32)).and_then(|w| w.code);
        s.act(Action::Reset);
        (at.is_some(), code)
    };
    assert_eq!(offered(&mut s, "好"), (true, Some(prediction_order::code(&u16s("你好")))));
    assert_eq!(offered(&mut s, "你好"), (false, None));
}

#[test]
fn what_is_often_typed_after_a_word_is_predicted_after_it() {
    let (_, mut s) = learning();
    for n in 0..5 {
        s.keys("wo");
        let page = shown(&s.act(Action::Select(0)));
        assert_eq!(page[..page.len().min(2)], ["再", "你"][..if n < PAIRS { 1 } else { 2 }], "{n}");
        s.keys("nihao");
        assert_eq!(s.first(), "你好");
        s.act(Action::Reset);
    }
    s.keys("wo");
    s.act(Action::Select(0));
    let next = s.act(Action::Select(1));
    assert_eq!((lossy(&next.commit), shown(&next)[0].as_str()), ("你".into(), "好"));
}

#[test]
fn only_a_word_learned_offers_to_be_forgotten() {
    let (_, mut s) = learning();
    s.keys("ni");
    let never = s.find("拟");
    assert!(!s.s.offers(never).has(Offer::Forget));
    s.act(Action::Pick(never));
    s.act(Action::Reset);
    s.keys("ni");
    let at = s.find("拟");
    assert!(s.s.offers(at).has(Offer::Forget));
}

#[test]
fn a_word_forgotten_leaves_the_list_as_before_it_was_learned() {
    let l = Learner::new(few_words());
    let mut s = l.letters(|p| p.page_size = 1);
    let texts = |s: &mut Typist| -> Vec<String> { s.s.candidates(0, 20).iter().map(|c| lossy(&c.text)).collect() };
    s.keys("nizai");
    let fresh = texts(&mut s);
    s.act(Action::Reset);
    for _ in 0..2 {
        s.keys("nizai");
        s.take("拟");
        s.act(Action::Select(0));
        s.act(Action::Reset);
    }
    let page = s.keys("nizai");
    assert_eq!((shown(&page), page.actionable), (vec!["拟再".to_string()], true));
    assert_eq!(offers(&mut s, 0), ["FORGET", "PIN", "DEMOTE"]);
    s.act(Action::NextPage);
    let at = s.find("拟再");
    let after = s.act(Action::Forget(at));
    assert_eq!(texts(&mut s)[..4], fresh[..4]);
    assert_eq!(texts(&mut s)[4..], ["拟", "你"]);
    assert_eq!((after.page, lossy(&after.preedit)), (1, "ni zai".into()));
    assert!(s.counted().is_empty());
    s.act(Action::Reset);
    let again = s.keys("nizai");
    assert_eq!(shown(&again), fresh[..1]);
    assert_eq!(s.act(Action::Forget(99)), again);
}

/// Deleted in the app, typed again and forgotten: the context is the 拟 Backspace left.
#[test]
fn a_word_forgotten_is_no_word_before_what_is_typed_next() {
    let (_, mut s) = learning();
    s.keys("nizai");
    s.take("拟");
    s.act(Action::Select(0));
    s.act(Action::Backspace);
    s.keys("nizai");
    let at = s.find("拟再");
    s.act(Action::Forget(at));
    s.take("你在");
    assert_eq!(s.counted(), ["你(ni)", "你(ni) 在(zai)", "在(zai)"]);
    // the app's own last word is forgotten as one this session wrote
    let (l, mut s) = learning();
    s.keys("zai");
    s.take("在");
    s.act(Action::Reset);
    s.context(Context::of(u16s("我在")));
    s.keys("zai");
    let at = s.find("在");
    s.act(Action::Forget(at));
    assert_eq!(lossy(&s.take("再").commit), "再");
    assert_eq!(s.counted(), ["再(zai)"]);
    assert!(l.log.lock().unwrap().state().pairs.is_empty());
}

#[test]
fn a_piece_picked_while_learning_is_off_is_not_learned_with_the_rest() {
    let (_, mut s) = learning();
    s.keys("nizai");
    s.s.set_learning(false);
    s.take("你");
    s.s.set_learning(true);
    s.take("在");
    assert_eq!(s.counted(), [""; 0]);
}

#[test]
fn what_was_never_learned_is_neither_offered_nor_forgotten() {
    let l = few_words();
    let p = PinyinParts::new(l.data, l.index, Keys::Plain(Box::new(PinyinSegmenter::new())));
    let mut s = Typist { s: PinyinSession::new(p, None) };
    let page = s.keys("ni");
    assert!(offers(&mut s, 0).is_empty());
    assert_eq!(s.act(Action::Forget(0)), page);
    let (_, mut s) = learning();
    s.keys("wo");
    let mut predicted = s.act(Action::Select(0));
    assert!(predicted.predicting && predicted.actionable);
    assert!(offers(&mut s, 0).is_empty());
    predicted.commit.clear();
    assert_eq!(s.act(Action::Forget(0)), predicted);
    assert_eq!(s.counted(), ["我(wo)"]);
}

type Blocked = Rc<RefCell<Vec<String>>>;

fn blocking() -> (Typist, Blocked) {
    let l = Learner::new(few_words());
    let blocked = Blocked::default();
    let to = blocked.clone();
    let s = l.letters(|p| {
        p.prediction = true;
        p.block = Some(Box::new(move |m: &mut UserModel, e: &Entry| {
            to.borrow_mut().push(lossy(&e.text));
            m.block(e);
        }));
    });
    (s, blocked)
}

#[test]
fn a_prediction_learned_may_be_forgotten_and_any_blocked() {
    let (mut s, blocked) = blocking();
    s.keys("wo");
    assert!(s.act(Action::Select(0)).actionable);
    assert_eq!(offers(&mut s, 0), ["BLOCK"]);
    s.act(Action::Select(0));
    s.act(Action::Reset);
    s.keys("wo");
    assert_eq!(shown(&s.act(Action::Select(0)))[0], "再");
    assert_eq!(offers(&mut s, 0), ["FORGET", "BLOCK"]);
    assert!(s.act(Action::Forget(0)).predicting);
    assert_eq!(s.predicted("我", "再"), 0.0);
    assert_eq!(offers(&mut s, 0), ["BLOCK"]);
    let after = s.act(Action::Block(0));
    assert_eq!(*blocked.borrow(), ["再"]);
    assert!(!after.predicting && after.candidates.is_empty());
}

/// What is forgotten or blocked is kept, and it is near what is typed in a password.
#[test]
fn while_learning_is_off_nothing_is_forgotten_or_blocked() {
    let (mut s, blocked) = blocking();
    s.keys("wo");
    s.act(Action::Select(0));
    s.act(Action::Reset);
    s.s.set_learning(false);
    s.keys("wo");
    assert!(offers(&mut s, 0).is_empty());
    s.act(Action::Forget(0));
    s.act(Action::Block(0));
    assert_eq!(s.counted(), ["我(wo)"]);
    assert!(blocked.borrow().is_empty());
    s.s.set_learning(true);
    assert_eq!(offers(&mut s, 0), ["FORGET", "PIN", "BLOCK", "DEMOTE"]);
}

#[test]
fn a_prediction_after_a_word_picked_behind_the_apps_text_is_learned_after_that_word() {
    let (_, mut s) = learning();
    s.context(Context::of(u16s("我")));
    s.keys("zai");
    s.take("再");
    assert_eq!(s.first(), "见");
    assert_eq!(s.predicted("再", "见"), 1.0);
}

#[test]
fn a_pair_is_learned_only_where_one_word_follows_the_other_unbroken() {
    let (l, mut s) = learning();
    let pair = |l: &Learner| {
        let key = |p: &youmo_engine::learn::state::PairKey| p.prev == u16s("我") && p.next == u16s("在");
        l.log.lock().unwrap().state().pairs.iter().filter(|(k, _)| key(k)).map(|(_, v)| v.count).sum::<i32>()
    };
    s.pick("wo", "我");
    s.pick("zai", "在");
    assert_eq!(pair(&l), 1);
    // after a reset, text as typed, or text not learned, 在 follows nothing learned
    let breaks: [fn(&mut Typist); 3] = [
        |s| {
            s.act(Action::Reset);
        },
        |s| {
            s.keys("vvv");
            s.act(Action::CommitRaw);
        },
        |s| {
            s.pick("vvvni", "vvv你");
        },
    ];
    for (i, broken) in breaks.iter().enumerate() {
        s.pick("wo", "我");
        broken(&mut s);
        s.pick("zai", "在");
        assert_eq!(pair(&l), 1, "{i}");
    }
}

#[test]
fn the_first_reading_taken_whole_makes_no_new_word_and_another_taken_twice_comes_first() {
    let (_, mut s) = learning();
    assert_eq!(shown(&s.keys("nihaoma"))[0], "你好吗");
    s.act(Action::Select(0));
    assert_eq!(s.model().size(), 0);
    for n in 0..2 {
        let page = s.keys("nizai");
        assert_ne!(shown(&page)[0], "拟再");
        assert_eq!(s.tap(&page, "拟再"), "拟再");
        assert_eq!(s.model().size(), n);
        s.act(Action::Reset);
    }
    assert_eq!(shown(&s.keys("nizai"))[0], "拟再");
}

// what [keys] show first, and second
fn first_two(s: &mut Typist, keys: &str) -> Vec<String> {
    let page = s.keys(keys);
    s.act(Action::Reset);
    shown(&page)[..2].to_vec()
}

fn put_together(s: &mut Typist) {
    s.keys("nihao");
    s.take("拟");
    assert_eq!(lossy(&s.take("好").commit), "拟好");
    s.act(Action::Reset);
}

/// 简拼's first is the model's alone, the user's own word next.
#[test]
fn a_word_put_together_twice_comes_next_to_the_first_for_its_initials() {
    let l = Learner::new(few_words());
    let mut s = l.letters(|_| {});
    let fresh = shown(&s.keys("nh"));
    s.act(Action::Reset);
    assert_eq!(fresh[0], "你好");
    put_together(&mut s);
    // once may be a slip
    assert_eq!(shown(&s.keys("nh")), fresh);
    s.act(Action::Reset);
    put_together(&mut s);
    assert_eq!(first_two(&mut s, "nh"), ["你好", "拟好"]);
    for _ in 0..3 {
        s.pick("nihao", "拟好");
        s.act(Action::Reset);
    }
    assert_eq!(first_two(&mut s, "nh"), ["你好", "拟好"]);
    for _ in 0..3 {
        s.pick("nh", "你好");
        s.act(Action::Reset);
    }
    assert_eq!(first_two(&mut s, "nh"), ["你好", "拟好"]);
    s.keys("nh");
    s.act(Action::Forget(1));
    s.act(Action::Reset);
    assert_eq!(shown(&s.keys("nh")), fresh);
}

/// Its initial alone would cut sentences into the characters typed most.
#[test]
fn a_character_is_not_lifted_under_its_initial() {
    let l = Learner::new(few_words());
    for mut s in [l.letters(|_| {}), l.ziranma(|_| {})] {
        let first = first_two(&mut s, "n");
        for _ in 0..2 {
            s.pick("ni", "拟");
            s.act(Action::Reset);
        }
        assert_eq!(first_two(&mut s, "n"), first);
    }
}

// 拟 picked three times at ni, then a session that ranks by no habit: the counts alone put it where they reach
fn counted_only(counts: Counts) -> Typist {
    let l = Learner::new(few_words());
    let mut s = l.letters(|_| {});
    for _ in 0..3 {
        s.pick("ni", "拟");
        s.act(Action::Reset);
    }
    l.letters(|p| {
        p.learn_to = Default::default();
        p.use_ = LearningUse { counts, ..LearningUse::DEFAULT };
    })
}

#[test]
fn the_users_counts_go_into_sentences_and_not_over_a_word_typed_alone() {
    for (counts, ni, ni_jian) in
        [(Counts::Full, "拟", "拟见"), (Counts::None, "你", "你见"), (Counts::Multi, "你", "拟见")]
    {
        let mut s = counted_only(counts);
        assert_eq!(shown(&s.keys("ni"))[0], ni, "{counts:?}");
        s.act(Action::Reset);
        assert_eq!(shown(&s.keys("nijian"))[0], ni_jian, "{counts:?}");
    }
    assert_eq!(LearningUse::DEFAULT.counts, Counts::Multi);
}

/// A word read from the start was scored as all of the input at the last key: scored again once it is not, and back.
#[test]
fn a_key_at_a_time_reads_as_all_typed_at_once() {
    let mut s = counted_only(Counts::Multi);
    let by_key = shown(&s.keys("nijian"));
    s.act(Action::Reset);
    assert_eq!(strings(&s.s.type_all(&u16s("nijian")).candidates), by_key);
    s.act(Action::Reset);
    s.keys("nij");
    assert_eq!(shown(&s.act(Action::Backspace))[0], "你");
}

/// 啊 reads only the a; the bi after it are coarse words, held past the first page.
#[test]
fn a_key_not_read_leaves_what_the_first_does_not_read_as_typed() {
    let l = Learner::new(lexicon(&[("屄", -0.1, "bi"), ("啊", -2.0, "a")], &[]));
    let mut s = l.letters(|p| {
        p.coarse = CoarseWords::of(&["屄".to_string()], |w| p.index.find(&u16s(w)));
    });
    assert_eq!(shown(&s.keys("abi"))[0], "啊");
    let left = s.key(',');
    assert_eq!((lossy(&left.commit), left.handled), ("啊bi".into(), false));
    assert!(left.preedit.is_empty());
}

/// After a message sent, 我 forgotten is not what comes before: 再 still follows it as the field's text.
#[test]
fn a_word_forgotten_leaves_a_cleared_fields_text_before_what_comes_next() {
    for (cleared, first) in [(true, "再"), (false, "在")] {
        let (_, mut s) = learning();
        s.pick("wo", "我");
        s.act(Action::Reset);
        s.context(Context { cleared, ..Context::of(u16s("我")) });
        s.keys("wo");
        let at = s.find("我");
        s.act(Action::Forget(at));
        s.act(Action::Backspace);
        s.act(Action::Backspace);
        assert_eq!(shown(&s.keys("zai"))[0], first, "cleared {cleared}");
    }
}
