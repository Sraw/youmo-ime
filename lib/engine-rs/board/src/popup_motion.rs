// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! How a key's bubble, its long press's keys and its menu come and go: what the theme says (`appear`, `transition`), else a
//! bubble is there at once and the keys and menus grow out of the key. A platform plays a [Move] on a layer or a view of the
//! popup's own, about the middle of the key pressed; nothing is drawn again for it.

use youmo_scene::engine::popups::PopupMotion;

use crate::motion::{Curve, Motion, Points, Settings, easing};
use crate::popup_layout::preview_moves;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    Preview,
    Keys,
    Menu,
}

impl Popup {
    /// By the theme's name of it.
    pub fn of(widget: &str) -> Option<Self> {
        Some(match widget {
            "preview" => Self::Preview,
            "popup" => Self::Keys,
            "menu" => Self::Menu,
            _ => return None,
        })
    }
}

/// Coming: faded in, from `scale` of its size and `rise_dp` below its place. Going: faded out alone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub ms: i32,
    pub scale: f32,
    pub rise_dp: f32,
    pub curve: Points,
}

/// None: at once.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moves {
    pub coming: Option<Move>,
    pub going: Option<Move>,
}

/// `appear="scale"`'s first size.
pub const SCALE_FROM: f32 = 0.6;
/// `appear="rise"`'s way.
pub const RISE_DP: f32 = 12.0;
/// The app's own, where the theme says nothing.
pub const POP_FROM: f32 = 0.9;

/// By the theme's `motion` (None: it has none, or nothing of a theme's moves now), else the app's own way by `settings`.
pub fn moves(popup: Popup, motion: Option<&PopupMotion>, settings: &Settings) -> Moves {
    let enter = |ms, scale, rise_dp| Move { ms, scale, rise_dp, curve: Curve::Enter.points() };
    let themes = motion.and_then(|m| m.appear.as_ref()).map(|a| match a.kind.as_str() {
        "scale" => enter(a.ms, SCALE_FROM, 0.0),
        "rise" => enter(a.ms, 1.0, RISE_DP),
        _ => enter(a.ms, 1.0, 0.0),
    });
    let own = || {
        let ms = Motion::Short.enter(settings) as i32;
        (popup != Popup::Preview && ms > 0).then(|| enter(ms, POP_FROM, 0.0))
    };
    let going = motion.and_then(|m| m.going.as_ref());
    // a theme's 0 ms is at once: Core Animation takes a time of 0 for its own quarter second
    let timed = |m: &Move| m.ms > 0;
    Moves {
        coming: themes.or_else(own).filter(timed),
        going: going.map(|t| Move { ms: t.ms, scale: 1.0, rise_dp: 0.0, curve: easing(&t.easing) }).filter(timed),
    }
}

/// [moves] of one shown now, a bubble `since` ms after the last: one sooner than its motion takes, as a key typed fast,
/// neither comes nor goes moving.
pub fn shown(popup: Popup, motion: Option<&PopupMotion>, since: i64, settings: &Settings) -> Moves {
    let ms = |m: &PopupMotion| (m.appear.as_ref().map(|a| a.ms), m.going.as_ref().map(|t| t.ms));
    let fast =
        popup == Popup::Preview && motion.map(ms).is_some_and(|(appear, going)| !preview_moves(since, appear, going));
    if fast { Moves::default() } else { moves(popup, motion, settings) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_scene::theme::{Appear, Transition};

    fn motion(kind: &str, ms: i32, going: i32) -> PopupMotion {
        let going = Transition { ms: going, easing: "ease-out".into() };
        PopupMotion { appear: Some(Appear { kind: kind.into(), ms }), going: Some(going) }
    }

    #[test]
    fn a_theme_says_how_its_popups_come_and_go() {
        let on = Settings::default();
        let m = moves(Popup::Keys, Some(&motion("scale", 150, 100)), &on);
        assert_eq!(m.coming, Some(Move { ms: 150, scale: 0.6, rise_dp: 0.0, curve: [0.05, 0.7, 0.1, 1.0] }));
        assert_eq!(m.going, Some(Move { ms: 100, scale: 1.0, rise_dp: 0.0, curve: [0.0, 0.0, 0.58, 1.0] }));
        let rise = moves(Popup::Preview, Some(&motion("rise", 100, 120)), &on).coming.unwrap();
        assert_eq!((rise.scale, rise.rise_dp), (1.0, 12.0));
        let fade = moves(Popup::Menu, Some(&motion("fade", 80, 0)), &on).coming.unwrap();
        assert_eq!((fade.ms, fade.scale, fade.rise_dp), (80, 1.0, 0.0));
    }

    #[test]
    fn without_one_only_the_keys_and_menus_grow_and_nothing_with_animation_off() {
        let grows = Some(Move { ms: 100, scale: 0.9, rise_dp: 0.0, curve: [0.05, 0.7, 0.1, 1.0] });
        for popup in [Popup::Keys, Popup::Menu] {
            assert_eq!(moves(popup, None, &Settings::default()), Moves { coming: grows, going: None });
            let off = [Settings { system_scale: 0.0, disabled: false }, Settings { system_scale: 1.0, disabled: true }];
            off.iter().for_each(|s| assert_eq!(moves(popup, None, s), Moves::default()));
        }
        assert_eq!(moves(Popup::Preview, None, &Settings::default()), Moves::default());
    }

    #[test]
    fn a_theme_whose_times_are_0_has_its_popups_there_and_gone_at_once() {
        for popup in [Popup::Preview, Popup::Keys, Popup::Menu] {
            assert_eq!(moves(popup, Some(&motion("fade", 0, 0)), &Settings::default()), Moves::default());
        }
    }

    #[test]
    fn a_bubble_typed_fast_does_not_move_and_a_long_press_always_does() {
        let (m, on) = (motion("rise", 100, 120), Settings::default());
        assert_eq!(shown(Popup::Preview, Some(&m), 119, &on), Moves::default());
        assert!(shown(Popup::Preview, Some(&m), 120, &on).coming.is_some());
        assert!(shown(Popup::Keys, Some(&m), 0, &on).coming.is_some());
    }
}
