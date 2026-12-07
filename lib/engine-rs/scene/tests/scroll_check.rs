//! Kotlin layout/ScrollCheckTest: the scroll column as the checker holds it, and the number board it took the marks keys of.
mod common;
use common::{src, test_data};
use youmo_scene::layout::check::{self, Finding, Report, Sources};
use youmo_scene::layout::reader;

fn sources() -> Sources {
    let boards = [
        "emoji-search",
        "emoji",
        "emoticon",
        "expanded-side",
        "k14",
        "k18",
        "nine",
        "number-row",
        "number",
        "qwerty",
        "symbols",
        "zhuyin-nine",
        "zhuyin",
    ];
    Sources::new(
        boards.iter().map(|b| (b.to_string(), test_data(&format!("{b}.xml")))).collect(),
        vec![("grouped-bottom".into(), test_data("grouped-bottom.xml"))],
    )
}

fn own(id: &str) -> String {
    test_data(&format!("{id}.xml")).replacen(&format!("id=\"{id}\""), &format!("id=\"my-{id}\" based-on=\"{id}\""), 1)
}

fn check_with(text: &str, strict: bool) -> Report {
    check::check(text, &sources(), "0.6.1", None, strict)
}

fn check(text: &str) -> Report {
    check_with(text, true)
}

fn uat(name: &str) -> String {
    std::fs::read_to_string(src().join(format!("../../../uat/fixtures/layouts/{name}"))).unwrap()
}

// a number board on every pad
fn every() -> String {
    own("number").replacen("family=\"number\"", &format!("family=\"number\" pads=\"{}\"", reader::PADS.join(" ")), 1)
}

// the number board as 0.6.2 shipped it, its keys of no name in a row of their own: one made from it is one's own
fn number062() -> String {
    test_data("layout-check/number-062.xml").replacen("id=\"number\"", "id=\"my-number\" based-on=\"number\"", 1)
}

/// Kotlin's `replace(Regex("<start[^>]*/>"), with)`.
fn replace_tags(text: &str, start: &str, with: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(start) {
        let after = &rest[i + start.len()..];
        let Some(end) = after.find('>') else { break };
        out.push_str(&rest[..i]);
        if after[..end].ends_with('/') {
            out.push_str(with);
        } else {
            out.push_str(&rest[i..i + start.len() + end + 1]);
        }
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}

// a board made from 0.6.2's number board, its + - * / and the rest where the scroll column now is: as it was
#[test]
fn a_board_made_from_062s_number_board_is_checked_as_then() {
    for strict in [true, false] {
        let r = check_with(&number062(), strict);
        assert!(r.errors.is_empty(), "strict {strict}: {:?}", r.errors);
        assert!(r.warnings.is_empty(), "strict {strict}: {:?}", r.warnings);
        assert!(r.commits.is_empty(), "strict {strict}: {:?}", r.commits);
        assert_eq!("0.6.1", r.min_app, "strict {strict}: based-on= is all it asks");
    }
}

// what the pad lacks, its keys and the column's list there by default counted
#[test]
fn a_scroll_column_holds_what_a_pad_lacks() {
    let every = every();
    let w = check(&every).warnings;
    assert!(!w.iter().any(|f| ["scroll-tight", "bottom-left", "narrow"].contains(&f.key.as_str())), "{w:?}");
    let lacks = |a: &str, b: &str| vec![vec![a.to_string(), b.to_string()]];
    let rows = [
        ("the app's column: the marks in it", every.clone(), vec![]),
        ("no column: the pad lacks its marks", replace_tags(&every, "<slot id=\"side\"", ""), lacks("full", "-")),
        (
            "a nine column: that list has no -",
            every.replace("kind=\"scroll\" list=\"number\"", "kind=\"scroll\" list=\"nine\""),
            lacks("full", "-"),
        ),
        (
            "the number column and no . key: that list has no .",
            replace_tags(&every, "<key id=\".\"", "<gap width=\"12\"/>"),
            lacks("full", "."),
        ),
        ("ST-225's file: a nine column on every pad", uat("uat-number-nine-column.layout"), lacks("full", "-")),
    ];
    for (why, board, want) in rows {
        let got: Vec<Vec<String>> =
            check(&board).warnings.into_iter().filter(|f| f.key == "pad-lacks").map(|f| f.args).collect();
        assert_eq!(want, got, "{why}");
    }
}

// a column's items under 20 dp along it: told once, at its line
#[test]
fn a_scroll_column_too_tight_is_told() {
    let board = own("number");
    let tight = |show: &str, width: &str| {
        board.replace(
            "kind=\"scroll\" list=\"number\" width=\"16\"",
            &format!("kind=\"scroll\" list=\"number\" direction=\"horizontal\" show=\"{show}\" width=\"{width}\""),
        )
    };
    let second = board.replace(
        "</keyboard>",
        "<row>\n<slot kind=\"scroll\" list=\"number\" direction=\"horizontal\" show=\"8\" width=\"16\"/><gap width=\"fill\"/></row>\n</keyboard>",
    );
    let rows = [
        ("eight in 16 %", tight("8", "16"), Some("<slot id=\"side\"")),
        // the narrowest screen is 344 dp: 23 % in four is 19.8 dp an item, 24 % 20.6
        ("four in 23 %", tight("4", "23"), Some("<slot id=\"side\"")),
        ("four in 24 %", tight("4", "24"), None),
        ("the app's column", board.clone(), None),
        ("two columns: each told at its own line", second, Some("show=\"8\"")),
    ];
    for (why, text, at) in rows {
        let told: Vec<Finding> = at
            .map(|mark| {
                Finding::new(text.lines().position(|l| l.contains(mark)).unwrap() as i32 + 1, "scroll-tight", vec![])
            })
            .into_iter()
            .collect();
        let got: Vec<Finding> = check(&text).warnings.into_iter().filter(|f| f.key == "scroll-tight").collect();
        assert_eq!(told, got, "{why}");
    }
}

// the nine keys' side column is the nine-side slot: a scroll column of the same list does not stand for it
#[test]
fn a_scroll_column_is_not_the_nine_keys_side_column() {
    let nine = own("nine").replace("kind=\"nine-side\"", "kind=\"scroll\" list=\"nine\"");
    let r = check(&nine);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert!(r.warnings.iter().any(|f| f.key == "lacks" && f.args[0] == "nine-side"), "{:?}", r.warnings);
    assert_eq!("0.6.3", r.min_app);
}

// ST-221's file: the app's 26 keys with a column above the bottom row, imported as it is
#[test]
fn the_uat_scroll_layout_is_taken() {
    let r = check::check(&uat("uat-qwerty-scroll.layout"), &sources(), "0.6.3", None, true);
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert_eq!("0.6.3", r.min_app);
    assert!(!r.warnings.iter().any(|f| f.key == "scroll-tight" || f.key == "lacks"), "{:?}", r.warnings);
}
