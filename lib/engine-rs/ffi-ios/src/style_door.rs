//! 单手模式 for the keyboard: board's `keyboard_style` over the settings Android stores it in
//! (`keyboard_style_portrait` and `_under`, `one_handed_side`), and where the scene puts the keys (`split_keyboard`).
//! An iOS keyboard neither splits nor floats.

use youmo_board::keyboard_style::{KeyboardStyle, StyleState, Under};
use youmo_scene::rules::split_keyboard::{self, Dock};

// Kotlin's enum names, as stored
const STYLES: [(&str, KeyboardStyle); 4] = [
    ("NORMAL", KeyboardStyle::Normal),
    ("SPLIT", KeyboardStyle::Split),
    ("FLOATING", KeyboardStyle::Floating),
    ("ONE_HANDED", KeyboardStyle::OneHanded),
];
const UNDERS: [(&str, Under); 4] = [
    ("NORMAL", Under::Normal),
    ("SPLIT", Under::Split),
    ("ONE_HANDED_OVER_NORMAL", Under::OneHandedOverNormal),
    ("ONE_HANDED_OVER_SPLIT", Under::OneHandedOverSplit),
];

fn state(style: &str, under: &str) -> StyleState {
    let style = STYLES.iter().find(|(n, _)| *n == style).map(|(_, s)| *s);
    let under = UNDERS.iter().find(|(n, _)| *n == under).map(|(_, u)| *u);
    // floating (a backup's) shows what is under it
    StyleState::of(style, under, false).floating_off()
}

/// A shape's 键盘样式 and what is under it, as stored.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct StoredStyle {
    pub style: String,
    pub under: String,
}

fn name<T: PartialEq>(all: &[(&str, T)], of: T) -> String {
    all.iter().find(|(_, v)| *v == of).map_or("", |(n, _)| *n).to_string()
}

fn stored(s: StyleState) -> StoredStyle {
    StoredStyle { style: name(&STYLES, s.style()), under: name(&UNDERS, s.under()) }
}

/// Whether one-handed is what [style] over [under] shows; "" for none stored.
#[uniffi::export]
pub fn one_handed(style: String, under: String) -> bool {
    state(&style, &under).style() == KeyboardStyle::OneHanded
}

/// The toolbar's 单手模式: on, or back to what was under it.
#[uniffi::export]
pub fn one_handed_toggled(style: String, under: String) -> StoredStyle {
    let s = state(&style, &under);
    stored(if s.style() == KeyboardStyle::OneHanded { s.one_handed_off() } else { s.set(KeyboardStyle::OneHanded) })
}

/// The keys' side and width (pt) one-handed at [side] (`one_handed_side`: Right, Left) on a keyboard [width] wide;
/// none where too narrow to leave room beside them.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
pub struct HandPlace {
    pub left: bool,
    pub width: i32,
}

#[uniffi::export]
pub fn one_handed_place(side: String, width: i32) -> Option<HandPlace> {
    let dock = if side == "Left" { Dock::Left } else { Dock::Right };
    split_keyboard::placement(dock, Dock::Right, false, true, width)
        .map(|p| HandPlace { left: p.side == Dock::Left, width: p.width_dp })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_toolbar_turns_it_on_and_back() {
        assert!(!one_handed(String::new(), String::new()), "none stored: 普通");
        let on = one_handed_toggled(String::new(), String::new());
        assert_eq!(on, StoredStyle { style: "ONE_HANDED".into(), under: "NORMAL".into() });
        assert!(one_handed(on.style.clone(), on.under.clone()));
        let off = one_handed_toggled(on.style, on.under);
        assert_eq!(off, StoredStyle { style: "NORMAL".into(), under: "NORMAL".into() });
    }

    #[test]
    fn androids_floating_over_one_handed_is_shown_one_handed() {
        // a backup's floating, which iOS cannot: what is under it
        assert!(one_handed("FLOATING".into(), "ONE_HANDED_OVER_NORMAL".into()));
        assert!(one_handed("ONE_HANDED".into(), "SPLIT".into()));
        assert!(!one_handed("FLOATING".into(), "NORMAL".into()));
    }

    /// iPad sizes in pt, upright and turned (mini, 11-inch, 13-inch): iOS passes no capability, so the scene there is
    /// a phone's, without a side area or a split, as before large screens had them.
    #[test]
    fn test_ipad_unchanged() {
        use youmo_scene::rules::screen_shape::{Caps, ScreenClass, screen_class};
        use youmo_scene::rules::split_keyboard::WideSide;
        for (w, h) in [(744, 1133), (834, 1194), (1032, 1376)] {
            for (w, h) in [(w, h), (h, w)] {
                let class = screen_class(w, h, Caps::NONE);
                assert_ne!(ScreenClass::Large, class, "{w}x{h}");
                let hand = split_keyboard::placement(Dock::Right, Dock::Right, false, true, w);
                for side in [WideSide::Pad, WideSide::Columns] {
                    let wide = split_keyboard::wide(class == ScreenClass::Large, side, hand, true, w);
                    assert_eq!(None, wide, "{w}x{h} {side:?}");
                }
            }
        }
        assert!(!one_handed("SPLIT".into(), "NORMAL".into()), "an Android backup's split: the normal keyboard");
    }

    #[test]
    fn the_keys_take_most_of_the_width_at_the_side() {
        assert_eq!(one_handed_place("Left".into(), 393), Some(HandPlace { left: true, width: 314 }));
        assert_eq!(one_handed_place("Right".into(), 852), Some(HandPlace { left: false, width: 420 }));
        assert_eq!(one_handed_place("Right".into(), 200), None, "no room beside");
    }
}
