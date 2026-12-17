// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! An index made off the typing thread: made once for what was asked last, never one asked
//! before.

use std::cell::RefCell;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use youmo_engine::store::{Background, Executor};
use youmo_engine::table::coded_index::{CodedIndex, Indexing, Make, MakeIndex};

/// Runs what it was handed only when told, in any order.
#[derive(Default)]
pub struct Later(Mutex<Vec<Background>>);

impl Executor for Later {
    fn execute(&self, task: Background) -> Result<(), Background> {
        self.0.lock().unwrap().push(task);
        Ok(())
    }
}

impl Later {
    pub fn queued(&self) -> usize {
        self.0.lock().unwrap().len()
    }

    pub fn run(&self, i: usize) {
        let task = self.0.lock().unwrap().remove(i);
        task();
    }

    pub fn run_all(&self) {
        while self.queued() > 0 {
            self.run(0);
        }
    }
}

struct Asked {
    indexing: Indexing<i32>,
    later: Later,
    errors: RefCell<Vec<String>>,
}

impl Asked {
    fn new() -> Asked {
        Asked { indexing: Indexing::default(), later: Later::default(), errors: RefCell::default() }
    }

    fn get(
        &mut self,
        key: i32,
        make: impl FnOnce() -> io::Result<CodedIndex> + Send + 'static,
    ) -> Option<Arc<CodedIndex>> {
        let work = || Make::Sent(Box::new(move |_: &dyn Fn() -> bool| make()));
        let errors = &self.errors;
        let told = |e: io::Error| errors.borrow_mut().push(e.to_string());
        self.indexing.get(key, |a, b| a == b, Some(&self.later), work, &told)
    }
}

fn index() -> io::Result<CodedIndex> {
    Ok(CodedIndex::none())
}

#[test]
fn none_is_there_till_made_and_it_is_made_once_for_what_is_asked() {
    let mut a = Asked::new();
    assert!(a.get(1, index).is_none() && a.get(1, index).is_none());
    assert_eq!(a.later.queued(), 1);
    a.later.run(0);
    let made = a.get(1, || unreachable!()).expect("made");
    assert!(Arc::ptr_eq(&made, &a.get(1, || unreachable!()).unwrap()));
    assert_eq!(a.later.queued(), 0);
}

#[test]
fn one_made_for_what_was_asked_before_is_dropped_however_late_it_comes() {
    let mut a = Asked::new();
    a.get(1, index);
    a.get(2, index);
    a.later.run(1);
    let two = a.get(2, index).expect("made");
    a.later.run(0);
    assert!(Arc::ptr_eq(&two, &a.get(2, index).unwrap()), "the older one never takes its place");
    // asked for again, the first is made anew
    assert!(a.get(1, index).is_none());
    a.later.run(0);
    assert!(a.get(1, index).is_some());
}

#[test]
fn a_make_that_failed_is_told_once_and_not_made_again_till_something_else_is_asked() {
    let mut a = Asked::new();
    a.get(1, || Err(io::Error::other("no")));
    a.later.run(0);
    for _ in 0..2 {
        assert!(a.get(1, index).is_none());
    }
    let errors = a.errors.borrow().clone();
    assert!(errors.len() == 1 && errors[0].ends_with("no"), "{errors:?}");
    assert_eq!(a.later.queued(), 0);
    assert!(a.get(2, index).is_none());
    a.later.run(0);
    assert!(a.get(2, index).is_some());
}

// a merged dictionary takes seconds to code
#[test]
fn a_make_no_longer_asked_for_stops_and_is_dropped_though_its_key_is_asked_again() {
    let mut a = Asked::new();
    a.get(1, || unreachable!("superseded before it ran"));
    a.get(2, index);
    a.get(1, index);
    a.later.run(0);

    // another asked for, then it again, while it runs
    let shared = Arc::new((Mutex::new(Indexing::<i32>::default()), Later::default()));
    let get = |s: &(Mutex<Indexing<i32>>, Later), key, make: MakeIndex| {
        s.0.lock().unwrap().get(key, |a, b| a == b, Some(&s.1), || Make::Sent(make), &|e| panic!("{e}"))
    };
    let (inside, stopped) = (shared.clone(), Arc::new(AtomicBool::new(false)));
    let told = stopped.clone();
    get(
        &shared,
        1,
        Box::new(move |still| {
            for key in [2, 1] {
                get(&inside, key, Box::new(|_| index()));
            }
            told.store(!still(), SeqCst);
            index()
        }),
    );
    shared.1.run(0);
    assert!(stopped.load(SeqCst));
    assert!(get(&shared, 1, Box::new(|_| index())).is_none(), "what it had made is no one's");
}

#[test]
fn one_made_in_place_is_there_at_once() {
    let mut indexing = Indexing::<i32>::default();
    let make = || Make::Here(Box::new(|_: &dyn Fn() -> bool| index()));
    assert!(indexing.get(1, |a, b| a == b, None, make, &|e| panic!("{e}")).is_some());
}
