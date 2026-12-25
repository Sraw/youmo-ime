//! Kotlin `TableKeys`: which code tables a layout for letters has every key of.
use super::check;
use super::model::*;
use crate::engine::expand::{self, Item};
use crate::kt::{OMap, oget};

const LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";

/// The keys each table's codes are typed with, by its input method: 二笔 has codes with `;`, and `*` stands for any key
/// of a 仓颉 or 二笔 code. The first's are in every other's.
pub const TABLES: [(&str, &str); 5] = [
    ("engine-wubi", "abcdefghijklmnopqrstuvwxy"),
    ("engine-cangjie", "abcdefghijklmnopqrstuvwxyz*"),
    ("engine-ziranma", LETTERS),
    ("engine-erbi", "abcdefghijklmnopqrstuvwxyz;*"),
    ("engine-wubipinyin", "abcdefghijklmnopqrstuvwxy"),
];

/// The letters, `;` and `*` a tap types on `layout` while a table is on; a swipe or a long press is no code.
pub fn typed(layout: &Layout, fragments: &OMap<String, Fragment>) -> String {
    let mut sends: Vec<String> = Vec::new();
    for env in check::table_envs() {
        for row in expand::rows(layout, fragments, &env, None).or_null().unwrap_or_default() {
            let keys = row.items.iter().filter_map(|i| if let Item::Key(k) = i { Some(k) } else { None });
            sends.extend(keys.filter_map(|k| oget(&k.attrs.actions, "send").cloned()));
        }
    }
    let types = |c: &char| {
        sends.iter().any(|s| {
            *s == c.to_string()
                || s.strip_prefix(check::PRESS) == Some(&format!("u{:04x}", u32::from(*c)))
                || s.strip_prefix(check::PRESS) == Some(&c.to_string())
        })
    };
    LETTERS.chars().chain([';', '*']).filter(types).collect()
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
