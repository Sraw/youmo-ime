//! Which programs the user is in.

use std::collections::HashSet;
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{EnumChildWindows, GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::BOOL;

/// The process of the window in front, and those of the windows in it: a store app's own is inside the system's, and a
/// page shown in another program is its browser's. None where no window is in front, as between two.
pub fn processes() -> HashSet<u32> {
    let mut found = HashSet::new();
    // SAFETY: plain calls; `found` outlives the enumeration, which is over on return.
    unsafe {
        let front = GetForegroundWindow();
        if !front.is_invalid() {
            found.insert(process(front));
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

unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
    // SAFETY: the set `processes` gave.
    unsafe { &mut *(found.0 as *mut HashSet<u32>) }.insert(process(window));
    true.into()
}
