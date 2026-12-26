//! 单手模式 for the keyboard: board's `keyboard_style` over the settings Android stores it in
//! (`keyboard_style_portrait` and `_under`, `one_handed_side`), and where the scene puts the keys (`split_keyboard`).
//! An iOS keyboard neither splits nor floats.

use crate::panics::calm;
use youmo_board::floating_switch::{Move, board_move};
use youmo_board::keyboard_style::{KeyboardStyle, StyleState, Under};
use youmo_board::motion::{Curve, Motion, Settings};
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
    calm(|| false, || state(&style, &under).style() == KeyboardStyle::OneHanded)
}

/// The toolbar's 单手模式: on, or back to what was under it.
#[uniffi::export]
pub fn one_handed_toggled(style: String, under: String) -> StoredStyle {
    calm(
        || StoredStyle { style: style.clone(), under: under.clone() },
        || {
            let s = state(&style, &under);
            stored(if s.style() == KeyboardStyle::OneHanded {
                s.one_handed_off()
            } else {
                s.set(KeyboardStyle::OneHanded)
            })
        },
    )
}

/// 竖屏键盘样式, 横屏键盘样式 picked: 单手 or 普通.
#[uniffi::export]
pub fn keyboard_style_picked(style: String, under: String, one_handed: bool) -> StoredStyle {
    let to = if one_handed { KeyboardStyle::OneHanded } else { KeyboardStyle::Normal };
    calm(|| StoredStyle { style: style.clone(), under: under.clone() }, || stored(state(&style, &under).set(to)))
}

/// The keys moved by 单手模式, from `full`, `left` or `right` to another: [widens] from where they were, or slides from
/// there, over [ms] by [curve] (a cubic Bézier's two points).
#[derive(uniffi::Record, Clone, Debug, PartialEq)]
pub struct HandMove {
    pub widens: bool,
    pub ms: i64,
    pub curve: Vec<f32>,
}

/// None: at once, for the same place or with animation off ([still]).
#[uniffi::export]
pub fn hand_move(was: String, now: String, still: bool) -> Option<HandMove> {
    let side = |s: &str| match s {
        "left" => Some(Dock::Left),
        "right" => Some(Dock::Right),
        _ => None,
    };
    calm(
        || None,
        || {
            let widens = match board_move(true, true, side(&was), side(&now)) {
                Move::None => return None,
                Move::Slide => false,
                Move::Widen => true,
            };
            let ms = Motion::Long.enter(&Settings { disabled: still, ..Settings::default() });
            (ms > 0).then(|| HandMove { widens, ms, curve: Curve::Move.points().to_vec() })
        },
    )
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
    calm(
        || None,
        || {
            let dock = if side == "Left" { Dock::Left } else { Dock::Right };
            split_keyboard::placement(dock, Dock::Right, false, true, width)
                .map(|p| HandPlace { left: p.side == Dock::Left, width: p.width_dp })
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_slides_over_and_widens_back_and_animation_off_moves_nothing() {
        let to = |was: &str, now: &str, still| hand_move(was.into(), now.into(), still).map(|m| (m.widens, m.ms));
        assert_eq!(Some((false, 150)), to("full", "right", false));
        assert_eq!(Some((false, 150)), to("right", "left", false));
        assert_eq!(Some((true, 150)), to("left", "full", false));
        assert_eq!(None, to("left", "left", false));
        assert_eq!(None, to("right", "left", true));
    }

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
    fn the_settings_page_picks_either() {
        let on = keyboard_style_picked(String::new(), String::new(), true);
        assert_eq!(on, StoredStyle { style: "ONE_HANDED".into(), under: "NORMAL".into() });
        assert_eq!(keyboard_style_picked(on.style.clone(), on.under.clone(), true), on);
        // a backup's split under it goes too: 普通 is what was picked
        let off = keyboard_style_picked("ONE_HANDED".into(), "SPLIT".into(), false);
        assert_eq!(off, StoredStyle { style: "NORMAL".into(), under: "NORMAL".into() });
    }

    #[test]
    fn androids_floating_over_one_handed_is_shown_one_handed() {
        // a backup's floating, which iOS cannot: what is under it
        assert!(one_handed("FLOATING".into(), "ONE_HANDED_OVER_NORMAL".into()));
        assert!(one_handed("ONE_HANDED".into(), "SPLIT".into()));
        assert!(!one_handed("FLOATING".into(), "NORMAL".into()));
    }

    /// iPad sizes in pt, turned (mini, 11-inch, 13-inch): the rows' height still turns on the short side alone at
    /// 600 pt, and iOS offers no side area, so large screens' new rules leave an iPad as it was.
    #[test]
    fn test_ipad_unchanged() {
        use crate::sizes_door::{SizeSettings, keyboard_room};
        let keys = |w: f64, h: f64| {
            keyboard_room(None, w, h, 0.0, SizeSettings::default(), 16, String::new(), String::new(), false).keys
        };
        assert!(keys(1000.0, 600.0) > keys(1000.0, 599.0), "turned, 600 pt high: an iPad's taller rows");
        for (w, h) in [(744.0, 1133.0), (834.0, 1194.0), (1032.0, 1376.0)] {
            assert!(keys(h, w) > keys(h, 599.0), "{h}x{w}: a large screen's rows");
        }
        let mut ios = youmo_settings::schema::schema().into_iter().filter(|d| d.platforms.contains(&"ios"));
        assert!(ios.all(|d| d.key != "wide_side"), "no side area on iOS");
        assert!(!one_handed("SPLIT".into(), "NORMAL".into()), "an Android backup's split: the normal keyboard");
    }

    #[test]
    fn the_keys_take_most_of_the_width_at_the_side() {
        assert_eq!(one_handed_place("Left".into(), 393), Some(HandPlace { left: true, width: 314 }));
        assert_eq!(one_handed_place("Right".into(), 852), Some(HandPlace { left: false, width: 420 }));
        assert_eq!(one_handed_place("Right".into(), 200), None, "no room beside");
    }
}
