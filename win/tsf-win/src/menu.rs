//! The menu of the 中 by the clock.

use crate::window::Pixels;
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DestroyMenu, DestroyWindow, GetForegroundWindow, HMENU, InsertMenuItemW,
    MENUITEMINFOW, MFS_CHECKED, MFT_RADIOCHECK, MFT_SEPARATOR, MFT_STRING, MIIM_FTYPE, MIIM_ID, MIIM_STATE,
    MIIM_STRING, MSG, PM_NOREMOVE, PeekMessageW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TPM_VERTICAL, TPMPARAMS, TrackPopupMenuEx, WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PWSTR, Result, w};
use youmo_win_common::wide;
use youmo_wire::message::MenuLine;

/// Shown at `at` beside `area` until the user has chosen or clicked elsewhere; `act` gets the line chosen, with the
/// program still in front: after it, with no `owner`, Windows may put another there.
pub fn choose(
    owner: Option<HWND>,
    at: POINT,
    area: Option<RECT>,
    lines: &[MenuLine],
    act: impl FnOnce(usize),
) -> Result<()> {
    let _pixels = Pixels::screen();
    // SAFETY: the menu and its window are made and ended here; each text outlives the call it is given to.
    unsafe {
        let menu = CreatePopupMenu()?;
        let shown = fill(menu, lines).and_then(|()| {
            // of our own, so the program's window hears nothing of the menu
            let style = WS_EX_TOOLWINDOW;
            let window = CreateWindowExW(style, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, owner, None, None, None)?;
            // else a click elsewhere would not shut it
            let _ = SetForegroundWindow(window);
            let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_VERTICAL;
            let beside = TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, rcExclude: area.unwrap_or_default() };
            let beside = area.map(|_| std::ptr::from_ref(&beside));
            let chosen = TrackPopupMenuEx(menu, how.0, at.x, at.y, window, beside).0;
            // a click on another window has put that in front already
            if let Some(owner) = owner.filter(|_| chosen > 0 || GetForegroundWindow() == window) {
                let _ = SetForegroundWindow(owner);
            }
            // the thread hears that it is in front no more, or the end of its active window would put its next in front
            let _ = PeekMessageW(&mut MSG::default(), Some(window), 0, 0, PM_NOREMOVE);
            if let Ok(line) = usize::try_from(chosen - 1) {
                act(line);
            }
            let _ = DestroyWindow(window);
            Ok(())
        });
        let _ = DestroyMenu(menu);
        shown
    }
}

// SAFETY: a menu of the caller's.
unsafe fn fill(menu: HMENU, lines: &[MenuLine]) -> Result<()> {
    for (i, line) in lines.iter().enumerate() {
        let mut text = wide(&line.label.replace('&', "&&"));
        let mut item = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as u32,
            fMask: MIIM_FTYPE | MIIM_ID | MIIM_STATE | MIIM_STRING,
            fType: if line.one_of { MFT_STRING | MFT_RADIOCHECK } else { MFT_STRING },
            wID: i as u32 + 1,
            dwTypeData: PWSTR(text.as_mut_ptr()),
            ..Default::default()
        };
        if line.checked {
            item.fState = MFS_CHECKED;
        }
        if line.id.is_empty() {
            (item.fMask, item.fType) = (MIIM_FTYPE, MFT_SEPARATOR);
        }
        // SAFETY: the structure carries its size, and its text ends with a NUL.
        unsafe { InsertMenuItemW(menu, i as u32, true, &item)? };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::service::tests::ONE_AT_A_TIME;
    use std::io::Write;
    use std::sync::PoisonError;
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows::Win32::UI::Input::KeyboardAndMouse::{KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, keybd_event};
    use windows::Win32::UI::WindowsAndMessaging::{
        EndMenu, GetMenuItemCount, GetMenuState, GetMenuStringW, GetWindowThreadProcessId, KillTimer, MF_BYPOSITION,
        SetTimer, WS_VISIBLE,
    };

    #[test]
    fn a_line_has_its_text_and_its_tick() {
        let line =
            |id: &str, label: &str, checked, one_of| MenuLine { id: id.into(), label: label.into(), checked, one_of };
        let lines = [line("pinyin", "拼音", true, true), MenuLine::default(), line("a", "A&B", false, false)];
        // SAFETY: a menu made and ended here; a buffer with its length.
        unsafe {
            let menu = CreatePopupMenu().unwrap();
            fill(menu, &lines).unwrap();
            assert_eq!(GetMenuItemCount(Some(menu)), 3);
            let state = |i| GetMenuState(menu, i, MF_BYPOSITION);
            assert_eq!(state(0) & MFS_CHECKED.0, MFS_CHECKED.0);
            assert_eq!(state(1) & MFT_SEPARATOR.0, MFT_SEPARATOR.0);
            assert_eq!(state(2) & MFS_CHECKED.0, 0);
            let mut text = [0; 16];
            let length = GetMenuStringW(menu, 2, Some(&mut text), MF_BYPOSITION) as usize;
            assert_eq!(String::from_utf16_lossy(&text[..length]), "A&&B");
            DestroyMenu(menu).unwrap();
        }
    }

    // Only where the workflow says that the machine's own windows may keep the front; elsewhere the test fails.
    fn passes_over() -> bool {
        let mut front = 0;
        // SAFETY: an out parameter.
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut front)) };
        let over = front != std::process::id() && std::env::var("YOUMO_NO_FRONT").is_ok_and(|v| v == "1");
        if over {
            // past what the harness keeps of a test that passes
            let _ = writeln!(
                std::io::stderr(),
                "PASSED OVER, not tested: the front is not to be had (process {front} has it; 0: none)"
            );
        }
        over
    }

    static ELSEWHERE: AtomicIsize = AtomicIsize::new(0);

    // what a click elsewhere does, while the menu is up
    unsafe extern "system" fn away(_: HWND, _: u32, timer: usize, _: u32) {
        // SAFETY: the timer's own number; a window of the test's.
        unsafe {
            let _ = KillTimer(None, timer);
            let other = HWND(ELSEWHERE.load(Ordering::Relaxed) as _);
            if !other.is_invalid() {
                let _ = SetForegroundWindow(other);
            }
            let _ = EndMenu();
        }
    }

    #[test]
    fn the_window_clicked_while_the_menu_is_up_stays_in_front() {
        // no other test moves the front meanwhile
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let line = MenuLine { id: "a".into(), label: "A".into(), ..MenuLine::default() };
        // SAFETY: windows and timers of this thread's own.
        unsafe {
            let make = |x| {
                let style = WS_POPUP | WS_VISIBLE;
                CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), style, x, 0, 50, 50, None, None, None, None)
                    .unwrap()
            };
            let (own, other) = (make(0), make(100));
            keybd_event(0, 0, KEYBD_EVENT_FLAGS(0), 0);
            let _ = SetForegroundWindow(own);
            if passes_over() {
                DestroyWindow(own).unwrap();
                DestroyWindow(other).unwrap();
                return;
            }
            let ask = |to: HWND| {
                // Windows gives the front to whoever had the last key
                keybd_event(0, 0, KEYBD_EVENT_FLAGS(0), 0);
                let _ = SetForegroundWindow(own);
                assert_eq!(GetForegroundWindow(), own, "the test must be in front itself");
                ELSEWHERE.store(to.0 as isize, Ordering::Relaxed);
                SetTimer(None, 0, 200, Some(away));
                let none = |_| panic!("no line was chosen");
                choose(Some(own), POINT { x: 300, y: 300 }, None, std::slice::from_ref(&line), none).unwrap();
                GetForegroundWindow()
            };
            assert_eq!(ask(other), other);
            assert_eq!(ask(HWND::default()), own);
            DestroyWindow(own).unwrap();
            DestroyWindow(other).unwrap();
        }
    }

    // the arrow down, and Enter
    unsafe extern "system" fn first(_: HWND, _: u32, timer: usize, _: u32) {
        // SAFETY: the timer's own number; keys for the menu that is up.
        unsafe {
            let _ = KillTimer(None, timer);
            for key in [0x28, 0x0d] {
                keybd_event(key, 0, KEYBD_EVENT_FLAGS(0), 0);
                keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
            }
        }
    }

    // else the engine hears it from a program behind
    #[test]
    fn a_line_is_acted_on_with_the_program_in_front_though_it_has_no_window_to_go_back_to() {
        // no other test moves the front meanwhile
        let _one = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let line = MenuLine { id: "a".into(), label: "A".into(), ..MenuLine::default() };
        // SAFETY: a window and a timer of this thread's own; an out parameter.
        unsafe {
            let hidden =
                CreateWindowExW(WS_EX_TOOLWINDOW, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, None, None)
                    .unwrap();
            keybd_event(0, 0, KEYBD_EVENT_FLAGS(0), 0);
            let _ = SetForegroundWindow(hidden);
            if passes_over() {
                DestroyWindow(hidden).unwrap();
                return;
            }
            SetTimer(None, 0, 300, Some(first));
            // the keys go to whoever is in front: with another there the menu would wait for good
            let end = SetTimer(None, 0, 5000, Some(away));
            let (mut chosen, mut front) = (None, 0);
            let act = |line| {
                chosen = Some(line);
                GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut front));
            };
            choose(None, POINT { x: 300, y: 300 }, None, &[line], act).unwrap();
            let _ = KillTimer(None, end);
            assert_eq!((chosen, front), (Some(0), std::process::id()));
            DestroyWindow(hidden).unwrap();
        }
    }
}
