//! What kind of field this is, as its program says by its input scopes: a browser's private window and a password box have
//! one of their own.

use crate::edit::{Edited, edit};
use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::TextServices::{
    GUID_PROP_INPUTSCOPE, IS_ALPHANUMERIC_PIN, IS_ALPHANUMERIC_PIN_SET, IS_NUMERIC_PASSWORD, IS_NUMERIC_PIN,
    IS_PASSWORD, IS_PRIVATE, ITfContext, ITfInputScope, ITfRange, InputScope, TF_DEFAULT_SELECTION, TF_ES_READ,
    TF_ES_SYNC, TF_SELECTION,
};
use windows::core::{IUnknown, Interface, Result};
use youmo_wire::message::Field;

const SECRET: [InputScope; 5] =
    [IS_PASSWORD, IS_NUMERIC_PASSWORD, IS_NUMERIC_PIN, IS_ALPHANUMERIC_PIN, IS_ALPHANUMERIC_PIN_SET];

/// None: the program does not let it be read now.
pub fn read(context: &ITfContext, client: u32) -> Option<Field> {
    let found = Rc::new(Cell::new(Field::default()));
    let (of, into) = (context.clone(), found.clone());
    let edited = edit(context, client, TF_ES_READ | TF_ES_SYNC, move |cookie| {
        // SAFETY: in the session. A field that says nothing is an ordinary one.
        let scopes = unsafe { scopes(&of, cookie) }.unwrap_or_default();
        let any = |of: &[InputScope]| scopes.iter().any(|s| of.contains(s));
        into.set(Field { secret: any(&SECRET), private: any(&[IS_PRIVATE]) });
        Ok(())
    });
    matches!(edited, Edited::Now(Ok(()))).then(|| found.get())
}

/// What is selected, where there is anything to select.
///
/// # Safety
/// In the session `cookie` is of.
pub unsafe fn selected(context: &ITfContext, cookie: u32) -> Result<Option<ITfRange>> {
    let (mut selection, mut there) = ([TF_SELECTION::default()], 0);
    // SAFETY: the caller's session; out parameters.
    unsafe {
        let selected = context.GetSelection(cookie, TF_DEFAULT_SELECTION, &mut selection, &mut there);
        let range = ManuallyDrop::take(&mut selection[0].range);
        selected.map(|()| range)
    }
}

/// # Safety
/// In the session `cookie` is of.
unsafe fn scopes(context: &ITfContext, cookie: u32) -> Result<Vec<InputScope>> {
    // SAFETY: the caller's session; out parameters; the list is copied before it is freed.
    unsafe {
        let range = selected(context, cookie)?.map_or_else(|| context.GetStart(cookie), Ok)?;
        let value = context.GetAppProperty(&GUID_PROP_INPUTSCOPE)?.GetValue(cookie, &range)?;
        let scope: ITfInputScope = IUnknown::try_from(&value)?.cast()?;
        let (mut list, mut length) = (std::ptr::null_mut::<InputScope>(), 0);
        scope.GetInputScopes(&mut list, &mut length)?;
        if list.is_null() {
            return Ok(Vec::new());
        }
        let scopes = std::slice::from_raw_parts(list, length as usize).to_vec();
        CoTaskMemFree(Some(list.cast_const().cast()));
        Ok(scopes)
    }
}
