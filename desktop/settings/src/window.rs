//! The window, and what its page may ask of this program.

use crate::alone::Alone;
use crate::engine::Engine;
use crate::{files, system};
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::sleep;
use std::time::Duration;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, State, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOTOWNER, GetAncestor, GetForegroundWindow, IDOK, IsWindow, MB_ICONERROR,
    MB_ICONINFORMATION, MB_OK, MB_OKCANCEL, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW,
};
use windows::core::{HSTRING, w};
use youmo_settings::front::{Looks, Next, came};
use youmo_settings::{downloads, first::First, kinds};
use youmo_win_common::{diag, installed, label};

const MAIN: &str = "main";
// where Tauri serves the page from
const HOST: &str = "tauri.localhost";
const BROWSER_PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/consumer/";
// What the browser would fetch by itself is off, and no name is looked up but those served from this program.
const ARGUMENTS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection \
    --disable-background-networking --disable-component-update --disable-domain-reliability --no-pings \
    --host-resolver-rules=\"MAP * ~NOTFOUND, EXCLUDE *.localhost\"";

const GLANCE: Duration = Duration::from_millis(50);
// before the first look
const GLANCES: u32 = 6;
const LOOK_AGAIN: Duration = Duration::from_millis(300);
// longer than a shortcut is held
const LOOKS: u32 = 10;

/// One request to the engine, and its answer. A file is picked by [file] alone.
#[tauri::command(async)]
fn ask(engine: State<'_, Engine>, request: Json) -> Json {
    if kinds::names_one(&request) {
        return json!({"error": "asked"});
    }
    engine.ask(&request)
}

/// The user picks a file in Windows' dialog, and the engine is asked about it.
#[tauri::command(async)]
fn file(
    engine: State<'_, Engine>,
    window: WebviewWindow,
    what: String,
    title: String,
    date: String,
) -> Json {
    // another version's handle type
    let owner = window.hwnd().map(|h| HWND(h.0)).unwrap_or_default();
    match files::pick(owner, &what, &title, &date) {
        Some(Ok(request)) => {
            // the page says what goes on only from here: the dialog was over it till now
            let _ = window.eval("window.dispatchEvent(new Event('picked'))");
            engine.ask(&request)
        }
        Some(Err(none)) => none,
        None => json!({"error": "asked"}),
    }
}

/// What Windows says: whether the input method is installed and on, and this program's own state.
#[tauri::command(async)]
fn system(first: State<'_, First>) -> Json {
    let on = system::enabled();
    json!({
        "installed": on.is_some(), "enabled": on == Some(true), "locale": system::locale(), "page": first.page(),
        "build": env!("CARGO_PKG_VERSION"), "diag": youmo_win_common::diag::ON,
        "platform": "windows", "licenses": licences_file()
    })
}

// a build not from the installer has none
fn licences_file() -> Option<PathBuf> {
    installed::own()
        .map(|own| own.join("licenses.txt"))
        .filter(|file| file.is_file())
}

/// The file of what the program holds of others', in what the user reads texts with.
#[tauri::command(async)]
fn licenses() -> Json {
    let opened = licences_file()
        .ok_or_else(|| "licenses.txt".to_owned())
        .and_then(|file| {
            Command::new("explorer.exe")
                .arg(file)
                .spawn()
                .map_err(|e| e.to_string())
        });
    match opened {
        Ok(_) => json!({}),
        Err(why) => json!({"error": "io", "why": why}),
    }
}

/// A test build's logs and state into a zip on the desktop; its name, or the error.
#[tauri::command(async)]
fn diagnosis(engine: State<'_, Engine>) -> Json {
    // a test build's alone; a release's page has no button, and the call is refused all the same
    if !youmo_win_common::diag::ON {
        return json!({"error": "diagnosis", "why": "not in this build"});
    }
    match crate::diagnosis::export(&engine) {
        Ok(path) => {
            let _ = Command::new("explorer.exe")
                .arg(format!("/select,{}", path.display()))
                .spawn();
            json!({"file": path.file_name().map(|n| n.to_string_lossy().into_owned())})
        }
        Err(e) => json!({"error": "diagnosis", "why": e}),
    }
}

/// Says in a box where the zip went, from the Start menu's line, with no window of the settings.
pub fn exported(made: Result<PathBuf, String>) {
    match made {
        Ok(path) => {
            let _ = Command::new("explorer.exe")
                .arg(format!("/select,{}", path.display()))
                .spawn();
            let text = format!(
                "诊断信息已保存到桌面：\n{}\n\n里面只有日志和这台电脑的设置情况，没有你打过的字和词库。",
                path.display()
            );
            let _ = say(&text, MB_ICONINFORMATION);
        }
        Err(e) => drop(say(&format!("诊断信息没有导出：{e}"), MB_ICONERROR)),
    }
}

#[tauri::command(async)]
fn enable() -> bool {
    // the profile says so a little after the call has come back
    let on = || {
        (0..30).any(|_| {
            system::enabled() == Some(true) || {
                sleep(Duration::from_millis(100));
                false
            }
        })
    };
    system::enable().is_ok() && on()
}

/// Where a pack is downloaded, in the user's browser.
#[tauri::command(async)]
fn download(from: String) -> Json {
    downloads::open(&from, system::browse)
}

#[tauri::command(async)]
fn languages() -> bool {
    system::open_languages()
}

pub fn run(page: &'static str, alone: Alone, data: &Path) {
    if tauri::webview_version().is_err() {
        return no_browser();
    }
    let browser = data.join(label::BROWSER);
    let _ = label::browsers(&browser);
    let built = tauri::Builder::default()
        .manage(Engine::default())
        .manage(First::new(page))
        .invoke_handler(tauri::generate_handler![
            ask, file, system, enable, languages, licenses, download, diagnosis
        ])
        .setup(|app| {
            open(app.handle(), browser)?;
            let handle = app.handle().clone();
            alone.listen(move |page| show(&handle, page));
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = built {
        no_window(&e.to_string());
    }
}

fn open(app: &AppHandle, data: PathBuf) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("幽默输入法设置")
        .inner_size(980.0, 700.0)
        .min_inner_size(720.0, 480.0)
        .center()
        // its fields then say they are private, and nothing typed in them is learned
        .incognito(true)
        .additional_browser_args(ARGUMENTS)
        .devtools(false)
        .on_navigation(|to| to.host_str() == Some(HOST))
        .visible(false)
        .on_page_load(|window, load| {
            if load.event() == PageLoadEvent::Finished {
                let _ = window.show();
                to_front(&window);
            }
        })
        .data_directory(data);
    let window = window.build()?;
    // what shows before the page has drawn
    let dark = matches!(window.theme(), Ok(Theme::Dark));
    let _ = window.set_background_color(Some(
        if dark {
            [0x15, 0x17, 0x1a, 255]
        } else {
            [0xf6, 0xf7, 0xf9, 255]
        }
        .into(),
    ));
    Ok(())
}

// asked for by another start of this program, `page` one of [crate::alone::PAGES]
fn show(app: &AppHandle, page: &'static str) -> bool {
    app.state::<First>().is(page);
    let window = app.get_webview_window(MAIN);
    diag::note(|| format!("asked for {page}, a window: {}", window.is_some()));
    let Some(window) = window else {
        return false;
    };
    let _ = window.unminimize();
    to_front(&window);
    // an open dialog of the page's keeps it where it is
    let _ = window.eval(format!(
        "window.dispatchEvent(new CustomEvent('page', {{detail: '{page}'}}))"
    ));
    true
}

// the window in front, or the one whose dialog it is
fn front() -> isize {
    // SAFETY: plain questions.
    unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) }.0 as isize
}

fn there(window: isize) -> bool {
    // SAFETY: a plain question, which takes any number.
    unsafe { IsWindow(Some(HWND(window as *mut _))) }.as_bool()
}

// Asked for more than once: any key pressed since this program was let come to the front takes the leave back, a held
// one's repeats too. Each asking that is refused presses Alt for the user, so none is made that may be spared.
fn to_front(window: &WebviewWindow) {
    let Ok(own) = window.hwnd().map(|own| own.0 as isize) else {
        return;
    };
    if front() != own {
        let _ = window.set_focus();
    }
    let window = window.clone();
    std::thread::spawn(move || {
        let at_once = came(own, GLANCES, || {
            sleep(GLANCE);
            front()
        });
        if at_once {
            return diag::note(|| "in front at once".into());
        }
        let mut looks = Looks::new(own);
        let end = (1..=LOOKS).find_map(|look| {
            if look > 1 {
                sleep(LOOK_AGAIN);
            }
            match looks.at(front(), there) {
                Next::There => return Some(format!("in front at look {look}")),
                Next::Leave => return Some(format!("another came in front at look {look}")),
                Next::Ask if look < LOOKS => drop(window.set_focus()),
                Next::Ask | Next::Wait => {}
            }
            None
        });
        diag::note(|| end.unwrap_or_else(|| format!("not in front after {LOOKS} looks")));
    });
}

// WebView2 may have been removed. This program connects to nothing, so the user's own browser fetches it.
fn no_browser() {
    let get = "设置窗口要用微软的 Edge WebView2 运行时，这台电脑上没有。输入法本身不需要它，只是导入文字包和改设置要用这个窗口。\n\n点「确定」打开微软的下载页，下载安装后再打开一次设置。\n\nThe settings window needs Microsoft's Edge WebView2 Runtime, which is not on this computer. Choose OK to open Microsoft's page for it, install it, then open the settings again.";
    if say(get, MB_OKCANCEL | MB_ICONINFORMATION) == IDOK {
        let _ = Command::new("explorer.exe").arg(BROWSER_PAGE).spawn();
    }
}

fn no_window(why: &str) {
    say(
        &format!("设置窗口打不开 / The settings window does not open\n\n{why}"),
        MB_OK | MB_ICONERROR,
    );
}

fn say(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    // SAFETY: strings that outlive the call.
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("幽默输入法"), style) }
}
