//! An empty in-process COM server standing in for the TSF DLL while the dev-time DLL swap (win/tools/install-dev.ps1)
//! is worked out: it registers a test CLSID pointing at its own file and serves no class.
#![cfg(windows)]

use std::ffi::c_void;

use windows_sys::Win32::Foundation::{ERROR_SUCCESS, HMODULE, MAX_PATH};
use windows_sys::Win32::System::LibraryLoader::{
    GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS, GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, GetModuleFileNameW,
    GetModuleHandleExW,
};
use windows_sys::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
};
use windows_sys::Win32::System::Threading::{INFINITE, Sleep};

type Hresult = i32;
const S_OK: Hresult = 0;
const SELFREG_E_CLASS: Hresult = 0x8004_0201_u32 as i32;
const CLASS_E_CLASSNOTAVAILABLE: Hresult = 0x8004_0111_u32 as i32;

const CLSID_KEY: &str = r"Software\Classes\CLSID\{79E73465-BBDA-4D2B-A6D1-CE7433C3FEA2}";

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn own_path() -> Option<Vec<u16>> {
    let mut module: HMODULE = std::ptr::null_mut();
    let flags = GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT;
    let mut buf = [0u16; MAX_PATH as usize * 4];
    // SAFETY: the address is this function's own; buf outlives both calls.
    unsafe {
        if GetModuleHandleExW(flags, own_path as *const () as *const u16, &mut module) == 0 {
            return None;
        }
        let n = GetModuleFileNameW(module, buf.as_mut_ptr(), buf.len() as u32) as usize;
        (n > 0 && n < buf.len()).then(|| buf[..n].iter().copied().chain(Some(0)).collect())
    }
}

fn set(key: &str, name: Option<&str>, value: &[u16]) -> bool {
    let key = wide(key);
    let name = name.map(wide);
    // SAFETY: NUL-terminated strings that live across the call; the byte count includes the NUL.
    unsafe {
        RegSetKeyValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        ) == ERROR_SUCCESS
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn DllRegisterServer() -> Hresult {
    let Some(path) = own_path() else { return SELFREG_E_CLASS };
    let server = format!(r"{CLSID_KEY}\InprocServer32");
    if set(CLSID_KEY, None, &wide("youmo dev TIP (empty)"))
        && set(&server, None, &path)
        && set(&server, Some("ThreadingModel"), &wide("Apartment"))
    {
        S_OK
    } else {
        SELFREG_E_CLASS
    }
}

/// Leaves the key alone when it already points at a newer build, so the new build can register before the old one
/// is unregistered and the CLSID never goes missing in between.
#[unsafe(no_mangle)]
pub extern "system" fn DllUnregisterServer() -> Hresult {
    let Some(path) = own_path() else { return SELFREG_E_CLASS };
    let server = wide(&format!(r"{CLSID_KEY}\InprocServer32"));
    let mut buf = [0u16; MAX_PATH as usize * 4];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: buf and bytes describe the same buffer; the key string is NUL-terminated.
    let read = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            server.as_ptr(),
            std::ptr::null(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if read != ERROR_SUCCESS {
        return S_OK;
    }
    let registered = String::from_utf16_lossy(&buf[..(bytes as usize / 2)]);
    let mine = String::from_utf16_lossy(&path);
    if !registered.trim_end_matches('\0').eq_ignore_ascii_case(mine.trim_end_matches('\0')) {
        return S_OK;
    }
    let key = wide(CLSID_KEY);
    // SAFETY: NUL-terminated key path.
    match unsafe { RegDeleteTreeW(HKEY_LOCAL_MACHINE, key.as_ptr()) } {
        ERROR_SUCCESS => S_OK,
        _ => SELFREG_E_CLASS,
    }
}

/// # Safety
/// `out` is null or points at writable storage for one pointer, as COM guarantees.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(
    _clsid: *const c_void,
    _iid: *const c_void,
    out: *mut *mut c_void,
) -> Hresult {
    if !out.is_null() {
        // SAFETY: COM hands a valid out pointer when it is not null.
        unsafe { *out = std::ptr::null_mut() };
    }
    CLASS_E_CLASSNOTAVAILABLE
}

#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> Hresult {
    S_OK
}

/// `rundll32 youmo_devtip.dll,Hold`: keeps the DLL loaded in a live process, the way an app holds a TIP.
#[unsafe(no_mangle)]
pub extern "system" fn Hold(_hwnd: *mut c_void, _instance: *mut c_void, _command: *const u8, _show: i32) {
    loop {
        // SAFETY: plain sleep.
        unsafe { Sleep(INFINITE) };
    }
}
