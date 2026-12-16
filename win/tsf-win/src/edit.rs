//! Changes to a field: TSF lets them in only inside an edit session, which it calls back for.

use crate::guard;
use crate::module::{Alive, Here};
use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::Win32::UI::TextServices::{
    ITfContext, ITfEditSession, ITfEditSession_Impl, ITfRange, TF_AE_NONE, TF_ANCHOR_END, TF_ANCHOR_START,
    TF_CONTEXT_EDIT_CONTEXT_FLAGS, TF_SELECTION, TF_SELECTIONSTYLE,
};
use windows::core::{HRESULT, Result, implement};

type Change = Box<dyn FnOnce(u32) -> Result<()>>;

#[implement(ITfEditSession, Agile = false)]
struct Edit {
    change: Here<Cell<Option<Change>>>,
    _alive: Alive,
}

impl ITfEditSession_Impl for Edit_Impl {
    fn DoEditSession(&self, cookie: u32) -> Result<()> {
        guard(|| self.change.take().map_or(Ok(()), |change| change(cookie)))
    }
}

#[derive(Debug)]
pub enum Edited {
    /// The change ran, whatever came of it.
    Now(Result<()>),
    /// It will.
    Later,
    /// It never will.
    Refused(HRESULT),
}

/// Runs `change` in an edit session of `context`, now or later as `how` asks.
pub fn edit(
    context: &ITfContext,
    client: u32,
    how: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    change: impl FnOnce(u32) -> Result<()> + 'static,
) -> Edited {
    let ran = Rc::new(Cell::new(false));
    let change = {
        let ran = ran.clone();
        move |cookie| {
            ran.set(true);
            change(cookie)
        }
    };
    let session: ITfEditSession =
        Edit { change: Here::new(Cell::new(Some(Box::new(change)))), _alive: Alive::new() }.into();
    // SAFETY: the session is kept by TSF for as long as it needs it.
    let asked = unsafe { context.RequestEditSession(client, &session, how) };
    let code = asked.unwrap_or_else(|e| e.code());
    match (ran.get(), code.is_ok()) {
        (true, _) => Edited::Now(code.ok()),
        (false, true) => Edited::Later,
        (false, false) => Edited::Refused(code),
    }
}

/// The cursor put `at` UTF-16 units into `range`.
///
/// # Safety
/// In the write session `cookie` is of.
pub unsafe fn put_cursor(context: &ITfContext, cookie: u32, range: &ITfRange, at: i32) -> Result<()> {
    // SAFETY: the caller's session; the selection's range is released here.
    unsafe {
        let cursor = range.Clone()?;
        cursor.Collapse(cookie, TF_ANCHOR_START)?;
        let mut moved = 0;
        cursor.ShiftEnd(cookie, at, &mut moved, std::ptr::null())?;
        cursor.Collapse(cookie, TF_ANCHOR_END)?;
        let style = TF_SELECTIONSTYLE { ase: TF_AE_NONE, fInterimChar: false.into() };
        let mut selection = [TF_SELECTION { range: ManuallyDrop::new(Some(cursor)), style }];
        let set = context.SetSelection(cookie, &selection);
        ManuallyDrop::drop(&mut selection[0].range);
        set
    }
}
