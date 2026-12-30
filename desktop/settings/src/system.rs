//! What Windows has of the input method: whether it is there, whether the user has it on, and turning it on.

use std::process::Command;
use windows::Win32::Foundation::{E_FAIL, FreeLibrary, RPC_E_CHANGED_MODE};
use windows::Win32::Globalization::{GetUserDefaultLocaleName, MAX_LOCALE_NAME};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx,
    CoUninitialize,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::Shell::{
    SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW,
};
use windows::Win32::UI::TextServices::{
    CLSID_TF_InputProcessorProfiles, ITfInputProcessorProfileMgr, TF_INPUTPROCESSORPROFILE,
    TF_IPP_FLAG_ENABLED, TF_PROFILETYPE_INPUTPROCESSOR,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{BOOL, HSTRING, PCWSTR, Result, s, w};
use youmo_win_common::tip::{self, CHINESE, PROFILE, SERVICE};

// of InstallLayoutOrTip
const ADD: u32 = 0;
const REMOVE: u32 = 1;

/// Whether the user has the input method on; None: it is not installed.
pub fn enabled() -> Option<bool> {
    // SAFETY: COM is initialized on this thread for the call, unless it was already another way, which serves too.
    unsafe {
        let began = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        if began.is_err() && began != RPC_E_CHANGED_MODE {
            return None;
        }
        let read = profile();
        if began.is_ok() {
            CoUninitialize();
        }
        Some(read.ok()?.dwFlags & TF_IPP_FLAG_ENABLED != 0)
    }
}

// SAFETY: for the caller: COM is initialized.
unsafe fn profile() -> Result<TF_INPUTPROCESSORPROFILE> {
    let mut out = TF_INPUTPROCESSORPROFILE::default();
    // SAFETY: an out parameter, the names constants.
    unsafe {
        let all: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        all.GetProfile(
            TF_PROFILETYPE_INPUTPROCESSOR,
            CHINESE,
            &SERVICE,
            &PROFILE,
            HKL::default(),
            &mut out,
        )?;
    }
    Ok(out)
}

/// `at` in the user's browser. This program is never an administrator's ([main]), and so neither is the browser.
pub fn browse(at: &str) -> std::result::Result<(), String> {
    let at = HSTRING::from(at);
    let mut asked = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        // this thread pumps no messages; and what went wrong the page says
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: w!("open"),
        lpFile: PCWSTR(at.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    // SAFETY: strings that outlive the call; COM is initialized for it, as what opens the address may be of COM.
    unsafe {
        let began = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let done = ShellExecuteExW(&mut asked);
        if began.is_ok() {
            CoUninitialize();
        }
        done.map_err(|e| e.to_string())
    }
}

/// Adds it to the user's input methods, as the system's own page does.
pub fn enable() -> Result<()> {
    install(ADD)
}

pub fn disable() -> Result<()> {
    install(REMOVE)
}

fn install(how: u32) -> Result<()> {
    let tip = HSTRING::from(tip::name());
    type Install = unsafe extern "system" fn(PCWSTR, u32) -> BOOL;
    // SAFETY: the system's own library, and the function's documented signature.
    unsafe {
        let library = LoadLibraryExW(w!("input.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        let installed = GetProcAddress(library, s!("InstallLayoutOrTip")).map(|f| {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, Install>(f)(
                PCWSTR(tip.as_ptr()),
                how,
            )
            .as_bool()
        });
        let _ = FreeLibrary(library);
        if installed == Some(true) {
            Ok(())
        } else {
            Err(E_FAIL.into())
        }
    }
}

/// The system's page of languages and input methods.
pub fn open_languages() -> bool {
    Command::new("explorer.exe")
        .arg("ms-settings:regionlanguage")
        .spawn()
        .is_ok()
}

/// The user's locale's name, as `zh-CN`.
pub fn locale() -> String {
    let mut name = [0_u16; MAX_LOCALE_NAME as usize];
    // SAFETY: a buffer with its length.
    let length = unsafe { GetUserDefaultLocaleName(&mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length - 1).unwrap_or(0)])
}

pub use youmo_win_common::known;
