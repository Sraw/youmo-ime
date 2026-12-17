//! The engine's process: one for a user's session, started by a scheduled task, never by the programs it types for.
//! Each connection has a thread that reads and writes; one thread has the engine. With no text pack it still runs, for
//! the settings program to put one in.
//!
//! `youmo-engine [--data <folder>] [--log <file>]`: where the pack, the learning and the settings are, else
//! `%LOCALAPPDATA%\Youmo`; the log, which only a build with the feature `log` keeps, takes times only, never what is
//! typed.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
mod front;
#[cfg(windows)]
mod listen;
#[cfg(windows)]
mod manage;
#[cfg(windows)]
mod server;

#[cfg(windows)]
fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let (mut data, mut log) = (None, None);
    while let Some(name) = arguments.next() {
        match name.to_str() {
            Some("--data") => data = arguments.next().map(std::path::PathBuf::from),
            Some("--log") if cfg!(feature = "log") => log = arguments.next(),
            _ => std::process::exit(2),
        }
    }
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let Some(data) = data.or_else(|| Some(local?.join("Youmo"))) else { std::process::exit(2) };
    std::process::exit(server::run(&data, log.map(Into::into)));
}
