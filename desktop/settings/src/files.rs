//! Files the user picks in Windows' own dialogs: their paths go to the engine from here, and the page never names one.

use serde_json::{Value as Json, json};
use windows::Win32::Foundation::{ERROR_CANCELLED, HWND};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoCreateInstance,
    CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
use windows::Win32::UI::Shell::{
    FOS_FORCEFILESYSTEM, FOS_PATHMUSTEXIST, FileOpenDialog, FileSaveDialog, IFileDialog,
    SIGDN_FILESYSPATH,
};
use windows::core::{HSTRING, PCWSTR, Result};

/// What the page can have a file picked for: the request it goes in, and the endings shown.
struct Kind {
    ask: &'static str,
    saves: bool,
    name: &'static str,
    endings: &'static str,
}

const KINDS: [Kind; 14] = [
    Kind {
        ask: "pack.file",
        saves: false,
        name: "",
        endings: "*.youmopack",
    },
    Kind {
        ask: "words.file",
        saves: false,
        name: "",
        endings: "*.*",
    },
    Kind {
        ask: "theme.file",
        saves: false,
        name: "",
        endings: "*.theme;*.zip",
    },
    Kind {
        ask: "backup.file",
        saves: false,
        name: "",
        endings: "*.youmobackup;*.zip",
    },
    Kind {
        ask: "backup.export",
        saves: true,
        name: "youmo-%.youmobackup",
        endings: "*.youmobackup",
    },
    Kind {
        ask: "common.file",
        saves: false,
        name: "",
        endings: "*.*",
    },
    Kind {
        ask: "bases.file",
        saves: false,
        name: "",
        endings: "*.*",
    },
    Kind {
        ask: "aux.file",
        saves: false,
        name: "",
        endings: "*.*",
    },
    Kind {
        ask: "common.export",
        saves: true,
        name: "youmo-common-words-%.txt",
        endings: "*.txt",
    },
    Kind {
        ask: "phrases.file",
        saves: false,
        name: "",
        endings: "*.*",
    },
    Kind {
        ask: "phrases.export",
        saves: true,
        name: "youmo-phrases-%.txt",
        endings: "*.txt",
    },
    Kind {
        ask: "quick.file",
        saves: false,
        name: "",
        endings: "*.*",
    },
    Kind {
        ask: "quick.export",
        saves: true,
        name: "QuickPhrase.mb",
        endings: "*.mb",
    },
    Kind {
        ask: "words.export",
        saves: true,
        name: "youmo-words-%.zip",
        endings: "*.zip",
    },
];

/// Whether `ask` names a file, which only [pick] may.
pub fn names_one(ask: &Json) -> bool {
    KINDS.iter().any(|k| ask["do"] == k.ask) || ask.get("path").is_some()
}

/// The request with the file picked for it; `{"cancelled": true}` where none was, None for an unknown one. `date`: for
/// the name a new file is offered.
pub fn pick(
    owner: HWND,
    ask: &str,
    title: &str,
    date: &str,
) -> Option<std::result::Result<Json, Json>> {
    let kind = KINDS.iter().find(|k| k.ask == ask)?;
    Some(match show(owner, kind, title, date) {
        Ok(Some(path)) => Ok(json!({"do": kind.ask, "path": path})),
        Ok(None) => Err(json!({"cancelled": true})),
        Err(e) => Err(json!({"error": "io", "why": e.to_string()})),
    })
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
    let (title, endings) = (HSTRING::from(title), HSTRING::from(kind.endings));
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
            if let Some((_, ending)) = kind.endings.split_once('.') {
                dialog.SetDefaultExtension(&HSTRING::from(ending))?;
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

    #[test]
    fn the_page_names_no_file_itself() {
        for k in &KINDS {
            assert!(names_one(&json!({"do": k.ask})));
        }
        assert!(names_one(&json!({"do": "state", "path": r"C:\x"})));
        assert!(!names_one(&json!({"do": "state"})));
        assert!(pick(HWND::default(), "state", "", "").is_none());
    }
}
