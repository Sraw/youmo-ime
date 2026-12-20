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

// [flags] told of the field, the switches applied as the host does
fn told(c: &mut InputContexts, uid: i32, flags: i64) -> Vec<String> {
    let mut out = Vec::new();
    c.set_capabilities(uid, flags, &mut out);
    c.apply_capabilities(uid);
    shown(&out)
}

const PW: i64 = Capability::PASSWORD;

#[test]
fn in_a_password_another_is_switched_to_and_back_for_that_field_alone() {
    let mut c = contexts();
    let a = open(&mut c, 1);
    told(&mut c, a, PW);
    let (group, state) = (c.group.clone(), c.get(a).unwrap().state.clone());
    let mut out = Vec::new();
    // local (a hardware key, the picker) or not (🌐, a swipe): the field's alone
    c.set_current_input_method(Some(a), "wubi", false, &mut out);
    assert_eq!("wubi", c.input_method_of(a));
    c.set_current_input_method(Some(a), US, true, &mut out);
    c.set_current_input_method(Some(a), "pinyin", true, &mut out);
    assert_eq!(
        vec![format!("1 Other {US}>wubi"), format!("1 Other wubi>{US}"), format!("1 Other {US}>pinyin")],
        shown(&out)
    );
    assert_eq!((&group, &state), (&c.group, &c.get(a).unwrap().state));
    // the next password field, of this app or the same one entered anew
    assert_eq!(vec![format!("1 CapabilityChanged pinyin>{US}")], told(&mut c, a, PW));
    assert_eq!(US, c.input_method_of(a));
    c.set_current_input_method(Some(a), "wubi", false, &mut out);
    assert_eq!(vec!["1 CapabilityChanged wubi>pinyin"], told(&mut c, a, 0));
    assert_eq!(None, c.get(a).unwrap().password_im);
}

#[test]
fn a_password_field_that_goes_on_keeps_what_was_chosen() {
    let mut c = contexts();
    let a = open(&mut c, 1);
    told(&mut c, a, PW);
    c.set_current_input_method(Some(a), "wubi", false, &mut Vec::new());
    assert!(told(&mut c, a, PW | Capability::SAME_FIELD).is_empty());
    // as a restart does it: out of focus, the flags, in again
    c.focus(a, false);
    assert!(told(&mut c, a, PW | Capability::SAME_FIELD).is_empty());
    c.focus(a, true);
    assert_eq!("wubi", c.input_method_of(a));
    c.focus(a, false);
    told(&mut c, a, PW);
    c.focus(a, true);
    assert_eq!(US, c.input_method_of(a));
}

#[test]
fn a_password_chosen_in_one_app_is_not_anothers() {
    let mut c = contexts();
    let a = open(&mut c, 1);
    told(&mut c, a, PW);
    c.set_current_input_method(Some(a), "wubi", false, &mut Vec::new());
    let b = open(&mut c, 2);
    assert_eq!("pinyin", c.input_method_of(b));
    told(&mut c, b, PW);
    assert_eq!(US, c.input_method_of(b));
}

#[test]
fn a_password_toggles_english_with_the_input_method_of_other_fields_and_walks_the_list() {
    let mut c = contexts();
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    c.set_current_input_method(Some(a), "wubi", false, &mut out);
    told(&mut c, a, PW);
    assert!(c.toggle(a, SwitchReason::Trigger, &mut out));
    assert_eq!("wubi", c.input_method_of(a));
    assert!(c.toggle(a, SwitchReason::Trigger, &mut out));
    assert_eq!(US, c.input_method_of(a));
    let mut walked = Vec::new();
    for _ in 0..3 {
        assert!(c.enumerate(a, true, &mut out));
        walked.push(c.input_method_of(a));
    }
    assert_eq!(s(&["wubi", "pinyin", US]), walked);
    assert_eq!("wubi", c.group.default_input_method);
    // English elsewhere too: the first Chinese one
    told(&mut c, a, 0);
    c.set_current_input_method(Some(a), US, false, &mut out);
    told(&mut c, a, PW);
    c.toggle(a, SwitchReason::Trigger, &mut out);
    assert_eq!("pinyin", c.input_method_of(a));
}

#[test]
fn the_one_input_method_enabled_is_reached_from_a_passwords_english_and_left_again() {
    let mut c = InputContexts::new(ImGroup::of("Default", s(&["pinyin"]), ""), DEFAULT_CAPACITY);
    let mut out = Vec::new();
    let a = open(&mut c, 1);
    told(&mut c, a, PW);
    c.set_current_input_method(Some(a), "pinyin", false, &mut out);
    assert_eq!("pinyin", c.input_method_of(a));
    c.set_current_input_method(Some(a), US, false, &mut out);
    assert_eq!(US, c.input_method_of(a));
    assert!(c.enumerate(a, true, &mut out));
    assert!(c.toggle(a, SwitchReason::Trigger, &mut out));
    assert_eq!(US, c.input_method_of(a));
    // one no longer enabled is not stayed on
    c.set_current_input_method(Some(a), "pinyin", false, &mut out);
    c.set_input_methods(&s(&["wubi"]), &available(), &mut out);
    assert_eq!(US, c.input_method_of(a));
    // not where it is not enabled at all
    c.set_current_input_method(Some(a), "english", false, &mut out);
    assert_eq!(US, c.input_method_of(a));
}

#[test]
fn a_pin_and_a_disabled_field_stay_on_english() {
    for flags in [PW | Capability::NUMBER, PW | Capability::DISABLE, Capability::DISABLE] {
        let mut c = contexts();
        let mut out = Vec::new();
        let a = open(&mut c, 1);
        told(&mut c, a, flags);
        c.set_current_input_method(Some(a), "wubi", true, &mut out);
        c.enumerate(a, true, &mut out);
        c.toggle(a, SwitchReason::Trigger, &mut out);
        assert_eq!(US, c.input_method_of(a), "{flags}");
        assert!(out.is_empty(), "{flags}");
    }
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
