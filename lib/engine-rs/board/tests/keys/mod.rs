//! The golden files of parity/ (ime-eval's KeyParity at the tag v0.7.3), in keys/ where a name has no folder. A line's fields are apart by
//! tabs, a tab, line break or backslash in one escaped.

use std::fmt::Display;

pub fn same(name: &str, run: impl FnMut(&[&str]) -> Vec<String>) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity");
    let dir = if name.contains('/') { dir.into() } else { format!("{dir}/keys") };
    youmo_golden::hold_fields(&dir, name, run);
}

pub fn or_null<T: Display>(v: Option<T>) -> String {
    v.map_or("null".into(), |v| v.to_string())
}

macro_rules! said {
    ($($v:expr),* $(,)?) => { vec![$($v.to_string()),*] };
}
pub(crate) use said;
