//! A build put in use. Its files are all there by then, and nothing points to them before this.

use crate::order::{self, Build, FLOOR};
use crate::{files, folders, installed_name, version};
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;
use windows::Win32::Foundation::{ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL};
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::core::{Error, Result};
use youmo_win_common::engine::ENGINE;
use youmo_win_common::installed::STARTER;
use youmo_win_common::registry::{Key, View};
use youmo_win_common::{diag, installed, task, tip};

/// The line in the system's list of programs.
pub const PROGRAMS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
pub const PROGRAM: &str = "Youmo";

const PROFILES: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\ProfileList";

// A scheduler that is stopped says so at once; one that hangs says nothing, and who waits for it would for good.
pub const ANSWERS: Duration = Duration::from_secs(60);

const ICON: &[u8] = include_bytes!("../../tsf-win/icon.ico");

/// Why it was not installed, each with the installer's words for it.
pub enum Failed {
    /// The task scheduler does not answer, and nothing would start the engine.
    NoScheduler,
    /// A newer build that set a floor is installed.
    BelowFloor,
    /// The tasks' folder is another user's, and stays so.
    Taken,
    /// The disk is full.
    Full,
    Other(Error),
}

impl From<Error> for Failed {
    fn from(e: Error) -> Failed {
        let full = [ERROR_DISK_FULL, ERROR_HANDLE_DISK_FULL].iter().any(|f| f.to_hresult() == e.code());
        if full { Failed::Full } else { Failed::Other(e) }
    }
}

/// `pack`: the name of the text pack that came with it.
pub fn install(pack: Option<&str>) -> std::result::Result<(), Failed> {
    let own = folders::own()?;
    let root = folders::root()?;
    // this goes on where the installer is ended: another one waits for it
    let _busy = files::Lock::busy()?;
    let ours = version::numbers(env!("CARGO_PKG_VERSION")).ok_or(Error::empty())?;
    if installed::floor().is_some_and(|(floor, _)| ours < floor) {
        return Err(Failed::BelowFloor);
    }
    // before anything is changed: without it no engine would start
    let made = in_time(ANSWERS, task::make_folder).ok_or(Failed::NoScheduler)?;
    made.map_err(|e| if e.code() == task::TAKEN { Failed::Taken } else { Failed::NoScheduler })?;
    // one place for all builds: until the user signs out the task bar takes it from where it was as they signed in
    let icon = folders::icon(&root);
    folders::put_icon(&icon, ICON)?;
    // the build in use, wherever its engine is
    let before = installed::folder().and_then(|b| Build::of(&b)).filter(|b| {
        // written down, it is one also while its drive is away
        let placed = installed_name(&b.folder).is_ok_and(|name| installed::place_of(&name).is_some());
        placed || b.folder.join(ENGINE).is_file()
    });
    let name_before = before.as_ref().and_then(|b| installed_name(&b.folder).ok());
    // held till all of it is done
    let _place = files::finish(&own, pack, name_before.as_deref())?;
    let build = Build { folder: own.clone(), version: env!("CARGO_PKG_VERSION").to_owned() };
    let done = order::install(&mut Here { icon: &icon }, &build, before.as_ref());
    // the files of the build before go next, and a power cut must not bring back what points to them
    let kept = done.is_ok().then(installed::flush);
    diag::note(|| format!("{} installed: {done:?}, on the disk: {kept:?}, before {before:?}", own.display()));
    Ok(done?)
}

/// None: `work` is not done yet, and goes on until this program ends.
pub fn in_time<T: Send + 'static>(longest: Duration, work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (tell, told) = mpsc::channel();
    std::thread::spawn(move || tell.send(work()));
    told.recv_timeout(longest).ok()
}

/// This machine.
pub struct Here<'a> {
    pub icon: &'a Path,
}

impl order::Machine for Here<'_> {
    type Error = Error;

    fn point(&mut self, to: &Build) -> Result<()> {
        let (dll, dll_x86) = (to.folder.join("youmo_tip.dll"), to.folder.join("youmo_tip_x86.dll"));
        tip::register(&[(View::Bits64, &dll), (View::Bits32, &dll_x86)], self.icon)
    }

    fn list(&mut self, build: &Build) -> Result<()> {
        list(&build.folder, self.icon, &build.version)
    }

    fn unlist(&mut self) -> Result<()> {
        Key::open_to_change(HKEY_LOCAL_MACHINE, PROGRAMS, View::Bits64)?.delete(PROGRAM)
    }

    fn tasks(&mut self, of: &Build) -> Result<()> {
        // a build before the starter has its engine run itself, which takes no words
        let starter = of.folder.join(STARTER);
        tasks(&if starter.is_file() { starter } else { of.folder.join(ENGINE) })
    }

    fn tell(&mut self, build: &Build) -> Result<()> {
        // the build before ends with this: not for one that has lost its engine since it was looked at
        let place = installed_name(&build.folder).ok().and_then(|name| installed::place_of(&name));
        if folders::own().is_ok_and(|own| own == build.folder)
            && !place.as_ref().unwrap_or(&build.folder).join(ENGINE).is_file()
        {
            return Err(Error::empty());
        }
        installed::tell(&build.folder.to_string_lossy())
    }

    fn leave(&mut self) -> Result<()> {
        installed::leave()
    }

    fn floor(&mut self) -> Option<[u32; 4]> {
        installed::floor().map(|f| f.0)
    }

    fn raise_floor(&mut self) -> Result<()> {
        let floor = (version::numbers(FLOOR).ok_or(Error::empty())?, FLOOR.to_owned());
        let (numbers, name) = installed::floor().filter(|old| old.0 > floor.0).unwrap_or(floor);
        let raised = installed::set_floor(numbers, &name);
        diag::note(|| format!("floor {name}: {raised:?}"));
        raised
    }

    fn forget(&mut self) -> Result<()> {
        installed::forget()
    }

    fn let_in(&mut self) -> Result<()> {
        let let_in = tip::let_in();
        diag::note(|| format!("let into the sign-in screen: {let_in:?}, listed there: {:?}", tip::is_let_in()));
        let_in
    }

    fn keep_out(&mut self) -> Result<()> {
        let kept = tip::keep_out();
        diag::note(|| format!("kept out of the sign-in screen: {kept:?}"));
        kept
    }

    fn is_let_in(&mut self) -> bool {
        tip::is_let_in().unwrap_or(false)
    }

    fn unregister(&mut self) -> Result<()> {
        let unregistered = tip::unregister(&[View::Bits64, View::Bits32]);
        diag::note(|| format!("registration: {unregistered:?}"));
        unregistered
    }
}

fn tasks(starter: &Path) -> Result<()> {
    let had = task::users()?;
    // Every user of the machine has a task the installer made, so that no other can take its name first. One who had none
    // has not taken the input method yet: theirs starts the engine only where a program asks.
    let mut users = profiles();
    users.extend(had.iter().cloned());
    users.sort();
    users.dedup();
    for user in &users {
        let at_logon = had.contains(user) && task::starter_of(user).is_none_or(|(_, at_logon)| at_logon);
        let made = task::make_fresh(user, starter, at_logon);
        diag::note(|| format!("task of {user}: at logon {at_logon}, {made:?}"));
    }
    Ok(())
}

// the users who have signed in to this machine
fn profiles() -> Vec<String> {
    let keys = Key::open(HKEY_LOCAL_MACHINE, PROFILES, View::Bits64).map(|k| k.keys()).unwrap_or_default();
    keys.into_iter().filter(|sid| task::ordinary(sid)).collect()
}

fn list(own: &Path, icon: &Path, version: &str) -> Result<()> {
    let key = Key::create(HKEY_LOCAL_MACHINE, &format!(r"{PROGRAMS}\{PROGRAM}"), View::Bits64)?;
    let place = installed_name(own).ok().and_then(|name| installed::place_of(&name)).unwrap_or_else(|| own.to_owned());
    let uninstall = format!("\"{}\" uninstall", own.join("youmo-setup.exe").display());
    for (name, value) in [
        ("DisplayName", tip::NAME),
        ("DisplayVersion", version),
        ("Publisher", "youmo-ime"),
        ("DisplayIcon", &icon.to_string_lossy()),
        ("InstallLocation", &place.to_string_lossy()),
        ("URLInfoAbout", "https://github.com/Sraw/youmo-ime"),
        ("QuietUninstallString", &format!("{uninstall} quiet")),
        ("UninstallString", &uninstall),
    ] {
        key.set_text(name, value)?;
    }
    key.set_number("EstimatedSize", (files::size(own) >> 10) as u32)?;
    key.set_number("NoModify", 1)?;
    key.set_number("NoRepair", 1)
}

#[cfg(test)]
mod tests {
    use super::in_time;
    use std::time::{Duration, Instant};

    #[test]
    fn what_never_answers_is_waited_for_no_longer_than_it_may_be() {
        assert_eq!(in_time(Duration::from_secs(20), || 7), Some(7));
        let since = Instant::now();
        assert_eq!(in_time(Duration::from_millis(50), || std::thread::sleep(Duration::from_secs(20))), None);
        assert!(since.elapsed() < Duration::from_secs(10));
    }
}
