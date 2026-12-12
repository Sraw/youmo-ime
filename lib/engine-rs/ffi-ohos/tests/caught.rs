//! Every function ArkTS calls catches a panic: one unwinding out of N-API's extern "C" aborts the whole input method.

use std::path::Path;

fn uncaught(file: &Path) -> Vec<String> {
    let text = std::fs::read_to_string(file).unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let mut found = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        // the host build leaves out what only the ohos one exports: `cfg_attr` is that same attribute
        let attr = line.strip_prefix(r#"#[cfg_attr(target_env = "ohos", "#).or_else(|| line.strip_prefix("#["));
        let Some(args) = attr.and_then(|a| a.strip_prefix("napi_derive_ohos::napi").or_else(|| a.strip_prefix("napi")))
        else {
            continue;
        };
        if ["catch_unwind", "object", "string_enum"].iter().any(|a| args.contains(a)) {
            continue;
        }
        let item = lines[i + 1..].iter().find(|l| !l.starts_with("#[") && !l.starts_with("///")).unwrap_or(&"");
        let item = item.strip_prefix("pub ").unwrap_or(item);
        if item.starts_with("fn ") || item.starts_with("async fn ") {
            found.push(format!("{}:{}", file.display(), i + 1));
        }
    }
    found
}

#[test]
fn every_exported_function_catches_a_panic() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(src).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            found.extend(uncaught(&path));
        }
    }
    assert!(found.is_empty(), "#[napi] without catch_unwind: {found:?}");
}
