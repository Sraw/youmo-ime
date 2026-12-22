//! 左滑, 右滑 and their places: off by default, and a place an older build does not know is that one value's loss.

use youmo_settings::schema::{Kind, Value, find};

fn text(s: &str) -> Value {
    Value::Text(s.into())
}

#[test]
fn left_and_right_are_off_and_placed_at_the_sides() {
    let defs = youmo_settings::schema();
    let default = |key| find(&defs, key).unwrap().default.clone();
    assert_eq!(default("swipe_left"), Some(Value::Bool(false)));
    assert_eq!(default("swipe_right"), Some(Value::Bool(false)));
    assert_eq!(default("swipe_left_position"), Some(text("Left")));
    assert_eq!(default("swipe_right_position"), Some(text("Right")));
    assert_eq!(default("swipe_up_position"), Some(text("TopRight")), "up and down as before");
    for key in ["swipe_up_position", "swipe_down_position", "swipe_left_position", "swipe_right_position"] {
        let kind = &find(&defs, key).unwrap().kind;
        for place in ["Left", "Right", "Top", "None"] {
            assert_eq!(kind.accept(&text(place)), Some(text(place)), "{key} {place}");
        }
        assert_eq!(kind.accept(&text("Middle")), None, "{key}: a later build's place is this one's bad value");
    }
}

#[test]
fn an_older_builds_places_do_not_take_the_new_ones() {
    // 0.7.2's choice: a backup of this build's Left is skipped there by itself, BadValue as any value it does not take
    let old = Kind::Choice(vec!["TopRight", "BottomRight", "TopLeft", "BottomLeft", "Top", "Bottom", "None"]);
    assert_eq!(old.accept(&text("Left")), None);
    assert_eq!(old.accept(&text("TopLeft")), Some(text("TopLeft")));
}

// Android's KEY_SWIPES_MAX is the same number
// @Uat("ST-403")
#[test]
fn every_keys_swipes_and_lists_take_up_to_16384_bytes() {
    let defs = youmo_settings::schema();
    for key in ["key_swipes", "key_lists", "scroll_lists"] {
        let kind = &find(&defs, key).unwrap().kind;
        assert!(kind.accept(&text(&"x".repeat(16384))).is_some(), "{key}");
        assert!(kind.accept(&text(&"x".repeat(16385))).is_none(), "{key}");
    }
}
