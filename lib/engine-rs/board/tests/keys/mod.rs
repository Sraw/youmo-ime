//! The golden files of parity/ (ime-eval's KeyParity), in keys/ where a name has no folder. A line's fields are apart by
//! tabs, a tab, line break or backslash in one escaped.

use std::fmt::Display;

pub fn same(name: &str, mut run: impl FnMut(&[&str]) -> Vec<String>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity");
    let dir = if name.contains('/') { dir.into() } else { format!("{dir}/keys") };
    let input = std::fs::read_to_string(format!("{dir}/{name}-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/{name}.tsv")).unwrap();
    assert_eq!(input.split('\n').count(), expected.split('\n').count(), "{name}: line count");
    for (i, (l, e)) in input.split_terminator('\n').zip(expected.split_terminator('\n')).enumerate() {
        let fields: Vec<String> = l.split('\t').map(unescape).collect();
        let made = run(&fields.iter().map(String::as_str).collect::<Vec<_>>());
        let expected: Vec<String> = e.split('\t').map(unescape).collect();
        assert_eq!(made, expected, "{name}.tsv line {}: {l}", i + 1);
    }
}

fn unescape(s: &str) -> String {
    let mut chars = s.chars();
    let mut out = String::new();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next().unwrap() {
                't' => '\t',
                'n' => '\n',
                'r' => '\r',
                other => other,
            },
            _ => c,
        });
    }
    out
}

pub fn or_null<T: Display>(v: Option<T>) -> String {
    v.map_or("null".into(), |v| v.to_string())
}

macro_rules! said {
    ($($v:expr),* $(,)?) => { vec![$($v.to_string()),*] };
}
pub(crate) use said;
