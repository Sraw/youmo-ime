// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! What 恢复 puts back in the last input (ime-core's `ClearedText`), memory only (never a password's): its clears and runs
//! of deletions, last first, while the field reads as each left it and nothing is typed. Forgotten when another input
//! starts.

use std::collections::VecDeque;

use crate::context::Context;
use crate::edit_plan::{Cleared, Step};
use crate::pieces::cluster_bounds;
use crate::text::code_points;

/// A field cleared and retyped all its life is no stack to grow without end.
pub const MAX: usize = 16;

/// A run longer is not put back; read at a run's first press alone.
pub const READ_BEFORE: i32 = 1_000;

/// Only to tell the cursor is where the run left it.
pub const READ_AFTER: i32 = 64;

/// A field's number, the platform's: each input it starts in has its own.
pub type FieldId = u64;

/// `at` of a document proxy's read (iOS): it shows what it likes of the text before the cursor, never where the field
/// starts.
pub const PROXY: i32 = i32::MAX;

/// `at` None where unknown.
#[derive(Clone, Debug)]
pub struct Read {
    pub field: Context,
    pub at: Option<i32>,
}

impl Read {
    /// The read gave less than asked but not less than `at`: an app may give less of a longer field.
    fn whole(&self) -> bool {
        let before = self.field.before.len() as i32;
        before < READ_BEFORE && self.at.is_none_or(|at| before >= at)
    }
}

/// `base`: the field before the run's first deletion; `taken` what went before that read. `open` while the next deletion
/// extends it.
#[derive(Clone, Debug)]
struct Run {
    base: Read,
    presses: i32,
    taken: Vec<u16>,
    open: bool,
}

#[derive(Clone, Debug)]
enum Entry<T> {
    Clear(Cleared<T>),
    Run(Run),
}

#[derive(Clone, Debug)]
pub struct ClearedText<T> {
    field: Option<FieldId>,
    kept: VecDeque<Entry<T>>,
}

impl<T> Default for ClearedText<T> {
    fn default() -> Self {
        Self { field: None, kept: VecDeque::new() }
    }
}

impl<T> ClearedText<T> {
    pub fn forget(&mut self) {
        self.field = None;
        self.kept.clear();
    }

    /// Whether anything is kept still.
    pub fn holds(&self) -> bool {
        !self.kept.is_empty()
    }

    fn into(&mut self, field: FieldId) {
        if self.field != Some(field) {
            self.kept.clear();
        }
        self.field = Some(field);
    }

    fn push(&mut self, entry: Entry<T>) {
        self.kept.push_back(entry);
        if self.kept.len() > MAX {
            self.kept.pop_front();
        }
    }

    /// `cleared` None when that clear could not be kept.
    pub fn remember(&mut self, field: FieldId, cleared: Option<Cleared<T>>) {
        self.into(field);
        // one not kept breaks the chain; typing since those before cannot be told by the field
        if cleared.as_ref().is_none_or(|c| c.typed.is_some()) {
            self.kept.clear();
        }
        if let Some(cleared) = cleared {
            self.push(Entry::Clear(cleared));
        }
    }

    /// Whether [ClearedText::deleting] is to read the field.
    pub fn deleting_reads(&self, field: FieldId, selection: bool) -> bool {
        selection || self.field != Some(field) || !matches!(self.kept.back(), Some(Entry::Run(run)) if run.open)
    }

    /// A run's first deletion, or a selection's, reads the field (`read`, given how much of each side; None: nothing
    /// kept, the chain broken); the rest are counted. Where a selection's deletion cannot tell what the run took, the run
    /// is dropped.
    pub fn deleting(&mut self, field: FieldId, selection: bool, read: impl FnOnce(i32, i32) -> Option<Read>) {
        self.into(field);
        let run = match self.kept.back_mut() {
            Some(Entry::Run(run)) if run.open => Some(run),
            _ => None,
        };
        if let Some(run) = run {
            if !selection {
                run.presses += 1;
                return;
            }
            let Some(now) = read(READ_BEFORE, READ_AFTER) else { return self.kept.clear() };
            let before = [&now.field.before[..], &now.field.selected].concat();
            if let Some(mut took) = settled(&run.base, run.presses, &before, &now.field.after) {
                took.append(&mut run.taken);
                *run = Run { taken: took, ..Run::new(now) };
                return;
            }
            self.kept.clear();
            self.push(Entry::Run(Run::new(now)));
            return;
        }
        let Some(now) = read(READ_BEFORE, READ_AFTER) else { return self.kept.clear() };
        // nothing to delete: the field stays as it is, a clear before still to be put back
        if !now.field.before.is_empty() || !now.field.selected.is_empty() {
            self.push(Entry::Run(Run::new(now)));
        }
    }

    /// Changed otherwise than by a run: the last run and all before it are not put back. A clear is still checked by the
    /// field alone ([ClearedText::take]), unless it never read all before the cursor ([Cleared::whole] false).
    pub fn edited(&mut self) {
        let last = self.kept.iter().rposition(|e| !matches!(e, Entry::Clear(Cleared { whole: true, .. })));
        self.kept.drain(..last.map_or(0, |i| i + 1));
    }

    /// A tap moved the cursor: the next deletion starts another run; the last is kept.
    pub fn moved(&mut self) {
        if let Some(Entry::Run(run)) = self.kept.back_mut() {
            run.open = false;
        }
    }

    /// None, all forgotten, when the field changed since or something is `typing` (a clear would drop it).
    pub fn take(&mut self, field: FieldId, now: &Context, typing: bool) -> Option<Cleared<T>> {
        if self.field != Some(field) {
            return None;
        }
        let back = match self.kept.pop_back()? {
            _ if typing => None,
            Entry::Clear(cleared) => Some(cleared).filter(|c| c.leaves(now)),
            Entry::Run(run) => run.back(now),
        };
        match back {
            None => self.kept.clear(),
            // putting back is no deletion: the next Backspace starts a run of its own
            Some(_) => self.moved(),
        }
        back
    }
}

impl Run {
    fn new(base: Read) -> Self {
        Self { base, presses: 1, taken: Vec::new(), open: true }
    }

    fn back<T>(self, now: &Context) -> Option<Cleared<T>> {
        if !now.selected.is_empty() {
            return None;
        }
        let took = [settled(&self.base, self.presses, &now.before, &now.after)?, self.taken].concat();
        (!took.is_empty()).then(|| Cleared::new(now.clone(), vec![Step::Replace(took)]))
    }
}

/// What `presses` deletions took, None where unsure. A key Backspace takes what the editor calls a character (never asked:
/// a round trip a press), so it is told by what is left: the only place `before`'s end meets `base`'s with each press a
/// code point to a character. Not where anything after the cursor changed.
fn settled(base: &Read, presses: i32, before: &[u16], after: &[u16]) -> Option<Vec<u16>> {
    let Context { before: b, selected, after: was } = &base.field;
    let after_kept = if (was.len() as i32) < READ_AFTER { after == was } else { after.starts_with(was) };
    if !after_kept {
        return None;
    }
    let units = if selected.is_empty() { presses } else { presses - 1 } as usize;
    let took = if base.whole() {
        b.strip_prefix(before).filter(|took| fits(took, units, before.is_empty()))?
    } else if base.at == Some(PROXY) {
        cut_short(b, units, before).or_else(|| all_shown(b, units, before))?
    } else {
        cut_short(b, units, before)?
    };
    Some([took, selected].concat())
}

// the only end of `b` that fits; shortest first, stopped once none longer can (not every length squared)
fn cut_short<'a>(b: &'a [u16], units: usize, before: &[u16]) -> Option<&'a [u16]> {
    let mut found = None;
    // each press takes a code point at least: no shorter end is theirs
    for k in units..b.len() {
        let (left, tail) = b.split_at(b.len() - k);
        if !before.ends_with(left) {
            continue;
        }
        let count = characters(tail);
        // a prepended character can merge with the first (a ZWJ, a surrogate): the count falls by one at most
        if count >= units + 2 {
            break;
        }
        if count <= units && units <= code_points(tail).count() {
            if found.is_some() {
                return None;
            }
            found = Some(tail);
        }
    }
    found
}

// a proxy's read all taken: it shows nothing before now, or another paragraph no start of `b` ends, and the presses
// were no more than `b`'s characters (iOS's ⌫ takes a character; past it, what went before is unknown)
fn all_shown<'a>(b: &'a [u16], units: usize, before: &[u16]) -> Option<&'a [u16]> {
    let enough = !b.is_empty() && units >= characters(b);
    let joined = (1..b.len()).any(|k| before.ends_with(&b[..k]));
    (enough && (before.is_empty() || (!joined && units == characters(b)))).then_some(b)
}

// at the field's start the rest took nothing
fn fits(text: &[u16], presses: usize, at_start: bool) -> bool {
    if text.is_empty() {
        return presses == 0 || at_start;
    }
    characters(text) <= presses && (at_start || presses <= code_points(text).count())
}

fn characters(text: &[u16]) -> usize {
    cluster_bounds(text).len() - 1
}

#[cfg(test)]
mod tests {
    use super::{ClearedText, Read};
    use crate::context::Context;
    use crate::edit_plan::Step;

    fn u(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    // a field of text, the cursor in it, and its kept deletions
    struct Field {
        text: Vec<u16>,
        at: usize,
        kept: ClearedText<()>,
    }

    impl Field {
        fn new(text: &str, at: usize) -> Self {
            Field { text: u(text), at, kept: ClearedText::default() }
        }

        fn read(&self) -> Context {
            let (before, after) = self.text.split_at(self.at);
            Context { before: before.to_vec(), selected: Vec::new(), after: after.to_vec() }
        }

        // `units` before the cursor, as the editor's one character
        fn backspace(&mut self, units: usize) {
            let (field, at) = (self.read(), self.at as i32);
            self.kept.deleting(1, false, |_, _| Some(Read { field, at: Some(at) }));
            let units = units.min(self.at);
            self.text.drain(self.at - units..self.at);
            self.at -= units;
        }

        fn type_text(&mut self, text: &str) {
            self.kept.edited();
            self.text.splice(self.at..self.at, u(text));
            self.at += u(text).len();
        }

        fn restore(&mut self) -> bool {
            let now = self.read();
            let Some(cleared) = self.kept.take(1, &now, false) else { return false };
            for step in cleared.restore {
                let Step::Replace(text) = step else { panic!("{step:?}") };
                self.text.splice(self.at..self.at, text.iter().copied());
                self.at += text.len();
            }
            true
        }

        fn shown(&self) -> String {
            let c = self.read();
            format!("{}|{}", String::from_utf16_lossy(&c.before), String::from_utf16_lossy(&c.after))
        }
    }

    // @Uat("KB-64")
    #[test]
    fn backspaces_one_after_another_are_put_back_together_the_cursor_where_it_was() {
        let mut f = Field::new("hello world!", 11);
        (0..3).for_each(|_| f.backspace(1));
        assert_eq!("hello wo|!", f.shown());
        assert!(f.restore());
        assert_eq!("hello world|!", f.shown());
        assert!(!f.restore(), "the last alone");
    }

    #[test]
    fn a_character_of_many_code_points_comes_back_whole_however_the_editor_took_it() {
        let family = "👨\u{200d}👩\u{200d}👧";
        let text = format!("a{family}e\u{301}🇨🇳");
        let mut f = Field::new(&text, u(&text).len());
        // the flag whole, the accent alone as a TextView takes it, the e, the family
        for units in [4, 1, 1, u(family).len()] {
            f.backspace(units);
        }
        assert_eq!("a|", f.shown());
        assert!(f.restore());
        assert_eq!(format!("{text}|"), f.shown());
    }

    // @Uat("KB-64")
    #[test]
    fn a_backspace_held_past_the_start_puts_back_all_it_took() {
        let mut f = Field::new("abc def", 3);
        (0..8).for_each(|_| f.backspace(1));
        assert_eq!("| def", f.shown());
        assert!(f.restore());
        assert_eq!("abc| def", f.shown());
    }

    // @Uat("KB-64")
    #[test]
    fn something_typed_between_starts_another_run_and_none_is_put_back_once_typed() {
        let mut f = Field::new("abcd", 4);
        f.backspace(1);
        f.type_text("x");
        f.backspace(1);
        f.backspace(1);
        assert!(f.restore());
        assert_eq!("abcx|", f.shown());
        assert!(!f.restore(), "the run before the typing");
        f.backspace(1);
        f.type_text("y");
        assert!(!f.restore(), "typed since");
    }
}
