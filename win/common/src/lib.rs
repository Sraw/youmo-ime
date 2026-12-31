//! What the text service and the engine process share on Windows.

#[cfg(windows)]
pub mod diag;
#[cfg(windows)]
pub mod engine;
#[cfg(windows)]
pub mod held;
#[cfg(windows)]
pub mod held_keys;
#[cfg(windows)]
pub mod installed;
#[cfg(windows)]
pub mod label;
#[cfg(windows)]
pub mod pipe;
#[cfg(windows)]
pub mod place;
#[cfg(windows)]
pub mod program;
#[cfg(windows)]
pub mod registry;
pub mod rights;
#[cfg(windows)]
pub mod task;
#[cfg(windows)]
pub mod tip;
#[cfg(windows)]
pub mod who;

#[cfg(windows)]
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
#[cfg(windows)]
use windows::Win32::Security::PSECURITY_DESCRIPTOR;
#[cfg(windows)]
use windows::core::{PCWSTR, Result};

/// For telling a late key, the same clock in every process: milliseconds since the machine started.
#[cfg(windows)]
pub fn now_ms() -> u64 {
    // SAFETY: no arguments.
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

/// Crash reports of this process are to have no heap in them, where the user's words are.
#[cfg(windows)]
pub fn report_no_heap() {
    use windows::Win32::System::ErrorReporting::{WER_FAULT_REPORTING_FLAG_NOHEAP, WerSetFlags};
    // SAFETY: a flag.
    let _ = unsafe { WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP) };
}

/// A security descriptor, the caller's to `LocalFree` where it is not kept for the life of the process.
#[cfg(windows)]
pub fn descriptor(sddl: &str) -> Result<PSECURITY_DESCRIPTOR> {
    let sddl = wide(sddl);
    let mut out = PSECURITY_DESCRIPTOR::default();
    // SAFETY: a NUL-terminated string and an out parameter.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(PCWSTR(sddl.as_ptr()), SDDL_REVISION_1, &mut out, None)?
    };
    Ok(out)
}

#[cfg(windows)]
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

/// A folder of the user's where the system keeps it (`FOLDERID_*`), not where an environment variable says.
#[cfg(windows)]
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
