// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 笔画筛选 over a session whose list moves, is picked of and asked by place.

use super::super::aux_code::{AuxKeys, AuxTable};
use super::super::filter::{LOOK_AHEAD, StrokeFilter, StrokeMode};
use super::super::filter_session::{FilterAct, StrokeFilterSession};
use super::*;
use crate::reading::WordReading;
use crate::session::{BlockScope, Choice, Offers, Why};

type List = Rc<RefCell<Vec<&'static str>>>;

/// Anything typed lists [list]; a pick or a comma ends the typing, each deleting one before the cursor, the comma
/// committed itself.
struct Listing {
    typed: Text,
    list: List,
    told: Rc<RefCell<Vec<Action>>>,
}

impl Listing {
    fn shown(&self, commit: &str) -> Snapshot {
        let all = if self.typed.is_empty() { Vec::new() } else { self.list.borrow().iter().map(|t| u16s(t)).collect() };
        let total = all.len() as i32;
        let s = Snapshot::new(u16s(commit), self.typed.clone(), all, 0, false, false, true, false);
        Snapshot { total, delete_before: i32::from(!commit.is_empty()), preedit_marks: vec![(1, 1)], ..s }
    }

    fn at(&self, i: i32) -> Text {
        u16s(self.list.borrow()[i as usize])
    }
}

impl Session for Listing {
    fn apply(&mut self, action: &Action) -> Snapshot {
        self.told.borrow_mut().push(action.clone());
        match action {
            Action::Key { char, .. } if self.reads(*char) => self.typed.push(*char),
            Action::Key { .. } => {
                self.typed.clear();
                return self.shown("，");
            }
            Action::Backspace => drop(self.typed.pop()),
            Action::Pick(i) => {
                self.typed.clear();
                return self.shown(&lossy(&self.at(*i)));
            }
            _ => {}
        }
        self.shown("")
    }

    fn reads(&self, c: u16) -> bool {
        c != b',' as u16
    }

    fn learning(&self) -> bool {
        true
    }

    fn set_learning(&mut self, _on: bool) {}

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        let list = self.list.borrow();
        let some = list.iter().skip(from as usize).take(count as usize);
        some.map(|t| Choice { text: u16s(t), hint: u16s(&format!("{t}?")), ..Choice::default() }).collect()
    }

    fn offers(&mut self, _index: i32) -> Offers {
        Offers::NONE
    }

    fn why(&mut self, index: i32) -> Option<Why> {
        Some(Why { uses: index, ..Why::default() })
    }

    fn reading_of(&mut self, index: i32) -> Option<Vec<WordReading>> {
        Some(vec![WordReading { text: lossy(&self.at(index)), word: 0, syllables: Vec::new() }])
    }

    fn looked_up(&mut self, index: i32) -> Option<Text> {
        Some(self.at(index))
    }

    // the first one's everywhere
    fn block_scope(&mut self, index: i32) -> Option<BlockScope> {
        Some(if index == 0 { BlockScope::Everywhere } else { BlockScope::UnderCode })
    }
}

struct Filtered {
    session: StrokeFilterSession<'static, 'static, Listing>,
    list: List,
    told: Rc<RefCell<Vec<Action>>>,
}

impl Filtered {
    // x typed; n keeps 养 羊 望 of what it lists
    fn new() -> Self {
        let orders = [("hshpn", "样"), ("hhsh", "王"), ("nphhh", "养"), ("nphhhs", "羊"), ("nzh", "望")];
        let list: List = Rc::new(RefCell::new(vec!["样", "养", "羊", "王", "望"]));
        let told: Rc<RefCell<Vec<Action>>> = Rc::default();
        let inner = Listing { typed: Text::new(), list: list.clone(), told: told.clone() };
        let filter = StrokeFilter::new(Some(strokes(&orders, Box::new(|_| 0.0))), LOOK_AHEAD, 0);
        let mut session = StrokeFilterSession::new(inner, Some(filter), 3);
        session.apply(&Action::key(b'x' as u16));
        Filtered { session, list, told }
    }

    fn stroke(&mut self, c: char) -> Snapshot {
        self.session.apply(&Action::Stroke(c as u16))
    }

    fn last(&self) -> Option<Action> {
        self.told.borrow().last().cloned()
    }
}

#[test]
fn a_candidate_the_session_moved_under_the_strokes_is_picked_where_it_is_now() {
    let mut f = Filtered::new();
    assert_eq!(texts(&f.stroke('n').candidates), ["养", "羊", "望"]);
    f.list.borrow_mut().insert(0, "王");
    assert_eq!(lossy(&f.session.apply(&Action::Pick(1)).commit), "羊");
    assert_eq!(f.last(), Some(Action::Pick(3)));
}

#[test]
fn a_candidate_gone_from_the_session_under_the_strokes_puts_nothing_in_and_the_list_is_made_again() {
    let mut f = Filtered::new();
    f.stroke('n');
    f.list.borrow_mut().retain(|t| *t != "羊");
    let s = f.session.apply(&Action::Pick(1));
    assert_eq!((s.commit.len(), texts(&s.candidates)), (0, vec!["养".into(), "望".into()]));
    assert!(f.session.filtering() && !matches!(f.last(), Some(Action::Pick(_))));
}

#[test]
fn what_is_asked_of_a_kept_candidate_is_asked_of_its_own_place() {
    let mut f = Filtered::new();
    let s = f.stroke('n');
    assert_eq!((texts(&s.hints), s.preedit_marks), (vec!["养?".into(), "羊?".into(), "望?".into()], vec![(1, 1)]));
    assert_eq!(f.session.why(1).expect("a reason").uses, 2);
    assert_eq!(f.session.reading_of(1).expect("a reading")[0].text, "羊");
    assert_eq!(f.session.looked_up(1), Some(u16s("羊")));
    assert_eq!(f.session.block_scope(0), Some(BlockScope::UnderCode));
}

#[test]
fn a_key_ending_the_input_puts_the_kept_first_in_then_its_own_each_ones_deletes_made() {
    let mut f = Filtered::new();
    f.stroke('n');
    let s = f.session.apply(&Action::key(b',' as u16));
    assert_eq!((lossy(&s.commit), s.delete_before, f.session.filtering()), ("养，".into(), 2, false));
}

#[test]
fn with_lone_characters_only_a_backspace_deletes_what_is_typed() {
    let mut f = Filtered::new();
    f.session.apply(&Action::key(b'x' as u16));
    f.session.filter_act(FilterAct::Singles(true));
    let s = f.session.apply(&Action::Backspace);
    assert_eq!((f.last(), lossy(&s.preedit), s.singles_only), (Some(Action::Backspace), "x".into(), true));
}

/// x typed, its candidates taken a piece at a time as pinyin's are: a pick stands for the start till a Backspace takes
/// it back, and the cursor goes back to the piece it is at.
#[derive(Default)]
struct Pieces {
    typed: bool,
    picks: usize,
    back: Option<usize>,
}

impl Pieces {
    fn shown(&self) -> Snapshot {
        let preedit = if self.typed { u16s("x") } else { Text::new() };
        let all = if self.typed { ["样", "养", "羊", "王", "望"].map(u16s).to_vec() } else { Vec::new() };
        Snapshot { total: all.len() as i32, ..Snapshot::new(Text::new(), preedit, all, 0, false, false, true, false) }
    }
}

impl Session for Pieces {
    fn apply(&mut self, action: &Action) -> Snapshot {
        match action {
            Action::Key { .. } => self.typed = true,
            Action::Pick(_) | Action::Select(_) => {
                self.picks = self.back.take().unwrap_or(self.picks) + 1;
            }
            Action::Cursor(at) => self.back = Some(*at as usize),
            Action::Backspace => {
                self.picks = self.back.take().unwrap_or(self.picks.saturating_sub(1));
            }
            _ => {}
        }
        self.shown()
    }

    fn reads(&self, _c: u16) -> bool {
        true
    }

    fn learning(&self) -> bool {
        true
    }

    fn set_learning(&mut self, _on: bool) {}

    fn candidates(&mut self, from: i32, count: i32) -> Vec<Choice> {
        let all = self.shown().candidates.into_iter().skip(from as usize).take(count as usize);
        all.map(|text| Choice { text, ..Choice::default() }).collect()
    }

    fn offers(&mut self, _index: i32) -> Offers {
        Offers::NONE
    }

    fn picks_held(&self) -> usize {
        self.picks
    }

    fn piece_held(&self) -> Option<usize> {
        self.back
    }
}

// @Uat("PY-353")
#[test]
fn an_aux_code_begun_changes_nothing_of_what_picks_used_up() {
    // 养 picked by its stroke n; then, with the code begun or not, (why, what is done, whether n filters again)
    type Done = &'static [Action];
    let rows: [(&str, Done, bool); 3] = [
        ("the pick taken back", &[Action::Select(1), Action::Backspace, Action::Backspace], true),
        ("gone back to and taken back", &[Action::Cursor(0), Action::Backspace], true),
        ("gone back to and picked again", &[Action::Cursor(0), Action::Pick(0), Action::Backspace], false),
    ];
    let done = |aux: bool, actions: Done| {
        let table = Rc::new(AuxTable::parse("养=ab\n羊=cd\n".as_bytes()).unwrap().table);
        let strokes = strokes(&[("hshpn", "样"), ("nphhh", "养")], Box::new(|_| 0.0));
        let filter = StrokeFilter::new(Some(strokes), LOOK_AHEAD, 0).with_mode(StrokeMode::PerChar);
        let mut s = StrokeFilterSession::new(Pieces::default(), Some(filter), 3).with_aux(
            Box::new(move || Some(table.clone())),
            AuxKeys::Letters,
            StrokeMode::Head,
        );
        s.apply(&Action::key(b'x' as u16));
        assert_eq!(texts(&s.apply(&Action::Stroke(b'n' as u16)).candidates), ["养"]);
        assert!(!s.filtering() || s.apply(&Action::Pick(0)).commit.is_empty());
        let mut last = None;
        for a in actions {
            // begun anew before each, but for the Backspace that would only end it
            if aux && !matches!(a, Action::Backspace) {
                assert!(s.filter_act(FilterAct::Aux).aux_code_on);
            }
            last = Some(s.apply(a));
            assert!(!last.as_ref().unwrap().aux_code_on);
        }
        let last = last.expect("something done");
        assert_eq!(s.filtering(), last.candidates.len() == 1, "the list is the one filtered");
        s.filtering()
    };
    agree(rows.iter().map(|&(why, actions, filters)| (why, [false, true].map(|aux| done(aux, actions)), [filters; 2])));
}
