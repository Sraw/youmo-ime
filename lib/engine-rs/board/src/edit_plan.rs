// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 复制, 剪切, 清除 and 恢复 as editor steps, each its own edit so the app's undo takes it back too (ime-core's `EditPlan`
//! and `SelectToEdge`).

use crate::context::Context;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Menu {
    SelectAll,
    Copy,
    Cut,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    ContextMenu(Menu),
    Select(i32, i32),
    Replace(Vec<u16>),
    /// From where the editor has the cursor.
    Delete {
        before: i32,
        after: i32,
    },
}

/// A clear and what puts it back, where the field is as it `left` it. `T`: the platform's, what it types again.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cleared<T> {
    pub left: Context,
    pub restore: Vec<Step>,
    /// What was typed went (`restore` empty).
    pub typed: Option<T>,
    /// False: text before the cursor was never read, so the field matches by its selection and after-text alone.
    pub whole: bool,
    pub cursor_before: bool,
}

impl<T> Cleared<T> {
    pub fn new(left: Context, restore: Vec<Step>) -> Self {
        Self { left, restore, typed: None, whole: true, cursor_before: false }
    }

    pub fn leaves(&self, now: &Context) -> bool {
        self.left.selected == now.selected
            && self.left.after == now.after
            && (!self.whole || self.left.before == now.before)
    }

    /// `cursor_before` is applied at the cursor reported now, not at the clear: that report may have lagged, and no edit
    /// says "before what I put in" for every editor (commitText's 0 leaves it after the text on Android 10).
    pub fn restore_at(&self, cursor: i32) -> Vec<Step> {
        let mut steps = self.restore.clone();
        if self.cursor_before && cursor >= 0 {
            for step in &mut steps {
                if let Step::Select(..) = step {
                    *step = Step::Select(cursor, cursor);
                }
            }
        }
        steps
    }
}

/// `cleared` None when not kept.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clearing<T> {
    pub steps: Vec<Step>,
    pub cleared: Option<Cleared<T>>,
}

/// Nothing selected and the field read empty: say so, never copy empty. A field not read, or of raw keys, is no empty one.
pub fn nothing_to_take(start: i32, end: i32, field: Option<&Context>, raw_keys: bool) -> bool {
    !raw_keys && start == end && field.is_some_and(|f| *f == Context::default())
}

/// With nothing selected the whole field, the cursor back where it was.
pub fn copy(start: i32, end: i32) -> Vec<Step> {
    let copy = Step::ContextMenu(Menu::Copy);
    if start != end {
        let end = start.max(end);
        vec![copy, Step::Select(end, end)]
    } else {
        vec![Step::ContextMenu(Menu::SelectAll), copy, Step::Select(start, start)]
    }
}

pub fn cut(start: i32, end: i32) -> Vec<Step> {
    let cut = Step::ContextMenu(Menu::Cut);
    if start != end { vec![cut] } else { vec![Step::ContextMenu(Menu::SelectAll), cut] }
}

/// The field as read, and whether each side was given. A side not given is "" in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    pub field: Context,
    pub before_given: bool,
    pub after_given: bool,
}

/// 清除 with nothing typed: the selection, else all before the cursor, else all after. A side goes by its length from the
/// editor's cursor (the reported one may lag or run ahead), never past the text read; one read cut at `limit` goes to the
/// field's edge, not kept. A selection whose text was not given is deleted, not kept. Nothing of a `password` is kept. A
/// side not given is never cleared.
pub fn clear<T>(read: Read, start: i32, end: i32, limit: i32, password: bool) -> Clearing<T> {
    let Read { field: Context { before, selected, after }, before_given, after_given } = read;
    let from = start.min(end);
    let len = |text: &[u16]| text.len() as i32;
    let delete = |before, after| vec![Step::Delete { before, after }];
    let left = |before, after| Context { before, selected: Vec::new(), after };
    let (steps, cleared) = if start != end || !selected.is_empty() {
        // a selection the report has not caught up with goes too; not kept, its start unknown
        let keep = start != end && !selected.is_empty() && len(&selected) < limit;
        let to = from + len(&selected);
        let restore = vec![Step::Select(from, from), Step::Replace(selected), Step::Select(from, to)];
        (vec![Step::Replace(Vec::new())], keep.then(|| Cleared::new(left(before, after), restore)))
    } else if len(&before) >= limit {
        // cut at the limit: all up to the cursor goes, nothing kept. Never a Select from a reported cursor that may run
        // past the editor's, which would take text after it too
        (delete(from.max(len(&before)), 0), None)
    } else if !before.is_empty() {
        // put back where it went, at the cursor: text the app did not give stays before it
        let (steps, whole) = (delete(len(&before), 0), from == len(&before));
        let cleared = Cleared::new(left(Vec::new(), after), vec![Step::Replace(before)]);
        (steps, Some(Cleared { whole, ..cleared }))
    } else if len(&after) >= limit {
        // a select-all only where the read reached the start; else only what was read after goes
        let all = vec![Step::ContextMenu(Menu::SelectAll), Step::Replace(Vec::new())];
        (if before_given && from == 0 { all } else { delete(0, len(&after)) }, None)
    } else if !after.is_empty() {
        // nothing read before a cursor past the start is a short read too
        let steps = delete(0, len(&after));
        let cleared = Cleared::new(Context::default(), vec![Step::Replace(after), Step::Select(from, from)]);
        (steps, Some(Cleared { whole: from == 0, cursor_before: true, ..cleared }))
    } else {
        (Vec::new(), None)
    };
    let cleared =
        (cleared.filter(|_| !password)).map(|c| Cleared { whole: c.whole && before_given && after_given, ..c });
    Clearing { steps, cleared }
}

/// 选中至文首 / 选中至文尾: the editor's own Shift with |< >|'s key, so the field's edge is the editor's to find, as theirs
/// is (a long field's end lies past any text read). Shift extends from the anchor, which may be either end of a
/// selection: the cursor is first put on the end farther from the edge, so that end is kept. Where it goes before the
/// key; None to leave it.
pub fn collapse_at(start: i32, end: i32, to_start: bool) -> Option<i32> {
    let selected = start != end && start >= 0 && end >= 0;
    selected.then(|| if to_start { start.max(end) } else { start.min(end) })
}
