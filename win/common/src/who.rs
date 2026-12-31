//! Who runs: the user, the session, and how far this process is trusted.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows::Win32::Foundation::{FILETIME, HANDLE, HLOCAL, LocalFree, STILL_ACTIVE};
use windows::Win32::Security::Authorization::{ConvertSidToStringSidW, ConvertStringSidToSidW};
use windows::Win32::Security::{
    GetSecurityDescriptorOwner, GetSidSubAuthority, GetSidSubAuthorityCount, GetTokenInformation, LookupAccountSidW,
    PSID, SID_NAME_USE, SidTypeUser, TOKEN_ELEVATION_TYPE, TOKEN_INFORMATION_CLASS, TOKEN_MANDATORY_LABEL, TOKEN_QUERY,
    TOKEN_USER, TokenElevationType, TokenElevationTypeFull, TokenIntegrityLevel, TokenIsAppContainer, TokenUser,
};
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::SystemServices::SECURITY_MANDATORY_MEDIUM_RID;
use windows::Win32::System::Threading::{
    GetCurrentProcess, GetCurrentProcessId, GetExitCodeProcess, GetProcessTimes, OpenProcess, OpenProcessToken,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::core::{BOOL, HSTRING, PWSTR, Result, w};

pub const MEDIUM: u32 = SECURITY_MANDATORY_MEDIUM_RID as u32;

/// A process's token, to ask.
pub struct Token(OwnedHandle);

impl Token {
    pub fn own() -> Result<Token> {
        // SAFETY: the pseudo handle of this process is always valid.
        Token::of(unsafe { GetCurrentProcess() })
    }

    pub fn of(process: HANDLE) -> Result<Token> {
        let mut token = HANDLE::default();
        // SAFETY: an out parameter; what it gives is owned from here.
        unsafe {
            OpenProcessToken(process, TOKEN_QUERY, &mut token)?;
            Ok(Token(OwnedHandle::from_raw_handle(token.0)))
        }
    }

    fn read(&self, class: TOKEN_INFORMATION_CLASS) -> Result<Vec<u64>> {
        let token = HANDLE(self.0.as_raw_handle());
        let mut size = 0;
        // SAFETY: the first call only asks the size; the second writes that much, no more being allowed for some classes,
        // into a buffer aligned for any of the structures.
        unsafe {
            let _ = GetTokenInformation(token, class, None, 0, &mut size);
            let mut buffer = vec![0_u64; (size as usize).div_ceil(8).max(1)];
            GetTokenInformation(token, class, Some(buffer.as_mut_ptr().cast()), size, &mut size)?;
            Ok(buffer)
        }
    }

    /// The user's SID as `S-1-…`.
    pub fn user(&self) -> Result<String> {
        let buffer = self.read(TokenUser)?;
        // SAFETY: a TOKEN_USER, its SID inside the same buffer.
        unsafe { sid_text((*buffer.as_ptr().cast::<TOKEN_USER>()).User.Sid) }
    }

    /// The integrity level's number ([MEDIUM] for an ordinary program).
    pub fn integrity(&self) -> Result<u32> {
        let buffer = self.read(TokenIntegrityLevel)?;
        // SAFETY: a TOKEN_MANDATORY_LABEL, its SID inside the same buffer.
        Ok(unsafe { level((*buffer.as_ptr().cast::<TOKEN_MANDATORY_LABEL>()).Label.Sid) })
    }

    pub fn sandboxed(&self) -> Result<bool> {
        Ok(self.read(TokenIsAppContainer)?[0] as u32 != 0)
    }

    /// The higher of a user's two tokens.
    pub fn raised(&self) -> Result<bool> {
        let buffer = self.read(TokenElevationType)?;
        // SAFETY: a TOKEN_ELEVATION_TYPE.
        Ok(unsafe { *buffer.as_ptr().cast::<TOKEN_ELEVATION_TYPE>() } == TokenElevationTypeFull)
    }
}

/// Run as administrator though this user has an ordinary way to run it: another program's doing can reach up by it.
/// With UAC off there is no other way, and this is false.
pub fn raised() -> bool {
    Token::own().and_then(|t| t.raised()).unwrap_or(true)
}

/// Run as the system or as a service's account: a task anyone named could have it so, and the engine is no one's then.
pub fn service() -> bool {
    Token::own().and_then(|t| t.user()).map_or(true, |u| ["S-1-5-18", "S-1-5-19", "S-1-5-20"].contains(&u.as_str()))
}

/// The name of the desktop this thread is on: `Default`, or `Winlogon` of the sign-in screen and an administrator's prompt.
pub fn desktop() -> Option<String> {
    use windows::Win32::System::StationsAndDesktops::{GetThreadDesktop, GetUserObjectInformationW, UOI_NAME};
    use windows::Win32::System::Threading::GetCurrentThreadId;
    let mut name = [0_u16; 256];
    // SAFETY: the thread's own desktop, a handle not to be closed; a buffer with its length in bytes.
    unsafe {
        let desktop = GetThreadDesktop(GetCurrentThreadId()).ok()?;
        let room = size_of_val(&name) as u32;
        GetUserObjectInformationW(HANDLE(desktop.0), UOI_NAME, Some(name.as_mut_ptr().cast()), room, None).ok()?;
    }
    String::from_utf16(name.split(|c| *c == 0).next()?).ok()
}

/// Whether `sid` is a user's account on this machine or its domain, not a group's or a service's.
pub fn is_user(sid: &str) -> bool {
    let mut psid = PSID::default();
    // SAFETY: a NUL-terminated string and an out parameter; the SID is the system's to free once looked up.
    unsafe {
        if ConvertStringSidToSidW(&HSTRING::from(sid), &mut psid).is_err() {
            return false;
        }
        let (mut name, mut domain) = ([0_u16; 256], [0_u16; 256]);
        let (mut name_length, mut domain_length) = (name.len() as u32, domain.len() as u32);
        let mut kind = SID_NAME_USE::default();
        let found = LookupAccountSidW(
            None,
            psid,
            Some(PWSTR(name.as_mut_ptr())),
            &mut name_length,
            Some(PWSTR(domain.as_mut_ptr())),
            &mut domain_length,
            &mut kind,
        );
        LocalFree(Some(HLOCAL(psid.0)));
        found.is_ok() && kind == SidTypeUser
    }
}

/// Says in a box what is to be done instead, where there is a desktop for one.
pub fn say(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONINFORMATION, MB_OK, MessageBoxW};
    // a service's session shows none, and the box would wait for good
    if session().is_ok_and(|s| s != 0) {
        // SAFETY: strings that outlive the call.
        unsafe { MessageBoxW(None, &HSTRING::from(text), w!("幽默输入法"), MB_OK | MB_ICONINFORMATION) };
    }
}

/// Whose a descriptor's text says it is, as `S-1-…`: the text shortens some, the machine's own Administrator to `LA`.
pub fn owner_of(sddl: &str) -> Option<String> {
    let there = crate::descriptor(sddl).ok()?;
    let mut owner = PSID::default();
    // SAFETY: a descriptor of the system's, freed once its owner, which points into it, is read.
    unsafe {
        let read = GetSecurityDescriptorOwner(there, &mut owner, &mut BOOL::default());
        let text = if owner.is_invalid() { None } else { sid_text(owner).ok() };
        LocalFree(Some(HLOCAL(there.0)));
        read.ok().and(text)
    }
}

/// # Safety
/// `sid` is a valid SID.
pub unsafe fn sid_text(sid: PSID) -> Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: the string is the system's to free once copied.
    unsafe {
        ConvertSidToStringSidW(sid, &mut text)?;
        let out = text.to_string();
        LocalFree(Some(HLOCAL(text.0.cast())));
        out.map_err(Into::into)
    }
}

/// The level a mandatory label's SID names.
///
/// # Safety
/// `sid` is a valid SID.
pub unsafe fn level(sid: PSID) -> u32 {
    // SAFETY: both point into the SID.
    unsafe {
        let last = (*GetSidSubAuthorityCount(sid)).saturating_sub(1);
        *GetSidSubAuthority(sid, last.into())
    }
}

/// This process's session.
pub fn session() -> Result<u32> {
    // SAFETY: no arguments.
    session_of(unsafe { GetCurrentProcessId() })
}

pub fn session_of(process: u32) -> Result<u32> {
    let mut session = 0;
    // SAFETY: an out parameter.
    unsafe { ProcessIdToSessionId(process, &mut session)? };
    Ok(session)
}

/// A process, for what any other of the user's may ask of it.
pub fn process(id: u32) -> Result<OwnedHandle> {
    // SAFETY: what it gives is owned from here.
    unsafe { Ok(OwnedHandle::from_raw_handle(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id)?.0)) }
}

pub fn runs(process: &OwnedHandle) -> bool {
    matches!(exit_code(process), Ok(None))
}

/// None: it runs.
pub fn exit_code(process: &OwnedHandle) -> Result<Option<i32>> {
    let mut code = 0;
    // SAFETY: an out parameter.
    unsafe { GetExitCodeProcess(HANDLE(process.as_raw_handle()), &mut code)? };
    Ok((code != STILL_ACTIVE.0 as u32).then_some(code as i32))
}

/// The time as [created] has it.
pub fn now() -> u64 {
    // SAFETY: no arguments.
    let now = unsafe { GetSystemTimeAsFileTime() };
    u64::from(now.dwHighDateTime) << 32 | u64::from(now.dwLowDateTime)
}

/// When a process started: with its number, that process alone.
pub fn created(process: &OwnedHandle) -> Result<u64> {
    let [mut created, mut exited, mut kernel, mut user] = [FILETIME::default(); 4];
    let handle = HANDLE(process.as_raw_handle());
    // SAFETY: out parameters.
    unsafe { GetProcessTimes(handle, &mut created, &mut exited, &mut kernel, &mut user)? };
    Ok(u64::from(created.dwHighDateTime) << 32 | u64::from(created.dwLowDateTime))
}

/// The scheduled task that starts this user's engine, made when the port is installed.
pub fn engine_task(user: &str) -> String {
    format!(r"\Youmo\Engine-{user}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Security::Authorization::{
        ConvertSecurityDescriptorToStringSecurityDescriptorW, SDDL_REVISION_1,
    };
    use windows::Win32::Security::OWNER_SECURITY_INFORMATION;

    #[test]
    fn an_owner_is_known_by_the_whole_sid_however_the_text_shortens_it() {
        let owner = |sddl: &str| owner_of(sddl).unwrap_or_default();
        assert_eq!(owner("O:BAD:AI(A;;FA;;;BA)"), "S-1-5-32-544");
        assert_eq!(owner("O:SYG:SYD:P"), "S-1-5-18");
        assert_eq!(owner("O:S-1-5-21-1-2-3-1002D:AI(A;;FA;;;BA)"), "S-1-5-21-1-2-3-1002");
        assert_eq!((owner_of("D:P"), owner_of("O:?")), (None, None));
        // the machine's own Administrator, whom Windows itself writes short
        let whole = owner("O:LA");
        assert!(whole.starts_with("S-1-5-21-") && whole.ends_with("-500"), "{whole}");
        let mut text = PWSTR::null();
        // SAFETY: a descriptor and a text, both leaked.
        let text = unsafe {
            let there = crate::descriptor(&format!("O:{whole}")).unwrap();
            let what = OWNER_SECURITY_INFORMATION;
            ConvertSecurityDescriptorToStringSecurityDescriptorW(there, SDDL_REVISION_1, what, &mut text, None)
                .unwrap();
            text.to_string().unwrap()
        };
        assert_eq!((text.as_str(), owner(&text)), ("O:LA", whole));
    }
}
