// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! KeyPipelineContractTest (ime-core tests): the key pipeline against upstream fcitx5 442edbc9 and
//! fcitx5-chinese-addons 0d3fd040, its hooks played by a test wiring.

use youmo_engine::text::{Text, lossy, u16s};
use youmo_host::FormattedText;
use youmo_host::formatted_text::filter_whole_text;
use youmo_host::im_group::{ImGroup, KEYBOARD_US};
use youmo_host::input_contexts::{DEFAULT_CAPACITY, InputContexts, SwitchReason};
use youmo_host::key::{ForwardKeyEvent, InvokeAction, InvokeActionEvent, Key, KeyEvent, KeyStates, KeySyms};
use youmo_host::key_pipeline::{KeyPipeline, KeyStages};

/// Punctuation's "last was a letter or digit", on the pipeline's hooks: commit filter, key result, forwarded key, reset.
#[derive(Default)]
struct LastChar {
    last: i32,
}

impl LastChar {
    fn filter(&mut self, text: &[u16]) {
        self.last = text.last().filter(|&&c| c < 0x80 && (c as u8).is_ascii_alphanumeric()).map_or(0, |&c| c as i32);
    }

    fn seen(&mut self, key: Key, release: bool, accepted: bool) {
        if release || accepted {
            return;
        }
        self.last = if key.is_laz() || key.is_uaz() || key.is_digit() { KeySyms::to_unicode(key.sym) } else { 0 };
    }
}

/// The temp mode: Super+grave triggers it (quickphrase's), it uses letters.
#[derive(Default)]
struct Mode {
    active: bool,
    resets: i32,
}

struct Shared {
    log: Vec<String>,
    contexts: InputContexts,
    enabled: bool,
    hidden: i32,
}

type Hook = Box<dyn FnMut(&mut Shared, i32, &mut KeyEvent) -> Option<&'static str>>;

#[derive(Default, Clone, Copy, PartialEq)]
enum Engine {
    #[default]
    Takes0,
    TakesAll,
    TakesPresses,
    TakesA,
    /// Marks the panel, commits and deletes, marks it again.
    Busy,
}

#[derive(Default)]
struct Wiring {
    engine: Engine,
    mode: Option<Mode>,
    pre: Vec<Hook>,
    /// A `Some` commits that text through the pipeline.
    post: Vec<Hook>,
    punc: Option<LastChar>,
    punc_results: bool,
    punc_forward: bool,
    punc_filter: bool,
    punc_reset: bool,
    fullwidth_filter: bool,
    chttrans_filter: bool,
    results: Vec<(i32, bool)>,
}

struct Rig {
    s: Shared,
    w: Wiring,
    p: KeyPipeline<i32>,
}

impl KeyStages for Rig {
    type Ic = i32;

    fn pipeline(&mut self) -> &mut KeyPipeline<i32> {
        &mut self.p
    }

    fn pre_key(&mut self, ic: i32, e: &mut KeyEvent) {
        for h in &mut self.w.pre {
            h(&mut self.s, ic, e);
            if e.filtered() {
                return;
            }
        }
    }

    fn temp_key_event(&mut self, _ic: i32, e: &mut KeyEvent) {
        if !self.w.mode.as_ref().is_some_and(|m| m.active) {
            return;
        }
        e.filter();
        self.s.log.push(format!("mode {:x}", e.key().sym));
        if e.key().is_laz() {
            e.accept();
        }
    }

    fn engine_key_event(&mut self, ic: i32, e: &mut KeyEvent) {
        if self.w.engine == Engine::Busy {
            self.update_panel(ic);
            self.commit(ic, u16s("你"), -1);
            self.delete_surrounding(ic, 1, 0);
            self.update_panel(ic);
            e.filter_and_accept();
            return;
        }
        self.s.log.push(format!("engine {:x}", e.key().sym));
        let takes = match self.w.engine {
            Engine::Takes0 | Engine::Busy => false,
            Engine::TakesAll => true,
            Engine::TakesPresses => !e.release,
            Engine::TakesA => e.key().sym == 'a' as i32,
        };
        if takes {
            e.filter_and_accept();
        }
    }

    fn temp_trigger(&mut self, _ic: i32, e: &mut KeyEvent) {
        let Some(m) = self.w.mode.as_mut() else { return };
        if !e.release && e.key() == Key::new('`' as i32, KeyStates::SUPER) {
            m.active = true;
            e.filter_and_accept();
        }
    }

    fn post_key(&mut self, ic: i32, e: &mut KeyEvent) {
        for i in 0..self.w.post.len() {
            if let Some(text) = (self.w.post[i])(&mut self.s, ic, e) {
                self.commit(ic, u16s(text), -1);
            }
            if e.filtered() {
                return;
            }
        }
    }

    fn engine_filter_key(&mut self, _ic: i32, _e: &mut KeyEvent) {
        if self.w.engine != Engine::Busy {
            self.s.log.push("filterKey".into());
        }
    }

    fn key_result(&mut self, _ic: i32, e: &KeyEvent) {
        if self.w.punc_results {
            self.w.punc.as_mut().unwrap().seen(e.key(), e.release, e.accepted());
        }
        self.w.results.push((e.key().sym, e.accepted()));
    }

    fn forwarded(&mut self, _ic: i32, e: &ForwardKeyEvent) {
        if self.w.punc_forward {
            self.w.punc.as_mut().unwrap().seen(e.key, e.release, false);
        }
    }

    fn temp_invoke_action(&mut self, _ic: i32, e: &mut InvokeActionEvent) {
        if self.w.mode.as_ref().is_some_and(|m| m.active) {
            e.filter();
            e.accept();
        }
    }

    fn engine_invoke_action(&mut self, ic: i32, e: &mut InvokeActionEvent) {
        if self.w.engine == Engine::Busy {
            self.update_panel(ic);
            e.accept();
        }
    }

    fn temp_reset(&mut self, _ic: i32) {
        if let Some(m) = self.w.mode.as_mut().filter(|m| m.active) {
            m.active = false;
            m.resets += 1;
        }
    }

    fn on_reset(&mut self, _ic: i32) {
        if self.w.punc_reset {
            self.w.punc.as_mut().unwrap().last = 0;
        }
    }

    fn filter_commit(&mut self, _ic: i32, mut text: Text) -> Text {
        if self.w.punc_filter {
            self.w.punc.as_mut().unwrap().filter(&text);
        }
        if self.w.fullwidth_filter {
            text = text.iter().map(|&c| if (0x21..=0x7e).contains(&c) { c + 0xfee0 } else { c }).collect();
        }
        if self.w.chttrans_filter {
            text = u16s(&lossy(&text).replace('发', "發"));
        }
        text
    }

    fn out_commit(&mut self, _ic: i32, text: Text, _cursor: i32) {
        self.s.log.push(format!("commit {}", lossy(&text)));
    }

    fn out_delete_surrounding(&mut self, _ic: i32, before: i32, after: i32) {
        self.s.log.push(format!("delete {before} {after}"));
    }

    fn out_hand_back(&mut self, _ic: i32, key: Key, release: bool, timestamp: i32) {
        let dir = if release { "up" } else { "down" };
        self.s.log.push(format!("back {:x} {} {dir} {timestamp}", key.sym, key.states));
    }

    fn out_panel(&mut self, _ic: i32) {
        self.s.log.push("panel".into());
    }
}

const IC: i32 = 1;

fn rig(w: Wiring) -> Rig {
    let group = ImGroup::of("Default", vec!["pinyin".into(), KEYBOARD_US.into()], "");
    let mut contexts = InputContexts::new(group, DEFAULT_CAPACITY);
    contexts.activate(IC);
    contexts.focus(IC, true);
    Rig { s: Shared { log: Vec::new(), contexts, enabled: true, hidden: 0 }, w, p: KeyPipeline::default() }
}

fn press(sym: i32, states: i32, timestamp: i32) -> KeyEvent {
    KeyEvent::new(Key::new(sym, states), false, false, timestamp, None)
}

fn release(sym: i32, states: i32, timestamp: i32) -> KeyEvent {
    KeyEvent::new(Key::new(sym, states), true, false, timestamp, None)
}

fn key(r: &mut Rig, mut e: KeyEvent) -> KeyEvent {
    r.dispatch(IC, &mut e);
    e
}

fn last_char() -> Option<LastChar> {
    Some(LastChar::default())
}

#[test]
fn reset_clears_the_punctuation_state() {
    // punctuation: InputContextReset at PostInputMethod clears lastIsEngOrDigit_
    let mut r = rig(Wiring { punc: last_char(), punc_results: true, punc_reset: true, ..Default::default() });
    key(&mut r, press('a' as i32, 0, -1));
    assert_eq!('a' as i32, r.w.punc.as_ref().unwrap().last);
    r.reset(IC);
    assert_eq!(0, r.w.punc.as_ref().unwrap().last);
}

#[test]
fn a_forwarded_key_updates_the_last_character_and_goes_to_the_application() {
    // punctuation's ForwardKey at PostInputMethod; androidfrontend's forwardKey (-1)
    let mut r = rig(Wiring { punc: Some(LastChar { last: 'a' as i32 }), punc_forward: true, ..Default::default() });
    r.forward_key(IC, Key::of(0xff51), false);
    assert_eq!(0, r.w.punc.as_ref().unwrap().last);
    r.forward_key(IC, Key::of('7' as i32), false);
    assert_eq!('7' as i32, r.w.punc.as_ref().unwrap().last);
    assert_eq!(r.s.log, ["back ff51 0 down -1", "back 37 0 down -1"]);
}

#[test]
fn an_active_temp_mode_gets_every_key_and_the_engine_none() {
    // tempmodemanager: filter, accept only what the mode used
    let mode = Mode { active: true, ..Default::default() };
    let mut r = rig(Wiring { engine: Engine::TakesAll, mode: Some(mode), ..Default::default() });
    key(&mut r, press('a' as i32, 0, -1));
    key(&mut r, press(KeySyms::RETURN, 0, -1));
    // Return was filtered but not used: back to the application; no ReservedLast for either
    assert_eq!(r.s.log, ["mode 61", "mode ff0d", "back ff0d 0 down -1"]);
    assert!(r.w.results.is_empty());
    let mut a = InvokeActionEvent::new(InvokeAction::LeftClick, 0);
    r.invoke_action(IC, &mut a);
    assert!(a.accepted());
}

#[test]
fn a_temp_mode_starts_at_post_input_method_and_leaves_on_focus_out_reset_and_switch() {
    // tempmodemanager: trigger at the Default phase, and reset
    let mut r = rig(Wiring { mode: Some(Mode::default()), ..Default::default() });
    let e = key(&mut r, press('`' as i32, KeyStates::SUPER, -1));
    assert!(r.w.mode.as_ref().unwrap().active);
    assert!(e.filtered() && e.accepted());
    // the engine saw the trigger first (InputMethod before PostInputMethod), ReservedLast did not
    assert_eq!(r.s.log, ["engine 60"]);
    r.focus_out(IC);
    assert!(!r.w.mode.as_ref().unwrap().active);
    r.w.mode.as_mut().unwrap().active = true;
    r.reset(IC);
    r.w.mode.as_mut().unwrap().active = true;
    r.switched_input_method(IC);
    assert_eq!(3, r.w.mode.as_ref().unwrap().resets);
}

#[test]
fn fullwidth_commits_a_fullwidth_space_for_a_key_the_engine_did_not_take() {
    // fullwidth: accept (not filter) and commit sCornerTrans[key - 32]; space is U+3000, committed through the pipeline
    let fullwidth: Hook = Box::new(|_, _, e| {
        if e.release || e.key().states != 0 || e.key().sym != KeySyms::SPACE {
            return None;
        }
        e.accept();
        Some("　")
    });
    let mut r = rig(Wiring { post: vec![fullwidth], ..Default::default() });
    key(&mut r, press(KeySyms::SPACE, 0, -1));
    // accepted, not filtered: ReservedLast still runs and sees it accepted; nothing handed back
    assert_eq!(r.s.log, ["engine 20", "commit 　", "filterKey"]);
    assert_eq!(r.w.results, [(KeySyms::SPACE, true)]);
    // the release is not taken: back to the application
    key(&mut r, release(KeySyms::SPACE, 0, -1));
    assert_eq!(r.s.log.last().unwrap(), "back 20 0 up -1");
}

#[test]
fn ctrl_period_toggles_punctuation_only_on_a_chinese_input_method() {
    // punctuation's hotkey: only inWhiteList contexts (a Chinese input method); filterAndAccept ends the key
    let hotkey: Hook = Box::new(|s, ic, e| {
        let chinese = s.contexts.input_method_of(ic) != KEYBOARD_US;
        if !e.release && chinese && e.key() == Key::new('.' as i32, KeyStates::CTRL) {
            s.enabled = !s.enabled;
            e.filter_and_accept();
        }
        None
    });
    let mut r = rig(Wiring { post: vec![hotkey], ..Default::default() });
    key(&mut r, press('.' as i32, KeyStates::CTRL | KeyStates::CAPS_LOCK, -1));
    assert!(!r.s.enabled);
    assert_eq!(r.s.log, ["engine 2e"]);
    r.s.contexts.toggle(IC, SwitchReason::Trigger, &mut Vec::new());
    assert_eq!(KEYBOARD_US, r.s.contexts.input_method_of(IC));
    key(&mut r, press('.' as i32, KeyStates::CTRL, -1));
    assert!(!r.s.enabled);
    assert_eq!(r.s.log.last().unwrap(), "back 2e 4 down -1");
}

#[test]
fn a_release_goes_back_as_it_came_with_its_timestamp() {
    // androidfrontend: an unaccepted key, release included, goes back with the raw key
    let mut r = rig(Wiring { engine: Engine::TakesPresses, ..Default::default() });
    key(&mut r, press('a' as i32, KeyStates::SHIFT, 41));
    key(&mut r, release('a' as i32, KeyStates::SHIFT | KeyStates::CAPS_LOCK, 42));
    // the engine matched on the normalized key, the application gets Shift and CapsLock back
    assert_eq!(r.s.log, ["engine 61", "engine 61", "filterKey", "back 61 3 up 42"]);
}

#[test]
fn commit_filters_run_punctuation_fullwidth_chttrans_in_that_order() {
    let mut r = rig(Wiring {
        punc: last_char(),
        punc_filter: true,
        fullwidth_filter: true,
        chttrans_filter: true,
        ..Default::default()
    });
    r.commit(IC, u16s("发a"), -1);
    // punctuation saw the string before fullwidth changed its last letter
    assert_eq!('a' as i32, r.w.punc.as_ref().unwrap().last);
    assert_eq!(r.s.log, ["commit 發ａ"]);
    // fullwidth leaves the space alone (wc > 32)
    r.commit(IC, u16s("a b"), -1);
    assert_eq!(r.s.log.last().unwrap(), "commit ａ ｂ");
}

fn ft(strings: &[&str], flags: &[i32], cursor: i32) -> FormattedText {
    FormattedText { strings: strings.iter().map(|s| u16s(s)).collect(), flags: flags.to_vec(), cursor }
}

fn strings(t: &FormattedText) -> Vec<String> {
    t.strings.iter().map(|s| lossy(s)).collect()
}

#[test]
fn output_filter_converts_the_whole_text_and_cuts_it_back_into_its_segments() {
    let f =
        |t: &FormattedText| filter_whole_text(t, true, |s| u16s(&lossy(s).replace("后来", "後來").replace('里', "裡")));
    // a phrase across two segments converts as one, each keeps its flags
    let out = f(&ft(&["后", "来里"], &[8, 0], 2));
    assert_eq!(strings(&out), ["後", "來裡"]);
    assert_eq!(out.flags, [8, 0]);
    assert_eq!(2, out.cursor);
    // characters, not chars: a surrogate pair is one, the cursor keeps its count of characters
    let o2 = f(&ft(&["😀后", "来"], &[0, 8], 3));
    assert_eq!(strings(&o2), ["😀後", "來"]);
    assert_eq!(3, o2.cursor);
    // shorter: the last segments shrink; longer: past the old length is dropped, as in fcitx
    let shrink = filter_whole_text(&ft(&["ab", "c"], &[0, 0], 3), true, |_| u16s("x"));
    assert_eq!(strings(&shrink), ["x", ""]);
    assert_eq!(1, shrink.cursor);
    let grow = filter_whole_text(&ft(&["a", "b"], &[0, 0], -1), true, |_| u16s("wxyz"));
    assert_eq!(strings(&grow), ["w", "x"]);
    assert_eq!(-1, grow.cursor);
    // one segment is kept whole; not applying or empty leaves the text alone
    assert_eq!(strings(&f(&ft(&["后来"], &[0], 0))), ["後來"]);
    let untouched = ft(&["后"], &[0], 1);
    assert_eq!(filter_whole_text(&untouched, false, |_| u16s("x")), untouched);
    assert_eq!(f(&FormattedText::default()), FormattedText::default());
}

#[test]
fn key_event_result_fires_only_for_keys_nobody_filtered() {
    // Instance: ReservedLast, and stop at the first filter
    let mut r = rig(Wiring { engine: Engine::TakesA, ..Default::default() });
    key(&mut r, press('a' as i32, 0, -1));
    key(&mut r, press('b' as i32, 0, -1));
    assert_eq!(r.w.results, [('b' as i32, false)]);
    assert_eq!(r.s.log, ["engine 61", "engine 62", "filterKey", "back 62 0 down -1"]);
}

#[test]
fn a_post_hook_that_filters_stops_the_hooks_after_it() {
    // within a phase too, the first filter ends the key
    let hook1: Hook = Box::new(|s, _, e| {
        s.log.push("hook1".into());
        e.filter();
        None
    });
    let hook2: Hook = Box::new(|s, _, _| {
        s.log.push("hook2".into());
        None
    });
    let mut r = rig(Wiring { post: vec![hook1, hook2], ..Default::default() });
    key(&mut r, press('a' as i32, 0, -1));
    // filtered but not accepted: handed back
    assert_eq!(r.s.log, ["engine 61", "hook1", "back 61 0 down -1"]);
}

#[test]
fn reserved_first_sees_presses_and_releases_before_anything() {
    // the name overlay hides on a press
    let overlay: Hook = Box::new(|s, _, e| {
        if !e.release {
            s.hidden += 1;
        }
        None
    });
    let takes: Hook = Box::new(|_, _, e| {
        e.filter_and_accept();
        None
    });
    let never: Hook = Box::new(|s, _, _| {
        s.log.push("never".into());
        None
    });
    let mut r = rig(Wiring { pre: vec![overlay, takes, never], ..Default::default() });
    key(&mut r, press('a' as i32, 0, -1));
    key(&mut r, release('a' as i32, 0, -1));
    assert_eq!(1, r.s.hidden);
    assert!(r.s.log.is_empty());
}

#[test]
fn commits_go_out_at_once_the_panel_once_at_the_end_of_the_event() {
    let mut r = rig(Wiring { engine: Engine::Busy, ..Default::default() });
    key(&mut r, press('a' as i32, 0, -1));
    assert_eq!(r.s.log, ["commit 你", "delete 1 0", "panel"]);
    r.s.log.clear();
    let mut a = InvokeActionEvent::new(InvokeAction::LeftClick, 1);
    r.invoke_action(IC, &mut a);
    assert!(a.accepted());
    r.focus_in(IC);
    // outside an event the panel goes at once
    r.update_panel(IC);
    assert_eq!(r.s.log, ["panel", "panel"]);
}

#[test]
fn panels_marked_in_nested_events_go_out_once_in_order() {
    let mut r = rig(Wiring::default());
    r.event(|r| {
        r.update_panel(2);
        r.event(|r| {
            r.update_panel(IC);
            r.update_panel(2);
        });
        assert!(r.s.log.is_empty());
    });
    assert_eq!(r.s.log, ["panel", "panel"]);
}

#[test]
fn a_panic_in_an_event_still_ends_it_and_the_panels_go_out_after() {
    let mut r = rig(Wiring::default());
    let hit = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        r.event(|s| {
            s.update_panel(IC);
            panic!("boom")
        })
    }));
    assert!(hit.is_err());
    assert_eq!(vec!["panel".to_string()], r.s.log, "flushed on the way out, as Kotlin's finally does");
    r.s.log.clear();
    r.update_panel(IC);
    assert_eq!(vec!["panel".to_string()], r.s.log);
}
