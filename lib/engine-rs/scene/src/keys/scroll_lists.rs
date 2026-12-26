//! Kotlin `ScrollLists`: which list a scroll column shows, and what its items type.
use super::scroll_defaults::{self as defaults, ScrollItem};
use crate::kt::{OMap, oget};
use crate::layout::model::LEGACY_NUMBER_SENDS;

pub const NINE_SIDE: &str = "nine-side";
const SYLLABLE_IMES: [&str; 2] = ["pinyin", "shuangpin"];
const ENGLISH: &str = "english";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    Syllables,
    Category(String),
}

pub fn shown(kind: &str, list: Option<&str>, field: Option<&str>, ime: Option<&str>, composing: bool) -> Shown {
    if kind == NINE_SIDE && composing && ime.is_some_and(|i| SYLLABLE_IMES.contains(&i)) {
        return Shown::Syllables;
    }
    let id = match field.filter(|f| *f == defaults::URL || *f == defaults::EMAIL) {
        Some(f) => f,
        None if kind == NINE_SIDE => {
            if ime == Some(ENGLISH) {
                defaults::NINE_ENGLISH
            } else {
                defaults::NINE
            }
        }
        None => list.unwrap_or(defaults::NINE),
    };
    Shown::Category(id.to_string())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Typed {
    English(String),
    Commit { text: String, punctuation: bool },
    Keypad(String),
    Command(String),
}

fn marked(category: &str) -> bool {
    category == defaults::NINE || category == defaults::NINE_ENGLISH
}

pub fn converts_marks(category: &str) -> bool {
    marked(category)
}

pub fn typed(category: &str, item: &ScrollItem, ime: Option<&str>, marks: &OMap<String, String>) -> Typed {
    let commit = |t: &str| Typed::Commit { text: t.into(), punctuation: false };
    match item {
        ScrollItem::Command(k) => Typed::Command(k.clone()),
        ScrollItem::Variables(text) => commit(text),
        ScrollItem::Text { text, as_is } => {
            if marked(category) {
                if ime == Some(ENGLISH) {
                    if crate::kt::len16(text) == 1 { Typed::English(text.clone()) } else { commit(text) }
                } else if *as_is {
                    commit(text)
                } else {
                    let mut cs = text.encode_utf16();
                    let one = cs.next().filter(|_| cs.next().is_none());
                    Typed::Commit {
                        text: oget(marks, text.as_str()).cloned().unwrap_or_else(|| text.clone()),
                        punctuation: one.is_some_and(|c| is_ascii_mark(c as u32)),
                    }
                }
            } else if category == defaults::NUMBER {
                match LEGACY_NUMBER_SENDS.iter().find(|(t, _)| *t == text).and_then(|(_, s)| s.strip_prefix("sym:")) {
                    Some(sym) => Typed::Keypad(sym.into()),
                    None => commit(text),
                }
            } else {
                commit(text)
            }
        }
    }
}

pub fn label(category: &str, item: &ScrollItem, ime: Option<&str>, marks: &OMap<String, String>) -> Option<String> {
    match item {
        ScrollItem::Command(_) => None,
        ScrollItem::Variables(text) => Some(text.clone()),
        ScrollItem::Text { text, as_is } => Some(if marked(category) && ime != Some(ENGLISH) && !as_is {
            oget(marks, text.as_str()).cloned().unwrap_or_else(|| text.clone())
        } else {
            text.clone()
        }),
    }
}

pub fn is_ascii_mark(code: u32) -> bool {
    (0x21..=0x7E).contains(&code) && !char::from_u32(code).is_some_and(|c| c.is_ascii_alphanumeric())
}
