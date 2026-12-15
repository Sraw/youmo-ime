//! Every case of every layer through the library, as each binding's test build runs it.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

#[test]
fn every_case_replays_as_its_golden_file() {
    let report = youmo_replay::check(&root(), None);
    let failed: Vec<&str> = report.lines().filter(|l| !l.ends_with("\tok")).collect();
    assert_eq!(failed, ["replay 163 cases, 0 failed"], "{report}");
}

#[test]
fn a_script_replays_alone_as_in_the_check() {
    let (_, script, expected) = youmo_replay::cases(&root(), "host").swap_remove(3);
    assert_eq!(youmo_replay::replay("host", &script, &root()), expected);
}

#[test]
fn a_missing_file_is_a_line_not_a_panic() {
    let got = youmo_replay::replay("host", "> activate 1", Path::new("/nonexistent"));
    let under = Path::new("/nonexistent").join("");
    assert!(got.starts_with(&format!("! panic: {}", under.display())), "{got}");
}

#[test]
fn an_unknown_layer_is_a_line() {
    assert_eq!(youmo_replay::replay("voice", "", &root()), "! no layer voice\n");
}
