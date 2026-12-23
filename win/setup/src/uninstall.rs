//! All of it taken out: first what starts it, so that nothing comes back, then the user's own part, then the machine's.

use crate::install::{PROGRAM, PROGRAMS};
use crate::{folders, user};
use std::time::Duration;
use windows::Win32::Foundation::ERROR_CANCELLED;
use windows::Win32::Globalization::GetUserDefaultUILanguage;
use windows::Win32::System::Registry::{HKEY_LOCAL_MACHINE, HKEY_USERS};
use windows::Win32::UI::Controls::{
    TASKDIALOG_BUTTON, TASKDIALOGCONFIG, TD_INFORMATION_ICON, TDCBF_CANCEL_BUTTON, TDCBF_CLOSE_BUTTON,
    TDF_ALLOW_DIALOG_CANCELLATION, TDF_SIZE_TO_CONTENT, TaskDialogIndirect,
};
use windows::core::{BOOL, Error, HSTRING, PCWSTR, Result, w};
use youmo_win_common::registry::{Key, View};
use youmo_win_common::{diag, installed, task, tip};

const GO: i32 = 100;
// the engine writes the last words down and ends, a browser's processes go
const USERS_PART: Duration = Duration::from_secs(60);

pub fn uninstall(quiet: bool) -> Result<()> {
    let root = folders::root()?;
    folders::own()?;
    let words_go = !quiet && asked()?;
    // what any user put there too; without the scheduler, nothing it would start is there after this either
    let removed = task::remove_all();
    diag::note(|| format!("words go {words_go}; tasks: {removed:?}"));
    // the engines and settings windows of all users end
    installed::forget()?;
    let left = user::settings(if words_go { "leave forget" } else { "leave" }, Some(USERS_PART));
    diag::note(|| format!("the user's part: {left:?}"));
    for user in Key::open(HKEY_USERS, "", View::Own)?.keys().iter().filter(|u| !u.ends_with("_Classes")) {
        let _ = forget(user);
    }
    let removed = task::remove_all();
    let unregistered = tip::unregister(&[View::Bits64, View::Bits32]);
    diag::note(|| format!("tasks again: {removed:?}; registration: {unregistered:?}"));
    unregistered?;
    for file in [folders::shortcut()?, folders::shortcut_diagnosis()?] {
        let _ = std::fs::remove_file(file);
    }
    folders::icon_gone(&root);
    // this program's own folder is always among them
    folders::sweep(&root, None);
    folders::later(&root);
    // last: while it is there, all of this can be done again
    Key::open_to_change(HKEY_LOCAL_MACHINE, PROGRAMS, View::Bits64)?.delete(PROGRAM)?;
    if !quiet {
        done(words_go && !matches!(left, Ok(Some(task::LEFT))));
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

fn chinese() -> bool {
    // the primary language's bits
    // SAFETY: no arguments.
    unsafe { GetUserDefaultUILanguage() & 0x3ff == 0x04 }
}

// Whether the words go too; the error is the user's no.
fn asked() -> Result<bool> {
    let (title, text, words, go) = if chinese() {
        (
            "卸载幽默输入法？",
            "学到的词、设置和文字包默认留在这台电脑上，以后再装回来接着用。正在用它打字的程序不用关。",
            "同时删除学到的词、设置和文字包（不能找回）",
            w!("卸载"),
        )
    } else {
        (
            "Uninstall Youmo IME?",
            "The words learned, the settings and the text pack stay on this computer and are there if you install it again. Programs it is typed in need not be closed.",
            "Delete the words learned, the settings and the text pack too (they cannot be brought back)",
            w!("Uninstall"),
        )
    };
    let (pressed, checked) = dialog(title, text, Some((words, go)))?;
    if pressed == GO { Ok(checked) } else { Err(Error::from_hresult(ERROR_CANCELLED.to_hresult())) }
}

fn done(words_stayed: bool) {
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
    let _ = dialog(title, &text, None);
}

// `choice`: the words of a box to check, and of the button; the button pressed, and whether it was checked
fn dialog(title: &str, text: &str, choice: Option<(&str, PCWSTR)>) -> Result<(i32, bool)> {
    let (title, text) = (HSTRING::from(title), HSTRING::from(text));
    let check = HSTRING::from(choice.map(|c| c.0).unwrap_or_default());
    let buttons = [TASKDIALOG_BUTTON { nButtonID: GO, pszButtonText: choice.map_or(PCWSTR::null(), |c| c.1) }];
    let mut config = TASKDIALOGCONFIG {
        cbSize: size_of::<TASKDIALOGCONFIG>() as u32,
        dwFlags: TDF_ALLOW_DIALOG_CANCELLATION | TDF_SIZE_TO_CONTENT,
        dwCommonButtons: if choice.is_some() { TDCBF_CANCEL_BUTTON } else { TDCBF_CLOSE_BUTTON },
        pszWindowTitle: w!("幽默输入法"),
        pszMainInstruction: PCWSTR(title.as_ptr()),
        pszContent: PCWSTR(text.as_ptr()),
        ..Default::default()
    };
    config.Anonymous1.pszMainIcon = TD_INFORMATION_ICON;
    if choice.is_some() {
        config.cButtons = 1;
        config.pButtons = buttons.as_ptr();
        config.nDefaultButton = GO;
        config.pszVerificationText = PCWSTR(check.as_ptr());
    }
    let (mut pressed, mut checked) = (0, BOOL::default());
    // SAFETY: every string and the button outlive the call.
    unsafe { TaskDialogIndirect(&config, Some(&mut pressed), None, Some(&mut checked))? };
    Ok((pressed, checked.as_bool()))
}
