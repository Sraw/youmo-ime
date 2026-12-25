//! Kotlin `SlotDefaults`: every key's two swipe slots as built in.
use super::{KeyId, STANDARD_NINE};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    First,
    Command(String),
    None,
}

const LETTERS: [(char, &str); 6] =
    [('a', "select_all"), ('c', "copy"), ('x', "cut"), ('v', "paste"), ('z', "undo"), ('y', "redo")];
// a group of several: the one most asked for
const PRIORITY: [&str; 6] = ["paste", "copy", "undo", "select_all", "cut", "redo"];

pub fn of(id: &KeyId, up: bool, first_up: bool) -> Slot {
    if id.is_function() {
        return match (id.key(), up) {
            ("space", true) => Slot::Command("edit_menu".into()),
            ("backspace", true) => Slot::Command("clear".into()),
            ("backspace", false) => Slot::Command("restore".into()),
            _ => Slot::None,
        };
    }
    if up == first_up {
        return Slot::First;
    }
    command(id).map_or(Slot::None, Slot::Command)
}

pub fn command(id: &KeyId) -> Option<String> {
    match id.form() {
        "full" | "luan17" | "g14" | "g18" | "zyfull" => of_letters(id.key()),
        "t9" | "stroke" => {
            let mut c = id.key().chars();
            let d = c.next().filter(|_| c.next().is_none())?;
            STANDARD_NINE.iter().find(|(k, _)| *k == d).and_then(|(_, l)| of_letters(l))
        }
        // a letter of a user's layout's own name, as the full keyboard's
        _ => id.own_letter().and_then(|c| of_letters(&c.to_string())),
    }
}

pub fn of_letters(letters: &str) -> Option<String> {
    let commands: Vec<&str> =
        letters.to_lowercase().chars().filter_map(|c| LETTERS.iter().find(|(k, _)| *k == c).map(|(_, v)| *v)).collect();
    PRIORITY.iter().find(|p| commands.contains(p)).map(|s| s.to_string())
}

/// A command's icon as the scene names it.
pub fn icon(command: &str) -> String {
    match command {
        "select_all" => "select-all".into(),
        "copy" => "content-copy".into(),
        "cut" => "content-cut".into(),
        "paste" => "content-paste".into(),
        "clear" => "delete-sweep".into(),
        "edit_menu" => "cursor-move".into(),
        "switch_input_method" => "language".into(),
        "panel" => "more".into(),
        _ if command.starts_with("im_") => "switch-to-method".into(),
        _ => command.replace('_', "-"),
    }
}
