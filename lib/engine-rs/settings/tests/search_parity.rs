//! Settings search as Kotlin's `SettingsSearch` finds (parity/settings/search-*, written by the app's
//! SettingsSearchParityTest from its own index).
// contract: parity/settings/search-*, the app's own index searched by Kotlin SettingsSearch

use youmo_settings::search::{Entry, Kind, SettingsSearch};

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        match (c, c == '\\') {
            (_, true) => match chars.next() {
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                Some(n) => out.push(n),
                None => out.push(c),
            },
            _ => out.push(c),
        }
    }
    out
}

fn list(s: &str) -> Vec<String> {
    if s.is_empty() { Vec::new() } else { s.split('\u{1f}').map(String::from).collect() }
}

#[test]
fn rust_finds_what_kotlin_finds() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/settings");
    let index = std::fs::read_to_string(format!("{dir}/search-index.tsv")).unwrap();
    let entries: Vec<Entry<usize>> = index
        .lines()
        .enumerate()
        .map(|(at, line)| {
            let f: Vec<String> = line.split('\t').map(unescape).collect();
            let kind = match f[0].as_str() {
                "PAGE" => Kind::Page,
                "SETTING" => Kind::Setting,
                "VALUE" => Kind::Value,
                _ => Kind::Command,
            };
            Entry {
                title: f[3].clone(),
                summary: f[4].clone(),
                path: list(&f[5]),
                target: at,
                id: f[1].clone(),
                kind,
                keywords: list(&f[6]),
                demoted: f[2] == "true",
            }
        })
        .collect();
    assert!(entries.len() > 100);
    let search = SettingsSearch::new(entries);
    let expected = std::fs::read_to_string(format!("{dir}/search.tsv")).unwrap();
    let mut wrong = Vec::new();
    for line in expected.lines() {
        let (query, _) = line.split_once('\t').unwrap();
        let found: Vec<String> = search
            .find(query)
            .iter()
            .map(|f| format!("{}{}", f.entry.target, f.alias.map(|a| format!("={a}")).unwrap_or_default()))
            .collect();
        let made = format!("{query}\t{}", found.join(";"));
        if made != line {
            wrong.push(format!("kotlin {line}\nrust   {made}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} of {} differ:\n{}",
        wrong.len(),
        expected.lines().count(),
        wrong.iter().take(10).cloned().collect::<Vec<_>>().join("\n")
    );
}
