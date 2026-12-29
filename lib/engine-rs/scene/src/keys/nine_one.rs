//! The nine keys' 1 with nothing typed: the first marks of its long press, where the column on its left has ，。？！
//! already.
use super::scroll_defaults::ScrollItem;
use super::scroll_lists::Shown;
use super::{Commit, Item, KeyId, default_marks, scroll_defaults, scroll_lists};
use crate::clusters::cluster_ends;
use crate::kt::{OMap, oget};

pub const NAME: &str = "t9/1";

/// Its popup keeps the order the key shows on every screen (board's `PopupKeysLayout::centred`).
pub fn is(id: &KeyId) -> bool {
    id.name() == NAME
}

/// The key's own where the column does not have them.
pub const MARKS: [&str; 4] = [",", ".", "?", "!"];

/// The default's nearest the 1 as it pops up.
pub const SEEN: [&str; 4] = [":", ";", "~", "^"];

const MOST: usize = 4;
// four full-width marks, in half widths
const ROOM: usize = 8;
const LONGEST: usize = 2;

/// Whether a column of `items` has every one of [MARKS].
pub fn beside(items: &[ScrollItem]) -> bool {
    let full = ["，", "。", "？", "！"];
    let has = |m: &str| items.iter().any(|i| matches!(i, ScrollItem::Text { text, .. } if text == m));
    MARKS.iter().zip(full).all(|(half, full)| has(half) || has(full))
}

/// Whether the column of a slot of `kind` and `list` shows the nine keys' marks in `field`, not the field's own nor a pad's.
pub fn is_column(kind: &str, list: Option<&str>, field: Option<&str>) -> bool {
    (kind == scroll_lists::NINE_SIDE || kind == "scroll")
        && match scroll_lists::shown(kind, list, field, None, false) {
            Shown::Category(id) => id == scroll_defaults::NINE || id == scroll_defaults::NINE_ENGLISH,
            _ => false,
        }
}

/// What the key shows and types: the first of `items`, the long press's as it pops up, left to right; empty where the list
/// has nothing for it.
pub fn face<'a>(items: impl Iterator<Item = &'a Item>, punctuation: &OMap<String, String>) -> Vec<String> {
    let (mut out, mut room) = (Vec::new(), ROOM);
    for item in items {
        let Some(shown) = mark(item, punctuation).filter(|m| cluster_ends(m).len() <= LONGEST) else { continue };
        let width = width(&shown);
        if out.len() == MOST || width > room {
            break;
        }
        room -= width;
        out.push(shown);
    }
    out
}

/// What the bar offers in place of a mark the key typed: `items` as [face] has them, then those of [MARKS] not in it.
pub fn offers<'a>(items: impl Iterator<Item = &'a Item>, punctuation: &OMap<String, String>) -> Vec<String> {
    let rest = MARKS.map(|m| oget(punctuation, m).map_or(m, String::as_str).to_string());
    let mut out: Vec<String> = Vec::new();
    for m in items.filter_map(|i| mark(i, punctuation)).chain(rest) {
        if !out.contains(&m) {
            out.push(m);
        }
    }
    out
}

// neither the 1 nor a command
fn mark(item: &Item, punctuation: &OMap<String, String>) -> Option<String> {
    let typed = matches!(item.commit, Commit::AsKey | Commit::AsIs) && item.text != "1";
    typed.then(|| default_marks::shown(item, punctuation)).filter(|m| !m.trim().is_empty())
}

/// `marks`, a preview's env text ([default_marks::json]) of a keyboard with no setting of the user's, with the default
/// [face] in it.
pub fn in_preview(marks: String, punctuation: &OMap<String, String>) -> String {
    let face: Vec<String> =
        face(SEEN.map(Item::new).iter(), punctuation).iter().map(|m| default_marks::quote(m)).collect();
    match marks.trim_end().strip_suffix('}') {
        Some(open) => format!("{open}, \"nineOne\": [{}]}}\n", face.join(", ")),
        None => marks,
    }
}

fn width(text: &str) -> usize {
    let ends = cluster_ends(text);
    let starts = std::iter::once(0).chain(ends.iter().copied());
    starts.zip(&ends).map(|(from, to)| if text[from..*to].starts_with(|c: char| c < '\u{2000}') { 1 } else { 2 }).sum()
}
