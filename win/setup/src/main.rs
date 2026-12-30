//! What the installer does on the machine, with an administrator's rights. What is the user's own (the list of input methods,
//! the engine's task, the words) is the settings program's, run as the user.
//!
//! `youmo-setup install`            the build in this program's folder is the one in use from now on
//! `youmo-setup settings`           opens the settings, as the user whose desktop this is
//! `youmo-setup uninstall [quiet]`  asks, then takes all of it out; quiet: the user's words stay
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
mod folders;
#[cfg(windows)]
mod install;
#[cfg_attr(not(windows), allow(dead_code))]
mod order;
#[cfg(windows)]
mod uninstall;
#[cfg(windows)]
mod user;
#[cfg_attr(not(windows), allow(dead_code))]
mod version;

#[cfg(windows)]
fn main() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: this thread's, for as long as the process lives.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let words: Vec<String> = std::env::args().skip(1).collect();
    // beside the builds, where only administrators write
    if let Ok(root) = folders::root() {
        youmo_win_common::diag::begin_in(&root.join(folders::LOGS), "setup", true);
    }
    youmo_win_common::diag::note(|| format!("youmo-setup {} {words:?}", env!("CARGO_PKG_VERSION")));
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        // the installer has words for these
        ["install"] => match install::install() {
            Ok(()) => Ok(()),
            Err(install::Failed::NoScheduler) => {
                youmo_win_common::diag::note(|| "the task scheduler does not answer".into());
                std::process::exit(3)
            }
            Err(install::Failed::BelowFloor) => {
                youmo_win_common::diag::note(|| "below the floor".into());
                std::process::exit(4)
            }
            Err(install::Failed::Taken) => {
                youmo_win_common::diag::note(|| "the tasks' folder is another user's".into());
                std::process::exit(5)
            }
            Err(install::Failed::Other(e)) => Err(e),
        },
        ["settings"] => user::settings("", None).map(|_| ()),
        ["uninstall"] => uninstall::uninstall(false),
        ["uninstall", "quiet"] => uninstall::uninstall(true),
        _ => std::process::exit(2),
    };
    youmo_win_common::diag::note(|| format!("done: {done:?}"));
    std::process::exit(done.err().map_or(0, |e| failure(e.code())));
}

// 0 is success to the installer, and the error of a call that gave nothing has that code too.
#[cfg(windows)]
fn failure(code: windows::core::HRESULT) -> i32 {
    if code.is_ok() { windows::Win32::Foundation::E_FAIL.0 } else { code.0 }
}

#[cfg(all(test, windows))]
mod tests {
    use windows::Win32::Foundation::{E_ACCESSDENIED, E_FAIL};

    #[test]
    fn a_failure_never_ends_as_a_success() {
        assert_eq!(super::failure(windows::core::Error::empty().code()), E_FAIL.0);
        assert_eq!(super::failure(E_ACCESSDENIED), E_ACCESSDENIED.0);
    }
}
