//! The engine's process: one for a user's session, started by a scheduled task, never by the programs it types for.
//! Each connection has a thread that reads and writes; one thread has the engine.
//!
//! `youmo-engine [--pack <file>] [--log <file>]`: the text pack, else `%LOCALAPPDATA%\Youmo\packs\text.youmopack`;
//! the log, which only a build with the feature `log` keeps, takes times only, never what is typed.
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
mod server;

#[cfg(windows)]
fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let (mut pack, mut log) = (None, None);
    while let Some(name) = arguments.next() {
        match name.to_str() {
            Some("--pack") => pack = arguments.next(),
            Some("--log") if cfg!(feature = "log") => log = arguments.next(),
            _ => std::process::exit(2),
        }
    }
    let data = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let pack = pack.map(Into::into).or_else(|| Some(data?.join(r"Youmo\packs\text.youmopack")));
    let Some(pack) = pack else { std::process::exit(2) };
    std::process::exit(server::run(&pack, log.map(Into::into)));
}
