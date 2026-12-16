//! Which programs the user is in.

use std::collections::HashSet;
use std::os::windows::io::AsRawHandle;
use windows::Wdk::System::Threading::{NtQueryInformationProcess, PROCESSINFOCLASS};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM};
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
