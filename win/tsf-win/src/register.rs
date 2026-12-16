//! Who this is to Windows, and telling it so machine-wide: the COM class, the input method's profile and its categories.

use crate::{guard, module};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{E_FAIL, ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::System::Registry::{
    HKEY_LOCAL_MACHINE, REG_SZ, RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW, RegSetKeyValueW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::HKL;
use windows::Win32::UI::TextServices::{
    CLSID_TF_CategoryMgr, CLSID_TF_InputProcessorProfiles, GUID_TFCAT_DISPLAYATTRIBUTEPROVIDER,
    GUID_TFCAT_TIP_KEYBOARD, GUID_TFCAT_TIPCAP_COMLESS, GUID_TFCAT_TIPCAP_IMMERSIVESUPPORT,
    GUID_TFCAT_TIPCAP_INPUTMODECOMPARTMENT, GUID_TFCAT_TIPCAP_SYSTRAYSUPPORT, GUID_TFCAT_TIPCAP_UIELEMENTENABLED,
    ITfCategoryMgr, ITfInputProcessorProfileMgr,
};
use windows::core::{GUID, HRESULT, PCWSTR, Result};
use youmo_win_common::wide;

/// install-dev.ps1 has both too.
pub const SERVICE: GUID = GUID::from_u128(0xdeca756f_3ffd_487c_a899_ae4c713ec80e);
const PROFILE: GUID = GUID::from_u128(0x359cd322_05a0_4db9_886a_707ead5d9d76);

const CHINESE: u16 = 0x0804;
const NAME: &str = "幽默输入法";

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

fn class() -> String {
    format!(r"Software\Classes\CLSID\{{{SERVICE:?}}}")
}

fn set(key: &str, name: Option<&str>, value: &str) -> Result<()> {
    let (key, name, value) = (wide(key), name.map(wide), wide(value));
    let name = name.as_ref().map_or(PCWSTR::null(), |n| PCWSTR(n.as_ptr()));
    let data = value.as_ptr().cast::<c_void>();
    // SAFETY: NUL-terminated strings that outlive the call, the value's length in bytes with its NUL.
    unsafe {
        RegSetKeyValueW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr()), name, REG_SZ.0, Some(data), (value.len() * 2) as u32)
            .ok()
    }
}

fn registered() -> Option<String> {
    let key = wide(&format!(r"{}\InprocServer32", class()));
    let mut buffer = [0_u16; 1024];
    let mut bytes = (buffer.len() * 2) as u32;
    // SAFETY: the buffer and its length in bytes.
    let read = unsafe {
        let into = Some(buffer.as_mut_ptr().cast());
        let key = PCWSTR(key.as_ptr());
        RegGetValueW(HKEY_LOCAL_MACHINE, key, PCWSTR::null(), RRF_RT_REG_SZ, None, into, Some(&mut bytes))
    };
    let text = buffer.get(..bytes as usize / 2).filter(|_| read == ERROR_SUCCESS)?;
    Some(String::from_utf16_lossy(text).trim_end_matches('\0').to_owned())
}

// The file programs are to load. On Windows on ARM that is one that only passes on to the DLL of the program's kind
// (win/tools/arm64x.py), and this is one of those beside it.
fn server(own: &Path) -> PathBuf {
    let kind = |name: &str| Some(format!("{}.dll", name.strip_suffix("_arm64").or(name.strip_suffix("_x64"))?));
    let passes_on = own.file_stem().and_then(|n| n.to_str()).and_then(kind).map(|name| own.with_file_name(name));
    passes_on.filter(|p| p.exists()).unwrap_or_else(|| own.to_owned())
}

fn register() -> Result<()> {
    let own = module::path()?;
    let (path, dll) = (own.to_str().ok_or(E_FAIL)?, server(&own));
    let server = format!(r"{}\InprocServer32", class());
    set(&class(), None, NAME)?;
    set(&server, None, dll.to_str().ok_or(E_FAIL)?)?;
    set(&server, Some("ThreadingModel"), "Apartment")?;
    let (name, icon): (Vec<u16>, Vec<u16>) = (NAME.encode_utf16().collect(), path.encode_utf16().collect());
    // SAFETY: regsvr32 has COM ready.
    unsafe {
        let profiles: ITfInputProcessorProfileMgr =
            CoCreateInstance(&CLSID_TF_InputProcessorProfiles, None, CLSCTX_INPROC_SERVER)?;
        profiles.RegisterProfile(&SERVICE, CHINESE, &PROFILE, &name, &icon, 0, HKL::default(), 0, true, 0)?;
        let categories: ITfCategoryMgr = CoCreateInstance(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)?;
        CATEGORIES.iter().try_for_each(|c| categories.RegisterCategory(&SERVICE, c, &SERVICE))
    }
}

// Left alone where a newer build has registered: a build is put in before the last is taken out, so that the input method
// is never gone in between.
fn unregister() -> Result<()> {
    let own = server(&module::path()?);
    if registered().is_some_and(|r| !r.eq_ignore_ascii_case(&own.to_string_lossy())) {
        return Ok(());
    }
    // SAFETY: as in `register`. What is gone already is no failure.
    unsafe {
        if let Ok(categories) = CoCreateInstance::<_, ITfCategoryMgr>(&CLSID_TF_CategoryMgr, None, CLSCTX_INPROC_SERVER)
        {
            for c in &CATEGORIES {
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
        let key = wide(&class());
        match RegDeleteTreeW(HKEY_LOCAL_MACHINE, PCWSTR(key.as_ptr())) {
            ERROR_FILE_NOT_FOUND => Ok(()),
            deleted => deleted.ok(),
        }
    }
}

#[unsafe(no_mangle)]
extern "system" fn DllRegisterServer() -> HRESULT {
    guard(register).into()
}

#[unsafe(no_mangle)]
extern "system" fn DllUnregisterServer() -> HRESULT {
    guard(unregister).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_registered_is_the_file_that_passes_on_where_there_is_one() {
        let folder = std::env::temp_dir().join(format!("youmo-tip-server-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let at = |name: &str| folder.join(name);
        assert_eq!(server(&at("youmo_tip_arm64.dll")), at("youmo_tip_arm64.dll"));
        std::fs::write(at("youmo_tip.dll"), "").unwrap();
        for (own, registered) in [
            ("youmo_tip.dll", "youmo_tip.dll"),
            ("youmo_tip_arm64.dll", "youmo_tip.dll"),
            ("youmo_tip_x64.dll", "youmo_tip.dll"),
            ("youmo_tip_x86.dll", "youmo_tip_x86.dll"),
        ] {
            assert_eq!(server(&at(own)), at(registered), "{own}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
