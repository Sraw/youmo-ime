// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! fcitx's INI (`IniFile.kt`), its tree (`ConfigTree.kt`) and its value quoting (`FcitxUtils.escapeForValue`,
//! `unescapeForValue`).
//!
//! Text comes in as `&str`: a platform decodes the file with `String::from_utf8_lossy`, as Kotlin's `readText`
//! turns bad bytes into U+FFFD and keeps the rest.

use youmo_engine::user::source_text::consume_maybe_escaped_value;

/// `ConfigTree`, fcitx's `RawConfig`: children in the order made, reached by `/` paths. [implicit](Self::implicit)
/// is `Configuration::save`'s mark for an option at its default, written as a comment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigTree {
    pub name: String,
    pub value: String,
    pub implicit: bool,
    children: Vec<ConfigTree>,
}

impl ConfigTree {
    pub fn new() -> Self {
        Self::default()
    }

    fn named(name: &str) -> Self {
        ConfigTree { name: name.to_string(), ..Self::default() }
    }

    /// `subItems`.
    pub fn sub_items(&self) -> &[ConfigTree] {
        &self.children
    }

    /// `hasSubItems`.
    pub fn has_sub_items(&self) -> bool {
        !self.children.is_empty()
    }

    /// `find`, `RawConfig::get(path)`.
    pub fn find(&self, path: &str) -> Option<&ConfigTree> {
        let mut at = self;
        for part in path.split('/') {
            at = at.children.iter().find(|c| c.name == part)?;
        }
        Some(at)
    }

    /// `get`, `RawConfig::get(path, true)`: made where missing.
    pub fn at(&mut self, path: &str) -> &mut ConfigTree {
        let mut at = self;
        for part in path.split('/') {
            let i = match at.children.iter().position(|c| c.name == part) {
                Some(i) => i,
                None => {
                    at.children.push(ConfigTree::named(part));
                    at.children.len() - 1
                }
            };
            at = &mut at.children[i];
        }
        at
    }

    /// `leaves`: every childless node's value by path, in order.
    pub fn leaves(&self) -> Vec<(String, String)> {
        fn walk(node: &ConfigTree, prefix: &str, out: &mut Vec<(String, String)>) {
            for child in &node.children {
                let path = if prefix.is_empty() { child.name.clone() } else { format!("{prefix}/{}", child.name) };
                if child.has_sub_items() {
                    walk(child, &path, out);
                } else {
                    out.push((path, child.value.clone()));
                }
            }
        }
        let mut out = Vec::new();
        walk(self, "", &mut out);
        out
    }

    /// `ConfigTree.of`.
    pub fn of<'a>(leaves: impl IntoIterator<Item = (&'a str, &'a str)>) -> Self {
        let mut tree = ConfigTree::new();
        for (path, value) in leaves {
            tree.at(path).value = value.to_string();
        }
        tree
    }
}

// fcitx's trimView: FCITX_WHITESPACE, "\f\n\r\t\v "
fn is_fcitx_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{0B}' | '\u{0C}')
}

// A file from someone's backup may be made to harm: the tree is freed a level a stack frame, a name found among its
// siblings one by one. fcitx's own files go five levels deep and a few hundred lines.
const MOST_LEVELS: usize = 16;
const MOST_LINES: usize = 4096;

fn too_deep(path: &str) -> bool {
    path.split('/').nth(MOST_LEVELS).is_some()
}

/// `IniFile.read`, as `readFromIni`: lines trimmed, `#` lines skipped (a `# Key=Value` default is absent), split at
/// the first `=`, nothing trimmed around it, the value unquoted, a line whose quote closes early skipped.
pub fn read(text: &str) -> ConfigTree {
    let mut tree = ConfigTree::new();
    read_into(text, &mut tree);
    tree
}

/// `IniFile.read(text, into)`.
pub fn read_into(text: &str, into: &mut ConfigTree) {
    let mut group = String::new();
    let mut lines = 0;
    // std::getline splits at \n alone; a \r before it goes with the trim
    for raw in text.split('\n') {
        let line = raw.trim_matches(is_fcitx_space);
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        lines += 1;
        if lines > MOST_LINES {
            return;
        }
        if line.starts_with('[') && line.ends_with(']') {
            group = line[1..line.len() - 1].to_string();
            if !too_deep(&group) {
                into.at(&group);
            }
        } else if let Some(eq) = line.find('=')
            && let Some(value) = unescape_for_value(&line[eq + 1..])
        {
            let name = &line[..eq];
            let path = if group.is_empty() { name.to_string() } else { format!("{group}/{name}") };
            if !too_deep(&path) {
                into.at(&path).value = value;
            }
        }
    }
}

/// `IniFile.write`, as `writeAsIni` without description comments (fcitx never reads them); implicit nodes' lines
/// and headers written with `# `.
pub fn write(tree: &ConfigTree) -> String {
    let mut out = String::new();
    write_node(tree, "", tree.implicit, &mut out);
    out
}

// as RawConfig::isImplicit asks its parents
fn write_node(node: &ConfigTree, path: &str, implicit: bool, out: &mut String) {
    if node.has_sub_items() {
        let mut values = String::new();
        for child in &node.children {
            if child.has_sub_items() && child.value.is_empty() {
                continue;
            }
            if implicit || child.implicit {
                values.push_str("# ");
            }
            values.push_str(&child.name);
            values.push('=');
            values.push_str(&escape_for_value(&child.value));
            values.push('\n');
        }
        if !values.is_empty() {
            if !path.is_empty() {
                out.push_str(if implicit { "# [" } else { "[" });
                out.push_str(path);
                out.push_str("]\n");
            }
            out.push_str(&values);
            out.push('\n');
        }
    }
    for child in &node.children {
        let sub = if path.is_empty() { child.name.clone() } else { format!("{path}/{}", child.name) };
        write_node(child, &sub, implicit || child.implicit, out);
    }
}

fn escaped(c: char) -> Option<char> {
    Some(match c {
        '\\' => '\\',
        '"' => '"',
        '\n' => 'n',
        '\u{0C}' => 'f',
        '\r' => 'r',
        '\t' => 't',
        '\u{0B}' => 'v',
        _ => return None,
    })
}

/// `FcitxUtils.unescapeForValue` (fcitx-utils' stringutils): None where a quote closes before the end, as fcitx's
/// `std::nullopt`; unclosed (its last quote escaped), read whole as an unquoted value.
pub fn unescape_for_value(s: &str) -> Option<String> {
    if s.len() < 2 || !s.starts_with('"') || !s.ends_with('"') {
        return Some(s.to_string());
    }
    let mut value = String::new();
    (consume_maybe_escaped_value(s, 0, "", &mut value) == Some(s.len())).then_some(value)
}

// "\f\r\t\v \"\\\n"
const ESCAPE_CHARS: [char; 8] = ['\u{0C}', '\r', '\t', '\u{0B}', ' ', '"', '\\', '\n'];

/// `FcitxUtils.escapeForValue`: quoted where it has a space, a quote, a backslash or a control character.
pub fn escape_for_value(s: &str) -> String {
    if !s.contains(ESCAPE_CHARS) {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match escaped(c) {
            Some(e) => {
                out.push('\\');
                out.push(e);
            }
            None => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pairs(tree: &ConfigTree) -> Vec<(String, String)> {
        tree.leaves()
    }

    fn owned(v: &[(&str, &str)]) -> Vec<(String, String)> {
        v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
    }

    #[test]
    fn a_commented_line_a_default_reads_as_not_there() {
        assert!(pairs(&read("# PageSize=7\n   # [Fuzzy]\n#L_N=True\n")).is_empty());
    }

    #[test]
    fn nothing_is_trimmed_around_the_equals_sign() {
        assert_eq!(pairs(&read("PageSize = 5\n  Emoji=False  \n")), owned(&[("PageSize ", " 5"), ("Emoji", "False")]));
    }

    #[test]
    fn a_group_header_names_the_group_and_makes_it_even_with_nothing_under_it() {
        let tree = read("[Cangjie]\n[a/b]\nc=1\n");
        assert!(tree.find("Cangjie").is_some());
        assert_eq!(tree.find("a/b/c").map(|n| n.value.as_str()), Some("1"));
    }

    #[test]
    fn a_value_quoted_at_both_ends_is_unescaped_one_whose_quote_closes_early_is_skipped() {
        let tree = read("A=\"x y\\n\"\nB=\"x\"y\"\nC=\"open\nD=a\"b\n");
        assert_eq!(tree.find("A").unwrap().value, "x y\n");
        assert!(tree.find("B").is_none());
        assert_eq!(tree.find("C").unwrap().value, "\"open");
        assert_eq!(tree.find("D").unwrap().value, "a\"b");
    }

    #[test]
    fn a_quote_escaped_at_the_end_leaves_the_value_as_written() {
        assert_eq!(unescape_for_value("\"ab\\\""), Some("\"ab\\\"".to_string()));
        assert_eq!(unescape_for_value("\"a\\qb\""), Some("aqb".to_string()));
        assert_eq!(unescape_for_value("\""), Some("\"".to_string()));
        assert_eq!(unescape_for_value("\"中\\t文\""), Some("中\t文".to_string()));
    }

    #[test]
    fn a_key_may_hold_a_path() {
        assert_eq!(read("Cangjie/AutoSelect=False\n").find("Cangjie/AutoSelect").unwrap().value, "False");
    }

    #[test]
    fn carriage_returns_go_with_the_trim() {
        assert_eq!(pairs(&read("A=1\r\n[G]\r\nB=2\r\n")), owned(&[("A", "1"), ("G/B", "2")]));
    }

    #[test]
    fn writes_leaves_then_groups_implicit_ones_commented_no_descriptions() {
        let mut tree = ConfigTree::new();
        tree.at("A").value = "x y".into();
        let b = tree.at("B");
        b.value = "1".into();
        b.implicit = true;
        tree.at("G").implicit = true;
        let c = tree.at("G/C");
        c.value = "True".into();
        c.implicit = true;
        tree.at("H/D").value = "\"q\"".into();
        assert_eq!(write(&tree), "A=\"x y\"\n# B=1\n\n# [G]\n# C=True\n\n[H]\nD=\"\\\"q\\\"\"\n\n");
    }

    #[test]
    fn what_is_written_reads_back_as_the_same_values() {
        let mut tree = ConfigTree::new();
        tree.at("Tab").value = "a\tb\\c".into();
        tree.at("G/Sub/K").value = "v".into();
        assert_eq!(pairs(&read(&write(&tree))), pairs(&tree));
    }

    #[test]
    fn a_path_too_deep_is_skipped() {
        for row in include_str!("../tests/data/ini_deep.tsv").lines().filter(|l| !l.starts_with('#')) {
            let (text, kept) = row.split_once('\t').unwrap();
            let got: Vec<_> =
                pairs(&read(&text.replace("\\n", "\n"))).iter().map(|(p, v)| format!("{p}={v}")).collect();
            assert_eq!(got.join(";"), kept, "{text}");
        }
    }

    // both run the stack or the clock out where they are read whole
    #[test]
    fn a_file_made_to_harm_reads_as_little() {
        let deep = "/".repeat(200_000);
        assert!(pairs(&read(&format!("{deep}=x\n[{deep}]\na=1\n"))).is_empty());
        let many: String = (0..1_000_000).map(|i| format!("k{i}=x\n")).collect();
        let kept = pairs(&read(&many));
        assert_eq!((kept.len(), kept[4095].0.as_str()), (4096, "k4095"));
    }

    #[test]
    fn a_bracket_alone_is_no_header() {
        assert_eq!(pairs(&read("[\nA=1\n")), owned(&[("A", "1")]));
    }
}
