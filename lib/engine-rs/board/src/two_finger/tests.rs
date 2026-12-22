// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

use super::*;

const KEYS: (f32, f32) = (100.0, 150.0);

/// Two fingers down 50 ms apart at `a` and `b`, then each moved by its own step `steps` times, 16 ms apart: the way
/// read, if any.
fn swipe(a: (f32, f32), b: (f32, f32), da: (f32, f32), db: (f32, f32), steps: usize) -> Option<Way> {
    let mut two = TwoFinger::default();
    two.down(0, a.0, a.1, 0);
    two.pointer_down(1, b, a, 50, true, KEYS);
    (1..=steps).find_map(|i| {
        let i = i as f32;
        two.moved(&[(0, a.0 + da.0 * i, a.1 + da.1 * i), (1, b.0 + db.0 * i, b.1 + db.1 * i)], 50 + 16 * i as i64)
    })
}

#[test]
fn each_way_two_fingers_swipe_together() {
    let (a, b) = ((200.0, 300.0), (600.0, 320.0));
    assert_eq!(swipe(a, b, (-20.0, 0.0), (-20.0, -2.0), 6), Some(Way::Left));
    assert_eq!(swipe(a, b, (20.0, 1.0), (20.0, 0.0), 6), Some(Way::Right));
    assert_eq!(swipe(a, b, (0.0, -20.0), (2.0, -20.0), 6), Some(Way::Up));
    assert_eq!(swipe(a, b, (1.0, 20.0), (0.0, 20.0), 6), Some(Way::Down));
}

#[test]
fn read_once_both_went_far_enough() {
    let (a, b) = ((200.0, 300.0), (600.0, 300.0));
    // across: 0.8 of a key 100 wide; along: half a key 150 tall
    assert_eq!(swipe(a, b, (-15.0, 0.0), (-15.0, 0.0), 5), None);
    assert_eq!(swipe(a, b, (-15.0, 0.0), (-15.0, 0.0), 6), Some(Way::Left));
    assert_eq!(swipe(a, b, (0.0, 14.0), (0.0, 14.0), 5), None);
    assert_eq!(swipe(a, b, (0.0, 15.0), (0.0, 15.0), 5), Some(Way::Down));
    // one finger far, the other not
    assert_eq!(swipe(a, b, (-30.0, 0.0), (-5.0, 0.0), 10), None);
}

#[test]
fn no_pinch_nor_fingers_going_apart_ways() {
    let (a, b) = ((200.0, 300.0), (600.0, 300.0));
    // towards each other, away from each other
    assert_eq!(swipe(a, b, (20.0, 0.0), (-20.0, 0.0), 10), None);
    assert_eq!(swipe(a, b, (-20.0, 0.0), (20.0, 0.0), 10), None);
    // both left but over 35° apart
    assert_eq!(swipe(a, b, (-20.0, -16.0), (-20.0, 0.0), 10), None);
    // the same way, but one finger near the other's start: the gap shrinks by half
    assert_eq!(swipe((200.0, 300.0), (400.0, 300.0), (-10.0, 0.0), (-25.0, 0.0), 8), None);
}

#[test]
fn not_when_the_first_finger_is_away_or_moving_or_long_down() {
    let mut two = TwoFinger::default();
    two.down(0, 200.0, 300.0, 0);
    // the first finger already 0.4 of a key from its down: a stroke or a glide's
    two.pointer_down(1, (600.0, 300.0), (240.0, 300.0), 50, true, KEYS);
    assert_eq!(two.moved(&[(0, 100.0, 300.0), (1, 450.0, 300.0)], 100), None);

    two.down(0, 200.0, 300.0, 0);
    two.pointer_down(1, (600.0, 300.0), (200.0, 300.0), 300, true, KEYS);
    assert_eq!(two.moved(&[(0, 100.0, 300.0), (1, 450.0, 300.0)], 350), None, "past 250 ms");

    two.down(0, 200.0, 300.0, 0);
    two.pointer_down(1, (600.0, 300.0), (200.0, 300.0), 50, false, KEYS);
    assert_eq!(two.moved(&[(0, 100.0, 300.0), (1, 450.0, 300.0)], 100), None, "not on the letters, or set off");

    two.down(0, 200.0, 300.0, 0);
    two.pointer_down(1, (600.0, 300.0), (200.0, 300.0), 50, true, KEYS);
    assert_eq!(two.moved(&[(0, 100.0, 300.0), (1, 450.0, 300.0)], 1100), None, "resting, then moving");
}

#[test]
fn a_third_finger_or_a_lift_ends_it_and_a_read_one_keeps_the_touch() {
    let mut two = TwoFinger::default();
    two.down(0, 200.0, 300.0, 0);
    two.pointer_down(1, (600.0, 300.0), (200.0, 300.0), 50, true, KEYS);
    two.pointer_down(2, (400.0, 300.0), (200.0, 300.0), 60, true, KEYS);
    assert_eq!(two.moved(&[(0, 100.0, 300.0), (1, 450.0, 300.0)], 100), None);

    two.down(0, 200.0, 300.0, 0);
    two.pointer_down(1, (600.0, 300.0), (200.0, 300.0), 50, true, KEYS);
    two.lifted(false);
    assert_eq!(two.moved(&[(0, 100.0, 300.0)], 100), None);

    two.down(0, 200.0, 300.0, 0);
    two.pointer_down(1, (600.0, 300.0), (200.0, 300.0), 50, true, KEYS);
    assert_eq!(two.moved(&[(0, 100.0, 300.0), (1, 500.0, 300.0)], 100), Some(Way::Left));
    assert!(two.taken());
    assert_eq!(two.moved(&[(0, 0.0, 300.0), (1, 400.0, 300.0)], 120), None, "read once");
    two.pointer_down(2, (400.0, 300.0), (200.0, 300.0), 130, true, KEYS);
    two.lifted(false);
    assert!(two.taken(), "to the last lift");
    two.lifted(true);
    assert!(!two.taken());
}

#[test]
fn stored_each_way_a_command_or_none() {
    let g = Gestures::default();
    assert_eq!(g.serialize(), DEFAULT);
    assert_eq!(Gestures::parse(DEFAULT), g);
    assert_eq!(
        Way::ALL.map(|w| g.command(w)),
        [None, Some(KeyCommand::Panel), Some(KeyCommand::FilterKind), Some(KeyCommand::FilterKind)]
    );
    let set = Gestures::parse("on;up=hide_keyboard;left=copy");
    assert_eq!(set.command(Way::Up), Some(KeyCommand::HideKeyboard));
    assert_eq!(set.command(Way::Left), Some(KeyCommand::Copy));
    assert_eq!(set.command(Way::Down), Some(KeyCommand::Panel), "a way not stored is the default's");
    assert_eq!(set.serialize(), "on;up=hide_keyboard;down=panel;left=copy;right=filter_kind");

    let off = Gestures::parse("off;up=toolbar");
    assert!(!off.on);
    assert_eq!(off.command(Way::Up), None, "off: none run");
    assert_eq!(off.shown(Way::Up), "toolbar", "shown all the same");
}

#[test]
fn a_later_versions_command_does_nothing_and_is_kept() {
    let g = Gestures::parse("on;up=summon_cat;down=hide_keyboard");
    assert_eq!(g.command(Way::Up), None);
    assert_eq!(g.shown(Way::Up), "summon_cat");
    assert_eq!(g.serialize(), "on;up=summon_cat;down=hide_keyboard;left=filter_kind;right=filter_kind");
    // and kept through a change elsewhere
    assert_eq!(with(&g.serialize(), "down", "none"), "on;up=summon_cat;down=none;left=filter_kind;right=filter_kind");
    assert_eq!(with(DEFAULT, "", "off"), "off;up=none;down=panel;left=filter_kind;right=filter_kind");
    assert_eq!(Gestures::parse("").serialize(), DEFAULT, "nothing stored: the default");
}

// @Uat("KB-452")
#[test]
fn the_test_packages_default_is_the_new_one_and_a_choice_since_is_kept() {
    let old = "on;up=none;down=toolbar;left=filter_kind;right=filter_kind";
    assert_eq!(Gestures::parse(old), Gestures::default());
    assert_eq!(with(old, "up", "hide_keyboard"), "on;up=hide_keyboard;down=panel;left=filter_kind;right=filter_kind");

    // the toolbar chosen: the old default's very ways, and still the toolbar when read back, then changed again
    let chosen = with(DEFAULT, "down", "toolbar");
    assert_eq!(chosen, format!("{old};chosen"));
    assert_eq!(Gestures::parse(&chosen).command(Way::Down), Some(KeyCommand::Toolbar));
    assert_eq!(with(&chosen, "", "on"), chosen);
    assert_eq!(with(&chosen, "", "off"), "off;up=none;down=toolbar;left=filter_kind;right=filter_kind");
    assert_eq!(with(&with(&chosen, "", "off"), "", "on"), chosen, "off and on again");
    assert_eq!(with(&chosen, "down", "panel"), DEFAULT);

    // any other choice in a test package keeps its toolbar
    for stored in [
        "on;up=hide_keyboard;down=toolbar;left=filter_kind;right=filter_kind",
        "off;up=none;down=toolbar;left=filter_kind;right=filter_kind",
    ] {
        assert_eq!(Gestures::parse(stored).shown(Way::Down), "toolbar", "{stored}");
        assert_eq!(Gestures::parse(stored).serialize(), stored);
    }
}
