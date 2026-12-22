// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `Panel` and `LayoutHint` (ime-core `host/Panel.kt`, `HostEvents.kt`).

use crate::FormattedText;

/// `LayoutHint`: what the paged window's orientation follows when automatic.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LayoutHint {
    #[default]
    NotSet,
    Vertical,
    Horizontal,
}

/// Whose temp candidate list the panel shows (`TempModeCandidates`): the list stays its owner's, which pages it
/// and picks from it, so the panel names the owner instead of sharing the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempOwner {
    QuickPhrase,
    Unicode,
    Punctuation,
}

/// `Panel.candidateList`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelList {
    Temp(TempOwner),
    /// The router's [`crate::key_router::EngineCandidateList`], kept in the context.
    Engine,
}

/// `Panel`: fcitx's `InputPanel`; the overlay (the input method's name) shows while the rest is empty.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Panel {
    pub preedit: FormattedText,
    pub client_preedit: FormattedText,
    pub aux_up: FormattedText,
    pub aux_down: FormattedText,
    pub candidate_list: Option<PanelList>,
    pub overlay_message: String,
    pub quick_phrase: bool,
    /// `preedit` is a session code, not a temp mode's text: the app may write it into the field (编码行 输入框里).
    pub code: bool,
    /// The syllables of `preedit` a tap lists, and which is listed now.
    pub code_syllables: Vec<(i32, i32)>,
    pub syllable_listed: Option<usize>,
}

impl Panel {
    /// Everything, the overlay too.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// `empty`: the overlay does not count; `list_size` is the candidate list's (its owner knows it).
    pub fn is_empty(&self, list_size: usize) -> bool {
        self.preedit.is_empty()
            && self.client_preedit.is_empty()
            && list_size == 0
            && self.aux_up.is_empty()
            && self.aux_down.is_empty()
    }
}
