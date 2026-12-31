//! What kind of field this is, as its program says by its input scopes: a browser's private window and a password box have
//! one of their own.

use crate::edit::{Edited, edit};
use std::cell::Cell;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::TextServices::{
    GUID_PROP_INPUTSCOPE, IS_ALPHANUMERIC_PIN, IS_ALPHANUMERIC_PIN_SET, IS_DIGITS, IS_EMAIL_SMTPEMAILADDRESS,
    IS_EMAIL_USERNAME, IS_LOGINNAME, IS_NUMBER, IS_NUMERIC_PASSWORD, IS_NUMERIC_PIN, IS_PASSWORD, IS_PRIVATE,
    IS_SEARCH, IS_URL, ITfContext, ITfInputScope, ITfRange, InputScope, TF_ANCHOR_START, TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    TF_DEFAULT_SELECTION, TF_ES_ASYNCDONTCARE, TF_ES_READ, TF_ES_SYNC, TF_SELECTION, TF_SS_TRANSITORY,
};
use windows::core::{IUnknown, Interface, Result};
use youmo_wire::message::{BEFORE_MOST, Before, Field};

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

/// The text before the cursor, and what the program took to tell it; None: it did not.
pub type Told = Rc<Cell<Option<(Option<Before>, Duration)>>>;

/// What it is, now or not at all; `before`: in the same session the text before the cursor too, but where a field says it
/// is not to be read.
pub fn read(context: &ITfContext, client: u32, before: Option<Told>) -> Read {
    let found = Rc::new(Cell::new(None));
    let (into, of) = (found.clone(), context.clone());
    let asked = session(context, client, TF_ES_SYNC, move |kind, cookie| {
        into.set(kind);
        if let (Some(before), Some(Field { secret: false, private: false, .. })) = (before, kind) {
            let start = Instant::now();
            // SAFETY: in the session.
            let text = unsafe { stands_before(&of, cookie) };
            before.set(Some((text, start.elapsed())));
        }
    });
    match asked {
        Edited::Now(_) => found.get().map_or(Read::Failed, Read::Is),
        _ => Read::Refused,
    }
}

/// Reads it whenever the program lets that be; None to `then` where it fails. False: never.
pub fn read_later(context: &ITfContext, client: u32, then: impl FnOnce(Option<Field>) + 'static) -> bool {
    !matches!(session(context, client, TF_ES_ASYNCDONTCARE, |kind, _| then(kind)), Edited::Refused(_))
}

fn session(
    context: &ITfContext,
    client: u32,
    how: TF_CONTEXT_EDIT_CONTEXT_FLAGS,
    then: impl FnOnce(Option<Field>, u32) + 'static,
) -> Edited {
    let of = context.clone();
    edit(context, client, TF_ES_READ | how, move |cookie| {
        // SAFETY: in the session.
        let scopes = unsafe { scopes(&of, cookie) };
        let kind = scopes.ok().map(|scopes| {
            let any = |of: &[InputScope]| scopes.iter().any(|s| of.contains(s));
            Field { secret: any(&SECRET), private: any(&[IS_PRIVATE]), address: any(&ADDRESS), ..Field::default() }
        });
        then(kind, cookie);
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

#[cfg(test)]
thread_local! {
    // TSF reads the program's text for itself too, so only this side can count ours
    pub static READS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

// The end of the text before the cursor, or before what is selected, which the next letter takes the place of. None where
// the program does not say; empty at the beginning.
//
// SAFETY: for the caller: in the session `cookie` is of.
unsafe fn stands_before(context: &ITfContext, cookie: u32) -> Option<Before> {
    #[cfg(test)]
    READS.set(READS.get() + 1);
    // SAFETY: the caller's session; out parameters; a buffer with its length.
    unsafe {
        let before = selected(context, cookie).ok()??.Clone().ok()?;
        before.Collapse(cookie, TF_ANCHOR_START).ok()?;
        let mut moved = 0;
        before.ShiftStart(cookie, -(BEFORE_MOST as i32), &mut moved, std::ptr::null()).ok()?;
        if moved == 0 {
            // an older program's field, which TSF stands in for, has no text to tell of and looks empty
            let stands_in = context.GetStatus().ok()?.dwStaticFlags & TF_SS_TRANSITORY != 0;
            let start = context.GetStart(cookie).ok()?;
            let at_start = before.IsEqualStart(cookie, &start, TF_ANCHOR_START).is_ok_and(|b| b.as_bool());
            return (at_start && !stands_in).then(Before::default);
        }
        let (mut text, mut length) = ([0_u16; BEFORE_MOST], 0);
        before.GetText(cookie, 0, &mut text, &mut length).ok()?;
        let text = text.get(..length as usize).filter(|t| !t.is_empty())?;
        // cut within a pair
        let text = if (0xdc00..0xe000).contains(&text[0]) { &text[1..] } else { text };
        String::from_utf16(text).ok().map(Before::from)
    }
}

/// Whether it says now that it is a password's.
///
/// # Safety
/// In the session `cookie` is of.
pub unsafe fn is_secret(context: &ITfContext, cookie: u32) -> bool {
    // SAFETY: the caller's session.
    unsafe { scopes(context, cookie) }.is_ok_and(|scopes| scopes.iter().any(|s| SECRET.contains(s)))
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
