// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The number keyboard kept from field to field, opened by the user or locked.

use youmo_board::field_track::Field;
use youmo_board::sticky_numbers::StickyNumbers;

const FORM: &str = "org.example.form";

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    /// A number's or a phone's, with a pad of its own.
    Pad,
    /// An email's or an address's letters.
    Letters,
}

use Kind::{Letters, Pad, Plain};

#[derive(Default)]
struct Form {
    sticky: StickyNumbers,
    next: i32,
}

impl Form {
    /// Another field of the app tapped, the keyboard up or coming up: the number keyboard, its own pad or the kept one?
    fn enters_in(&mut self, app: &str, kind: Kind) -> bool {
        self.next += 1;
        let field = Field { package: Some(app.into()), id: self.next, ..Default::default() };
        let kept = self.sticky.field_started(kind == Plain, kind == Pad, field, false, false);
        let numbers = kept || kind == Pad;
        self.sticky.shown(numbers, false);
        numbers
    }

    fn enters(&mut self, kind: Kind) -> bool {
        self.enters_in(FORM, kind)
    }

    fn taps_123(&mut self) {
        self.sticky.shown(true, true);
    }

    fn taps_back(&mut self) {
        self.sticky.shown(false, true);
    }
}

fn opened() -> Form {
    let mut form = Form::default();
    assert!(!form.enters(Plain));
    form.taps_123();
    form
}

// @Uat("PAN-39")
#[test]
fn opened_it_is_kept_across_plain_fields_till_one_of_letters() {
    let mut form = opened();
    for kind in [Plain, Pad, Plain, Plain] {
        assert!(form.enters(kind));
    }
    for kind in [Letters, Plain, Plain] {
        assert!(!form.enters(kind), "past the email's field the old rule again");
    }
}

// @Uat("PAN-40")
#[test]
fn back_a_hide_another_app_or_a_fields_own_pad_keep_nothing() {
    let mut form = opened();
    form.taps_back();
    assert!(!form.enters(Plain), "back");
    let mut form = opened();
    form.sticky.hidden();
    assert!(!form.enters(Plain), "hidden");
    let mut form = opened();
    assert!(!form.enters_in("org.example.other", Plain), "another app");
    let mut form = Form::default();
    assert!(form.enters(Pad));
    assert!(!form.enters(Plain), "a field's own pad");
    let mut form = Form::default();
    form.enters(Pad);
    form.taps_back();
    form.taps_123();
    assert!(!form.enters(Plain), "its own pad given back");
}

fn locked() -> Form {
    let mut form = opened();
    form.sticky.toggle_lock();
    assert!(form.sticky.locked());
    form
}

// @Uat("PAN-42")
#[test]
fn locked_it_is_kept_through_a_hide_and_a_field_of_letters() {
    let mut form = locked();
    form.sticky.hidden();
    assert!(form.enters(Plain));
    assert!(!form.enters(Letters));
    assert!(form.enters(Plain) && form.sticky.locked());
}

// @Uat("PAN-42")
#[test]
fn the_lock_goes_with_another_long_press_back_or_a_field_of_another_app() {
    let mut form = locked();
    form.sticky.toggle_lock();
    assert!(!form.sticky.locked());
    form.sticky.hidden();
    assert!(!form.enters(Plain), "unlocked, then hidden");
    let mut form = locked();
    form.taps_back();
    assert!(!form.enters(Plain), "back");
    let mut form = locked();
    form.sticky.hidden();
    assert!(!form.enters_in("org.example.other", Plain) && !form.sticky.locked(), "another app's field");
}
