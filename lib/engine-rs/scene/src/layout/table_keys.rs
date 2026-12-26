//! Kotlin `TableKeys`: which code tables a layout has every key of.
use super::check;
use super::model::*;
use crate::engine::expand::{self, Item};
use crate::kt::{OMap, oget};

const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";

/// Whether each table has a keyboard of its own on HarmonyOS and iPhone (board's `Here::each_table`), as the layout
/// maker's page then says of layouts of several letters a key.
pub const EACH_TABLE: bool = false;

/// The keys each table's codes are typed with, by its input method. No key is asked for that no code has (仓颉's and 二笔's
/// wildcard `*`), nor one no board of the app's has (二笔's `/` and `'`). The first's are in every other's.
pub const TABLES: [(&str, &str); 5] = [
    ("engine-wubi", "abcdefghijklmnopqrstuvwxy"),
    ("engine-cangjie", LETTERS),
    ("engine-ziranma", LETTERS),
    ("engine-erbi", "abcdefghijklmnopqrstuvwxyz;,."),
    ("engine-wubipinyin", "abcdefghijklmnopqrstuvwxy"),
];

/// The families a table is typed on.
pub const FAMILIES: [&str; 3] = ["letters", "grouped", "nine"];

// the 18 keys': 双拼's `;` beside their l, which a table does not read there
const G18: [&str; 18] =
    ["q", "we", "rt", "y", "u", "io", "p", "a", "sd", "fg", "h", "jk", "l;", "z", "xc", "v", "bn", "m"];

// a digit's as on a phone; which the user gave it is no matter of the layout's
const NINE: [(&str, &str); 8] =
    [("2", "abc"), ("3", "def"), ("4", "ghi"), ("5", "jkl"), ("6", "mno"), ("7", "pqrs"), ("8", "tuv"), ("9", "wxyz")];

/// The letters, `;`, `,` and `.` a tap types on `layout` while a table is on, one of a key's several too; a swipe or a long
/// press is no code. None on a family no table is typed on.
pub fn typed(layout: &Layout, fragments: &OMap<String, Fragment>) -> String {
    if !FAMILIES.contains(&layout.family.as_str()) {
        return String::new();
    }
    let mut sends: Vec<String> = Vec::new();
    for env in check::table_envs() {
        for row in expand::rows(layout, fragments, &env, None).or_null().unwrap_or_default() {
            let keys = row.items.iter().filter_map(|i| if let Item::Key(k) = i { Some(k) } else { None });
            sends.extend(keys.filter_map(|k| oget(&k.attrs.actions, "send").cloned()));
        }
    }
    let sent = |c: char| {
        sends.iter().any(|s| {
            *s == c.to_string()
                || s.strip_prefix(check::PRESS) == Some(&format!("u{:04x}", u32::from(c)))
                || s.strip_prefix(check::PRESS) == Some(&c.to_string())
        })
    };
    let several: String = match layout.family.as_str() {
        "grouped" => grouped(&check::groups_of(layout, fragments)),
        // 按键 of a digit is none: only a letter and a mark have one
        "nine" => NINE.iter().filter(|(digit, _)| sends.iter().any(|s| s == digit)).map(|(_, l)| *l).collect(),
        _ => String::new(),
    };
    LETTERS.chars().chain([';', ',', '.']).filter(|c| sent(*c) || several.contains(*c)).collect()
}

fn grouped(groups: &[String]) -> String {
    // as NineKeyLetters::custom tells the app's: the groups in any order, a group's letters in theirs
    let mut on: Vec<String> = groups.iter().map(|g| g.replace(' ', "")).collect();
    let mut app = G18.map(String::from);
    on.sort_unstable();
    app.sort_unstable();
    if on == app { LETTERS.into() } else { on.concat() }
}

/// Each table and those of its keys `layout` lacks, empty where it may be typed there; none for a family no table is
/// typed on.
pub fn of(layout: &Layout, fragments: &OMap<String, Fragment>) -> Vec<(&'static str, String)> {
    if !FAMILIES.contains(&layout.family.as_str()) {
        return Vec::new();
    }
    let typed = typed(layout, fragments);
    TABLES.iter().map(|(im, _)| (*im, missing(im, &typed))).collect()
}

/// The keys of table `im` that are not among the `typed`.
pub fn missing(im: &str, typed: &str) -> String {
    let keys = TABLES.iter().find(|(t, _)| *t == im).map_or("", |(_, k)| k);
    keys.chars().filter(|c| !typed.contains(*c)).collect()
}

/// `missing` as a page names them: `C、;`.
pub fn said(missing: &str) -> String {
    missing.chars().map(|c| c.to_ascii_uppercase().to_string()).collect::<Vec<_>>().join("、")
}
