//! The settings program. The page in its window asks the engine's process for everything, through [engine]: this one
//! opens no engine, writes none of the user's data, and connects to nothing. On Windows (macOS: [mac]):
//!
//! `youmo-settings [home|quick|add]`: the page to begin with; a second one brings the first to the front and ends.
//! `youmo-settings leave [forget]`: for the uninstaller, no window: the input method out of the user's list, and all the
//! user's data deleted.
//! `youmo-settings arrive`: for the installer, no window: what each start does first, the input method in the user's list
//! and the engine running.
//! `youmo-settings diagnosis`: a test build's logs and state into a zip on the desktop, no window but a box.
#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(any(windows, target_os = "macos")))]
fn main() {
    eprintln!("Windows and macOS only");
    std::process::exit(2);
}

#[cfg(target_os = "macos")]
fn main() {
    mac::main();
}

#[cfg(windows)]
mod alone;
#[cfg(windows)]
mod diagnosis;
#[cfg(windows)]
mod engine;
#[cfg(windows)]
mod files;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod user;
#[cfg(windows)]
mod window;

#[cfg(windows)]
fn main() {
    youmo_win_common::report_no_heap();
    // no program of the system's: its file windows and browser would be too
    if youmo_win_common::who::service() {
        std::process::exit(1);
    }
    let words: Vec<String> = std::env::args().skip(1).collect();
    // any program of the user's can name by them what the browser loads, and open it to others
    let of_browser = std::env::vars_os().filter(|(name, _)| {
        name.to_string_lossy()
            .to_ascii_uppercase()
            .starts_with("WEBVIEW2_")
    });
    for (name, _) in of_browser.collect::<Vec<_>>() {
        // SAFETY: no other thread yet.
        unsafe { std::env::remove_var(name) };
    }
    if youmo_win_common::who::raised() {
        youmo_win_common::who::say(
            "请不要用管理员身份打开设置：直接从开始菜单或「中」的菜单打开。\n\nDo not open the settings as an administrator: open them from the Start menu or the input method's own menu.",
        );
        return;
    }
    youmo_win_common::diag::begin("settings", true);
    youmo_win_common::diag::note(|| format!("start {} {words:?}", env!("CARGO_PKG_VERSION")));
    if words.first().is_some_and(|w| w == "diagnosis") && youmo_win_common::diag::ON {
        return window::exported(diagnosis::export(&engine::Engine::default()));
    }
    if words.first().is_some_and(|w| w == "leave") {
        // the folder by the system's word, not by a variable any of the user's programs may set
        let local = system::known(&windows::Win32::UI::Shell::FOLDERID_LocalAppData);
        let Some(data) = local.map(|l| l.join("Youmo")) else {
            std::process::exit(2)
        };
        let left = user::leave(&data, words.get(1).is_some_and(|w| w == "forget"));
        std::process::exit(if left {
            youmo_win_common::task::LEFT
        } else {
            1
        });
    }
    let local = std::env::var_os("LOCALAPPDATA").filter(|l| !l.is_empty());
    let Some(data) = local.map(|l| std::path::PathBuf::from(l).join("Youmo")) else {
        std::process::exit(2)
    };
    // of a build that another was installed in place of, or that is uninstalled
    youmo_win_common::installed::when_replaced(|| std::process::exit(0));
    user::arrive();
    if words.first().is_some_and(|w| w == "arrive") {
        return;
    }
    let asked = words.first().map(String::as_str);
    let page = alone::PAGES
        .into_iter()
        .find(|p| Some(*p) == asked)
        .unwrap_or(alone::PAGES[0]);
    // the first one shows the page
    let Some(alone) = alone::begin(&data, page) else {
        return;
    };
    window::run(page, alone, &data);
}
