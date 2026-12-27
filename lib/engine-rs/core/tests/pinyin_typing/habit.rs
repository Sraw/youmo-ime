// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Candidates ranked by the user's habits: what follows the first, pins, forgetting, expiry.

use crate::boards::{code, first, on, plain, shuangpin, word};
use crate::typist::{Learner, Lexicon, Typist, before, few_words, lexicon, shown};
use youmo_engine::glide::pinyin_glide::{GlideUser, PinyinGlide, Spelling};
use youmo_engine::glide::{GlideLayout, Weights};
use youmo_engine::lattice::Penalties;
use youmo_engine::learn::record::kinds;
use youmo_engine::learn::{Code, Habits, Row};
use youmo_engine::pinyin::PinyinSegmenter;
use youmo_engine::session::{Action, Offer, PinyinParts, Session};
use youmo_engine::text::{lossy, u16s};

const DAY: i64 = 24 * 60;

fn learning() -> (Learner, Typist) {
    let l = Learner::new(few_words());
    let s = l.letters(|_| {});
    (l, s)
}

fn over(words: &[(&str, f32, &str)]) -> Typist {
    Learner::new(lexicon(words, &[])).letters(|_| {})
}

fn at(page: &[String], text: &str) -> usize {
    page.iter().position(|c| c == text).unwrap_or_else(|| panic!("{text} in {page:?}"))
}

// [n] days each with something typed
fn typing_days(l: &Learner, s: &mut Typist, n: i32) {
    for _ in 0..n {
        l.clock.minutes(DAY);
        s.picks("zai", "在");
    }
}

#[test]
fn the_code_line_and_enter_follow_the_ranked_first() {
    let (_, mut s) = learning();
    let fresh = s.keys("xian");
    assert_eq!((first(&fresh), code(&fresh)), ("先".into(), "xian".into()));
    s.act(Action::Reset);
    for _ in 0..2 {
        s.picks("xian", "西安");
    }
    let ranked = s.keys("xian");
    assert_eq!((first(&ranked), code(&ranked)), ("西安".into(), "xi an".into()));
    assert_eq!(s.raw(), "xian");
}

#[test]
fn the_decoders_own_first_picked_over_another_shown_first_restarts_the_streak() {
    let (l, mut s) = learning();
    let pick = |s: &mut Typist, text: &str| {
        s.picks("xian", text);
        let row = l.commits().pop().unwrap().rows.remove(0);
        (row.corrected(), row.flags & Row::OWN_FIRST != 0)
    };
    assert_eq!(pick(&mut s, "西安"), (true, false));
    assert_eq!(s.pins("xian", "西安", true)[0], "西安");
    assert_eq!(pick(&mut s, "先"), (true, true));
    s.pins("xian", "西安", false);
    assert_eq!(pick(&mut s, "西安"), (true, false));
    assert_eq!(s.all("xian")[0], "先");
    pick(&mut s, "西安");
    assert_eq!(s.all("xian")[0], "西安");
}

#[test]
fn a_first_forgotten_is_the_decoders_again() {
    let (_, mut s) = learning();
    for _ in 0..2 {
        s.picks("xian", "西安");
    }
    assert_eq!(first(&s.keys("xian")), "西安");
    s.act(Action::Forget(0));
    s.act(Action::Reset);
    assert_eq!(s.all("xian")[0], "先");
}

#[test]
fn a_first_unused_for_thirty_typing_days_is_gone() {
    let (l, mut s) = learning();
    for _ in 0..2 {
        s.picks("xian", "西安");
    }
    // days nothing was typed on do not count
    l.clock.minutes(60 * DAY);
    typing_days(&l, &mut s, 29);
    assert_eq!(s.all("xian")[0], "西安");
    typing_days(&l, &mut s, 1);
    assert_eq!(s.all("xian")[0], "先");
}

// one that ends where the decoder's first word ends
#[test]
fn a_word_of_the_start_is_pinned_under_its_own_keys() {
    let l = Learner::new(few_words());
    let mut s = on(l.lexicon, plain(PinyinSegmenter::new()), |p| {
        p.page_size = 20;
        p.prediction = false;
        p.learn_to = l.learn_to(kinds::FULL);
    });
    assert!(at(&shown(&s.keys("nihaoma")), "你好") > 0);
    let there = s.find("你好");
    s.act(Action::Pin(there));
    s.act(Action::Reset);
    let pinned = l.habits.pinned(&Code::new(u16s(kinds::FULL), u16s("nihao"))).unwrap();
    assert_eq!(lossy(&pinned.text), "你好");
    assert!(l.habits.pinned(&Code::new(u16s(kinds::FULL), u16s("nihaoma"))).is_none());
    assert_eq!(s.all("nihao")[0], "你好");
}

// 双拼: a lone key offers only words typed or chosen, a pinned one from then on
#[test]
fn a_word_just_pinned_is_offered_for_the_rest_of_the_keys_as_when_typed_again() {
    let l = Learner::new(few_words());
    let mut p = PinyinParts::new(l.lexicon.data, l.lexicon.index, shuangpin("XIAOHE", None, &[]));
    p.page_size = 40;
    p.prediction = false;
    p.learn_to = l.learn_to("sp:XIAOHE");
    let mut s = l.typist(p);
    let page = shown(&s.keys("nihcnih"));
    let pinned = shown(&s.act(Action::Pin(at(&page, "拟") as i32)));
    s.act(Action::Reset);
    assert!(!page.contains(&"你好拟ih".to_string()) && pinned.contains(&"你好拟ih".to_string()), "{pinned:?}");
    assert_eq!(pinned, s.all("nihcnih"));
}

#[test]
fn the_rest_after_a_piece_is_ranked_after_it() {
    let (_, mut s) = learning();
    let pieces = |s: &mut Typist| {
        s.context(before("你"));
        s.keys("haozai");
        s.take("好")
    };
    assert_eq!(first(&pieces(&mut s)), "在");
    s.act(Action::Reset);
    for _ in 0..2 {
        let rest = pieces(&mut s);
        s.tap(&rest, "再");
        s.act(Action::Reset);
    }
    assert_eq!(first(&pieces(&mut s)), "再");
}

// 点 then 了, never made a word
#[test]
fn two_picks_are_one_text_under_their_keys_next_time() {
    let words =
        [("带来", -2.0, "dai lai"), ("点", -3.0, "dian"), ("打", -3.0, "da"), ("了", -2.0, "le"), ("来", -3.0, "lai")];
    let mut s = over(&words);
    assert_eq!(first(&s.keys("dl")), "带来");
    let rest = s.take("点");
    assert_eq!(s.tap(&rest, "了"), "点了");
    s.act(Action::Reset);
    assert_eq!(s.all("dl")[..2], ["带来", "点了"]);
    s.picks("dl", "点了");
    assert_eq!(s.all("dl")[0], "点了");
}

#[test]
fn a_word_corrected_to_under_its_initials_is_second_spelt_in_part() {
    let words = [
        ("带来", -2.0, "dai lai"),
        ("电量", -2.0, "dian liang"),
        ("店里", -2.0, "dian li"),
        ("电力", -2.1, "dian li"),
        ("点", -3.0, "dian"),
        ("打", -3.0, "da"),
        ("了", -4.0, "le"),
        ("来", -3.0, "lai"),
        ("量", -3.0, "liang"),
        ("里", -2.0, "li"),
    ];
    let mut s = over(&words);
    assert!(s.all("dianl").iter().position(|c| c == "点了").is_none_or(|i| i > 1));
    s.keys("dl");
    let rest = s.take("点");
    assert_eq!(s.tap(&rest, "了"), "点了");
    s.act(Action::Reset);
    assert_eq!(s.all("dianl")[1], "点了");
}

// once is not enough, and never first nor second so
#[test]
fn a_word_used_twice_spelt_in_full_goes_third_under_its_initials_and_parts() {
    let words = [
        ("风化", -1.5, "feng hua"),
        ("丰厚", -1.6, "feng hou"),
        ("风火", -1.7, "feng huo"),
        ("凤凰", -1.8, "feng huang"),
        ("发挥", -1.4, "fa hui"),
        ("奉化", -4.0, "feng hua"),
        ("风", -2.0, "feng"),
        ("化", -2.0, "hua"),
        ("奉", -4.0, "feng"),
    ];
    let mut s = Learner::new(lexicon(&words, &[])).letters(|p| p.emoji = Box::new(|_| vec!["🌀".into()]));
    let keys = ["fh", "fengh", "feng'h"];
    let places = |s: &mut Typist| keys.map(|k| s.all(k).iter().position(|c| c == "奉化"));
    let fresh = places(&mut s);
    assert!(fresh.iter().all(|p| p.is_none_or(|i| i > 2)), "{fresh:?}");
    s.picks("fenghua", "奉化");
    assert_eq!(places(&mut s), fresh);
    s.picks("fenghua", "奉化");
    for k in keys {
        assert_eq!(s.all(k)[2..4], ["奉化", "🌀"], "{k}");
    }
}

#[test]
fn a_pin_is_first_where_nothing_is_learned() {
    let (l, mut s) = learning();
    l.habits.pin(&Code::new(u16s(kinds::FULL), u16s("zai")), &u16s("再"), &u16s("zai"), true);
    s.s.set_learning(false);
    assert_eq!(first(&s.keys("zai")), "再");
    s.act(Action::Select(1));
    assert!(l.commits().is_empty());
}

// a glide and 联想 read it still
#[test]
fn a_word_of_the_users_own_unused_for_a_month_keeps_its_reading() {
    let (l, mut s) = learning();
    for _ in 0..2 {
        s.keys("nizai");
        s.take("拟");
        assert_eq!(s.first(), "拟再");
        s.act(Action::Reset);
    }
    l.clock.minutes(DAY);
    typing_days(&l, &mut s, 31);
    let model = s.model();
    let id = model.known(&word("拟再", "ni zai"));
    assert_eq!(model.count(id), 0.0);
    assert!(model.chosen_word(id));
    let layout = GlideLayout::qwerty();
    let path: Vec<f32> = "nizai".encode_utf16().flat_map(|c| <[f32; 2]>::from(layout.centre(c))).collect();
    let model = &*model;
    let learned = |w: i32| model.count(w) > 0.0;
    let blocked = |w: i32, node: i32| model.blocked_at(w, node);
    let user =
        GlideUser { version: None, unigram: None, words: Some(model), learned: Some(&learned), blocked: &blocked };
    let mut glide = PinyinGlide::new(l.lexicon.data, l.lexicon.index, Weights::default(), Penalties::default());
    let read = glide.decode(&path, &layout, 10, &Spelling::full(), &user);
    assert!(read.iter().any(|r| lossy(&r.word) == "拟再"));
    assert_eq!(s.all("nz")[1], "拟再");
}

// more names of wxm than the decoder lists, each likelier than an unknown word
fn names() -> Lexicon {
    let w = ["wa", "wai", "wan", "wang", "wei", "wen", "weng", "wo", "wu"];
    let of =
        |i: usize| (format!("{}小明", char::from_u32(0x4e00 + i as u32).unwrap()), format!("{} xiao ming", w[i % 9]));
    let names: Vec<_> = (0..80).map(of).collect();
    let mut all: Vec<_> = names.iter().map(|(n, r)| (n.as_str(), -3.0, r.as_str())).collect();
    all.extend([("小", -1.0, "xiao"), ("明", -1.0, "ming"), ("王小明", -1.5, "wang xiao ming")]);
    lexicon(&all, &[])
}

#[test]
fn a_name_added_by_hand_is_on_the_first_page() {
    let l = Learner::new(names());
    let session = |page_size: usize| {
        let mut s = l.letters(|p| {
            p.page_size = page_size;
            p.added_words = Box::new(|| vec![u16s("汪小明")]);
        });
        s.model().list_by_hand(&word("汪小明", "wang xiao ming"));
        s
    };
    assert_eq!(session(5).all("wxm")[..2], ["王小明", "汪小明"]);
    assert!(at(&session(5).all("wangxiaoming"), "汪小明") <= 1);
    // of the start, right after the decoder's first word there
    let longer = session(20).all("wxmxm");
    assert_eq!(at(&longer, "汪小明"), at(&longer, "王小明") + 1);
}

#[test]
fn letters_learned_can_be_forgotten() {
    let (_, mut s) = learning();
    let forget = |s: &mut Typist| {
        s.keys("vvv");
        let at = s.find("vvv");
        s.s.offers(at).has(Offer::Forget)
    };
    assert!(!forget(&mut s));
    s.raw();
    s.act(Action::Reset);
    assert!(forget(&mut s));
}

#[test]
fn a_word_added_by_hand_then_deleted_is_theirs_no_more() {
    let l = Learner::new(few_words());
    let added = std::rc::Rc::new(std::cell::RefCell::new(vec![u16s("西安")]));
    let list = added.clone();
    let mut s = l.letters(|p| p.added_words = Box::new(move || list.borrow().clone()));
    s.model().list_by_hand(&word("西安", "xi an"));
    let forget = |s: &mut Typist| {
        s.keys("xian");
        let at = s.find("西安");
        let offered = s.s.offers(at).has(Offer::Forget);
        s.act(Action::Reset);
        offered
    };
    assert!(forget(&mut s));
    added.borrow_mut().clear();
    s.model().unlist(&word("西安", "xi an"));
    assert!(!forget(&mut s));
}

// no word of the model's: put in as its words
#[test]
fn a_sentence_pinned_is_first_though_the_decoder_misses_it() {
    let l = Learner::new(names());
    let mut s = l.letters(|p| p.page_size = 5);
    assert!(!s.all("wxmwxm").contains(&"丁小明丁小明".into()));
    let code = Code::new(u16s(kinds::FULL), u16s("wxmwxm"));
    l.habits.pin(&code, &u16s("丁小明丁小明"), &u16s("wai xiao ming wai xiao ming"), true);
    assert_eq!(s.all("wxmwxm")[0], "丁小明丁小明");
}
