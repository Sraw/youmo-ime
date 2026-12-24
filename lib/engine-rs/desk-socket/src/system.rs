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

pub(crate) fn user() -> u32 {
    // SAFETY: no arguments, and it never fails.
    unsafe { libc::geteuid() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_clock_goes_on_and_the_disk_has_room() {
        let before = now_ms();
        std::thread::sleep(std::time::Duration::from_millis(20));
        assert!((20..5_000).contains(&(now_ms() - before)));
        assert!(free(Path::new("/")).is_some_and(|b| b > 0) && free(Path::new("/none/such")).is_none());
        assert!(offset_ms().abs() <= 14 * 3_600_000);
    }
}
