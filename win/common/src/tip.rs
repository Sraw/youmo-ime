//! Who the text service is to Windows, and telling the machine so: the COM class, the input method's profile and its
//! categories.

use crate::registry::{Key, View};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{E_FAIL, ERROR_FILE_NOT_FOUND};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIP_KEYBOARD, GUID_TFCAT_TIPCAP_COMLESS, GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT, GUID_TFCAT_TIPCAP_SECUREMODE, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED, ITfCategoryMgr, ITfInputProcessorProfileMgr,
};
use windows::core::{GUID, Result};

/// install-dev.ps1 has both too.
pub const SERVICE: GUID = GUID::from_u128(0xdeca756f_3ffd_487c_a899_ae4c713ec80e);
pub const PROFILE: GUID = GUID::from_u128(0x359cd322_05a0_4db9_886a_707ead5d9d76);

pub const CHINESE: u16 = 0x0804;
pub const NAME: &str = "幽默输入法";

// What a program may see of it: a keyboard, in the sandboxed ones and those without COM too, with a mode by the clock that
// the system's switch turns, text that looks typed, and candidates that the program may show itself.
const CATEGORIES: [GUID; 7] = [
    GUID_TFCAT_TIP_KEYBOARD,
    GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIPCAP_COMLESS,
    GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT,
    GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT,
    GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
];

// It may be activated in the sign-in screen, where it does nothing (tsf-win's secure.rs). Windows starts a session with the
// input method the sign-in screen had: where this is the only Chinese one and is not let in there, that is a US keyboard.
const SECURE: GUID = GUID_TFCAT_TIPCAP_SECUREMODE;

/// As the user's list of input methods names it.
pub fn name() -> String {
    format!("{CHINESE:04X}:{{{SERVICE:?}}}{{{PROFILE:?}}}")
}

fn class() -> String {
    format!(r"Software\Classes\CLSID\{{{SERVICE:?}}}")
}

/// The DLL the programs of `view` load.
pub fn registered(view: View) -> Option<PathBuf> {
    let key = Key::open(HKEY_LOCAL_MACHINE, &format!(r"{}\InprocServer32", class()), view).ok()?;
    key.text("").map(Into::into)
}

fn categories() -> Result<ITfCategoryMgr> {
    // SAFETY: a plain COM call, on a thread that has COM.
    unsafe { CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER) }
}

/// Into the sign-in screen: only once every kind of program loads a DLL that knows to do nothing there. COM is the
/// thread's.
pub fn let_in() -> Result<()> {
    // SAFETY: as above.
    unsafe { categories()?.RegisterCategory(&SERVICE, &SECURE, &SERVICE) }
}

/// Out of the sign-in screen again; an error where it is let in still, or nothing tells. COM is the thread's.
pub fn keep_out() -> Result<()> {
    // SAFETY: as above. What it answers where there is no such category is not documented.
    let _ = unsafe { categories()?.UnregisterCategory(&SERVICE, &SECURE, &SERVICE) };
    if is_let_in()? { Err(E_FAIL.into()) } else { Ok(()) }
}

/// COM is the thread's.
pub fn is_let_in() -> Result<bool> {
    // SAFETY: as above.
    let all = unsafe { categories()?.EnumCategoriesInItem(&SERVICE)? };
    loop {
        let (mut one, mut length) = ([GUID::default()], 0);
        // SAFETY: room for the one asked for.
        unsafe { all.Next(&mut one, Some(&mut length)).ok()? };
        if length == 0 || one[0] == SECURE {
            return Ok(length > 0);
        }
    }
}

/// Each kind of program told its DLL; `icon`: the file whose first icon is the input method's. COM is the thread's.
pub fn register(servers: &[(View, &Path)], icon: &Path) -> Result<()> {
    for (view, dll) in servers {
        Key::create(HKEY_LOCAL_MACHINE, &class(), *view)?.set_text("", NAME)?;
        let server = Key::create(HKEY_LOCAL_MACHINE, &format!(r"{}\InprocServer32", class()), *view)?;
        server.set_text("", dll.to_str().ok_or(E_FAIL)?)?;
        server.set_text("ThreadingModel", "Apartment")?;
    }
    let icon = icon.to_str().ok_or(E_FAIL)?;
    let (name, icon): (Vec<u16>, Vec<u16>) = (NAME.encode_utf16().collect(), icon.encode_utf16().collect());
    // SAFETY: plain COM calls, on a thread that has COM.
    unsafe {
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profiles.RegisterProfile(&SERVICE, CHINESE, &PROFILE, &name, &icon, 0, HKL::default(), 0, true, 0)?;
        let categories = categories()?;
        CATEGORIES.iter().try_for_each(|c| categories.RegisterCategory(&SERVICE, c, &SERVICE))
    }
}

/// What is gone already is no failure. COM is the thread's.
pub fn unregister(views: &[View]) -> Result<()> {
    // SAFETY: as in `register`.
    unsafe {
        if let Ok(categories) = categories() {
            for c in [&SECURE].into_iter().chain(&CATEGORIES) {
                let _ = categories.UnregisterCategory(&SERVICE, c, &SERVICE);
            }
        }
        if let Ok(profiles) = CoCreateInstance::<_, ITfInputProcessorProfileMgr>(
            &CLSID_TF_InputProcessorProfiles,
            None,
            CLSCTX_INPROC_SERVER,
        ) {
            let _ = profiles.UnregisterProfile(&SERVICE, CHINESE, &PROFILE, 0);
        }
    }
    // Windows leaves the second's keys there, with nothing in them
    let of = [r"Software\Classes\CLSID", r"Software\Microsoft\CTF\TIP"];
    views.iter().flat_map(|view| of.map(|path| (*view, path))).try_for_each(|(view, path)| {
        match Key::open_to_change(HKEY_LOCAL_MACHINE, path, view) {
            Ok(key) => key.delete(&format!("{{{SERVICE:?}}}")),
            // with nothing above it, ours is gone too
            Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
            Err(e) => Err(e),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_name_is_the_one_windows_lists() {
        assert_eq!(name(), "0804:{DECA756F-3FFD-487C-A899-AE4C713EC80E}{359CD322-05A0-4DB9-886A-707EAD5D9D76}");
    }
}
