//! One settings window a session: a second start only tells the first which page was asked for.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{CreateEventW, CreateMutexW, INFINITE, SetEvent, WaitForMultipleObjects};
use windows::Win32::UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow};
use windows::core::{HSTRING, Result, w};

/// Those that can be asked for from outside, the first where none is.
pub const PAGES: [&str; 2] = ["home", "quick"];

/// Held by the first for as long as it runs.
pub struct Alone {
    _mutex: OwnedHandle,
    pages: Vec<OwnedHandle>,
}

// one for each page, set by a program started for it
fn events() -> Result<Vec<OwnedHandle>> {
    let event = |page| {
        let name = HSTRING::from(format!(r"Local\Youmo.Settings.{page}"));
        // SAFETY: the name outlives the call; the handle is owned from here.
        unsafe { Ok(OwnedHandle::from_raw_handle(CreateEventW(None, false, false, &name)?.0)) }
    };
    PAGES.into_iter().map(event).collect()
}

/// None: another has the window, and was told of `page`.
pub fn begin(page: &str) -> Option<Alone> {
    let pages = events().ok()?;
    // SAFETY: a name of ours; the handle is owned from here, and the error read before any other call.
    let (mutex, there) = unsafe {
        let mutex = CreateMutexW(None, false, w!(r"Local\Youmo.Settings")).ok()?;
        let there = GetLastError() == ERROR_ALREADY_EXISTS;
        (OwnedHandle::from_raw_handle(mutex.0), there)
    };
    if !there {
        return Some(Alone { _mutex: mutex, pages });
    }
    let asked = PAGES.iter().position(|p| *p == page).and_then(|i| pages.get(i))?;
    // SAFETY: our own handle. This one was started by the user and may come to the front, so it lets the other.
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let _ = SetEvent(HANDLE(asked.as_raw_handle()));
    }
    None
}

impl Alone {
    /// Calls `show` with each page asked for, for as long as the program lives.
    pub fn listen(self, show: impl Fn(&'static str) + Send + 'static) {
        std::thread::spawn(move || {
            // both of them: a closure takes only what it names, and the mutex would be let go here
            let Alone { _mutex, pages } = self;
            let handles: Vec<HANDLE> = pages.iter().map(|e| HANDLE(e.as_raw_handle())).collect();
            loop {
                // SAFETY: handles this thread owns.
                let set = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
                match PAGES.get(set.0.wrapping_sub(WAIT_OBJECT_0.0) as usize) {
                    Some(page) => show(page),
                    None => return,
                }
            }
        });
    }
}
