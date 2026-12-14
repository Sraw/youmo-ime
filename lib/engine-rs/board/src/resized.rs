// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
//! A window's change of size (folded, unfolded, turned, a tablet's split view): one rule for every platform's callback.
use youmo_scene::rules::screen_shape::{Caps, ScreenClass, screen_class};

/// What a size change does to each piece of the keyboard's state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fate {
    /// As it was: the size is not the user's doing.
    Kept,
    /// As the system's touch cancel: nothing typed, nothing deleted.
    Cancelled,
    /// Laid out for the old size, its places mean nothing now.
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Code,
    CandidatePage,
    Learning,
    HeldKey,
    LongPressPopup,
    Glide,
    Stroke,
    SpaceCursor,
    CandidateMenu,
    ExpandedCandidates,
    EmojiTones,
}

impl Part {
    pub const ALL: [Part; 11] = [
        Part::Code,
        Part::CandidatePage,
        Part::Learning,
        Part::HeldKey,
        Part::LongPressPopup,
        Part::Glide,
        Part::Stroke,
        Part::SpaceCursor,
        Part::CandidateMenu,
        Part::ExpandedCandidates,
        Part::EmojiTones,
    ];

    pub fn fate(self) -> Fate {
        match self {
            Part::Code | Part::CandidatePage | Part::Learning => Fate::Kept,
            Part::HeldKey | Part::LongPressPopup | Part::Glide | Part::Stroke | Part::SpaceCursor => Fate::Cancelled,
            Part::CandidateMenu | Part::ExpandedCandidates | Part::EmojiTones => Fate::Closed,
        }
    }
}

/// The new size's class; the touches are let go by the caller ([crate::key_touches::Touches::resized]).
pub fn resized(width_dp: i32, height_dp: i32, caps: Caps) -> ScreenClass {
    screen_class(width_dp, height_dp, caps)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_and_its_page_stay_touches_go_overlays_close() {
        for (p, f) in [
            (Part::Code, Fate::Kept),
            (Part::CandidatePage, Fate::Kept),
            (Part::Learning, Fate::Kept),
            (Part::HeldKey, Fate::Cancelled),
            (Part::LongPressPopup, Fate::Cancelled),
            (Part::Glide, Fate::Cancelled),
            (Part::Stroke, Fate::Cancelled),
            (Part::SpaceCursor, Fate::Cancelled),
            (Part::CandidateMenu, Fate::Closed),
            (Part::ExpandedCandidates, Fate::Closed),
            (Part::EmojiTones, Fate::Closed),
        ] {
            assert_eq!(f, p.fate(), "{p:?}");
        }
        assert_eq!(11, Part::ALL.len());
    }

    #[test]
    fn folding_and_unfolding_reclass_the_screen() {
        assert_eq!(ScreenClass::Large, resized(673, 841, Caps::ALL));
        assert_eq!(ScreenClass::Phone, resized(337, 841, Caps::ALL));
        assert_eq!(ScreenClass::Phone, resized(834, 1194, Caps::NONE));
    }
}
