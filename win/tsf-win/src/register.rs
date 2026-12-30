//! regsvr32's way to register this DLL, for a dev build and CI; the installer's program does it itself.

use crate::{guard, module};
use std::path::{Path, PathBuf};
use windows::core::{HRESULT, Result};
use youmo_win_common::registry::View;
use youmo_win_common::tip;
pub use youmo_win_common::tip::SERVICE;

// The file programs are to load. On Windows on ARM that is one that only passes on to the DLL of the program's kind
// (win/tools/arm64x.py), and this is one of those beside it.
fn server(own: &Path) -> PathBuf {
    let kind = |name: &str| Some(format!("{}.dll", name.strip_suffix("_arm64").or(name.strip_suffix("_x64"))?));
    let passes_on = own.file_stem().and_then(|n| n.to_str()).and_then(kind).map(|name| own.with_file_name(name));
    passes_on.filter(|p| p.exists()).unwrap_or_else(|| own.to_owned())
}

// regsvr32 has COM ready
fn register() -> Result<()> {
    let own = module::path()?;
    tip::register(&[(View::Own, &server(&own))], &own)?;
    tip::let_in()
}

// Left alone where a newer build has registered: a build is put in before the last is taken out, so that the input method
// is never gone in between.
fn unregister() -> Result<()> {
    let own = server(&module::path()?);
    if tip::registered(View::Own).is_some_and(|r| !r.as_os_str().eq_ignore_ascii_case(own.as_os_str())) {
        return Ok(());
    }
    tip::unregister(&[View::Own])
}

#[unsafe(no_mangle)]
extern "system" fn DllRegisterServer() -> HRESULT {
    guard(register).into()
}

#[unsafe(no_mangle)]
extern "system" fn DllUnregisterServer() -> HRESULT {
    guard(unregister).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_registered_is_the_file_that_passes_on_where_there_is_one() {
        let folder = std::env::temp_dir().join(format!("youmo-tip-server-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let at = |name: &str| folder.join(name);
        assert_eq!(server(&at("youmo_tip_arm64.dll")), at("youmo_tip_arm64.dll"));
        std::fs::write(at("youmo_tip.dll"), "").unwrap();
        for (own, registered) in [
            ("youmo_tip.dll", "youmo_tip.dll"),
            ("youmo_tip_arm64.dll", "youmo_tip.dll"),
            ("youmo_tip_x64.dll", "youmo_tip.dll"),
            ("youmo_tip_x86.dll", "youmo_tip_x86.dll"),
        ] {
            assert_eq!(server(&at(own)), at(registered), "{own}");
        }
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
