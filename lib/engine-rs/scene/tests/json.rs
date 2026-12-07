//! Kotlin Json's refusals: the same line and message for each kind of bad file.
use youmo_scene::json::{env_json, parse};
use youmo_scene::parsed::Parsed;

fn refused(text: &str) -> (i32, String) {
    match parse(text) {
        Parsed::Failed(p) => (p[0].line, p[0].message.clone()),
        Parsed::Ok { .. } => panic!("{text} read"),
    }
}

#[test]
fn bad_json_is_refused_as_kotlin_refuses_it() {
    assert_eq!((1, "text after the value".to_string()), refused("{} x"));
    assert_eq!((2, "\"a\" given twice".to_string()), refused("{\"a\": 1,\n\"a\": 2}"));
    assert_eq!((1, "',' or '}' was to be here".to_string()), refused("{\"a\": 1 \"b\"}"));
    assert_eq!((1, "a control character in a string".to_string()), refused("\"a\tb\""));
    assert_eq!((1, "\\u needs four hex digits".to_string()), refused("\"\\u12\""));
    assert_eq!((1, "\\x is no escape".to_string()), refused("\"\\x\""));
    assert_eq!((1, "'+' where a value was to be".to_string()), refused("+1"));
    assert_eq!((1, "not a value".to_string()), refused("tru"));
    assert_eq!((1, "nested over 32 deep".to_string()), refused(&"[".repeat(33)));
    assert_eq!((3, "the file ends where a value was to be".to_string()), refused("[1,\n\n"));
    assert!(matches!(parse("\u{FEFF}{\"a\": [1.5e3, -0, true, null, \"\\ud83d\\ude00\"]}"), Parsed::Ok { .. }));
}

#[test]
fn an_env_is_refused_where_kotlin_refuses_it() {
    let no = |text: &str| match env_json::read(text) {
        Parsed::Failed(p) => (p[0].line, p[0].message.clone()),
        Parsed::Ok { .. } => panic!("{text} read"),
    };
    assert_eq!((1, "\"density\" is to be given".to_string()), no(r#"{"width": 1, "height": 1}"#));
    assert_eq!((1, "no member \"wide\" here".to_string()), no(r#"{"width": 1, "height": 1, "density": 1, "wide": 2}"#));
    assert_eq!(
        (1, "width, height and density are to be above 0".to_string()),
        no(r#"{"width": 0, "height": 1, "density": 1}"#)
    );
    assert_eq!(
        (1, "\"shift\" is one of none|once|lock, not \"up\"".to_string()),
        no(r#"{"width": 1, "height": 1, "density": 1, "shift": "up"}"#)
    );
    assert_eq!(
        (2, "no key state \"held\"".to_string()),
        no("{\"width\": 1, \"height\": 1, \"density\": 1, \"states\":\n{\"a\": [\"held\"]}}")
    );
}
