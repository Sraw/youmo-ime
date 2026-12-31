//! One field's text: what is still to go into it, and the composition. An edit session can come late, after others asked
//! for since, so each one puts in all that is due by then and an older one finds nothing left to do.

use crate::attribute;
use crate::edit::put_cursor;
use crate::scope;
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::ops::Range;
use std::rc::Rc;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::UI::TextServices::{
    INSERT_TEXT_AT_SELECTION_FLAGS, ITfComposition, ITfCompositionSink, ITfContext, ITfContextComposition,
    ITfInsertAtSelection, ITfRange, TF_ANCHOR_START, TF_DEFAULT_SELECTION, TF_IAS_QUERYONLY, TF_SELECTION,
    TF_TF_MOVESTART,
};
use windows::core::{IUnknown, Interface, Result};
use youmo_desk_ui::spaces::{letters, own};
use youmo_wire::message::{Piece, Shown};

pub struct Text {
    pub context: ITfContext,
    composition: RefCell<Option<ITfComposition>>,
    due: RefCell<Due>,
    // what the composition holds, and its cursor
    written: RefCell<(String, u32)>,
    // those are words said, as [Due::spoken]
    spoken: Cell<bool>,
    // it went in, and is not acknowledged yet
    landed: RefCell<Option<Piece>>,
    kept: RefCell<Option<Kept>>,
    // the program lets no composition start
    refuses: Cell<bool>,
    // the program took the underlined words away, or changed them
    lost: Cell<bool>,
    // an edit session is still to come
    later: Cell<bool>,
    // [Text::write] is at it, and was called again meanwhile
    writes: Cell<bool>,
    again: Cell<bool>,
}

struct Writes<'a>(&'a Text);

impl Drop for Writes<'_> {
    fn drop(&mut self) {
        self.0.writes.set(false);
    }
}

/// While an edit session is still to come.
pub struct Later(Rc<Text>);

impl Drop for Later {
    fn drop(&mut self) {
        self.0.later.set(false);
    }
}

// The words underlined where the program refused the sentence that was to take their place: plain text now, which it
// takes the place of when it comes again, or they would be there twice.
struct Kept {
    range: ITfRange,
    written: (String, u32),
    of: (u32, u32),
}

#[derive(Default)]
struct Due {
    // the composition is to end as it is, before the rest
    leave: bool,
    commit: String,
    // characters the cursor goes back by after it
    back: u32,
    preedit: (String, u32),
    // `preedit` is words said, whose spaces are their own
    spoken: bool,
    // `commit` has it, from this byte on
    piece: Option<(Piece, usize)>,
    // the bytes of `commit` that are not as typed, and the letters typed for them: none where it was said
    made: Vec<(Range<usize>, String)>,
}

impl Due {
    fn plain(&self) -> String {
        if self.spoken { self.preedit.0.clone() } else { letters(&self.preedit.0) }
    }
}

impl Text {
    pub fn new(context: ITfContext) -> Text {
        Text {
            context,
            composition: RefCell::default(),
            due: RefCell::default(),
            written: RefCell::default(),
            spoken: Cell::new(false),
            landed: RefCell::default(),
            kept: RefCell::default(),
            refuses: Cell::new(false),
            lost: Cell::new(false),
            later: Cell::new(false),
            writes: Cell::new(false),
            again: Cell::new(false),
        }
    }

    pub fn composition(&self) -> Option<ITfComposition> {
        self.composition.borrow().clone()
    }

    /// Something is typed and not committed, in the field or on its way there.
    pub fn composing(&self) -> bool {
        self.composition.borrow().is_some() || !self.due.borrow().preedit.0.is_empty()
    }

    /// Words of a talk are there, or on their way: underlined, or left as plain text by a sentence refused halfway.
    pub fn has_words(&self) -> bool {
        self.composing() || self.kept.borrow().is_some()
    }

    /// Words said for good are on their way there.
    pub fn owes(&self) -> bool {
        self.due.borrow().piece.is_some()
    }

    pub fn refuses(&self) -> bool {
        self.refuses.get()
    }

    /// A composition is tried again: one context may have many fields.
    pub fn tries_again(&self) {
        self.refuses.set(false);
    }

    /// Whether the words underlined were not found there any more, since this was last asked: they and those due in their
    /// place count as put in.
    pub fn lost(&self) -> bool {
        self.lost.take()
    }

    /// None: an edit session is still to come, which puts in all there is.
    pub fn later(self: &Rc<Text>) -> Option<Later> {
        (!self.later.replace(true)).then(|| Later(self.clone()))
    }

    /// `spoken`: what is typed is a talk's.
    pub fn add(&self, shown: &Shown, spoken: bool) {
        let mut due = self.due.borrow_mut();
        if !shown.commit.is_empty() {
            let at = due.commit.len();
            let code = if due.spoken { String::new() } else { typed(&due.preedit.0) };
            due.commit.push_str(&shown.commit);
            due.made.push((at..at + shown.commit.len(), code));
            due.back = shown.cursor_back;
        }
        due.preedit = (shown.preedit.clone(), shown.preedit_cursor);
        due.spoken = spoken;
    }

    /// Words said for good; those on their way already are given again until [Text::landed] tells of them.
    pub fn add_piece(&self, piece: &Piece) {
        let mut due = self.due.borrow_mut();
        if !due.piece.as_ref().is_some_and(|(p, _)| name(p) == name(piece)) {
            let at = due.commit.len();
            due.piece = Some((piece.clone(), at));
            due.commit.push_str(&piece.text);
            due.made.push((at..at + piece.text.len(), String::new()));
            due.back = 0;
        }
    }

    /// The piece that is in the field since this was last asked.
    pub fn landed(&self) -> Option<Piece> {
        self.landed.take()
    }

    pub fn add_typed(&self, c: char) {
        let mut due = self.due.borrow_mut();
        due.commit.push(c);
        due.back = 0;
    }

    /// Whether the field has it all already.
    pub fn settled(&self) -> bool {
        let due = self.due.borrow();
        !due.leave
            && due.commit.is_empty()
            && due.preedit == *self.written.borrow()
            && self.composition.borrow().is_some() != due.preedit.0.is_empty()
    }

    /// For the log, with no text in it.
    pub fn state(&self) -> String {
        let (due, long) = (self.due.borrow(), |text: &str| text.chars().count());
        let there = long(&self.written.borrow().0);
        let (commit, preedit) = (long(&due.commit), long(&due.preedit.0));
        format!("composing {}, {there} there, {commit} and {preedit} due, leave {}", self.composing(), due.leave)
    }

    /// What is typed stays in the field as its letters, and what was said as it is.
    pub fn leave(&self) {
        let in_field = self.settled();
        let mut due = self.due.borrow_mut();
        let plain = due.plain();
        let (preedit, _) = std::mem::take(&mut due.preedit);
        if in_field {
            due.leave = !preedit.is_empty();
        } else if !preedit.is_empty() {
            let at = due.commit.len();
            due.commit.push_str(&plain);
            due.back = 0;
            if due.spoken {
                due.made.push((at..at + plain.len(), String::new()));
            }
        }
    }

    /// The talk is over: no sentence comes again.
    pub fn forget(&self) {
        self.kept.take();
    }

    /// Nothing more goes in, and what is there stays.
    pub fn stop(&self) {
        self.due.replace(Due { leave: self.composition.borrow().is_some(), ..Due::default() });
    }

    /// Of what is still to go in only what was typed does, once and as its letters; nothing said or chosen. What is there
    /// stays.
    pub fn only_typed(&self) {
        let mut due = self.due.borrow_mut();
        due.piece = None;
        let made = std::mem::take(&mut due.made);
        let dropped = !made.is_empty();
        for (made, typed) in made.into_iter().rev() {
            due.commit.replace_range(made, &typed);
        }
        if dropped {
            due.back = 0;
        }
        if due.spoken {
            due.preedit = Default::default();
        } else if due.preedit != *self.written.borrow() {
            due.preedit.0 = typed(&due.preedit.0);
        }
        // letters that are to go in take the place of a code there, and not of words said
        due.leave |= self.composition.borrow().is_some()
            && (self.spoken.get() || due.commit.is_empty() && (dropped || due.spoken));
    }

    /// The program would have none of it.
    pub fn drop_due(&self) {
        self.due.take();
    }

    /// The program ended the composition `ended`; whether it was this field's. Its letters stay, or what was still to
    /// take their place does: an edit that comes later would put that in a second time.
    pub fn ended(&self, ended: Option<&ITfComposition>, cookie: u32) -> bool {
        let same = |c: &ITfComposition| {
            let id = |c: &ITfComposition| c.cast::<IUnknown>().ok();
            ended.is_some_and(|e| id(e) == id(c))
        };
        let Some(composition) = self.composition().filter(same) else { return false };
        let settled = self.settled();
        self.composition.take();
        let (written, due) = (self.written.take(), self.due.take());
        let instead = (!settled).then(|| {
            let left = match due.leave {
                true if self.spoken.get() => written.0.clone(),
                true => letters(&written.0),
                false => String::new(),
            };
            left + &due.commit + &due.plain()
        });
        // Edge has a first letter out again as its key turns the box into a password's, and keeps what is written now. One
        // letter alone: more may begin with a word chosen (iPhone), which goes into no password.
        let anew = settled
            && !self.spoken.get()
            && !self.writes.get()
            && (written.0.len(), written.1) == (1, 1)
            // SAFETY: in the session the cookie is of.
            && unsafe { scope::is_secret(&self.context, cookie) };
        // SAFETY: TSF's cookie for this.
        let put = |range: &ITfRange| unsafe { self.put_right(range, cookie, &written, instead.as_deref(), anew) };
        // SAFETY: as above.
        let range = unsafe { composition.GetRange() }.ok();
        let refused = range.filter(|r| put(r).is_err());
        if let Some((piece, _)) = due.piece {
            self.came(piece, refused, &written);
        }
        true
    }

    // Whether the sentence is there, `refused` being where the program did not let it take the place of what was `written`.
    // It is too where those words are not found any more: in another shape they are still the ones said.
    fn came(&self, piece: Piece, refused: Option<ITfRange>, written: &(String, u32)) {
        match refused {
            Some(range) => {
                self.kept.replace(Some(Kept { range, written: written.clone(), of: name(&piece) }));
            }
            None => {
                self.landed.replace(Some(piece));
            }
        }
    }

    // What was `written` in a composition that is over made what stays there: `instead`, or the same without the spaces the
    // engine put between syllables. What the program put in among it, and the cursor wherever it is, stay. False: what
    // was written is not found. `anew`: it is written even where it is right already.
    //
    // SAFETY: for the caller: in the write session `cookie` is of.
    unsafe fn put_right(
        &self,
        range: &ITfRange,
        cookie: u32,
        written: &(String, u32),
        instead: Option<&str>,
        anew: bool,
    ) -> Result<bool> {
        // SAFETY: the caller's session; the selection's range is released here.
        unsafe {
            let _ = attribute::unmark(&self.context, cookie, range);
            let now = read(range, cookie)?;
            let Some((before, after)) = own(&written.0, written.1, &now) else { return Ok(false) };
            let spaced = self.spoken.get();
            let unspaced =
                |part: &[u16]| part.iter().copied().filter(|c| spaced || !matches!(c, 0x20 | 0xa0)).collect::<Vec<_>>();
            let (first, last) = match instead {
                Some(text) => (text.encode_utf16().collect(), Vec::new()),
                None => (unspaced(&now[before.clone()]), unspaced(&now[after.clone()])),
            };
            let right = first == now[before.clone()] && last == now[after.clone()];
            if right && !(anew && before.end == after.start) {
                return Ok(true);
            }
            let (mut selection, mut there) = ([TF_SELECTION::default()], 0);
            let selected = self.context.GetSelection(cookie, TF_DEFAULT_SELECTION, &mut selection, &mut there);
            let put = set(range, cookie, after, &last).and_then(|()| set(range, cookie, before, &first));
            if selected.is_ok() && there > 0 {
                let _ = self.context.SetSelection(cookie, &selection);
            }
            ManuallyDrop::drop(&mut selection[0].range);
            put.map(|()| true)
        }
    }

    /// Puts in what is due. Called from inside itself, where the program leaves the field or passes a key on as its text
    /// changes, it does nothing yet: until then no range has the ends it will have.
    ///
    /// # Safety
    /// In the write session `cookie` is of.
    pub unsafe fn write(&self, cookie: u32, sink: &ITfCompositionSink) -> Result<()> {
        if self.writes.replace(true) {
            self.again.set(true);
            return Ok(());
        }
        let _writes = Writes(self);
        loop {
            self.again.set(false);
            // SAFETY: the caller's session.
            let put = unsafe { self.write_once(cookie, sink) };
            if !self.again.get() {
                return put;
            }
        }
    }

    /// # Safety
    /// As of [Text::write].
    unsafe fn write_once(&self, cookie: u32, sink: &ITfCompositionSink) -> Result<()> {
        let (leave, mut commit, back, mut piece) = {
            let mut due = self.due.borrow_mut();
            due.made.clear();
            (std::mem::take(&mut due.leave), std::mem::take(&mut due.commit), due.back, due.piece.take())
        };
        // SAFETY: the caller's session.
        unsafe {
            let kept = piece.as_ref().and_then(|(p, _)| self.kept.take().filter(|k| k.of == name(p)));
            if let Some(kept) = kept
                && let Some((again, at)) = piece.take()
            {
                commit.replace_range(at..at + again.text.len(), "");
                let put = self.put_right(&kept.range, cookie, &kept.written, Some(&again.text), false);
                self.came(again, put.is_err().then_some(kept.range), &kept.written);
            }
            if leave && let Some(composition) = self.composition.take() {
                let written = self.written.take();
                let _ = composition.GetRange().and_then(|r| self.put_right(&r, cookie, &written, None, false));
                composition.EndComposition(cookie)?;
            }
            if self.takes_over(cookie, piece.is_some()) {
                match piece.take() {
                    Some((piece, at)) => {
                        commit.replace_range(at..at + piece.text.len(), "");
                        self.landed.replace(Some(piece));
                    }
                    None => {
                        self.due.borrow_mut().preedit = Default::default();
                        self.lost.set(true);
                    }
                }
            }
            if !commit.is_empty() {
                self.commit(cookie, &commit, back, piece.map(|(p, _)| p))?;
            }
            self.compose(cookie, sink)
        }
    }

    // Whether a sentence or other words are due in place of the ones said, and the program has not left those as they were
    // written: put in all the same they may be there twice. The composition is over then.
    //
    // SAFETY: for the caller: in the write session `cookie` is of.
    unsafe fn takes_over(&self, cookie: u32, sentence: bool) -> bool {
        let Some(composition) = self.composition().filter(|_| self.spoken.get()) else { return false };
        let (written, at) = self.written.borrow().clone();
        let more = {
            let due = &self.due.borrow().preedit.0;
            !due.is_empty() && *due != written
        };
        // SAFETY: the caller's session.
        unsafe {
            let Ok(range) = composition.GetRange() else { return false };
            if !sentence && !more || read(&range, cookie).map_or(true, |now| own(&written, at, &now).is_some()) {
                return false;
            }
            let _ = attribute::unmark(&self.context, cookie, &range);
            self.composition.take();
            self.written.take();
            let _ = composition.EndComposition(cookie);
        }
        true
    }

    /// # Safety
    /// As of [Text::write].
    unsafe fn commit(&self, cookie: u32, commit: &str, back: u32, piece: Option<Piece>) -> Result<()> {
        let text: Vec<u16> = commit.encode_utf16().collect();
        let back = commit.chars().rev().take(back as usize).map(char::len_utf16).sum::<usize>();
        let composition = self.composition.take();
        let (written, at) = self.written.take();
        // SAFETY: the caller's session.
        unsafe {
            // in the field, whatever fails after
            let went = Cell::new(false);
            let put = || -> Result<()> {
                let range = match &composition {
                    Some(c) => {
                        let range = c.GetRange()?;
                        let _ = attribute::unmark(&self.context, cookie, &range);
                        let now = read(&range, cookie).unwrap_or_default();
                        // what the program put in there stays, after it
                        if let Some((before, after)) = own(&written, at, &now).filter(|(b, a)| b.end < a.start) {
                            let end = text.len() + after.start - before.end;
                            set(&range, cookie, after, &[])?;
                            set(&range, cookie, before, &text)?;
                            went.set(true);
                            return put_cursor(&self.context, cookie, &range, end as i32);
                        }
                        range.SetText(cookie, 0, &text)?;
                        went.set(true);
                        range
                    }
                    None => {
                        let insert: ITfInsertAtSelection = self.context.cast()?;
                        let range = insert.InsertTextAtSelection(cookie, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?;
                        went.set(true);
                        range
                    }
                };
                put_cursor(&self.context, cookie, &range, (text.len() - back) as i32)
            };
            let put = put();
            if let Some(piece) = piece {
                let there = composition.as_ref().filter(|_| !went.get() && !written.is_empty());
                match there {
                    Some(c) => self.came(piece, c.GetRange().ok(), &(written, at)),
                    None if went.get() => self.came(piece, None, &(written, at)),
                    None => {}
                }
            }
            // over all the same where the text did not go in
            let ended = composition.map_or(Ok(()), |c| c.EndComposition(cookie));
            put.and(ended)
        }
    }

    /// # Safety
    /// As of [Text::write].
    unsafe fn compose(&self, cookie: u32, sink: &ITfCompositionSink) -> Result<()> {
        let ((preedit, cursor), spoken) = {
            let due = self.due.borrow();
            (due.preedit.clone(), due.spoken)
        };
        let composition = self.composition();
        // SAFETY: the caller's session.
        unsafe {
            if preedit.is_empty() {
                self.written.take();
                if let Some(c) = self.composition.take() {
                    let emptied = c.GetRange().and_then(|r| r.SetText(cookie, 0, &[]));
                    return emptied.and(c.EndComposition(cookie));
                }
                return Ok(());
            }
            let range = match composition {
                Some(c) => c.GetRange()?,
                None => {
                    let range = self.start(cookie, sink);
                    self.refuses.set(range.is_err());
                    let range = range?;
                    // something else may be due by now, or nothing, as where it turned into a password's
                    let same = self.due.borrow().preedit == (preedit.clone(), cursor);
                    if self.again.get() || !same {
                        self.again.set(true);
                        return Ok(());
                    }
                    range
                }
            };
            // The program may end the composition as the text goes in. What is there has to be known by then, or it is
            // taken for the program's own and goes in again.
            let composition = self.composition();
            let before = (self.written.replace((preedit.clone(), cursor)), self.spoken.replace(spoken));
            if before.0.0 != preedit {
                let text: Vec<u16> = preedit.encode_utf16().collect();
                let put = range.SetText(cookie, 0, &text);
                if self.composition() != composition {
                    return put;
                }
                if put.is_err() {
                    self.written.replace(before.0);
                    self.spoken.set(before.1);
                    return put;
                }
                let _ = attribute::mark(&self.context, cookie, &range);
            }
            put_cursor(&self.context, cookie, &range, cursor as i32)
        }
    }

    /// # Safety
    /// As of [Text::write].
    unsafe fn start(&self, cookie: u32, sink: &ITfCompositionSink) -> Result<ITfRange> {
        // SAFETY: the caller's session.
        unsafe {
            let insert: ITfInsertAtSelection = self.context.cast()?;
            let range = insert.InsertTextAtSelection(cookie, TF_IAS_QUERYONLY, &[])?;
            let started = self.context.cast::<ITfContextComposition>()?.StartComposition(cookie, &range, sink);
            // no composition and no failure either is how a program says no
            let composition = started.map_err(|e| if e.code().is_ok() { E_FAIL.into() } else { e })?;
            self.written.take();
            self.composition.replace(Some(composition));
            Ok(range)
        }
    }
}

// the letters of a code, without the words already chosen in it
fn typed(preedit: &str) -> String {
    letters(preedit).chars().filter(|c| *c < '\u{250}').collect()
}

fn name(piece: &Piece) -> (u32, u32) {
    (piece.talk, piece.number)
}

unsafe fn read(range: &ITfRange, cookie: u32) -> Result<Vec<u16>> {
    let mut text = Vec::new();
    // SAFETY: the caller's session; a buffer with its length.
    unsafe {
        let rest = range.Clone()?;
        loop {
            let (mut part, mut length) = ([0_u16; 256], 0);
            rest.GetText(cookie, TF_TF_MOVESTART, &mut part, &mut length)?;
            text.extend_from_slice(part.get(..length as usize).unwrap_or(&part));
            if length == 0 {
                return Ok(text);
            }
        }
    }
}

// `text` in place of the part `at` of `range`
//
// SAFETY: for the caller: in the write session `cookie` is of.
unsafe fn set(range: &ITfRange, cookie: u32, at: Range<usize>, text: &[u16]) -> Result<()> {
    if at.is_empty() && text.is_empty() {
        return Ok(());
    }
    let mut moved = 0;
    // SAFETY: the caller's session.
    unsafe {
        let part = range.Clone()?;
        part.Collapse(cookie, TF_ANCHOR_START)?;
        part.ShiftEnd(cookie, at.end as i32, &mut moved, std::ptr::null())?;
        part.ShiftStart(cookie, at.start as i32, &mut moved, std::ptr::null())?;
        part.SetText(cookie, 0, text)
    }
}
