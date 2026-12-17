//! The menu of the 中 by the clock.

use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    CreatePopupMenu, CreateWindowExW, DestroyMenu, DestroyWindow, HMENU, InsertMenuItemW, MENUITEMINFOW, MFS_CHECKED,
    MFT_RADIOCHECK, MFT_SEPARATOR, MFT_STRING, MIIM_FTYPE, MIIM_ID, MIIM_STATE, MIIM_STRING, SetForegroundWindow,
    TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_VERTICAL, TPMPARAMS, TrackPopupMenuEx,
    WS_EX_TOOLWINDOW, WS_POPUP,
};
use windows::core::{PWSTR, Result, w};
use youmo_win_common::wide;
use youmo_wire::message::MenuLine;

/// Shown at `at` beside `area`; the line chosen. It stays until the user has chosen or clicked elsewhere.
pub fn choose(owner: Option<HWND>, at: POINT, area: Option<RECT>, lines: &[MenuLine]) -> Result<Option<usize>> {
    // SAFETY: the menu and its window are made and ended here; each text outlives the call it is given to.
    unsafe {
        let menu = CreatePopupMenu()?;
        let chosen = fill(menu, lines).and_then(|()| {
            // of our own, so the program's window hears nothing of the menu
            let style = WS_EX_TOOLWINDOW;
            let window = CreateWindowExW(style, w!("STATIC"), w!(""), WS_POPUP, 0, 0, 0, 0, owner, None, None, None)?;
            // else a click elsewhere would not shut it
            let _ = SetForegroundWindow(window);
            let how = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_VERTICAL;
            let beside = TPMPARAMS { cbSize: size_of::<TPMPARAMS>() as u32, rcExclude: area.unwrap_or_default() };
            let beside = area.map(|_| std::ptr::from_ref(&beside));
            let chosen = TrackPopupMenuEx(menu, how.0, at.x, at.y, window, beside).0;
            if let Some(owner) = owner {
                let _ = SetForegroundWindow(owner);
            }
            let _ = DestroyWindow(window);
            Ok(usize::try_from(chosen - 1).ok())
        });
        let _ = DestroyMenu(menu);
        chosen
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
    use windows::Win32::UI::WindowsAndMessaging::{GetMenuItemCount, GetMenuState, GetMenuStringW, MF_BYPOSITION};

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
}
