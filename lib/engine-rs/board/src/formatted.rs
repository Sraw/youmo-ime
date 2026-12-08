// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The engine's preedit as the field shows it (ime-core `core/FormattedText`, the part editing reads).

use crate::text::code_points;

/// Pieces of text with their format flags; `cursor` in UTF-16 units, negative for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedText {
    pub strings: Vec<Vec<u16>>,
    pub flags: Vec<i32>,
    pub cursor: i32,
}

impl Default for FormattedText {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl FormattedText {
    pub const EMPTY: FormattedText = FormattedText { strings: Vec::new(), flags: Vec::new(), cursor: -1 };

    pub fn length(&self) -> i32 {
        self.strings.iter().map(|s| s.len() as i32).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.strings.iter().all(|s| s.is_empty())
    }

    pub fn text(&self) -> Vec<u16> {
        self.strings.concat()
    }

    /// Equal but for the cursor.
    pub fn span_equals(&self, other: &FormattedText) -> bool {
        self.flags == other.flags && self.strings == other.strings
    }

    /// Code points in the first `end_index` units.
    pub fn code_point_count_until(&self, end_index: i32) -> i32 {
        let mut count = 0;
        let mut length = 0;
        for s in &self.strings {
            let total = length + s.len() as i32;
            if total < end_index {
                count += code_points(s).count() as i32;
                length = total;
            } else {
                count += code_points(&s[..(end_index - length) as usize]).count() as i32;
                break;
            }
        }
        count
    }
}
