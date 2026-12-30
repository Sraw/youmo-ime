//! Whether a pipe is the engine's indeed.

use crate::installed;
use crate::pipe::End;
use crate::place::Place;
use crate::who::{self, Token};
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{GetSecurityInfo, SE_KERNEL_OBJECT};
use windows::Win32::Security::{
    ACL, GetAce, LABEL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR, PSID,
    SYSTEM_MANDATORY_LABEL_ACE,
};
use windows::Win32::System::Pipes::GetNamedPipeServerProcessId;
use windows::Win32::System::SystemServices::SYSTEM_MANDATORY_LABEL_ACE_TYPE;
use windows::Win32::System::Threading::{PROCESS_NAME_WIN32, QueryFullProcessImageNameW};
use windows::core::{PWSTR, Result};

pub const ENGINE: &str = "youmo-engine.exe";

pub fn refused() -> windows::core::Error {
    windows::Win32::Foundation::E_ACCESSDENIED.into()
}

/// The process at the other end is the one the registry names, the pipe `user`'s and made by one no less trusted than an
/// ordinary program; where this process may look, that is the engine of a build beside that of `ours`, this program's file,
/// or in the place the installer has written down for it.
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
    if is_engine(&file(&process)?, ours, installed::place_of) { Ok(()) } else { Err(refused()) }
}

fn is_engine(file: &Path, ours: &Path, place_of: impl Fn(&str) -> Option<PathBuf>) -> bool {
    let placed = || {
        let folder = file.parent()?;
        let place = place_of(folder.file_name()?.to_str()?)?;
        Some(file.file_name()?.eq_ignore_ascii_case(ENGINE) && place.as_os_str().eq_ignore_ascii_case(folder))
    };
    beside(file, ENGINE, ours) || placed() == Some(true)
}

/// The file a process was started from.
pub fn file(process: &OwnedHandle) -> Result<PathBuf> {
    file_in(process, 1024)
}

// `room`: the characters tried with first
fn file_in(process: &OwnedHandle, mut room: usize) -> Result<PathBuf> {
    loop {
        let mut buffer = vec![0_u16; room];
        let mut length = room as u32;
        // SAFETY: a buffer with its length.
        let read = unsafe {
            let to = PWSTR(buffer.as_mut_ptr());
            QueryFullProcessImageNameW(HANDLE(process.as_raw_handle()), PROCESS_NAME_WIN32, to, &mut length)
        };
        match read {
            // no path is longer than 32767
            Err(e) if e.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() && room < 1 << 15 => room *= 2,
            Err(e) => return Err(e),
            Ok(()) => return Ok(PathBuf::from(String::from_utf16_lossy(&buffer[..length as usize]))),
        }
    }
}

/// …\<a build>\`name` and …\<a build>\tip.dll: the two need not be of one build, as a program keeps the DLL it has loaded
/// over an update.
pub fn beside(file: &Path, name: &str, ours: &Path) -> bool {
    let builds = |file: &Path| file.parent()?.parent().map(|p| p.as_os_str().to_ascii_lowercase());
    file.file_name().is_some_and(|n| n.eq_ignore_ascii_case(name))
        && builds(file).is_some_and(|b| builds(ours) == Some(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn a_programs_file_is_read_however_long_its_path() {
        let own = std::env::current_exe().unwrap();
        // SAFETY: no arguments.
        let me = who::process(unsafe { windows::Win32::System::Threading::GetCurrentProcessId() }).unwrap();
        assert!(file_in(&me, 1).unwrap().as_os_str().eq_ignore_ascii_case(&own));
        let top = std::env::temp_dir().join(format!("youmo-long-{}", std::process::id()));
        let deep = (0..6).fold(PathBuf::from(format!(r"\\?\{}", top.display())), |p, _| p.join("d".repeat(200)));
        std::fs::create_dir_all(&deep).unwrap();
        let exe = deep.join("putty.exe");
        std::fs::copy(r"C:\Windows\System32\ping.exe", &exe).unwrap();
        let mut long = Command::new(&exe).args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        let read = who::process(long.id()).and_then(|p| file(&p));
        long.kill().unwrap();
        long.wait().unwrap();
        let _ = std::fs::remove_dir_all(format!(r"\\?\{}", top.display()));
        let read = read.unwrap();
        assert!(read.as_os_str().len() > 1024 && read.ends_with("putty.exe"), "{}", read.display());
    }

    #[test]
    fn only_the_engine_of_a_build_beside_this_one_or_in_its_own_place_is_it() {
        let dll = Path::new(r"C:\Program Files\Youmo\2\youmo_tip.dll");
        let place_of = |build: &str| (build == "3").then(|| PathBuf::from(r"D:\Youmo\3"));
        let is = |engine: &str| is_engine(Path::new(engine), dll, place_of);
        assert!(is(r"C:\Program Files\Youmo\1\youmo-engine.exe"));
        assert!(is(r"c:\program files\youmo\2\YOUMO-ENGINE.EXE"));
        assert!(!is(r"C:\Program Files\Youmo\1\other.exe"));
        assert!(!is(r"C:\Program Files\Other\1\youmo-engine.exe"));
        assert!(!is("youmo-engine.exe"));
        assert!(is(r"d:\youmo\3\Youmo-Engine.exe"), "where the installer put it");
        assert!(!is(r"D:\Youmo\3\other.exe") && !is(r"D:\Youmo\4\youmo-engine.exe"));
        assert!(!is(r"E:\Youmo\3\youmo-engine.exe") && !is(r"D:\Youmo\3\in\youmo-engine.exe"));
    }
}
