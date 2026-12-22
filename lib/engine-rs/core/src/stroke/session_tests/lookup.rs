// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画查字 over a pinyin that only writes down what it is told.

use super::super::StrokeLookup;
use super::*;
use crate::learn::Commit;
use crate::session::{Choice, Offers};

/// [reads] its keys, those of [ends] only to end its input; [space] reads a space too, as while 联想 stand.
struct Pinyin {
    typed: Text,
    told: Rc<RefCell<Vec<Action>>>,
    ends: &'static str,
    more: &'static str,
    commit: Option<Commit>,
}

impl Session for Pinyin {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.told.borrow_mut().push(action.clone());
        match action {
            Action::Key { char, .. } => self.typed.push(*char),
            Action::Reset | Action::Context(_) => self.typed.clear(),
            _ => {}
        }
        Snapshot::new(Text::new(), self.typed.clone(), Vec::new(), 0, false, false, true, false)
    }

    fn reads(&self, c: u16) -> bool {
        (b'a' as u16..=b'z' as u16).contains(&c) || u16s(self.more).contains(&c)
    }

    fn ends_input(&self, c: u16) -> bool {
        !self.reads(c) || u16s(self.ends).contains(&c)
    }

    fn learning(&self) -> bool {
        true
    }

    fn keys_held(&self) -> usize {
        self.typed.len()
    }

    fn set_learning(&mut self, _on: bool) {}

    fn candidates(&mut self, _from: i32, _count: i32) -> Vec<Choice> {
        Vec::new()
    }

    fn offers(&mut self, _index: i32) -> Offers {
        Offers::NONE
    }

    fn reread(&mut self) -> Option<Snapshot> {
        Some(self.apply(&Action::Cursor(0)))
    }

    fn rereads(&self) -> bool {
        true
    }

    fn last_commit(&self) -> Option<Commit> {
        self.commit.clone()
    }
}

struct Looking {
    lookup: StrokeLookup<'static, Pinyin>,
    told: Rc<RefCell<Vec<Action>>>,
}

impl Looking {
    // [key] starts a lookup: u, or 双拼's U
    fn new(key: char) -> Self {
        let told: Rc<RefCell<Vec<Action>>> = Rc::default();
        let pinyin = Pinyin { typed: Text::new(), told: told.clone(), ends: "au", more: " ;", commit: None };
        let strokes = strokes(&[("h", "一"), ("hh", "二"), ("hs", "二")], Box::new(|_| 0.0));
        let mut lookup = StrokeLookup::new(pinyin, Some(strokes), 5);
        lookup.key = key as u16;
        Looking { lookup, told }
    }

    fn keys(&mut self, keys: &str) -> Snapshot {
        u16s(keys).into_iter().map(|c| self.lookup.apply(&Action::key(c))).last().expect("keys")
    }
}

#[test]
fn a_character_written_two_ways_is_found_by_either_and_listed_once() {
    let mut l = Looking::new('u');
    assert_eq!(texts(&l.keys("uh").candidates), ["一", "二"]);
    assert_eq!(texts(&l.keys("s").candidates), ["二"]);
}

#[test]
fn whether_a_key_ends_the_input_is_pinyins_save_the_one_that_starts_a_lookup() {
    let l = Looking::new('u').lookup;
    assert_eq!(['a', 'b', ',', 'u'].map(|c| l.ends_input(c as u16)), [true, false, true, false]);
}

#[test]
fn in_shuangpins_lookup_a_space_picks_and_its_other_keys_go_back_to_pinyin() {
    let mut l = Looking::new('U');
    assert_eq!(lossy(&l.keys("Uh").preedit), "U一");
    assert_eq!(l.lookup.keys_held(), 1, "without the key that started it");
    assert!(!l.lookup.reads(b' ' as u16) && l.lookup.ends_input(b' ' as u16));
    assert_eq!(lossy(&l.lookup.apply(&Action::Select(0)).commit), "一");
    assert_eq!(lossy(&l.keys("Uh;").preedit), "Uh;");
    assert_eq!(l.lookup.keys_held(), 3, "pinyin's");
}

#[test]
fn shuangpins_key_alone_is_a_capital_the_space_goes_in_after() {
    let mut l = Looking::new('U');
    l.keys("U");
    let s = l.lookup.apply(&Action::Select(0));
    assert_eq!((lossy(&s.commit), s.handled), ("U".into(), false));
}

#[test]
fn what_another_key_or_enter_commits_of_a_lookup_is_not_gone_on_from() {
    let mut l = Looking::new('u');
    assert_eq!(lossy(&l.keys("uh,").commit), "一");
    assert_eq!(l.told.borrow_mut().drain(..).collect::<Vec<_>>(), [Action::Reset]);
    l.keys("uh");
    assert_eq!(lossy(&l.lookup.apply(&Action::CommitRaw).commit), "uh");
    assert_eq!(*l.told.borrow(), [Action::Reset]);
}

#[test]
fn a_key_the_app_took_ends_the_lookup() {
    let mut l = Looking::new('u');
    l.keys("uh");
    l.lookup.passed_on();
    assert_eq!(lossy(&l.keys("uh").preedit), "u一");
}

#[test]
fn a_lookup_handed_back_is_its_keys() {
    let mut l = Looking::new('u');
    l.keys("uh");
    assert_eq!(lossy(&l.lookup.hand_back().keys), "uh");
}

#[test]
fn a_lookup_is_not_pinyins_to_reread() {
    let mut l = Looking::new('u');
    assert!(l.lookup.rereads() && l.lookup.reread().is_some());
    l.keys("u");
    assert!(!l.lookup.rereads() && l.lookup.reread().is_none());
}

#[test]
fn the_last_commit_is_pinyins() {
    let no = Text::new();
    let commit =
        Commit { seq: 7, minute: 0, day: 0, local_day: 0, flags: 0, rows: vec![], takes: vec![], continued: no };
    let mut l = Looking::new('u').lookup;
    l.pinyin.commit = Some(commit.clone());
    assert_eq!(l.last_commit(), Some(commit));
}
