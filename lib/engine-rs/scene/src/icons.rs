//! Kotlin `Icons`: the icons a scene names that the app draws.
use crate::shape::Rect;

pub const RETURN: [&str; 7] = ["enter", "go", "search", "send", "next", "done", "previous"];
pub const COMMANDS: [&str; 44] = [
    "select-all",
    "content-copy",
    "content-cut",
    "content-paste",
    "undo",
    "redo",
    "delete-sweep",
    "restore",
    "field-start",
    "field-end",
    "select-to-start",
    "select-to-end",
    "cursor-move",
    "more",
    "clipboard",
    "quick-input",
    "emoji",
    "voice",
    "symbols",
    "number-pad",
    "chaizi",
    "trad-simp",
    "full-width",
    "punctuation",
    "candidate-reading",
    "handwriting",
    "floating",
    "toolbar",
    "choose-keyboard",
    "language",
    "choose-input-method",
    "hide-keyboard",
    "swipe-select",
    "stroke-h",
    "stroke-s",
    "stroke-p",
    "stroke-n",
    "stroke-z",
    "filter-kind",
    "singles",
    "tone-1",
    "tone-2",
    "tone-3",
    "tone-4",
];
pub const KEYS: [&str; 13] = [
    "backspace",
    "language",
    "space",
    "shift",
    "shift-once",
    "shift-locked",
    "number-pad",
    "lock",
    "lock-open",
    "emoji",
    "voice",
    "arrow-upward",
    "arrow-downward",
];
pub const TOOLBAR: [&str; 27] = [
    "toolbar-expand",
    "toolbar-collapse",
    "trad-simp-off",
    "one-handed",
    "habits-off",
    "clear-recent",
    "theme",
    "input-method-settings",
    "candidates-expand",
    "candidates-collapse",
    "predictions-close",
    "floating-dock",
    "floating-resize",
    "one-handed-exit",
    "touch-keyboard",
    "candidates-prev",
    "candidates-next",
    "clipboard-search",
    "word-hint",
    "word-hint-off",
    "number-row",
    "cursor-left",
    "cursor-right",
    "key-sound",
    "key-sound-off",
    "vibration",
    "vibration-off",
];
pub const PANEL: [&str; 6] =
    ["keyboard-settings", "punctuation-off", "full-width-off", "prediction", "prediction-off", "app-settings"];
pub const SHORT_TEXT: &str = "short-text";

/// Where an icon's paths are in its 24-unit square.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ink(pub f64, pub f64, pub f64, pub f64);

impl Ink {
    /// The ink in [b], the icon's square as drawn.
    pub fn of(&self, b: &Rect) -> Rect {
        let sx = b.width() / UNITS;
        let sy = b.height() / UNITS;
        Rect::new(b.left + self.0 * sx, b.top + self.1 * sy, b.left + self.2 * sx, b.top + self.3 * sy)
    }
}

const UNITS: f64 = 24.0;

pub const INK: [(&str, Ink); 94] = [
    ("app-settings", Ink(2.66, 2.4, 21.34, 21.6)),
    ("arrow-downward", Ink(4.0, 4.0, 20.0, 20.0)),
    ("arrow-upward", Ink(4.0, 4.0, 20.0, 20.0)),
    ("backspace", Ink(0.0, 3.0, 24.0, 21.0)),
    ("candidate-reading", Ink(5.0, 3.0, 19.4, 21.0)),
    ("candidates-collapse", Ink(6.0, 8.0, 18.0, 15.41)),
    ("candidates-expand", Ink(6.0, 8.59, 18.0, 16.0)),
    ("candidates-next", Ink(10.0, 7.0, 15.0, 17.0)),
    ("candidates-prev", Ink(9.0, 7.0, 14.0, 17.0)),
    ("chaizi", Ink(3.0, 3.0, 21.0, 21.0)),
    ("choose-input-method", Ink(1.0, 2.0, 23.0, 22.0)),
    ("choose-keyboard", Ink(2.0, 5.0, 22.0, 19.0)),
    ("clear-recent", Ink(2.0, 4.0, 22.0, 20.0)),
    ("clipboard", Ink(3.0, 1.0, 21.0, 22.0)),
    ("clipboard-search", Ink(3.0, 3.0, 20.49, 20.49)),
    ("content-copy", Ink(2.0, 1.0, 21.0, 23.0)),
    ("content-cut", Ink(2.0, 2.0, 22.0, 22.0)),
    ("content-paste", Ink(3.0, 0.0, 21.0, 22.0)),
    ("cursor-left", Ink(3.0, 5.0, 19.0, 19.0)),
    ("cursor-move", Ink(3.0, 3.0, 21.0, 21.0)),
    ("cursor-right", Ink(5.0, 5.0, 21.0, 19.0)),
    ("delete-sweep", Ink(2.0, 4.0, 22.0, 20.0)),
    ("done", Ink(3.4, 5.6, 21.0, 19.0)),
    ("emoji", Ink(2.0, 2.0, 22.0, 22.0)),
    ("enter", Ink(2.0, 6.0, 21.0, 18.0)),
    ("field-end", Ink(5.59, 6.0, 18.0, 18.0)),
    ("field-start", Ink(6.0, 6.0, 18.41, 18.0)),
    ("filter-kind", Ink(4.0, 5.0, 18.25, 17.3)),
    ("floating", Ink(1.0, 1.0, 23.0, 23.0)),
    ("floating-dock", Ink(4.0, 3.0, 20.0, 21.0)),
    ("floating-resize", Ink(3.0, 3.0, 21.0, 21.0)),
    ("full-width", Ink(2.0, 2.0, 22.0, 22.0)),
    ("full-width-off", Ink(2.51, 2.51, 22.0, 22.0)),
    ("go", Ink(4.0, 4.0, 20.0, 20.0)),
    ("habits-off", Ink(3.0, 3.0, 21.0, 21.0)),
    ("handwriting", Ink(2.84, 3.0, 21.0, 20.98)),
    ("hide-keyboard", Ink(2.0, 3.0, 22.0, 23.0)),
    ("input-method-settings", Ink(1.0, 2.0, 23.0, 22.0)),
    ("key-sound", Ink(3.0, 3.23, 21.0, 20.77)),
    ("key-sound-off", Ink(3.0, 3.0, 21.0, 21.0)),
    ("keyboard-settings", Ink(2.0, 5.0, 22.0, 19.0)),
    ("language", Ink(2.0, 2.0, 22.0, 22.0)),
    ("lock", Ink(4.0, 1.0, 20.0, 22.0)),
    ("lock-open", Ink(4.0, 1.0, 20.0, 22.0)),
    ("more", Ink(4.0, 10.0, 20.0, 14.0)),
    ("next", Ink(1.0, 6.0, 22.0, 18.0)),
    ("number-pad", Ink(6.1, 3.0, 17.9, 21.0)),
    ("number-row", Ink(6.1, 3.0, 17.9, 21.0)),
    ("one-handed", Ink(1.0, 0.0, 23.0, 24.0)),
    ("one-handed-exit", Ink(3.0, 3.0, 21.0, 21.0)),
    ("prediction", Ink(4.5, 2.0, 19.5, 22.0)),
    ("prediction-off", Ink(4.5, 2.0, 19.5, 22.0)),
    ("predictions-close", Ink(5.0, 5.0, 19.0, 19.0)),
    ("previous", Ink(1.0, 6.0, 22.0, 18.0)),
    ("punctuation", Ink(5.33, 8.66, 18.67, 17.56)),
    ("punctuation-off", Ink(6.44, 9.77, 17.56, 15.78)),
    ("quick-input", Ink(3.0, 6.0, 21.0, 18.0)),
    ("redo", Ink(1.54, 7.0, 22.0, 16.0)),
    ("restore", Ink(1.0, 3.0, 22.0, 21.0)),
    ("search", Ink(3.0, 3.0, 20.49, 20.49)),
    ("select-all", Ink(3.0, 3.0, 21.0, 21.0)),
    ("select-to-end", Ink(7.19, 5.25, 16.5, 18.75)),
    ("select-to-start", Ink(7.5, 5.25, 16.81, 18.75)),
    ("send", Ink(2.0, 3.0, 23.0, 21.0)),
    ("shift", Ink(1.42, 2.0, 22.46, 22.0)),
    ("shift-locked", Ink(1.42, 0.0, 22.46, 24.0)),
    ("shift-once", Ink(1.42, 2.0, 22.46, 22.0)),
    ("short-text", Ink(4.0, 9.0, 20.0, 15.0)),
    ("singles", Ink(5.0, 5.0, 19.0, 19.0)),
    ("space", Ink(4.0, 9.0, 20.0, 15.0)),
    ("stroke-h", Ink(4.0, 10.75, 20.0, 13.25)),
    ("stroke-n", Ink(8.39, 5.99, 16.93, 16.42)),
    ("stroke-p", Ink(5.09, 3.32, 17.39, 21.07)),
    ("stroke-s", Ink(10.75, 3.5, 13.25, 20.5)),
    ("stroke-z", Ink(5.0, 5.0, 20.71, 20.15)),
    ("swipe-select", Ink(2.0, 2.0, 22.0, 23.0)),
    ("symbols", Ink(6.0, 3.0, 21.0, 21.0)),
    ("theme", Ink(2.0, 2.0, 22.0, 22.0)),
    ("tone-1", Ink(5.0, 10.75, 19.0, 13.25)),
    ("tone-2", Ink(6.1, 6.1, 17.9, 17.9)),
    ("tone-3", Ink(2.4, 7.3, 21.6, 18.7)),
    ("tone-4", Ink(6.1, 6.1, 17.9, 17.9)),
    ("toolbar", Ink(6.0, 8.59, 18.0, 16.0)),
    ("toolbar-collapse", Ink(6.0, 8.59, 18.0, 16.0)),
    ("toolbar-expand", Ink(6.0, 8.59, 18.0, 16.0)),
    ("touch-keyboard", Ink(2.0, 5.0, 22.0, 19.0)),
    ("trad-simp", Ink(3.11, 3.62, 20.89, 20.89)),
    ("trad-simp-off", Ink(3.11, 3.56, 20.89, 20.89)),
    ("undo", Ink(2.0, 7.0, 22.47, 16.0)),
    ("vibration", Ink(0.0, 3.0, 24.0, 21.0)),
    ("vibration-off", Ink(2.0, 2.0, 22.0, 22.5)),
    ("voice", Ink(5.0, 3.0, 19.0, 22.0)),
    ("word-hint", Ink(2.46, 3.0, 23.0, 22.5)),
    ("word-hint-off", Ink(0.75, 8.25, 23.25, 15.75)),
];

pub fn ink(name: &str) -> Option<Ink> {
    INK.iter().find(|(n, _)| *n == name).map(|(_, i)| *i)
}

/// Kotlin `Icons.ALL`.
pub fn is_icon(name: &str) -> bool {
    RETURN.contains(&name)
        || KEYS.contains(&name)
        || name == SHORT_TEXT
        || COMMANDS.contains(&name)
        || TOOLBAR.contains(&name)
        || PANEL.contains(&name)
}
