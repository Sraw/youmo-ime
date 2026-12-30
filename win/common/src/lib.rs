//! What the text service and the engine process share on Windows.
#![cfg(windows)]

pub mod diag;
pub mod engine;
pub mod held_keys;
pub mod installed;
pub mod label;
pub mod pipe;
pub mod place;
pub mod program;
pub mod registry;
pub mod task;
pub mod tip;
pub mod who;

use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::PSECURITY_DESCRIPTOR;
use windows::core::{PCWSTR, Result};

/// For telling a late key, the same clock in every process: milliseconds since the machine started.
pub fn now_ms() -> u64 {
    // SAFETY: no arguments.
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

/// Crash reports of this process are to have no heap in them, where the user's words are.
pub fn report_no_heap() {
    use windows::Win32::System::ErrorReporting::{WER_FAULT_REPORTING_FLAG_NOHEAP, WerSetFlags};
    // SAFETY: a flag.
    let _ = unsafe { WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP) };
}

/// A security descriptor kept for the life of the process.
pub fn descriptor(sddl: &str) -> Result<PSECURITY_DESCRIPTOR> {
    let sddl = wide(sddl);
    let mut out = PSECURITY_DESCRIPTOR::default();
    // SAFETY: a NUL-terminated string and an out parameter.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(sddl.as_ptr()), SDDL_REVISION_1, &mut out, None)?
    };
    Ok(out)
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// A folder of the user's where the system keeps it (`FOLDERID_*`), not where an environment variable says.
pub fn known(id: &windows::core::GUID) -> Option<std::path::PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{KF_FLAG_DEFAULT, SHGetKnownFolderPath};
    // SAFETY: the string is ours to free once copied.
    unsafe {
        let path = SHGetKnownFolderPath(id, KF_FLAG_DEFAULT, None).ok()?;
        let out = path.to_string();
        CoTaskMemFree(Some(path.0.cast()));
        out.ok().map(Into::into)
    }
}
