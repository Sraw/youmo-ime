//! Which build of the input method is installed, as the installer tells the machine: one folder of several under Program
//! Files, as programs keep the DLL of the last one loaded. An engine or a settings window of another build ends by itself.

use crate::registry::{Key, View};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, HANDLE};
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, RegNotifyChangeKeyValue,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};
use windows::core::{PCWSTR, Result};

const SOFTWARE: &str = "SOFTWARE";
const KEY: &str = r"SOFTWARE\Youmo";
const FOLDER: &str = "Folder";
// the installer reads them too
const FLOOR: &str = "Floor";
const FLOOR_NAME: &str = "FloorName";

/// The installed build's folder.
pub fn folder() -> Option<PathBuf> {
    read(HKEY_LOCAL_MACHINE, KEY)
}

fn read(root: HKEY, path: &str) -> Option<PathBuf> {
    Key::open(root, path, View::Bits64).ok()?.text(FOLDER).filter(|f| !f.is_empty()).map(Into::into)
}

/// The last step of an installation: what runs of another build leaves.
pub fn tell(folder: &str) -> Result<()> {
    Key::create(HKEY_LOCAL_MACHINE, KEY, View::Bits64)?.set_text(FOLDER, folder)
}

/// The lowest version, as four numbers, that may be installed over the one installed; with its name.
pub fn floor() -> Option<([u32; 4], String)> {
    let key = Key::open(HKEY_LOCAL_MACHINE, KEY, View::Bits64).ok()?;
    let numbers: Vec<u32> = key.text(FLOOR)?.split('.').map(str::parse).collect::<std::result::Result<_, _>>().ok()?;
    Some((numbers.try_into().ok()?, key.text(FLOOR_NAME).unwrap_or_default()))
}

pub fn set_floor(numbers: [u32; 4], name: &str) -> Result<()> {
    let key = Key::create(HKEY_LOCAL_MACHINE, KEY, View::Bits64)?;
    key.set_text(FLOOR, &numbers.map(|n| n.to_string()).join("."))?;
    key.set_text(FLOOR_NAME, name)
}

/// No build is the installed one from here on; the floor stays.
pub fn leave() -> Result<()> {
    match Key::open_to_change(HKEY_LOCAL_MACHINE, KEY, View::Bits64) {
        Ok(key) => key.delete_value(FOLDER),
        Err(e) if e.code() == ERROR_FILE_NOT_FOUND.to_hresult() => Ok(()),
        Err(e) => Err(e),
    }
}

/// The floor too.
pub fn forget() -> Result<()> {
    Key::open_to_change(HKEY_LOCAL_MACHINE, SOFTWARE, View::Bits64)?.delete("Youmo")
}

/// This program's file's folder.
pub fn own() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_owned())
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// Whether this program is of the installed build.
pub fn here() -> bool {
    own().zip(folder()).is_some_and(|(own, installed)| same(&own, &installed))
}

/// Runs `gone`, on a thread of its own, once this program's build is no longer the one installed, at once where another
/// is already. Never for one the installer did not put there, as a dev build.
pub fn when_replaced(gone: impl FnOnce() + Send + 'static) {
    let Some(own) = own() else { return };
    std::thread::spawn(move || {
        if watch(HKEY_LOCAL_MACHINE, KEY, &own) == Some(true) {
            gone();
        }
    });
}

// True: `own` was replaced; None or false: it is none of the installer's, or nothing tells.
fn watch(root: HKEY, path: &str, own: &Path) -> Option<bool> {
    let first = read(root, path)?;
    if !same(&first, own) {
        return Some(first.parent().zip(own.parent()).is_some_and(|(a, b)| same(a, b)));
    }
    // SAFETY: an unnamed event that resets itself, owned from here.
    let event = unsafe { OwnedHandle::from_raw_handle(CreateEventW(None, false, false, PCWSTR::null()).ok()?.0) };
    let event = HANDLE(event.as_raw_handle());
    loop {
        let Ok(key) = Key::open(root, path, View::Bits64) else { return Some(true) };
        // SAFETY: the event outlives the wait, which the key's deletion ends too.
        unsafe {
            let what = REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_CHANGE_NAME;
            if RegNotifyChangeKeyValue(key.handle(), false, what, Some(event), true).is_err() {
                return Some(true);
            }
            // asked after the watch began, so that no change is missed
            if !key.text(FOLDER).is_some_and(|f| same(Path::new(&f), own)) {
                return Some(true);
            }
            WaitForSingleObject(event, INFINITE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use std::time::Duration;
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;

    #[test]
    fn a_build_is_told_when_another_takes_its_place_or_none_does() {
        let name = format!("Youmo-installed-test-{}", std::process::id());
        let path = format!(r"Software\{name}");
        let (root, second) = (Path::new(r"C:\Program Files\Youmo"), r"C:\Program Files\Youmo\2");
        let key = Key::create(HKEY_CURRENT_USER, &path, View::Bits64).unwrap();
        let watching = |build: &str| {
            let (own, path, (to, from)) = (root.join(build), path.clone(), channel());
            std::thread::spawn(move || to.send(watch(HKEY_CURRENT_USER, &path, &own)));
            from
        };
        let soon = Duration::from_millis(500);
        assert_eq!(watching("1").recv_timeout(soon), Ok(None), "nothing is installed");
        key.set_text(FOLDER, r"c:\program files\youmo\1").unwrap();
        let one = watching("1");
        assert_eq!(one.recv_timeout(soon), Err(RecvTimeoutError::Timeout));
        key.set_text("other", "x").unwrap();
        assert_eq!(one.recv_timeout(soon), Err(RecvTimeoutError::Timeout), "another line of the key");
        key.set_text(FOLDER, second).unwrap();
        assert_eq!(one.recv_timeout(soon), Ok(Some(true)));
        assert_eq!(watching("1").recv_timeout(soon), Ok(Some(true)), "replaced before it began");
        assert_eq!(watching(r"..\..\youmo\dev\1").recv_timeout(soon), Ok(Some(false)), "a dev build");
        let two = watching("2");
        assert_eq!(two.recv_timeout(soon), Err(RecvTimeoutError::Timeout));
        key.delete_value(FOLDER).unwrap();
        assert_eq!(two.recv_timeout(soon), Ok(Some(true)), "none is installed");
        key.set_text(FOLDER, second).unwrap();
        let two = watching("2");
        assert_eq!(two.recv_timeout(soon), Err(RecvTimeoutError::Timeout));
        drop(key);
        Key::open_to_change(HKEY_CURRENT_USER, "Software", View::Own).unwrap().delete(&name).unwrap();
        assert_eq!(two.recv_timeout(soon), Ok(Some(true)), "taken away");
    }
}
