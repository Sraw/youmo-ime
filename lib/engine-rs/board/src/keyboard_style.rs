// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 键盘样式, 竖屏 and 横屏 each its own (ime-core's `KeyboardStyle`); one at a time, where 0.6.0's three settings lay over each
//! other.

use youmo_scene::rules::screen_shape::WIDE_DP;

use crate::board_styles::BoardStyles;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyboardStyle {
    Normal,
    /// The other boards at a side; split whatever the width.
    Split,
    Floating,
    /// At the side remembered.
    OneHanded,
}

/// What turning floating or one-handed off goes back to (横屏 split, floated, docked again is split). One-handed is over 普通 or
/// split; floating over any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Under {
    Normal,
    Split,
    OneHandedOverNormal,
    OneHandedOverSplit,
}

impl Under {
    fn of(splits: bool) -> Self {
        if splits { Self::Split } else { Self::Normal }
    }

    fn one_handed(splits: bool) -> Self {
        if splits { Self::OneHandedOverSplit } else { Self::OneHandedOverNormal }
    }

    fn splits(self) -> bool {
        matches!(self, Self::Split | Self::OneHandedOverSplit)
    }
}

/// Kotlin's enum names, as Android's ThemePrefs and HarmonyOS store them.
pub const STYLE_NAMES: [(&str, KeyboardStyle); 4] = [
    ("NORMAL", KeyboardStyle::Normal),
    ("SPLIT", KeyboardStyle::Split),
    ("FLOATING", KeyboardStyle::Floating),
    ("ONE_HANDED", KeyboardStyle::OneHanded),
];
pub const UNDER_NAMES: [(&str, Under); 4] = [
    ("NORMAL", Under::Normal),
    ("SPLIT", Under::Split),
    ("ONE_HANDED_OVER_NORMAL", Under::OneHandedOverNormal),
    ("ONE_HANDED_OVER_SPLIT", Under::OneHandedOverSplit),
];

/// Always one of the 8 meaningful pairs ([Self::of] makes any other so).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StyleState {
    style: KeyboardStyle,
    under: Under,
}

impl StyleState {
    /// A pair that means nothing (damaged, a key alone) reads as the style over 普通, or split where it `splits` by
    /// [default_splits]; none stored: that.
    pub fn of(style: Option<KeyboardStyle>, under: Option<Under>, splits: bool) -> Self {
        let under = under.unwrap_or(Under::of(splits));
        match style {
            None => Self::two_handed(splits),
            Some(KeyboardStyle::Normal) => Self::two_handed(false),
            Some(KeyboardStyle::Split) => Self::two_handed(true),
            Some(style @ KeyboardStyle::OneHanded) if matches!(under, Under::Normal | Under::Split) => {
                Self { style, under }
            }
            Some(style @ KeyboardStyle::OneHanded) => Self { style, under: Under::of(splits) },
            Some(style @ KeyboardStyle::Floating) => Self { style, under },
        }
    }

    /// [Self::of] the names stored ("" or one not known: none).
    pub fn stored(style: &str, under: &str, splits: bool) -> Self {
        let style = STYLE_NAMES.iter().find(|(n, _)| *n == style).map(|(_, s)| *s);
        let under = UNDER_NAMES.iter().find(|(n, _)| *n == under).map(|(_, u)| *u);
        Self::of(style, under, splits)
    }

    pub fn style(&self) -> KeyboardStyle {
        self.style
    }

    pub fn under(&self) -> Under {
        self.under
    }

    /// Split now, or what floating or one-handed goes back to (Android's KeyboardStyles.offersSplitDock): where 键盘停靠
    /// means something.
    pub fn offers_split_dock(&self) -> bool {
        self.style == KeyboardStyle::Split || self.under.splits()
    }

    fn two_handed(splits: bool) -> Self {
        Self { style: if splits { KeyboardStyle::Split } else { KeyboardStyle::Normal }, under: Under::of(splits) }
    }

    /// One-handed over what was under floating, floating over what there is.
    #[must_use]
    pub fn set(self, to: KeyboardStyle) -> Self {
        let splits = self.under.splits();
        match to {
            KeyboardStyle::Normal | KeyboardStyle::Split => Self::two_handed(to == KeyboardStyle::Split),
            _ if to == self.style => self,
            KeyboardStyle::Floating if self.style == KeyboardStyle::OneHanded => {
                Self { style: to, under: Under::one_handed(splits) }
            }
            KeyboardStyle::OneHanded | KeyboardStyle::Floating => Self { style: to, under: Under::of(splits) },
        }
    }

    /// What was under it, one-handed as it was.
    #[must_use]
    pub fn floating_off(self) -> Self {
        let splits = self.under.splits();
        match (self.style, self.under) {
            (KeyboardStyle::Floating, Under::Normal | Under::Split) => Self::two_handed(splits),
            (KeyboardStyle::Floating, _) => Self { style: KeyboardStyle::OneHanded, under: Under::of(splits) },
            _ => self,
        }
    }

    #[must_use]
    pub fn one_handed_off(self) -> Self {
        if self.style == KeyboardStyle::OneHanded { Self::two_handed(self.under.splits()) } else { self }
    }
}

/// 竖屏 普通; 横屏 split from [WIDE_DP], as 0.6.0's 屏幕够宽时 (a phone on its side with a 3-button bar measures under 600 dp).
pub fn default_splits(landscape: bool, width_dp: i32) -> bool {
    landscape && width_dp >= WIDE_DP
}

/// Android's KeyboardStyles.splitDockOffered, the settings page's 分体时其他面板: a board of its own style (`boards`, as
/// stored) splits, or either shape by its stored style
/// ([portrait] then [turned]: style and under), so 键盘停靠 means something. [screens]: the upright screen's then the turned
/// one's `screen_shape::landscape` and width in dp. Each shape is read as the shape it is asked for at the width of a
/// screen of that shape; a tablet is 横屏 both ways, so 竖屏's is read at the upright width, where it does not split by
/// default: the keyboard never shows 竖屏's there.
pub fn split_dock_offered(
    portrait: (&str, &str),
    turned: (&str, &str),
    screens: [(bool, i32); 2],
    boards: &str,
) -> bool {
    BoardStyles::read(boards).any_splits()
        || [false, true].into_iter().any(|landscape| {
            let width = screens.into_iter().find(|s| s.0 == landscape).unwrap_or(screens[0]).1;
            let (style, under) = if landscape { turned } else { portrait };
            StyleState::stored(style, under, default_splits(landscape, width)).offers_split_dock()
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split060 {
    Auto,
    Always,
    Off,
}

/// A None is not written, its default read.
pub type Stored = (Option<KeyboardStyle>, Option<Under>);

/// 0.6.0's three settings as each shape, upright then turned, showed them.
pub fn from_060(split: Split060, one_handed: bool, floating: bool) -> [Stored; 2] {
    // split held one-handed down in 0.6.0
    let shown = |splits: bool| {
        let docked = StyleState::two_handed(splits);
        let docked = if one_handed && !splits { docked.set(KeyboardStyle::OneHanded) } else { docked };
        let shown = if floating { docked.set(KeyboardStyle::Floating) } else { docked };
        (Some(shown.style), Some(shown.under))
    };
    // 竖屏 is under 600 dp: 屏幕够宽时 did not split there
    let portrait = shown(split == Split060::Always);
    let auto = (floating.then_some(KeyboardStyle::Floating), None);
    [portrait, if split == Split060::Auto { auto } else { portrait }]
}

#[cfg(test)]
mod tests {
    use super::*;

    const PHONE: [(bool, i32); 2] = [(false, 393), (true, 851)];

    // KeyboardStylesTest.theOtherPanelsWhereSplitIsOrIsUnder's and HarmonyOS's settings page's cases
    #[test]
    fn the_dock_is_offered_where_either_shape_splits() {
        assert!(split_dock_offered(("", ""), ("", ""), PHONE, ""), "a phone on its side splits");
        assert!(!split_dock_offered(("", ""), ("NORMAL", "NORMAL"), PHONE, ""));
        assert!(split_dock_offered(("", ""), ("FLOATING", "SPLIT"), PHONE, ""), "floating over split");
        assert!(split_dock_offered(("SPLIT", "SPLIT"), ("NORMAL", "NORMAL"), PHONE, ""));
        assert!(!split_dock_offered(("", ""), ("", ""), [(false, 320), (true, 560)], ""), "too narrow either way");
    }

    #[test]
    fn the_dock_is_offered_where_one_board_splits() {
        let normal = ("NORMAL", "NORMAL");
        assert!(split_dock_offered(normal, normal, PHONE, "landscape SPLIT nine"));
        assert!(!split_dock_offered(normal, normal, PHONE, "landscape NORMAL nine"));
    }

    // a tablet is 横屏 both ways and shows 横屏's alone: 竖屏's unstored does not split at the upright width
    #[test]
    fn a_tablet_reads_its_upright_shape_as_upright() {
        let tablet = [(true, 800), (true, 1280)];
        assert!(!split_dock_offered(("", ""), ("NORMAL", "NORMAL"), tablet, ""));
        assert!(split_dock_offered(("", ""), ("", ""), tablet, ""));
        let unfolded = [(true, 673), (true, 841)];
        assert!(!split_dock_offered(("", ""), ("NORMAL", "NORMAL"), unfolded, ""));
    }

    #[test]
    fn a_name_not_known_is_none_stored() {
        assert_eq!(StyleState::stored("", "", true).style(), KeyboardStyle::Split);
        assert_eq!(StyleState::stored("SIDEWAYS", "", false).style(), KeyboardStyle::Normal);
        assert_eq!(StyleState::stored("FLOATING", "ONE_HANDED_OVER_SPLIT", false).under(), Under::OneHandedOverSplit);
    }
}
