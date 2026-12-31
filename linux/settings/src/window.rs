//! The window, and what its page may ask of this program.

use crate::alone::{Alone, Asked};
use crate::{dark, files};
use gtk::prelude::GtkSettingsExt;
use gtk::prelude::GtkWindowExt;
use serde_json::{Value as Json, json};
use std::sync::mpsc::sync_channel;
use tauri::webview::PageLoadEvent;
use tauri::{AppHandle, Manager, State, Theme, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};
use youmo_settings::{downloads, first::First, kinds};
use youmo_settings_linux::engine::{self, Engine};
use youmo_settings_linux::front::Front;
use youmo_settings_linux::{checks, facts, fcitx5};

const MAIN: &str = "main";
// where Tauri serves the page from
const HOST: &str = "localhost";

/// One request to the engine, and its answer. A file is picked by [file] alone.
#[tauri::command(async)]
fn ask(engine: State<'_, Engine>, request: Json) -> Json {
    if kinds::names_one(&request) {
        return json!({"error": "asked"});
    }
    engine.ask(&request)
}

/// The user picks a file in a dialog, and the engine is asked about it.
#[tauri::command(async)]
fn file(engine: State<'_, Engine>, window: WebviewWindow, what: String, title: String, date: String) -> Json {
    let Some(kind) = kinds::of(&what) else {
        return json!({"error": "asked"});
    };
    let (to, picked) = sync_channel(1);
    let over = window.clone();
    let dialog = move || {
        let there = over.state::<Front>().dialog();
        let at = files::pick(over.gtk_window().ok().as_ref(), kind, &title, &date, there);
        let _ = to.send(at);
    };
    if window.run_on_main_thread(dialog).is_err() {
        return json!({"error": "io", "why": "no main thread"});
    }
    let at = picked.recv().ok().flatten();
    let Some(at) = at else { return json!({"cancelled": true}) };
    let Some(at) = at.to_str() else {
        return json!({"error": "io", "why": format!("{} ?", at.display())});
    };
    // the page says what goes on only from here: the dialog was over it till now
    let _ = window.eval("window.dispatchEvent(new Event('picked'))");
    engine.ask(&json!({"do": kind.ask, "path": at}))
}

/// What the system has of the input method and lacks, and this program's own state.
#[tauri::command(async)]
fn system(first: State<'_, First>) -> Json {
    let mut said = checks::told(&facts::now());
    said["locale"] = locale().into();
    said["page"] = first.page().into();
    said["build"] = env!("CARGO_PKG_VERSION").into();
    said["diag"] = false.into();
    said["platform"] = "linux".into();
    said
}

fn locale() -> String {
    let of = |name| std::env::var(name).ok().filter(|v| !v.is_empty());
    // the first that is set, as gettext goes
    ["LC_ALL", "LC_MESSAGES", "LANG"].into_iter().find_map(of).unwrap_or_else(|| "C".into())
}

#[tauri::command(async)]
fn enable() -> bool {
    fcitx5::asked(|f| f.add_us().map(Json::Bool)) == true
}

#[tauri::command(async)]
fn languages() -> Json {
    fcitx5::languages()
}

#[tauri::command(async)]
fn keyboard() -> bool {
    engine::open_keyboard()
}

#[tauri::command(async)]
fn shift(ours: Option<bool>) -> Json {
    fcitx5::shift(ours)
}

/// Where a pack is downloaded, in the user's browser.
#[tauri::command(async)]
fn download(window: WebviewWindow, from: String) -> Json {
    downloads::open(&from, |at| browse(&window, at))
}

// over the window, whose desktop lets the browser come to the front for it
fn browse(window: &WebviewWindow, at: &str) -> Result<(), String> {
    let (to, opened) = sync_channel(1);
    let (over, at) = (window.clone(), at.to_owned());
    let opens = move || {
        let done = gtk::show_uri_on_window(over.gtk_window().ok().as_ref(), &at, gtk::current_event_time());
        let _ = to.send(done.map_err(|e| e.to_string()));
    };
    window.run_on_main_thread(opens).map_err(|e| e.to_string())?;
    opened.recv().unwrap_or_else(|e| Err(e.to_string()))
}

pub fn run(engine: Engine, page: &'static str, alone: Alone) {
    type_through_fcitx5();
    let built = tauri::Builder::default()
        .manage(engine)
        .manage(Front::new(engine::tells()))
        .manage(First::new(page))
        .on_window_event(|window, event| {
            if let WindowEvent::Focused(is) = event {
                window.state::<Front>().focused(*is);
            }
        })
        .invoke_handler(tauri::generate_handler![ask, file, system, enable, languages, keyboard, shift, download])
        .setup(|app| {
            dark::follow(app.handle());
            open(app.handle())?;
            let handle = app.handle().clone();
            alone.listen(move |asked| {
                let there = handle.clone();
                let _ = handle.run_on_main_thread(move || show(&there, &asked));
            });
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(e) = built {
        eprintln!("youmo-settings: no window: {e}");
        std::process::exit(1);
    }
}

// By its own module, where GTK has it: under GNOME's name for every program fcitx5 would not know this one.
fn type_through_fcitx5() {
    let chosen = std::env::var_os("GTK_IM_MODULE").is_some_and(|v| !v.is_empty());
    if !chosen
        && fcitx5::session().ok().as_ref().and_then(fcitx5::process).is_some()
        && let Some(settings) = gtk::Settings::default()
    {
        settings.set_gtk_im_module(Some(&fcitx_before(settings.gtk_im_module().as_deref())));
    }
}

/// GTK's list of modules, of which it takes the first it has: on Wayland its own way is named in there alone.
fn fcitx_before(those: Option<&str>) -> String {
    those.filter(|m| !m.is_empty()).map_or_else(|| "fcitx".into(), |m| format!("fcitx:{m}"))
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
    let colour = if dark { [0x15, 0x17, 0x1a, 255] } else { [0xf6, 0xf7, 0xf9, 255] };
    let _ = window.set_background_color(Some(colour.into()));
    Ok(())
}

// asked for by another start of this program
fn show(app: &AppHandle, asked: &Asked) {
    app.state::<First>().is(asked.page);
    let Some(window) = app.get_webview_window(MAIN) else {
        return;
    };
    let _ = window.unminimize();
    match window.gtk_window() {
        Ok(gtk) if !asked.token.is_empty() => gtk.set_startup_id(&asked.token),
        // Wayland lets no window come to the front by itself, but for a new one
        _ if window.is_focused().is_ok_and(|f| !f) => drop(window.hide()),
        _ => {}
    }
    let _ = window.show();
    let _ = window.set_focus();
    // an open dialog of the page's keeps it where it is
    let _ = window.eval(format!("window.dispatchEvent(new CustomEvent('page', {{detail: '{}'}}))", asked.page));
}

#[cfg(test)]
mod tests {
    use super::fcitx_before;

    #[test]
    fn what_gtk_would_take_stays_behind_fcitx5s() {
        assert_eq!(fcitx_before(Some("wayland")), "fcitx:wayland");
        assert_eq!(fcitx_before(Some("")), "fcitx");
        assert_eq!(fcitx_before(None), "fcitx");
    }
}
