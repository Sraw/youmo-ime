// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The field as the keyboard writes it (ime-core's `InputEditor`): Android's `InputConnection` in its terms, positions
//! and lengths in UTF-16 code units.

use crate::cursor::CursorRange;

pub trait Editor {
    fn is_available(&self) -> bool;

    fn commit_text(&mut self, text: &[u16], new_cursor_position: i32) -> bool;

    fn set_composing_text(&mut self, text: &[u16], new_cursor_position: i32);

    fn set_selection(&mut self, start: i32, end: i32);

    fn finish_composing_text(&mut self);

    fn set_composing_region(&mut self, start: i32, end: i32);

    /// `None`: the field gives no text.
    fn text_before_cursor(&mut self, length: i32) -> Option<Vec<u16>>;

    fn text_after_cursor(&mut self, length: i32) -> Option<Vec<u16>>;

    fn delete_surrounding_text(&mut self, before: i32, after: i32, in_code_points: bool);

    /// Kotlin's `batchEdit { }` as a pair: every `begin_batch` is followed by its `end_batch`.
    fn begin_batch(&mut self);

    fn end_batch(&mut self);

    /// The composing region when the field can give it at once (Android 13's `takeSnapshot`).
    fn composing_region(&mut self) -> Option<CursorRange> {
        None
    }
}
