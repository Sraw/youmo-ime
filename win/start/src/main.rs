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
        // the engine is tried again each minute, and the installer's own words for the settings have nobody waiting for a box
        let asked = !words.first().is_some_and(|w| w == "leave" || w == "arrive");
        if what == "settings" && asked {
            who::say(
                "打不开设置：没找到幽默输入法的文件，或者它们被改动过。装它的硬盘没接上的话，接上再打开；还不行就重新运行安装程序。\n\nThe settings cannot be opened: the input method's files are not there, or were changed. If the disk they are on is not connected, connect it; otherwise run the installer again.",
            );
        }
    }
    std::process::exit(ended.unwrap_or(1));
}

#[cfg(windows)]
fn run(what: &str, words: &[std::ffi::OsString]) -> windows::core::Result<i32> {
    use std::time::{Duration, Instant};
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    use youmo_win_common::engine::{ENGINE, refused};
    use youmo_win_common::held::Held;
    use youmo_win_common::installed;
    const PASSES: Duration = Duration::from_secs(2);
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
        let folder = Held::folder(&place)?.administrators()?;
        // another disk under the same letter may have a folder that looks the same
        if installed::volume_of(build).is_none_or(|v| !folder.on_volume().is_ok_and(|on| on.eq_ignore_ascii_case(&v))) {
            return Err(refused());
        }
        Some((folder, Held::file(&file)?.administrators()?))
    };
    let mut child = std::process::Command::new(&file).args(words).spawn()?;
    // passed on once this program has been let come to the front itself, which may be a moment after it began
    let since = Instant::now();
    // SAFETY: a process's number.
    while unsafe { AllowSetForegroundWindow(child.id()) }.is_err() && since.elapsed() < PASSES {
        if let Some(ended) = child.try_wait()? {
            return Ok(ended.code().unwrap_or(1));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(child.wait()?.code().unwrap_or(1))
}
