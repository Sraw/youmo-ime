// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The number keyboard (ime-core's `NumberPad` and `FieldPad`).

use youmo_scene::keys::scroll_defaults;

use crate::field::NumberKind;
use crate::im_keyboards::CustomChoice;
use crate::keyboard_names;
use crate::layout_switch::Target;
use crate::panel_layouts;

/// Every 123 key names it.
pub const FULL_LAYOUT: &str = "Number";

/// [Full](NumberPad::Full) from the 123 key and for every number field, a phone's and a date's too, as what a field
/// declares often is not what it takes (an amount declared decimal that takes a minus) and a field drops what it
/// refuses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NumberPad {
    Full,
}

impl NumberPad {
    pub const ALL: [Self; 1] = [Self::Full];

    /// None for the letters.
    pub fn of(kind: Option<NumberKind>) -> Option<Self> {
        kind.map(|_| Self::Full)
    }

    /// A user layout drawn there too; None for none of them.
    pub fn shown_by(name: &str) -> Option<Self> {
        let base = keyboard_names::base(name);
        Self::ALL.into_iter().find(|p| p.layout() == base)
    }

    /// The scroll list its column shows, the signs beside the digits.
    pub fn list(self) -> &'static str {
        scroll_defaults::NUMBER
    }

    pub fn layout(self) -> &'static str {
        FULL_LAYOUT
    }

    /// As number.xml's `pad=` and a layout's `pads=` name it.
    pub fn id(self) -> &'static str {
        "full"
    }
}

/// The number keyboard a field opens with, the user's own board where it serves the pad.
#[derive(Default)]
pub struct FieldPad {
    pub field: Option<NumberPad>,
    /// None: the app's; a file replaced is a keyboard made anew ([keyboard_names::of]).
    pub numbers: Option<CustomChoice>,
}

impl FieldPad {
    pub fn known<'a>(&self, current: &'a str) -> &'a str {
        if NumberPad::shown_by(current).is_some() { FULL_LAYOUT } else { current }
    }

    /// The number keyboard as drawn now (the app's or the user's board), even where the switching saw it shown already.
    pub fn shown(&self, target: Target, current: &str) -> Target {
        let name = match target {
            Target::Keyboard(name) => name,
            Target::Unchanged => self.known(current).into(),
            Target::SymbolPicker => return target,
        };
        let pad = self.field.filter(|_| name == FULL_LAYOUT).or_else(|| NumberPad::shown_by(&name));
        let layout = match pad {
            Some(p) => {
                keyboard_names::of(p.layout(), self.numbers.as_ref().filter(|n| panel_layouts::draws(Some(n), p)))
            }
            None => name,
        };
        if layout == current { Target::Unchanged } else { Target::Keyboard(layout) }
    }
}
