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
#[cfg(windows)]
mod uninstall;
#[cfg(windows)]
mod user;

#[cfg(windows)]
fn main() {
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
    // SAFETY: this thread's, for as long as the process lives.
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
    let words: Vec<String> = std::env::args().skip(1).collect();
    let done = match words.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["install"] => install::install(),
        ["settings"] => user::settings("", None).map(|_| ()),
        ["uninstall"] => uninstall::uninstall(false),
        ["uninstall", "quiet"] => uninstall::uninstall(true),
        _ => std::process::exit(2),
    };
    std::process::exit(done.err().map_or(0, |e| e.code().0));
}
