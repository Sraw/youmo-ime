// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A field the keyboard sees only as the text around its cursor and writes only at its cursor (iOS's
//! `UITextDocumentProxy`). [ContextCaret] is the [Editor] the session writes into there: it keeps the field as Android
//! would hold it (a [FakeEditor] over what was last seen) and hands the platform the [Edit]s that take the field from
//! what it showed to that. Positions start at the observed text before the cursor, so where the field cuts that text
//! short they are only a lower bound; the session uses them only among themselves.

use crate::editor::Editor;
use crate::fake::FakeEditor;

/// What the field shows around its cursor (`documentContextBeforeInput`, `selectedText`, `documentContextAfterInput`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Context {
    pub before: Vec<u16>,
    pub selected: Vec<u16>,
    pub after: Vec<u16>,
}

/// One write at the field's cursor, in order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// The cursor moves by this many code units from the selection's end, the selection collapsing
    /// (`adjustTextPosition`).
    Move(i32),
    /// Exactly these code units go: the selection when there is one, else the ones just before the cursor
    /// (`deleteBackward` until they are gone).
    Delete(Vec<u16>),
    /// Typed at the cursor, over the selection (`insertText`).
    Insert(Vec<u16>),
    /// Marked text over the marked text there is, else at the cursor, the cursor `cursor` units into it
    /// (`setMarkedText`).
    Mark { text: Vec<u16>, cursor: i32 },
    /// The marked text stays as plain text (`unmarkText`).
    Unmark,
}

/// The field as the edits so far leave it.
#[derive(Default)]
struct Shown {
    text: Vec<u16>,
    start: i32,
    end: i32,
    marked: Option<(i32, i32)>,
}

impl Shown {
    fn context(&self) -> Context {
        let (a, b) = (self.start as usize, self.end as usize);
        Context { before: self.text[..a].to_vec(), selected: self.text[a..b].to_vec(), after: self.text[b..].to_vec() }
    }
}

fn without(text: &[u16], span: Option<(i32, i32)>) -> Vec<u16> {
    match span {
        Some((a, b)) => [&text[..a as usize], &text[b as usize..]].concat(),
        None => text.to_vec(),
    }
}

pub struct ContextCaret {
    model: FakeEditor,
    shown: Shown,
    batch: i32,
    edits: Vec<Edit>,
    /// The field may show less than it has before and after the cursor (iOS does). Then a change that only takes
    /// away from the far ends of what it showed, as deleting one of a run of the same characters can, goes unseen.
    cut_short: bool,
}

impl ContextCaret {
    pub fn new(cut_short: bool) -> Self {
        ContextCaret {
            model: FakeEditor::new(&[], 0, true),
            shown: Shown::default(),
            batch: 0,
            edits: Vec::new(),
            cut_short,
        }
    }

    /// The edits made since the last call, for the platform to apply in order.
    pub fn take_edits(&mut self) -> Vec<Edit> {
        std::mem::take(&mut self.edits)
    }

    /// The field as it shows now. Unless it is what the edits left (the field may cut the text short at either end),
    /// the field changed under the keyboard: what it shows becomes the text and its marked text plain. Gives the
    /// selection and composing region for the session's cursor report.
    pub fn observed(&mut self, seen: &Context) -> (i32, i32, i32, i32) {
        let was = self.shown.context();
        // a field cuts short what it shows, never to nothing while there is text
        let cut = |was: &[u16], seen: &[u16], fits: bool| was == seen || (self.cut_short && !seen.is_empty() && fits);
        if !(cut(&was.before, &seen.before, was.before.ends_with(&seen.before))
            && cut(&was.after, &seen.after, was.after.starts_with(&seen.after))
            && was.selected == seen.selected)
        {
            let text = [&seen.before[..], &seen.selected, &seen.after].concat();
            let start = seen.before.len() as i32;
            let end = start + seen.selected.len() as i32;
            self.model.app_sets_text(&text);
            self.model.report_selection(start, end);
            self.shown = Shown { text, start, end, marked: None };
        }
        let (s, e) = self.model.selection();
        let (cs, ce) = self.model.composing();
        (s, e, cs, ce)
    }

    /// Edits taking the shown field to the model, outside a batch. A composing region around a collapsed cursor becomes
    /// marked text; one elsewhere, and a selection, the field cannot hold: the text is still written, the cursor left
    /// at the selection's focus.
    fn flush(&mut self) {
        if self.batch > 0 {
            return;
        }
        // the model's record of calls is a test's; here it would only grow
        self.model.calls.clear();
        let text = self.model.text().to_vec();
        let (focus_from, focus) = self.model.selection();
        let (a, b) = (focus_from.min(focus), focus_from.max(focus));
        let (cs, ce) = self.model.composing();
        let mark = (cs >= 0 && a == b && cs <= a && b <= ce).then_some((cs, ce));
        let target = without(&text, mark);
        let f = &mut self.shown;
        if let (Some((ms, _)), Some((cs, ce))) = (f.marked, mark)
            && ms == cs
            && without(&f.text, f.marked) == target
        {
            if f.text != text || f.start != a {
                self.edits.push(Edit::Mark { text: text[cs as usize..ce as usize].to_vec(), cursor: a - cs });
            }
            *f = Shown { text, start: a, end: a, marked: mark };
            return;
        }
        if f.marked.take().is_some() {
            self.edits.push(Edit::Unmark);
        }
        let old = &f.text;
        let longest = old.len().min(target.len());
        let prefix = old.iter().zip(&target).take_while(|(x, y)| x == y).count().min(f.end as usize);
        let suffix =
            old.iter().rev().zip(target.iter().rev()).take(longest - prefix).take_while(|(x, y)| x == y).count();
        let (from, to) = (prefix as i32, (old.len() - suffix) as i32);
        let new = &target[prefix..target.len() - suffix];
        if from < to || !new.is_empty() {
            if !(f.start == from && f.end == to) {
                self.edits.push(Edit::Move(to - f.end));
            }
            if from < to {
                self.edits.push(Edit::Delete(old[prefix..to as usize].to_vec()));
            }
            if !new.is_empty() {
                self.edits.push(Edit::Insert(new.to_vec()));
            }
            let caret = from + new.len() as i32;
            *f = Shown { text: target, start: caret, end: caret, marked: None };
        }
        let caret = mark.map_or(focus, |(cs, _)| cs);
        let kept = mark.is_none() && (f.start, f.end) == (a, b);
        if !kept && (f.start != f.end || f.end != caret) {
            self.edits.push(Edit::Move(caret - f.end));
            f.start = caret;
            f.end = caret;
            if mark.is_none() {
                // the selection the field could not keep is gone from the model too, so a tap back onto it is seen
                self.model.report_selection(caret, caret);
            }
        }
        if let Some((cs, ce)) = mark {
            self.edits.push(Edit::Mark { text: text[cs as usize..ce as usize].to_vec(), cursor: a - cs });
            *f = Shown { text, start: a, end: a, marked: mark };
        }
    }
}

impl Editor for ContextCaret {
    fn is_available(&self) -> bool {
        true
    }

    fn commit_text(&mut self, text: &[u16], new_cursor_position: i32) -> bool {
        let done = self.model.commit_text(text, new_cursor_position);
        self.flush();
        done
    }

    fn set_composing_text(&mut self, text: &[u16], new_cursor_position: i32) {
        self.model.set_composing_text(text, new_cursor_position);
        self.flush();
    }

    fn set_selection(&mut self, start: i32, end: i32) {
        self.model.set_selection(start, end);
        self.flush();
    }

    fn finish_composing_text(&mut self) {
        self.model.finish_composing_text();
        self.flush();
    }

    fn set_composing_region(&mut self, start: i32, end: i32) {
        self.model.set_composing_region(start, end);
        self.flush();
    }

    fn text_before_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.model.text_before_cursor(length)
    }

    fn text_after_cursor(&mut self, length: i32) -> Option<Vec<u16>> {
        self.model.text_after_cursor(length)
    }

    fn delete_surrounding_text(&mut self, before: i32, after: i32, in_code_points: bool) {
        self.model.delete_surrounding_text(before, after, in_code_points);
        self.flush();
    }

    fn begin_batch(&mut self) {
        self.batch += 1;
    }

    fn end_batch(&mut self) {
        self.batch -= 1;
        self.flush();
    }
}
