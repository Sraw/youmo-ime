// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The keyboard's views made anew or shown again (ime-core's `ViewRebuild` and `InputViewShown`).

/// Why the keyboard's views are made anew, and what becomes of half-typed input. A setting that swaps the keyboard ends what
/// was typed first, as leaving the field does (kept, the 14 keys' codes went on in the full keyboard's session). A view made
/// anew always shows the engine's whole state, never only its own events'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewRebuild {
    /// From the settings or the keyboard itself.
    Setting,
    /// 键盘样式 changed (floating, split, the handle dragged): the same keyboard laid out another way; what is typed stays.
    Style,
    /// 候选词注音 changed: only the bar's height; what is typed stays, annotated anew.
    Reading,
    /// The system asked with nothing changed by the user: what is typed stays.
    System,
    /// Seen as a field starts: the field before already took what was typed.
    Language,
    /// The window folded, unfolded or turned: the code goes on as [`crate::resized`] says, the old views' touches and menus go
    /// with them.
    Resized,
}

impl ViewRebuild {
    pub const ALL: [Self; 6] = [Self::Setting, Self::Style, Self::Reading, Self::System, Self::Language, Self::Resized];

    /// As leaving the field: the code dropped, the field's text committed.
    pub fn ends_composition(self) -> bool {
        self == Self::Setting
            || (self == Self::Resized && crate::resized::Part::Code.fate() != crate::resized::Fate::Kept)
    }
}

/// From Android 11 hiding the keyboard tells its view GONE by hand and showing it tells nothing back; the window's own
/// VISIBLE comes only where it went away in between, so a quick hide and show (the app remade for dark mode) left it GONE.
#[derive(Clone, Copy, Debug, Default)]
pub struct InputViewShown {
    hidden: bool,
}

impl InputViewShown {
    pub fn hidden(&mut self) {
        self.hidden = true;
    }

    /// At a show: true where the view is to be told VISIBLE, hidden since the last show while its window stayed.
    pub fn shown(&mut self, window_visible: bool) -> bool {
        std::mem::take(&mut self.hidden) && window_visible
    }
}
