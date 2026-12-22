//! Links and modes for tests, each the system's own: Unix's symlinks and modes; Windows' junctions, symlinks (which
//! need the privilege Developer Mode gives) and deny entries for everyone, which bind an administrator too.

use std::io;
use std::path::Path;

/// [at] a link to the directory [target], absolute: a symlink, on Windows a junction (no privilege needed).
pub fn link_dir(target: &Path, at: &Path) -> io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, at);
    #[cfg(windows)]
    {
        // cmd takes `\` alone between names
        let native = |p: &Path| p.components().collect::<std::path::PathBuf>();
        let made = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .arg(native(at))
            .arg(native(target))
            .output()?;
        if made.status.success() { Ok(()) } else { Err(io::Error::other(String::from_utf8_lossy(&made.stderr))) }
    }
}

/// [at] a link to the file [target]. Windows refuses one without the privilege: [no_privilege] says so.
pub fn link_file(target: &Path, at: &Path) -> io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, at);
    #[cfg(windows)]
    return std::os::windows::fs::symlink_file(target, at);
}

/// Whether [e] is Windows' refusal of a symlink to a user without the privilege (ERROR_PRIVILEGE_NOT_HELD).
pub fn no_privilege(e: &io::Error) -> bool {
    cfg!(windows) && e.raw_os_error() == Some(1314)
}

/// The link [at] removed, not what it leads to. Windows takes a junction, which std tells as a symlink and not as a
/// directory, for a directory.
pub fn unlink(at: &Path) -> io::Result<()> {
    std::fs::remove_file(at).or_else(|e| if cfg!(windows) { std::fs::remove_dir(at) } else { Err(e) })
}

/// [p]'s Unix mode. On Windows the owner's bits alone count: no read denies reading (a directory's listing), no
/// write denies writing, appending and, in a directory, adding and deleting; a directory not to be searched passes
/// its denial to what is in it, as Windows lets anyone through to a name it knows; a mode with all lifts it.
pub fn set_mode(p: &Path, mode: u32) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
    }
    #[cfg(windows)]
    {
        let icacls = |args: &[&str]| {
            let done = std::process::Command::new("icacls").arg(p).args(args).output().unwrap();
            assert!(done.status.success(), "icacls {}: {}", p.display(), String::from_utf8_lossy(&done.stdout));
        };
        // everyone, by SID: the group's name differs by the system's language
        icacls(&["/remove:d", "*S-1-1-0"]);
        let mut denied = Vec::new();
        if mode & 0o400 == 0 {
            denied.push("R");
        }
        if mode & 0o200 == 0 {
            // the rights themselves: generic W carries SYNCHRONIZE, without which nothing opens it at all
            denied.extend(["WD", "AD", "WEA", "WA", "DC"]);
        }
        let inherited = if p.is_dir() && mode & 0o100 == 0 { "(OI)(CI)" } else { "" };
        if !denied.is_empty() {
            icacls(&["/deny", &format!("*S-1-1-0:{inherited}({})", denied.join(","))]);
        }
    }
}

/// This process's peak working set in bytes, as Windows counts it: what Linux's VmHWM and macOS's maximum resident
/// set size say elsewhere. None off Windows, or where the system does not say.
pub fn peak_memory() -> Option<u64> {
    #[cfg(windows)]
    let peak = {
        use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
        use windows_sys::Win32::System::Threading::GetCurrentProcess;
        let mut c = std::mem::MaybeUninit::<PROCESS_MEMORY_COUNTERS>::zeroed();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        // SAFETY: the current process's pseudo handle needs no closing; the buffer is the size given
        let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), c.as_mut_ptr(), size) };
        // SAFETY: the call succeeded, so it filled the buffer
        (ok != 0).then(|| unsafe { c.assume_init() }.PeakWorkingSetSize as u64)
    };
    #[cfg(not(windows))]
    let peak = None;
    peak
}
