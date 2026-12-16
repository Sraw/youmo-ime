//! What the text service and the engine process share on Windows.
#![cfg(windows)]

pub mod pipe;
pub mod who;

/// For telling a late key, the same clock in every process: milliseconds since the machine started.
pub fn now_ms() -> u64 {
    // SAFETY: no arguments.
    unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
}

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
