// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! HostCoreContractTest (ime-core) on the Rust HostCore, against the same fake engine host, the expected values
//! Kotlin's. Not here: an engine out of memory and one that cannot load (a JVM `Error`, a null snapshot: neither
//! exists in Rust), the output-filter and plug-in temp mode cases (Kotlin's `HostModules` plug-ins; Rust's modules
//! are fixed, their filters in tests/chinese_modules.rs), `persistConf` (`HostServices`; here `with_modules`).

use std::sync::{Arc, Mutex};

use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::runtime::engines::EngineHost;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::{AGAIN, INK, LOOKUP, RECALL, STROKES, event};
use youmo_engine::runtime::settings::EngineSettings;
use youmo_engine::session::{Action, Choice, Offer, Offers, Snapshot};
use youmo_engine::text::u16s;
use youmo_host::host_core::{GROUP_INFO_DELAY, HostCore, HostSetup, INFO_MILLIS};
use youmo_host::host_events::{HostEvent, Persist};
use youmo_host::im_group::KEYBOARD_US;
use youmo_host::input_context::Capability;
use youmo_host::input_contexts::SwitchReason;
use youmo_host::key::{Key, KeyStates, KeySyms, UNICODE};
use youmo_host::key_router::GLIDE_CHAR;
use youmo_host::panel::LayoutHint;
use youmo_host::profile::Profile;

type Answer = Box<dyn FnMut(i32) -> Snapshot + Send>;

struct State {
    calls: Vec<String>,
    answer: Answer,
    fails: bool,
    all: Vec<String>,
    offered: Offers,
    fetches: Vec<(i32, i32)>,
}

#[derive(Clone)]
struct Fake(Arc<Mutex<State>>);

impl EngineHost for Fake {
    fn event(&mut self, im: &str, ev: i32, arg: i32, learning: bool, _payload: Option<&Action>) -> Snapshot {
        let mut s = self.0.lock().unwrap();
        s.calls.push(format!("{im} {ev} {arg}{}", if learning { "" } else { " nolearn" }));
        if s.fails {
            drop(s);
            panic!("boom");
        }
        (s.answer)(ev)
    }
    fn candidates(&mut self, _im: &str, from: i32, count: i32) -> Vec<Choice> {
        let mut s = self.0.lock().unwrap();
        s.fetches.push((from, count));
        s.all
            .iter()
            .skip(from as usize)
            .take(count as usize)
            .map(|c| Choice { text: u16s(c), ..Default::default() })
            .collect()
    }
    fn offers(&mut self, _im: &str, _index: i32) -> Offers {
        self.0.lock().unwrap().offered
    }
    fn settings(&mut self, _settings: EngineSettings) {
        self.0.lock().unwrap().calls.push("settings".into());
    }
    fn learning(&mut self, _im: Option<&str>, _op: &LearningOp) -> LearningResult {
        unreachable!()
    }
}

fn snap(commit: &str, preedit: &str, candidates: &[&str]) -> Snapshot {
    let mut s = Snapshot::new(
        u16s(commit),
        u16s(preedit),
        candidates.iter().map(|c| u16s(c)).collect(),
        0,
        false,
        false,
        true,
        false,
    );
    s.cursor = -1;
    s
}

fn unhandled() -> Snapshot {
    let mut s = snap("", "", &[]);
    s.handled = false;
    s
}

/// What a CHAR answers; any other event an empty handled snapshot.
fn on_char(s: Snapshot) -> Answer {
    Box::new(move |e| if e == event::CHAR { s.clone() } else { snap("", "", &[]) })
}

fn text(t: &[u16]) -> String {
    String::from_utf16(t).unwrap()
}

fn listed() -> Vec<String> {
    HostSetup::new(Profile::default("D")).available
}

struct T {
    core: HostCore<'static>,
    fake: Fake,
    log: Vec<HostEvent>,
    persisted: Vec<Persist>,
}

const CAPS: i64 = Capability::PREEDIT | Capability::CLIENT_UNFOCUS_COMMIT | Capability::COMMIT_STRING_WITH_CURSOR;

impl T {
    fn with(setup: impl FnOnce(&mut HostSetup)) -> Self {
        let fake = Fake(Arc::new(Mutex::new(State {
            calls: Vec::new(),
            answer: Box::new(|_| snap("", "", &[])),
            fails: false,
            all: Vec::new(),
            offered: Offers::NONE,
            fetches: Vec::new(),
        })));
        let mut s = HostSetup::new(Profile::load(None, &listed(), "Default"));
        s.first_run = true;
        setup(&mut s);
        let mut t =
            Self { core: HostCore::new(Box::new(fake.clone()), s, None), fake, log: Vec::new(), persisted: Vec::new() };
        t.pull();
        t
    }

    fn new() -> Self {
        Self::with(|_| {})
    }

    fn pull(&mut self) {
        for e in self.core.take_events() {
            if let HostEvent::Persist(p) = &e {
                self.persisted.push(p.clone());
            }
            self.log.push(e);
        }
    }

    /// Kotlin's `core.log()`: the events from here on.
    fn mark(&mut self) {
        self.pull();
        self.log.clear();
    }

    fn open(&mut self) {
        self.open_with(CAPS);
    }

    fn open_with(&mut self, caps: i64) {
        self.core.activate(1);
        self.core.set_capabilities(caps);
        self.core.focus(true);
        // the first run's new list shows the name 30 ms on: past it, and hidden
        self.core.advance(2 * INFO_MILLIS);
        self.pull();
    }

    fn answer(&self, a: Answer) {
        self.fake.0.lock().unwrap().answer = a;
    }

    fn calls(&self) -> Vec<String> {
        self.fake.0.lock().unwrap().calls.clone()
    }

    fn last_call(&self) -> String {
        self.calls().last().cloned().unwrap_or_default()
    }

    fn key(&mut self, key: Key, release: bool, is_virtual: bool, timestamp: i32) -> bool {
        let r = self.core.send_key(key, release, is_virtual, timestamp, None);
        self.pull();
        r
    }

    fn press(&mut self, c: char) -> bool {
        self.key(Key::of(c as i32), false, true, -1)
    }

    fn hard(&mut self, sym: i32) -> bool {
        self.key(Key::of(sym), false, false, -1)
    }

    fn panels(&self) -> Vec<(String, String, bool)> {
        self.log
            .iter()
            .filter_map(|e| match e {
                HostEvent::InputPanel { preedit, aux_up, code, .. } => {
                    Some((text(&preedit.text()), text(&aux_up.text()), *code))
                }
                _ => None,
            })
            .collect()
    }

    fn last_panel(&self) -> (String, String, bool) {
        self.panels().pop().unwrap()
    }

    fn last_total(&self) -> i32 {
        self.log
            .iter()
            .rev()
            .find_map(|e| if let HostEvent::Candidates { total, .. } = e { Some(*total) } else { None })
            .unwrap()
    }

    fn commits(&self) -> Vec<String> {
        self.log.iter().filter_map(|e| if let HostEvent::Commit(t, _) = e { Some(text(t)) } else { None }).collect()
    }

    fn count(&self, f: impl Fn(&HostEvent) -> bool) -> usize {
        self.log.iter().filter(|e| f(e)).count()
    }

    /// Kotlin's `typed`: a code whose list is `all`, `shown` of them on the page from `first`.
    fn typed(&mut self, all: &[&str], shown: usize, total: Option<i32>, first: usize) {
        let all: Vec<String> = all.iter().map(|s| s.to_string()).collect();
        let page: Vec<String> = all.iter().skip(first).take(shown).cloned().collect();
        let total = total.unwrap_or(all.len() as i32);
        self.fake.0.lock().unwrap().all = all;
        self.answer(Box::new(move |e| {
            if e == event::CHAR || e == event::PAGE_DOWN {
                let p: Vec<&str> = page.iter().map(String::as_str).collect();
                let mut s = snap("", "a", &p);
                s.total = total;
                s.first = first as i32;
                s.actionable = true;
                s
            } else {
                snap("", "", &[])
            }
        }));
        self.press('a');
    }

    fn saved_group(&self) -> Option<Vec<String>> {
        self.persisted.iter().rev().find_map(|p| match p {
            Persist::ProfileChanged(p) => Some(p.current_group().input_methods),
            _ => None,
        })
    }

    fn saved_default(&self) -> Option<String> {
        self.persisted.iter().rev().find_map(|p| match p {
            Persist::ProfileChanged(p) => Some(p.current().default_input_method.clone()),
            _ => None,
        })
    }
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

// @Uat("SET-03")
#[test]
fn first_run_is_the_default_group_pinyin_first_keyboard_us_default_and_saved() {
    let first_run = |available: Vec<String>, expected: Vec<String>| {
        let t = T::with(|setup| {
            setup.profile = Profile::load(None, &available, "Default");
            setup.available = available.clone();
        });
        assert_eq!(expected, t.core.contexts.group.input_methods);
        assert_eq!(KEYBOARD_US, t.core.contexts.group.default_input_method);
        // saved when it changed the default profile (the keyboard alone is that profile)
        assert_eq!(expected.contains(&im::PINYIN.to_string()).then(|| expected.clone()), t.saved_group());
    };
    first_run(listed(), s(&[im::PINYIN, KEYBOARD_US]));
    // HostCore's init puts pinyin first only when the engines list it (F4199)
    first_run(listed().into_iter().filter(|n| n != im::PINYIN).collect(), s(&[KEYBOARD_US]));
}

#[test]
fn a_later_run_keeps_the_profile_as_it_is() {
    let t = T::with(|setup| {
        setup.profile =
            Profile::load(Some(&Profile::default("Default").text()), &s(&[KEYBOARD_US, im::PINYIN]), "Default");
        setup.first_run = false;
    });
    assert_eq!(s(&[KEYBOARD_US]), t.core.contexts.group.input_methods);
    assert!(t.persisted.is_empty());
}

#[test]
fn focus_activates_the_input_method_resetting_the_session_and_tells_the_app() {
    let mut t = T::new();
    t.mark();
    t.open();
    assert_eq!(format!("{} {} 0", im::PINYIN, event::RESET), t.last_call());
    assert_eq!(HostEvent::InputMethodChanged(im::PINYIN.into()), t.log[0]);
}

#[test]
fn a_commit_goes_out_before_the_panel_that_clears_its_preedit_the_panel_once() {
    let mut t = T::new();
    t.open();
    t.answer(on_char(snap("你", "", &[])));
    t.mark();
    assert!(t.press('a'));
    assert_eq!(HostEvent::Commit(u16s("你"), -1), t.log[0]);
    assert_eq!(1, t.count(|e| matches!(e, HostEvent::InputPanel { .. })));
    assert!(t.log.iter().position(|e| matches!(e, HostEvent::InputPanel { .. })).unwrap() > 0);
}

#[test]
fn a_pinyin_code_shows_above_the_candidates_englishs_word_in_the_app_underlined() {
    let mut t = T::new();
    t.open();
    t.answer(on_char(snap("", "ni", &["你"])));
    t.mark();
    t.press('n');
    assert_eq!("ni", t.last_panel().0);
    assert_eq!(0, t.count(|e| matches!(e, HostEvent::ClientPreedit(_))));
    t.core.set_current_input_method(KEYBOARD_US);
    t.answer(on_char(snap("", "he", &["hello"])));
    t.press('h');
    let client = t
        .log
        .iter()
        .rev()
        .find_map(|e| if let HostEvent::ClientPreedit(f) = e { Some(f.clone()) } else { None })
        .unwrap();
    assert_eq!("he", text(&client.text()));
    assert_eq!(1 << 3, client.flags[0]);
}

#[test]
fn the_sessions_code_is_flagged_as_the_code_the_app_may_write_into_the_field_nothing_else_is() {
    let mut t = T::new();
    t.open();
    t.answer(on_char(snap("", "ni hao", &["你好"])));
    t.mark();
    t.press('n');
    let code = t.last_panel();
    t.answer(on_char(snap("你好", "", &[])));
    t.press('1');
    let cleared = t.last_panel();
    t.core.set_current_input_method(KEYBOARD_US);
    t.answer(on_char(snap("", "he", &["hello"])));
    t.mark();
    t.press('h');
    assert!(code.2);
    assert_eq!("ni hao", code.0);
    assert!(!cleared.2, "nothing left to type: no code");
    assert!(t.panels().iter().all(|p| !p.2), "English's word is the app's preedit, never the code");
}

#[test]
fn an_untaken_key_is_handed_back_release_too() {
    let mut t = T::new();
    t.open();
    t.answer(Box::new(|_| unhandled()));
    t.mark();
    assert!(!t.key(Key::of(KeySyms::RETURN), false, false, 5));
    t.key(Key::of(KeySyms::RETURN), true, false, 6);
    let keys: Vec<&HostEvent> = t.log.iter().filter(|e| matches!(e, HostEvent::Key { .. })).collect();
    let k = |up, timestamp| HostEvent::Key { sym: KeySyms::RETURN, states: 0, unicode: 0x0d, up, timestamp };
    assert_eq!(vec![&k(false, 5), &k(true, 6)], keys);
}

#[test]
fn an_unfocused_context_hands_every_key_back() {
    let mut t = T::new();
    t.core.activate(1);
    t.mark();
    assert!(!t.press('a'));
    assert_eq!(1, t.count(|e| matches!(e, HostEvent::Key { .. })));
    assert!(t.calls().is_empty());
}

#[test]
fn shortcuts_are_the_apps() {
    let mut t = T::new();
    t.open();
    let n = t.calls().len();
    assert!(!t.key(Key::new('C' as i32, KeyStates::CTRL), false, false, -1));
    assert_eq!(n, t.calls().len());
}

#[test]
fn keys_map_to_their_events_keypad_apart_controls_as_other() {
    let mut t = T::new();
    t.open();
    t.answer(Box::new(|_| unhandled()));
    for sym in [KeySyms::BACKSPACE, KeySyms::KP_0 + 2, KeySyms::TAB, KeySyms::PAGE_DOWN] {
        t.hard(sym);
    }
    let calls = t.calls();
    let tail: Vec<&str> = calls[calls.len() - 4..].iter().map(|c| c.split_once(' ').unwrap().1).collect();
    let want = [
        format!("{} 0", event::BACKSPACE),
        format!("{} {}", event::KEYPAD, '2' as i32),
        format!("{} {}", event::OTHER, KeySyms::TAB),
        format!("{} 0", event::PAGE_DOWN),
    ];
    assert_eq!(want.to_vec(), tail);
}

#[test]
fn hardware_minus_and_equal_turn_pages_only_while_typing() {
    let mut t = T::new();
    t.open();
    t.answer(on_char(snap("", "ni", &["你"])));
    let after = |t: &T| t.last_call().split_once(' ').unwrap().1.to_string();
    t.hard(KeySyms::MINUS);
    assert_eq!(format!("{} {}", event::CHAR, '-' as i32), after(&t));
    t.hard(KeySyms::EQUAL);
    assert_eq!(format!("{} 0", event::PAGE_DOWN), after(&t));
    t.key(Key::of(KeySyms::EQUAL), false, true, -1);
    assert_eq!(format!("{} {}", event::CHAR, '=' as i32), after(&t));
}

#[test]
fn english_that_suggests_nothing_tells_the_session_what_the_screen_key_typed_none_in_a_password() {
    let mut t = T::new();
    t.open_with(Capability::PREEDIT | Capability::NO_SPELL_CHECK);
    t.core.set_current_input_method(KEYBOARD_US);
    assert!(!t.press('a'));
    assert_eq!(format!("keyboard-us {} {}", event::TYPED, 'a' as i32), t.last_call());
    t.hard('a' as i32);
    assert_eq!(format!("keyboard-us {} 0", event::ENTER), t.last_call());
    // a glide is swallowed, and the key after it is the session's
    assert!(t.key(Key::of(UNICODE | GLIDE_CHAR), false, false, -1));
    t.press('.');
    assert_eq!(format!("keyboard-us {} {}", event::CHAR, '.' as i32), t.last_call());
}

#[test]
fn english_that_suggests_nothing_lets_no_code_sent_for_no_key_through() {
    let mut t = T::new();
    t.open_with(Capability::NO_SPELL_CHECK);
    t.core.set_current_input_method(KEYBOARD_US);
    for code in [INK, RECALL, AGAIN, LOOKUP, STROKES.0, STROKES.1 - 1] {
        assert!(t.key(Key::of(UNICODE | code), false, false, -1), "{code:x}");
    }
}

#[test]
fn a_nine_keys_letter_commits_itself_in_its_case() {
    let mut t = T::new();
    t.open_with(Capability::NO_SPELL_CHECK);
    t.core.set_current_input_method(KEYBOARD_US);
    t.mark();
    assert!(t.key(Key::of(UNICODE | (0xF0060 + 26 + 1)), false, false, -1));
    assert_eq!(vec!["B"], t.commits());
}

#[test]
fn learning_is_off_in_a_sensitive_field() {
    // 无痕 and a shown password come as sensitive, a terminal as one too, a password field as a password
    for flags in [Capability::SENSITIVE, Capability::TERMINAL | Capability::SENSITIVE, Capability::PASSWORD] {
        let mut t = T::new();
        t.open_with(flags);
        assert!(t.last_call().ends_with("nolearn"), "{flags}: {}", t.last_call());
    }
}

#[test]
fn a_failing_session_clears_the_panel_is_reset_and_one_failing_reset_is_not_reset_again() {
    let mut t = T::new();
    t.open();
    t.answer(Box::new(|_| snap("", "ni", &["你"])));
    t.press('n');
    t.fake.0.lock().unwrap().fails = true;
    assert!(!t.press('i'));
    assert!(t.core.is_empty());
    // dropped, as the panel is: nothing put in (handwriting's written text with the rest)
    assert_eq!(format!("{} {} {}", im::PINYIN, event::RESET, event::RESET_DROP), t.last_call());
    let n = t.calls().len();
    t.press('i');
    // the reset failed too: this time only the key
    assert_eq!(n + 1, t.calls().len());
}

#[test]
fn deactivating_an_unknown_uid_leaves_the_focused_context_as_it_is() {
    let mut t = T::new();
    // no CLIENT_UNFOCUS_COMMIT: a focus out would commit the client preedit
    t.open_with(Capability::PREEDIT);
    t.answer(Box::new(|_| snap("", "ni", &["你"])));
    t.press('n');
    t.mark();
    let calls = t.calls().len();
    t.core.deactivate(99);
    t.pull();
    assert!(t.commits().is_empty());
    assert_eq!(calls, t.calls().len());
    let focused = t.core.contexts.focused().unwrap();
    assert!(t.core.contexts.get(focused).unwrap().has_focus);
    assert!(t.core.contexts.active().is_some());
}

fn cs(range: std::ops::RangeInclusive<i32>) -> Vec<String> {
    range.map(|i| format!("c{i}")).collect()
}

fn strs(v: &[String]) -> Vec<&str> {
    v.iter().map(String::as_str).collect()
}

#[test]
fn the_bulk_list_sends_the_first_16_fetched_a_chunk_at_a_time() {
    let mut t = T::new();
    t.open();
    t.mark();
    t.typed(&strs(&cs(1..=40)), 5, None, 0);
    let (total, n) = t
        .log
        .iter()
        .rev()
        .find_map(|e| match e {
            HostEvent::Candidates { total, candidates, .. } => Some((*total, candidates.len())),
            _ => None,
        })
        .unwrap();
    assert_eq!((40, 16), (total, n));
    assert_eq!(vec![(5, Action::SHOWN_CHUNK)], t.fake.0.lock().unwrap().fetches);
    let got: Vec<String> = t.core.candidates(19, 8).iter().map(|c| text(&c.text)).collect();
    assert_eq!(cs(20..=27), got);
}

#[test]
fn an_uncounted_list_asks_till_a_chunk_runs_short() {
    let mut t = T::new();
    t.open();
    t.mark();
    t.typed(&strs(&cs(1..=10)), 5, Some(-1), 0);
    assert_eq!(10, t.last_total());
}

#[test]
fn those_before_the_page_are_fetched_once_from_the_first() {
    let mut t = T::new();
    t.open();
    t.typed(&strs(&cs(1..=20)), 5, None, 5);
    let first = t.core.candidates(0, 1);
    assert_eq!(vec!["c1".to_string()], first.iter().map(|c| text(&c.text)).collect::<Vec<_>>());
    t.core.candidates(0, 3);
    assert_eq!(1, t.fake.0.lock().unwrap().fetches.iter().filter(|f| f.0 == 0).count());
}

#[test]
fn the_paged_window_shows_the_page_labels_by_number_and_turns_while_composing() {
    let mut t = T::new();
    t.open();
    t.core.set_candidate_paging_mode(1);
    t.mark();
    t.typed(&strs(&cs(1..=10)), 5, None, 0);
    let Some(HostEvent::Paged { candidates, cursor_index, has_prev, has_next, layout_hint, .. }) =
        t.log.iter().rev().find(|e| matches!(e, HostEvent::Paged { .. })).cloned()
    else {
        panic!("{:?}", t.log)
    };
    assert_eq!(LayoutHint::NotSet, layout_hint);
    assert_eq!(s(&["1", "2", "3", "4", "5"]), candidates.iter().map(|c| text(&c.label)).collect::<Vec<_>>());
    assert_eq!(0, cursor_index);
    assert!(has_next);
    assert!(!has_prev);
    t.core.offset_candidate_page(1);
    assert_eq!(format!("{} {} 0", im::PINYIN, event::PAGE_DOWN), t.last_call());
}

#[test]
fn the_long_press_menu_asks_the_session_and_acts_only_on_the_candidate_it_was_asked_for() {
    let mut t = T::new();
    t.open();
    t.typed(&["你", "拟"], 5, None, 0);
    let offer = |t: &T, o: Offers| t.fake.0.lock().unwrap().offered = o;
    offer(&t, Offers(Offer::Forget as u32 | Offer::DeletePhrase as u32));
    assert_eq!(
        vec![(event::FORGET, "Forget word".to_string()), (event::UNPIN, "Delete from custom phrase".to_string())],
        t.core.candidate_actions(0)
    );
    let forgot = |t: &T| t.last_call().contains(&format!(" {} ", event::FORGET));
    // asked of 0, triggered on 1: dropped
    t.core.trigger_candidate_action(1, event::FORGET, "拟");
    assert!(!forgot(&t));
    // the session no longer offers it: dropped
    offer(&t, Offers::NONE);
    t.core.trigger_candidate_action(0, event::FORGET, "你");
    assert!(!forgot(&t));
    offer(&t, Offers::of(Offer::Forget));
    t.core.candidate_actions(0);
    t.core.trigger_candidate_action(0, event::FORGET, "你");
    assert_eq!(format!("{} {} 0", im::PINYIN, event::FORGET), t.last_call());
}

// @Uat("HK-10")
#[test]
fn a_switch_commits_what_was_typed_activates_the_new_one_tells_the_app_shows_its_name_a_second() {
    let mut t = T::new();
    t.open();
    t.mark();
    t.core.toggle();
    t.pull();
    let calls = t.calls();
    let want = [
        format!("{} {} 0", im::PINYIN, event::ENTER),
        format!("{} {} 0", im::PINYIN, event::RESET),
        format!("keyboard-us {} 0", event::RESET),
    ];
    assert_eq!(want.to_vec(), calls[calls.len() - 3..].to_vec());
    assert!(t.log.contains(&HostEvent::SwitchInputMethod(SwitchReason::Trigger, im::PINYIN.into())));
    assert_eq!("En", t.last_panel().1);
    t.core.advance(INFO_MILLIS);
    t.pull();
    assert_eq!("", t.last_panel().1);
}

#[test]
fn a_key_press_hides_the_name_a_release_does_not() {
    let mut t = T::new();
    t.open();
    t.answer(Box::new(|_| unhandled()));
    t.core.toggle();
    t.mark();
    t.key(Key::of(KeySyms::RETURN), true, false, -1);
    assert_eq!(0, t.count(|e| matches!(e, HostEvent::InputPanel { .. })));
    t.hard(KeySyms::RETURN);
    assert_eq!("", t.last_panel().1);
}

#[test]
fn switch_input_method_makes_it_the_default_and_saves_it_as_enumerate_does_set_current_keeps_it_to_the_field() {
    let mut t = T::new();
    t.open();
    t.core.set_input_methods(&s(&[im::PINYIN, im::WUBI, KEYBOARD_US]));
    assert_ne!(im::WUBI, t.core.contexts.group.default_input_method);
    t.core.set_current_input_method(KEYBOARD_US);
    t.core.switch_input_method(im::WUBI);
    t.pull();
    assert_eq!(im::WUBI, t.core.current_input_method());
    assert_eq!(im::WUBI, t.core.contexts.group.default_input_method);
    assert_eq!(Some(im::WUBI.to_string()), t.saved_default());
    t.core.set_current_input_method(KEYBOARD_US);
    assert_eq!(KEYBOARD_US, t.core.current_input_method());
    assert_eq!(im::WUBI, t.core.contexts.group.default_input_method);
    t.core.switch_input_method(im::WUBI);
    t.core.switch_input_method(KEYBOARD_US);
    t.pull();
    assert_eq!(Some(KEYBOARD_US.to_string()), t.saved_default());
    // the first is the inactive state, the default left
    t.core.switch_input_method(im::PINYIN);
    assert_eq!(im::PINYIN, t.core.current_input_method());
    assert_eq!(KEYBOARD_US, t.core.contexts.group.default_input_method);
}

#[test]
fn a_tap_no_one_takes_in_englishs_composing_text_commits_it_then_resets() {
    let mut t = T::new();
    t.open();
    t.core.set_input_methods(&s(&[im::PINYIN, im::ENGLISH, KEYBOARD_US]));
    t.core.set_current_input_method(im::ENGLISH);
    t.answer(Box::new(|e| if e == event::CHAR { snap("", "你", &[]) } else { unhandled() }));
    t.press('a');
    t.mark();
    t.core.move_cursor(0);
    t.pull();
    assert!(t.log.contains(&HostEvent::Commit(u16s("你"), -1)), "{:?} {:?}", t.log, t.calls());
    assert!(t.last_call().starts_with(&format!("{} {} 0", im::ENGLISH, event::RESET)), "{:?}", t.calls());
}

#[test]
fn a_password_fields_switch_ends_the_old_input_method_under_the_old_flags_starts_the_new_under_the_new() {
    let of = |calls: &[String], im: &str| -> Vec<String> {
        calls.iter().filter(|c| c.starts_with(&format!("{im} "))).cloned().collect()
    };
    // each row its own core: the way out starts from a password field set up here, not by the row before
    let calls = |from: i64, to: i64| {
        let mut t = T::new();
        t.open();
        if from != 0 {
            t.core.set_capabilities(from);
        }
        t.fake.0.lock().unwrap().calls.clear();
        t.core.set_capabilities(to);
        t.calls()
    };
    // into one: the plain field's text learns, not "nolearn" under the password's flags
    let c = calls(0, Capability::PASSWORD);
    let enters: Vec<&String> = c.iter().filter(|c| c.split(' ').nth(1) == Some(&event::ENTER.to_string())).collect();
    assert_eq!(vec![&format!("{} {} 0", im::PINYIN, event::ENTER)], enters, "{c:?}");
    assert!(of(&c, im::PINYIN).iter().all(|c| !c.ends_with(" nolearn")), "{c:?}");
    // out of one: what was typed in the password field is never learnt; pinyin comes back learning
    let c = calls(Capability::PASSWORD, 0);
    assert!(of(&c, KEYBOARD_US).iter().all(|c| c.ends_with(" nolearn")), "{c:?}");
    let pinyin = of(&c, im::PINYIN);
    assert!(pinyin.contains(&format!("{} {} 0", im::PINYIN, event::RESET)), "{c:?}");
    assert!(pinyin.iter().all(|c| !c.ends_with(" nolearn")), "{c:?}");
}

#[test]
fn a_password_field_switches_without_the_name_or_a_switch_event() {
    let mut t = T::new();
    t.open();
    t.mark();
    t.core.set_capabilities(Capability::PASSWORD);
    t.pull();
    assert_eq!(KEYBOARD_US, t.core.current_input_method());
    assert_eq!(0, t.count(|e| matches!(e, HostEvent::SwitchInputMethod(..))));
    assert!(t.panels().iter().all(|p| p.1.is_empty()));
    assert_eq!(None, t.core.next_due());
}

#[test]
fn what_is_typed_in_a_password_with_another_input_method_shows_above_is_never_learnt_nor_kept_after() {
    let mut t = T::new();
    t.open();
    t.core.set_capabilities(CAPS | Capability::PASSWORD);
    t.mark();
    t.persisted.clear();
    t.fake.0.lock().unwrap().calls.clear();
    t.core.switch_input_method(im::PINYIN);
    t.pull();
    // a choice, so its name and the event that brings the keyboard up; nothing of it saved
    assert_eq!(1, t.count(|e| matches!(e, HostEvent::SwitchInputMethod(SwitchReason::Other, _))));
    assert_eq!("拼", t.last_panel().1);
    t.answer(on_char(snap("", "ni", &["你"])));
    t.press('n');
    assert_eq!(("ni".to_string(), true), (t.last_panel().0, t.last_panel().2));
    assert_eq!(0, t.count(|e| matches!(e, HostEvent::ClientPreedit(p) if !p.is_empty())));
    // 清除 cannot type it again
    assert_eq!(None, t.core.clear_typed(|_| None).unwrap().keys);
    t.press('n');
    t.core.set_capabilities(CAPS | Capability::PASSWORD);
    t.pull();
    assert_eq!(KEYBOARD_US, t.core.current_input_method());
    assert_eq!("", t.last_panel().0);
    let calls = t.calls();
    assert!(calls.iter().filter(|c| !c.starts_with("settings")).all(|c| c.ends_with(" nolearn")), "{calls:?}");
    assert!(t.persisted.is_empty(), "{:?}", t.persisted);
}

#[test]
fn englishs_word_is_no_composing_text_in_a_password() {
    let mut t = T::new();
    t.core.configure(&Default::default());
    t.open_with(CAPS | Capability::PASSWORD);
    t.answer(Box::new(|_| snap("", "pass", &["pass"])));
    t.mark();
    t.press('s');
    assert_eq!(0, t.count(|e| matches!(e, HostEvent::ClientPreedit(p) if !p.is_empty())));
}

#[test]
fn a_new_list_switches_the_focused_context_without_a_switch_event_its_name_after_30_ms_saved() {
    let mut t = T::new();
    t.open();
    t.mark();
    t.persisted.clear();
    let list = s(&[im::WUBI, im::PINYIN, KEYBOARD_US]);
    t.core.set_input_methods(&list);
    t.pull();
    assert_eq!(0, t.count(|e| matches!(e, HostEvent::SwitchInputMethod(..))));
    assert_eq!(format!("{} {} 0", im::WUBI, event::RESET), t.last_call());
    t.core.advance(GROUP_INFO_DELAY);
    t.pull();
    assert_eq!("五", t.last_panel().1);
    assert_eq!(1, t.persisted.len());
    assert_eq!(Some(list), t.saved_group());
}

#[test]
fn the_name_overlay_can_be_turned_off() {
    let mut t = T::with(|s| s.show_input_method_information = false);
    t.open();
    t.core.toggle();
    assert!(t.core.is_empty());
    assert_eq!(None, t.core.next_due());
}

#[test]
fn the_name_goes_as_its_field_is_left() {
    type Leave = fn(&mut T);
    // a second on, the field that showed it is no longer the active one and its empty panel goes nowhere
    let leave: [(&str, Leave); 5] = [
        ("the field left", |t| t.core.focus(false)),
        ("its app unbound", |t| t.core.deactivate(1)),
        ("both", |t| {
            t.core.focus(false);
            t.core.deactivate(1);
        }),
        ("another app bound first", |t| {
            t.core.activate(2);
            t.core.focus(true);
            t.core.deactivate(1);
        }),
        ("another app bound, its field later", |t| {
            t.core.activate(2);
            t.core.deactivate(1);
            t.core.focus(true);
        }),
    ];
    for (how, leave) in leave {
        let mut t = T::new();
        t.open();
        // as the engine's reset answers with nothing on show: no panel of its own
        t.answer(Box::new(|_| unhandled()));
        t.core.toggle();
        t.pull();
        assert_ne!("", t.last_panel().1, "{how}");
        leave(&mut t);
        t.core.advance(2 * INFO_MILLIS);
        t.pull();
        assert_eq!("", t.last_panel().1, "{how}");
        t.core.activate(1);
        t.core.focus(true);
        t.pull();
        assert_eq!("", t.last_panel().1, "{how}, and come back to");
    }
}

#[test]
fn focus_out_resets_the_engine_without_committing() {
    let mut t = T::new();
    t.open();
    t.core.focus(false);
    assert_eq!(format!("{} {} 0", im::PINYIN, event::RESET), t.last_call());
    assert!(!t.calls().iter().any(|c| c.contains(&format!(" {} ", event::ENTER))));
}

/// KB-60.
#[test]
fn an_app_unbound_clears_the_panel_its_focus_out_dropped_before_no_context_is_active() {
    // a switch from recents unbinds the app before its field finishes: deactivate, not a focus out, ends its input
    let mut t = T::new();
    t.open();
    t.answer(on_char(snap("", "ni", &["你"])));
    t.press('n');
    // a reset with nothing on show answers unhandled: the new field's empty panel is not sent again
    t.answer(Box::new(|_| unhandled()));
    t.mark();
    t.core.deactivate(1);
    t.core.activate(2);
    t.core.focus(false);
    t.core.focus(true);
    t.pull();
    assert_eq!("", t.last_panel().0);
    assert_eq!(0, t.last_total());
}

#[test]
fn another_app_bound_before_the_focused_one_unbound_gets_an_empty_panel_once() {
    let mut t = T::new();
    t.open();
    t.answer(on_char(snap("", "ni", &["你"])));
    t.press('n');
    t.answer(Box::new(|_| unhandled()));
    t.mark();
    t.core.activate(2);
    t.core.focus(true);
    t.core.deactivate(1);
    t.pull();
    let panels = t.panels();
    assert_eq!(1, panels.len(), "{:?}", t.log);
    assert_eq!("", panels[0].0);
    assert_eq!(0, t.last_total());
}

#[test]
fn an_app_unbound_after_the_next_one_bound_leaves_no_code_before_that_ones_field_opens() {
    let mut t = T::new();
    t.open();
    t.answer(on_char(snap("", "ni", &["你"])));
    t.press('n');
    t.answer(Box::new(|_| unhandled()));
    t.mark();
    t.core.activate(2);
    t.core.deactivate(1);
    t.core.focus(true);
    t.pull();
    assert_eq!("", t.last_panel().0);
    assert_eq!(0, t.last_total());
}

#[test]
fn an_unbind_arriving_after_the_next_apps_bind_leaves_that_app_focused_its_keys_typed() {
    let mut t = T::new();
    t.open();
    t.core.activate(2);
    t.core.focus(true);
    t.core.deactivate(1);
    t.answer(on_char(snap("", "n", &["你"])));
    t.mark();
    assert!(t.press('n'));
    assert_eq!(0, t.count(|e| matches!(e, HostEvent::Key { .. })));
    assert_eq!("n", t.last_panel().0);
}

#[test]
fn without_client_unfocus_commit_the_client_preedit_is_committed_on_focus_out() {
    let mut t = T::new();
    t.open_with(Capability::PREEDIT);
    t.core.set_current_input_method(KEYBOARD_US);
    t.answer(on_char(snap("", "he", &["hello"])));
    t.press('h');
    t.mark();
    t.core.focus(false);
    t.pull();
    assert_eq!(vec!["he"], t.commits());
}

#[test]
fn a_tap_in_the_code_row_moves_the_sessions_cursor_one_it_does_not_take_leaves_the_panel_as_it_is() {
    let mut t = T::new();
    t.open();
    t.answer(Box::new(|e| {
        let mut s = snap("", "", &[]);
        s.handled = e == event::CURSOR;
        s
    }));
    t.core.move_cursor(1);
    assert_eq!(format!("{} {} 1", im::PINYIN, event::CURSOR), t.last_call());
    // refused, its empty snapshot is not shown: the code typed stays on the panel
    t.answer(Box::new(|e| if e == event::CURSOR { unhandled() } else { snap("", "ab", &[]) }));
    t.press('a');
    t.mark();
    t.core.move_cursor(1);
    t.pull();
    assert_eq!(format!("{} {} 1", im::PINYIN, event::CURSOR), t.last_call());
    assert_eq!(0, t.count(|e| matches!(e, HostEvent::InputPanel { .. } | HostEvent::Candidates { .. })));
}

#[test]
fn delete_before_deletes_ahead_of_the_commit() {
    let mut t = T::new();
    t.open();
    let mut s = snap(". ", "", &[]);
    s.delete_before = 1;
    t.answer(on_char(s));
    t.mark();
    t.press('.');
    let got: Vec<&HostEvent> =
        t.log.iter().filter(|e| matches!(e, HostEvent::DeleteSurrounding(..) | HostEvent::Commit(..))).collect();
    assert_eq!(vec![&HostEvent::DeleteSurrounding(1, 0), &HostEvent::Commit(u16s(". "), -1)], got);
}

// ---- the host's own clock (Kotlin's is VirtualHostClock, outside HostCore)

#[test]
fn the_name_stays_a_second_from_its_switch_on_the_platforms_clock() {
    let mut t = T::new();
    t.open();
    // the platform sets the clock before the entry: the timer counts from the switch, not from the last advance
    t.core.advance_to(2 * INFO_MILLIS + 500);
    t.core.toggle();
    t.pull();
    assert_eq!("En", t.last_panel().1);
    t.core.advance_to(3 * INFO_MILLIS + 499);
    t.pull();
    assert_eq!("En", t.last_panel().1);
    assert_eq!(Some(3 * INFO_MILLIS + 500), t.core.next_due());
    t.core.advance_to(3 * INFO_MILLIS + 500);
    t.pull();
    assert_eq!("", t.last_panel().1);
    assert_eq!(None, t.core.next_due());
}

#[test]
fn a_new_lists_name_comes_30_ms_on_and_goes_a_second_after() {
    let mut t = T::new();
    t.open();
    t.core.set_input_methods(&s(&[im::WUBI, im::PINYIN, KEYBOARD_US]));
    t.mark();
    t.core.advance(GROUP_INFO_DELAY - 1);
    t.pull();
    assert!(t.panels().is_empty());
    t.core.advance(1);
    t.pull();
    assert_eq!("五", t.last_panel().1);
    t.core.advance(INFO_MILLIS - 1);
    t.pull();
    assert_eq!("五", t.last_panel().1);
    t.core.advance(1);
    t.pull();
    assert_eq!("", t.last_panel().1);
}

#[test]
fn a_context_made_anew_under_the_same_uid_keeps_its_name_past_the_old_ones_timer() {
    let mut t = T::new();
    t.open();
    let start = t.core.uptime();
    t.core.toggle();
    // the old context pushed out by 80 others, then its uid bound again
    for uid in 2..=81 {
        t.core.activate(uid);
    }
    t.core.activate(1);
    t.core.focus(true);
    t.core.advance_to(start + 500);
    t.core.toggle();
    t.pull();
    let shown = t.last_panel().1;
    assert!(!shown.is_empty());
    t.core.advance_to(start + INFO_MILLIS);
    t.pull();
    assert_eq!(shown, t.last_panel().1, "the old context's timer leaves the new one's name");
    t.core.advance_to(start + INFO_MILLIS + 500);
    t.pull();
    assert_eq!("", t.last_panel().1);
}

#[test]
fn an_index_at_the_ends_of_the_range_asks_for_nothing_and_does_not_overflow() {
    let mut t = T::new();
    t.open();
    t.typed(&["你", "拟"], 5, None, 0);
    assert!(t.core.candidates(i32::MAX - 1, i32::MAX).is_empty());
    assert!(!t.core.select(i32::MAX, "你"));
}

// the app's text goes in past the engine: what is typed first, else nothing of the engine's is asked for
#[test]
fn commit_first_puts_in_what_is_typed_with_nothing_listed_and_no_prediction_gone_from_the_list() {
    let first = |t: &T| t.last_call() == format!("{} {} 0", im::PINYIN, event::COMMIT_FIRST);
    let mut t = T::new();
    t.open();
    assert!(!t.core.commit_first(), "nothing typed, nothing listed");
    assert!(!first(&t));
    t.answer(on_char(snap("", "vv", &[])));
    t.press('v');
    assert!(t.core.commit_first());
    assert!(first(&t));

    // nothing typed: the word listed is a prediction, gone as the engine read on
    let mut t = T::new();
    t.open();
    t.fake.0.lock().unwrap().all = s(&["吗"]);
    t.answer(on_char(snap("", "", &["吗"])));
    t.press('a');
    t.fake.0.lock().unwrap().all = s(&["呢"]);
    assert!(!t.core.commit_first());
    assert!(!first(&t));
}
