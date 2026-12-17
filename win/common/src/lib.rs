//! What the text service and the engine process share on Windows.
#![cfg(windows)]

pub mod engine;
pub mod pipe;
pub mod place;
pub mod who;

use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::PSECURITY_DESCRIPTOR;
use windows::core::{PCWSTR, Result};

/// For telling a late key, the same clock in every process: milliseconds since the machine started.
pub fn now_ms() -> u64 {
    // SAFETY: no arguments.
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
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
