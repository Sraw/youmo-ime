//! Kotlin LayoutLacksTest: a board lacking keys only warns; what cannot be drawn and the basic limits stay errors.
use std::path::PathBuf;
use youmo_scene::layout::check::{self, Finding, Report, Sources};
use youmo_scene::layout::{lacks, pack_layouts, reader};

fn src() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src")
}

fn test_data(name: &str) -> String {
    for dir in ["commonTest/data", "commonMain/layouts", "commonMain/themes"] {
        if let Ok(t) = std::fs::read_to_string(src().join(dir).join(name)) {
            return t;
        }
    }
    panic!("no {name}")
}

const BOARDS: [&str; 13] = [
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

fn sources_without(drop: &str) -> Sources {
    Sources::new(
        BOARDS.iter().filter(|b| **b != drop).map(|b| (b.to_string(), test_data(&format!("{b}.xml")))).collect(),
        vec![("grouped-bottom".into(), test_data("grouped-bottom.xml"))],
    )
}

fn own(id: &str) -> String {
    test_data(&format!("{id}.xml")).replacen(&format!("id=\"{id}\""), &format!("id=\"my-{id}\" based-on=\"{id}\""), 1)
}

fn qwerty() -> String {
    own("qwerty")
}

fn check_with(text: &str, strict: bool, app: &str) -> Report {
    check::check(text, &sources_without(""), app, None, strict)
}

fn check(text: &str) -> Report {
    check_with(text, true, "0.6.1")
}

fn loaded(text: &str) -> Vec<String> {
    match reader::layout(text).or_null() {
        Some(l) => check::loaded(&l, &sources_without(""), "0.6.1").into_iter().map(|f| f.key).collect(),
        None => vec!["unread".into()],
    }
}

fn with_row(keys: &str, board: &str) -> String {
    board.replace("</keyboard>", &format!("<row>{keys}</row>\n</keyboard>"))
}

/// Kotlin's `<key id="id"(?:[^>]*?/>|[^>]*?[^/]>[\s\S]*?</key>)` dropped, the first.
fn drop_key(text: &str, id: &str) -> String {
    let i = text.find(&format!("<key id=\"{id}\"")).unwrap();
    let close = i + text[i..].find('>').unwrap();
    let end =
        if text.as_bytes()[close - 1] == b'/' { close + 1 } else { close + text[close..].find("</key>").unwrap() + 6 };
    format!("{}{}", &text[..i], &text[end..])
}

/// The self-closing `<tag …mark…/>` holding [mark] replaced by [with].
fn replace_tag(text: &str, tag: &str, mark: &str, with: &str) -> String {
    let at = text.find(mark).unwrap();
    let start = text[..at].rfind(&format!("<{tag} ")).unwrap();
    let end = at + text[at..].find("/>").unwrap() + 2;
    format!("{}{with}{}", &text[..start], &text[end..])
}

fn lacks_of(r: &Report) -> Vec<Vec<String>> {
    r.warnings.iter().filter(|w| w.key == "lacks").map(|w| w.args.clone()).collect()
}

fn thirteen_groups() -> String {
    (1..=13)
        .map(|i| format!("<key id=\"g{i}\" width=\"1\" label=\"{{group:a}}\" letters=\"a\" shortcut=\"my-k18/g{i}\"/>"))
        .collect()
}

#[test]
fn the_nine_keys_with_no_zero_are_taken_with_one_warning() {
    let r = check_with(&test_data("layout-check/nine-big-enter.layout"), true, "0.6.3");
    assert!(r.errors.is_empty());
    // 二笔's marks beside
    let erbi = Finding::new(0, "table-some", vec!["engine-erbi".into(), ";,.".into()]);
    assert_eq!(vec![Finding::new(0, "lacks", vec!["digits".into(), "0".into()]), erbi], r.warnings);
    assert_eq!("0.6.3", r.min_app);
}

#[test]
fn what_a_board_lacks_is_told_once_and_taken() {
    let q = qwerty();
    let nine = own("nine");
    let k18 = own("k18");
    let symbols = own("symbols");
    let number = own("number");
    let no_two = {
        let i = nine.find("<key id=\"2\"").unwrap();
        let end = i + nine[i..].find("</key>").unwrap() + 6;
        format!("{}<gap width=\"22\"/>{}", &nine[..i], &nine[end..])
    };
    let rows: Vec<(&str, String, Vec<Vec<&str>>)> = vec![
        ("26 keys, no ⌫", drop_key(&q, "backspace"), vec![vec!["backspace"]]),
        ("26 keys, no Return", drop_key(&q, "enter"), vec![vec!["enter"]]),
        ("26 keys, no Shift", drop_key(&q, "shift"), vec![vec!["shift"]]),
        ("26 keys, no 地球键", drop_key(&q, "lang"), vec![vec!["lang"]]),
        ("26 keys, no 地球键 and no space", drop_key(&drop_key(&q, "lang"), "space"), vec![vec!["lang-no-space"]]),
        ("26 keys, no q, no x", drop_key(&drop_key(&q, "q"), "x"), vec![vec!["letters", "q x"]]),
        ("nine, no 0", drop_key(&nine, "0"), vec![vec!["digits", "0"]]),
        ("nine, no 2", no_two, vec![vec!["digits", "2"]]),
        (
            "nine, no side column",
            replace_tag(&nine, "slot", "kind=\"nine-side\"", "<gap width=\"16\"/>"),
            vec![vec!["nine-side"]],
        ),
        ("18 keys, no WE key", replace_tag(&k18, "key", "letters=\"we\"", ""), vec![vec!["letters", "e w"]]),
        ("symbols, no 返回", symbols.replace("send=\"panel-back\"", "send=\"layout:Text\""), vec![vec!["panel-back"]]),
        ("symbols, no ⌫", drop_key(&symbols, "backspace"), vec![vec!["backspace"]]),
        ("symbols, no grid", replace_tag(&symbols, "slot", "kind=\"symbol-grid\"", ""), vec![vec!["symbol-grid"]]),
        ("number, no 返回", drop_key(&number, "back"), vec![vec!["back"]]),
        ("number, no 5", drop_key(&number, "5"), vec![vec!["pad-digits", "5"]]),
        ("number, no ⌫", drop_key(&number, "backspace"), vec![vec!["backspace"]]),
    ];
    for (why, board, want) in rows {
        let r = check(&board);
        assert!(r.errors.is_empty(), "{why}: {:?}", r.errors);
        assert_eq!(want, lacks_of(&r), "{why}");
        assert_eq!("0.6.3", r.min_app, "{why}");
        assert!(loaded(&board).is_empty(), "{why}");
        assert!(check_with(&board, false, "0.6.1").ok(), "{why}");
    }
}

#[test]
fn a_number_boards_digits_are_held_by_what_they_type_and_a_letter_on_it_is_told() {
    let number = own("number");
    let renamed =
        (0..=9).fold(number.clone(), |t, d| t.replacen(&format!("<key id=\"{d}\""), &format!("<key id=\"d{d}\""), 1));
    let but_unnamed = |r: &Report| r.warnings.iter().filter(|w| w.key != "unnamed").cloned().collect::<Vec<_>>();
    for strict in [true, false] {
        let r = check_with(&renamed, strict, "0.6.1");
        let n = check_with(&number, strict, "0.6.1");
        assert!(r.errors.is_empty(), "strict {strict}");
        assert_eq!(but_unnamed(&n), but_unnamed(&r), "strict {strict}");
        assert_eq!(n.min_app, r.min_app, "strict {strict}");
    }
    let rows: [(&str, &str, &[&str]); 4] = [
        (
            "a key typing a",
            "<key id=\"ka\" kind=\"function\" label=\"a\" send=\"commit:a\" shortcut=\"my-number/ka\"/>",
            &["ka"],
        ),
        (
            "a key typing A by its code",
            "<key id=\"kb\" kind=\"function\" label=\"B\" send=\"code:U+0042\" shortcut=\"my-number/kb\"/>",
            &["kb"],
        ),
        ("a key of letters=", "<key id=\"kc\" label=\"abc\" letters=\"abc\" shortcut=\"my-number/kc\"/>", &["kc"]),
        (
            "a key showing 1 typing 1",
            "<key id=\"kd\" kind=\"function\" label=\"1\" send=\"sym:KP_1\" shortcut=\"my-number/kd\"/>",
            &[],
        ),
    ];
    for (why, key, told) in rows {
        let r = check(&with_row(key, &number));
        let got: Vec<&str> = r.warnings.iter().filter(|w| w.key == "pad-letters").map(|w| w.args[0].as_str()).collect();
        assert_eq!(told.to_vec(), got, "{why}: {:?}", r.errors);
        assert_eq!(check(&number).min_app, r.min_app, "{why}");
    }
}

#[test]
fn what_cannot_be_drawn_and_the_basic_limits_are_still_errors() {
    let q = qwerty();
    let rows: Vec<(&str, Report)> = vec![
        ("too-big", check(&format!("{q}<!--{}-->", "x".repeat(pack_layouts::MAX_BYTES)))),
        ("read", check(&q.replace("<row split=\"halves\">", "<row split=\"halves\" bogus=\"1\">"))),
        (
            "read",
            check(&with_row(
                "<key id=\"ic\" kind=\"function\" icon=\"backspace\" send=\"lang\" shortcut=\"my-qwerty/ic\"/>",
                &q,
            )),
        ),
        ("newer", check(&q.replacen("<defaults", "<meta min-app=\"9.0.0\"/>\n  <defaults", 1))),
        ("id-length", check(&q.replace("id=\"my-qwerty\"", &format!("id=\"{}\"", "a".repeat(33))))),
        ("id-built-in", check(&test_data("qwerty.xml"))),
        ("id-prefix", check(&q.replace("id=\"my-qwerty\"", "id=\"g18\""))),
        ("name-length", check(&q.replace("name=\"26 键\"", &format!("name=\"{}\"", "名".repeat(25))))),
        ("family", check(&own("stroke").replace("based-on=\"stroke\"", "based-on=\"qwerty\""))),
        ("based-on", check(&q.replace(" based-on=\"qwerty\"", ""))),
        ("base", check::check(&own("nine"), &sources_without("nine"), "0.6.1", None, true)),
        ("hidden-chars", check(&q.replace("name=\"26 键\"", "name=\"26&#x202E;键\""))),
        ("hidden-chars", check(&q.replace("send=\"commit:/\"", "send=\"commit:&#x202E;\""))),
        ("command", check(&q.replace("send=\"e\" shortcut=\"full/e\"", "send=\"e\" shortcut=\"backspace\""))),
        ("name-no-slash", check(&q.replace("shortcut=\"full/q\"", "shortcut=\"mine\""))),
        ("name-prefix", check(&q.replace("shortcut=\"full/q\"", "shortcut=\"g18/mine\""))),
        ("include", check(&own("k18").replace("src=\"grouped-bottom\"", "src=\"my-bottom\""))),
        ("layout-target", check(&q.replace("send=\"layout:Number\"", "send=\"layout:Emoji\""))),
        ("label-long", check(&q.replace("label=\"拼\"", &format!("label=\"{}\"", "拼".repeat(17))))),
        (
            "commit-long",
            check(&q.replace("send=\"commit:/\"", &format!("send=\"commit:{}\"", "x".repeat(check::MAX_COMMIT + 1)))),
        ),
        ("groups", check(&with_row(&thirteen_groups(), &own("k18")))),
        ("scene", check(&with_row("<key id=\"domain\" label=\"x\" send=\"x\" when=\"field=url\"/>", &q))),
    ];
    for (key, r) in rows {
        assert!(r.errors.iter().any(|e| e.key == key), "{key}: {:?}", r.errors);
    }
}

#[test]
fn what_060_refused_is_its_judges_kinds() {
    let mut refused = lacks::REFUSED_060.to_vec();
    refused.sort();
    let mut want = vec![
        "backspace",
        "enter",
        "lang",
        "lang-no-space",
        "digits",
        "pad-digits",
        "handwriting-pad",
        "nine-side",
        "handwriting-candidates",
        "symbol-categories",
        "symbol-grid",
    ];
    want.sort();
    assert_eq!(want, refused);
    let letters = Finding::new(0, "lacks", vec!["letters".into(), "q".into()]);
    assert!(check::refused_by_060("letters", &letters));
    assert!(!check::refused_by_060("grouped", &letters));
    assert!(!check::refused_by_060("letters", &Finding::new(0, "blank", vec!["letters".into()])));
}

// Kotlin ScaledRowsTest: a split="halves" row of other than 9 or 10 keys to halve is told, once, with its keys and scene
// @Uat("ST-180")
#[test]
fn a_split_row_that_cannot_be_halved_is_told() {
    let q = qwerty();
    let scaled = |r: &Report| r.warnings.iter().filter(|w| w.key == "split-scaled").cloned().collect::<Vec<_>>();
    let line_of = |t: &str, part: &str| t.lines().position(|l| l.contains(part)).unwrap() as i32 + 1;
    assert!(scaled(&check(&q)).is_empty());
    let eight = q
        .replace("<key id=\"q\" ", "<key id=\"q\" split=\"after\" ")
        .replace("<key id=\"w\" ", "<key id=\"w\" split=\"after\" ");
    let told = scaled(&check(&eight));
    assert_eq!(1, told.len(), "{told:?}");
    assert_eq!("8", told[0].args[0]);
    assert_eq!(line_of(&eight, "<row split=\"halves\">"), told[0].line);
    assert!(check(&eight).errors.is_empty());
    let p = "<key id=\"p\" label=\"{case:p}\" send=\"p\" shortcut=\"full/p\"><variant when=\"roots\" label=\"{root:p}\"/></key>";
    let after = q.replace(
        p,
        &format!("{p}\n    <key id=\"x1\" label=\"1\" send=\"1\" split=\"after\" shortcut=\"my-qwerty/x1\"/>"),
    );
    assert!(scaled(&check(&after)).is_empty());
    let star = scaled(&check(&q.replace(
        p,
        &format!(
            "{p}\n    <key id=\"x1\" label=\"1\" send=\"1\" when=\"table-extra=star\" shortcut=\"my-qwerty/x1\"/>"
        ),
    )));
    assert_eq!(vec!["11"], star.iter().map(|f| f.args[0].as_str()).collect::<Vec<_>>());
    assert!(star[0].args[1].contains("table(star)"), "{star:?}");
    assert!(scaled(&check(&eight.replace(" on-split=\"split\"", ""))).is_empty());
    assert!(!scaled(&check_with(&eight, false, "0.6.1")).is_empty());
    let digits: String =
        (1..=8).map(|i| format!("<key id=\"d{i}\" label=\"{i}\" send=\"{i}\" shortcut=\"my-qwerty/d{i}\"/>")).collect();
    let s = sources_without("");
    let mut fragments = s.fragments.clone();
    fragments.push((
        "digits".into(),
        format!("<fragment xmlns=\"https://youmo-ime/layout/1\" id=\"digits\">\n<row split=\"halves\">{digits}</row>\n</fragment>"),
    ));
    let with_digits = Sources::new(s.layouts.clone(), fragments);
    let included = q.replacen("<row split=\"halves\">", "<include src=\"digits\"/>\n  <row split=\"halves\">", 1);
    let r = check::check(&included, &with_digits, "0.6.1", None, true);
    assert!(r.errors.is_empty());
    assert_eq!(vec![line_of(&included, "digits")], scaled(&r).iter().map(|f| f.line).collect::<Vec<_>>());
}

// five keys a row over k14's 100 columns: told scaled, and scaled it is, no row over the board's width when split
#[test]
fn a_grouped_layouts_split_rows_are_told_scaled_alone() {
    let mine = own("k14")
        .replacen("based-on=\"k14\"", "based-on=\"k14\" on-split=\"split\"", 1)
        .replace("<row>", "<row split=\"halves\">");
    let report = check(&mine);
    let told: Vec<&str> = report.warnings.iter().map(|w| w.key.as_str()).collect();
    assert_eq!(3, told.iter().filter(|k| **k == "split-scaled").count(), "{told:?}");
    assert!(!told.contains(&"row-wide"), "{:?}", report.warnings);
    assert!(report.errors.is_empty(), "{:?}", report.errors);
}
