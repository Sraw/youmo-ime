// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画 over characters given strokes here: what typing lists, teaches and offers.

mod filtered;
mod lookup;

use super::session::StrokeSession;
use super::*;
use crate::data::code_table::tests::table;
use crate::data::{CodeTable, WordIndex};
use crate::learn::control::learning_menu::{Reason, reason};
use crate::learn::habits::Habits;
use crate::learn::record::kinds;
use crate::learn::{Code, Words};
use crate::pinyin::syllables;
use crate::session::{Action, Context, Offer, Session, Snapshot};
use crate::table::session_tests::{Typist, agree, texts};
use crate::text::{Text, lossy, u16s};
use crate::user::Entry;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

// the decoder's fixture has the words 乵交 乵亵 乵亁, likeliest first, and 乭人
const ORDERS: &[(&str, &str)] = &[("pn", "乵"), ("ps", "人"), ("szh", "交"), ("nz", "亵"), ("nzh", "亁"), ("hh", "乭")];

fn strokes(orders: &[(&str, &str)], score: CharScore<'static>) -> &'static Strokes<'static> {
    let table = CodeTable::owning(table("header.键码=hspnz\nheader.码长=64\n", orders), false).expect("a table");
    Box::leak(Box::new(Strokes::new(table, score).expect("strokes")))
}

struct Drawing {
    session: StrokeSession<'static>,
    clock: Rc<crate::session::Clock>,
}

impl Drawing {
    fn new(typist: &Typist) -> Self {
        Self::with(typist, |_| {})
    }

    fn with(typist: &Typist, change: impl FnOnce(&mut StrokeParts<'static>)) -> Self {
        let m = &typist.model;
        let index: &'static WordIndex = m.index;
        let strokes = strokes(ORDERS, char_score(m.data, index));
        let forgets = typist.habits.clone();
        let mut parts = StrokeParts {
            data: m.data,
            index,
            words: m.words,
            scored_by_user: false,
            strokes: Some((Rc::new(StrokeIndex::new(strokes)), Rc::new(StrokeWords::of(strokes, m.data, index)))),
            options: StrokeOptions::default(),
            prediction: false,
            coarse: Default::default(),
            habits: typist.habits.clone(),
            kind: kind(),
            block: None,
            forgotten: Box::new(move |t| forgets.forget(t)),
            blocked_under: None,
            held: Box::new(|_| false),
            simplify: Box::new(<[u16]>::to_vec),
            reading_of: Box::new(|_| Some(u16s("ren shi"))),
            clock: typist.clock.clone(),
            added_texts: Box::new(Vec::new),
            added_changes: Box::new(|| 0),
        };
        change(&mut parts);
        Drawing { session: StrokeSession::new(parts, typist.user.borrow_mut().take()), clock: typist.clock.clone() }
    }

    fn act(&mut self, action: Action) -> Snapshot {
        self.session.apply(&action)
    }

    fn keys(&mut self, keys: &str) -> Snapshot {
        u16s(keys).into_iter().map(|c| self.act(Action::key(c))).last().expect("keys")
    }

    // everything listed for [keys] typed anew
    fn listed(&mut self, keys: &str) -> Vec<String> {
        self.act(Action::Reset);
        self.keys(keys);
        self.all()
    }

    fn all(&mut self) -> Vec<String> {
        self.session.candidates(0, 100).iter().map(|c| lossy(&c.text)).collect()
    }

    fn pick(&mut self, keys: &str, text: &str) -> Snapshot {
        self.keys(keys);
        let shown = self.all();
        let at = shown.iter().position(|c| c == text).unwrap_or_else(|| panic!("{text} in {shown:?}"));
        self.act(Action::Pick(at as i32))
    }

    fn own(&mut self, text: &str, count: f32) {
        let model = &mut self.session.user.as_mut().expect("a user").model;
        let id = model.own(&entry(text));
        model.set_count(id, count, None);
    }
}

fn entry(text: &str) -> Entry {
    Entry::new(u16s(text), vec![syllables().id("ren"); text.chars().count()])
}

fn kind() -> Text {
    kinds::table(&u16s(super::lookup::BLOCK_TABLE))
}

fn code(keys: &str) -> Code {
    Code::new(kind(), u16s(keys))
}

fn uses(typist: &Typist, keys: &str, text: &str) -> i32 {
    typist.habits.uses(&code(keys), &Words::of(u16s(text), Text::new()))
}

#[test]
fn with_nothing_typed_the_split_and_wildcard_keys_type_their_faces_and_clear_does_nothing() {
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, |p| p.prediction = true);
    assert_eq!(lossy(&d.act(Action::key(StrokeKeys::SPLIT)).commit), "、");
    assert_eq!(lossy(&d.act(Action::key(StrokeKeys::ANY)).commit), "*");
    let picked = d.pick("pn", "乵");
    assert!(picked.predicting);
    let cleared = d.act(Action::key(StrokeKeys::CLEAR));
    assert_eq!((cleared.commit.len(), cleared.handled, cleared.candidates), (0, true, picked.candidates));
}

#[test]
fn a_second_split_in_a_row_adds_nothing() {
    let typist = Typist::new();
    assert_eq!(lossy(&Drawing::new(&typist).keys("p''").preedit), "丿'");
}

#[test]
fn a_first_parts_character_leaves_the_rest_typed_and_is_not_learned_under_the_splits_strokes() {
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, |p| p.prediction = true);
    let left = d.pick("p's", "人");
    assert_eq!(
        (lossy(&left.commit), lossy(&left.preedit), texts(&left.candidates)),
        ("人".into(), "丨".into(), vec!["交".into()])
    );
    assert_eq!((uses(&typist, "p's", "人"), uses(&typist, "p", "人")), (0, 0));
    d.act(Action::Reset);
    // nothing typed after the split: the typing ends
    let ended = d.pick("p'", "乵");
    assert_eq!((lossy(&ended.commit), ended.preedit.len(), ended.predicting), ("乵".into(), 0, true));
}

// @Uat("TBL-67")
#[test]
fn a_pick_under_a_wildcard_is_not_learned_under_it() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.pick("p*", "乵");
    d.pick("pn", "乵");
    assert_eq!((uses(&typist, "p*", "乵"), uses(&typist, "pn", "乵")), (0, 1));
}

// @Uat("TBL-92")
#[test]
fn the_users_words_lead_the_most_typed_first_read_anew_as_they_change() {
    let typist = Typist::new();
    let added: Rc<RefCell<Vec<&str>>> = Rc::default();
    let changes = Rc::new(Cell::new(0));
    let (texts, at) = (added.clone(), changes.clone());
    let mut d = Drawing::with(&typist, |p| {
        p.added_texts = Box::new(move || texts.borrow().iter().map(|t| u16s(t)).collect());
        p.added_changes = Box::new(move || at.get());
    });
    d.own("乵人", 1.0);
    d.own("乵乭", 5.0);
    assert_eq!(d.listed("p'")[..3], ["乵乭", "乵人", "乵交"]);
    // one remembered after they were read
    d.own("人人", 9.0);
    assert_eq!(d.listed("p'")[..3], ["人人", "乵乭", "乵交"], "two of the user's own, then the dictionary's");
    assert!(d.listed("p'").contains(&"乵人".into()));
    assert!(!d.listed("p's'p'h'p").contains(&"人交人乭人".into()));
    // added by hand
    added.borrow_mut().push("人交人乭人");
    changes.set(1);
    assert_eq!(d.listed("p's'p'h'p")[0], "人交人乭人");
    // the longest, whose last 分词 splits nothing more
    added.borrow_mut().push("人交人乭人人人人人人人交");
    changes.set(2);
    assert_eq!(d.listed("p's'p'h'p'p'p'p'p'p'p's'")[0], "人交人乭人人人人人人人交");
}

#[test]
fn twenty_words_the_same_strokes_start_list_the_last_typed_first() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    let chars = [("ps", "人"), ("szh", "交"), ("hh", "乭"), ("nz", "亵"), ("nzh", "亁")];
    // twenty pairs, 乭人 the dictionary's and so no word of a run
    let pairs = chars.iter().flat_map(|a| chars.iter().map(move |b| (a, b))).filter(|(a, b)| a != b);
    let mut words = Vec::new();
    for ((first, a), (second, b)) in pairs {
        d.pick(first, a);
        d.pick(second, b);
        d.act(Action::Reset);
        words.push(format!("{a}{b}"));
    }
    let last_first: Vec<String> = words.into_iter().rev().filter(|w| w != "乭人").collect();
    let shown: Vec<String> = typist.habits.typed_apart(2).iter().map(|t| lossy(t)).collect();
    assert_eq!(shown, last_first);
}

// @Uat("TBL-107")
#[test]
fn the_users_own_then_the_dictionarys_then_those_typed_apart_the_last_of_the_same_count_first() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    for (second, strokes) in [("乭", "hh"), ("乵", "pn")] {
        d.pick("ps", "人");
        d.pick(strokes, second);
        d.act(Action::Reset);
    }
    d.own("人亵", 9.0);
    assert_eq!(d.listed("p'")[..6], ["人亵", "乵交", "乵亵", "乵亁", "人乵", "人乭"]);
    let why = |d: &mut Drawing, text: &str| {
        let at = d.all().iter().position(|t| t == text).unwrap_or_else(|| panic!("{text}"));
        reason(d.session.why(at as i32).as_ref())
    };
    assert_eq!(why(&mut d, "人乵"), Reason::Strokes);
    assert_eq!(why(&mut d, "人亵"), Reason::Mine);
    assert_eq!(why(&mut d, "乵交"), Reason::Dictionary);
    // one picked here says how often
    d.act(Action::Reset);
    d.pick("p'", "人亵");
    d.act(Action::Reset);
    d.keys("p'");
    assert_eq!(why(&mut d, "人亵"), Reason::Used);
}

#[test]
fn a_word_with_a_character_past_the_bmp_is_matched_a_character_a_part() {
    // 𬌗 (牙合, U+2C317) is one of the 196 of the 8 105 past the BMP
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, |p| {
        let orders: Vec<_> = ORDERS.iter().copied().chain([("hzs", "𬌗")]).collect();
        let strokes = strokes(&orders, char_score(p.data, p.index));
        p.strokes = Some((Rc::new(StrokeIndex::new(strokes)), Rc::new(StrokeWords::of(strokes, p.data, p.index))));
        p.added_texts = Box::new(|| vec![u16s("交𬌗")]);
    });
    d.own("人𬌗", 5.0);
    assert_eq!(d.listed("ps'hz")[0], "人𬌗");
    assert_eq!(d.listed("sz'h")[0], "交𬌗", "added by hand");
    assert!(!d.listed("ps'hz'p").contains(&"人𬌗".into()), "no third part");
    // typed, whole or a character at a time
    d.act(Action::Reset);
    d.pick("hzs", "𬌗");
    d.pick("ps", "人");
    assert!(d.listed("h'p").contains(&"𬌗人".into()));
}

#[test]
fn a_word_pinned_under_a_split_stays_listed_while_its_characters_start_so() {
    // 交人 pinned of a table that gave 交 another order
    agree([("乵人", true), ("交人", false)].map(|(text, listed)| {
        let typist = Typist::new();
        typist.habits.pin(&code("p'"), &u16s(text), &[], true);
        let first = Drawing::new(&typist).listed("p'")[0].clone();
        (text, first == text, listed)
    }));
}

#[test]
fn blocking_a_pinned_character_unpins_it() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    assert_eq!(d.listed("p"), ["乵", "人"]);
    assert_eq!(texts(&d.act(Action::Pin(1)).candidates), ["人", "乵"]);
    assert_eq!(texts(&d.act(Action::Block(0)).candidates), ["乵"]);
    assert_eq!(typist.habits.pinned(&code("p")), None);
}

#[test]
fn a_word_blocked_in_pinyin_is_not_listed_under_a_split() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.session.user.as_mut().expect("a user").model.block(&entry("乵交"));
    assert_eq!(d.listed("p'"), ["乵亵", "乵亁", "乵", "人"]);
}

#[test]
fn a_space_takes_the_first_prediction_after_a_moment_and_once() {
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, |p| {
        p.prediction = true;
        p.options.space_picks_prediction = true;
    });
    let picked = d.pick("pn", "乵");
    assert_eq!((picked.space_picks, picked.space_picks_in), (0, 300));
    d.clock.uptime.set(100);
    assert_eq!(d.act(Action::Shown(Text::new())).space_picks_in, 200);
    let early = d.keys(" ");
    assert_eq!((early.commit.len(), early.handled), (0, false));
    d.pick("pn", "乵");
    d.clock.uptime.set(1000);
    assert!(d.session.reads(b' ' as u16));
    let taken = d.keys(" ");
    assert_eq!(taken.commit, picked.candidates[0]);
    assert!(taken.predicting && !d.session.reads(b' ' as u16));
}

#[test]
fn a_word_typed_split_the_dictionary_lacks_is_the_users_at_its_first_commit_picked_whole_or_part_by_part() {
    // (why, the parts picked: [keys, text] each, the user's word after)
    type Picks = &'static [(&'static str, &'static str)];
    let rows: [(&str, Picks, bool); 4] = [
        ("whole", &[("ps'hh", "人乭")], true),
        ("a part at a time", &[("ps'hh", "人"), ("", "乭")], true),
        ("the dictionary's", &[("hh'ps", "乭人")], false),
        ("typed a character at a time", &[("ps", "人"), ("hh", "乭")], false),
    ];
    agree(rows.map(|(why, picks, mine)| {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        for (keys, text) in picks {
            u16s(keys).into_iter().for_each(|c| _ = d.act(Action::key(c)));
            let at = d.all().iter().position(|c| c == text).unwrap_or_else(|| panic!("{text}"));
            d.act(Action::Pick(at as i32));
        }
        let text: String = picks.iter().map(|p| p.1).collect();
        (why, typist.habits.mine_order(&u16s(&text)) >= 0, mine)
    }));
}

// @Uat("TBL-106")
#[test]
fn characters_typed_one_at_a_time_are_recalled_split_at_once_and_are_no_word_of_the_users_till_picked_so() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    assert_ne!(d.listed("p's")[0], "人交");
    d.act(Action::Reset);
    // the very 分词 after them has them already, whatever strokes they were typed by
    d.pick("ps", "人");
    d.pick("szh", "交");
    let listed = d.listed("p's");
    assert_eq!(listed[..2], ["乵交", "人交"], "never picked: after the dictionary's");
    assert_eq!((typist.habits.mine_order(&u16s("人交")), typist.habits.buried(&u16s("人交"))), (-1, false));
    let at = d.all().iter().position(|t| t == "人交").unwrap() as i32;
    assert!(d.session.offers(at).has(Offer::Forget));
    d.act(Action::Pick(at));
    assert!(typist.habits.mine_order(&u16s("人交")) >= 0);
    assert_eq!(d.listed("p's")[0], "人交", "picked: the user's own");
}

#[test]
fn recalled_words_never_picked_come_after_the_dictionarys_the_last_typed_first() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    let dictionary: Vec<String> = d.listed("p'").into_iter().filter(|t| t.chars().count() == 2).collect();
    assert_eq!(dictionary, ["乵交", "乵亵", "乵亁"]);
    for (second, strokes) in [("乭", "hh"), ("交", "szh"), ("亵", "nz")] {
        d.act(Action::Reset);
        d.pick("ps", "人");
        d.pick(strokes, second);
    }
    assert_eq!(d.listed("p'")[..6], ["乵交", "乵亵", "乵亁", "人亵", "人交", "人乭"]);
}

#[test]
fn a_recalled_word_forgotten_is_recalled_again_once_typed_again_and_the_users_once_picked() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    let typed = |d: &mut Drawing| {
        d.act(Action::Reset);
        d.pick("ps", "人");
        d.pick("szh", "交");
        d.act(Action::Reset);
    };
    let recalled = || typist.habits.typed_apart(2).contains(&u16s("人交"));
    typed(&mut d);
    assert!(recalled());
    d.keys("p's");
    let at = d.all().iter().position(|t| t == "人交").unwrap() as i32;
    d.act(Action::Forget(at));
    assert!(!recalled() && !typist.habits.buried(&u16s("人交")));
    typed(&mut d);
    assert!(recalled());
    d.pick("p's", "人交");
    assert!(typist.habits.mine_order(&u16s("人交")) >= 0);
    // now the user's, deleted: no longer learned from being typed
    d.act(Action::Reset);
    d.keys("p's");
    let at = d.all().iter().position(|t| t == "人交").unwrap() as i32;
    d.act(Action::Forget(at));
    typed(&mut d);
    assert!(!recalled() && typist.habits.buried(&u16s("人交")));
}

#[test]
fn characters_typed_one_at_a_time_and_taken_back_or_where_nothing_is_learned_are_not_recalled() {
    type Typing = fn(&Typist, &mut Drawing);
    let typed = |d: &mut Drawing| {
        d.pick("ps", "人");
        d.pick("szh", "交");
    };
    let rows: [(&str, Typing, bool); 6] = [
        ("a full stop after", |_, d| _ = d.act(Action::key(StrokeKeys::SPLIT)), true),
        ("another field after", |_, d| _ = d.act(Action::Context(Context::of(Vec::new()))), true),
        ("a field that learns nothing after", |_, d| d.session.set_learning(false), true),
        ("the last deleted", |_, d| _ = d.act(Action::Backspace), false),
        (
            "deleted after the full stop",
            |_, d| {
                d.act(Action::key(StrokeKeys::SPLIT));
                (0..3).for_each(|_| _ = d.act(Action::Backspace));
            },
            false,
        ),
        (
            "a word deleted before",
            |t, d| {
                t.habits.delete(&u16s("人交"));
                d.act(Action::key(StrokeKeys::SPLIT));
            },
            false,
        ),
    ];
    agree(rows.map(|(why, after, recalled)| {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        typed(&mut d);
        after(&typist, &mut d);
        d.act(Action::Reset);
        (why, typist.habits.typed_apart(2).contains(&u16s("人交")), recalled)
    }));
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.session.set_learning(false);
    typed(&mut d);
    d.session.set_learning(true);
    d.act(Action::Reset);
    assert!(typist.habits.typed_whole(2).is_empty());
}

#[test]
fn a_new_word_of_each_parts_whole_character_is_second_ahead_of_the_rest_of_the_dictionarys() {
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, |p| {
        let m = &typist.model;
        let orders =
            [("pnh", "乵"), ("ps", "人"), ("szh", "交"), ("nzhh", "亵"), ("nzhs", "亁"), ("hh", "乭"), ("nzh", "丶")];
        let strokes = strokes(&orders, char_score(m.data, m.index));
        p.strokes = Some((Rc::new(StrokeIndex::new(strokes)), Rc::new(StrokeWords::of(strokes, m.data, m.index))));
    });
    // 乵 is just pnh, 丶 just nzh; the dictionary's 乵亵 乵亁 start so
    assert_eq!(d.listed("pnh'nzh")[..3], ["乵亵", "乵丶", "乵亁"]);
    // a part of fewer strokes is likelier the start of a character than all of one: composed as before, after
    assert_eq!(d.listed("pnh'n")[..3], ["乵亵", "乵亁", "乵丶"]);
}

#[test]
fn a_split_word_made_the_users_is_not_once_its_commit_is_deleted() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.pick("ps'hh", "人乭");
    assert!(typist.habits.mine_order(&u16s("人乭")) >= 0);
    d.act(Action::Backspace);
    d.act(Action::Backspace);
    d.act(Action::Reset);
    assert_eq!(typist.habits.mine_order(&u16s("人乭")), -1);
}

#[test]
fn a_demoted_character_goes_to_the_second_page_till_its_converted_form_is_pinned() {
    // shown 乵, learned as 丨
    let simplified = |p: &mut StrokeParts| {
        p.options.page_size = 1;
        p.simplify = Box::new(|t| u16s(&lossy(t).replace('乵', "丨")));
    };
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, simplified);
    assert_eq!(d.listed("p"), ["乵", "人"]);
    let offers = |d: &mut Drawing, i| [Offer::Demote, Offer::Undemote].map(|o| d.session.offers(i).has(o));
    // of the first page alone: one past it is already there
    assert_eq!([offers(&mut d, 0), offers(&mut d, 1)], [[true, false], [false, false]]);
    d.act(Action::Demote { index: 0, on: true });
    assert_eq!(d.all(), ["人", "乵"]);
    assert_eq!(offers(&mut d, 1), [false, true]);
    d.act(Action::Pin(1));
    assert_eq!((d.all(), offers(&mut d, 0)), (vec!["乵".into(), "人".into()], [false, false]));
    d.act(Action::Unpin(0));
    assert_eq!(d.all(), ["乵", "人"]);
    d.act(Action::Pin(0));
    // pinned in its traditional form, demoted while the simplified one was shown: the pin holds
    typist.habits.demote(&code("p"), &u16s("丨"), &[], true);
    assert_eq!(d.listed("p"), ["乵", "人"]);
}

#[test]
fn a_character_the_table_has_matches_no_strokes_and_one_it_has_not_none() {
    let s = strokes(ORDERS, Box::new(|_| 0.0));
    let matches = |c: char, whole| s.matches(c as i32, &[], StrokeKeys::WILDCARD, whole);
    assert_eq!([matches('人', false), matches('人', true), matches('猫', false)], [true, false, false]);
}
