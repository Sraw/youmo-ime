// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Where the code being typed shows: in the field or on the strip over the keyboard (ime-core's `CodeInField`).

use crate::cursor::CursorRange;
use crate::editor::Editor;
use crate::field::EditorTraits;
use crate::formatted::FormattedText;
use crate::session::EditingSession;
use crate::text::{code_points, is_private_use};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Route {
    Field,
    Strip,
}

#[derive(Debug, Default)]
pub struct CodeInField {
    field_takes: bool,
    fallen_back: bool,
    route: Option<Route>,
}

/// Not raw keys (no composing text), passwords, or number/phone/date fields.
pub fn takes(traits: &EditorTraits) -> bool {
    !traits.is_raw_key_input && !traits.is_password && !traits.is_number
}

impl CodeInField {
    pub fn new() -> Self {
        Self::default()
    }

    /// The field let it down once.
    pub fn fallen_back(&self) -> bool {
        self.fallen_back
    }

    /// `None` with none typed.
    pub fn route(&self) -> Option<Route> {
        self.route
    }

    /// `restarting` (the screen turned, the app restarting): a fall-back stays, as the field that let it down may be this one.
    pub fn start_input(&mut self, traits: &EditorTraits, restarting: bool) {
        self.field_takes = takes(traits);
        if !restarting {
            self.fallen_back = false;
        }
        self.route = None;
    }

    /// A browser's may differ from input's start: the later is kept.
    pub fn start_input_view(&mut self, traits: &EditorTraits) {
        self.field_takes = takes(traits);
    }

    pub fn finish_input(&mut self) {
        self.fallen_back = false;
        self.route = None;
    }

    pub fn fall_back(&mut self) {
        self.fallen_back = true;
        self.floats();
    }

    /// The field not to blame (its first write not taken): the next is decided anew.
    pub fn floats(&mut self) {
        if self.route == Some(Route::Field) {
            self.route = Some(Route::Strip);
        }
    }

    /// A code holding a keyboard's own (private use) character goes to the strip, there from then on.
    pub fn decide(
        &mut self,
        in_field: bool,
        code: Option<&[u16]>,
        selection: CursorRange,
        others_composing: bool,
    ) -> Option<Route> {
        let Some(code) = code else {
            self.route = None;
            return None;
        };
        let text = !code_points(code).any(is_private_use);
        if !text {
            self.floats();
        }
        if self.route.is_some() {
            return self.route;
        }
        let field_wants = in_field && self.field_takes && !self.fallen_back && text;
        let field_free = selection.is_empty() && selection.start >= 0 && !others_composing;
        let route = if field_wants && field_free { Route::Field } else { Route::Strip };
        self.route = Some(route);
        self.route
    }

    /// The code (`None` with none typed) written into the field or taken out of it, as decided; a write the field
    /// would not take floats it. The owner calls [CodeInField::fall_back] as the session's `fell_back` is told.
    pub fn place<E: Editor>(&mut self, session: &mut EditingSession<E>, in_field: bool, code: Option<FormattedText>) {
        let others_composing = !session.composing.is_empty() && !session.code_in_field();
        let text = code.as_ref().map(FormattedText::text);
        let route = self.decide(in_field, text.as_deref(), session.selection.latest(), others_composing);
        match code {
            Some(code) if route == Some(Route::Field) => {
                if !session.write_code(code) {
                    self.floats();
                }
            }
            _ if session.code_in_field() => session.leave_composition(false),
            _ => {}
        }
    }
}
