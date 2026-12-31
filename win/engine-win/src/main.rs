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
mod clipboard;
#[cfg(windows)]
mod front;
#[cfg(windows)]
mod job;
#[cfg(windows)]
mod listen;
#[cfg(windows)]
mod manage;
#[cfg(windows)]
mod server;
#[cfg(any(windows, test))]
mod within;

#[cfg(windows)]
fn main() {
    youmo_win_common::report_no_heap();
    if youmo_win_common::who::service() {
        std::process::exit(1);
    }
    youmo_win_common::diag::begin("engine", true);
    if youmo_win_common::who::raised() {
        youmo_win_common::who::say(
            "请不要用管理员身份运行输入法的引擎：它会自己启动，不用打开。\n\nDo not run the input method's engine as an administrator: it starts by itself.",
        );
        std::process::exit(1);
    }
    let mut arguments = std::env::args_os().skip(1);
    let (mut data, mut log) = (None, None);
    while let Some(name) = arguments.next() {
        match name.to_str() {
            Some("--data") => data = arguments.next().map(std::path::PathBuf::from),
            Some("--log") if cfg!(feature = "log") || youmo_win_common::diag::ON => log = arguments.next(),
            _ => std::process::exit(2),
        }
    }
    let local = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from);
    let Some(data) = data.or_else(|| Some(local?.join("Youmo"))) else { std::process::exit(2) };
    // It reads there after it has begun too. The starter holds the folder as well, but may be ended alone.
    use youmo_win_common::{held::Held, installed};
    let held = installed::own().filter(|own| installed::is_build(own)).map(|own| {
        let folder = [Held::folder(&own), Held::file(&own.join(youmo_win_common::engine::ENGINE))];
        // what is to have the microphone
        let voice = own.join(server::VOICE);
        let voice = voice.is_file().then(|| Held::file(&voice).and_then(Held::administrators));
        for (held, what) in folder.iter().chain(&voice).zip(["folder", "file", "listener"]) {
            if let Err(e) = held {
                youmo_win_common::diag::note(|| format!("its own {what} is not held: {e}"));
            }
        }
        (folder, voice)
    });
    let listens = held.as_ref().is_some_and(|(f, v)| f.iter().all(Result::is_ok) && matches!(v, Some(Ok(_))));
    std::process::exit(server::run(&data, log.map(Into::into), listens));
}
