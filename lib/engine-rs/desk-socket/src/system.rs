//! What macOS and Linux answer alike of what the engine asks its system.

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Milliseconds on the one clock of the machine that no one sets.
pub fn now_ms() -> u64 {
    // SAFETY: `t` is the call's to write.
    let t = unsafe {
        let mut t: libc::timespec = std::mem::zeroed();
        libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t);
        t
    };
    t.tv_sec as u64 * 1_000 + t.tv_nsec as u64 / 1_000_000
}

/// This thread is one the user waits for: a busy Mac's other work comes after it. A new thread is not, whoever starts it.
pub fn waited_for() {
    #[cfg(target_os = "macos")]
    // SAFETY: it is about the calling thread alone.
    unsafe {
        libc::pthread_set_qos_class_self_np(libc::qos_class_t::QOS_CLASS_USER_INTERACTIVE, 0);
    }
}

/// The time zone's offset now.
pub fn offset_ms() -> i32 {
    // SAFETY: `t` and `now` are this call's own; none is kept.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut t: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut t).is_null() { 0 } else { t.tm_gmtoff as i32 * 1_000 }
    }
}

/// The bytes the user may still write where `path` is.
pub fn free(path: &Path) -> Option<u64> {
    let path = CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `path` ends in a 0 and `s` is the call's to write.
    let s = unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut s) != 0 {
            return None;
        }
        s
    };
    // the fields' widths are each system's own
    #[allow(clippy::unnecessary_cast)]
    Some((s.f_bavail as u64).saturating_mul(s.f_frsize as u64))
}

/// Time Machine leaves `dir` out, wherever it is moved: the system's own mark, as `CSBackupSetItemExcluded` makes it.
#[cfg(target_os = "macos")]
pub fn left_out_of_backups(dir: &Path) -> std::io::Result<()> {
    // the binary plist of the one string it is to be, com.apple.backupd
    const MARK: &[u8] = b"bplist00\x5f\x10\x11com.apple.backupd\x08\
        \0\0\0\0\0\0\x01\x01\0\0\0\0\0\0\0\x01\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\x1c";
    let dir = CString::new(dir.as_os_str().as_bytes())?;
    let name = c"com.apple.metadata:com_apple_backup_excludeItem";
    // SAFETY: both end in a 0, and the length is `MARK`'s.
    let done = unsafe { libc::setxattr(dir.as_ptr(), name.as_ptr(), MARK.as_ptr().cast(), MARK.len(), 0, 0) };
    if done == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Elsewhere there is no mark to make: the Mac's binding is compiled and tested on CI's Linux too.
#[cfg(not(target_os = "macos"))]
pub fn left_out_of_backups(_: &Path) -> std::io::Result<()> {
    Ok(())
}

pub(crate) fn user() -> u32 {
    // SAFETY: no arguments, and it never fails.
    unsafe { libc::geteuid() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn time_machine_is_told_to_leave_a_folder_out() {
        let dir = tempfile::tempdir().unwrap();
        let excluded = || {
            let said =
                std::process::Command::new("/usr/bin/tmutil").arg("isexcluded").arg(dir.path()).output().unwrap();
            String::from_utf8_lossy(&said.stdout).contains("[Excluded]")
        };
        // the system's temporary folder is left out already
        let _ = excluded();
        left_out_of_backups(dir.path()).unwrap();
        assert!(excluded());
        assert!(left_out_of_backups(&dir.path().join("none")).is_err());
    }

    #[test]
    fn the_clock_goes_on_and_the_disk_has_room() {
        let before = now_ms();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!((20..5_000).contains(&(now_ms() - before)));
        assert!(free(Path::new("/")).is_some_and(|b| b > 0) && free(Path::new("/none/such")).is_none());
        assert!(offset_ms().abs() <= 14 * 3_600_000);
    }
}
