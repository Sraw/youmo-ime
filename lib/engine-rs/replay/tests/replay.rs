//! Every case of every layer through the library, as each binding's test build runs it.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Each case's answers to its own golden file, under `PARITY_RECORD=1`.
fn record(root: &Path) {
    let parity = root.join("lib/engine-rs/parity");
    for (layer, _) in youmo_replay::CASES {
        for (name, script, _) in youmo_replay::cases(root, layer) {
            let got = youmo_replay::replay(layer, &script, root);
            assert!(!got.starts_with("! "), "{layer} {name}: {got}");
            match *layer {
                "engine" | "host" => youmo_golden::hold(parity.join(layer).join(name + ".tsv"), &got),
                // after the shot's own line
                "scene" => youmo_golden::hold(
                    root.join(format!("lib/keyboard-scene/src/commonTest/data/snapshots/{name}.txt")),
                    got.split_once('\n').expect("a shot's lines").1,
                ),
                _ => {
                    let golden = ["tsv", "txt"].map(|e| parity.join(format!("{name}.{e}")));
                    youmo_golden::hold(golden.iter().find(|p| p.exists()).expect("a golden file"), &got);
                }
            }
        }
    }
}

#[test]
fn every_case_replays_as_its_golden_file() {
    if youmo_golden::recording() {
        record(&root());
    }
    let report = youmo_replay::check(&root(), None);
    let failed: Vec<&str> = report.lines().filter(|l| !l.ends_with("\tok")).collect();
    assert_eq!(failed, ["replay 163 cases, 0 failed"], "{report}");
}

#[test]
fn a_script_replays_alone_as_in_the_check() {
    // the recording beside this one may have half a file written
    if youmo_golden::recording() {
        return;
    }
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
