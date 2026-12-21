// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The host keeps the engine's list as fetched and acts by index: an engine that re-orders what it handed out when
//! asked to read on must not make a tap take another word, nor a long press act on one.

use std::sync::{Arc, Mutex, MutexGuard};

use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::runtime::engines::EngineHost;
use youmo_engine::runtime::keyboard::event;
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Action, Choice, Offer, Offers, Snapshot};
use youmo_engine::text::{lossy, u16s};
use youmo_host::host_core::{HostCore, HostSetup};
use youmo_host::host_events::HostEvent;
use youmo_host::input_context::Capability;
use youmo_host::key::Key;
use youmo_host::profile::Profile;

const PAGE: usize = 7;
const STABLE: usize = 39;
const INSERT_AT: usize = 6;
const ALONE: &str = "相反";

/// W0..W99; reading past [STABLE] puts 相反 at [INSERT_AT], everything after moving one on. Pages of 7.
struct Engine {
    list: Vec<String>,
    inserted: bool,
    from: usize,
    committed: Vec<String>,
    // the event, the word at its index, the word the host said was shown
    acted: Vec<(i32, String, String)>,
    firsts: Vec<i32>,
}

impl Engine {
    fn read_until(&mut self, n: usize) {
        if n > STABLE && !self.inserted {
            self.list.insert(INSERT_AT, ALONE.into());
            self.inserted = true;
        }
    }

    fn shown(&mut self) -> Snapshot {
        self.read_until(self.from + PAGE);
        let page = self.list[self.from..self.from + PAGE].iter().map(|w| u16s(w)).collect();
        let mut s = Snapshot::new(Vec::new(), u16s("xftq"), page, 0, self.from > 0, true, true, false);
        s.total = -1;
        s.first = self.from as i32;
        s.actionable = true;
        s
    }
}

#[derive(Clone)]
struct Reordering(Arc<Mutex<Engine>>);

impl EngineHost for Reordering {
    fn event(&mut self, _im: &str, ev: i32, arg: i32, _learning: bool, payload: Option<&Action>) -> Snapshot {
        let mut e = self.0.lock().unwrap();
        let empty = |commit: &str, handled| {
            Snapshot::new(u16s(commit), Vec::new(), Vec::new(), 0, false, false, handled, false)
        };
        match ev {
            event::CHAR => e.shown(),
            event::PAGE_DOWN => {
                e.from += PAGE;
                e.shown()
            }
            event::PICK => {
                let word = e.list[arg as usize].clone();
                e.committed.push(word.clone());
                empty(&word, true)
            }
            event::COMMIT_FIRST => {
                e.firsts.push(arg);
                empty("", true)
            }
            event::PIN | event::BLOCK | event::FORGET => {
                let Some(Action::Shown(said)) = payload else { panic!("the word shown is told: {payload:?}") };
                let word = e.list[arg as usize].clone();
                e.acted.push((ev, word, lossy(said)));
                e.shown()
            }
            _ => empty("", false),
        }
    }

    fn candidates(&mut self, _im: &str, from: i32, count: i32) -> Vec<Choice> {
        let mut e = self.0.lock().unwrap();
        let (from, count) = (from as usize, count as usize);
        e.read_until(from + count);
        e.list.iter().skip(from).take(count).map(|w| Choice { text: u16s(w), ..Default::default() }).collect()
    }

    fn offers(&mut self, _im: &str, _index: i32) -> Offers {
        Offers(Offer::Pin as u32 | Offer::Block as u32 | Offer::Forget as u32)
    }

    fn settings(&mut self, _settings: EngineSettings) {}

    fn learning(&mut self, _im: Option<&str>, _op: &LearningOp) -> LearningResult {
        unreachable!()
    }
}

struct Rig {
    engine: Reordering,
    core: HostCore<'static>,
    log: Vec<HostEvent>,
}

impl Rig {
    fn new() -> Self {
        let list = (0..100).map(|i| format!("W{i}")).collect();
        let engine =
            Engine { list, inserted: false, from: 0, committed: Vec::new(), acted: Vec::new(), firsts: Vec::new() };
        let engine = Reordering(Arc::new(Mutex::new(engine)));
        let listed = HostSetup::new(Profile::default("D")).available;
        let mut setup = HostSetup::new(Profile::load(None, &listed, "Default"));
        setup.first_run = true;
        let mut core = HostCore::new(Box::new(engine.clone()), setup, None);
        core.activate(1);
        core.set_capabilities(Capability::PREEDIT | Capability::COMMIT_STRING_WITH_CURSOR);
        core.focus(true);
        Rig { engine, core, log: Vec::new() }
    }

    fn engine(&self) -> MutexGuard<'_, Engine> {
        self.engine.0.lock().unwrap()
    }

    fn press(&mut self) {
        self.core.send_key(Key::of('x' as i32), false, true, -1, None);
        self.log.extend(self.core.take_events());
    }

    fn bar(&self) -> Vec<String> {
        let list = |e: &HostEvent| match e {
            HostEvent::Candidates { candidates, .. } => Some(candidates.iter().map(|c| lossy(&c.text)).collect()),
            _ => None,
        };
        self.log.iter().rev().find_map(list).expect("a list")
    }

    fn page(&mut self) -> Vec<String> {
        self.log.extend(self.core.take_events());
        let list = |e: &HostEvent| match e {
            HostEvent::Paged { candidates, .. } => Some(candidates.iter().map(|c| lossy(&c.text)).collect()),
            _ => None,
        };
        self.log.iter().rev().find_map(list).expect("a page")
    }

    /// The expanded grid's first load.
    fn expand(&mut self) -> Vec<String> {
        self.core.candidates(5, 144).iter().map(|c| lossy(&c.text)).collect()
    }
}

#[test]
fn a_tap_commits_the_word_it_shows_however_far_the_list_was_read() {
    // control: the bar's own first 16, read to 39, under STABLE
    let mut r = Rig::new();
    r.press();
    assert_eq!(r.bar()[6], "W6");
    assert!(r.core.select(6, "W6"));
    assert_eq!(r.engine().committed, ["W6"]);

    // the grid shows the host's copy: W6 at index 6, no 相反 among what was fetched before
    let mut r = Rig::new();
    r.press();
    let grid = r.expand();
    assert!(r.engine().inserted);
    assert_eq!(grid[1], "W6");
    assert!(!grid[..34].contains(&ALONE.to_string()));
    assert!(r.core.select(6, "W6"));
    assert_eq!(r.engine().committed, ["W6"]);

    // the grid closed again with no key typed: the bar still shows W7 at 7
    let mut r = Rig::new();
    r.press();
    r.expand();
    assert_eq!(r.bar()[7], "W7");
    assert!(r.core.select(7, "W7"));
    assert_eq!(r.engine().committed, ["W7"]);

    // the hardware keyboard's page 2: asking for the next page read past STABLE
    let mut r = Rig::new();
    r.core.set_candidate_paging_mode(1);
    r.press();
    r.core.offset_candidate_page(1);
    assert_eq!(r.page()[0], "W7");
    assert!(r.engine().inserted);
    assert!(r.core.select(0, "W7"));
    assert_eq!(r.engine().committed, ["W7"]);
}

#[test]
fn a_tap_landing_after_a_new_snapshot_is_refused() {
    let mut r = Rig::new();
    r.press();
    r.engine().list.iter_mut().for_each(|w| *w = w.replace('W', "V"));
    r.press();
    assert!(!r.core.select(1, "W1"));
    assert!(r.engine().committed.is_empty());
}

// the offers were asked of index 6: once it holds another word, the act is not done on either
#[test]
fn a_long_press_acts_only_while_its_index_holds_the_word() {
    let mut r = Rig::new();
    r.press();
    r.expand();
    r.core.candidate_actions(6);
    r.core.trigger_candidate_action(6, event::PIN, "W6");
    r.core.act_on_candidate(6, event::BLOCK, "W6");
    assert!(r.engine().acted.is_empty());

    let mut r = Rig::new();
    r.press();
    r.core.candidate_actions(6);
    r.core.trigger_candidate_action(6, event::PIN, "W6");
    assert_eq!(r.engine().acted, [(event::PIN, "W6".to_string(), "W6".to_string())]);
}

#[test]
fn what_is_typed_goes_in_by_the_word_shown_first_wherever_it_is_now() {
    let mut r = Rig::new();
    r.press();
    r.engine().list.insert(0, ALONE.into());
    assert!(r.core.commit_first());
    assert_eq!(r.engine().firsts, [1]);

    // gone from the list: by the first there is, never left untyped
    let mut r = Rig::new();
    r.press();
    r.engine().list.remove(0);
    assert!(r.core.commit_first());
    assert_eq!(r.engine().firsts, [0]);
}
