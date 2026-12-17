//! A build put in use. Its files are all there by then, and nothing points to them before this.

use crate::folders;
use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
use windows::core::Result;
use youmo_win_common::engine::ENGINE;
use youmo_win_common::registry::{Key, View};
use youmo_win_common::{installed, task, tip};

/// The line in the system's list of programs.
pub const PROGRAMS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
pub const PROGRAM: &str = "Youmo";

pub fn install() -> Result<()> {
    let own = folders::own()?;
    let (dll, dll_x86) = (own.join("youmo_tip.dll"), own.join("youmo_tip_x86.dll"));
    let root = folders::root()?;
    // one place for all builds: until the user signs out the task bar takes it from where it was as they signed in
    let icon = folders::icon(&root);
    std::fs::write(&icon, include_bytes!("../../tsf-win/icon.ico"))?;
    tip::register(&[(View::Bits64, &dll), (View::Bits32, &dll_x86)], &icon)?;
    list(&own, &icon)?;
    task::make_folder()?;
    let engine = own.join(ENGINE);
    for user in task::users()? {
        // one whose user is gone
        let _ = task::make(&user, &engine);
    }
    // last: the engines of the build before end now, and what starts them next has to start this one
    installed::tell(&own.to_string_lossy())?;
    folders::sweep(&root, Some(&own));
    Ok(())
}

fn list(own: &std::path::Path, icon: &std::path::Path) -> Result<()> {
    let key = Key::create(HKEY_LOCAL_MACHINE, &format!(r"{PROGRAMS}\{PROGRAM}"), View::Bits64)?;
    let uninstall = format!("\"{}\" uninstall", own.join("youmo-setup.exe").display());
    for (name, value) in [
        ("DisplayName", tip::NAME),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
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
