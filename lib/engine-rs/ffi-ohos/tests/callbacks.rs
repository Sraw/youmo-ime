//! The ArkTS functions this library calls, by its source: they run only on a device.

use std::fs;
use std::path::Path;

/// What each function type in [source] says after its lifetime, blanks and line breaks taken out.
fn functions(source: &str) -> Vec<String> {
    let source: String = source.chars().filter(|c| !c.is_whitespace()).collect();
    source.split("Function<'").skip(1).filter_map(|f| f.split_once(',')).map(|(_, args)| args.to_string()).collect()
}

fn apart(args: &str) -> bool {
    !args.starts_with('(') || args.starts_with("()")
}

/// A bare tuple crosses as one array, and the function gets no second argument: a skin's pictures were never read so.
#[test]
fn a_callback_of_several_arguments_takes_them_apart() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut seen = 0;
    for file in
        fs::read_dir(src).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "rs"))
    {
        for args in functions(&fs::read_to_string(&file).unwrap()) {
            seen += 1;
            let start: String = args.chars().take(80).collect();
            assert!(apart(&args), "FnArgs<(…)> in {}: {start}", file.display());
        }
    }
    assert!(seen > 0);
}

#[test]
fn a_type_broken_over_lines_is_seen() {
    let broken = |args: &str| format!("type Ask<'a> = Function<\n    'a,\n    {args},\n    f64,\n>;");
    let one = |source: &str| {
        let found = functions(source);
        assert_eq!(found.len(), 1, "{source}");
        apart(&found[0])
    };
    assert!(!one(&broken("(\n        u32,\n        i32,\n    )")));
    assert!(one(&broken("FnArgs<(u32, i32)>")));
    assert!(one("Function<'_, (), f64>"));
}

/// Else a picture's pixels are held until the whole skin is in, and a skin of many holds them all at once.
#[test]
fn a_themes_callback_lets_go_of_its_handles_as_it_returns() {
    let themes = include_str!("../src/themes.rs");
    let calls: Vec<&str> = themes.lines().filter(|l| l.contains(".call(")).collect();
    assert!(!calls.is_empty());
    for line in calls {
        assert!(line.contains("run_in_scope("), "outside a handle scope: {line}");
    }
}
