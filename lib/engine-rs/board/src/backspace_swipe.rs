// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Swiping across backspace (ime-core's `BackspaceSwipeBehavior`): with nothing composed, dragging left grows a selection
//! deleted on release; while composing, left resets the composition and right does nothing. Decided on the first move and
//! held till the lift. Every touch starts with [BackspaceSwipe::on_touch_down]: a cancelled one gets no
//! [BackspaceSwipe::on_release], and its reading must not carry over.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BackspaceSwipe {
    #[default]
    Stopped,
    Selection,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    DeleteSelection,
    ResetComposition,
    None,
}

impl BackspaceSwipe {
    /// Whatever an earlier, cancelled one left behind no longer applies.
    pub fn on_touch_down(&mut self) {
        *self = Self::Stopped;
    }

    /// Whether it extends the selection: a reset gesture acts only on release. `composing`: a preedit as the gesture
    /// begins (predictions with nothing typed are not); read on the first move only.
    pub fn on_move(&mut self, composing: bool) -> bool {
        if *self == Self::Stopped {
            *self = if composing { Self::Reset } else { Self::Selection };
        }
        *self == Self::Selection
    }

    /// `total_count` negative is leftwards: a reset fires only leftwards.
    pub fn on_release(&mut self, total_count: i32) -> Release {
        match std::mem::take(self) {
            Self::Selection => Release::DeleteSelection,
            Self::Reset if total_count < 0 => Release::ResetComposition,
            Self::Reset | Self::Stopped => Release::None,
        }
    }
}
