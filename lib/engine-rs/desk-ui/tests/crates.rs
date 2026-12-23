//! What may depend on what: this crate and `wire` are loaded into every program that takes text on Windows, and what
//! the desktops share lies in one place.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

// the names under `[dependencies]` of a crate of this workspace, with the folder of each that is one too
fn needs(krate: &str) -> Vec<(String, Option<String>)> {
    let text = std::fs::read_to_string(root().join(krate).join("Cargo.toml")).unwrap();
    let all = text.split("\n[dependencies]\n").nth(1).unwrap_or_default().split("\n[").next().unwrap_or_default();
    let line = |l: &str| {
        let (name, what) = l.split_once('=')?;
        let path = what.split_once("path = \"../").and_then(|(_, p)| p.split_once('"')).map(|(p, _)| p.to_owned());
        (!l.starts_with('#')).then(|| (name.trim().to_owned(), path))
    };
    all.lines().filter_map(line).collect()
}

#[test]
fn what_every_program_loads_has_no_desk_in_it_and_the_wire_nothing_at_all() {
    assert_eq!(needs("wire"), []);
    assert!(needs("desk").iter().any(|n| n.0 == "youmo-engine"), "the list is read");
    let (mut seen, mut left) = (BTreeSet::new(), vec!["desk-ui".to_owned()]);
    while let Some(krate) = left.pop() {
        for (name, path) in needs(&krate) {
            assert!(!["youmo-desk", "youmo-typist"].contains(&name.as_str()), "{krate} needs {name}");
            left.extend(path.filter(|p| seen.insert(p.clone())));
        }
    }
    assert!(seen.contains("wire") && seen.contains("board"), "{seen:?}");
}

#[test]
fn what_the_desktops_share_has_no_copy_left_in_windows() {
    let win = root().join("../../win");
    assert!(win.join("tsf-win/src/service.rs").exists());
    for gone in [
        "tsf-win/src/page.rs",
        "tsf-win/src/reply.rs",
        "tsf-win/src/spaces.rs",
        "tsf-win/src/keys.rs",
        "settings/ui",
        "settings/test",
    ] {
        assert!(!win.join(gone).exists(), "{gone}");
    }
}
