//! The first app version that reads each thing a layout may write.
use super::super::model::*;
use super::super::reader;
use super::{LUAN17, ZHUYIN_FAMILIES, actions, own_cells, own_keys, own_rows, states};
use crate::kt::OMap;
use crate::theme::reader::newer;

pub const BASE_VERSION: &str = "0.6.0";

/// Features newer than [BASE_VERSION] and the first app reading each: the maker writes the newest used as `min-app`.
pub const FEATURES: [(&str, &str); 19] = [
    ("meta", "0.6.1"),
    ("based-on", "0.6.1"),
    ("pads", "0.6.1"),
    ("rows-middle", "0.6.1"),
    ("row-when", "0.6.1"),
    // not read but checked: a board lacking keys ([check] gives it only where `lacks` or `blank` is told)
    ("lacks", "0.6.3"),
    ("table-lookup", "0.6.3"),
    ("commands-063", "0.6.3"),
    ("scroll", "0.6.3"),
    // an older app draws a 锁 that does nothing
    ("number-lock", "0.6.3"),
    ("backspace-top", "0.7.0"),
    // an older app refuses the family
    ("zhuyin", "0.7.3"),
    ("luan17", "0.7.3"),
    // the bar's flags and actions: an older app reads neither the board nor them
    ("expanded-bottom", "0.7.3"),
    ("commands-080", "0.8.0"),
    // an older app does not read the layout
    (text::SP_KEYS, "0.8.1"),
    ("commands-081", "0.8.1"),
    // an older app refuses it: not read but checked, as `lacks`
    (ROW_WIDE, "0.8.1"),
    ("limits-081", "0.8.1"),
];

pub(super) const ROW_WIDE: &str = "row-wide";

// before 0.8.1
pub(super) const OLD_BYTES: usize = 64 * 1024;
const OLD_KEYS: usize = 150;
const OLD_COMMITS: usize = 100;
const OLD_SCROLLS: usize = 2;
const OLD_SHOW: i32 = 8;

pub(super) fn feature(name: &str) -> Option<&'static str> {
    FEATURES.iter().find(|(f, _)| *f == name).map(|(_, v)| *v)
}

pub fn min_app(layout: &Layout) -> String {
    features(layout)
        .iter()
        .filter_map(|f| feature(f))
        .fold(BASE_VERSION.to_string(), |v, f| if newer(f, &v) { f.into() } else { v })
}

pub fn features(layout: &Layout) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    if layout.meta.is_some() {
        out.push("meta");
    }
    if layout.based_on.is_some() {
        out.push("based-on");
    }
    if layout.pads.is_some() {
        out.push("pads");
    }
    let middle = own_rows(layout).any(|row| {
        let last = row.cells.len().saturating_sub(1);
        row.cells.iter().enumerate().any(|(i, c)| i != 0 && i != last && rows_of(c, row, layout) > 1)
    });
    if middle {
        out.push("rows-middle");
    }
    // a key id twice where one copy is conditional only by its row's when= (the old app took it for the same key twice)
    let mut ids: OMap<&str, Vec<&Cell>> = Vec::new();
    for c in own_rows(layout).flat_map(|r| &r.cells) {
        if let Some(id) = c.id() {
            match ids.iter_mut().find(|(i, _)| *i == id) {
                Some((_, v)) => v.push(c),
                None => ids.push((id, vec![c])),
            }
        }
    }
    if ids.iter().any(|(_, cells)| cells.len() > 1 && cells.iter().any(|c| c.condition().is_none())) {
        out.push("row-when");
    }
    // an older app fails the whole board on a flag it does not know, whichever board it is
    for flag in ["table-lookup", BACKSPACE_TOP] {
        if uses_flag(layout, flag) {
            out.push(flag);
        }
    }
    let acts = actions(layout);
    // an older app reads the name as nothing: a dead key, no refusal
    if acts.iter().any(|(_, a)| COMMANDS_063.contains(&a.as_str())) {
        out.push("commands-063");
    }
    if acts.iter().any(|(_, a)| COMMANDS_080.contains(&a.as_str())) {
        out.push("commands-080");
    }
    let sp_keys = |a: &KeyAttrs| matches!(&a.label, Some(Text::Binding { name, .. }) if name == text::SP_KEYS);
    if own_keys(layout).iter().any(|k| states(k, &k.attrs).iter().any(sp_keys)) {
        out.push(text::SP_KEYS);
    }
    if acts.iter().any(|(_, a)| COMMANDS_081.contains(&a.as_str()) || a.starts_with(PRESS)) {
        out.push("commands-081");
    }
    if own_cells(layout).any(|c| matches!(c, Cell::Slot(s) if s.kind == reader::SCROLL)) {
        out.push("scroll");
    }
    if beyond_080(layout, &acts) {
        out.push("limits-081");
    }
    if layout.family == "number" && acts.iter().any(|(_, a)| a == "panel-lock") {
        out.push("number-lock");
    }
    // a user's (a .theme's own stand in for the app's, which any app reads)
    if ZHUYIN_FAMILIES.contains(&layout.family.as_str()) && layout.based_on.is_some() {
        out.push("zhuyin");
    }
    if layout.family == LUAN17 {
        out.push(LUAN17);
    }
    if layout.family == EXPANDED_BOTTOM || uses_bar(layout) {
        out.push(EXPANDED_BOTTOM);
    }
    out
}

fn beyond_080(layout: &Layout, acts: &[(i32, String)]) -> bool {
    let scrolls: Vec<&Slot> = own_cells(layout)
        .filter_map(|c| if let Cell::Slot(s) = c { (s.kind == reader::SCROLL).then_some(s) } else { None })
        .collect();
    own_keys(layout).len() > OLD_KEYS
        || acts.iter().filter(|(_, a)| a.starts_with("commit:")).count() > OLD_COMMITS
        || scrolls.len() > OLD_SCROLLS
        || scrolls.iter().any(|s| s.show > OLD_SHOW)
}

/// The bar's flags and actions, which do nothing on another board.
pub const BAR_FLAGS: [&str; 4] = ["filter-tones", "filter-kinds", "filter-singles", "filter-strokes"];
pub const BAR_ACTIONS: [&str; 3] = ["action:filter-singles", "action:filter-kind", "action:filter-clear"];

pub(super) fn uses_bar(layout: &Layout) -> bool {
    BAR_FLAGS.iter().any(|f| uses_flag(layout, f))
        || actions(layout).iter().any(|(_, a)| BAR_ACTIONS.contains(&a.as_str()))
}

const COMMANDS_063: [&str; 4] = [
    "shortcut:switch_input_method",
    "shortcut:choose_input_method",
    "shortcut:select_to_start",
    "shortcut:select_to_end",
];

const COMMANDS_080: [&str; 16] = [
    "shortcut:symbols",
    "shortcut:number_pad",
    "shortcut:chaizi",
    "shortcut:full_width",
    "shortcut:punctuation",
    "shortcut:candidate_reading",
    "shortcut:handwriting",
    "shortcut:floating",
    "shortcut:filter_kind",
    "shortcut:singles",
    "shortcut:tone_1",
    "shortcut:tone_2",
    "shortcut:tone_3",
    "shortcut:tone_4",
    "shortcut:toolbar",
    "shortcut:panel",
];

const COMMANDS_081: [&str; 25] = [
    "shortcut:repeat_commit",
    "shortcut:cursor_left",
    "shortcut:cursor_right",
    "shortcut:cursor_up",
    "shortcut:cursor_down",
    "shortcut:candidate_2",
    "shortcut:candidate_3",
    "shortcut:new_line",
    "shortcut:delete_word",
    "shortcut:kaomoji",
    "shortcut:clipboard_favorites",
    "shortcut:switch_language",
    "shortcut:im_pinyin",
    "shortcut:im_shuangpin",
    "shortcut:im_wubi",
    "shortcut:im_cangjie",
    "shortcut:im_ziranma",
    "shortcut:im_erbi",
    "shortcut:im_wubi_pinyin",
    "shortcut:im_stroke",
    "shortcut:im_english",
    "shortcut:one_handed",
    "shortcut:key_sound",
    "shortcut:vibration",
    "shortcut:voice_board",
];

/// 按键: another key's tap.
pub(crate) const PRESS: &str = "shortcut:press_";

pub(super) fn uses_flag(layout: &Layout, flag: &str) -> bool {
    conditions(layout).iter().any(|c| c.any_of.iter().any(|g| g.iter().any(|t| t.name == flag)))
}

pub(super) const EXPANDED_SIDE: &str = "expanded-side";
pub(super) const EXPANDED_BOTTOM: &str = "expanded-bottom";
pub(super) const BACKSPACE_TOP: &str = "backspace-top";

fn conditions(layout: &Layout) -> Vec<&Condition> {
    let mut out = Vec::new();
    for p in &layout.parts {
        match p {
            Part::Include(i) => out.extend(i.condition.as_ref()),
            Part::Row(r) => {
                out.extend(r.condition.as_ref());
                for c in &r.cells {
                    out.extend(c.condition());
                    if let Cell::Key(k) = c {
                        out.extend(k.variants.iter().map(|v| &v.condition));
                    }
                }
            }
        }
    }
    out
}

fn rows_of(c: &Cell, row: &Row, layout: &Layout) -> i32 {
    match c {
        Cell::Key(k) => k.attrs.over(&row.defaults.over(&layout.defaults)).rows.unwrap_or(1),
        Cell::Slot(s) => s.rows,
        Cell::Gap(_) => 1,
    }
}
