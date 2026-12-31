//! The user whose desktop this is, who need not be the one this runs as: a user with no such rights has an administrator's
//! password typed in.

use crate::folders;
use crate::install::in_time;
use crate::uninstall::{GO, chinese, dialog};
use std::time::Duration;
use windows::Win32::Foundation::{E_FAIL, ERROR_TIMEOUT};
use windows::Win32::Security::{LookupAccountNameW, PSID, SID_NAME_USE};
use windows::Win32::System::RemoteDesktop::{
    WTS_INFO_CLASS, WTSDomainName, WTSFreeMemory, WTSQuerySessionInformationW, WTSUserName,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{HSTRING, PWSTR, Result, w};
use youmo_win_common::{installed, task, who};

// longer than a task that answers is given to start
const OPENS: Duration = Duration::from_secs(20);

fn told(session: u32, what: WTS_INFO_CLASS) -> Result<String> {
    let (mut text, mut bytes) = (PWSTR::null(), 0);
    // SAFETY: out parameters; the text is freed once copied.
    unsafe {
        WTSQuerySessionInformationW(None, session, what, &mut text, &mut bytes)?;
        let out = text.to_string();
        WTSFreeMemory(text.0.cast());
        Ok(out?)
    }
}

/// Its SID.
fn id() -> Result<String> {
    let session = who::session()?;
    let (name, domain) = (told(session, WTSUserName)?, told(session, WTSDomainName)?);
    if name.is_empty() {
        return Err(E_FAIL.into());
    }
    let (mut sid, mut of, mut kind) = ([0_u64; 16], [0_u16; 256], SID_NAME_USE::default());
    let (mut sid_bytes, mut of_length) = (size_of_val(&sid) as u32, of.len() as u32);
    // SAFETY: buffers with their lengths.
    unsafe {
        let sid = PSID(sid.as_mut_ptr().cast());
        let (account, of) = (HSTRING::from(format!(r"{domain}\{name}")), PWSTR(of.as_mut_ptr()));
        LookupAccountNameW(None, &account, Some(sid), &mut sid_bytes, Some(of), &mut of_length, &mut kind)?;
        who::sid_text(sid)
    }
}

/// The last the installer shows. `how`: `new`, `update`, or anything else for the same version or an older one. `reopen`:
/// what is open has a text service of a build that looks for its engine under Program Files only.
pub fn done(how: &str, reopen: bool) -> Result<()> {
    let version = env!("CARGO_PKG_VERSION");
    let (title, mut text, open, finish) = if chinese() {
        let title = match how {
            "new" => "装好了".to_owned(),
            "update" => format!("已更新到 {version}"),
            _ => format!("{version} 装好了"),
        };
        (title, "按 Win+空格 切换到幽默输入法。".to_owned(), "打开设置", w!("完成"))
    } else {
        let title = match how {
            "new" => "Installed".to_owned(),
            "update" => format!("Updated to {version}"),
            _ => format!("{version} is installed"),
        };
        (title, "Press Win+Space to switch to Youmo IME.".to_owned(), "Open the settings", w!("Finish"))
    };
    if reopen {
        text.push_str(if chinese() {
            "\n\n已经开着的程序要重开，才能继续打中文。"
        } else {
            "\n\nPrograms already open have to be reopened before Chinese can be typed in them."
        });
    }
    let opens = dialog(&title, &text, Some((open, how == "new")), Some(finish), false).is_ok_and(|d| d == (GO, true));
    // unopened, it still puts the input method in the user's list and starts the engine
    // no window is there any more to tell of a scheduler that hangs
    in_time(OPENS, move || settings(if opens { "" } else { "arrive" }, None).map(|_| ()))
        .unwrap_or_else(|| Err(ERROR_TIMEOUT.to_hresult().into()))
}

/// Runs this build's settings program as that user. `wait`: as in [task::run_once].
pub fn settings(words: &str, wait: Option<Duration>) -> Result<Option<i32>> {
    // only this program may take the front now, and it is for the window to come
    // SAFETY: a process's number.
    let front = |process| drop(unsafe { AllowSetForegroundWindow(process) });
    task::run_once(
        &id()?,
        &folders::own()?.join(installed::STARTER),
        format!("settings {words}").trim_end(),
        wait,
        front,
    )
}
