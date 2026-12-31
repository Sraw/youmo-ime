//! Which programs the user is in.

use std::collections::HashSet;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::BOOL;
use youmo_win_common::who;

// Not in the SDK's list: the process a console program's window is shown by.
const CONSOLE_HOST: PROCESSINFOCLASS = PROCESSINFOCLASS(49);

/// The process of the window in front, and those of the windows in it: a store app's own is inside the system's, and a
/// page shown in another program is its browser's. A console's window is told as the program's in it, but it is its host
/// that takes the keys. None where no window is in front, as between two.
pub fn processes() -> HashSet<u32> {
    let mut found = HashSet::new();
    // SAFETY: plain calls; `found` outlives the enumeration, which is over on return.
    unsafe {
        let front = GetForegroundWindow();
        if !front.is_invalid() {
            let shown = process(front);
            found.insert(shown);
            found.extend(console_host(shown));
            let _ = EnumChildWindows(Some(front), Some(each), LPARAM(&raw mut found as isize));
        }
    }
    found
}

fn process(window: HWND) -> u32 {
    let mut id = 0;
    // SAFETY: an out parameter; a window that went leaves it 0.
    unsafe { GetWindowThreadProcessId(window, Some(&mut id)) };
    id
}

fn console_host(id: u32) -> Option<u32> {
    let process = who::process(id).ok()?;
    let mut host = 0_usize;
    // SAFETY: an out parameter of the size this class has.
    let told = unsafe {
        let into = (&raw mut host).cast();
        let size = size_of::<usize>() as u32;
        NtQueryInformationProcess(HANDLE(process.as_raw_handle()), CONSOLE_HOST, into, size, std::ptr::null_mut())
    };
    // the two lowest bits are flags
    (told.is_ok() && host & !3 != 0).then_some((host & !3) as u32)
}

unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
    // SAFETY: the set `processes` gave.
    unsafe { &mut *(found.0 as *mut HashSet<u32>) }.insert(process(window));
    true.into()
}

/// Whether a program of that name runs for whom this one does.
pub fn runs(name: &str) -> bool {
    let session = |id: u32| {
        let mut session = u32::MAX;
        // SAFETY: an out parameter.
        unsafe { ProcessIdToSessionId(id, &mut session) }.map(|()| session)
    };
    let mut one = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: the list is this function's own, closed as it ends, and each entry tells its size.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let _closes = OwnedHandle::from_raw_handle(list.0);
        let mut more = Process32FirstW(list, &mut one);
        while more.is_ok() {
            let end = one.szExeFile.iter().position(|c| *c == 0).unwrap_or(one.szExeFile.len());
            if String::from_utf16_lossy(&one.szExeFile[..end]).eq_ignore_ascii_case(name)
                && session(one.th32ProcessID).ok() == session(std::process::id()).ok()
            {
                return true;
            }
            more = Process32NextW(list, &mut one);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_runs_is_found_by_its_name_and_no_other_is() {
        let own = std::env::current_exe().unwrap();
        let name = own.file_name().unwrap().to_str().unwrap();
        assert!(runs(&name.to_uppercase()));
        assert!(!runs(&format!("no{name}")));
    }
}
