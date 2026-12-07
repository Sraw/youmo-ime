//! Kotlin `XmlTest`: the engine's own reader of the XML the formats use, its errors with lines.
use super::*;

fn ok(source: &str) -> XmlElement {
    match parse(source, false) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => panic!("{source:?}: {p:?}"),
    }
}

fn failed(source: &str) -> Vec<crate::parsed::Problem> {
    match parse(source, false) {
        Parsed::Failed(p) => p,
        Parsed::Ok { .. } => panic!("{source:?} read"),
    }
}

#[test]
fn elements_attributes_and_lines() {
    let root = ok(
        "<?xml version=\"1.0\"?>\n<!-- a comment -->\n<a x=\"1\" y='two'>\n  <b/>\n  <c z=\"&lt;&amp;&gt;&quot;&apos;&#65;&#x1F600;\"> </c>\n</a>",
    );
    assert_eq!("a", root.name);
    assert_eq!(3, root.line);
    assert_eq!(Some("1"), root.get("x"));
    assert_eq!(Some("two"), root.get("y"));
    assert_eq!(vec!["b", "c"], root.children.iter().map(|c| c.name.as_str()).collect::<Vec<_>>());
    let c: Vec<&XmlElement> = root.all("c").collect();
    assert_eq!(1, c.len());
    assert_eq!(Some("<&>\"'A😀"), c[0].get("z"));
    assert_eq!(5, c[0].line);
}

#[test]
fn stray_text_and_non_ascii_names_are_problems() {
    // a line ended by LF, by a lone CR, or by CRLF (one line, not two): the stray word on line 3
    for nl in ["\n", "\r", "\r\n"] {
        let p = failed(&format!("<a>{nl}<b/>{nl}  oops{nl}</a>"));
        assert_eq!(1, p.len());
        assert_eq!(3, p[0].line, "line end {nl:?}");
        assert!(p[0].message.contains("oops"), "{p:?}");
    }
    failed("<键/>");
    failed("<a 名=\"1\"/>");
    failed("<a>&#99999999;</a>");
}

#[test]
fn a_prefixed_element_is_a_problem_and_xsi_attributes_are_left_alone() {
    let p = failed("<l:keyboard xmlns:l=\"x\"/>");
    assert_eq!(1, p.len());
    assert!(p[0].message.contains("prefix"), "{p:?}");
    let qwerty = include_str!("../../../../keyboard-scene/src/commonMain/layouts/qwerty.xml");
    let with_xsi = qwerty.replacen(
        "<keyboard ",
        "<keyboard xmlns:xsi=\"http://www.w3.org/2001/XMLSchema-instance\" xsi:schemaLocation=\"https://youmo-ime/layout/1 layout-1.xsd\" ",
        1,
    );
    let r = crate::layout::reader::layout(&with_xsi);
    assert!(r.value().is_some(), "{:?}", r.problems());
}

#[test]
fn mismatched_tag_is_a_problem_on_its_line() {
    let p = failed("<a>\n<b>\n</a>");
    assert_eq!(1, p.len());
    assert_eq!(3, p[0].line);
}

#[test]
fn duplicate_attribute_doctype_cdata_and_trailing_text_are_problems() {
    for s in [
        "<a x=\"1\" x=\"2\"/>",
        "<!DOCTYPE a><a/>",
        "<a><![CDATA[x]]></a>",
        "<a/><b/>",
        "<a>",
        "<a x=1/>",
        "<a>&nbsp;</a>",
        "",
    ] {
        failed(s);
    }
}

#[test]
fn too_deep_is_a_problem() {
    let deep = "<a>".repeat(MAX_DEPTH + 1) + &"</a>".repeat(MAX_DEPTH + 1);
    assert!(!failed(&deep).is_empty());
    ok(&("<a>".repeat(MAX_DEPTH) + &"</a>".repeat(MAX_DEPTH)));
}

#[test]
fn an_attribute_values_line_breaks_and_tabs_are_spaces_but_references_stay() {
    let a = ok("<a x=\"1\n2\r\n3\r4\t5\" y=\"6&#10;7\">\n</a>");
    assert_eq!(Some("1 2 3 4 5"), a.get("x"));
    assert_eq!(Some("6\n7"), a.get("y"));
}

#[test]
fn references_to_what_xml_forbids_are_problems() {
    for r in ["&#1;", "&#x8;", "&#xB;", "&#x1F;", "&#xFFFE;", "&#xFFFF;"] {
        failed(&format!("<a x=\"{r}\"/>"));
    }
    ok("<a x=\"&#9;&#xA;&#xD;&#x20;\"/>");
    for r in ["&#0;", "&#1114112;", "&#x110000;", "&#xD800;", "&#xDFFF;"] {
        failed(&format!("<a x=\"{r}\"/>"));
    }
    ok("<a x=\"&#x10FFFF;\"/>");
    // written as they are: dropped, before a reference and after one, and between elements
    for c in ['\u{0}', '\u{1}', '\u{B}', '\u{1F}', '\u{FFFE}', '\u{FFFF}'] {
        assert_eq!(Some("ab"), ok(&format!("<a x=\"a{c}b\"/>")).get("x"), "{}", c as u32);
        assert_eq!(Some("&b"), ok(&format!("<a x=\"&amp;{c}b\"/>")).get("x"), "{}", c as u32);
        assert_eq!(Some("a&b"), ok(&format!("<a x=\"a{c}&amp;b\"/>")).get("x"), "{}", c as u32);
        ok(&format!("<a> {c} </a>"));
    }
    for c in ['\t', '\n', '\r', ' ', '\u{FFFD}', '\u{FEFF}'] {
        assert!(allows(c), "{}", c as u32);
    }
}

#[test]
fn the_size_limit_a_double_hyphen_in_a_comment_and_a_leading_bom() {
    failed(&format!("<a>{}</a>", " ".repeat(MAX_CHARS)));
    failed("<!-- a -- b --><a/>");
    assert_eq!("a", ok("\u{FEFF}<a/>").name);
}

#[test]
fn offsets_where_asked_for() {
    let text = "<!-- <x a=\"no\"/> -->\n<a x = 'one'\n   y=\"t&amp;o\"><b z=\">\"/> </a>";
    let root = match parse(text, true) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => panic!("{p:?}"),
    };
    let a = root.offsets.as_ref().unwrap();
    let value = |o: &XmlOffsets, k: &str| o.values.iter().find(|(n, _)| n == k).unwrap().1.clone();
    assert_eq!(text.find("<a").unwrap(), a.from);
    assert_eq!(text.find("><b").unwrap(), a.close);
    assert_eq!(text.len(), a.to);
    assert_eq!("one", &text[value(a, "x")]);
    assert_eq!("t&amp;o", &text[value(a, "y")]);
    let b = root.children[0].offsets.as_ref().unwrap();
    assert_eq!("<b z=\">\"/>", &text[b.from..b.to]);
    assert_eq!(text.find("/> </a>").unwrap(), b.close);
    assert!(ok(text).offsets.is_none());
}
