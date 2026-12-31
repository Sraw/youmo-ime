//! How a code being typed looks in the program's field: underlined. A program asks by the number the text is marked with.

use crate::guard;
use crate::module::{Alive, Here};
use std::cell::Cell;
use std::ffi::c_void;
use windows::Win32::Foundation::{E_INVALIDARG, E_NOTIMPL, S_FALSE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::TextServices::{
    GUID_PROP_ATTRIBUTE, IEnumTfDisplayAttributeInfo, IEnumTfDisplayAttributeInfo_Impl, ITfCategoryMgr, ITfContext,
    ITfDisplayAttributeInfo, ITfDisplayAttributeInfo_Impl, ITfRange, TF_ATTR_INPUT, TF_DISPLAYATTRIBUTE, TF_LS_SOLID,
};
use windows::core::{BSTR, GUID, HRESULT, Interface, Result, implement};

const TYPED: GUID = GUID::from_u128(0x4e72b43f_8248_4e4d_93ec_9bd47d7f87aa);

windows_core::link!("msctf.dll" "system" fn TF_CreateCategoryMgr(made: *mut *mut c_void) -> HRESULT);

#[implement(ITfDisplayAttributeInfo, Agile = false)]
struct Typed {
    _alive: Alive,
}

impl ITfDisplayAttributeInfo_Impl for Typed_Impl {
    fn GetGUID(&self) -> Result<GUID> {
        Ok(TYPED)
    }

    fn GetDescription(&self) -> Result<BSTR> {
        guard(|| Ok(BSTR::from("幽默输入法")))
    }

    fn GetAttributeInfo(&self, to: *mut TF_DISPLAYATTRIBUTE) -> Result<()> {
        // SAFETY: null is refused; else the caller's own structure. No colour: the program's text's.
        let to = unsafe { to.as_mut() }.ok_or(E_INVALIDARG)?;
        *to = TF_DISPLAYATTRIBUTE { lsStyle: TF_LS_SOLID, bAttr: TF_ATTR_INPUT, ..Default::default() };
        Ok(())
    }

    fn SetAttributeInfo(&self, _: *const TF_DISPLAYATTRIBUTE) -> Result<()> {
        Err(E_NOTIMPL.into())
    }

    fn Reset(&self) -> Result<()> {
        Ok(())
    }
}

#[implement(IEnumTfDisplayAttributeInfo, Agile = false)]
struct All {
    told: Here<Cell<bool>>,
    _alive: Alive,
}

impl IEnumTfDisplayAttributeInfo_Impl for All_Impl {
    fn Clone(&self) -> Result<IEnumTfDisplayAttributeInfo> {
        guard(|| Ok(All { told: Here::new(Cell::new(self.told.get())), _alive: Alive::new() }.into()))
    }

    fn Next(&self, most: u32, to: *mut Option<ITfDisplayAttributeInfo>, length: *mut u32) -> Result<()> {
        guard(|| {
            let one = most > 0 && !self.told.get();
            // SAFETY: room for `most`; the length may be null.
            unsafe {
                if one {
                    to.write(Some(Typed { _alive: Alive::new() }.into()));
                }
                if let Some(length) = length.as_mut() {
                    *length = one.into();
                }
            }
            self.told.set(self.told.get() || one);
            if one && most == 1 || most == 0 { Ok(()) } else { Err(S_FALSE.into()) }
        })
    }

    fn Reset(&self) -> Result<()> {
        guard(|| {
            self.told.set(false);
            Ok(())
        })
    }

    fn Skip(&self, count: u32) -> Result<()> {
        guard(|| {
            let there = !self.told.replace(self.told.get() || count > 0);
            if count == 0 || count == 1 && there { Ok(()) } else { Err(S_FALSE.into()) }
        })
    }
}

pub fn all() -> IEnumTfDisplayAttributeInfo {
    All { told: Here::new(Cell::new(false)), _alive: Alive::new() }.into()
}

pub fn info(id: &GUID) -> Result<ITfDisplayAttributeInfo> {
    if *id == TYPED { Ok(Typed { _alive: Alive::new() }.into()) } else { Err(E_INVALIDARG.into()) }
}

/// Marks `range` as what is being typed.
///
/// # Safety
/// In the write session `cookie` is of.
pub unsafe fn mark(context: &ITfContext, cookie: u32, range: &ITfRange) -> Result<()> {
    let mut made = std::ptr::null_mut();
    // SAFETY: the caller's session; what is made is owned from here. Made without COM, which a program need not have
    // started.
    unsafe {
        TF_CreateCategoryMgr(&mut made).ok()?;
        let number = ITfCategoryMgr::from_raw(made).RegisterGUID(&TYPED)?;
        context.GetProperty(&GUID_PROP_ATTRIBUTE)?.SetValue(cookie, range, &VARIANT::from(number as i32))
    }
}

/// # Safety
/// As of [mark].
pub unsafe fn unmark(context: &ITfContext, cookie: u32, range: &ITfRange) -> Result<()> {
    // SAFETY: the caller's session.
    unsafe { context.GetProperty(&GUID_PROP_ATTRIBUTE)?.Clear(cookie, range) }
}
