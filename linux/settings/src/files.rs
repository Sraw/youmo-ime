//! The user's files, picked in GTK's dialog, or in the desktop's own where there is one.

use gtk::prelude::*;
use gtk::{ApplicationWindow, FileChooserAction, FileChooserNative, FileFilter, ResponseType};
use std::path::PathBuf;
use youmo_settings::kinds::Kind;

/// The file picked; None where none was. `date`: for the name a new file is offered. On the main thread.
pub fn pick(over: Option<&ApplicationWindow>, kind: &Kind, title: &str, date: &str) -> Option<PathBuf> {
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
    let picked = if dialog.run() == ResponseType::Accept { dialog.filename() } else { None };
    dialog.destroy();
    picked
}
