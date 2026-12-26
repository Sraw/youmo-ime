// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! The keyboard's own writes told apart from the field's (ime-core's `WatchedEditor`, which Android runs; here for youmo-replay's scripts alone).

use crate::cursor::CursorRange;
use crate::editor::Editor;

/// Tells `changed` before each text or cursor change, but those made quietly (a Backspace's own, the backspace
/// swipe's selection, a copy); finishing a composition is not told.
pub struct WatchedEditor<E: Editor> {
    pub inner: E,
    changed: Box<dyn FnMut()>,
    quiet: u32,
}

impl<E: Editor> WatchedEditor<E> {
    pub fn new(inner: E, changed: Box<dyn FnMut()>) -> Self {
        Self { inner, changed, quiet: 0 }
    }

    /// Kotlin's `quietly { }` as a pair: every `begin_quiet` is followed by its `end_quiet`.
    pub fn begin_quiet(&mut self) {
        self.quiet += 1;
    }

    pub fn end_quiet(&mut self) {
        // an unpaired end wrapping round would silence every commit check for the session
        debug_assert!(self.quiet > 0, "end_quiet without begin_quiet");
        self.quiet = self.quiet.saturating_sub(1);
    }

    /// A change made past it (a menu action, a key event).
    pub fn changing(&mut self) {
        if self.quiet == 0 {
            (self.changed)();
        }
    }
}

impl<E: Editor> Editor for WatchedEditor<E> {
    fn is_available(&self) -> bool {
        self.inner.is_available()
    }

    fn commit_text(&mut self, text: &[u16], new_cursor_position: i32) -> bool {
        self.changing();
        self.inner.commit_text(text, new_cursor_position)
    }

    fn set_composing_text(&mut self, text: &[u16], new_cursor_position: i32) {
        self.changing();
        self.inner.set_composing_text(text, new_cursor_position);
    }

    fn set_selection(&mut self, start: i32, end: i32) {
        self.changing();
        self.inner.set_selection(start, end);
    }

    fn finish_composing_text(&mut self) {
        self.inner.finish_composing_text();
    }

    fn set_composing_region(&mut self, start: i32, end: i32) {
        self.inner.set_composing_region(start, end);
    }

    fn text_before_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.inner.text_before_cursor(length)
    }

    fn text_after_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.inner.text_after_cursor(length)
    }

    fn delete_surrounding_text(&mut self, before: i32, after: i32, in_code_points: bool) {
        self.changing();
        self.inner.delete_surrounding_text(before, after, in_code_points);
    }

    fn begin_batch(&mut self) {
        self.inner.begin_batch();
    }

    fn end_batch(&mut self) {
        self.inner.end_batch();
    }

    fn composing_region(&mut self) -> Option<CursorRange> {
        self.inner.composing_region()
    }
}
