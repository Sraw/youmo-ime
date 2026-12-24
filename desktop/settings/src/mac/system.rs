//! What macOS has of the input method: whether it is there, whether the user has it on, and the page to turn it on. No
//! program can do that for the user: `TISEnableInputSource` says it did, and did nothing.

use objc2::MainThreadMarker;
use objc2_core_foundation::{CFArray, CFBoolean, CFDictionary, CFRetained, CFString, CFType};
use objc2_foundation::{NSFileManager, NSLocale, NSSearchPathDirectory, NSSearchPathDomainMask};
use std::ffi::{OsStr, c_void};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::ptr::NonNull;

const INPUT_METHOD: &str = "io.github.sraw.inputmethod.youmo";
const APP: &str = "Input Methods/幽默输入法.app";
const KEYBOARD: &str = "x-apple.systempreferences:com.apple.Keyboard-Settings.extension";

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    static kTISPropertyBundleID: &'static CFString;
    static kTISPropertyInputSourceIsEnabled: &'static CFString;
    fn TISCreateInputSourceList(which: &CFDictionary, all: u8) -> Option<NonNull<CFArray>>;
    fn TISGetInputSourceProperty(source: *const c_void, name: &CFString) -> *const CFBoolean;
}

fn folder(domain: NSSearchPathDomainMask, what: NSSearchPathDirectory) -> Option<PathBuf> {
    let all = NSFileManager::defaultManager().URLsForDirectory_inDomains(what, domain);
    all.firstObject()?.to_file_path()
}

/// The user's `Library/Application Support`, asked for as the input method does.
pub fn support() -> Option<PathBuf> {
    folder(
        NSSearchPathDomainMask::UserDomainMask,
        NSSearchPathDirectory::ApplicationSupportDirectory,
    )
}

/// The input method's app, where it is installed.
pub fn input_method() -> Option<PathBuf> {
    [
        NSSearchPathDomainMask::LocalDomainMask,
        NSSearchPathDomainMask::UserDomainMask,
    ]
    .into_iter()
    .filter_map(|domain| folder(domain, NSSearchPathDirectory::LibraryDirectory))
    .map(|library| library.join(APP))
    .find(|app| app.is_dir())
}

/// Whether a program in `app` runs, as this user.
pub fn runs(app: &Path) -> bool {
    // libc has no name for it
    const PROC_UID_ONLY: u32 = 4;
    let Ok(app) = app.canonicalize() else {
        return false;
    };
    let mut all = [0 as libc::pid_t; 8192];
    let mut at = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: each call is told the size of what it writes to.
    unsafe {
        let me = libc::getuid();
        let size = size_of_val(&all) as i32;
        let got = libc::proc_listpids(PROC_UID_ONLY, me, all.as_mut_ptr().cast(), size);
        let some = &all[..usize::try_from(got).unwrap_or(0) / size_of::<libc::pid_t>()];
        some.iter().filter(|pid| **pid > 0).any(|pid| {
            let long = libc::proc_pidpath(*pid, at.as_mut_ptr().cast(), at.len() as u32);
            let path = &at[..usize::try_from(long).unwrap_or(0)];
            Path::new(OsStr::from_bytes(path)).starts_with(&app)
        })
    }
}

/// Whether the user has the input method among the input sources. macOS tells it on the main thread alone.
pub fn enabled(_: MainThreadMarker) -> bool {
    // SAFETY: the system's own strings, the list is ours to let go, and what is in it lives as long as it does.
    unsafe {
        let name = CFString::from_str(INPUT_METHOD);
        let which =
            CFDictionary::<CFString, CFType>::from_slices(&[kTISPropertyBundleID], &[&name]);
        let Some(list) = TISCreateInputSourceList(which.as_opaque(), 1) else {
            return false;
        };
        let list = CFRetained::from_raw(list);
        (0..list.count()).any(|at| {
            let on = TISGetInputSourceProperty(
                list.value_at_index(at),
                kTISPropertyInputSourceIsEnabled,
            );
            on.as_ref().is_some_and(CFBoolean::as_bool)
        })
    }
}

/// As a click on it in the Finder would, but for the front.
pub fn open(what: &[&OsStr]) -> Result<(), String> {
    let done = Command::new("/usr/bin/open").arg("-g").args(what).output();
    match done {
        Ok(d) if d.status.success() => Ok(()),
        Ok(d) => Err(String::from_utf8_lossy(&d.stderr).trim().to_owned()),
        Err(e) => Err(e.to_string()),
    }
}

/// 系统设置 › 键盘, where the input sources are.
pub fn open_keyboard() -> bool {
    Command::new("/usr/bin/open")
        .arg(KEYBOARD)
        .status()
        .is_ok_and(|s| s.success())
}

/// The user's first language, as `zh-Hans-CN`.
pub fn locale() -> String {
    NSLocale::preferredLanguages()
        .firstObject()
        .map(|l| l.to_string())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_runs_is_found_by_its_folder() {
        let own = std::env::current_exe().unwrap();
        let dir = own.parent().unwrap();
        assert!(runs(dir));
        assert!(!runs(&dir.join("none")) && !runs(Path::new("/System/Library/Fonts")));
    }
}
