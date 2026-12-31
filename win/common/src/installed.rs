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
// a key for each build there is, by its folder's name, written before it is used and not changed after
const BUILDS: &str = r"SOFTWARE\Youmo\Builds";
const PLACE: &str = "Place";
const VOLUME: &str = "Volume";
const PACK: &str = "Pack";
const ABOVE: &str = "Above";
const FOLDER: &str = "Folder";
// the installer reads them too
const FLOOR: &str = "Floor";
const FLOOR_NAME: &str = "FloorName";

/// The program that starts the engine and the settings program, in the build's folder under Program Files.
pub const STARTER: &str = "youmo-start.exe";
pub const SETTINGS: &str = "youmo-settings.exe";

/// The folder of the build named `build` that has its engine and settings program, wherever the user chose; None where that
/// is the one under Program Files.
pub fn place_of(build: &str) -> Option<PathBuf> {
    of_build(build, PLACE)
}

/// The text pack that came with this program's build.
pub fn shared_pack() -> Option<PathBuf> {
    pack_of(own()?.file_name()?.to_str()?)
}

/// The text pack that came with the build named `build`, or that it took over.
pub fn pack_of(build: &str) -> Option<PathBuf> {
    of_build(build, PACK)
}

/// The builds written down, whether they are whole or not.
pub fn records() -> Vec<String> {
    Key::open(HKEY_LOCAL_MACHINE, BUILDS, View::Bits64).map(|k| k.keys()).unwrap_or_default()
}

/// The same folder as [place_of], by the volume's own name.
pub fn volume_of(build: &str) -> Option<String> {
    of_build(build, VOLUME).map(|v| v.to_string_lossy().into_owned())
}

/// The installer's, before anything points to the build: its engine and settings program will be in `place`, which is
/// `volume` by the volume's own name. On the disk before the first file is: after a power cut a build that is not written
/// down is taken for another Windows'. `above`: how many folders above the place it made for it.
pub fn record(build: &str, place: &Path, volume: &str, above: u32) -> Result<()> {
    let key = of_build_to_change(build)?;
    key.set_text(VOLUME, volume)?;
    key.set_text(PLACE, &place.to_string_lossy())?;
    key.set_number(ABOVE, above)?;
    key.flush()
}

pub fn above_of(build: &str) -> u32 {
    let key = Key::open(HKEY_LOCAL_MACHINE, &format!(r"{BUILDS}\{build}"), View::Bits64);
    key.ok().and_then(|k| k.number(ABOVE)).unwrap_or(0)
}

pub fn set_pack(build: &str, pack: &Path) -> Result<()> {
    let key = of_build_to_change(build)?;
    key.set_text(PACK, &pack.to_string_lossy())?;
    key.flush()
}

pub fn unrecord(build: &str) -> Result<()> {
    Key::open_to_change(HKEY_LOCAL_MACHINE, BUILDS, View::Bits64)?.delete(build)
}

fn of_build_to_change(build: &str) -> Result<Key> {
    Key::create(HKEY_LOCAL_MACHINE, &format!(r"{BUILDS}\{build}"), View::Bits64)
}

fn of_build(build: &str, name: &str) -> Option<PathBuf> {
    let key = Key::open(HKEY_LOCAL_MACHINE, &format!(r"{BUILDS}\{build}"), View::Bits64).ok()?;
    key.text(name).filter(|f| !f.is_empty()).map(Into::into)
}

/// This program's build's [STARTER]; None in a build not from the installer.
pub fn starter() -> Option<PathBuf> {
    let programs = crate::known(&windows::Win32::UI::Shell::FOLDERID_ProgramFiles)?;
    Some(programs.join("Youmo").join(own()?.file_name()?).join(STARTER)).filter(|s| s.is_file())
}

/// What starts `program` of this program's build ([STARTER] by its word `what`, or itself in a build without one).
/// None in an installed build that has lost its starter: nothing would look at the program.
pub fn command(what: &str, program: &str) -> Option<std::process::Command> {
    let Some(starter) = starter() else {
        let own = own()?;
        return (!is_build(&own)).then(|| std::process::Command::new(own.join(program)));
    };
    let mut command = std::process::Command::new(starter);
    command.arg(what);
    Some(command)
}

/// The installed build's folder under Program Files.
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

/// All that was written of the machine's is on the disk.
pub fn flush() -> Result<()> {
    Key::open(HKEY_LOCAL_MACHINE, KEY, View::Bits64)?.flush()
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

/// The floor too; only builds stay that something is left of, for a later installer.
pub fn forget() -> Result<()> {
    if !records().is_empty() {
        let key = Key::open_to_change(HKEY_LOCAL_MACHINE, KEY, View::Bits64)?;
        return [FOLDER, FLOOR, FLOOR_NAME].into_iter().try_for_each(|name| key.delete_value(name));
    }
    Key::open_to_change(HKEY_LOCAL_MACHINE, SOFTWARE, View::Bits64)?.delete("Youmo")
}

/// This program's file's folder.
pub fn own() -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.parent()?.to_owned())
}

fn same(a: &Path, b: &Path) -> bool {
    a.as_os_str().eq_ignore_ascii_case(b.as_os_str())
}

/// Whether `folder` has a name as the installer gives a build's: `<version>-<16 hex digits>`.
pub fn is_build(folder: &Path) -> bool {
    let made = folder.file_name().and_then(|n| n.to_str()?.rsplit_once('-'));
    made.is_some_and(|(_, made)| made.len() == 16 && made.bytes().all(|b| b.is_ascii_hexdigit()))
}

// `own` is a folder of the build installed: that under Program Files, or the one of its name the user chose the place of
fn is_of(own: &Path, installed: &Path) -> bool {
    let names = own.file_name().zip(installed.file_name());
    same(own, installed) || is_build(own) && names.is_some_and(|(a, b)| a.eq_ignore_ascii_case(b))
}

/// Whether this program is of the installed build.
pub fn here() -> bool {
    own().zip(folder()).is_some_and(|(own, installed)| is_of(&own, &installed))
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
    if !is_of(own, &first) {
        return Some(is_build(own) || first.parent().zip(own.parent()).is_some_and(|(a, b)| same(a, b)));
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
            if !key.text(FOLDER).is_some_and(|f| is_of(own, Path::new(&f))) {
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
        // the same build in a place of the user's choice, another there, and a dev build beside
        let (old, new) = ("0.8.2-01dc0123456789ab", "0.8.3-01dc0123456789ac");
        key.set_text(FOLDER, &root.join(old).to_string_lossy()).unwrap();
        let there = watching(&format!(r"D:\Youmo\{old}"));
        assert_eq!(there.recv_timeout(soon), Err(RecvTimeoutError::Timeout));
        assert_eq!(watching(&format!(r"D:\Youmo\{new}")).recv_timeout(soon), Ok(Some(true)));
        assert_eq!(watching(r"D:\youmo\dev").recv_timeout(soon), Ok(Some(false)));
        key.set_text(FOLDER, &root.join(new).to_string_lossy()).unwrap();
        assert_eq!(there.recv_timeout(soon), Ok(Some(true)));
        key.set_text(FOLDER, second).unwrap();
        let two = watching("2");
        assert_eq!(two.recv_timeout(soon), Err(RecvTimeoutError::Timeout));
        drop(key);
        Key::open_to_change(HKEY_CURRENT_USER, "Software", View::Own).unwrap().delete(&name).unwrap();
        assert_eq!(two.recv_timeout(soon), Ok(Some(true)), "taken away");
    }
}
