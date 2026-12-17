//! Reaching the engine's process: whether a pipe is the engine's indeed, and starting it.

use crate::pipe::End;
use crate::place::Place;
use crate::who::{self, Token};
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows::Win32::Security::{
    ACL, GetAce, LABEL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SYSTEM_MANDATORY_LABEL_ACE,
};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoUninitialize,
};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::SystemServices::SYSTEM_MANDATORY_LABEL_ACE_TYPE;
use windows::Win32::System::TaskScheduler::{ITaskService, TaskScheduler};
use windows::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
use windows::Win32::System::Variant::VARIANT;
use windows::core::{BSTR, PWSTR, Result};

pub const ENGINE: &str = "youmo-engine.exe";

pub fn refused() -> windows::core::Error {
    windows::Win32::Foundation::E_ACCESSDENIED.into()
}

/// The process at the other end is the one the registry names, the pipe `user`'s and made by one no less trusted than an
/// ordinary program; where this process may look, that is the engine of a build beside that of `ours`, this program's file.
pub fn whose(end: &End, place: &Place, user: &str, ours: Option<&Path>) -> Result<()> {
    let mut process = 0;
    // SAFETY: an out parameter.
    unsafe { GetNamedPipeServerProcessId(end.handle(), &mut process)? };
    if process != place.process {
        return Err(refused());
    }
    let (mut owner, mut labels) = (PSID::default(), std::ptr::null_mut::<ACL>());
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: out parameters; what they point to lives in the descriptor, freed once read.
    let (owned, trusted) = unsafe {
        GetSecurityInfo(
            end.handle(),
            SE_KERNEL_OBJECT,
            OWNER_SECURITY_INFORMATION | LABEL_SECURITY_INFORMATION,
            Some(&mut owner),
            None,
            None,
            Some(&mut labels),
            Some(&mut descriptor),
        )
        .ok()?;
        let owned = !owner.is_invalid() && who::sid_text(owner).is_ok_and(|s| s == user);
        let trusted = label(labels).is_some_and(|level| level >= who::MEDIUM);
        LocalFree(Some(HLOCAL(descriptor.0)));
        (owned, trusted)
    };
    if !owned || !trusted {
        return Err(refused());
    }
    ours.map_or(Ok(()), |ours| server(place, ours))
}

// SAFETY: for the caller: `labels` is null or a valid list.
unsafe fn label(labels: *const ACL) -> Option<u32> {
    if labels.is_null() {
        return None;
    }
    let mut ace = std::ptr::null_mut();
    // SAFETY: the first entry, read as its type says.
    unsafe {
        GetAce(labels, 0, &mut ace).ok()?;
        let ace = ace.cast::<SYSTEM_MANDATORY_LABEL_ACE>();
        if u32::from((*ace).Header.AceType) != SYSTEM_MANDATORY_LABEL_ACE_TYPE {
            return None;
        }
        Some(who::level(PSID((&raw mut (*ace).SidStart).cast())))
    }
}

fn server(place: &Place, ours: &Path) -> Result<()> {
    let process = who::process(place.process)?;
    if !place.is(&process) || Token::of(HANDLE(process.as_raw_handle()))?.integrity()? < who::MEDIUM {
        return Err(refused());
    }
    if beside(&file(&process)?, ENGINE, ours) { Ok(()) } else { Err(refused()) }
}

/// The file a process was started from.
pub fn file(process: &OwnedHandle) -> Result<PathBuf> {
    let mut buffer = [0_u16; 1024];
    let mut length = buffer.len() as u32;
    // SAFETY: a buffer with its length.
    unsafe {
        let to = PWSTR(buffer.as_mut_ptr());
        QueryFullProcessImageNameW(HANDLE(process.as_raw_handle()), PROCESS_NAME_WIN32, to, &mut length)?;
    }
    Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize])))
}

/// …\<a build>\`name` and …\<a build>\tip.dll: the two need not be of one build, as a program keeps the DLL it has loaded
/// over an update.
pub fn beside(file: &Path, name: &str, ours: &Path) -> bool {
    let builds = |file: &Path| file.parent()?.parent().map(|p| p.as_os_str().to_ascii_lowercase());
    file.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))
        && builds(file).is_some_and(|b| builds(ours) == Some(b))
}

/// By the task scheduler: a process made here would take after the program it was made in, its sandbox or its rights.
pub fn start(user: &str) -> Result<()> {
    // SAFETY: COM is this thread's own, and every object of it is gone before it ends.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let run = || -> Result<()> {
            let none = VARIANT::default();
            let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            service.Connect(&none, &none, &none, &none)?;
            let task = service.GetFolder(&BSTR::from("\\"))?.GetTask(&BSTR::from(who::engine_task(user)))?;
            task.Run(&none).map(|_| ())
        };
        let ran = run();
        CoUninitialize();
        ran
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_engine_of_a_build_beside_this_one_is_it() {
        let dll = Path::new(r"C:\Program Files\Youmo\2\youmo_tip.dll");
        let is = |engine: &str| beside(Path::new(engine), ENGINE, dll);
        assert!(is(r"C:\Program Files\Youmo\1\youmo-engine.exe"));
        assert!(is(r"c:\program files\youmo\2\YOUMO-ENGINE.EXE"));
        assert!(!is(r"C:\Program Files\Youmo\1\other.exe"));
        assert!(!is(r"C:\Program Files\Other\1\youmo-engine.exe"));
        assert!(!is("youmo-engine.exe"));
    }
}
