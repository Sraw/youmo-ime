//! `youmo-start engine` and `youmo-start settings [word…]`: the program of this build, from the folder the user chose for
//! it. The folders above that one may be a user's, who could put another in its place, and this runs as every user of the
//! computer: so the folder and the program are held and looked at first, and held for as long as the program runs.
//!
//! It ends with the program's exit code, and for the scheduler's task it is what runs: none is started beside it.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {
    eprintln!("Windows only");
    std::process::exit(2);
}

#[cfg(windows)]
fn main() {
    use youmo_win_common::{diag, who};
    if who::service() {
        std::process::exit(1);
    }
    let mut words = std::env::args_os().skip(1);
    let what = words.next().and_then(|w| w.into_string().ok()).unwrap_or_default();
    let words: Vec<_> = words.collect();
    if who::raised() {
        if what == "settings" {
            who::say(
                "请不要用管理员身份打开设置：直接从开始菜单或「中」的菜单打开。\n\nDo not open the settings as an administrator: open them from the Start menu or the input method's own menu.",
            );
        }
        std::process::exit(1);
    }
    diag::begin("start", false);
    let ended = run(&what, &words);
    if let Err(e) = &ended {
        diag::note(|| format!("{what} is not started: {e}"));
    }
    std::process::exit(ended.unwrap_or(1));
}

#[cfg(windows)]
fn run(what: &str, words: &[std::ffi::OsString]) -> windows::core::Result<i32> {
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    use youmo_win_common::engine::{ENGINE, refused};
    use youmo_win_common::held::Held;
    use youmo_win_common::installed;
    let program = match what {
        "engine" => ENGINE,
        "settings" => installed::SETTINGS,
        _ => return Err(refused()),
    };
    let own = installed::own().ok_or_else(refused)?;
    let build = own.file_name().and_then(|n| n.to_str()).ok_or_else(refused)?;
    let place = installed::place_of(build).unwrap_or_else(|| own.clone());
    let file = place.join(program);
    // this program's own folder is as safe as this program
    let _held = if place.as_os_str().eq_ignore_ascii_case(own.as_os_str()) {
        None
    } else {
        Some((Held::folder(&place)?.administrators()?, Held::file(&file)?.administrators()?))
    };
    let mut child = std::process::Command::new(&file).args(words).spawn()?;
    // passed on, where this program was let come to the front
    // SAFETY: a process's number.
    let _ = unsafe { AllowSetForegroundWindow(child.id()) };
    Ok(child.wait()?.code().unwrap_or(1))
}
