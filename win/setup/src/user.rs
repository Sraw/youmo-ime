//! The user whose desktop this is, who need not be the one this runs as: a user with no such rights has an administrator's
//! password typed in.

use crate::folders;
use std::time::Duration;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Security::{LookupAccountNameW, PSID, SID_NAME_USE};
use windows::Win32::System::RemoteDesktop::{
    WTS_INFO_CLASS, WTSDomainName, WTSFreeMemory, WTSQuerySessionInformationW, WTSUserName,
};
use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
use windows::core::{HSTRING, PWSTR, Result};
use youmo_win_common::{installed, task, who};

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
