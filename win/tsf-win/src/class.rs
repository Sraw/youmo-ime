//! What COM asks of the DLL: the text service's class, and whether the DLL may go.

use crate::guard;
use crate::module::{self, Alive};
use crate::register::SERVICE;
use crate::service::TextService;
use std::ffi::c_void;
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_POINTER, S_FALSE, S_OK};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl};
use windows::Win32::UI::TextServices::ITfTextInputProcessorEx;
use windows::core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, Result, implement};

#[implement(IClassFactory, Agile = false)]
struct Factory {
    _alive: Alive,
}

impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<IUnknown>, id: *const GUID, out: *mut *mut c_void) -> Result<()> {
        guard(|| {
            if outer.is_some() {
                return Err(CLASS_E_NOAGGREGATION.into());
            }
            if id.is_null() || out.is_null() {
                return Err(E_POINTER.into());
            }
            let service: ITfTextInputProcessorEx = TextService::new().into();
            // SAFETY: neither is null.
            unsafe { service.query(id, out).ok() }
        })
    }

    fn LockServer(&self, lock: BOOL) -> Result<()> {
        // counted as an object in use
        if lock.as_bool() {
            std::mem::forget(Alive::new());
        } else {
            drop(Alive);
        }
        Ok(())
    }
}

/// # Safety
/// The pointers are COM's: each null or valid.
#[unsafe(no_mangle)]
unsafe extern "system" fn DllGetClassObject(class: *const GUID, id: *const GUID, out: *mut *mut c_void) -> HRESULT {
    guard(|| {
        // SAFETY: the caller's promise; null is refused.
        unsafe {
            if class.is_null() || id.is_null() || out.is_null() {
                return Err(E_POINTER.into());
            }
            *out = std::ptr::null_mut();
            crate::tell_of_panics();
            if *class != SERVICE {
                return Err(CLASS_E_CLASSNOTAVAILABLE.into());
            }
            let factory: IClassFactory = Factory { _alive: Alive::new() }.into();
            factory.query(id, out).ok()
        }
    })
    .into()
}

/// No while an object is in use; a thread still connecting holds the DLL by itself.
#[unsafe(no_mangle)]
extern "system" fn DllCanUnloadNow() -> HRESULT {
    if module::in_use() { S_FALSE } else { S_OK }
}
