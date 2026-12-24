//! The window, and what its page may ask of this program.

use super::{files, system};
use objc2::MainThreadMarker;
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};
use std::sync::mpsc::sync_channel;
use tauri::menu::{Menu, PredefinedMenuItem as Item, Submenu};
use tauri::webview::PageLoadEvent;
use tauri::{
    AppHandle, Manager, RunEvent, State, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent, Wry,
};
use youmo_settings::door::Door;
use youmo_settings::{kinds, passed};

const MAIN: &str = "main";
// where Tauri serves the page from
const HOST: &str = "localhost";
/// Those that can be asked for from outside, the first where none is.
const PAGES: [&str; 2] = ["home", "quick"];

struct Run(PathBuf);

/// One request to the engine, and its answer. A file is picked by [file] alone.
#[tauri::command(async)]
fn ask(door: State<'_, Door>, request: Json) -> Json {
    if kinds::names_one(&request) {
        return json!({"error": "asked"});
    }
    door.ask(&request)
}

/// The user picks a file in macOS's panel, and the engine is asked about it.
#[tauri::command(async)]
fn file(
    door: State<'_, Door>,
    run: State<'_, Run>,
    window: WebviewWindow,
    what: String,
    title: String,
    date: String,
) -> Json {
    let Some(kind) = kinds::of(&what) else {
        return json!({"error": "asked"});
    };
    match on_main(window.app_handle(), move |main| {
        files::pick(main, kind, &title, &date)
    }) {
        Some(Some(at)) => {
            // the page says what goes on only from here: the panel was over it till now
            let _ = window.eval("window.dispatchEvent(new Event('picked'))");
            passed::ask(&door, &run.0, kind, &at)
        }
        Some(None) => json!({"cancelled": true}),
        None => json!({"error": "io", "why": "no main thread"}),
    }
}

fn on_main<T: Send + 'static>(
    app: &AppHandle,
    what: impl FnOnce(MainThreadMarker) -> T + Send + 'static,
) -> Option<T> {
    let (to, done) = sync_channel(1);
    let does = move || {
        if let Some(main) = MainThreadMarker::new() {
            let _ = to.send(what(main));
        }
    };
    app.run_on_main_thread(does).ok()?;
    done.recv().ok()
}

/// What macOS says: whether the input method is installed and on, and this program's own state.
#[tauri::command(async)]
fn system(app: AppHandle) -> Json {
    json!({
        "installed": system::input_method().is_some(), "enabled": on_main(&app, system::enabled) == Some(true),
        "locale": system::locale(), "page": PAGES[0], "build": env!("CARGO_PKG_VERSION"), "diag": false, "platform": "macos",
    })
}

/// The user does it by hand: [languages] opens the place.
#[tauri::command(async)]
fn enable() -> bool {
    false
}

#[tauri::command(async)]
fn languages() -> bool {
    system::open_keyboard()
}

pub fn run(door: Door, run: PathBuf) {
    let built = tauri::Builder::default()
        .manage(door)
        .manage(Run(run))
        .menu(menu)
        .invoke_handler(tauri::generate_handler![
            ask, file, system, enable, languages
        ])
        .setup(|app| Ok(open(app.handle())?))
        .build(tauri::generate_context!());
    let Ok(app) = built else {
        std::process::exit(1)
    };
    app.run(|app, event| {
        let front = match &event {
            RunEvent::Reopen { .. } => true,
            RunEvent::WindowEvent {
                event: WindowEvent::Focused(on),
                ..
            } => *on,
            _ => false,
        };
        if front {
            show(app);
        }
    });
}

fn open(app: &AppHandle) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title("幽默输入法设置")
        .inner_size(980.0, 700.0)
        .min_inner_size(720.0, 480.0)
        .center()
        // nothing of it is kept on the disk
        .incognito(true)
        .devtools(false)
        .on_navigation(|to| to.scheme() == "tauri" && to.host_str() == Some(HOST))
        .visible(false)
        .on_page_load(|window, load| {
            if load.event() == PageLoadEvent::Finished {
                let _ = window.show();
                let _ = window.set_focus();
            }
        })
        .build()?;
    // what shows before the page has drawn
    let dark = matches!(window.theme(), Ok(Theme::Dark));
    let colour = if dark {
        [0x15, 0x17, 0x1a, 255]
    } else {
        [0xf6, 0xf7, 0xf9, 255]
    };
    let _ = window.set_background_color(Some(colour.into()));
    Ok(())
}

// the page the input method's menu asked for, once
fn show(app: &AppHandle) {
    let (Some(window), Some(page)) = (app.get_webview_window(MAIN), asked(&app.state::<Run>().0))
    else {
        return;
    };
    // an open dialog of the page's keeps it where it is
    let _ = window.eval(format!(
        "window.dispatchEvent(new CustomEvent('page', {{detail: '{page}'}}))"
    ));
}

fn asked(run: &Path) -> Option<&'static str> {
    let at = run.join("page");
    let page = std::fs::read_to_string(&at).ok()?;
    let _ = std::fs::remove_file(at);
    PAGES.into_iter().find(|p| *p == page)
}

// without one there is no Cmd+C in a page's field
fn menu(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let chinese = system::locale().starts_with("zh");
    let say = |zh: &'static str, en: &'static str| Some(if chinese { zh } else { en });
    let line = || Item::separator(app);
    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                "幽默输入法设置",
                true,
                &[
                    &Item::hide(app, say("隐藏幽默输入法设置", "Hide Youmo Settings"))?,
                    &Item::hide_others(app, say("隐藏其他", "Hide Others"))?,
                    &Item::show_all(app, say("全部显示", "Show All"))?,
                    &line()?,
                    &Item::quit(app, say("退出幽默输入法设置", "Quit Youmo Settings"))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                say("编辑", "Edit").unwrap_or_default(),
                true,
                &[
                    &Item::undo(app, say("撤销", "Undo"))?,
                    &Item::redo(app, say("重做", "Redo"))?,
                    &line()?,
                    &Item::cut(app, say("剪切", "Cut"))?,
                    &Item::copy(app, say("拷贝", "Copy"))?,
                    &Item::paste(app, say("粘贴", "Paste"))?,
                    &Item::select_all(app, say("全选", "Select All"))?,
                ],
            )?,
            &Submenu::with_items(
                app,
                say("窗口", "Window").unwrap_or_default(),
                true,
                &[
                    &Item::minimize(app, say("最小化", "Minimize"))?,
                    &Item::close_window(app, say("关闭", "Close"))?,
                ],
            )?,
        ],
    )
}
