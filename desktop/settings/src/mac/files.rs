//! The user's files, picked in macOS's own panels.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSModalResponseOK, NSOpenPanel, NSSavePanel};
use objc2_foundation::{NSArray, NSString};
use std::path::PathBuf;
use youmo_settings::kinds::Kind;

/// The file picked; None where none was. `date`: for the name a new file is offered.
pub fn pick(main: MainThreadMarker, kind: &Kind, title: &str, date: &str) -> Option<PathBuf> {
    let endings: Vec<_> = kind.endings.iter().map(|e| NSString::from_str(e)).collect();
    let endings = (!endings.is_empty()).then(|| NSArray::from_retained_slice(&endings));
    let shown = |panel: &NSSavePanel| {
        panel.setMessage(Some(&NSString::from_str(title)));
        // the types it is told instead now are those a program declares, and nobody declares these
        #[expect(deprecated)]
        panel.setAllowedFileTypes(endings.as_deref());
        if panel.runModal() == NSModalResponseOK {
            panel.URL()?.to_file_path()
        } else {
            None
        }
    };
    if kind.saves {
        let panel = NSSavePanel::savePanel(main);
        panel.setNameFieldStringValue(&NSString::from_str(&kind.name.replace('%', date)));
        shown(&panel)
    } else {
        let panel = NSOpenPanel::openPanel(main);
        panel.setCanChooseDirectories(false);
        panel.setAllowsMultipleSelection(false);
        shown(&panel)
    }
}
