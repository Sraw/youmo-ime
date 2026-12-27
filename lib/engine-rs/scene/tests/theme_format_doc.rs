//! Kotlin ThemeFormatDocTest: docs/theme-format.md's tables, which theme authors read, are the engine's own lists.
use std::collections::BTreeSet;
use std::path::PathBuf;
use youmo_scene::icons;
use youmo_scene::theme::{colors, values};

fn doc() -> String {
    std::fs::read_to_string(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../docs/theme-format.md")).unwrap()
}

/// The names in backquotes in `s`.
fn quoted(s: &str) -> impl Iterator<Item = String> + '_ {
    s.split('`').skip(1).step_by(2).map(str::to_string)
}

/// The first cells of the tables in the section headed `heading`.
fn rows(doc: &str, heading: &str) -> Vec<String> {
    let section = doc.split("\n## ").find(|s| s.starts_with(&format!("{heading}\n")));
    let name = |l: &str| {
        let (cell, _) = l.strip_prefix("| `")?.split_once("` |")?;
        cell.bytes().all(|b| b.is_ascii_lowercase() || b == b'-').then(|| cell.to_string())
    };
    section.unwrap_or_else(|| panic!("no section ## {heading}")).lines().filter_map(name).collect()
}

fn sorted(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut all: Vec<String> = names.into_iter().collect();
    all.sort_unstable();
    all
}

#[test]
fn the_property_table_is_the_readers_properties() {
    let rows = rows(&doc(), "属性");
    assert_eq!("fill", rows[0]);
    assert_eq!(sorted(values::properties()), sorted(rows));
}

#[test]
fn the_reserved_table_is_the_readers_reserved_names() {
    let rows = rows(&doc(), "保留名单");
    assert_eq!("height", rows[0]);
    assert_eq!(sorted(values::RESERVED_NAMES.map(String::from)), sorted(rows));
}

#[test]
fn the_system_colours_are_the_readers() {
    let doc = doc();
    let section = doc.split_once("#### 系统颜色\n").unwrap().1.split("\n#").next().unwrap();
    // a `group-N` row is one of each N the line `N 取…` has
    let steps = quoted(section.lines().find(|l| l.starts_with("N 取")).unwrap());
    let steps: Vec<String> = steps.filter(|n| n.bytes().all(|b| b.is_ascii_digit())).collect();
    let named = section.lines().filter_map(|l| l.strip_prefix("| `")?.split_once("` |"));
    let documented = named.flat_map(|(name, _)| match name.strip_suffix("-N") {
        Some(group) => steps.iter().map(|n| format!("{group}-{n}")).collect(),
        None => vec![name.to_string()],
    });
    assert_eq!(colors::system_names().into_iter().collect::<BTreeSet<_>>(), documented.collect());
}

#[test]
fn the_built_in_icons_table_is_the_icons() {
    let doc = doc();
    let table = doc.split_once("自带图标的名字：\n").unwrap().1.lines().map(str::trim).skip_while(|l| l.is_empty());
    let documented: BTreeSet<String> = table.take_while(|l| l.starts_with('|')).flat_map(quoted).collect();
    let all =
        [&icons::RETURN[..], &icons::KEYS, &[icons::SHORT_TEXT], &icons::COMMANDS, &icons::TOOLBAR, &icons::PANEL];
    assert_eq!(all.concat().into_iter().map(String::from).collect::<BTreeSet<_>>(), documented);
    assert!(documented.iter().all(|name| icons::is_icon(name)));
}
