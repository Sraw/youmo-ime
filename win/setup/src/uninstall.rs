//! All of it taken out: first what starts it, so that nothing comes back, then the user's own part, then the machine's.

use crate::install::{ANSWERS, Here, PROGRAM, in_time};
use crate::{files, folders, order, user};
use std::fs::File;
use std::os::windows::fs::OpenOptionsExt;
use std::path::PathBuf;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_BUSY, ERROR_CANCELLED, ERROR_TIMEOUT};
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows::Win32::System::Registry::HKEY_USERS;
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TD_INFORMATION_ICON, TDCBF_CANCEL_BUTTON, TDCBF_CLOSE_BUTTON,
    TDF_ALLOW_DIALOG_CANCELLATION, TDF_SIZE_TO_CONTENT, TDF_VERIFICATION_FLAG_CHECKED, TaskDialogIndirect,
};
use windows::core::{BOOL, Error, HSTRING, PCWSTR, Result, w};
use youmo_win_common::registry::{Key, View};
use youmo_win_common::{diag, task, tip};

pub const GO: i32 = 100;
// the engine writes the last words down and ends, a browser's processes go
const USERS_PART: Duration = Duration::from_secs(60);

pub fn uninstall(quiet: bool) -> Result<()> {
    let root = folders::root()?;
    folders::own()?;
    let words_go = !quiet && asked()?;
    let Ok(alone) = files::Lock::alone() else {
        if !quiet {
            let (title, text) = if chinese() {
                ("现在不能卸载", "幽默输入法的安装程序还开着。等它装完或者关掉它，再卸载一次。")
            } else {
                (
                    "It cannot be uninstalled now",
                    "An installer of Youmo IME is still open. Let it finish or close it, then uninstall again.",
                )
            };
            let _ = dialog(title, text, None, None, false);
        }
        return Err(ERROR_BUSY.to_hresult().into());
    };
    // Only a question: left behind, the removing itself would go on with an installation that stays. One that is stopped
    // has an answer.
    if in_time(ANSWERS, task::users).is_none() {
        diag::note(|| "the task scheduler does not answer".into());
        drop(alone);
        if !quiet {
            let (title, text) = if chinese() {
                ("没有卸载", "Windows 的「任务计划程序」没有反应。重启电脑后再卸载一次。没有改动任何东西。")
            } else {
                (
                    "Not uninstalled",
                    "Windows' Task Scheduler does not answer. Restart the computer, then uninstall again. Nothing was changed.",
                )
            };
            let _ = dialog(title, text, None, None, false);
        }
        return Err(ERROR_TIMEOUT.to_hresult().into());
    }
    // what any user put there too; without the scheduler, nothing it would start is there after this either
    let removed = task::remove_all();
    diag::note(|| format!("words go {words_go}; tasks: {removed:?}"));
    let mut left = Ok(None);
    let users = || {
        left = user::settings(if words_go { "leave forget" } else { "leave" }, Some(USERS_PART));
        diag::note(|| format!("the user's part: {left:?}"));
        let all = Key::open(HKEY_USERS, "", View::Own).map(|k| k.keys()).unwrap_or_default();
        for user in all.iter().filter(|u| !u.ends_with("_Classes")) {
            let _ = forget(user);
        }
        let removed = task::remove_all();
        diag::note(|| format!("tasks again: {removed:?}"));
    };
    let mut places = Vec::new();
    let files = || {
        for file in [folders::shortcut(), folders::shortcut_diagnosis()].into_iter().flatten() {
            let _ = std::fs::remove_file(file);
        }
        folders::icon_gone(&root);
        // this program's own folder is always among them
        places = files::sweep(true).map(|(left, _)| left).unwrap_or_default();
        diag::note(|| format!("something is left in {places:?}"));
        // a test build's own log, for what still fails after this: what is held so waits for the restart
        let log = root.join(folders::LOGS).join("setup.log");
        let _log =
            diag::ON.then(|| File::options().read(true).share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE).0).open(log));
        folders::later(&root);
    };
    order::remove(&mut Here { icon: &folders::icon(&root) }, users, files)?;
    // an installer may begin while the last window is still open
    drop(alone);
    if !quiet {
        done(words_go && !matches!(left, Ok(Some(task::LEFT))), &places);
    }
    Ok(())
}

// What a user's own part of the registry has of it, where that is loaded: of one not at the desktop, and of the one who is
// where the settings program did not run.
fn forget(user: &str) -> Result<()> {
    let open = |path: &str| Key::open_to_change(HKEY_USERS, &format!(r"{user}\{path}"), View::Own);
    open("Software")?.delete(PROGRAM)?;
    let _ = open(r"Software\Microsoft\CTF\TIP").and_then(|k| k.delete(&format!("{{{:?}}}", tip::SERVICE)));
    let languages = r"Control Panel\International\User Profile";
    for language in open(languages)?.keys() {
        open(&format!(r"{languages}\{language}"))?.delete_value(&tip::name())?;
    }
    Ok(())
}

pub fn chinese() -> bool {
    // the primary language's bits
    // SAFETY: no arguments.
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x04 }
}

// Whether the words go too; the error is the user's no.
fn asked() -> Result<bool> {
    let (title, text, words, go) = if chinese() {
        (
            "卸载幽默输入法？",
            "学到的词、设置和自己导入的文字包默认留在这台电脑上，以后再装回来接着用。正在用它打字的程序不用关。",
            "同时删除学到的词、设置和自己导入的文字包（不能找回）",
            w!("卸载"),
        )
    } else {
        (
            "Uninstall Youmo IME?",
            "The words learned, the settings and a text pack you imported yourself stay on this computer and are there if you install it again. Programs it is typed in need not be closed.",
            "Delete the words learned, the settings and your own text pack too (they cannot be brought back)",
            w!("Uninstall"),
        )
    };
    let (pressed, checked) = dialog(title, text, Some((words, false)), Some(go), true)?;
    if pressed == GO { Ok(checked) } else { Err(Error::from_hresult(ERROR_CANCELLED.to_hresult())) }
}

fn done(words_stayed: bool, places: &[PathBuf]) {
    let (title, mut text) = if chinese() {
        ("已卸载", "重启电脑后，还被别的程序占着的文件也会删掉。".to_owned())
    } else {
        ("Uninstalled", "Files other programs still have in use are deleted once the computer restarts.".to_owned())
    };
    if words_stayed {
        text.push_str(if chinese() {
            "\n\n学到的词和设置没有全部删掉，可以自己删除这个文件夹：%LOCALAPPDATA%\\Youmo"
        } else {
            "\n\nNot all of the words and settings could be deleted. You can delete this folder yourself: %LOCALAPPDATA%\\Youmo"
        });
    }
    for place in places {
        let place = place.display();
        text.push_str(&if chinese() {
            format!("\n\n{place} 里的文件没能全部删掉（盘没接上、还有程序在用，或者文件夹被改动过）。电脑里没有别的 Windows 在用它的话，重启后可以自己删除这个文件夹。")
        } else {
            format!("\n\nNot all files in {place} could be deleted (its drive is not connected, a program still has them in use, or the folder was changed). Unless another Windows of this computer uses it, you can delete that folder yourself after a restart.")
        });
    }
    let _ = dialog(title, &text, None, None, false);
}

/// `check`: the words of a box to check, and whether it is; `go`: of the button [GO], or there is only one to close it.
/// The button pressed, and whether the box was checked.
pub fn dialog(
    title: &str,
    text: &str,
    check: Option<(&str, bool)>,
    go: Option<PCWSTR>,
    cancel: bool,
) -> Result<(i32, bool)> {
    let (title, text) = (HSTRING::from(title), HSTRING::from(text));
    let words = HSTRING::from(check.map(|c| c.0).unwrap_or_default());
    let buttons = [TASKDIALOG_BUTTON { nButtonID: GO, pszButtonText: go.unwrap_or(PCWSTR::null()) }];
    let mut config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT,
        pszWindowTitle: w!("幽默输入法"),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        ..Default::default()
    };
    config.Anonymous1.pszMainIcon = TD_INFORMATION_ICON;
    if go.is_some() {
        config.cButtons = 1;
        config.pButtons = buttons.as_ptr();
        config.nDefaultButton = GO;
        config.dwCommonButtons = if cancel { TDCBF_CANCEL_BUTTON } else { Default::default() };
    } else {
        config.dwCommonButtons = TDCBF_CLOSE_BUTTON;
    }
    if let Some((_, checked)) = check {
        config.pszVerificationText = PCWSTR(words.as_ptr());
        if checked {
            config.dwFlags = TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT | TDF_VERIFICATION_FLAG_CHECKED;
        }
    }
    let (mut pressed, mut checked) = (0, BOOL::default());
    // SAFETY: every string and the button outlive the call.
    unsafe { TaskDialogIndirect(&config, Some(&mut pressed), None, Some(&mut checked))? };
    Ok((pressed, checked.as_bool()))
}
