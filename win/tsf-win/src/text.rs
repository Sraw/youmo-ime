//! One field's text: what is still to go into it, and the composition. An edit session can come late, after others asked
//! for since, so each one puts in all that is due by then and an older one finds nothing left to do.

use crate::edit::put_cursor;
use std::cell::{Cell, RefCell};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::UI::TextServices::{
    INSERT_TEXT_AT_SELECTION_FLAGS, ITfComposition, ITfCompositionSink, ITfContext, ITfContextComposition,
    ITfInsertAtSelection, ITfRange, TF_IAS_QUERYONLY, TF_TF_MOVESTART,
};
use windows::core::{IUnknown, Interface, Result};
use youmo_wire::message::Shown;

pub struct Text {
    pub context: ITfContext,
    composition: RefCell<Option<ITfComposition>>,
    due: RefCell<Due>,
    // what the composition holds, and its cursor
    written: RefCell<(String, u32)>,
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
}

impl Text {
    pub fn new(context: ITfContext) -> Text {
        Text {
            context,
            composition: RefCell::default(),
            due: RefCell::default(),
            written: RefCell::default(),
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

    pub fn refuses(&self) -> bool {
        self.refuses.get()
    }

    pub fn add(&self, shown: &Shown) {
        let mut due = self.due.borrow_mut();
        due.commit.push_str(&shown.commit);
        if !shown.commit.is_empty() {
            due.back = shown.cursor_back;
        }
        due.preedit = (shown.preedit.clone(), shown.preedit_cursor);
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

    /// What is typed stays in the field as its letters.
    pub fn leave(&self) {
        let in_field = self.settled();
        let mut due = self.due.borrow_mut();
        let (preedit, _) = std::mem::take(&mut due.preedit);
        if in_field {
            due.leave = !preedit.is_empty();
        } else if !preedit.is_empty() {
            due.commit.extend(preedit.chars().filter(|c| *c != ' '));
            due.back = 0;
        }
    }

    /// The program would have none of it.
    pub fn drop_due(&self) {
        self.due.take();
    }

    /// The program ended the composition `ended`; whether it was this field's. Its letters stay.
    pub fn ended(&self, ended: Option<&ITfComposition>, cookie: u32) -> bool {
        let same = |c: &ITfComposition| {
            let id = |c: &ITfComposition| c.cast::<IUnknown>().ok();
            ended.is_some_and(|e| id(e) == id(c))
        };
        let Some(composition) = self.composition().filter(same) else { return false };
        self.composition.take();
        self.written.take();
        self.due.borrow_mut().preedit = Default::default();
        // SAFETY: TSF's cookie for this.
        let _ = unsafe { unspace(&composition, cookie) };
        true
    }

    /// Puts in what is due.
    ///
    /// # Safety
    /// In the write session `cookie` is of.
    pub unsafe fn write(&self, cookie: u32, sink: &ITfCompositionSink) -> Result<()> {
        let (leave, commit, back) = {
            let mut due = self.due.borrow_mut();
            (std::mem::take(&mut due.leave), std::mem::take(&mut due.commit), due.back)
        };
        // SAFETY: the caller's session.
        unsafe {
            if leave && let Some(composition) = self.composition.take() {
                self.written.take();
                let _ = unspace(&composition, cookie);
                composition.EndComposition(cookie)?;
            }
            if !commit.is_empty() {
                self.commit(cookie, &commit, back)?;
            }
            self.compose(cookie, sink)
        }
    }

    /// # Safety
    /// As of [Text::write].
    unsafe fn commit(&self, cookie: u32, commit: &str, back: u32) -> Result<()> {
        let text: Vec<u16> = commit.encode_utf16().collect();
        let back = commit.chars().rev().take(back as usize).map(char::len_utf16).sum::<usize>();
        let composition = self.composition.take();
        self.written.take();
        // SAFETY: the caller's session.
        unsafe {
            let put = || -> Result<()> {
                let range = match &composition {
                    Some(c) => {
                        let range = c.GetRange()?;
                        range.SetText(cookie, 0, &text)?;
                        range
                    }
                    None => {
                        let insert: ITfInsertAtSelection = self.context.cast()?;
                        insert.InsertTextAtSelection(cookie, INSERT_TEXT_AT_SELECTION_FLAGS(0), &text)?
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
        let (preedit, cursor) = self.due.borrow().preedit.clone();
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
            }
            put_cursor(&self.context, cookie, &range, cursor as i32)?;
        }
        self.written.replace((preedit, cursor));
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

// What is typed, without the spaces the engine puts between syllables. Read from the field, as the program may have put
// the key that found the engine gone in already.
//
// SAFETY: for the caller: in the write session `cookie` is of.
unsafe fn unspace(composition: &ITfComposition, cookie: u32) -> Result<()> {
    // SAFETY: the caller's session; a buffer with its length.
    unsafe {
        let range = composition.GetRange()?;
        let mut text = Vec::new();
        let rest = range.Clone()?;
        loop {
            let (mut part, mut length) = ([0_u16; 256], 0);
            rest.GetText(cookie, TF_TF_MOVESTART, &mut part, &mut length)?;
            text.extend_from_slice(part.get(..length as usize).unwrap_or(&part));
            if length == 0 {
                break;
            }
        }
        let letters: Vec<u16> = text.iter().copied().filter(|c| *c != u16::from(b' ')).collect();
        if letters.len() < text.len() {
            range.SetText(cookie, 0, &letters)?;
            put_cursor(&range.GetContext()?, cookie, &range, letters.len() as i32)?;
        }
    }
    Ok(())
}
