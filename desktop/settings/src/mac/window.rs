//! The window, and what its page may ask of this program.

use super::{files, system};
use objc2::MainThreadMarker;
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::sync_channel;
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem as Item, Submenu};
use tauri::webview::PageLoadEvent;
use tauri::{
    AppHandle, Manager, RunEvent, State, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder,
    WindowEvent, Wry,
};
use youmo_settings::door::Door;
use youmo_settings::{downloads, kinds, passed, removal};

const MAIN: &str = "main";
const QUIT: &str = "quit";
// where Tauri serves the page from
const HOST: &str = "localhost";
/// Those that can be asked for from outside, the first where none is.
const PAGES: [&str; 3] = ["home", "quick", "add"];

/// The user's folder.
struct Data(PathBuf);

/// Held while the input method is taken out: with the apps gone nobody else would do the rest, so this program stays.
/// True: the apps are gone, and macOS still lists the input method.
#[derive(Default)]
struct Removing(Mutex<bool>);

impl Removing {
    fn on(&self) -> bool {
        matches!(self.0.try_lock(), Err(TryLockError::WouldBlock))
    }

    fn hold(&self) -> MutexGuard<'_, bool> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Returns once none is going on; true, once: the input method is to be taken off macOS's list.
    fn over(&self) -> bool {
        std::mem::take(&mut *self.hold())
    }
}

struct Run {
    dir: PathBuf,
    // the page has asked where it is to be, and hears of another by an event from then on
    began: AtomicBool,
}

impl Run {
    fn new(dir: PathBuf) -> Run {
        Run {
            dir,
            began: AtomicBool::new(false),
        }
    }

    /// The page to begin with, asked for as the page begins.
    fn first(&self) -> &'static str {
        let began = self.began.swap(true, Ordering::Relaxed);
        let page = if began { None } else { asked(&self.dir) };
        page.unwrap_or(PAGES[0])
    }

    fn next(&self) -> Option<&'static str> {
        let began = self.began.load(Ordering::Relaxed);
        if began { asked(&self.dir) } else { None }
    }
}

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
            passed::ask(&door, &run.dir, kind, &at)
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
fn system(app: AppHandle, run: State<'_, Run>) -> Json {
    json!({
        "installed": system::input_method().is_some(), "enabled": on_main(&app, system::enabled) == Some(true),
        "relogin": system::relogin(), "locale": system::locale(), "page": run.first(), "build": system::build(), "diag": false, "platform": "macos",
        "licenses": system::licences(),
        "removable": Path::new(removal::METHOD).exists() || Path::new(removal::SETTINGS).exists(),
    })
}

/// Whether it is on already; if not, macOS asks the user now.
#[tauri::command(async)]
fn enable(app: AppHandle) -> bool {
    on_main(&app, |main| {
        system::enable(main);
        system::enabled(main)
    }) == Some(true)
}

#[tauri::command(async)]
fn licenses() -> Json {
    let opened = system::licences()
        .ok_or_else(|| "licenses.txt".to_owned())
        .and_then(|file| system::open_in_front(file.as_os_str()));
    match opened {
        Ok(()) => json!({}),
        Err(why) => json!({"error": "io", "why": why}),
    }
}

#[tauri::command(async)]
fn download(from: String) -> Json {
    downloads::open(&from, system::browse)
}

#[tauri::command(async)]
fn languages() -> bool {
    system::open_keyboard()
}

/// The two apps go, by the password, then the user's files, but for the words where they stay; `left`: the folder, where
/// some of it could not be deleted.
#[tauri::command(async)]
fn remove(
    app: AppHandle,
    data: State<'_, Data>,
    removing: State<'_, Removing>,
    words_stay: bool,
) -> Json {
    let mut going = removing.hold();
    match system::remove_apps() {
        Ok(true) => *going = true,
        Ok(false) => return json!({"cancelled": true}),
        Err(why) => return json!({"error": "io", "why": why}),
    }
    let cleaned = removal::clean(&data.0, words_stay, removal::LEAVES);
    if let Some(library) = data.0.ancestors().nth(2) {
        let _ = removal::after(std::process::id(), library);
    }
    // the main thread may be waiting for this one to be over
    drop(going);
    // not before the engine has written: macOS may end the input method's process with it
    let ends = app.clone();
    on_main(&app, move |main| listed_no_more(&ends, main));
    json!({"left": cleaned.is_err().then(|| data.0.display().to_string())})
}

fn listed_no_more(app: &AppHandle, main: MainThreadMarker) {
    if app.state::<Removing>().over() {
        system::disable(main);
    }
}

#[tauri::command(async)]
fn quit(app: AppHandle) {
    app.exit(0);
}

pub fn run(door: Door, run: PathBuf, data: PathBuf) {
    let built = tauri::Builder::default()
        .manage(door)
        .manage(Run::new(run))
        .manage(Data(data))
        .manage(Removing::default())
        .menu(menu)
        .on_menu_event(|app, item| {
            if item.id() == QUIT {
                app.exit(0);
            }
        })
        .invoke_handler(tauri::generate_handler![
            ask, file, system, enable, languages, licenses, download, remove, quit
        ])
        .setup(|app| Ok(open(app.handle())?))
        .build(tauri::generate_context!());
    let Ok(app) = built else {
        std::process::exit(1)
    };
    app.run(|app, event| match event {
        RunEvent::Reopen { .. } => {
            // one minimized gets no focus by itself, and so would not look for the page
            front(app);
            show(app);
        }
        RunEvent::WindowEvent {
            event: WindowEvent::Focused(true),
            ..
        } => {
            show(app);
            redraw(app);
        }
        RunEvent::WindowEvent {
            event: WindowEvent::CloseRequested { api, .. },
            ..
        } if app.state::<Removing>().on() => api.prevent_close(),
        RunEvent::ExitRequested { api, .. } if app.state::<Removing>().on() => api.prevent_exit(),
        // the Dock's 退出 and logging out ask nobody
        RunEvent::Exit => {
            if let Some(main) = MainThreadMarker::new() {
                listed_no_more(app, main);
            }
        }
        _ => {}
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

fn front(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

// the page the input method's menu asked for, once
fn show(app: &AppHandle) {
    let (Some(window), Some(page)) = (app.get_webview_window(MAIN), app.state::<Run>().next())
    else {
        return;
    };
    // an open dialog of the page's keeps it where it is
    let _ = window.eval(format!(
        "window.dispatchEvent(new CustomEvent('page', {{detail: '{page}'}}))"
    ));
}

// macOS 26 draws none of the scrolling done by the page while the window is behind, and clicks then hit what is not shown
// there: a scroll box made anew is drawn right, once the window has been in front for two frames
fn redraw(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(MAIN) {
        let _ = window.eval(
            "(function next(frames) {
                document.getElementById('main').style.overflowY = frames > 0 && frames < 3 ? 'hidden' : '';
                if (frames) requestAnimationFrame(() => next(frames - 1));
            })(4)",
        );
    }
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
                    // macOS's own could not be told to wait
                    &MenuItem::with_id(
                        app,
                        QUIT,
                        say("退出幽默输入法设置", "Quit Youmo Settings").unwrap_or_default(),
                        true,
                        Some("Cmd+Q"),
                    )?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn the_program_stays_until_the_removal_is_over() {
        let removing = Arc::new(Removing::default());
        assert!(!removing.on());
        assert!(!removing.over(), "nothing was removed");
        let mut going = removing.hold();
        assert!(removing.on());
        let (to, ended) = sync_channel(1);
        let waits = removing.clone();
        std::thread::spawn(move || {
            to.send(waits.over()).unwrap();
        });
        assert!(ended.recv_timeout(Duration::from_millis(200)).is_err());
        *going = true;
        drop(going);
        assert!(ended.recv_timeout(Duration::from_secs(5)).unwrap());
        assert!(!removing.on());
        assert!(!removing.over(), "once");
    }

    #[test]
    fn the_page_asked_for_is_the_first_or_told_later_but_not_lost() {
        let dir = std::env::temp_dir().join(format!("youmo-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let wants = |page: &str| std::fs::write(dir.join("page"), page).unwrap();
        let run = Run::new(dir.clone());
        wants("quick");
        assert_eq!(run.next(), None, "nobody would hear of it yet");
        assert_eq!(run.first(), "quick");
        assert_eq!(run.next(), None, "once");
        wants("quick");
        assert_eq!(run.first(), "home", "asked again for what else it says");
        assert_eq!(run.next(), Some("quick"));
        wants("add");
        assert_eq!(run.next(), Some("add"));
        assert_eq!(Run::new(dir.clone()).first(), "home");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
