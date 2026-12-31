//! What the mouse does in this program's window while the voice key is held, which makes the key a combination's: TSF
//! tells of neither a click nor the wheel.

use std::cell::Cell;
use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, HC_ACTION, HHOOK, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_MBUTTONDOWN, WM_MOUSEHWHEEL, WM_MOUSEWHEEL, WM_NCLBUTTONDOWN, WM_NCMBUTTONDOWN,
    WM_NCRBUTTONDOWN, WM_NCXBUTTONDOWN, WM_RBUTTONDOWN, WM_XBUTTONDOWN,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Did {
    pub clicked: bool,
    pub wheeled: bool,
}

thread_local! {
    static DID: Cell<Did> = const { Cell::new(Did { clicked: false, wheeled: false }) };
}

/// Sees the thread's mouse messages until it is dropped, which is before this DLL goes.
pub struct Mouse(HHOOK);

impl Mouse {
    pub fn watch() -> Option<Mouse> {
        DID.take();
        // SAFETY: the procedure is this DLL's, for this thread alone, and let go in Drop.
        unsafe { SetWindowsHookExW(WH_MOUSE, Some(sees), None, GetCurrentThreadId()) }.ok().map(Mouse)
    }

    /// Since this was last asked.
    pub fn did(&self) -> Did {
        DID.take()
    }
}

impl Drop for Mouse {
    fn drop(&mut self) {
        // SAFETY: what `watch` made.
        let _ = unsafe { UnhookWindowsHookEx(self.0) };
    }
}

unsafe extern "system" fn sees(code: i32, message: WPARAM, l: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        saw(message.0 as u32);
    }
    // SAFETY: what the system gave.
    unsafe { CallNextHookEx(None, code, message, l) }
}

pub fn saw(message: u32) {
    let did = DID.get();
    match message {
        WM_LBUTTONDOWN | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN | WM_MBUTTONDOWN | WM_XBUTTONDOWN | WM_NCLBUTTONDOWN
        | WM_NCRBUTTONDOWN | WM_NCMBUTTONDOWN | WM_NCXBUTTONDOWN => DID.set(Did { clicked: true, ..did }),
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => DID.set(Did { wheeled: true, ..did }),
        _ => {}
    }
}
