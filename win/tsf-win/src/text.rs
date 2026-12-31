//! One field's text: what is still to go into it, and the composition. An edit session can come late, after others asked
//! for since, so each one puts in all that is due by then and an older one finds nothing left to do.

use crate::attribute;
use crate::edit::put_cursor;
use std::cell::{Cell, RefCell};
use std::mem::ManuallyDrop;
use std::ops::Range;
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
    // the program lets no composition start
    refuses: Cell<bool>,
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
    // `commit` has it
    piece: Option<Piece>,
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
            refuses: Cell::new(false),
        }
    }

    pub fn composition(&self) -> Option<ITfComposition> {
        self.composition.borrow().clone()
    }

    /// Something is typed and not committed, in the field or on its way there.
    pub fn composing(&self) -> bool {
        self.composition.borrow().is_some() || !self.due.borrow().preedit.0.is_empty()
    }

    /// Words said for good are on their way there.
    pub fn owes(&self) -> bool {
        self.due.borrow().piece.is_some()
    }

    pub fn refuses(&self) -> bool {
        self.refuses.get()
    }

    /// `spoken`: what is typed is a talk's.
    pub fn add(&self, shown: &Shown, spoken: bool) {
        let mut due = self.due.borrow_mut();
        due.commit.push_str(&shown.commit);
        if !shown.commit.is_empty() {
            due.back = shown.cursor_back;
        }
        due.preedit = (shown.preedit.clone(), shown.preedit_cursor);
        due.spoken = spoken;
    }

    /// Words said for good; those on their way already are given again until [Text::landed] tells of them.
    pub fn add_piece(&self, piece: &Piece) {
        let mut due = self.due.borrow_mut();
        let is = |p: &Piece| (p.talk, p.number) == (piece.talk, piece.number);
        if !due.piece.as_ref().is_some_and(is) {
            due.commit.push_str(&piece.text);
            due.back = 0;
            due.piece = Some(piece.clone());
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

    /// What is typed stays in the field as its letters, and what was said as it is.
    pub fn leave(&self) {
        let in_field = self.settled();
        let mut due = self.due.borrow_mut();
        let plain = due.plain();
        let (preedit, _) = std::mem::take(&mut due.preedit);
        if in_field {
            due.leave = !preedit.is_empty();
        } else if !preedit.is_empty() {
            due.commit.push_str(&plain);
            due.back = 0;
        }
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
        // SAFETY: TSF's cookie for this.
        if let Ok(true) = unsafe { self.put_right(&composition, cookie, &written, instead.as_deref()) } {
            self.landed.replace(due.piece);
        }
        true
    }

    // What was `written` in a composition that is over made what stays there: `instead`, or the same without the spaces the
    // engine put between syllables. What the program put in among it, and the cursor wherever it is, stay. False: what
    // was written is not found.
    //
    // SAFETY: for the caller: in the write session `cookie` is of.
    unsafe fn put_right(
        &self,
        composition: &ITfComposition,
        cookie: u32,
        written: &(String, u32),
        instead: Option<&str>,
    ) -> Result<bool> {
        // SAFETY: the caller's session; the selection's range is released here.
        unsafe {
            let range = composition.GetRange()?;
            let _ = attribute::unmark(&self.context, cookie, &range);
            let now = read(&range, cookie)?;
            let Some((before, after)) = own(&written.0, written.1, &now) else { return Ok(false) };
            let spaced = self.spoken.get();
            let unspaced =
                |part: &[u16]| part.iter().copied().filter(|c| spaced || !matches!(c, 0x20 | 0xa0)).collect::<Vec<_>>();
            let (first, last) = match instead {
                Some(text) => (text.encode_utf16().collect(), Vec::new()),
                None => (unspaced(&now[before.clone()]), unspaced(&now[after.clone()])),
            };
            if first == now[before.clone()] && last == now[after.clone()] {
                return Ok(true);
            }
            let (mut selection, mut there) = ([TF_SELECTION::default()], 0);
            let selected = self.context.GetSelection(cookie, TF_DEFAULT_SELECTION, &mut selection, &mut there);
            let put = set(&range, cookie, after, &last).and_then(|()| set(&range, cookie, before, &first));
            if selected.is_ok() && there > 0 {
                let _ = self.context.SetSelection(cookie, &selection);
            }
            ManuallyDrop::drop(&mut selection[0].range);
            put.map(|()| true)
        }
    }

    /// Puts in what is due.
    ///
    /// # Safety
    /// In the write session `cookie` is of.
    pub unsafe fn write(&self, cookie: u32, sink: &ITfCompositionSink) -> Result<()> {
        let (leave, commit, back, piece) = {
            let mut due = self.due.borrow_mut();
            (std::mem::take(&mut due.leave), std::mem::take(&mut due.commit), due.back, due.piece.take())
        };
        // SAFETY: the caller's session.
        unsafe {
            if leave && let Some(composition) = self.composition.take() {
                let written = self.written.take();
                let _ = self.put_right(&composition, cookie, &written, None);
                composition.EndComposition(cookie)?;
            }
            if !commit.is_empty() {
                self.commit(cookie, &commit, back, piece)?;
            }
            self.compose(cookie, sink)
        }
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
            let went = || {
                if piece.is_some() {
                    self.landed.replace(piece);
                }
            };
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
                            went();
                            return put_cursor(&self.context, cookie, &range, end as i32);
                        }
                        range.SetText(cookie, 0, &text)?;
                        went();
                        range
                    }
                    None => {
                        let insert: ITfInsertAtSelection = self.context.cast()?;
                        let range = insert.InsertTextAtSelection(cookie, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?;
                        went();
                        range
                    }
                };
                put_cursor(&self.context, cookie, &range, (text.len() - back) as i32)
            };
            let put = put();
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
                    range?
                }
            };
            if self.written.borrow().0 != preedit {
                let text: Vec<u16> = preedit.encode_utf16().collect();
                range.SetText(cookie, 0, &text)?;
                let _ = attribute::mark(&self.context, cookie, &range);
            }
            put_cursor(&self.context, cookie, &range, cursor as i32)?;
        }
        self.written.replace((preedit, cursor));
        self.spoken.set(spoken);
        Ok(())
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
