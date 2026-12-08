// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Which of its three faces the bar has and what the candidates' ⌄ does (ime-core's `KawaiiBarStateMachine` and
//! `ExpandButtonStateMachine`). Each call answers the new state, None where it stays.

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Face {
    #[default]
    Idle,
    Candidate,
    /// A panel's.
    Title,
}

#[derive(Debug)]
pub struct BarState {
    face: Face,
    preedit_empty: bool,
    candidates_empty: bool,
}

impl Default for BarState {
    fn default() -> Self {
        Self { face: Face::Idle, preedit_empty: true, candidates_empty: true }
    }
}

impl BarState {
    pub fn face(&self) -> Face {
        self.face
    }

    pub fn preedit(&mut self, empty: bool) -> Option<Face> {
        self.preedit_empty = empty;
        self.turn(match self.face {
            Face::Candidate if empty => Face::Idle,
            Face::Idle if !empty && !self.candidates_empty => Face::Candidate,
            stays => stays,
        })
    }

    pub fn candidates(&mut self, empty: bool) -> Option<Face> {
        self.candidates_empty = empty;
        self.turn(match self.face {
            Face::Idle if !empty => Face::Candidate,
            Face::Candidate if empty && self.preedit_empty => Face::Idle,
            stays => stays,
        })
    }

    pub fn panel_opened(&mut self) -> Option<Face> {
        self.turn(Face::Title)
    }

    /// Any window's, the keyboard's too.
    pub fn window_closed(&mut self) -> Option<Face> {
        self.turn(match self.face {
            Face::Title if self.candidates_empty => Face::Idle,
            Face::Title => Face::Candidate,
            stays => stays,
        })
    }

    fn turn(&mut self, to: Face) -> Option<Face> {
        turned(&mut self.face, to)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Expand {
    /// A tap opens the expanded page.
    Opens,
    /// A tap goes back to the keyboard.
    Closes,
    #[default]
    Hidden,
}

#[derive(Debug)]
pub struct ExpandButton {
    state: Expand,
    empty: bool,
}

impl Default for ExpandButton {
    fn default() -> Self {
        Self { state: Expand::Hidden, empty: true }
    }
}

impl ExpandButton {
    pub fn state(&self) -> Expand {
        self.state
    }

    /// `empty`: no candidate past the bar's.
    pub fn updated(&mut self, empty: bool) -> Option<Expand> {
        self.empty = empty;
        let to = if self.state == Expand::Closes { Expand::Closes } else { self.shut() };
        turned(&mut self.state, to)
    }

    pub fn attached(&mut self) -> Option<Expand> {
        let to = if self.state == Expand::Opens { Expand::Closes } else { self.state };
        turned(&mut self.state, to)
    }

    /// `empty` as [updated](Self::updated)'s.
    pub fn detached(&mut self, empty: bool) -> Option<Expand> {
        self.empty = empty;
        let to = if self.state == Expand::Closes { self.shut() } else { self.state };
        turned(&mut self.state, to)
    }

    fn shut(&self) -> Expand {
        if self.empty { Expand::Hidden } else { Expand::Opens }
    }
}

fn turned<T: Copy + PartialEq>(state: &mut T, to: T) -> Option<T> {
    (std::mem::replace(state, to) != to).then_some(to)
}
