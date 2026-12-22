//! Left and right swipes: the slots' text, the lift's way, a stroke's own ways.

use youmo_board::glide::Ways;
use youmo_board::key_swipe::{
    Lift, Outcome, Preview, SwipedKey, decide, has_stroke_command, own_ways, preview, unguarded_ways,
};
use youmo_board::shortcut::{KeyCommand, KeyShortcut};
use youmo_board::swipe_slots::{SwipeSlot, SwipeSlots, Way};
use youmo_engine::phrase::Now;

fn now() -> Now {
    Now::new(2026, 12, 13, 9, 0, 0)
}

fn text(t: &str) -> SwipeSlot {
    SwipeSlot::Text { text: t.into(), variables: false, label: None }
}

const ALL: Ways = Ways { up: true, down: true, left: true, right: true };

#[test]
fn left_and_right_lines_round_trip_and_up_and_down_are_written_as_before() {
    let before = "@1\tfirst-up\nfull/a.up\ttext:x\nfull/s.down\tcopy\nfull/s.down.look\ttext";
    assert_eq!(SwipeSlots::parse(before).serialize(), before, "no left nor right: the same text");
    let text_in = format!("{before}\nfull/a.left\ttext:l\nfull/a.left.label\tL\nfull/d.right\tpaste");
    let slots = SwipeSlots::parse(&text_in);
    assert_eq!(
        slots.resolve_way("full/a", Way::Left),
        SwipeSlot::Text { text: "l".into(), variables: false, label: Some("L".into()) }
    );
    assert_eq!(
        slots.resolve_way("full/d", Way::Right),
        SwipeSlot::Command { command: KeyCommand::Paste, as_text: false, label: None }
    );
    assert_eq!(slots.resolve_way("full/d", Way::Left), SwipeSlot::Empty, "a preset of none");
    assert_eq!(SwipeSlots::parse(&slots.serialize()), slots);
    assert_eq!(
        slots.resolve("full/s", false),
        SwipeSlot::Command { command: KeyCommand::Copy, as_text: true, label: None }
    );
}

#[test]
fn a_function_key_has_no_left_nor_right() {
    let slots = SwipeSlots::parse("@1\tfirst-up\nfn/space.left\tcopy");
    assert_eq!(slots.resolve_way("fn/space", Way::Left), SwipeSlot::Empty);
    assert_eq!(slots.serialize(), SwipeSlots::default().serialize(), "a backup's line not written back");
    let mut slots = SwipeSlots::default();
    slots.set_all_ways(&["fn/space", "full/a"], None, &text("t"));
    assert!(!slots.is_set_way("fn/space", Way::Left) && slots.is_set_way("full/a", Way::Right));
    slots.reset(&["full/a"]);
    assert!(Way::ALL.iter().all(|&w| !slots.is_set_way("full/a", w)));
}

#[test]
fn an_empty_left_line_is_no_setting_and_flipping_leaves_left_and_right() {
    let slots = SwipeSlots::parse("@1\tfirst-up\nfull/a.left\tnone");
    assert!(!slots.is_set_way("full/a", Way::Left), "at its preset");
    let mut slots = SwipeSlots::parse("@1\tfirst-up\nfull/a.left\ttext:l\nfull/a.up\ttext:u");
    slots.flip_all(&[]);
    assert_eq!(slots.resolve_way("full/a", Way::Left), text("l"));
    assert_eq!(slots.resolve_way("full/a", Way::Down), text("u"));
    assert!(!slots.is_set_way("full/a", Way::Up));
    slots.flip(&["full/a"]);
    assert_eq!(slots.resolve_way("full/a", Way::Left), text("l"));
    assert_eq!(slots.resolve_way("full/a", Way::Up), text("u"));
}

// @Uat("KB-393")
#[test]
fn a_later_versions_command_flips_with_its_way() {
    let stored = "@1\tfirst-up\nfull/a.up\tteleport\nfull/a.down\ttext:d\nfn/space.up\tteleport";
    let mut slots = SwipeSlots::parse(stored);
    slots.flip(&["full/a", "fn/space"]);
    let kept = slots.serialize();
    assert!(kept.contains("full/a.down\tteleport") && kept.contains("fn/space.down\tteleport"), "{kept}");
    assert_eq!(slots.resolve_way("full/a", Way::Up), text("d"));
    assert!(!slots.is_set_way("full/a", Way::Down));
    slots.flip(&["full/a", "fn/space"]);
    assert_eq!(slots, SwipeSlots::parse(stored));
    slots.flip_all(&[]);
    let kept = slots.serialize();
    assert!(kept.contains("full/a.down\tteleport") && kept.contains("fn/space.down\tteleport"), "{kept}");
    slots.flip_all(&["fn/space"]);
    assert_eq!(slots, SwipeSlots::parse(stored));
}

fn key() -> SwipedKey {
    SwipedKey {
        char: true,
        sideways: true,
        up: SwipeSlot::First,
        down: text("d"),
        left: text("l"),
        right: SwipeSlot::Empty,
        has_first: true,
    }
}

fn lift(total_x: i32, total_y: i32) -> Lift {
    Lift { total_x, total_y, swiped: total_y != 0, swiped_x: total_x != 0, ..Lift::default() }
}

fn decided(key: &SwipedKey, ways: Ways, l: Lift) -> Outcome {
    decide(key, ways, l, false, &now)
}

#[test]
fn the_longer_axis_decides_a_tie_up_or_down() {
    let k = key();
    assert_eq!(
        decided(&k, ALL, lift(-2, 1)),
        Outcome::Shortcut(KeyShortcut::Text { text: "l".into(), variables: false })
    );
    assert_eq!(
        decided(&k, ALL, lift(-1, 1)),
        Outcome::Shortcut(KeyShortcut::Text { text: "d".into(), variables: false })
    );
    assert_eq!(decided(&k, ALL, lift(1, -1)), Outcome::Symbol);
    assert_eq!(decided(&k, ALL, lift(2, 0)), Outcome::Tap, "an empty slot: the key's tap");
    assert_eq!(decided(&k, Ways { left: false, ..ALL }, lift(-2, 0)), Outcome::Tap, "a way off: its tap");
    let back = Lift { swiped_x: true, ..Lift::default() };
    assert_eq!(decided(&k, ALL, back), Outcome::Cancel);
    assert_eq!(decided(&k, ALL, Lift::default()), Outcome::None);
    // left and right off: across is never read, as before them
    assert_eq!(decided(&k, Ways::BOTH, lift(-2, 1)), decided(&k, Ways::BOTH, lift(0, 1)));
    assert_eq!(decided(&k, Ways::BOTH, back), Outcome::None);
    assert_eq!(
        preview(&k, ALL, (-2, 1), false, &now),
        Preview::Shortcut(KeyShortcut::Text { text: "l".into(), variables: false })
    );
    assert_eq!(preview(&k, ALL, (1, -1), false, &now), Preview::Symbol);
}

#[test]
fn right_alone_on_leaves_function_keys_as_with_both_off() {
    let right = Ways { right: true, ..Ways::default() };
    assert!(right.all_off() && !right.chars_off());
    let function = SwipedKey { char: false, sideways: false, right: text("r"), ..key() };
    assert_eq!(decided(&function, right, lift(2, 0)), Outcome::None);
    let char_key = SwipedKey { right: text("r"), ..key() };
    assert_eq!(
        decided(&char_key, right, lift(2, 0)),
        Outcome::Shortcut(KeyShortcut::Text { text: "r".into(), variables: false })
    );
    assert_eq!(decided(&char_key, right, lift(0, -2)), Outcome::Tap, "up off");
}

#[test]
fn ways_along_and_in_effect() {
    assert!(ALL.along(-3.0, 1.0) && !Ways::BOTH.along(-3.0, 1.0));
    assert!(Ways::BOTH.along(2.0, -2.0), "a tie is vertical");
    assert_eq!(Ways::effective(true, false, true, true, true), Ways::vertical(true, false));
    assert_eq!(Ways::effective(true, true, false, true, false), Ways { right: true, ..Ways::BOTH });
}

// @Uat("KB-376")
#[test]
fn a_strokes_own_ways_and_the_guard_go_four_ways() {
    let slots = SwipeSlots::parse("@1\tfirst-up\nfull/a.left\tpaste\nfull/a.right\tvoice\nfull/s.right\ttext:x");
    let own = own_ways(&slots, "full/a", ALL);
    assert_eq!(own, Ways { up: false, down: false, left: true, right: true });
    assert_eq!(own_ways(&slots, "full/a", Ways::BOTH), Ways::default(), "off: no way of its own");
    let free = unguarded_ways(&slots, "full/a", ALL);
    assert!(!free.left && free.right, "paste edits, voice does not");
    assert!(has_stroke_command(&slots, "full/s", ALL));
    assert!(!has_stroke_command(&slots, "full/s", Ways::BOTH), "right off: no command");
    assert!(has_stroke_command(&slots, "full/x", Ways::BOTH), "x's preset down: cut");
}
