// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What the keyboard writes into the field and where it believes the cursor is (ime-core's `EditingSession`): the
//! composing region, commits (long ones in pieces), selections, deletions, and cursor reports reconciled with them.

use std::time::{Duration, Instant};

use crate::auto_pairs::AutoPairs;
use crate::commit_check::CommitCheck;
use crate::cursor::{CursorRange, CursorTracker};
use crate::editor::Editor;
use crate::field::EditorTraits;
use crate::field_code::FieldCode;
use crate::formatted::FormattedText;
use crate::{pieces, text};

/// Farther than this from the composition, a read back is not tried.
pub const MAX_STILL_THERE_READ: i32 = 4096;

/// What the composing text in the field is, and so how it leaves ([EditingSession::leave_composition]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The engine's own preedit in the app (English's word, handwriting's): finished in place as text.
    Text,
    /// Voice's, as it is heard.
    Provisional,
    /// The session's code as the code row shows it: taken away when proven still ours, else let go as text.
    Code,
}

/// How a provisional composition left the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    /// The cursor left it or input restarted over it: taken away here, its owner composes it anew.
    Away,
    /// The app took it (sent, cleared the field).
    Gone,
    /// Left in the field as text.
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorUpdate {
    None,
    /// The cursor moved with nothing composed: fcitx's panel belongs to where it was, so reset it.
    ResetIfNotEmpty,
    /// Move fcitx's preedit cursor unless `update_index` is stale; `lists`: a tap in the code, the syllable there listed
    /// too. The editor tells a tap and an app's own `setSelection` alike.
    MovePreeditCursor {
        code_point_position: i32,
        lists: bool,
        update_index: i32,
    },
    /// The cursor left the composition, finished in place here: a reset would commit fcitx's preedit at the new
    /// cursor, so focus out and in.
    FocusOutIn,
}

/// [EditingSession::log]'s: whether an error, the line.
pub type Log = Box<dyn FnMut(bool, &str)>;

pub struct EditingSession<E: Editor> {
    pub editor: E,
    /// Where the keyboard believes the cursor is, reconciled against the editor's reports.
    pub selection: CursorTracker,
    /// The range held as composing text, in editor coordinates.
    pub composing: CursorRange,
    pub pairs: AutoPairs,
    pub code: FieldCode,
    /// Whether each commit went in: told of every commit, report and other change made here.
    pub commits: CommitCheck,
    /// Told when a provisional composition is taken from the field by anything but its owner, and how.
    pub provisional_taken: Option<Box<dyn FnMut(Taken)>>,
    /// Told a line for the app's log (true: an error, kept in the exported one): why text was let go or cut short.
    pub log: Option<Log>,
    /// Milliseconds for [CommitCheck]'s wait.
    pub clock: Box<dyn FnMut() -> i64>,
    composing_text: FormattedText,
    kind: Kind,
    cursor_update_index: i32,
    quote_left_open: bool,
    commit_piece: usize,
    pause: Box<dyn FnMut(i64)>,
}

impl<E: Editor> EditingSession<E> {
    pub fn new(editor: E) -> Self {
        Self::with(editor, pieces::MAX, Box::new(|ms| std::thread::sleep(Duration::from_millis(ms as u64))))
    }

    pub fn with(editor: E, commit_piece: usize, pause: Box<dyn FnMut(i64)>) -> Self {
        let began = Instant::now();
        Self {
            editor,
            selection: CursorTracker::new(),
            composing: CursorRange::default(),
            pairs: AutoPairs::default(),
            code: FieldCode::default(),
            commits: CommitCheck::default(),
            provisional_taken: None,
            log: None,
            clock: Box::new(move || began.elapsed().as_millis() as i64),
            composing_text: FormattedText::EMPTY,
            kind: Kind::Text,
            cursor_update_index: 0,
            quote_left_open: false,
            commit_piece,
            pause,
        }
    }

    pub fn composing_text(&self) -> &FormattedText {
        &self.composing_text
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    pub fn provisional(&self) -> bool {
        self.kind == Kind::Provisional
    }

    pub fn code_in_field(&self) -> bool {
        self.kind == Kind::Code && !self.composing.is_empty()
    }

    /// Counts cursor reports so a job queued for one acts only if still the last; never reset.
    pub fn cursor_update_index(&self) -> i32 {
        self.cursor_update_index
    }

    /// A “ fcitx counts open was left by the last report with nothing composed: fcitx would make the next quote ”.
    pub fn quote_left_open(&self) -> bool {
        self.quote_left_open
    }

    /// The wait for a commit's report is up: where nothing went in, trust the editor's last cursor.
    pub fn judge_commit(&mut self) {
        let waiting = self.commits.waiting_len();
        if self.commits.judge(&mut self.editor) {
            self.log(&format!("a commit of {waiting} chars read back not in the field: kept"));
            let c = self.selection.current;
            self.selection.reset_to(c.start, c.end);
        }
    }

    /// Records `text` as the composing text without touching the editor.
    pub fn set_composing_text(&mut self, text: FormattedText) {
        self.composing_text = text;
    }

    pub(crate) fn log(&mut self, line: &str) {
        if let Some(f) = self.log.as_mut() {
            f(false, line);
        }
    }

    pub(crate) fn tell_taken(&mut self, how: Taken) {
        if let Some(f) = self.provisional_taken.as_mut() {
            f(how);
        }
    }

    /// Reconciles a cursor report with the prediction: an expected one only restores a composing span an
    /// `InputFilter` dropped; anything else is the user's move and becomes the truth.
    pub fn on_cursor_update(
        &mut self,
        sel_start: i32,
        sel_end: i32,
        composing_start: i32,
        composing_end: i32,
    ) -> CursorUpdate {
        let quote_open = self.pairs.quote_open();
        let update = self.reconcile(sel_start, sel_end, composing_start, composing_end);
        self.quote_left_open = quote_open && !self.pairs.quote_open() && self.composing.is_empty();
        update
    }

    fn reconcile(&mut self, sel_start: i32, sel_end: i32, composing_start: i32, composing_end: i32) -> CursorUpdate {
        self.cursor_update_index = self.cursor_update_index.wrapping_add(1);
        let update_index = self.cursor_update_index;
        self.pairs.cursor_reported();
        if !self.selection.settled() && self.selection.latest().range_equals(sel_start, sel_end) {
            self.commits.reported();
        } else {
            self.commits.moved();
        }
        if self.code_in_field() {
            return self.code_reconcile(sel_start, sel_end, composing_start, composing_end, update_index);
        }
        if self.selection.consume(sel_start, sel_end) {
            self.restore_composing_region_if_dropped(composing_start, composing_end);
            return CursorUpdate::None;
        }
        self.selection.reset_to(sel_start, sel_end);
        let reported = 0 <= composing_start && composing_start < composing_end;
        if self.provisional() && !reported && !self.provisional_still_there(sel_start, sel_end) {
            self.log("a provisional composition gone from the field: taken by the app");
            self.reset_composing_state();
            self.editor.finish_composing_text();
            self.tell_taken(Taken::Gone);
            return CursorUpdate::None;
        }
        if sel_start != sel_end || self.composing.is_empty() || !self.composing.contains(sel_start) {
            self.pairs.forget();
        }
        if self.composing.is_empty() {
            return CursorUpdate::ResetIfNotEmpty;
        }
        if sel_start != sel_end {
            return CursorUpdate::None;
        }
        if self.composing.contains(sel_start) {
            if self.provisional() {
                return CursorUpdate::None;
            }
            let position = sel_start - self.composing.start;
            if position == self.composing_text.cursor {
                return CursorUpdate::None;
            }
            let code_point_position = self.composing_text.code_point_count_until(position);
            return CursorUpdate::MovePreeditCursor { code_point_position, lists: false, update_index };
        }
        if self.provisional() {
            let (start, end) =
                if reported { (composing_start, composing_end) } else { (self.composing.start, self.composing.end) };
            self.log("cursor left a provisional composition: taken away");
            self.reset_composing_state();
            self.take_away_provisional(start, end, sel_start);
            self.tell_taken(Taken::Away);
            return CursorUpdate::None;
        }
        self.log("cursor left the composition: finish it in place, focus out/in");
        self.reset_composing_state();
        self.editor.finish_composing_text();
        CursorUpdate::FocusOutIn
    }

    /// Where a commit lands now (cursor, or the code it replaces); `None` over voice's or English's composing text.
    pub fn commit_start(&self) -> Option<i32> {
        if self.composing.is_empty() {
            Some(self.selection.latest().start)
        } else if self.code_in_field() {
            Some(self.composing.start)
        } else {
            None
        }
    }

    /// Writes the code into the field ([Kind::Code]), or false and it floats (`code.fell_back` told if let go).
    pub fn write_code(&mut self, text: FormattedText) -> bool {
        if !self.editor.is_available() {
            return false;
        }
        if text.is_empty() {
            if self.code_in_field() {
                self.code_leave(false);
            }
            return true;
        }
        if !self.code_may_write() {
            return false;
        }
        self.write(text, Kind::Code);
        self.code_wrote();
        true
    }

    /// Ends what is composed by its kind: text finished, voice's taken away, the code taken away if proven ours.
    pub fn leave_composition(&mut self, fall_back: bool) {
        match self.kind {
            Kind::Text => self.finish_composition(),
            Kind::Provisional => self.update_composing_text(FormattedText::EMPTY, false),
            Kind::Code => self.code_leave(fall_back),
        }
    }

    /// Input restarted over the code: `again` (same field), taken away when proven ours; otherwise let go unread.
    pub fn code_restarted(&mut self, again: bool) {
        if self.kind == Kind::Code {
            self.code_restart(again);
        }
    }

    /// A read before the cursor without the code in it: the engine's context never includes the code.
    pub fn before_code(&self, before: Option<Vec<u16>>) -> Option<Vec<u16>> {
        self.code_before(before)
    }

    pub fn after_code(&self, after: Option<Vec<u16>>) -> Option<Vec<u16>> {
        self.code_after(after)
    }

    /// Input restarted over a provisional composition, which the restart's focus out would leave as text: in the
    /// same field with a known selection, taken away if still there, else the app took it; otherwise left.
    pub fn provisional_restarted(&mut self, same_field: bool, sel_start: i32, sel_end: i32) {
        if !self.provisional() {
            return;
        }
        let start = self.composing.start;
        let end = self.composing.end;
        let there = same_field && sel_start >= 0 && self.provisional_still_there(sel_start, sel_end);
        self.reset_composing_state();
        if there {
            self.log("input restarted over a provisional composition: taken away");
            self.take_away_provisional(start, end, sel_start);
        } else {
            self.editor.finish_composing_text();
        }
        let how = if there {
            Taken::Away
        } else if same_field && sel_start >= 0 {
            Taken::Gone
        } else {
            Taken::Left
        };
        self.tell_taken(how);
    }

    /// Sets the region first: an editor that dropped its span would otherwise delete only the empty selection.
    fn take_away_provisional(&mut self, start: i32, end: i32, sel_start: i32) {
        let p = if sel_start >= end {
            sel_start - (end - start)
        } else if sel_start > start {
            start
        } else {
            sel_start
        };
        self.selection.predict(p, p);
        self.editor.begin_batch();
        self.editor.set_composing_region(start, end);
        self.editor.set_composing_text(&[], 1);
        self.editor.set_selection(p, p);
        self.editor.end_batch();
    }

    fn provisional_still_there(&mut self, sel_start: i32, sel_end: i32) -> bool {
        self.read_back(sel_start, sel_end).unwrap_or(true)
    }

    /// Whether the composition reads back character for character around the cursor; `None` when it cannot be
    /// told (the editor will not say, or more than [MAX_STILL_THERE_READ] away).
    pub(crate) fn read_back(&mut self, sel_start: i32, sel_end: i32) -> Option<bool> {
        let start = self.composing.start;
        let end = self.composing.end;
        if sel_start - start > MAX_STILL_THERE_READ || end - sel_end > MAX_STILL_THERE_READ {
            return None;
        }
        let read: Vec<u16> = if sel_start >= end {
            let before = self.editor.text_before_cursor(sel_start - start)?;
            if (before.len() as i32) < sel_start - start {
                return Some(false);
            }
            before[..(end - start) as usize].to_vec()
        } else if sel_end <= start {
            let after = self.editor.text_after_cursor(end - sel_end)?;
            if (after.len() as i32) < end - sel_end {
                return Some(false);
            }
            after[(start - sel_end) as usize..(end - sel_end) as usize].to_vec()
        } else if sel_start == sel_end {
            let before = self.editor.text_before_cursor(sel_start - start)?;
            let after = self.editor.text_after_cursor(end - sel_start)?;
            if (before.len() as i32) < sel_start - start || (after.len() as i32) < end - sel_start {
                return Some(false);
            }
            [before, after].concat()
        } else {
            return None;
        };
        Some(read == self.composing_text.text())
    }

    /// Shows fcitx's preedit and predicts the cursor; `provisional` for voice's.
    pub fn update_composing_text(&mut self, text: FormattedText, provisional: bool) {
        if !self.editor.is_available() {
            return;
        }
        self.write(text, if provisional { Kind::Provisional } else { Kind::Text });
    }

    /// `setComposingText` can only leave the cursor outside the text, so another position takes a `setSelection`.
    fn write(&mut self, text: FormattedText, kind: Kind) {
        self.kind = if text.length() > 0 { kind } else { Kind::Text };
        let last = self.selection.latest();
        let cursor_moves = text.length() > 0 && text.cursor >= 0 && text.cursor + self.composing.start != last.start;
        let same = self.composing_text.span_equals(&text);
        if same && !cursor_moves {
            // the code's cursor where a tap put it already: the next tap is told from there
            if self.kind == Kind::Code {
                self.composing_text = text;
            }
            return;
        }
        self.editor.begin_batch();
        if same {
            if text.length() > 0 && text.cursor >= 0 {
                let p = text.cursor + self.composing.start;
                if p != last.start {
                    self.selection.predict(p, p);
                    self.editor.set_selection(p, p);
                }
            }
        } else if text.is_empty() {
            let p = if self.composing.is_empty() { last.start } else { self.composing.start };
            self.selection.predict(p, p);
            self.composing.clear();
            self.editor.set_composing_text(&[], 1);
        } else {
            let start = if self.composing.is_empty() { last.start } else { self.composing.start };
            self.composing.update(start, start + text.length());
            if text.cursor == text.length() || text.cursor < 0 {
                self.selection.predict(self.composing.end, self.composing.end);
                self.editor.set_composing_text(&text.text(), 1);
            } else {
                let p = text.cursor + self.composing.start;
                self.selection.predict(p, p);
                self.editor.set_composing_text(&text.text(), 1);
                self.editor.set_selection(p, p);
            }
        }
        self.composing_text = text;
        self.editor.end_batch();
    }

    pub fn reset_composing_state(&mut self) {
        self.composing.clear();
        self.composing_text = FormattedText::EMPTY;
        self.kind = Kind::Text;
    }

    /// Leaves the composition in the editor as text and forgets it here.
    pub fn finish_composition(&mut self) {
        if !self.editor.is_available() || self.composing.is_empty() {
            return;
        }
        self.reset_composing_state();
        self.editor.finish_composing_text();
    }

    /// Replaces `before`/`after` units around the cursor with `text` in one change the editor sees whole.
    pub fn replace_around(&mut self, before: i32, after: i32, text: &[u16], cursor: i32) {
        if !self.editor.is_available() {
            return;
        }
        self.editor.begin_batch();
        if before > 0 || after > 0 {
            self.delete_surrounding(before, after, false);
        }
        self.commit_text(text, cursor);
        self.editor.end_batch();
    }

    /// Commits `text` over the composing region or selection; a long text goes in pieces in one batch. Returns what
    /// went in (`text`, or its start if cut short); empty with no editor. `cursor` -1: after the text.
    pub fn commit_text(&mut self, text: &[u16], cursor: i32) -> Vec<u16> {
        if !self.editor.is_available() {
            return Vec::new();
        }
        let plain = self.composing.is_empty();
        let latest = self.selection.latest();
        let before =
            if latest.start >= 0 { self.commits.before(&mut self.editor, text, latest.start, plain) } else { None };
        let length = text.len() as i32;
        if !self.composing.is_empty() && self.composing_text.text() == text {
            let c = if cursor == -1 { length } else { cursor };
            let target = self.composing.start + c;
            self.reset_composing_state();
            self.editor.begin_batch();
            if self.selection.latest().start != target {
                self.selection.predict(target, target);
                self.editor.set_selection(target, target);
            }
            self.editor.finish_composing_text();
            self.editor.end_batch();
            self.told_committed(text, before.as_deref(), -1);
            return text.to_vec();
        }
        let start = if self.composing.is_empty() { latest.start } else { self.composing.start };
        self.reset_composing_state();
        let pieces = pieces::split(text, self.commit_piece);
        if pieces.len() > 1 {
            let went = self.commit_pieces(start, &pieces, cursor);
            let went = text[..went as usize].to_vec();
            self.told_committed(&went, before.as_deref(), -1);
            return went;
        } else if cursor == -1 {
            self.selection.predict(start + length, start + length);
            self.editor.commit_text(text, 1);
            self.told_committed(text, before.as_deref(), if plain { start + length } else { -1 });
            return text.to_vec();
        } else {
            let target = start + cursor;
            self.selection.predict(target, target);
            self.editor.begin_batch();
            self.editor.commit_text(text, 1);
            self.editor.set_selection(target, target);
            self.editor.end_batch();
        }
        self.told_committed(text, before.as_deref(), -1);
        text.to_vec()
    }

    fn told_committed(&mut self, text: &[u16], before: Option<&[u16]>, at: i32) {
        let now = (self.clock)();
        self.commits.committed(&mut self.editor, text, before, at, now);
    }

    fn commit_pieces(&mut self, start: i32, pieces: &[&[u16]], cursor: i32) -> i32 {
        let mut end = start;
        self.editor.begin_batch();
        'batch: {
            let mut paused = 0;
            for (i, piece) in pieces.iter().enumerate() {
                if i > 0 {
                    (self.pause)(pieces::GAP_MS);
                }
                let mut wait = pieces::FIRST_RETRY_MS;
                while !self.editor.commit_text(piece, 1) {
                    if !self.editor.is_available() || paused + wait > pieces::RETRY_BUDGET_MS {
                        if let Some(f) = self.log.as_mut() {
                            let (went, all) = (end - start, pieces.iter().map(|p| p.len()).sum::<usize>());
                            f(
                                true,
                                &format!("long commit cut short: {went} of {all} units, piece {} not taken", i + 1),
                            );
                        }
                        if i == 0 {
                            self.editor.finish_composing_text();
                        }
                        break 'batch;
                    }
                    (self.pause)(wait);
                    paused += wait;
                    wait = (wait * 2).min(pieces::LAST_RETRY_MS);
                }
                end += piece.len() as i32;
                self.selection.predict(end, end);
            }
            if cursor != -1 {
                self.selection.predict(start + cursor, start + cursor);
                self.editor.set_selection(start + cursor, start + cursor);
            }
        }
        self.editor.end_batch();
        end - start
    }

    pub fn delete_selection(&mut self) {
        if !self.editor.is_available() {
            return;
        }
        let last = self.selection.latest();
        if last.is_empty() {
            return;
        }
        self.commits.moved();
        self.pairs.forget();
        self.selection.predict(last.start, last.start);
        if self.composing.is_empty() {
            self.editor.commit_text(&[], 1);
            return;
        }
        self.reset_composing_state();
        self.editor.begin_batch();
        self.editor.finish_composing_text();
        self.editor.commit_text(&[], 1);
        self.editor.end_batch();
    }

    /// Moves each end of the selection, clamped at 0; an inverting offset is ignored. The end is not clamped at
    /// the text's end (unknown here): the editor ignores a selection past it.
    pub fn apply_selection_offset(&mut self, offset_start: i32, offset_end: i32) {
        if !self.editor.is_available() {
            return;
        }
        let last = self.selection.latest();
        let start = (last.start + offset_start).max(0);
        let end = (last.end + offset_end).max(0);
        if start > end {
            return;
        }
        self.commits.moved();
        self.selection.predict(start, end);
        self.editor.set_selection(start, end);
    }

    /// Selects `start..end` as 滑选 moves it: from where it began, not offsets from a report that may lag.
    pub fn select(&mut self, start: i32, end: i32) {
        if !self.editor.is_available() {
            return;
        }
        let from = start.max(0);
        let to = end.max(from);
        self.commits.moved();
        self.selection.predict(from, to);
        self.editor.set_selection(from, to);
    }

    /// Selects with `head` as the end the editor moves with shift+arrow; reported the other way if `head` is left.
    pub fn select_from(&mut self, anchor: i32, head: i32) {
        if !self.editor.is_available() {
            return;
        }
        self.commits.moved();
        self.selection.predict(anchor, head);
        self.editor.set_selection(anchor, head);
    }

    pub fn cancel_selection(&mut self) {
        if !self.editor.is_available() {
            return;
        }
        let last = self.selection.latest();
        if last.is_empty() {
            return;
        }
        self.commits.moved();
        self.selection.predict(last.end, last.end);
        self.editor.set_selection(last.end, last.end);
    }

    /// Deletes around the cursor at fcitx's request; only `before` moves the cursor, predicted in UTF-16 units (one
    /// synchronous read when counting code points).
    pub fn delete_surrounding(&mut self, before: i32, after: i32, in_code_points: bool) {
        if !self.editor.is_available() {
            return;
        }
        self.commits.moved();
        if after > 0 || !self.composing.is_empty() {
            self.pairs.forget();
        }
        let overhang = self.composing_overhang();
        if before > 0 {
            let units = if in_code_points {
                self.units_before_cursor(before, overhang).unwrap_or(0)
            } else {
                before.min(self.selection.latest().start - overhang)
            };
            self.pairs.deleted_before(self.selection.latest().start, units);
            if units > 0 {
                self.selection.predict_offset(-units, -units);
                if !self.composing.is_empty() {
                    self.composing.offset(-units);
                }
            }
        }
        self.editor.delete_surrounding_text(before, after, in_code_points);
    }

    /// How far the composing region sticks out before the selection: the editor deletes around the union.
    fn composing_overhang(&self) -> i32 {
        if self.composing.is_empty() {
            return 0;
        }
        (self.selection.latest().start - self.composing.start).max(0)
    }

    /// Backspace: a key event for most editors; those accepting `deleteSurroundingText` are edited directly. False
    /// when the caller must send the key event.
    pub fn backspace(&mut self, traits: &EditorTraits) -> bool {
        if self.kind == Kind::Code {
            self.code_leave(false);
        } else {
            self.finish_composition();
        }
        self.commits.moved();
        let last = self.selection.latest();
        let available = self.editor.is_available();
        let mut direct = available
            && traits.accepts_delete_surrounding
            && !traits.is_raw_key_input
            && (!last.is_empty() || last.start > 0);
        let mut direct_units = 1;
        if direct && last.is_empty() {
            match self.units_before_cursor(1, 0) {
                None => direct = false,
                Some(n) => direct_units = n,
            }
        }
        if direct && !last.is_empty() {
            self.delete_selection();
            return true;
        }
        if available {
            if !last.is_empty() {
                self.selection.predict(last.start, last.start);
            } else if last.start > 0 {
                let units = if direct { direct_units } else { 1 };
                self.selection.predict_offset(-units, -units);
            }
        }
        if !direct {
            return false;
        }
        self.editor.delete_surrounding_text(1, 0, true);
        true
    }

    /// UTF-16 units `code_points` code points before the cursor span, measured from the composing region when it
    /// starts earlier (the editor deletes before that). `None` for malformed text the editor refuses.
    fn units_before_cursor(&mut self, code_points: i32, overhang: i32) -> Option<i32> {
        let cursor = self.selection.latest().start;
        let boundary = cursor - overhang;
        if boundary <= 0 {
            return Some(0);
        }
        let count = code_points.min(boundary);
        // enough for every code point to be a surrogate pair
        let wanted = count * 2 + overhang;
        let Some(read) = self.editor.text_before_cursor(wanted) else { return Some(count) };
        if (read.len() as i32) < wanted.min(cursor) {
            return Some(count);
        }
        text::length_of_last(&read[..read.len() - overhang as usize], count).map(|n| n as i32)
    }

    /// Some editors drop the composing span through an `InputFilter`; restore it.
    fn restore_composing_region_if_dropped(&mut self, reported_start: i32, reported_end: i32) {
        if reported_start != -1 || reported_end != -1 || self.composing.is_empty() {
            return;
        }
        self.editor.set_composing_region(self.composing.start, self.composing.end);
    }
}
