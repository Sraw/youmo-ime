// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! `FormattedText` (ime-core `core/`) and `WholeTextFilter`.

use youmo_engine::text::{Text, code_point_count, offset_by_code_points};

/// `FormattedText`: pieces of text with their format flags; [cursor] in UTF-16 units, negative for none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedText {
    pub strings: Vec<Text>,
    pub flags: Vec<i32>,
    pub cursor: i32,
}

/// `TextFormatFlag`'s bits the host sets.
pub struct TextFormatFlag;

impl TextFormatFlag {
    pub const NO_FLAG: i32 = 0;
    pub const UNDERLINE: i32 = 1 << 3;
    pub const HIGH_LIGHT: i32 = 1 << 4;
    pub const DONT_COMMIT: i32 = 1 << 5;
    /// This app's own: a place read other than as typed, drawn dimmer.
    pub const CORRECTED: i32 = 1 << 9;
}

/// `FormattedText.Empty`: no cursor.
impl Default for FormattedText {
    fn default() -> Self {
        Self { strings: Vec::new(), flags: Vec::new(), cursor: -1 }
    }
}

impl FormattedText {
    pub const EMPTY: FormattedText = FormattedText { strings: Vec::new(), flags: Vec::new(), cursor: -1 };

    /// `TempKeys.text` (`Text::append`): one piece.
    pub fn of(s: Text, flags: i32, cursor: i32) -> Self {
        Self { strings: vec![s], flags: vec![flags], cursor }
    }

    pub fn is_empty(&self) -> bool {
        self.strings.iter().all(|s| s.is_empty())
    }

    /// `toString`.
    pub fn text(&self) -> Text {
        self.strings.concat()
    }
}

/// `WholeTextFilter.filter`: the text converted whole, then cut back into its pieces by their code point counts, the
/// cursor kept at the same code point.
pub fn filter_whole_text(text: &FormattedText, applies: bool, convert: impl FnOnce(&[u16]) -> Text) -> FormattedText {
    if text.is_empty() || !applies {
        return text.clone();
    }
    let old = text.text();
    let new = convert(&old);
    let new_length = code_point_count(&new);
    let strings: Vec<Text> = if text.strings.len() == 1 {
        vec![new.clone()]
    } else {
        let mut off = 0;
        let mut remain = new_length;
        text.strings
            .iter()
            .map(|segment| {
                let length = remain.min(code_point_count(segment));
                remain -= length;
                let end = offset_by_code_points(&new, off, length);
                let piece = new[off..end].to_vec();
                off = end;
                piece
            })
            .collect()
    };
    let cursor = if text.cursor > 0 {
        let chars = code_point_count(&old[..(text.cursor as usize).min(old.len())]).min(new_length);
        let joined = strings.concat();
        offset_by_code_points(&joined, 0, chars.min(code_point_count(&joined))) as i32
    } else {
        text.cursor
    };
    FormattedText { strings, flags: text.flags.clone(), cursor }
}
