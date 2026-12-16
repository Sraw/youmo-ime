//! Changes to a field: TSF lets them in only inside an edit session, which it calls back for.

use crate::guard;
use crate::module::{Alive, Here};
use std::cell::Cell;
use std::mem::ManuallyDrop;
use windows::Win32::UI::TextServices::{
    ITfContext, ITfEditSession, ITfEditSession_Impl, ITfRange, TF_AE_NONE, TF_ANCHOR_END, TF_ANCHOR_START,
    TF_CONTEXT_EDIT_CONTEXT_FLAGS, TF_SELECTION, TF_SELECTIONSTYLE,
};
use windows::core::{Result, implement};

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

/// Runs `change` in an edit session of `context`, now or later as `how` asks.
pub fn edit(
    context: &ITfContext,
    client: u32,
    how: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    change: impl FnOnce(u32) -> Result<()> + 'static,
) -> Result<()> {
    let session: ITfEditSession =
        Edit { change: Here::new(Cell::new(Some(Box::new(change)))), _alive: Alive::new() }.into();
    // SAFETY: the session is kept by TSF for as long as it needs it.
    unsafe { context.RequestEditSession(client, &session, how)?.ok() }
}

/// The cursor put `at` UTF-16 units into `range`.
pub fn put_cursor(context: &ITfContext, cookie: u32, range: &ITfRange, at: i32) -> Result<()> {
    // SAFETY: called in the edit session `cookie` is of; the selection's range is released here.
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
