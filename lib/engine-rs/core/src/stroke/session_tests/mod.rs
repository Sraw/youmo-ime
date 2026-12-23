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

type Change = fn(&mut Drawing);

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
            emoji: Box::new(|_| Vec::new()),
            symbols: Box::new(|_| Vec::new()),
            phrases: Box::new(|_| Vec::new()),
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

    // [text] of what [keys] list, or of what is listed now
    fn pick(&mut self, keys: &str, text: &str) -> Snapshot {
        if !keys.is_empty() {
            self.keys(keys);
        }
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
        ("".into(), "人丨".into(), vec!["交".into()])
    );
    assert_eq!(lossy(&d.pick("", "交").commit), "人交");
    assert_eq!((uses(&typist, "p's", "人"), uses(&typist, "p", "人")), (0, 0));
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
    // a third part: it fits the first two alone
    d.act(Action::Reset);
    let left = d.pick("ps'hz'p", "人𬌗");
    assert_eq!((lossy(&left.commit), lossy(&left.preedit)), ("".into(), "人𬌗丿".into()));
    // its last character is two code units
    assert_eq!(d.act(Action::Cursor(3)).cursor, 3);
    assert_eq!(d.act(Action::Cursor(4)).cursor, -1);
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
fn a_word_typed_split_the_dictionary_lacks_is_the_users_at_its_second_commit_picked_whole_or_part_by_part() {
    // (why, the parts picked: [keys, text] each, the user's word after two)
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
        let text: String = picks.iter().map(|p| p.1).collect();
        let after = [(); 2].map(|()| {
            picks.iter().for_each(|(keys, text)| _ = d.pick(keys, text));
            d.act(Action::Reset);
            typist.habits.mine_order(&u16s(&text)) >= 0
        });
        (why, after, [false, mine])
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
    assert_eq!(d.listed("p's")[0], "人交", "picked: put in whole");
    assert!(!mine(&typist, "人交"));
    d.act(Action::Pick(0));
    assert!(mine(&typist, "人交"), "picked twice");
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
    d.pick("p's", "人交");
    assert!(mine(&typist, "人交"));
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

fn mine(typist: &Typist, text: &str) -> bool {
    typist.habits.mine_order(&u16s(text)) >= 0
}

// the user's word, or a short one put in once, theirs the next time
fn counts(typist: &Typist, text: &str) -> bool {
    mine(typist, text) || typist.habits.pending_reading(&u16s(text)).is_some()
}

#[test]
fn a_word_typed_split_is_taken_back_with_the_commit_that_made_it() {
    // (why, the parts picked: [keys, text] each, the characters deleted, the user's word after): put in together
    // however it was picked
    type Picks = &'static [(&'static str, &'static str)];
    let (whole, parts): (Picks, Picks) = (&[("ps'hh", "人乭")], &[("ps'hh", "人"), ("", "乭")]);
    let rows = [
        ("whole, its last deleted", whole, 1, true),
        ("whole, both: its commit deleted", whole, 2, false),
        ("part by part, its last", parts, 1, true),
        ("part by part, both", parts, 2, false),
    ];
    agree(rows.map(|(why, picks, deleted, left)| {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        picks.iter().for_each(|(keys, text)| _ = d.pick(keys, text));
        (0..deleted).for_each(|_| _ = d.act(Action::Backspace));
        d.act(Action::Reset);
        (why, counts(&typist, "人乭"), left)
    }));
}

#[test]
fn a_first_part_picked_is_no_part_of_the_next_word_once_the_rest_is_deleted() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.pick("ps'hh", "人");
    d.act(Action::Backspace);
    let left = d.act(Action::Backspace);
    assert_eq!(lossy(&left.preedit), "丿丨'", "its pick is taken back");
    d.act(Action::Reset);
    d.pick("szh", "交");
    assert!(!counts(&typist, "人交"));
    // a stroke of it left: still the same word
    d.act(Action::Reset);
    d.pick("ps'hh", "人");
    d.act(Action::Backspace);
    d.pick("h", "乭");
    assert!(counts(&typist, "人乭"));
}

#[test]
fn a_word_typed_split_follows_the_word_before_its_first_part() {
    let rows = [("picked whole", &[("ps'hh", "人乭")][..]), ("a part at a time", &[("ps'hh", "人"), ("", "乭")])];
    agree(rows.map(|(why, picks)| {
        let typist = Typist::new();
        let mut d = Drawing::with(&typist, |p| p.prediction = true);
        d.pick("pn", "乵");
        picks.iter().for_each(|(keys, text)| _ = d.pick(keys, text));
        (why, (typist.pair("乵", "人乭"), typist.pair("人", "人乭")), (true, false))
    }));
}

#[test]
fn a_split_word_is_the_users_as_it_is_learned_simplified() {
    // 人交 learned as 人亁, which the user may have deleted: put in again it counts again, as in pinyin
    agree([("new", false), ("deleted", true)].map(|(why, deleted)| {
        let typist = Typist::new();
        if deleted {
            typist.habits.delete(&u16s("人亁"));
        }
        let mut d = Drawing::with(&typist, |p| {
            p.simplify = Box::new(|t| u16s(&lossy(t).replace('交', "亁")));
        });
        for (keys, text) in [("ps'szh", "人"), ("", "交")] {
            d.pick(keys, text);
        }
        (why, (counts(&typist, "人亁"), counts(&typist, "人交")), (true, false))
    }));
}

#[test]
fn a_long_word_deleted_is_not_learned_back_from_its_pieces() {
    for deleted in [false, true] {
        let typist = Typist::new();
        if deleted {
            typist.habits.delete(&u16s("人交乵亁交"));
        }
        let mut d = Drawing::new(&typist);
        for _ in 0..2 {
            d.keys("ps'szh'pn'nzh'szh");
            ["人", "交", "乵", "亁", "交"].iter().for_each(|t| _ = d.pick("", t));
        }
        assert_eq!(mine(&typist, "人交乵亁交"), !deleted);
    }
}

#[test]
fn a_key_ending_a_split_counts_only_what_was_shown_towards_a_short_word() {
    // (why, what is typed and picked, the first shown then, whether the word counts after the key)
    let rows: [(&str, &str, Option<&str>, &str, bool); 3] = [
        ("the whole word first", "ps'hh", None, "人乭", true),
        ("a part picked, the last shown", "ps'hh", Some("人"), "乭", true),
        ("the second part never shown", "ps'*h", None, "人", false),
    ];
    agree(rows.map(|(why, keys, picked, first, learned)| {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        match picked {
            Some(text) => _ = d.pick(keys, text),
            None => _ = d.keys(keys),
        }
        assert_eq!(d.all()[0], first, "{why}");
        let s = d.keys("a");
        assert!(s.preedit.is_empty() && s.commit.ends_with(&u16s("乭")), "{why}: {}", lossy(&s.commit));
        (why, counts(&typist, "人乭"), learned)
    }));
}

#[test]
fn the_rest_of_a_long_split_composed_unseen_as_a_key_ends_it_is_not_recalled() {
    // the first character leads the list: what goes in is a sentence further down it
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.keys(&["ps"; 12].join("'"));
    assert_eq!(d.all()[0], "人");
    assert_eq!(lossy(&d.keys("a").commit), "人".repeat(12));
    d.act(Action::Reset);
    assert!((2..=12).all(|n| typist.habits.typed_whole(n).is_empty()));
}

#[test]
fn the_users_own_word_in_a_sentence_put_in_unseen_as_a_key_ends_a_split_is_no_use_of_it() {
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, |p| p.added_texts = Box::new(|| vec![u16s("人人人乭")]));
    d.keys("ps'ps'ps'ps'hh");
    assert_eq!(d.all()[0], "人");
    assert_eq!(lossy(&d.keys("a").commit), "人人人人乭");
    assert_eq!(uses(&typist, "ps'ps'ps'hh", "人人人乭"), 0);
}

#[test]
fn a_word_added_by_hand_is_the_users_under_a_split_and_can_be_deleted_there() {
    let typist = Typist::new();
    let forgotten: Rc<RefCell<Vec<String>>> = Rc::default();
    let to = forgotten.clone();
    let mut d = Drawing::with(&typist, |p| {
        p.added_texts = Box::new(|| vec![u16s("人交")]);
        p.forgotten = Box::new(move |t| to.borrow_mut().push(lossy(t)));
    });
    assert_eq!(d.listed("p's")[0], "人交");
    assert_eq!(reason(d.session.why(0).as_ref()), Reason::Mine);
    assert!(d.session.offers(0).has(Offer::Forget));
    d.act(Action::Forget(0));
    assert_eq!(*forgotten.borrow(), ["人交"]);
}

#[test]
fn a_parts_whole_character_held_gives_its_place_in_a_new_word_to_the_next() {
    // 丶 and 丷 are both just nzh here, the dictionary's 乵亵 乵亁 start so
    agree([("none held", "", "乵丶"), ("丶 held", "丶", "乵丷")].map(|(why, held, second)| {
        let typist = Typist::new();
        let mut d = Drawing::with(&typist, |p| {
            let orders = [("pnh", "乵"), ("nzhh", "亵"), ("nzhs", "亁"), ("nzh", "丶"), ("nzh", "丷")];
            let strokes = strokes(&orders, Box::new(|c| if lossy(c) == "丶" { 0.0 } else { -1.0 }));
            p.strokes = Some((Rc::new(StrokeIndex::new(strokes)), Rc::new(StrokeWords::of(strokes, p.data, p.index))));
            p.held = Box::new(move |t| lossy(t) == held);
        });
        (why, d.listed("pnh'nzh")[1].clone(), second.to_string())
    }));
}

// @Uat("TBL-87")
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

// @Uat("TBL-121")
#[test]
fn the_first_parts_words_go_before_their_characters_and_leave_the_rest_typed() {
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, |p| p.prediction = true);
    let listed = d.listed("p'n's");
    let at = |text: &str| listed.iter().position(|t| t == text).unwrap_or_else(|| panic!("{text} in {listed:?}"));
    assert!(at("乵亵") < at("乵") && at("乵亁") < at("乵") && at("乵亵交") > at("乵"), "{listed:?}");
    d.act(Action::Reset);
    let left = d.pick("p'n's", "乵亵");
    assert_eq!(
        (lossy(&left.commit), lossy(&left.preedit), texts(&left.candidates)),
        ("".into(), "乵亵丨".into(), vec!["交".into()])
    );
    // with no stroke left after it a pick is its strokes again
    assert_eq!(lossy(&d.act(Action::Backspace).preedit), "丿'丶'");
    // picked in pieces the whole is the user's, as one of characters is
    d.act(Action::Reset);
    d.pick("p'n's", "乵亵");
    assert_eq!(lossy(&d.pick("", "交").commit), "乵亵交");
    assert!(counts(&typist, "乵亵交"));
    assert_eq!(uses(&typist, "p'n's", "乵亵"), 0, "not learned under strokes that are not its own");
    assert_eq!(d.listed("p'n's")[0], "乵亵交");
}

#[test]
fn a_first_parts_word_is_the_users_too_and_none_blocked_or_forgotten() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.own("人亵", 5.0);
    d.session.user.as_mut().expect("a user").model.block(&entry("乵亵"));
    let listed = d.listed("p'n's");
    assert!(listed.contains(&"人亵".into()) && !listed.contains(&"乵亵".into()), "{listed:?}");
    // the long press: whose it is, and no place to pin under strokes that are not its own
    let at =
        |d: &mut Drawing, text: &str| d.all().iter().position(|t| t == text).unwrap_or_else(|| panic!("{text}")) as i32;
    let i = at(&mut d, "人亵");
    assert_eq!(reason(d.session.why(i).as_ref()), Reason::Mine);
    assert!(!d.session.offers(i).has(Offer::Pin));
    let i = at(&mut d, "乵亁");
    assert_eq!(reason(d.session.why(i).as_ref()), Reason::Dictionary);
    // blocked while typed: gone at the same key
    d.session.user.as_mut().expect("a user").model.block(&entry("乵亁"));
    d.session.reread();
    assert!(!d.all().contains(&"乵亁".into()));
}

// @Uat("TBL-130")
#[test]
fn a_piece_gone_back_to_and_blocked_or_deleted_leads_its_list_no_more() {
    for (offer, act) in [(Offer::Block, Action::Block(0)), (Offer::Forget, Action::Forget(0))] {
        let typist = Typist::new();
        let mut d = Drawing::with(&typist, |p| p.block = Some(Box::new(|m, e| _ = m.block(e))));
        if offer == Offer::Forget {
            for _ in 0..2 {
                d.pick("ps'nz", "人");
                d.pick("", "亵");
                d.act(Action::Reset);
            }
        }
        let picked = if offer == Offer::Forget { "人亵" } else { "乵亵" };
        d.pick("p'n's", picked);
        d.act(Action::Cursor(1));
        assert_eq!(d.all()[0], picked);
        assert!(d.session.offers(0).has(offer), "{offer:?}");
        d.act(act);
        for left in [false, true] {
            if left {
                d.act(Action::Step(1));
                d.act(Action::Step(-1));
            }
            let listed = d.all();
            // one forgotten may still be a sentence of its characters
            let at = listed.iter().position(|t| t == picked);
            assert!(at != Some(0) && (at.is_none() || offer == Offer::Forget), "{offer:?}, {left}: {listed:?}");
        }
        // picked again from there it is the user's pick again
        if offer == Offer::Forget {
            let at = d.all().iter().position(|t| t == picked).expect("still a sentence of its characters");
            d.act(Action::Select(at as i32));
            d.act(Action::Cursor(1));
            assert_eq!(d.all()[0], picked, "{offer:?}");
        }
    }
}

// @Uat("TBL-130")
#[test]
fn a_text_blocked_leads_the_list_of_no_piece_that_has_it() {
    let mut wrong = Vec::new();
    // 乵亵乵亵 and a stroke: the cursor put after a character of each piece, or after the stroke
    for (from, blocked) in [("the first", 1), ("the second", 3)] {
        let typist = Typist::new();
        let mut d = Drawing::with(&typist, |p| p.block = Some(Box::new(|m, e| _ = m.block(e))));
        d.pick("p'n'p'n's", "乵亵");
        d.pick("", "乵亵");
        d.act(Action::Cursor(blocked));
        assert_eq!(d.all()[0], "乵亵", "{from}");
        d.act(Action::Block(0));
        for (piece, at) in [("the first", 1), ("the second", 3)] {
            d.act(Action::Cursor(at));
            let listed = d.all();
            if listed.contains(&"乵亵".into()) {
                wrong.push(format!("blocked from {from}, {piece}: {listed:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// @Uat("TBL-130")
#[test]
fn a_character_blocked_or_forgotten_leads_still_where_other_strokes_picked_it() {
    let mut wrong = Vec::new();
    for act in [Action::Block(0), Action::Forget(0)] {
        // 人, second to 乵 under either, picked by 丿 and then by [second]
        for (second, leads) in [("p*", true), ("p", false)] {
            let typist = Typist::new();
            // used under 丿, or there is nothing to forget, and second to 乵 there all the same
            Drawing::new(&typist).pick("p", "人");
            typist.habits.pin(&code("p"), &u16s("乵"), &[], true);
            let mut d = Drawing::new(&typist);
            d.pick(&format!("p'{second}'n"), "人");
            d.pick("", "人");
            d.act(Action::Cursor(1));
            assert_eq!(d.all()[0], "人");
            d.act(act.clone());
            let at_first = d.all();
            d.act(Action::Cursor(2));
            let at_second = d.all();
            if at_first[0] == "人" || (at_second[0] == "人") != leads {
                wrong.push(format!("{act:?}, then by {second}: {at_first:?}, {at_second:?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

// @Uat("TBL-122")
#[test]
fn five_parts_and_more_make_a_sentence_first_where_enough_strokes_tell() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    assert_eq!(d.listed("pn'szh'pn'nzh'szh")[0], "乵交乵亁交");
    assert_eq!(d.listed("pn'szh'pn'nzh'szh'pn'szh'pn'nzh'szh'pn'szh")[0], "乵交乵亁交乵交乵亁交乵交", "twelve");
    // a stroke each: the words first, then a sentence, the first characters and the other sentences
    let listed = d.listed("p's'p'n's");
    assert_eq!(listed[..4], ["乵交", "乵交乵亁交", "乵", "人"]);
    assert_eq!(listed[4].chars().count(), 5);
}

// @Uat("TBL-123")
#[test]
fn a_sentence_of_five_characters_is_the_users_only_as_picked_in_pieces() {
    const FIVE: &str = "pn'szh'pn'nzh'szh";
    type Act = fn(&mut Drawing);
    // (why, what is done, the user's words after, those that are not)
    let rows: [(&str, Act, &[&str], &[&str]); 8] = [
        ("whole", |d| _ = d.pick(FIVE, "乵交乵亁交"), &[], &["乵交乵亁交"]),
        ("whole, by a key after it", |d| _ = d.keys(&format!("{FIVE}a")), &[], &["乵交乵亁交"]),
        (
            "two pieces",
            |d| {
                d.pick(FIVE, "乵交");
                d.pick("", "乵亁交");
            },
            &["乵交乵亁交"],
            &["乵亁交"],
        ),
        (
            "two pieces, a key puts in the rest",
            |d| {
                d.pick("ps'szh'pn'nzh'szh", "人");
                d.pick("", "交");
                d.keys("a");
            },
            &[],
            &["人交乵亁交", "乵亁交", "人交"],
        ),
        (
            "five pieces, a key puts in the rest",
            |d| {
                d.keys("ps'szh'pn'nzh'szh'pn'nz");
                ["人", "交", "乵", "亁", "交"].iter().for_each(|t| _ = d.pick("", t));
                d.keys("a");
            },
            &["人交乵亁交"],
            &["人交乵亁交乵亵", "乵亵", "人交"],
        ),
        (
            "one piece, a key puts in the rest",
            |d| {
                d.pick(FIVE, "乵交");
                d.keys("a");
            },
            &[],
            &["乵交乵亁交", "乵亁交"],
        ),
        (
            "two pieces, five more made at once",
            |d| {
                d.pick(&format!("ps'szh'{FIVE}"), "人");
                d.pick("", "交");
                d.pick("", "乵交乵亁交");
            },
            &[],
            &["人交乵交乵亁交", "乵交乵亁交", "人交"],
        ),
        ("three at once", |d| _ = d.pick("pn'nzh'szh", "乵亁交"), &["乵亁交"], &[]),
    ];
    agree(rows.map(|(why, act, yes, no)| {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        act(&mut d);
        assert_eq!(d.act(Action::key(b'a' as u16)).preedit.len(), 0, "{why}");
        let long =
            (5..=12).all(|n| typist.habits.typed_whole(n).is_empty()) || yes.iter().any(|t| t.chars().count() > 4);
        (
            why,
            (yes.iter().all(|t| counts(&typist, t)), no.iter().any(|t| counts(&typist, t)), long),
            (true, false, true),
        )
    }));
    // one the user has whole is a piece like any other, last or gone back to
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.own("乵交乵亁交", 40.0);
    d.pick(&format!("ps'{FIVE}"), "人");
    d.pick("", "乵交乵亁交");
    assert!(counts(&typist, "人乵交乵亁交"));
    // under its own strokes it is remembered
    let typist = Typist::new();
    Drawing::new(&typist).pick(FIVE, "乵交乵亁交");
    assert_eq!(uses(&typist, FIVE, "乵交乵亁交"), 1);
}

#[test]
fn the_word_of_the_pieces_stays_where_a_key_put_the_rest_in_and_all_is_deleted() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.keys("ps'szh'pn'nzh'szh'pn");
    ["人", "交", "乵", "亁", "交"].iter().for_each(|t| _ = d.pick("", t));
    let put = d.act(Action::key(b'a' as u16));
    assert_eq!(lossy(&put.commit), "人交乵亁交乵");
    assert!(mine(&typist, "人交乵亁交"));
    // the host tells the text after each key
    let told = |text: &str| Action::Context(Context { host: true, said: true, ..Context::of(u16s(text)) });
    d.act(told("人交乵亁交乵a"));
    for left in ["人交乵亁交乵", "人交乵亁交", "人交乵亁", "人交乵", "人交", "人", ""] {
        d.act(Action::Backspace);
        d.act(told(left));
    }
    // what was deleted is settled at the next key
    d.keys("h");
    assert!(mine(&typist, "人交乵亁交"));
}

// @Uat("TBL-124")
#[test]
fn a_key_after_the_first_parts_words_puts_in_what_reads_all_the_parts_unlearned() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    let listed = d.listed("p's'p'n's");
    let whole = listed.iter().find(|t| t.chars().count() == 5).expect("a sentence").clone();
    assert_eq!(listed[0], "乵交");
    assert_eq!(lossy(&d.keys("a").commit), whole);
    assert_eq!(uses(&typist, "p's'p'n's", &whole), 0);
    assert!((2..=12).all(|n| typist.habits.typed_whole(n).is_empty()) && !counts(&typist, &whole));
    // nothing reads the third part: what is before it goes in, the rest dropped
    d.act(Action::Reset);
    d.keys("ps'szh'zz'hh");
    assert_eq!(lossy(&d.keys("a").commit), "人交");
}

// @Uat("TBL-122")
#[test]
fn a_sentence_first_stays_first_while_the_next_part_is_typed() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.keys("pn'szh'pn'nzh'");
    for (stroke, parts) in [("p", 5), ("n", 5), ("'", 5), ("s", 6), ("z", 6), ("h", 6)] {
        d.keys(stroke);
        assert_eq!(d.all()[0].chars().count(), parts, "{stroke} {:?}", d.all());
    }
}

#[test]
fn a_block_a_new_word_a_count_and_a_first_word_picked_between_two_keys_are_read_at_the_next() {
    let changes: [(&str, Change); 4] = [
        ("blocked by a long press", |d| {
            let at = d.all().iter().position(|t| t == "乵亁").expect("乵亁") as i32;
            d.act(Action::Block(at));
            assert!(!d.all().contains(&"乵亁".into()));
        }),
        ("a word made the user's", |d| d.own("人亁", 40.0)),
        ("a count alone changed", |d| d.own("乵亁", 900.0)),
        ("a first word picked", |d| _ = d.pick("'n", "乵亵")),
    ];
    for (why, change) in changes {
        let typist = Typist::new();
        let mut d = Drawing::with(&typist, |p| {
            p.scored_by_user = true;
            p.block = Some(Box::new(|m, e| _ = m.block(e)));
        });
        d.own("乵亵", 3.0);
        d.own("乵亁", 1.0);
        d.keys("p'nz");
        change(&mut d);
        for keys in ["'s", "z"] {
            d.keys(keys);
            let kept = d.all();
            d.session.reread();
            assert_eq!(d.all(), kept, "{why}, {keys}");
        }
    }
}

#[test]
fn a_split_just_pressed_lists_what_the_parts_before_it_are() {
    let typist = Typist::new();
    let mut d = Drawing::with(&typist, |p| p.prediction = true);
    assert_eq!(d.listed("pn'szh'")[0], "乵交");
    d.act(Action::Reset);
    let put = d.pick("pn'szh'", "乵交");
    assert_eq!((lossy(&put.commit), put.preedit.len(), put.predicting), ("乵交".into(), 0, true));
    // a sentence, nothing of its own typed after it
    assert_eq!(d.listed("pn'szh'pn'nzh'szh'")[0], "乵交乵亁交");
    d.act(Action::Reset);
    let put = d.keys("pn'szh'pn'nzh'szh',");
    assert_eq!((lossy(&put.commit), put.handled), ("乵交乵亁交".into(), false));
}

// @Uat("TBL-129")
#[test]
fn what_was_first_stays_so_as_a_split_is_pressed_before_the_users_longer_words() {
    type Teach = fn(&mut Drawing, &Typist);
    // (whose 乵交人 is, the words added by hand, what else teaches it, whether it goes before what was first)
    let rows: [(&str, &'static [&str], Teach, bool); 4] = [
        ("typed once", &[], |d, _| _ = d.pick("pn'szh'ps", "乵交人"), false),
        ("the user's", &[], |d, _| d.own("乵交人", 9.0), false),
        ("added by hand", &["乵交人"], |_, _| {}, false),
        ("pinned here", &[], |_, t| t.habits.pin(&code("pn'szh'"), &u16s("乵交人"), &[], true), true),
    ];
    for (why, added, teach, before) in rows {
        let typist = Typist::new();
        let mut d =
            Drawing::with(&typist, |p| p.added_texts = Box::new(move || added.iter().map(|t| u16s(t)).collect()));
        teach(&mut d, &typist);
        let was = d.listed("pn'szh")[0].clone();
        assert_eq!(was, "乵交", "{why}");
        let listed = d.listed("pn'szh'");
        let at = |t: &str| listed.iter().position(|l| l == t);
        assert_eq!((at("乵交"), at("乵交人") < at("乵交")), (Some(before as usize), before), "{why}: {listed:?}");
        assert!(at("乵交人").is_some(), "{why}: {listed:?}");
        if !before {
            assert_eq!(lossy(&d.keys(",").commit), "乵交", "{why}");
        }
    }
}

// @Uat("TBL-124")
#[test]
fn a_key_after_a_split_puts_in_the_sentence_not_an_emoji_before_it() {
    let sentence = "乵亁交";
    type End = fn(&mut Drawing) -> Snapshot;
    let ends: [(&str, End); 3] = [
        ("a comma", |d| d.keys(",")),
        ("0", |d| d.keys("0")),
        ("a panel's symbol", |d| {
            d.session.unseen(true);
            let s = d.act(Action::Pick(0));
            d.session.unseen(false);
            s
        }),
    ];
    // the emoji of the sentence itself, or of a word listed after it
    for ((why, end), named) in ends.iter().flat_map(|e| [sentence, "人亵交"].map(|n| (e, n))) {
        let typist = Typist::new();
        typist.habits.run_typed(u16s("人亵交"), None);
        let mut d = Drawing::with(&typist, |p| {
            p.emoji = Box::new(move |w| if w == named { vec!["☀️".into()] } else { Vec::new() });
        });
        let listed = d.listed("p'n's");
        let at = |t: &str| listed.iter().position(|l| l == t).unwrap_or_else(|| panic!("{t} in {listed:?}"));
        assert!(at("☀️") < at(sentence), "{listed:?}");
        let put = end(&mut d);
        assert_eq!((lossy(&put.commit).as_str(), put.preedit.len()), (sentence, 0), "{why}, {named}");
    }
}

#[test]
fn a_wildcard_stands_for_a_stroke_in_words_and_sentences_of_the_parts() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    let listed = d.listed("p*'*z's");
    assert!(listed.contains(&"乵亵".into()) && listed.contains(&"乵亵交".into()), "{listed:?}");
    assert_eq!(d.listed("p*'s*h'p*'n*h'*zh")[0], "乵交乵亁交");
}

#[test]
fn a_pattern_edited_anywhere_and_picked_of_lists_what_it_does_read_anew() {
    for asides in [false, true] {
        let (typist, another) = (Typist::new(), Typist::new());
        // an emoji and a date of more than a character, as a word is
        let of = |typist| {
            Drawing::with(typist, |p| {
                p.emoji = Box::new(move |w| if asides && w == "乵交" { vec!["☀️".into()] } else { Vec::new() });
                p.phrases = Box::new(move |w| if asides && w == "乵交" { vec!["9月1日".into()] } else { Vec::new() });
            })
        };
        let (mut d, mut anew) = (of(&typist), of(&another));
        [&mut d, &mut anew].into_iter().for_each(|d| d.own("人亵", 2.0));
        // < Backspace, - and + the cursor back and on, ! the last listed picked: a first part's
        for keys in [
            "pn'szh'n<<'hh'p<ps'n",
            "p's<<n'*'h'p",
            "ps'n<<<'nz'pn'<<h",
            "pn'szh'nz'hh----<h--s'+<",
            "ps'nz'pn'sz!-----<p!++<'n",
            "pn'szh'nz'hh'ps!!n<<<<h",
        ] {
            [&mut d, &mut anew].into_iter().for_each(|d| _ = d.act(Action::Reset));
            for (at, key) in keys.chars().enumerate() {
                let action = match key {
                    '<' => Action::Backspace,
                    '-' => Action::Step(-1),
                    '+' => Action::Step(1),
                    '!' => Action::Pick(d.all().len() as i32 - 1),
                    _ => Action::key(key as u16),
                };
                [&mut d, &mut anew].into_iter().for_each(|d| _ = d.act(action.clone()));
                anew.session.reread();
                assert_eq!(d.all(), anew.all(), "{at} of {keys}, asides {asides}");
            }
        }
    }
}

// @Uat("TBL-125")
#[test]
fn the_strokes_are_edited_where_the_cursor_was_put() {
    // (why, typed, what is done, the row and the cursor then: -1 its end)
    let split = Action::key(StrokeKeys::SPLIT);
    let rows: [(&str, &str, &[Action], &str, i32); 14] = [
        ("put after the first", "pn'szh", &[Action::Cursor(1)], "丿丶'丨乛一", 1),
        ("past the end", "pn", &[Action::Cursor(1), Action::Cursor(9)], "丿丶", -1),
        ("a stroke", "pn'szh", &[Action::Cursor(1), Action::key(b'h' as u16)], "丿一丶'丨乛一", 2),
        ("通配", "pn", &[Action::Cursor(1), Action::key(StrokeKeys::ANY)], "丿＊丶", 2),
        ("分词", "pnszh", &[Action::Cursor(2), split.clone()], "丿丶'丨乛一", 3),
        ("分词 before another", "pn'szh", &[Action::Cursor(2), split.clone()], "丿丶'丨乛一", 2),
        ("分词 after another", "pn'szh", &[Action::Cursor(3), split.clone()], "丿丶'丨乛一", 3),
        ("分词 first", "pn", &[Action::Cursor(0), split], "丿丶", 0),
        ("⌫", "pn'szh", &[Action::Cursor(1), Action::Backspace], "丶'丨乛一", 0),
        ("⌫ of a 分词", "pn'szh", &[Action::Cursor(3), Action::Backspace], "丿丶丨乛一", 2),
        ("⌫ at the start", "pn", &[Action::Cursor(0), Action::Backspace], "丿丶", 0),
        ("⌫ of all between two 分词", "p'n's", &[Action::Cursor(3), Action::Backspace], "丿'丨", 2),
        ("⌫ of all before the first", "p'n", &[Action::Cursor(1), Action::Backspace], "丶", 0),
        (
            "a step left, the start, a step right",
            "pn",
            &[Action::Step(-1), Action::Step(i32::MIN), Action::Step(1)],
            "丿丶",
            1,
        ),
    ];
    agree(rows.map(|(why, keys, acts, row, cursor)| {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        d.keys(keys);
        let s = acts.iter().map(|a| d.act(a.clone())).last().unwrap();
        assert!(s.handled, "{why}");
        (why, (lossy(&s.preedit), s.cursor), (row.to_string(), cursor))
    }));
}

#[test]
fn strokes_put_right_in_the_middle_list_what_they_do_typed_so() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    let right = d.listed("pn'szh");
    d.act(Action::Reset);
    d.keys("ph'szh");
    d.act(Action::Cursor(2));
    d.act(Action::Backspace);
    d.keys("n");
    assert_eq!(d.all(), right);
    // a pick takes all of it, wherever the cursor is, and what is typed next starts anew
    assert_eq!(lossy(&d.pick("", "乵交").commit), "乵交");
    assert_eq!((uses(&typist, "pn'szh", "乵交"), lossy(&d.keys("pn").preedit)), (1, "丿丶".into()));
    d.act(Action::Cursor(1));
    assert_eq!(d.act(Action::Reset).preedit.len(), 0);
    assert_eq!(d.keys("sz").cursor, -1);
}

// 乵 and 亵 picked of p'n's
fn two_picked(typist: &Typist) -> Drawing {
    let mut d = Drawing::new(typist);
    d.pick("p'n's", "乵");
    d.pick("", "亵");
    d
}

// @Uat("TBL-126")
#[test]
fn a_pick_is_gone_back_to_and_backspace_takes_it_back() {
    // (why, what is done to 乵亵丨, the row and the cursor then, the picks held and the one gone back to)
    let key = |c: u8| Action::key(c as u16);
    type Row<'a> = (&'static str, &'a [Action], &'a str, i32, usize, Option<usize>);
    let rows: [Row; 17] = [
        ("tapped", &[Action::Cursor(1)], "乵亵丨", 1, 2, Some(0)),
        ("the second tapped", &[Action::Cursor(2)], "乵亵丨", 2, 2, Some(1)),
        ("the first, then the second", &[Action::Cursor(0), Action::Cursor(2)], "乵亵丨", 2, 2, Some(1)),
        ("then the strokes", &[Action::Cursor(1), Action::Cursor(3)], "乵亵丨", -1, 2, None),
        ("⌫ there: the picks from it on", &[Action::Cursor(1), Action::Backspace], "丿'丶'丨", 1, 0, None),
        ("⌫ at the second", &[Action::Cursor(2), Action::Backspace], "乵丶'丨", 2, 1, None),
        ("⌫ twice", &[Action::Cursor(2), Action::Backspace, Action::Backspace], "乵丨", 1, 1, None),
        ("⌫ at the strokes' start", &[Action::Step(i32::MIN), Action::Backspace], "乵丶'丨", 2, 1, None),
        ("left past the strokes", &[Action::Step(-1), Action::Step(-1)], "乵亵丨", 2, 2, Some(1)),
        ("left again", &[Action::Step(i32::MIN), Action::Step(-1), Action::Step(-1)], "乵亵丨", 1, 2, Some(0)),
        ("left past the first", &[Action::Cursor(1), Action::Step(-1)], "乵亵丨", 1, 2, Some(0)),
        ("right to the next", &[Action::Cursor(1), Action::Step(1)], "乵亵丨", 2, 2, Some(1)),
        ("right to the strokes", &[Action::Cursor(2), Action::Step(1)], "乵亵丨", 2, 2, None),
        ("End", &[Action::Cursor(1), Action::Step(i32::MAX)], "乵亵丨", -1, 2, None),
        ("typed after it", &[Action::Cursor(1), key(b'h')], "乵一丶'丨", 2, 1, None),
        ("分词 after it", &[Action::Cursor(1), key(b'\'')], "乵亵丨", 1, 2, Some(0)),
        ("重输", &[Action::Cursor(1), Action::key(StrokeKeys::CLEAR)], "", -1, 0, None),
    ];
    agree(rows.map(|(why, acts, row, cursor, picks, held)| {
        let typist = Typist::new();
        let mut d = two_picked(&typist);
        let s = acts.iter().map(|a| d.act(a.clone())).last().unwrap();
        assert!(s.commit.is_empty(), "{why}");
        let said = (lossy(&s.preedit), s.cursor, d.session.picks_held(), d.session.piece_held());
        (why, said, (row.to_string(), cursor, picks, held))
    }));
}

// @Uat("TBL-126")
#[test]
fn a_tap_puts_the_cursor_where_it_fell_as_a_table_has_it() {
    let typist = Typist::new();
    for at in [0, 1, 2, 3, 9] {
        let (mut tapped, mut moved) = (two_picked(&typist), two_picked(&typist));
        let (tap, cursor) = (tapped.act(Action::Tap(at)), moved.act(Action::Cursor(at)));
        assert_eq!((tap.preedit, tap.cursor, tap.handled), (cursor.preedit, cursor.cursor, cursor.handled), "{at}");
        assert_eq!((tapped.all(), tap.syllable_listed), (moved.all(), -1), "{at}");
        assert_eq!(tapped.keys("h").preedit, moved.keys("h").preedit, "typed there, {at}");
    }
}

#[test]
fn a_pick_gone_back_to_lists_what_its_own_strokes_are_the_one_picked_first() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    let own = d.listed("ps");
    let picked = own.last().unwrap().clone();
    d.act(Action::Reset);
    d.pick("ps'hh", &picked);
    let held = texts(&d.act(Action::Cursor(0)).candidates);
    assert_eq!(held[0], picked);
    assert_eq!(held.iter().filter(|t| **t == picked).count(), 1);
    assert!(own.iter().all(|t| held.contains(t)), "{held:?} of {own:?}");
}

#[test]
fn one_as_long_picked_again_keeps_the_picks_after_it_a_shorter_one_their_strokes() {
    let typist = Typist::new();
    let mut d = two_picked(&typist);
    d.act(Action::Cursor(1));
    let swapped = d.pick("", "人");
    assert_eq!((lossy(&swapped.commit), lossy(&swapped.preedit), swapped.cursor), ("".into(), "人亵丨".into(), -1));
    assert_eq!(lossy(&d.pick("", "交").commit), "人亵交");
    // read whole, its strokes say what it was picked for
    assert_eq!((uses(&typist, "p", "人"), counts(&typist, "人亵交")), (1, true));
    d.act(Action::Reset);
    d.pick("p'n's", "乵亵");
    d.act(Action::Cursor(1));
    assert_eq!(lossy(&d.pick("", "乵").preedit), "乵丶'丨");
}

#[test]
fn what_is_picked_goes_in_with_the_rest_and_is_learned_with_it() {
    // (why, what ends it, the text put in)
    let rows = [
        ("Enter", Action::CommitRaw, "乵亵丨"),
        ("Enter at a pick", Action::CommitRaw, "乵亵丨"),
        ("a key of the app's", Action::key(b'x' as u16), "乵亵交"),
    ];
    agree(rows.map(|(why, end, put)| {
        let typist = Typist::new();
        let mut d = two_picked(&typist);
        if why.ends_with("pick") {
            d.act(Action::Cursor(1));
        }
        (why, lossy(&d.act(end).commit), put.to_string())
    }));
    // strokes no character has are dropped before the app's key, the picks not
    let typist = Typist::new();
    let mut d = two_picked(&typist);
    d.keys("zzzzzzzz");
    assert_eq!(lossy(&d.act(Action::key(b'x' as u16)).commit), "乵亵");
    // another app's field takes the picks, and the strokes as they show
    let mut d = two_picked(&typist);
    let back = d.session.hand_back();
    assert_eq!((lossy(&back.picked), lossy(&back.keys), back.record.is_some()), ("乵亵".into(), "丨".into(), true));
    assert_eq!(d.session.picks_held(), 0);
    // with the cursor at a pick too, all of them
    let mut d = two_picked(&typist);
    d.act(Action::Cursor(1));
    let back = d.session.hand_back();
    assert_eq!((lossy(&back.picked), lossy(&back.keys)), ("乵亵".into(), "丨".into()));
}

// five and more, as a key's after a readable rest has them: the user's at once, put in alone or by Enter
#[test]
fn five_picks_that_go_in_with_nothing_after_them_are_a_word() {
    let rows: [(&str, &str, Change); 4] = [
        ("the rest read before a key", "'nz", |d| _ = d.keys("a")),
        ("the rest unread before a key", "", |d| _ = d.keys("zzzzzzzza")),
        ("the rest back in the field as keys", "", |d| _ = d.session.hand_back()),
        ("the rest by Enter", "", |d| _ = d.act(Action::CommitRaw)),
    ];
    agree(rows.map(|(why, rest, end)| {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        d.keys(&format!("ps'szh'pn'nzh'szh'pn{rest}"));
        ["人", "交", "乵", "亁", "交"].iter().for_each(|t| _ = d.pick("", t));
        end(&mut d);
        (why, counts(&typist, "人交乵亁交"), true)
    }));
}

// before handwriting or a symbol, at a piece gone back to: the first keeps it as picked, one further down is its list's
#[test]
fn what_goes_in_for_the_user_at_a_piece_gone_back_to_is_of_its_list() {
    for (index, put) in [(0, "乵"), (1, "人")] {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        d.pick("p'szh", "乵");
        assert_eq!(texts(&d.act(Action::Cursor(1)).candidates), ["乵", "人"]);
        d.session.unseen(true);
        let mut s = d.act(Action::Pick(index));
        let mut commit = s.commit.clone();
        while !s.preedit.is_empty() {
            s = d.act(Action::Pick(0));
            commit.extend(&s.commit);
        }
        d.session.unseen(false);
        assert_eq!(lossy(&commit), format!("{put}交"));
        assert!(!counts(&typist, "人交"), "the user picked neither");
    }
}

#[test]
fn picks_that_go_in_with_nothing_after_them_count_towards_a_word() {
    let rows: [(&str, Change, bool); 3] = [
        ("the rest unread before a key", |d| _ = d.keys("zzzzzza"), true),
        ("the rest back in the field as keys", |d| _ = d.session.hand_back(), true),
        ("the rest by Enter", |d| _ = d.act(Action::CommitRaw), false),
    ];
    agree(rows.map(|(why, end, word)| {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        d.pick("ps'szh's", "人");
        d.pick("", "交");
        end(&mut d);
        (why, counts(&typist, "人交"), word)
    }));
}

#[test]
fn the_same_picked_again_changes_nothing_of_what_was_picked() {
    let typist = Typist::new();
    let mut d = Drawing::new(&typist);
    d.pick("ps'hh", "人");
    d.act(Action::Cursor(1));
    assert_eq!(lossy(&d.pick("", "人").preedit), "人一一");
    assert_eq!(lossy(&d.pick("", "乭").commit), "人乭");
    // a first part's place after the words is not its place under its own strokes
    assert_eq!((uses(&typist, "ps", "人"), counts(&typist, "人乭")), (0, true));
}

#[test]
fn a_part_put_in_alone_joins_no_run_of_characters_typed_one_at_a_time() {
    let rows: [(&str, Change); 2] = [
        ("nothing after its 分词", |d| _ = d.pick("ps'", "人")),
        ("the rest unread", |d| {
            d.pick("ps'zzzzzzzz", "人");
            d.session.unseen(true);
            assert_eq!(lossy(&d.act(Action::Pick(0)).commit), "人");
            d.session.unseen(false);
        }),
    ];
    for (why, part) in rows {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        part(&mut d);
        d.pick("szh", "交");
        d.act(Action::key(StrokeKeys::SPLIT));
        assert!(!typist.habits.typed_apart(2).contains(&u16s("人交")), "{why}");
    }
}

fn drawing_with_asides(typist: &Typist) -> Drawing {
    let of = |word: &'static str, asides: &'static [&'static str]| -> crate::table::OfWord<'static> {
        Box::new(move |w| if w == word { asides.iter().map(|a| a.to_string()).collect() } else { Vec::new() })
    };
    Drawing::with(typist, |p| {
        p.emoji = of("乵", &["😀"]);
        p.symbols = of("人", &["※"]);
        p.phrases = of("乵", &["9月1日"]);
    })
}

// @Uat("TBL-127")
#[test]
fn emoji_symbols_and_dates_stand_after_the_characters_whose_strokes_are_complete() {
    let typist = Typist::new();
    let mut d = drawing_with_asides(&typist);
    // 乵 is what pn is, whole
    assert_eq!(d.listed("pn"), ["乵", "9月1日", "😀"]);
    d.act(Action::Reset);
    // the dates are the first candidate's alone, the emoji and symbols of the first few
    let listed = d.listed("p");
    let at = |t: &str| listed.iter().position(|c| c == t);
    assert_eq!((listed[0].as_str(), at("😀") > at("人"), at("😀") > at("乵")), ("乵", true, true), "{listed:?}");
    assert!(at("9月1日") < at("※") && at("※") < at("😀"), "{listed:?}");
    // none of a first part's character, which is not all that is typed
    d.act(Action::Reset);
    let split = d.listed("pn's");
    assert!(split.contains(&"乵".into()) && !split.contains(&"😀".into()), "{split:?}");
}

#[test]
fn an_aside_goes_in_as_text_no_word_and_nothing_of_a_word() {
    let typist = Typist::new();
    let mut d = drawing_with_asides(&typist);
    d.keys("pn");
    let at = d.all().iter().position(|c| c == "😀").unwrap() as i32;
    assert_eq!(
        (d.session.offers(at), d.session.why(at), d.session.block_scope(at)),
        (crate::session::Offers::NONE, None, None)
    );
    assert_eq!(lossy(&d.act(Action::Pick(at)).commit), "😀");
    assert_eq!((uses(&typist, "pn", "😀"), d.listed("pn")[0].as_str()), (0, "乵"));
    // picked in a piece's place: the rest makes no word with it
    d.act(Action::Reset);
    d.pick("pn's", "乵");
    d.act(Action::Cursor(1));
    assert_eq!(lossy(&d.pick("", "😀").preedit), "😀丨");
    assert_eq!(lossy(&d.pick("", "交").commit), "😀交");
    assert!(!counts(&typist, "😀交"));
}

// @Uat("TBL-127")
#[test]
fn a_date_in_characters_is_no_word_nor_a_part_of_one() {
    // 乵's date is 人乭, characters the user could make a word of
    let dated = |typist: &Typist| {
        let mut p: crate::table::OfWord<'static> =
            Box::new(|w| if w == "乵" { vec!["人乭".to_string()] } else { Vec::new() });
        Drawing::with(typist, |parts| std::mem::swap(&mut parts.phrases, &mut p))
    };
    let unlearned = |typist: &Typist, texts: &[&str]| {
        for t in texts {
            assert!(!counts(typist, t) && !typist.habits.knows(&u16s(t)), "{t}");
            let n = t.chars().count();
            assert!(!typist.habits.typed_whole(n).contains(&u16s(t)), "{t}");
        }
    };
    // alone, and last after a piece
    for (keys, piece, put) in [("pn", "", "人乭"), ("szh'pn", "交", "交人乭")] {
        let typist = Typist::new();
        let mut d = dated(&typist);
        d.keys(keys);
        if !piece.is_empty() {
            d.pick("", piece);
        }
        assert_eq!(lossy(&d.pick("", "人乭").commit), put, "{keys}");
        unlearned(&typist, &["人乭", "交人乭"]);
    }
    // five pieces before it are a word of their own
    let typist = Typist::new();
    let mut d = dated(&typist);
    d.keys("szh'nzh'szh'nzh'szh'pn");
    ["交", "亁", "交", "亁", "交"].iter().for_each(|t| _ = d.pick("", t));
    assert_eq!(lossy(&d.pick("", "人乭").commit), "交亁交亁交人乭");
    assert!(mine(&typist, "交亁交亁交"));
    unlearned(&typist, &["人乭", "交亁交亁交人乭"]);
    // in a piece's place
    let typist = Typist::new();
    let mut d = dated(&typist);
    d.pick("pn'szh", "乵");
    d.act(Action::Cursor(1));
    d.pick("", "人乭");
    assert_eq!(lossy(&d.pick("", "交").commit), "人乭交");
    unlearned(&typist, &["人乭", "人乭交"]);
    // a piece before what goes back in the field as keys
    let mut d = dated(&typist);
    d.pick("szh'pn's", "交");
    d.pick("", "乵");
    d.act(Action::Cursor(2));
    d.pick("", "人乭");
    assert_eq!(lossy(&d.session.hand_back().picked), "交人乭");
    unlearned(&typist, &["人乭", "交人乭"]);
}

// a password field's or incognito's part is never learned, as pinyin has it
#[test]
fn one_piece_picked_where_nothing_is_learned_leaves_all_of_them_unlearned() {
    for (why, first, last, learned) in [("all learned", true, true, true), ("the first not", false, true, false)] {
        let typist = Typist::new();
        let mut d = Drawing::new(&typist);
        d.session.set_learning(first);
        d.pick("ps'hh", "人");
        d.session.set_learning(last);
        assert_eq!(lossy(&d.pick("", "乭").commit), "人乭");
        let of_two = !typist.habits.typed_whole(2).is_empty();
        assert_eq!(
            (counts(&typist, "人乭"), of_two, uses(&typist, "hh", "乭")),
            (learned, learned, i32::from(learned)),
            "{why}"
        );
        // nor by what a switch of keyboards or Enter puts in
        for (last, word) in [(Action::CommitRaw, "人"), (Action::key(b'a' as u16), "人交乭")] {
            let typist = Typist::new();
            let mut d = Drawing::new(&typist);
            d.session.set_learning(first);
            d.pick("ps'szh'hh", "人");
            d.pick("", "交");
            d.session.set_learning(true);
            d.act(last);
            assert_eq!(typist.habits.knows(&u16s(word)), learned, "{why}: {word}");
        }
    }
}
