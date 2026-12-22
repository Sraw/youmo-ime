//! The ArkTS functions this library calls, by its source: they run only on a device.

use std::fs;
use std::path::Path;

/// A bare tuple crosses as one array, and the function gets no second argument: a skin's pictures were never read so.
#[test]
fn a_callback_of_several_arguments_takes_them_apart() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for file in
        fs::read_dir(src).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs"))
    {
        for line in fs::read_to_string(&file).unwrap().lines() {
            let Some((_, args)) = line.split_once("Function<'").and_then(|(_, f)| f.split_once(", ")) else { continue };
            seen += 1;
            assert!(!args.starts_with('(') || args.starts_with("()"), "FnArgs<(…)> in {}: {line}", file.display());
        }
    }
    assert!(seen > 0);
}
