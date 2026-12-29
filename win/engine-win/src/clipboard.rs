//! A text on Windows' clipboard, without the engine's thread held up: the clipboard is any program's to hold.

use std::sync::mpsc::sync_channel;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL, HWND};
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData};
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, HWND_MESSAGE, WINDOW_EX_STYLE, WINDOW_STYLE,
};
use windows::core::{Error, Result, w};
use youmo_win_common::wide;

// for the program that holds the clipboard to let it go; a key typed meanwhile waits as long
const WAITS: Duration = Duration::from_millis(60);
const AGAIN: Duration = Duration::from_millis(5);

/// False where it was not put there in time.
pub fn put(text: &str) -> bool {
    let text = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
    let until = Instant::now() + WAITS;
    let (done, is_done) = sync_channel(1);
    // emptying the clipboard waits for the program that filled it
    let put = std::thread::Builder::new().spawn(move || done.send(put_by(&text, until).is_ok()));
    put.is_ok() && is_done.recv_timeout(WAITS + AGAIN).unwrap_or(false)
}

fn put_by(text: &[u16], until: Instant) -> Result<()> {
    // SAFETY: a window of a class of the system's, of this thread and destroyed on it.
    unsafe {
        // the clipboard takes nothing from an owner that is no window
        let owner = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            None,
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            None,
            None,
        )?;
        let done = open(owner, until).and_then(|()| {
            let done = fill(text);
            let _ = CloseClipboard();
            done
        });
        let _ = DestroyWindow(owner);
        done
    }
}

fn open(owner: HWND, until: Instant) -> Result<()> {
    loop {
        // SAFETY: this thread's own window.
        match unsafe { OpenClipboard(Some(owner)) } {
            Err(_) if Instant::now() + AGAIN < until => std::thread::sleep(AGAIN),
            done => return done,
        }
    }
}

// into the clipboard, open
fn fill(text: &[u16]) -> Result<()> {
    // SAFETY: the memory is as large as the text, and the system's once it has taken it.
    unsafe {
        let memory: HGLOBAL = GlobalAlloc(GMEM_MOVEABLE, size_of_val(text))?;
        let put = || {
            let to = GlobalLock(memory);
            if to.is_null() {
                return Err(Error::from_thread());
            }
            to.cast::<u16>().copy_from_nonoverlapping(text.as_ptr(), text.len());
            let _ = GlobalUnlock(memory);
            EmptyClipboard()?;
            SetClipboardData(CF_UNICODETEXT.0.into(), Some(HANDLE(memory.0)))
        };
        put().map(drop).inspect_err(|_| drop(GlobalFree(Some(memory))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::DataExchange::GetClipboardData;

    fn there() -> String {
        // SAFETY: the clipboard is open while its text is read.
        unsafe {
            open(HWND::default(), Instant::now() + Duration::from_secs(2)).unwrap();
            let memory = HGLOBAL(GetClipboardData(CF_UNICODETEXT.0.into()).unwrap().0);
            let text = windows::core::PCWSTR(GlobalLock(memory).cast()).to_string().unwrap();
            let _ = GlobalUnlock(memory);
            CloseClipboard().unwrap();
            text
        }
    }

    #[test]
    fn a_text_is_copied_and_one_that_cannot_be_is_told_of_at_once() {
        assert!(put("候选「你好」\n第 2 行 😀\r\n完"));
        assert_eq!(there(), "候选「你好」\r\n第 2 行 😀\r\n完");
        // SAFETY: closed below, by the thread that has it open.
        unsafe { OpenClipboard(None).unwrap() };
        let begun = Instant::now();
        assert!(!put("别的"));
        assert!(begun.elapsed() < Duration::from_millis(500), "{:?}", begun.elapsed());
        // SAFETY: as above.
        unsafe { CloseClipboard().unwrap() };
        assert_eq!(there(), "候选「你好」\r\n第 2 行 😀\r\n完");
    }
}
