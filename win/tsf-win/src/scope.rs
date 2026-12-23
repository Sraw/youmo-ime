//! What kind of field this is, as its program says by its input scopes: a browser's private window and a password box have
//! one of their own.

use crate::edit::{Edited, edit};
use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::TextServices::{
    GUID_PROP_INPUTSCOPE, IS_ALPHANUMERIC_PIN, IS_ALPHANUMERIC_PIN_SET, IS_DIGITS, IS_EMAIL_SMTPEMAILADDRESS,
    IS_EMAIL_USERNAME, IS_LOGINNAME, IS_NUMBER, IS_NUMERIC_PASSWORD, IS_NUMERIC_PIN, IS_PASSWORD, IS_PRIVATE,
    IS_SEARCH, IS_URL, ITfContext, ITfInputScope, ITfRange, InputScope, TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    TF_DEFAULT_SELECTION, TF_ES_ASYNCDONTCARE, TF_ES_READ, TF_ES_SYNC, TF_SELECTION,
};
use windows::core::{IUnknown, Interface, Result};
use youmo_wire::message::Field;

const SECRET: [InputScope; 5] =
    [IS_PASSWORD, IS_NUMERIC_PASSWORD, IS_NUMERIC_PIN, IS_ALPHANUMERIC_PIN, IS_ALPHANUMERIC_PIN_SET];

// where a digit is part of what is typed, never a pick. A search box is one: Edge's and Chrome's address bar says
// IS_SEARCH, not IS_URL, to an input method of Chinese, Japanese or Korean, and their own list of what may follow is
// there under the field, where ours would cover it
const ADDRESS: [InputScope; 7] =
    [IS_URL, IS_SEARCH, IS_EMAIL_SMTPEMAILADDRESS, IS_EMAIL_USERNAME, IS_LOGINNAME, IS_NUMBER, IS_DIGITS];

pub enum Read {
    Is(Field),
    /// It let itself be read, and what it said could not be.
    Failed,
    /// Not now.
    Refused,
}

pub fn read(context: &ITfContext, client: u32) -> Read {
    let found = Rc::new(Cell::new(None));
    let into = found.clone();
    match session(context, client, TF_ES_SYNC, move |kind| into.set(kind)) {
        Edited::Now(_) => found.get().map_or(Read::Failed, Read::Is),
        _ => Read::Refused,
    }
}

/// Reads it whenever the program lets that be; None to `then` where it fails. False: never.
pub fn read_later(context: &ITfContext, client: u32, then: impl FnOnce(Option<Field>) + 'static) -> bool {
    !matches!(session(context, client, TF_ES_ASYNCDONTCARE, then), Edited::Refused(_))
}

fn session(
    context: &ITfContext,
    client: u32,
    how: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    then: impl FnOnce(Option<Field>) + 'static,
) -> Edited {
    let of = context.clone();
    edit(context, client, TF_ES_READ | how, move |cookie| {
        // SAFETY: in the session.
        let scopes = unsafe { scopes(&of, cookie) };
        then(scopes.ok().map(|scopes| {
            let any = |of: &[InputScope]| scopes.iter().any(|s| of.contains(s));
            Field { secret: any(&SECRET), private: any(&[IS_PRIVATE]), address: any(&ADDRESS), ..Field::default() }
        }));
        Ok(())
    })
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

/// None at all of a field that says nothing, which is an ordinary one.
///
/// # Safety
/// In the session `cookie` is of.
unsafe fn scopes(context: &ITfContext, cookie: u32) -> Result<Vec<InputScope>> {
    // SAFETY: the caller's session; out parameters; the list is copied before it is freed.
    unsafe {
        let range = selected(context, cookie).ok().flatten().map_or_else(|| context.GetStart(cookie), Ok)?;
        let value = match context.GetAppProperty(&GUID_PROP_INPUTSCOPE)?.GetValue(cookie, &range) {
            // TSF's answer of a program that has no such thing to say
            Err(e) if e.code() == E_FAIL => return Ok(Vec::new()),
            value => value?,
        };
        if value.is_empty() {
            return Ok(Vec::new());
        }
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
