//! Files the user picks in Windows' own dialogs: their paths go to the engine from here, and the page never names one.

use serde_json::{Value as Json, json};
use std::io::ErrorKind;
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND, WIN32_ERROR};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog, IFileDialog,
    SIGDN_FILESYSPATH,
};
use windows::core::{Error, HSTRING, PCWSTR, Result};
use youmo_settings::kinds::{self, Kind};

/// The request with the file picked for it; `{"cancelled": true}` where none was, None for an unknown one. `date`: for
/// the name a new file is offered.
pub fn pick(
    owner: HWND,
    ask: &str,
    title: &str,
    date: &str,
) -> Option<std::result::Result<Json, Json>> {
    let kind = kinds::of(ask)?;
    Some(match show(owner, kind, title, date) {
        Ok(Some(path)) => Ok(json!({"do": kind.ask, "path": path})),
        Ok(None) => Err(json!({"cancelled": true})),
        Err(e) => Err(failed(&e)),
    })
}

// as the engine says its own, for the page to say the common ones in the user's language
fn failed(e: &Error) -> Json {
    let kind = WIN32_ERROR::from_error(e).map_or(ErrorKind::Other, |code| {
        std::io::Error::from_raw_os_error(code.0 as i32).kind()
    });
    json!({"error": "io", "why": e.to_string(), "kind": format!("{kind:?}")})
}

fn show(owner: HWND, kind: &Kind, title: &str, date: &str) -> Result<Option<String>> {
    // SAFETY: COM is this thread's own, and every object of it is gone before it ends.
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE).ok()?;
        let shown = dialog(owner, kind, title, date);
        CoUninitialize();
        shown
    }
}

// SAFETY: for the caller: COM is initialized.
unsafe fn dialog(owner: HWND, kind: &Kind, title: &str, date: &str) -> Result<Option<String>> {
    let shown: Vec<String> = kind.endings.iter().map(|e| format!("*.{e}")).collect();
    let shown = if shown.is_empty() {
        "*.*".to_owned()
    } else {
        shown.join(";")
    };
    let (title, endings) = (HSTRING::from(title), HSTRING::from(shown));
    // SAFETY: plain COM calls; the strings outlive those they are given to, the path's own is freed once read.
    unsafe {
        let class = if kind.saves {
            &FileSaveDialog
        } else {
            &FileOpenDialog
        };
        let dialog: IFileDialog = CoCreateInstance(class, None, CLSCTX_INPROC_SERVER)?;
        dialog.SetOptions(dialog.GetOptions()? | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST)?;
        dialog.SetTitle(&title)?;
        let filter = COMDLG_FILTERSPEC {
            pszName: PCWSTR(endings.as_ptr()),
            pszSpec: PCWSTR(endings.as_ptr()),
        };
        dialog.SetFileTypes(&[filter])?;
        if kind.saves {
            dialog.SetFileName(&HSTRING::from(kind.name.replace('%', date)))?;
            if let Some(ending) = kind.endings.first() {
                dialog.SetDefaultExtension(&HSTRING::from(*ending))?;
            }
        }
        if let Err(e) = dialog.Show(Some(owner)) {
            return if e.code() == ERROR_CANCELLED.to_hresult() {
                Ok(None)
            } else {
                Err(e)
            };
        }
        let path = dialog.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
        let out = path.to_string();
        CoTaskMemFree(Some(path.as_ptr().cast()));
        Ok(Some(out?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL, ERROR_FILE_NOT_FOUND};

    #[test]
    fn a_dialog_that_fails_says_why_as_the_engine_does() {
        let kind = |e: Error| failed(&e)["kind"].as_str().unwrap().to_owned();
        assert_eq!(kind(E_ACCESSDENIED.into()), "PermissionDenied");
        assert_eq!(kind(ERROR_FILE_NOT_FOUND.into()), "NotFound");
        assert_eq!(kind(E_FAIL.into()), "Other");
    }
}
