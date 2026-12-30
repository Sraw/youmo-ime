//! What a page can have a file picked for. The page never names one: the program does, of what the user picks.

use serde_json::Value as Json;

/// The request a file goes in, and the endings shown.
pub struct Kind {
    pub ask: &'static str,
    pub saves: bool,
    /// What a new file is offered as, `%` the day.
    pub name: &'static str,
    /// None: any.
    pub endings: &'static [&'static str],
}

const fn read(ask: &'static str, endings: &'static [&'static str]) -> Kind {
    Kind {
        ask,
        saves: false,
        name: "",
        endings,
    }
}

const fn saved(ask: &'static str, name: &'static str, endings: &'static [&'static str]) -> Kind {
    Kind {
        ask,
        saves: true,
        name,
        endings,
    }
}

const KINDS: [Kind; 14] = [
    read("pack.file", &["youmopack"]),
    read("words.file", &[]),
    read("theme.file", &["theme", "zip"]),
    read("backup.file", &["youmobackup", "zip"]),
    saved("backup.export", "youmo-%.youmobackup", &["youmobackup"]),
    read("common.file", &[]),
    read("bases.file", &[]),
    read("aux.file", &[]),
    read("phrases.file", &[]),
    read("quick.file", &[]),
    saved("common.export", "youmo-common-words-%.txt", &["txt"]),
    saved("phrases.export", "youmo-phrases-%.txt", &["txt"]),
    saved("quick.export", "QuickPhrase.mb", &["mb"]),
    saved("words.export", "youmo-words-%.zip", &["zip"]),
];

pub fn of(ask: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.ask == ask)
}

/// Whether `ask` names a file, which the page may not.
pub fn names_one(ask: &Json) -> bool {
    KINDS.iter().any(|k| ask["do"] == k.ask) || ask.get("path").is_some()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_page_names_no_file_itself() {
        for k in &KINDS {
            assert!(names_one(&json!({"do": k.ask})) && of(k.ask).is_some());
        }
        assert!(names_one(&json!({"do": "state", "path": "/x"})));
        assert!(!names_one(&json!({"do": "state"})) && of("state").is_none());
    }
}
