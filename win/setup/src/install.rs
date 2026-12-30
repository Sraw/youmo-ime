//! A build put in use. Its files are all there by then, and nothing points to them before this.

use crate::{folders, version};
use std::path::Path;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::core::{Error, Result};
use youmo_win_common::engine::ENGINE;
use youmo_win_common::registry::{Key, View};
use youmo_win_common::{diag, installed, task, tip};

/// The line in the system's list of programs.
pub const PROGRAMS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
pub const PROGRAM: &str = "Youmo";

/// The lowest version that may be installed after this one: raised where an older one would not read what this one
/// leaves, or would bring back a fault this one fixed. An older one's text service would work in the sign-in screen, as its
/// installer leaves the category it is let in by.
const FLOOR: &str = SECURE_SINCE;
// the first whose text service does nothing in the sign-in screen
const SECURE_SINCE: &str = "0.8.1-test.11";
const PROFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";

const ICON: &[u8] = include_bytes!("../../tsf-win/icon.ico");

/// Why it was not installed, each with the installer's words for it.
pub enum Failed {
    /// The task scheduler does not answer, and nothing would start the engine.
    NoScheduler,
    /// A newer build that set a floor is installed.
    BelowFloor,
    /// The tasks' folder is another user's, and stays so.
    Taken,
    Other(Error),
}

impl From<Error> for Failed {
    fn from(e: Error) -> Failed {
        Failed::Other(e)
    }
}

pub fn install() -> std::result::Result<(), Failed> {
    let own = folders::own()?;
    let root = folders::root()?;
    let ours = version::numbers(env!("CARGO_PKG_VERSION")).ok_or(Error::empty())?;
    if installed::floor().is_some_and(|(floor, _)| ours < floor) {
        return Err(Failed::BelowFloor);
    }
    // before anything is changed: without it no engine would start
    task::make_folder().map_err(|e| if e.code() == task::TAKEN { Failed::Taken } else { Failed::NoScheduler })?;
    // one place for all builds: until the user signs out the task bar takes it from where it was as they signed in
    let icon = folders::icon(&root);
    if std::fs::read(&icon).ok().as_deref() != Some(ICON) {
        std::fs::write(&icon, ICON).map_err(Error::from)?;
    }
    let before = installed::folder().filter(|b| b.join(ENGINE).is_file());
    let listed = Key::open(HKEY_LOCAL_MACHINE, &format!(r"{PROGRAMS}\{PROGRAM}"), View::Bits64)
        .ok()
        .and_then(|k| k.text("DisplayVersion"));
    let put = put_in(&own, &icon, env!("CARGO_PKG_VERSION"), true);
    diag::note(|| format!("{} put in: {put:?}, before {before:?}", own.display()));
    if let Err(e) = put {
        // what was in use is again, or nothing points into the folder the installer then deletes
        match (&before, &listed) {
            (Some(before), Some(listed)) => drop(put_in(before, &icon, listed, is_secure(listed))),
            _ => taken_out(),
        }
        return Err(e.into());
    }
    // once it is in use: a build put back after a failure keeps the floor it was installed under
    let floor = (version::numbers(FLOOR).ok_or(Error::empty())?, FLOOR.to_owned());
    let (numbers, name) = installed::floor().filter(|old| old.0 > floor.0).unwrap_or(floor);
    installed::set_floor(numbers, &name)?;
    folders::sweep(&root, Some(&own));
    Ok(())
}

// Whether the text service of the build `version` may be let into the sign-in screen.
fn is_secure(version: &str) -> bool {
    version::numbers(version).is_some_and(|v| version::numbers(SECURE_SINCE).is_some_and(|since| v >= since))
}

// `version`: the build's, for the system's list of programs; `secure`: as [is_secure]
fn put_in(own: &Path, icon: &Path, version: &str, secure: bool) -> Result<()> {
    let (dll, dll_x86) = (own.join("youmo_tip.dll"), own.join("youmo_tip_x86.dll"));
    tip::register(&[(View::Bits64, &dll), (View::Bits32, &dll_x86)], icon, secure)?;
    list(own, icon, version)?;
    let engine = own.join(ENGINE);
    let had = task::users()?;
    // Every user of the machine has a task the installer made, so that no other can take its name first. One who had none
    // has not taken the input method yet: theirs starts the engine only where a program asks.
    let mut users = profiles();
    users.extend(had.iter().cloned());
    users.sort();
    users.dedup();
    for user in &users {
        let at_logon = had.contains(user) && task::engine_of(user).is_none_or(|(_, at_logon)| at_logon);
        let made = task::make_fresh(user, &engine, at_logon);
        diag::note(|| format!("task of {user}: at logon {at_logon}, {made:?}"));
    }
    // last: the engines of the build before end now, and what starts them next has to start this one
    installed::tell(&own.to_string_lossy())
}

fn taken_out() {
    let _ = tip::unregister(&[View::Bits64, View::Bits32]);
    let _ = Key::open_to_change(HKEY_LOCAL_MACHINE, PROGRAMS, View::Bits64).and_then(|k| k.delete(PROGRAM));
    let _ = installed::forget();
}

// the users who have signed in to this machine
fn profiles() -> Vec<String> {
    let keys = Key::open(HKEY_LOCAL_MACHINE, PROFILES, View::Bits64).map(|k| k.keys()).unwrap_or_default();
    keys.into_iter().filter(|sid| task::ordinary(sid)).collect()
}

fn list(own: &Path, icon: &Path, version: &str) -> Result<()> {
    let key = Key::create(HKEY_LOCAL_MACHINE, &format!(r"{PROGRAMS}\{PROGRAM}"), View::Bits64)?;
    let uninstall = format!("\"{}\" uninstall", own.join("youmo-setup.exe").display());
    for (name, value) in [
        ("DisplayName", tip::NAME),
        ("DisplayVersion", version),
        ("Publisher", "youmo-ime"),
        ("DisplayIcon", &icon.to_string_lossy()),
        ("InstallLocation", &own.to_string_lossy()),
        ("URLInfoAbout", "https://github.com/Sraw/youmo-ime"),
        ("QuietUninstallString", &format!("{uninstall} quiet")),
        ("UninstallString", &uninstall),
    ] {
        key.set_text(name, value)?;
    }
    key.set_number("EstimatedSize", (folders::size(own) >> 10) as u32)?;
    key.set_number("NoModify", 1)?;
    key.set_number("NoRepair", 1)
}

#[cfg(test)]
mod tests {
    use super::is_secure;

    #[test]
    fn a_build_put_back_is_let_into_the_sign_in_screen_only_where_it_does_nothing_there() {
        for (version, secure) in
            [("0.8.0", false), ("0.8.1-test.10", false), ("0.8.1-test.11", true), ("0.8.1", true), ("?", false)]
        {
            assert_eq!(is_secure(version), secure, "{version}");
        }
    }
}
