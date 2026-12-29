// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the session writes to the learning record, keyboard by keyboard; nothing it ranks by.

use crate::typist::{Learner, Typist, bar, before, few_words, lexicon, strings};
use std::sync::{Arc, Mutex};
use youmo_engine::learn::habits::LogHabits;
use youmo_engine::learn::{LearnRecord, Take};
use youmo_engine::phrase::{CustomPhrases, PhraseBook};
use youmo_engine::pinyin::NineKeyLetters;
use youmo_engine::session::{Action, Context, Session};
use youmo_engine::table::{HandedBack, LookUpSession};
use youmo_engine::text::{Text, lossy, u16s};

fn letters() -> (Learner, Typist) {
    let l = Learner::new(few_words());
    let s = l.letters(|_| {});
    (l, s)
}

fn nine() -> (Learner, Typist, String) {
    let l = Learner::new(few_words());
    let (s, kind) = (l.nine_keys(|_| {}), l.nine_kind());
    (l, s, kind)
}

const NI_HAO: [&str; 3] = ["qp:nihao||你好(ni hao)|A|3", "qp:ni||你(ni)|A|4", "qp:hao|你|好(hao)|A|4"];

#[test]
fn the_first_taken_is_one_row_and_one_for_each_word_in_it() {
    let (l, mut s) = letters();
    s.keys("nihao");
    assert_eq!(s.first(), "你好");
    assert_eq!(l.rows(), NI_HAO);
}

#[test]
fn pieces_picked_are_each_a_pick_and_corrected_whole() {
    let (l, mut s) = letters();
    s.keys("nizai");
    s.take("拟");
    assert_eq!(lossy(&s.take("再").commit), "拟再");
    let rows = l.rows();
    assert!(rows.contains(&"qp:ni||拟(ni)|C*|5".into()), "{rows:?}");
    assert!(rows.iter().any(|r| r.starts_with("qp:zai|拟|再(zai)|A|")), "{rows:?}");
    assert!(rows.contains(&"qp:nizai||拟再(ni zai)|C*|2".into()), "{rows:?}");
    assert_eq!(rows.len(), 3);
}

#[test]
fn a_commit_follows_the_word_before_it() {
    let l = Learner::new(few_words());
    let mut s = l.letters(|p| {
        p.learn_to.simplify = Arc::new(|t| t.iter().map(|&c| if c == '點' as u16 { '点' as u16 } else { c }).collect());
    });
    s.keys("ni");
    s.first();
    s.keys("hao");
    s.first();
    assert_eq!(l.whole().1, "你");
    // (the field's text, sent as a message, the word the next commit follows)
    for (text, cleared, prev) in
        [("我點", false, "点"), ("你好", true, ""), ("你好，", false, ""), ("你好 ", false, "你好")]
    {
        s.context(Context { cleared, ..Context::of(u16s(text)) });
        s.keys("zai");
        s.first();
        assert_eq!(l.whole().1, prev, "{text}");
    }
}

#[test]
fn a_message_sent_is_no_word_before_though_the_field_still_ends_with_it() {
    let (l, mut s) = letters();
    let sent = |text: &str| Context { cleared: true, ..Context::of(u16s(text)) };
    s.keys("nihao");
    s.first();
    s.context(sent("你好"));
    s.keys("zai");
    s.first();
    assert_eq!(l.whole().1, "");
    s.context(sent("你好再"));
    s.act(Action::Backspace);
    s.keys("zai");
    s.first();
    assert_eq!(l.whole().1, "");
}

/// The end of a text a computer read in the field is no start of a word either, that a commit then completes; a phone's
/// field told as cleared had it typed there.
#[test]
fn a_text_read_begins_no_word_that_the_next_commit_ends() {
    for (cleared, read_to, prev) in [(false, 0, "你好"), (true, 0, "你好"), (true, 1, "好")] {
        let (l, mut s) = letters();
        s.context(Context { cleared, read_to, ..Context::of(u16s("你")) });
        s.keys("hao");
        s.first();
        s.keys("zai");
        s.first();
        assert_eq!(l.whole().1, prev, "cleared {cleared}, read to {read_to}");
    }
}

/// As a table's lookup tells it: 你 was there, 好 was typed since.
#[test]
fn of_a_text_partly_cleared_only_the_rest_is_a_word_before() {
    for (read_to, prev) in [(0, "你好"), (1, "好")] {
        let (l, mut s) = letters();
        s.context(Context { read_to, host: true, ..Context::of(u16s("你好")) });
        s.keys("zai");
        s.first();
        assert_eq!(l.whole().1, prev, "{read_to}");
    }
}

#[test]
fn a_key_not_read_takes_the_first_and_ends_the_word_before() {
    let (l, mut s) = letters();
    s.keys("nihao");
    assert_eq!(lossy(&s.key(',').commit), "你好");
    assert_eq!(l.rows(), NI_HAO);
    s.keys("zai");
    s.first();
    assert_eq!(l.whole().1, "");
}

#[test]
fn letters_put_in_as_typed_are_one_row_uncorrected() {
    let (l, mut s) = letters();
    s.keys("nihao");
    s.act(Action::CommitRaw);
    assert_eq!(l.rows(), ["qp:nihao||nihao|F|3"]);
}

/// A table's 拼 key turned off mid-lookup: a piece already picked is put in and learned, the letters are not.
#[test]
fn keys_handed_back_are_not_learned_but_a_piece_picked_is() {
    let (l, mut s) = letters();
    s.keys("nihao");
    assert_eq!(s.s.hand_back(), HandedBack { picked: Text::new(), record: None, keys: u16s("nihao") });
    assert!(l.heard().is_empty());
    s.keys("nihao");
    s.take("你");
    let back = s.s.hand_back();
    assert_eq!((back.picked, back.keys), (u16s("你"), u16s("hao")));
    assert_eq!(l.rows(), ["qp:ni||你(ni)|C|7"]);
    assert_eq!(back.record, l.commits().pop());
}

#[test]
fn shuangpin_is_filed_under_its_scheme() {
    let l = Learner::new(few_words());
    let mut s = l.ziranma(|_| {});
    s.keys("nihk");
    assert_eq!(s.first(), "你好");
    assert_eq!(
        l.rows(),
        ["sp:Ziranma:nihk||你好(ni hao)|A|3", "sp:Ziranma:ni||你(ni)|A|4", "sp:Ziranma:hk|你|好(hao)|A|4"]
    );
}

#[test]
fn the_nine_keys_are_filed_under_their_digits() {
    let (l, mut s, k) = nine();
    s.keys("64426");
    assert_eq!(s.first(), "你好");
    assert_eq!(
        l.rows(),
        [format!("{k}:64426||你好(ni hao)|A|3"), format!("{k}:64||你(ni)|A|4"), format!("{k}:426|你|好(hao)|A|4")]
    );
    assert!(l.commits()[0].takes.is_empty());
}

#[test]
fn a_syllable_taken_in_the_bar_keeps_its_digits_and_is_a_hint() {
    let (l, mut s, k) = nine();
    s.keys("64426");
    s.act(Action::Syllable { index: 0, of: -1 });
    s.first();
    let commit = l.commits().pop().unwrap();
    let whole = commit.rows.iter().find(|r| r.whole()).unwrap();
    assert_eq!(l.whole().0, format!("{k}:64426"));
    assert_eq!(whole.how, b'H' as u16);
    let layout = u16s(&NineKeyLetters::standard().tag());
    assert_eq!(commit.takes, [Take { layout, digits: u16s("64"), syllable: u16s("ni") }]);
}

#[test]
fn a_syllable_given_back_is_its_digits_again() {
    let (l, mut s, k) = nine();
    s.keys("64426");
    s.act(Action::Syllable { index: 1, of: -1 });
    s.act(Action::Backspace);
    s.act(Action::Backspace);
    s.keys("6");
    s.first();
    assert_eq!(l.whole().0, format!("{k}:64426"));
    assert!(l.commits()[0].takes.is_empty());
}

#[test]
fn a_letter_taken_in_the_bar_is_no_hint() {
    let (l, mut s, _) = nine();
    let page = s.keys("64");
    let n = bar(&page).iter().position(|t| t == "N").unwrap();
    s.act(Action::Syllable { index: n as i32, of: -1 });
    s.first();
    assert!(l.commits()[0].takes.is_empty());
}

/// 连按's letter is its own, not its key: what it reads is no habit of the digits.
#[test]
fn a_letter_pressed_for_is_filed_apart() {
    let (l, mut s, _) = nine();
    s.key('6');
    s.act(Action::Letter { letter: 'n' as u16, again: true, glided: false });
    s.keys("4");
    s.first();
    assert_eq!(l.whole().0, format!("t9m:{}:n4", NineKeyLetters::standard().tag()));
}

#[test]
fn a_glide_is_filed_as_full_pinyin() {
    let (l, mut s, _) = nine();
    for c in "nihao".chars() {
        s.act(Action::Letter { letter: c as u16, again: false, glided: true });
    }
    s.first();
    assert_eq!(l.whole().0, "qp:nihao");
    let mut s = l.ziranma(|_| {});
    for c in "nihk".chars() {
        s.act(Action::Key { char: c as u16, glided: true, at: f32::NAN, touch: None, caps_lock: false });
    }
    s.first();
    assert_eq!(l.whole().0, "qp:nihao");
}

/// 鲜, glided though the session held it back for 你好, is a pick over it.
#[test]
fn a_glided_word_held_back_is_learned_as_picked_over_the_first() {
    let (l, mut s) = letters();
    s.s.held_back(&u16s("鲜"), &u16s("xian"), || u16s("你好"));
    assert_eq!(l.rows(), ["qp:xian||鲜(xian)|B*|3"]);
    s.s.set_learning(false);
    s.s.held_back(&u16s("鲜"), &u16s("xian"), || u16s("你好"));
    assert_eq!(l.commits().len(), 1);
}

#[test]
fn a_pin_and_what_is_forgotten_are_written_with_their_keys_and_text() {
    let (l, mut s) = letters();
    s.keys("nihao");
    s.act(Action::Pin(0));
    let LearnRecord::Pin { code, text, on: true, .. } = &l.heard()[0] else { panic!("{:?}", l.heard()) };
    assert_eq!((lossy(&code.keys), lossy(text)), ("nihao".into(), "你好".into()));
    s.act(Action::Reset);
    let forgotten = |l: &Learner| -> Vec<Text> {
        l.heard()
            .iter()
            .filter_map(|r| if let LearnRecord::Forget { text, .. } = r { Some(text.clone()) } else { None })
            .collect()
    };
    s.keys("ni");
    s.take("拟");
    s.keys("ni");
    let at = s.find("拟");
    s.act(Action::Forget(at));
    assert_eq!(strings(&forgotten(&l)), ["拟"]);
    s.act(Action::Reset);
    s.keys("nihaoma");
    s.first();
    s.keys("nihaoma");
    let at = s.find("你好吗");
    s.act(Action::Forget(at));
    assert_eq!(strings(&forgotten(&l)), ["拟", "你好吗"]);
}

#[test]
fn a_phrase_taken_learns_nothing_and_the_word_after_it_still_counts_as_first() {
    let l = Learner::new(few_words());
    let mut s = l.letters(|p| {
        p.phrase_book =
            PhraseBook::new(CustomPhrases::parse("nihao,1=你好呀"), CustomPhrases::empty(), Box::new(|_| Ok(())));
    });
    s.keys("nihao");
    assert_eq!(s.first(), "你好呀");
    assert!(l.heard().is_empty());
    s.keys("nihao");
    s.act(Action::Select(1));
    assert_eq!(l.rows()[0], NI_HAO[0]);
}

#[test]
fn a_fault_of_the_record_loses_no_commit() {
    let l = Learner::new(few_words());
    l.log.lock().unwrap().appended = Some(Box::new(|_| panic!("a fault")));
    let told: Arc<Mutex<Vec<String>>> = Arc::default();
    let to = told.clone();
    let habits = LogHabits::new(l.log.clone(), Arc::new(move |e| to.lock().unwrap().push(e.to_string())));
    let mut s = l.letters(|p| p.learn_to.habits = Arc::new(habits));
    s.keys("nihao");
    assert_eq!(s.first(), "你好");
    assert_eq!(told.lock().unwrap().len(), 1);
}

/// 取消固定 is the user's own act: kept even where nothing typed is learned.
#[test]
fn an_unpin_where_learning_is_off_is_written() {
    let (l, mut s) = letters();
    s.keys("nihao");
    s.act(Action::Pin(0));
    s.act(Action::Reset);
    s.s.set_learning(false);
    s.keys("nihao");
    let at = s.find("你好");
    s.act(Action::Unpin(at));
    let pins: Vec<bool> =
        l.heard().iter().filter_map(|r| if let LearnRecord::Pin { on, .. } = r { Some(*on) } else { None }).collect();
    assert_eq!(pins, [true, false]);
}

#[test]
fn a_prediction_taken_is_filed_under_the_word_before() {
    let l = Learner::new(few_words());
    let mut s = l.letters(|p| p.prediction = true);
    s.keys("zai");
    let after = s.take("再");
    assert_eq!(strings(&after.candidates)[0], "见");
    s.first();
    assert_eq!(l.rows(), ["pred:再|再|见|D|3"]);
}

#[test]
fn a_prediction_taken_after_a_text_read_is_not_filed_under_a_word_it_began() {
    let whole = "pred:你好|你好|吗|D|3";
    for (cleared, read_to, filed) in [(false, 0, whole), (true, 0, whole), (true, 1, "pred:好|好|吗|D|3")] {
        let words = [("你", -4.0, "ni"), ("好", -4.0, "hao"), ("你好", -2.0, "ni hao"), ("吗", -3.0, "ma")];
        let l = Learner::new(lexicon(&words, &[("好", "吗", -0.5)]));
        let mut s = l.letters(|p| p.prediction = true);
        s.context(Context { cleared, read_to, ..Context::of(u16s("你")) });
        s.keys("hao");
        let after = s.take("好");
        assert_eq!(strings(&after.candidates)[0], "吗", "cleared {cleared}, read to {read_to}");
        s.first();
        assert_eq!(l.rows(), [filed], "cleared {cleared}, read to {read_to}");
    }
}

#[test]
fn nothing_is_written_while_learning_is_off() {
    let (l, mut s) = letters();
    s.s.set_learning(false);
    s.keys("nihao");
    s.first();
    assert!(l.heard().is_empty());
}

/// A password typed, then learning on again: its text is no word before what comes next, and none of it is kept to
/// tell a deletion by.
#[test]
fn text_typed_while_learning_is_off_is_no_word_before() {
    for followed in ["", "我"] {
        let (l, mut s) = letters();
        s.s.set_learning(false);
        s.keys("nihao");
        s.first();
        if !followed.is_empty() {
            s.s.follow(&u16s(followed));
        }
        s.s.set_learning(true);
        s.keys("zai");
        s.first();
        assert_eq!(l.whole().1, "", "{followed}");
    }
}

#[test]
fn a_mark_erased_leaves_the_word_before_it() {
    let (l, mut s) = letters();
    s.context(before("你，"));
    s.act(Action::Backspace);
    s.keys("hao");
    s.first();
    assert_eq!(l.whole().1, "你");
}

#[test]
fn pieces_put_together_twice_are_the_users_word() {
    let (l, mut s) = letters();
    s.context(before(""));
    for _ in 0..2 {
        s.keys("nizai");
        s.take("拟");
        s.take("再");
    }
    assert!(l.log.lock().unwrap().state().mine.contains_key(&u16s("拟再")));
}
