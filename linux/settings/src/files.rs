//! The user's files, picked in GTK's dialog, or in the desktop's own where there is one.

use gtk::prelude::*;
use gtk::{ApplicationWindow, FileChooserAction, FileChooserNative, FileFilter, ResponseType, Window, glib};
use std::path::PathBuf;
use std::time::Duration;
use youmo_settings::kinds::Kind;
use youmo_settings_linux::front::Dialog;

const LOOKS: Duration = Duration::from_millis(100);

/// The file picked; None where none was. `date`: for the name a new file is offered; `there` hears where the user is
/// meanwhile. On the main thread.
pub fn pick(over: Option<&ApplicationWindow>, kind: &Kind, title: &str, date: &str, there: Dialog) -> Option<PathBuf> {
    let action = if kind.saves { FileChooserAction::Save } else { FileChooserAction::Open };
    let dialog = FileChooserNative::new(Some(title), over, action, None, None);
    dialog.set_modal(true);
    if kind.saves {
        dialog.set_do_overwrite_confirmation(true);
        dialog.set_current_name(&kind.name.replace('%', date));
    }
    if !kind.endings.is_empty() {
        let filter = FileFilter::new();
        let shown: Vec<String> = kind.endings.iter().map(|e| format!("*.{e}")).collect();
        filter.set_name(Some(&shown.join(" ")));
        shown.iter().for_each(|e| filter.add_pattern(e));
        dialog.add_filter(filter);
    }
    let looks = glib::timeout_add_local(LOOKS, move || {
        let ours = Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<Window>().ok());
        there.focused({ ours }.any(|w| w.is_active()));
        glib::ControlFlow::Continue
    });
    let picked = if dialog.run() == ResponseType::Accept { dialog.filename() } else { None };
    looks.remove();
    dialog.destroy();
    picked
}
