// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! InputContextsTest (ime-core). Kotlin's `onSwitch` is the [`Switch`] list each call fills.

use youmo_host::im_group::{ImGroup, KEYBOARD_US as US};
use youmo_host::input_context::Capability;
use youmo_host::input_contexts::{DEFAULT_CAPACITY, InputContexts, Switch, SwitchReason};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn available() -> Vec<String> {
    s(&["pinyin", "wubi", "english", US])
}

fn contexts() -> InputContexts {
    InputContexts::new(ImGroup::of("Default", s(&["pinyin", US, "wubi"]), US), DEFAULT_CAPACITY)
}

fn two(capacity: usize) -> InputContexts {
    InputContexts::new(ImGroup::of("Default", s(&["pinyin", US]), ""), capacity)
}

fn open(c: &mut InputContexts, uid: i32) -> i32 {
    c.activate(uid);
    c.focus(uid, true);
    uid
}

fn shown(switches: &[Switch]) -> Vec<String> {
    switches.iter().map(|w| format!("{} {:?} {}>{}", w.uid, w.reason, w.old_im, w.new_im)).collect()
}

#[test]
fn the_state_follows_the_user_from_app_to_app() {
    // ShareInputState All on Android; InputContextManager propagateProperty
    let mut c = contexts();
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    let b = open(&mut c, 2);
    assert_eq!("pinyin", c.input_method_of(a));
    c.toggle(b, SwitchReason::Trigger, &mut out);
    assert_eq!(US, c.input_method_of(b));
    // back in the first app: the same input method
    open(&mut c, 1);
    assert_eq!(US, c.input_method_of(a));
    c.enumerate(a, true, &mut out);
    assert_eq!("wubi", c.input_method_of(b));
    assert_eq!(vec![format!("2 Trigger pinyin>{US}"), format!("1 Enumerate {US}>wubi")], shown(&out));
}

#[test]
fn a_new_context_starts_from_the_current_state() {
    // InputContextManager: copyTo from an existing context
    let mut c = contexts();
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    c.toggle(a, SwitchReason::Trigger, &mut out);
    let n = open(&mut c, 3);
    assert_eq!(US, c.input_method_of(n));
    // and the very first one from fcitx's default, inactive (ActiveByDefault false)
    let mut fresh = two(DEFAULT_CAPACITY);
    fresh.activate(9);
    assert_eq!("pinyin", fresh.input_method_of(9));
}

#[test]
fn a_password_field_is_temporarily_english() {
    // keyboard-us in a password field, switched out and in
    let mut c = contexts();
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    c.set_capabilities(a, Capability::PASSWORD, &mut out);
    c.apply_capabilities(a);
    assert_eq!(US, c.input_method_of(a));
    c.set_capabilities(a, 0, &mut out);
    c.apply_capabilities(a);
    assert_eq!("pinyin", c.input_method_of(a));
    assert_eq!(
        vec![format!("1 CapabilityChanged pinyin>{US}"), format!("1 CapabilityChanged {US}>pinyin")],
        shown(&out)
    );
    // the state itself never changed: other apps stay on pinyin throughout
    assert!(!c.get(a).unwrap().state.active);
}

// the old flags are back for the old input method's leaving; a failing switch must not leave a password field on them
#[test]
fn a_capability_switch_leaves_the_old_flags_till_applied() {
    let mut c = two(DEFAULT_CAPACITY);
    let mut out = Vec::new();
    let ic = open(&mut c, 1);
    c.set_capabilities(ic, Capability::PASSWORD, &mut out);
    assert_eq!(0, c.get(ic).unwrap().capabilities);
    c.apply_capabilities(ic);
    assert_eq!(Capability::PASSWORD, c.get(ic).unwrap().capabilities);
    assert_eq!(US, c.input_method_of(ic));
}

#[test]
fn a_capability_change_switches_only_a_focused_context_and_only_across_the_fallback() {
    // hasFocus, shouldSwitchIM
    let mut c = contexts();
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    c.focus(a, false);
    c.set_capabilities(a, Capability::PASSWORD, &mut out);
    assert_eq!(US, c.input_method_of(a));
    c.focus(a, true);
    c.set_capabilities(a, Capability::PASSWORD | Capability::DISABLE, &mut out);
    c.set_capabilities(a, 1 << 1, &mut out);
    c.apply_capabilities(a);
    assert_eq!(vec![format!("1 CapabilityChanged {US}>pinyin")], shown(&out));
    c.set_capabilities(a, Capability::DISABLE, &mut out);
    c.apply_capabilities(a);
    assert_eq!(US, c.input_method_of(a));
}

#[test]
fn enumerate_wraps_and_makes_the_next_the_default() {
    let mut c = contexts();
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    c.enumerate(a, false, &mut out);
    assert_eq!("wubi", c.input_method_of(a));
    assert_eq!("wubi", c.group.default_input_method);
    c.enumerate(a, true, &mut out);
    assert_eq!("pinyin", c.input_method_of(a));
    assert!(!c.get(a).unwrap().state.active);
}

#[test]
fn set_current_input_method_global_or_local() {
    let mut c = contexts();
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    c.set_current_input_method(Some(a), "wubi", true, &mut out);
    assert_eq!("wubi", c.input_method_of(a));
    assert_eq!(US, c.group.default_input_method);
    c.set_current_input_method(Some(a), "wubi", true, &mut out);
    c.set_current_input_method(Some(a), US, false, &mut out);
    assert_eq!(US, c.input_method_of(a));
    c.set_current_input_method(Some(a), "pinyin", false, &mut out);
    assert_eq!("pinyin", c.input_method_of(a));
    c.set_current_input_method(Some(a), "absent", false, &mut out);
    c.set_current_input_method(None, "wubi", false, &mut out);
    assert_eq!("wubi", c.group.default_input_method);
    assert_eq!(
        vec!["1 Other pinyin>wubi".to_string(), format!("1 Other wubi>{US}"), format!("1 Other {US}>pinyin")],
        shown(&out)
    );
}

#[test]
fn nothing_switches_with_one_input_method() {
    // canTrigger
    let mut one = InputContexts::new(ImGroup::of("Default", s(&["pinyin"]), ""), DEFAULT_CAPACITY);
    let mut out = Vec::new();
    one.activate(1);
    assert!(!one.toggle(1, SwitchReason::Trigger, &mut out));
    assert!(!one.enumerate(1, true, &mut out));
    one.set_current_input_method(Some(1), "pinyin", false, &mut out);
    assert!(out.is_empty());
    let mut empty = InputContexts::new(ImGroup::of("E", Vec::new(), ""), DEFAULT_CAPACITY);
    empty.activate(1);
    assert_eq!("", empty.input_method_of(1));
}

#[test]
fn a_new_group_list_switches_the_focused_context() {
    let mut c = contexts();
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    c.set_input_methods(&s(&["wubi", "pinyin", US]), &available(), &mut out);
    assert_eq!("wubi", c.input_method_of(a));
    assert_eq!(s(&["1 GroupChange pinyin>wubi"]), shown(&out));
    // unchanged, the focused context is switched all the same: deactivated and activated
    c.set_input_methods(&s(&["wubi", "pinyin", US]), &available(), &mut out);
    assert_eq!(s(&["1 GroupChange pinyin>wubi", "1 GroupChange wubi>wubi"]), shown(&out));
}

#[test]
fn contexts_past_the_cache_size_push_out_the_least_recently_used() {
    // inputcontextcache.h: LRU of 80
    let mut small = two(2);
    let first = small.activate(1).serial;
    small.activate(2);
    small.activate(1);
    small.activate(3);
    assert_eq!(2, small.size());
    assert_eq!(first, small.activate(1).serial);
    small.deactivate(1);
    assert_eq!(None, small.active());
    small.deactivate(42);
    assert_eq!(80, DEFAULT_CAPACITY);
}

#[test]
fn deactivate_of_an_unknown_uid_changes_nothing_a_known_one_clears_only_its_own() {
    let mut ics = two(DEFAULT_CAPACITY);
    ics.activate(1);
    ics.activate(2);
    ics.deactivate(9);
    assert_eq!(Some(2), ics.active());
    // an unbind of 1 arriving after the bind of 2
    ics.deactivate(1);
    assert_eq!(Some(2), ics.active());
    ics.deactivate(2);
    assert_eq!(None, ics.active());
}

#[test]
fn reading_most_recent_does_not_reorder_the_cache() {
    // reading contexts[uid] moves uid to the access-ordered map's end
    let mut small = two(2);
    small.activate(1);
    small.focus(1, true);
    small.focus(1, false);
    small.activate(2);
    assert_eq!(Some(1), small.most_recent());
    // 1 is still the least recently used: the third pushes it out
    small.activate(3);
    assert!(!small.contains(1));
    assert!(small.contains(2));
    // made again, it is not the one last focused
    small.activate(1);
    assert_eq!(None, small.most_recent());
}
