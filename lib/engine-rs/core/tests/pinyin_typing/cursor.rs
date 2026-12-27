// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The cursor in the code line: a tap or an arrow puts it, and keys go in there.

use crate::boards::{code, first, letters, nine, on, shuangpin};
use crate::typist::{Typist, few_words, shown};
use std::cell::RefCell;
use std::rc::Rc;
use youmo_engine::runtime::EngineSession;
use youmo_engine::runtime::keyboard::{Keyboard, event};
use youmo_engine::session::{Action, Choice, Offers, Session, Snapshot};
use youmo_engine::table::LookUpSession;
use youmo_engine::text::u16s;

// the code line and the cursor, -1 at its end
fn at(s: &Snapshot) -> (String, i32) {
    (code(s), s.cursor)
}

fn is(preedit: &str, cursor: i32) -> (String, i32) {
    (preedit.to_string(), cursor)
}

fn pinyin() -> Typist {
    letters(|_| {})
}

fn nine_keys() -> Typist {
    on(few_words(), nine(), |p| {
        p.spell = true;
        p.prediction = false;
    })
}

fn xiaohe() -> Typist {
    on(few_words(), shuangpin("XIAOHE", None, &[]), |p| p.spell = true)
}

#[test]
fn the_cursor_is_at_the_end_till_moved() {
    assert_eq!(at(&pinyin().keys("nihao")), is("ni hao", -1));
}

#[test]
fn a_key_missed_is_typed_where_the_tap_put_the_cursor() {
    let mut s = pinyin();
    let typed = s.keys("nhao");
    let tapped = s.cursor(1);
    assert!(tapped.handled);
    assert_eq!(at(&tapped), (code(&typed), 1));
    let fixed = s.key('i');
    assert_eq!((at(&fixed), first(&fixed)), (is("ni hao", 2), "你好".into()));
}

#[test]
fn a_step_back_passes_the_separator_typed_last() {
    let mut s = pinyin();
    assert_eq!(code(&s.keys("xi'")), "xi'");
    assert_eq!([s.step(-1).cursor, s.step(-1).cursor], [2, 1]);
}

#[test]
fn backspace_deletes_before_the_cursor_and_nothing_at_the_start() {
    let mut s = pinyin();
    s.keys("nixhao");
    s.step(-3);
    let fixed = s.backspace();
    assert_eq!((at(&fixed), first(&fixed)), (is("ni hao", 2), "你好".into()));
    s.home();
    let start = s.backspace();
    // not the app's to delete either
    assert!(start.handled);
    assert_eq!(at(&start), is("ni hao", 0));
}

#[test]
fn arrows_stop_at_the_ends() {
    let mut s = pinyin();
    s.keys("ni");
    assert_eq!([s.step(1).cursor, s.step(-5).cursor, s.end().cursor], [-1, 0, -1]);
}

#[test]
fn a_tap_after_the_space_or_past_the_end_puts_the_cursor_between_the_keys() {
    let mut s = pinyin();
    s.keys("nihao");
    assert_eq!([s.cursor(3).cursor, s.cursor(99).cursor], [2, -1]);
}

#[test]
fn a_separator_typed_is_a_key_the_cursor_passes() {
    let mut s = pinyin();
    assert_eq!(code(&s.keys("xi'an")), "xi'an");
    assert_eq!([s.step(-2).cursor, s.step(-1).cursor], [3, 2]);
    s.step(1);
    assert_eq!(code(&s.backspace()), "xian");
}

#[test]
fn a_piece_picked_is_kept_while_the_keys_after_it_change() {
    let mut s = pinyin();
    s.keys("nihaoo");
    let page = s.end();
    let one = shown(&page).iter().position(|c| c == "你").unwrap();
    assert_eq!(code(&s.act(Action::Select(one as i32))), "你hao o");
    assert_eq!(s.step(-1).cursor, 4);
    let fixed = s.backspace();
    assert_eq!((at(&fixed), first(&fixed)), (is("你hao", 3), "好".into()));
}

// @Uat("PY-42")
#[test]
fn the_cursor_stops_at_the_pieces_and_backspace_there_takes_the_pick_back() {
    let mut s = pinyin();
    let page = s.keys("nihao");
    s.tap(&page, "你");
    assert_eq!(s.cursor(0).cursor, 1);
    // no key deleted: the cursor after ni
    assert_eq!(at(&s.backspace()), is("ni hao", 2));
    assert_eq!(at(&s.backspace()), is("n hao", 1));
}

// @Uat("PY-351")
#[test]
fn backspace_at_the_pinyins_start_takes_the_last_pick_back() {
    let mut s = pinyin();
    let page = s.keys("nihao");
    s.tap(&page, "你");
    s.step(-3);
    assert_eq!(at(&s.step(0)), is("你hao", 1));
    assert_eq!(at(&s.backspace()), is("ni hao", 2));
}

// 你好再jian, two pieces picked
fn picked_twice() -> Typist {
    let mut s = pinyin();
    let page = s.keys("nihaozaijian");
    s.tap(&page, "你好");
    let page = s.end();
    s.tap(&page, "再");
    s
}

// @Uat("PY-349")
#[test]
fn a_tap_on_a_piece_picked_lists_its_own_readings_the_one_picked_first() {
    let mut s = picked_twice();
    assert_eq!(code(&s.end()), "你好再jian");
    let back = s.cursor(1);
    assert!(back.handled);
    assert_eq!(at(&back), is("你好再jian", 2));
    assert_eq!(first(&back), "你好");
    assert!(shown(&back).contains(&"你".to_string()), "{:?}", shown(&back));
    let second = s.cursor(3);
    assert_eq!((at(&second), first(&second)), (is("你好再jian", 3), "再".into()));
    assert!(shown(&second).contains(&"在".to_string()));
}

// @Uat("PY-349")
#[test]
fn one_as_long_picked_again_keeps_the_pieces_after_it() {
    let mut s = picked_twice();
    let back = s.cursor(1);
    s.tap(&back, "你好");
    assert_eq!(at(&s.end()), is("你好再jian", -1));
    let back = s.cursor(3);
    let swapped = s.act(Action::Select(shown(&back).iter().position(|c| c == "在").unwrap() as i32));
    assert_eq!(at(&swapped), is("你好在jian", -1));
    assert_eq!(s.first(), "你好在见");
}

// @Uat("PY-350")
#[test]
fn a_shorter_one_leaves_the_keys_after_it_to_read() {
    let mut s = picked_twice();
    let back = s.cursor(2);
    let shorter = s.act(Action::Select(shown(&back).iter().position(|c| c == "你").unwrap() as i32));
    assert_eq!(at(&shorter), is("你hao zai jian", -1));
}

// @Uat("PY-351")
#[test]
fn backspace_on_a_piece_gone_back_to_takes_it_and_those_after_it_back() {
    let mut s = picked_twice();
    s.cursor(1);
    assert_eq!(at(&s.backspace()), is("ni hao zai jian", 6));
    let mut s = picked_twice();
    s.cursor(3);
    assert_eq!(at(&s.backspace()), is("你好zai jian", 5));
}

// @Uat("PY-352")
#[test]
fn a_key_typed_on_a_piece_gone_back_to_goes_in_after_it_the_pieces_after_it_dropped() {
    let mut s = picked_twice();
    s.cursor(1);
    s.key('m');
    assert_eq!(s.raw(), "你好mzaijian");
    let mut s = picked_twice();
    s.cursor(1);
    assert_eq!(s.raw(), "你好再jian");
}

// 分词 and the nine keys' 1
// @Uat("PY-352")
#[test]
fn a_key_that_types_nothing_on_a_piece_gone_back_to_leaves_all_as_it_was() {
    let mut s = picked_twice();
    let back = s.cursor(1);
    let separator = s.key('\'');
    assert!(separator.handled);
    assert_eq!((at(&separator), shown(&separator)), (at(&back), shown(&back)));
    assert_eq!(at(&s.end()), is("你好再jian", -1));
    let mut s = nine_keys();
    let page = s.keys("64426");
    s.tap(&page, "你");
    let back = s.cursor(0);
    let one = s.key('1');
    assert!(one.handled);
    assert_eq!((at(&one), shown(&one)), (at(&back), shown(&back)));
}

// @Uat("PY-352")
#[test]
fn a_letter_held_down_on_a_piece_gone_back_to_goes_in_after_it() {
    let mut s = nine_keys();
    let page = s.keys("64426");
    s.tap(&page, "你");
    s.cursor(0);
    assert_eq!(at(&s.act(letter('n', false))), is("你ni 26", 2));
}

// @Uat("PY-352")
#[test]
fn home_on_a_piece_gone_back_to_is_the_start_of_the_pinyin() {
    let mut s = picked_twice();
    s.cursor(1);
    assert_eq!(at(&s.home()), is("你好再jian", 3));
    assert_eq!(first(&s.step(0)), "见");
    assert_eq!(at(&s.end()), is("你好再jian", -1));
}

// @Uat("PY-352")
#[test]
fn steps_go_back_a_piece_at_a_time_and_forth_again() {
    let mut s = picked_twice();
    s.step(-4);
    assert_eq!(at(&s.step(0)), is("你好再jian", 3));
    let cursors: Vec<i32> = [-1, -1, -1, 1, 1, 1].iter().map(|&by| s.step(by).cursor).collect();
    assert_eq!(cursors, [3, 2, 2, 3, 3, 4]);
    assert_eq!(first(&s.step(0)), first(&picked_twice().end()));
    // End: back to the end, everything as it was
    s.step(-1);
    assert_eq!(at(&s.end()), is("你好再jian", -1));
}

// @Uat("PY-352")
#[test]
fn the_nine_keys_go_back_to_a_piece_too() {
    let mut s = nine_keys();
    let page = s.keys("64426");
    s.tap(&page, "你");
    let back = s.cursor(0);
    assert_eq!((code(&back), back.cursor, first(&back)), (code(&s.step(0)), 1, "你".into()));
    assert_eq!(code(&s.backspace()), "ni hao");
    let mut s = nine_keys();
    let typed = s.keys("64426");
    let ni = s.bar(&typed, "ni");
    s.tap(&ni, "你");
    s.cursor(0);
    let again = s.first();
    assert_eq!(again, "");
    assert_eq!(s.first(), "你好");
}

// @Uat("PY-352")
#[test]
fn shuangpin_goes_back_to_a_piece_by_its_keys() {
    let mut s = xiaohe();
    let page = s.keys("nihc");
    s.tap(&page, "你");
    let back = s.cursor(0);
    assert_eq!((back.cursor, first(&back)), (1, "你".into()));
    let other = s.act(Action::Select(shown(&back).iter().position(|c| c == "拟").unwrap() as i32));
    assert_eq!(code(&other), "拟hao");
}

#[test]
fn keys_in_the_middle_are_read_with_the_rest_as_they_would_be_typed() {
    let mut s = pinyin();
    s.keys("nihaoma");
    s.step(-2);
    for _ in 0..3 {
        s.backspace();
    }
    let fixed = s.keys("zai");
    let typed = pinyin().keys("nizaima");
    assert_eq!(code(&typed), "ni zai ma");
    assert_eq!((at(&fixed), shown(&fixed)), (is("ni zai ma", 6), shown(&typed)));
}

#[test]
fn shuangpin_moves_a_key_at_a_time_through_what_is_spelt_out() {
    let mut s = xiaohe();
    assert_eq!(code(&s.keys("nihc")), "ni hao");
    assert_eq!([s.step(-2).cursor, s.step(-2).cursor], [2, 0]);
}

#[test]
fn a_shuangpin_syllable_of_more_letters_than_keys_has_no_place_at_its_end() {
    let mut s = xiaohe();
    assert_eq!(code(&s.keys("xmjm")), "xian jian");
    // before the space, not before xian's n
    assert_eq!(s.step(-2).cursor, 4);
    // a tap between its a and n: the nearer end of the final, not after its i
    assert_eq!([3, 2].map(|at| s.cursor(at).cursor), [4, 1]);
}

#[test]
fn a_separator_typed_last_shows_at_once_and_goes_with_one_backspace() {
    let mut s = pinyin();
    assert_eq!(code(&s.keys("xi'")), "xi'");
    assert_eq!(s.cursor(1).cursor, 1);
    assert_eq!(code(&s.key('a')), code(&pinyin().keys("xai'")));
    let mut s = pinyin();
    s.keys("xi'");
    assert_eq!(code(&s.backspace()), "xi");
    assert_eq!([code(&s.key('\'')), code(&s.key('\''))], ["xi'", "xi'"]);
    assert_eq!(code(&s.backspace()), "xi");
}

#[test]
fn a_separator_beside_another_or_with_nothing_before_it_separates_nothing() {
    let mut s = pinyin();
    s.keys("xian");
    s.cursor(2);
    assert_eq!(code(&s.key('\'')), "xi'an");
    let beside = s.key('\'');
    assert!(beside.handled);
    assert_eq!(code(&beside), "xi'an");
    s.step(-1);
    assert_eq!(code(&s.key('\'')), "xi'an");
    s.home();
    let start = s.key('\'');
    assert!(start.handled);
    assert_eq!(at(&start), is("xi'an", 0));
}

#[test]
fn two_separators_left_side_by_side_by_a_backspace_are_one() {
    let mut s = pinyin();
    s.keys("x'i'a");
    s.cursor(3);
    assert_eq!(code(&s.backspace()), "x'a");
    s.end();
    assert_eq!([code(&s.backspace()), code(&s.backspace())], ["x'", "x"]);
}

#[test]
fn a_piece_picked_past_the_cursor_takes_it_to_the_pieces_end() {
    let mut s = pinyin();
    let page = s.keys("nihao");
    s.home();
    s.step(1);
    let one = shown(&page).iter().position(|c| c == "你").unwrap();
    assert_eq!(at(&s.act(Action::Select(one as i32))), is("你hao", 1));
    s.key('m');
    assert_eq!(s.raw(), "你mhao");
}

#[test]
fn the_nine_keys_keep_a_cursor_too() {
    let mut s = nine_keys();
    s.keys("6426");
    s.home();
    assert_eq!(s.step(1).cursor, 1);
    let fixed = s.key('4');
    assert_eq!((at(&fixed), first(&fixed)), (is("ni hao", 2), "你好".into()));
    s.step(1);
    s.key('6');
    assert_eq!(code(&s.backspace()), "ni hao");
}

#[test]
fn a_syllable_taken_takes_the_cursor_in_its_digits_past_it() {
    let mut s = nine_keys();
    let typed = s.keys("64426");
    s.home();
    assert_eq!(typed.syllables[0], u16s("ni"));
    assert_eq!(at(&s.act(Action::Syllable { index: 0, of: Action::ANY })), is("ni'hao", 3));
    // not at the end: the key before the cursor goes, the separator, and no syllable is given back
    assert_eq!(at(&s.backspace()), is("ni hao", 2));
}

#[test]
fn a_syllable_taken_keeps_a_cursor_after_its_digits_on_its_key_and_one_before_them_where_it_was() {
    let take = |s: &mut Typist, index: usize| s.act(Action::Syllable { index: index as i32, of: Action::ANY });
    let mut s = nine_keys();
    s.keys("64426");
    s.step(-1);
    assert_eq!(at(&take(&mut s, 0)), is("ni'hao", 5));
    let mut s = nine_keys();
    s.keys("64426");
    let ni = take(&mut s, 0);
    s.home();
    s.step(1);
    let hao = ni.syllables.iter().position(|t| *t == u16s("hao")).unwrap();
    assert_eq!(at(&take(&mut s, hao)), is("ni'hao", 1));
}

fn letter(letter: char, again: bool) -> Action {
    Action::Letter { letter: letter as u16, again, glided: false }
}

#[test]
fn a_press_again_after_the_cursor_moved_is_a_press_of_its_own() {
    let moved = |last: Action| {
        let mut s = nine_keys();
        s.act(letter('a', false));
        s.key('6');
        s.step(-1);
        at(&s.act(last))
    };
    assert_eq!(moved(letter('b', true)), moved(Action::key('2' as u16)));
}

#[test]
fn a_letter_typed_as_itself_on_the_nine_keys_goes_in_at_the_cursor() {
    let mut s = nine_keys();
    s.keys("426");
    s.home();
    assert_eq!(at(&s.act(letter('n', false))), is("ni 26", 1));
}

#[test]
fn with_nothing_typed_the_tap_and_the_arrow_are_the_apps() {
    let mut s = pinyin();
    assert!(!s.cursor(0).handled && !s.step(-1).handled);
    s.keys("wo");
    assert!(s.act(Action::Select(0)).predicting);
    assert!(!s.step(-1).handled);
}

struct Typed(Typist);

impl Session for Typed {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.0.s.apply(action)
    }
    fn reads(&self, c: u16) -> bool {
        self.0.s.reads(c)
    }
    fn learning(&self) -> bool {
        self.0.s.learning()
    }
    fn set_learning(&mut self, on: bool) {
        self.0.s.set_learning(on);
    }
    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        self.0.s.candidates(from, count)
    }
    fn offers(&mut self, index: i32) -> Offers {
        self.0.s.offers(index)
    }
}

impl EngineSession for Typed {}

#[test]
fn arrows_home_and_end_move_the_cursor_while_something_is_typed() {
    let [home, left, right, end, tab_key] = [0xff50, 0xff51, 0xff53, 0xff57, 0xff09];
    let mut s = Typed(pinyin());
    let mut keyboard = Keyboard::new(false);
    let mut send = |event, arg| keyboard.on_event(&mut s, event, arg, true, None);
    for c in "nhao".chars() {
        send(event::CHAR, c as i32);
    }
    assert_eq!([send(event::OTHER, home).cursor, send(event::OTHER, right).cursor], [0, 1]);
    assert_eq!(code(&send(event::CHAR, 'i' as i32)), "ni hao");
    assert_eq!([send(event::OTHER, end).cursor, send(event::OTHER, left).cursor], [-1, 5]);
    let tab = send(event::OTHER, tab_key);
    assert!(tab.handled);
    assert_eq!(tab.cursor, 5);
}

/// 𠮷ab composing, whatever is typed; the cursors asked for kept.
struct Composing(Rc<RefCell<Vec<i32>>>);

impl Session for Composing {
    fn apply(&mut self, action: &Action) -> Snapshot {
        if let Action::Cursor(at) = action {
            self.0.borrow_mut().push(*at);
        }
        Snapshot::new(u16s(""), u16s("𠮷ab"), Vec::new(), 0, false, false, true, false)
    }
    fn reads(&self, _c: u16) -> bool {
        true
    }
    fn learning(&self) -> bool {
        true
    }
    fn set_learning(&mut self, _on: bool) {}
    fn candidates(&mut self, _from: i32, _count: i32) -> Vec<Choice> {
        Vec::new()
    }
    fn offers(&mut self, _index: i32) -> Offers {
        Offers::NONE
    }
}

impl EngineSession for Composing {}

// the host counts characters, the session UTF-16 units: a piece past 16 bits before the code is one and two
#[test]
fn a_tap_past_a_character_of_two_units_goes_where_it_was() {
    let asked = Rc::new(RefCell::new(Vec::new()));
    let mut s = Composing(asked.clone());
    let mut keyboard = Keyboard::new(false);
    for (event, arg) in [(event::CHAR, 'a' as i32), (event::CURSOR, 2), (event::CURSOR, 99)] {
        keyboard.on_event(&mut s, event, arg, true, None);
    }
    assert_eq!(*asked.borrow(), [3, 4]);
}

fn ni_hao(l: &crate::typist::Learner) -> Typist {
    let mut s = l.letters(|_| {});
    let page = s.keys("nihaozaijian");
    s.tap(&page, "你好");
    s
}

fn learner() -> crate::typist::Learner {
    let words = [
        ("你好", -3.0, "ni hao"),
        ("拟好", -6.0, "ni hao"),
        ("你", -2.0, "ni"),
        ("好", -2.5, "hao"),
        ("再见", -3.0, "zai jian"),
    ];
    crate::typist::Learner::new(crate::typist::lexicon(&words, &[]))
}

// what each row of the commit learned: its words and what it corrects
fn learned(l: &crate::typist::Learner) -> Vec<(String, String)> {
    let commits = l.commits();
    let rows = &commits.last().expect("a commit").rows;
    rows.iter().map(|r| (youmo_engine::text::lossy(&r.words.text), youmo_engine::text::lossy(&r.shown))).collect()
}

#[test]
fn a_piece_picked_again_is_learned_against_what_the_engine_offered_not_the_last_pick() {
    let l = learner();
    let mut s = ni_hao(&l);
    let page = s.cursor(1);
    assert_eq!(first(&page), "你好");
    s.tap(&page, "拟好");
    let page = s.end();
    s.tap(&page, "再见");
    assert!(learned(&l).contains(&("拟好".into(), "你好".into())), "{:?}", learned(&l));
    // back to 拟好 and away from it to the engine's own first: no correction of 拟好
    let l = learner();
    let mut s = ni_hao(&l);
    let page = s.cursor(1);
    s.tap(&page, "拟好");
    let page = s.cursor(1);
    assert_eq!(first(&page), "拟好");
    s.tap(&page, "你好");
    let page = s.end();
    s.tap(&page, "再见");
    assert!(learned(&l).iter().all(|(_, shown)| shown != "拟好"), "{:?}", learned(&l));
}

// the bar's syllable changes what is read, not what was offered first
#[test]
fn a_piece_read_otherwise_by_the_bar_is_learned_against_what_was_offered() {
    let words = [("你", -2.0, "ni"), ("米", -3.0, "mi"), ("好", -2.5, "hao"), ("你好", -3.0, "ni hao")];
    let l = crate::typist::Learner::new(crate::typist::lexicon(&words, &[]));
    let mut s = l.nine_keys(|p| p.prediction = false);
    let page = s.keys("64426");
    s.tap(&page, "你");
    let back = s.cursor(0);
    let mi = s.bar(&back, "mi");
    s.tap(&mi, "米");
    let page = s.end();
    s.tap(&page, "好");
    assert!(learned(&l).contains(&("米".into(), "你".into())), "{:?}", learned(&l));
}

#[test]
fn enter_on_a_piece_gone_back_to_commits_the_whole_line() {
    let mut s = picked_twice();
    s.cursor(1);
    assert_eq!(youmo_engine::text::lossy(&s.act(Action::CommitRaw).commit), "你好再jian");
}

#[test]
fn a_reset_on_a_piece_gone_back_to_leaves_nothing_held() {
    let mut s = picked_twice();
    s.cursor(1);
    s.act(Action::Reset);
    assert_eq!(code(&s.keys("ma")), "ma");
}

#[test]
fn a_piece_gone_back_to_hands_back_the_pieces_after_it_and_the_keys() {
    let mut s = picked_twice();
    s.cursor(1);
    let h = s.s.hand_back();
    assert_eq!(
        (youmo_engine::text::lossy(&h.picked), youmo_engine::text::lossy(&h.keys)),
        ("你好再".into(), "jian".into())
    );
}
