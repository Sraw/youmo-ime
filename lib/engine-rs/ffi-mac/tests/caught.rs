//! Every function Swift calls catches a panic: `try!` in UniFFI's Swift ends the process on one, with its message.

use std::path::Path;

// a store to an atomic, an empty value and a number: nothing in them panics
const PLAIN: [&str; 3] = ["pub fn dark(", "pub fn new(", "pub fn mac_notice_ms("];

fn uncaught(file: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(file).unwrap();
    let lines: Vec<&str> = text.lines().take_while(|l| *l != "#[cfg(test)]").collect();
    let mut found = Vec::new();
    for (at, _) in lines.iter().enumerate().filter(|(_, l)| **l == "#[uniffi::export]") {
        let item = &lines[at + 1..];
        let item = &item[..=item.iter().position(|l| *l == "}").unwrap()];
        let inside = if item[0].starts_with("impl") { "    " } else { "" };
        let mut functions = item.iter().enumerate().filter(|(_, l)| l.starts_with(&format!("{inside}pub fn ")));
        assert!(functions.clone().next().is_some(), "{}:{}: nothing seen", file.display(), at + 2);
        found.extend(functions.by_ref().filter_map(|(first, name)| {
            let end = format!("{inside}}}");
            let mut body = item[first..].iter().take_while(|l| **l != end);
            let fine = PLAIN.iter().any(|p| name.trim().starts_with(p)) || body.any(|l| l.contains("caught("));
            (!fine).then(|| format!("{}: {}", file.display(), name.trim()))
        }));
    }
    found
}

#[test]
fn every_exported_function_catches_a_panic() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let found: Vec<_> = ["engine", "field", "fields", "keys", "place"]
        .iter()
        .flat_map(|f| uncaught(&src.join(format!("{f}.rs"))))
        .collect();
    assert!(found.is_empty(), "not caught: {found:#?}");
}
