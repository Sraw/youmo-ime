//! One check for the app's import and the layout maker's page, its reports byte for byte.
use std::path::PathBuf;
use youmo_scene::layout::check::{self, Finding, Report, Sources};
use youmo_scene::layout::{pack_layouts, reader, table_keys};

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

const BOARDS: [&str; 15] = [
    "emoji-search",
    "emoji",
    "emoticon",
    "expanded-bottom",
    "expanded-side",
    "k14",
    "k18",
    "luan17",
    "nine",
    "number-row",
    "number",
    "qwerty",
    "symbols",
    "zhuyin-nine",
    "zhuyin",
];

fn sources() -> Sources {
    Sources::new(
        BOARDS.iter().map(|b| (b.to_string(), test_data(&format!("{b}.xml")))).collect(),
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
    check::check(text, &sources(), app, None, strict)
}

fn check(text: &str) -> Report {
    check_with(text, true, "0.6.1")
}

fn keys(f: &[Finding]) -> Vec<String> {
    f.iter().map(|f| f.key.clone()).collect()
}

fn errors(text: &str) -> Vec<String> {
    keys(&check(text).errors)
}

fn distinct(v: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for s in v {
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out
}

fn found(line: i32, key: &str, args: &[&str]) -> Finding {
    Finding::new(line, key, args.iter().map(|a| a.to_string()).collect())
}

/// The first `<key id="key" …/>` (Kotlin's `<key id="key"[^>]*?/>`) replaced.
// a key with children (a popup)
fn without_key(text: &str, key: &str) -> String {
    let i = text.find(&format!("<key id=\"{key}\"")).expect("the key");
    let end = i + text[i..].find("</key>").expect("its end") + "</key>".len();
    format!("{}{}", &text[..i], &text[end..])
}

fn replace_key(text: &str, key: &str, with: &str) -> String {
    let head = format!("<key id=\"{key}\"");
    let mut from = 0;
    while let Some(i) = text[from..].find(&head).map(|i| i + from) {
        let end = i + text[i..].find('>').expect("a closed tag");
        if text.as_bytes()[end - 1] == b'/' {
            return format!("{}{with}{}", &text[..i], &text[end + 1..]);
        }
        from = end;
    }
    text.to_string()
}

fn every() -> String {
    own("number").replacen("family=\"number\"", &format!("family=\"number\" pads=\"{}\"", reader::PADS.join(" ")), 1)
}

#[test]
fn the_apps_boards_made_ones_own_pass() {
    let expected: [(&str, &[&str]); 6] = [
        ("qwerty", &["pinyin", "shuangpin", "english", "table"]),
        ("k14", &["pinyin", "shuangpin", "table"]),
        ("k18", &["pinyin", "shuangpin", "table"]),
        ("nine", &["pinyin", "shuangpin", "english", "table"]),
        ("number", &[]),
        ("symbols", &[]),
    ];
    for (id, ims) in expected {
        let r = check(&own(id));
        assert_eq!(Vec::<Finding>::new(), r.errors, "{id}");
        assert_eq!(ims.to_vec(), r.ims, "{id}");
        assert_eq!(if id != "symbols" { "0.6.3" } else { "0.6.1" }, r.min_app, "{id}");
    }
    assert_eq!(vec!["full"], check(&own("number")).pads, "a number board with no pads= is for 123's");
    let r = check(&every());
    assert!(r.errors.is_empty());
    assert_eq!(reader::PADS.to_vec(), r.pads);
    assert!(r.warnings.iter().all(|w| w.key != "pad-lacks"), "{:?}", r.warnings);
    assert!(check(&qwerty()).commits.is_empty());
    assert!(check(&qwerty()).warnings.iter().all(|w| w.key != "commits"));
}

/// The first `<key …letters="x" …/>` of [text].
fn key_with(text: &str, letters: &str) -> String {
    let mark = format!("letters=\"{letters}\"");
    let at = text.find(&mark).unwrap();
    let start = text[..at].rfind("<key ").unwrap();
    let end = at + text[at..].find("/>").unwrap() + 2;
    text[start..end].to_string()
}

#[test]
fn a_grouped_board_of_every_letter_is_shuangpins_however_few_its_keys() {
    let k18 = own("k18");
    let q = key_with(&k18, "q");
    let we = key_with(&k18, "we");
    let swapped = k18.replace(&q, "@@").replace(&we, &q).replace("@@", &we);
    assert!(check(&swapped).errors.is_empty());
    assert_eq!(vec!["pinyin", "shuangpin", "table"], check(&swapped).ims);
    let twice = k18.replace(&q, &format!("{q}<key id=\"r1c0\" label=\"{{group:q}}\" letters=\"q\"/>"));
    assert_eq!(vec!["pinyin", "shuangpin", "table"], check(&twice).ims);
    assert_eq!(vec!["pinyin"], check(&k18.replace(&q, "")).ims, "no Q");
    // its rows made one, of [groups]
    let of = |groups: &[&str]| {
        let start = k18.find("<row>").unwrap();
        let end = k18.rfind("</row>").unwrap() + 6;
        let keys: String = groups.iter().map(|g| format!("<key id=\"{g}\" label=\"{g}\" letters=\"{g}\"/>")).collect();
        check(&format!("{}<row>{keys}</row>{}", &k18[..start], &k18[end..])).ims
    };
    assert_eq!(vec!["pinyin", "shuangpin", "table"], of(&["abcde", "fghij", "klmno", "pqrst", "uvwxy", "z"]));
    let no_q = ["ab", "cd", "ef", "gh", "ij", "kl", "mn", "op", "rs", "tu", "vw", "xyz"];
    assert_eq!(vec!["pinyin"], of(&no_q));
}

#[test]
fn the_groups_of_an_included_fragment_are_the_boards_too() {
    let k18 = own("k18");
    let start = k18.find("<row>").unwrap();
    let top = &k18[start..start + k18[start..].find("</row>").unwrap() + 6];
    assert!(top.contains("letters=\"we\""));
    let s = sources();
    let mut fragments = s.fragments.clone();
    fragments.push((
        "k18-top".into(),
        format!("<fragment xmlns=\"https://youmo-ime/layout/1\" id=\"k18-top\">\n{top}\n</fragment>"),
    ));
    let with_top = Sources::new(s.layouts.clone(), fragments);
    let r = check::check(&k18.replace(top, "<include src=\"k18-top\"/>"), &with_top, "0.6.1", None, true);
    assert!(r.errors.iter().all(|e| e.key != "groups"), "{:?}", r.errors);
    assert_eq!(vec!["pinyin", "shuangpin", "table"], r.ims);
}

#[test]
fn a_byte_order_mark_is_taken_as_the_app_takes_it() {
    let r = check(&format!("\u{FEFF}{}", qwerty()));
    assert!(r.errors.is_empty());
    assert_eq!(check(&qwerty()).warnings, r.warnings);
}

#[test]
fn a_rows_defaults_are_told_from_what_it_writes_held() {
    let row = |defaults: &str| {
        let row = format!("<row split=\"halves\">\n    <defaults {defaults}/>");
        qwerty().replacen("<row split=\"halves\">", &row, 1)
    };
    let held = format!("long-press=\"commit:{}\" swipe-up=\"layout:Emoji\"", "x".repeat(check::MAX_COMMIT + 1));
    let r = check(&row(&held));
    assert!(r.errors.is_empty() && r.commits.is_empty(), "{:?} {:?}", r.errors, r.commits);
    assert_eq!(vec!["command"], errors(&row("send=\"shortcut:clear\"")));
}

#[test]
fn what_does_not_read_is_said_with_its_line() {
    let r = check(&qwerty().replace("<row split=\"halves\">", "<row split=\"halves\" bogus=\"1\">"));
    assert_eq!(vec!["read"], distinct(keys(&r.errors)));
    assert!(r.errors.iter().all(|e| e.line > 0));
}

#[test]
fn one_for_a_newer_app_is_refused() {
    let meta = qwerty().replacen("<defaults", "<meta min-app=\"9.0.0\"/>\n  <defaults", 1);
    assert_eq!(vec![found(0, "newer", &["9.0.0"])], check(&meta).errors);
    assert!(check_with(&meta, true, "9.0.0").errors.is_empty());
}

#[test]
fn its_id_name_family_and_base_are_its_own() {
    let q = qwerty();
    assert_eq!(vec!["id-built-in", "based-on"], errors(&test_data("qwerty.xml")), "the app's board as it is");
    let bare = test_data("number.xml");
    assert_eq!(vec!["id-built-in", "based-on"], distinct(errors(&replace_key(&bare, "back", "<gap width=\"22\"/>"))));
    assert_eq!(vec!["full"], check(&bare).pads);
    assert_eq!(vec!["id-length"], errors(&q.replace("id=\"my-qwerty\"", &format!("id=\"{}\"", "a".repeat(33)))));
    assert_eq!(vec!["id-prefix"], errors(&q.replace("id=\"my-qwerty\"", "id=\"g18\"")));
    assert_eq!(vec!["name-length"], errors(&q.replace("name=\"26 键\"", &format!("name=\"{}\"", "名".repeat(25)))));
    for c in ["&#x202E;", "&#x200B;", "&#10;", "&#x2028;"] {
        let r = check(&q.replace("name=\"26 键\"", &format!("name=\"26{c}键\"")));
        assert_eq!(vec![found(0, "hidden-chars", &["name"])], r.errors, "{c}");
    }
    let meta = q.replacen("<defaults", "<meta author=\"a&#x200F;b\" description=\"ok\"/>\n  <defaults", 1);
    assert_eq!(vec![found(0, "hidden-chars", &["author"])], check(&meta).errors);
    let loose = check_with(&meta, false, "0.6.1");
    assert_eq!(
        vec!["hidden-chars"],
        keys(&loose.warnings).into_iter().filter(|k| k == "hidden-chars").collect::<Vec<_>>()
    );
    assert_eq!("ab", check::plain("a\u{202E}\u{200B}b\n"));
    assert_eq!(vec!["based-on"], errors(&q.replace("based-on=\"qwerty\"", "based-on=\"stroke\"")));
    assert_eq!(vec!["based-on"], errors(&q.replace(" based-on=\"qwerty\"", "")));
    let stroke = errors(&own("stroke").replace("based-on=\"stroke\"", "based-on=\"qwerty\""));
    assert!(stroke.contains(&"family".to_string()) && !stroke.contains(&"base".to_string()), "{stroke:?}");
    // the two 注音 boards are a user's to start from; another family's base is held to its own family's
    for id in ["zhuyin", "zhuyin-nine"] {
        assert!(errors(&own(id)).is_empty(), "{id}: {:?}", errors(&own(id)));
        assert_eq!(Some(id.to_string()), check::base_id(&reader::layout(&own(id)).or_null().unwrap(), &sources()));
    }
    let zhuyin_on_qwerty = own("zhuyin").replace("based-on=\"zhuyin\"", "based-on=\"qwerty\"");
    assert!(errors(&zhuyin_on_qwerty).is_empty());
    assert_eq!(
        Some("zhuyin".into()),
        check::base_id(&reader::layout(&zhuyin_on_qwerty).or_null().unwrap(), &sources())
    );
}

// the app's 乱序17 is a letters board; a user's made from it is of its own family
fn own_luan17() -> String {
    own("luan17").replacen("family=\"letters\"", "family=\"luan17\"", 1)
}

// @Uat("ST-360")
#[test]
fn a_luan17_board_is_typed_by_shuangpin_and_lacks_its_keys() {
    let r = check(&own_luan17());
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert_eq!(vec!["shuangpin"], r.ims);
    assert!(args_of(&r.warnings, "lacks").is_empty(), "{:?}", r.warnings);
    assert_eq!("0.7.3", r.min_app);
    // its keys keep the app's names: no name problem
    assert!(!keys(&r.warnings).contains(&"name-prefix".to_string()), "{:?}", r.warnings);
    // HP and CF gone: told by the letters they send
    let lacking = replace_key(&replace_key(&own_luan17(), "h", ""), "f", "");
    assert_eq!(vec![vec!["luan17", "f h"]], args_of(&check(&lacking).warnings, "lacks"));
    // a key moved and made wider: nothing lacked
    let moved = own_luan17().replace("label=\"HP\"", "label=\"HP\" width=\"30\"");
    assert!(args_of(&check(&moved).warnings, "lacks").is_empty());
    // on another base, held to 乱序17's
    let on_qwerty = own_luan17().replace("based-on=\"luan17\"", "based-on=\"qwerty\"");
    assert_eq!(Some("luan17".into()), check::base_id(&reader::layout(&on_qwerty).or_null().unwrap(), &sources()));
}

// @Uat("ST-350")
#[test]
fn a_zhuyin_board_is_typed_by_pinyin_and_lacks_its_symbols() {
    for id in ["zhuyin", "zhuyin-nine"] {
        let r = check(&own(id));
        assert_eq!(vec!["pinyin"], r.ims, "{id}");
        assert!(args_of(&r.warnings, "lacks").is_empty(), "{id}: {:?}", r.warnings);
        assert_eq!("0.7.3", r.min_app, "{id}");
    }
    // 大千's ㄅ (on 1) and ˇ (on 3) gone: told as 注音, not as digits
    let full = replace_key(&replace_key(&own("zhuyin"), "1", ""), "3", "");
    assert_eq!(vec![vec!["zhuyin", "ˇ ㄅ"]], args_of(&check(&full).warnings, "lacks"));
    // a group key of 注音九键, and the ˙ on ˉ's list made a ~
    let nine = without_key(&own("zhuyin-nine"), "r1c2")
        .replace("<item text=\"˙\" send=\"action:tone-5\"/>", "<item text=\"~\"/>");
    let r = check(&nine);
    assert_eq!(vec![vec!["zhuyin", "˙ ㄅㄉㄚ"]], args_of(&r.warnings, "lacks"), "{:?} {:?}", r.errors, r.warnings);
    // a key moved, its symbol kept: nothing lacked
    let moved = own("zhuyin").replace("label=\"ㄅ\"", "label=\"ㄅ\" width=\"5\"");
    assert!(args_of(&check(&moved).warnings, "lacks").is_empty());
}

#[test]
fn its_size_is_within_the_limits() {
    let q = qwerty();
    let comment = format!("{q}<!--{}-->", "x".repeat(pack_layouts::MAX_BYTES));
    assert_eq!(vec!["too-big"], errors(&comment));
    // past what 0.8.0 took, by its size alone
    let app = |bytes: usize| {
        let whole = format!("{q}<!--{}-->", "x".repeat(bytes - q.len() - "<!---->".len()));
        (whole.len(), check_with(&whole, false, "0.8.1").min_app)
    };
    let (at, past) = (app(64 << 10), app((64 << 10) + 1));
    assert_ne!((at.0, at.1.as_str()), (64 << 10, "0.8.1"));
    assert_eq!((past.0, past.1.as_str()), ((64 << 10) + 1, "0.8.1"));
    let huge = format!("<{}", "x".repeat(pack_layouts::MAX_BYTES));
    assert_eq!(vec!["too-big"], errors(&huge));
    assert_eq!(vec!["too-big"], keys(&check_with(&comment, false, "0.6.1").errors));
    assert_eq!(
        vec!["label-long"],
        distinct(errors(&q.replace("label=\"拼\"", &format!("label=\"{}\"", "拼".repeat(17)))))
    );
    let long = "x".repeat(check::MAX_COMMIT + 1);
    assert_eq!(vec!["commit-long"], errors(&q.replace("send=\"commit:/\"", &format!("send=\"commit:{long}\""))));
    // a tap each, and one more on the same keys while the board types English
    let texts = |more: &str| -> String {
        (1..=250)
            .map(|i| {
                format!(
                    "<key id=\"x{i}\" label=\"x\" send=\"commit:a{i}\" width=\"0.03\">{}</key>",
                    more.replace('#', &i.to_string())
                )
            })
            .collect()
    };
    let row = |keys: String| q.replace("</keyboard>", &format!("<row>{keys}</row>\n</keyboard>"));
    assert!(errors(&row(texts(""))).is_empty(), "{:?}", errors(&row(texts(""))));
    let two = "<variant when=\"ime=english\" send=\"commit:b#\"/>";
    assert_eq!(vec!["too-many-commits"], distinct(errors(&row(texts(two)))));
    let keys: String = (1..=check::MAX_KEYS)
        .map(|i| format!("<key id=\"x{i}\" label=\"x\" send=\"x\" shortcut=\"my-qwerty/x{i}\" width=\"0.06\"/>"))
        .collect();
    assert_eq!(vec!["too-many-keys"], errors(&q.replace("</keyboard>", &format!("<row>{keys}</row>\n</keyboard>"))));
}

#[test]
fn it_includes_only_the_apps_fragments_and_goes_only_to_the_boards_of_text() {
    assert_eq!(vec!["include"], errors(&own("k18").replace("src=\"grouped-bottom\"", "src=\"my-bottom\"")));
    assert_eq!(vec!["layout-target"], errors(&qwerty().replace("send=\"layout:Number\"", "send=\"layout:Emoji\"")));
}

#[test]
fn a_name_of_its_own_has_its_board_before_it() {
    let q = qwerty();
    let named = |name: &str| q.replace("shortcut=\"full/q\"", &format!("shortcut=\"{name}\""));
    assert!(errors(&named("my-qwerty/q")).is_empty());
    assert_eq!(vec!["command"], errors(&named("comma")));
    assert_eq!(vec!["command"], errors(&q.replace("shortcut=\"lang\"", "shortcut=\"comma\"")));
    assert_eq!(vec!["name-no-slash"], errors(&named("mine")));
    assert_eq!(vec!["name-prefix"], errors(&named("g18/mine")));
    assert_eq!(vec!["name-no-slash"], errors(&named("fn/mine")));
    assert_eq!(vec!["name-no-slash"], errors(&q.replacen("<defaults", "<defaults shortcut=\"mine\"", 1)));
    let row_at = q.find("<row").unwrap();
    let row_end = row_at + q[row_at..].find('>').unwrap() + 1;
    let row_named = format!("{}<defaults shortcut=\"g18/mine\"/>{}", &q[..row_end], &q[row_end..]);
    assert_eq!(vec!["name-prefix"], errors(&row_named));
    assert!(errors(&q.replacen("<defaults", "<defaults shortcut=\"my-qwerty/all\"", 1)).is_empty());
    let loose = check_with(&q.replacen("<defaults", "<defaults shortcut=\"mine\"", 1), false, "0.6.1");
    assert!(loose.ok());
    assert!(loose.warnings.iter().any(|w| w.key == "name-no-slash"), "{:?}", loose.warnings);
}

#[test]
fn every_scene_it_is_shown_in_is_made_without_a_problem() {
    let q = qwerty();
    // two keys of one name where a web address is typed
    let twice = "<key id=\"y9\" label=\"y\" send=\"y\"/><key id=\"domain\" label=\"x\" send=\"x\" when=\"field=url\"/>";
    let r = check(&with_row(twice, &q));
    assert_eq!(vec!["scene"], distinct(keys(&r.errors)));
    assert!(r.errors[0].args[0].contains("field=url"), "{:?}", r.errors);
    let plain = replace_key(&replace_key(&q, "semicolon", ""), "star", "").replace(" on-split=\"split\"", "");
    let tall = plain.replace("<key id=\"y\" label", "<key id=\"y\" rows=\"2\" label");
    assert!(check(&tall).errors.is_empty(), "a key two rows tall in the middle of its row");
    let found = check(&tall.replace("<key id=\"a\" label", "<key id=\"a\" width=\"0.5\" label")).errors;
    assert_eq!(vec!["scene"], distinct(keys(&found)));
    assert!(found.iter().all(|f| f.args[1].contains("reaches into")), "{found:?}");
    let over = check(&tall.replace("<key id=\"g\" label", "<key id=\"g\" width=\"1.5\" label")).errors;
    assert!(!over.is_empty() && over.iter().all(|f| f.args[1].contains("reaches into")), "squeezed: {over:?}");
    let blank = check(&q.replace(
        "label=\"拼\" text-size=\"18\" text-style=\"bold\"\n         send=\"code:U+F0104\" when=\"table table-lookup !looking-up\"",
        "send=\"code:U+F0104\" when=\"table table-lookup !looking-up\"",
    ));
    assert!(blank.errors.is_empty());
    assert_eq!(vec!["blank"], keys(&blank.warnings).into_iter().filter(|k| k == "blank").collect::<Vec<_>>());
    assert_eq!("0.6.3", blank.min_app);
}

#[test]
fn the_reports_are_the_snapshots() {
    let s = sources();
    let cases: Vec<(&str, String)> = vec![
        ("qwerty", own("qwerty")),
        ("k14", own("k14")),
        ("k18", own("k18")),
        ("nine", own("nine")),
        ("number", own("number")),
        ("symbols", own("symbols")),
        (
            "k17",
            test_data("k17.xml")
                .replacen("id=\"k17\"", "id=\"my-k17\" based-on=\"k18\"", 1)
                .replace("</keyboard>", "  <include src=\"grouped-bottom\"/>\n</keyboard>"),
        ),
        ("the-app-qwerty", test_data("qwerty.xml")),
        ("nine-big-enter", test_data("layout-check/nine-big-enter.layout")),
        ("pack-qwerty", test_data("qwerty.xml")),
    ];
    let list = |v: &[String]| format!("[{}]", v.join(", "));
    let text = cases
        .iter()
        .map(|(name, t)| {
            let r = check::check(t, &s, "0.6.3", None, *name != "pack-qwerty");
            let mut out = format!(
                "# {name}\nfamily {} ims {} pads {} min-app {} commits {}\n",
                r.family.as_deref().unwrap_or("null"),
                list(&r.ims),
                list(&r.pads),
                r.min_app,
                list(&r.commits)
            );
            r.errors.iter().for_each(|e| out += &format!("E {e}\n"));
            r.warnings.iter().for_each(|w| out += &format!("W {w}\n"));
            out
        })
        .collect::<Vec<_>>()
        .join("\n");
    for (_, t) in &cases {
        let r = check::check(t, &s, "0.6.1", None, true);
        assert!(r.errors.iter().chain(&r.warnings).all(|f| check::KEYS.contains(&f.key.as_str())), "{:?}", r.warnings);
    }
    youmo_golden::hold_bytes(src().join("commonTest/data/layout-check/reports.txt"), text.as_bytes());
}

fn warnings(text: &str) -> Vec<String> {
    keys(&check(text).warnings)
}

fn with_row(keys: &str, board: &str) -> String {
    board.replace("</keyboard>", &format!("<row>{keys}</row>\n</keyboard>"))
}

fn loaded(text: &str) -> Vec<String> {
    match reader::layout(text).or_null() {
        Some(l) => keys(&check::loaded(&l, &sources(), "0.6.1")),
        None => vec!["unread".into()],
    }
}

fn only(v: Vec<String>, key: &str) -> Vec<String> {
    v.into_iter().filter(|k| k == key).collect()
}

fn args_of(f: &[Finding], key: &str) -> Vec<Vec<String>> {
    f.iter().filter(|f| f.key == key).map(|f| f.args.clone()).collect()
}

fn number062() -> String {
    test_data("layout-check/number-062.xml").replacen("id=\"number\"", "id=\"my-number\" based-on=\"number\"", 1)
}

fn qwerty062() -> String {
    qwerty()
        .replace(", table !table-lookup !composing, table !table-lookup !table-extra", "")
        .replace(" table-lookup", "")
}

#[test]
fn what_is_only_told_is_warned() {
    let q = qwerty();
    assert!(warnings(&replace_key(&replace_key(&q, "symbols", ""), "numbers", "")).contains(&"no-way".into()));
    assert_eq!(vec![vec!["Number"]], args_of(&check(&replace_key(&q, "numbers", "")).warnings, "no-way"));
    assert_eq!(vec![vec!["Symbol"]], args_of(&check(&replace_key(&q, "symbols", "")).warnings, "no-way"));
    assert!(args_of(&check(&own("number")).warnings, "no-way").is_empty());
    assert!(args_of(&check(&own("symbols")).warnings, "no-way").is_empty());
    let coded = own("number").replace("send=\"sym:KP_1\"", "send=\"code:U+0031\"");
    assert!(args_of(&check(&coded).warnings, "pad-lacks").is_empty());
    let narrow = q.replace(
        "<key id=\"comma\" role=\"comma\" kind=\"function\"",
        "<key id=\"comma\" role=\"comma\" kind=\"function\" width=\"0.4\"",
    );
    assert!(warnings(&narrow).contains(&"narrow".into()));
    let typed = q.replace("send=\"commit:.com\"", "send=\"commit:.io\"").replace(
        "</keyboard>",
        "<row><key id=\"haha\" label=\"哈\" send=\"commit:哈哈\" shortcut=\"my-qwerty/haha\"/><key id=\"slash2\" label=\"/\" send=\"commit:/\" shortcut=\"my-qwerty/slash2\"/></row>\n</keyboard>",
    );
    let listed = check(&typed);
    assert_eq!(vec![".io", "哈哈", "/"], listed.commits);
    assert_eq!(vec![vec!["3"]], args_of(&listed.warnings, "commits"));
    assert_eq!(vec![vec!["q"]], args_of(&check(&q.replace(" shortcut=\"full/q\"", "")).warnings, "unnamed"));
    assert!(args_of(&check(&own("number")).warnings, "unnamed").is_empty());
    let gap = q.replace("<key id=\"lookup\"", "<gap width=\"0\" look=\"function\"/><key id=\"lookup\"");
    assert_eq!(1, check(&gap).warnings.iter().filter(|w| w.key == "gap-look" && w.line > 0).count());
    let swapped = own("number").replace("<key id=\"symbols\" role=\"symbols\"", "<key id=\"symbols\" role=\"lock\"");
    assert!(warnings(&swapped).contains(&"bottom-left".into()));
    // a theme that hides Return's picture: told, not refused (another theme draws it)
    let theme_text =
        test_data("material-light.xml").replace("</theme>", "<style select=\"*/enter\" hidden=\"true\"/>\n</theme>");
    let theme = std::rc::Rc::new(youmo_scene::theme::reader::theme_plain(&theme_text).or_null().unwrap());
    let r = check::check(&q, &sources(), "0.6.1", Some(&theme), true);
    assert!(r.errors.is_empty());
    assert!(
        r.warnings.iter().any(|w| w.key == "theme-blank" && w.args[0].starts_with("my-qwerty/enter")),
        "{:?}",
        r.warnings
    );
}

#[test]
fn a_themes_board_made_one_of_the_list_is_held_only_to_what_060_refused() {
    let q = qwerty();
    let pack =
        test_data("qwerty.xml").replace("<key id=\"lookup\"", "<gap width=\"0\" look=\"function\"/><key id=\"lookup\"");
    let r = check_with(&pack, false, "0.6.1");
    assert!(r.errors.is_empty());
    let ws = keys(&r.warnings);
    assert_eq!(
        vec!["id-built-in", "based-on"],
        ws.iter().filter(|k| *k == "id-built-in" || *k == "based-on").collect::<Vec<_>>()
    );
    assert!(!ws.contains(&"gap-look".into()));
    assert_eq!(
        vec![vec!["backspace"]],
        args_of(&check_with(&replace_key(&pack, "backspace", ""), false, "0.6.1").warnings, "lacks")
    );
    let number = own("number").replace("<key id=\"symbols\" role=\"symbols\"", "<key id=\"symbols\" role=\"lock\"");
    assert!(args_of(&check_with(&number, false, "0.6.1").warnings, "bottom-left").is_empty());
    let cases = [
        ("scene", with_row("<key id=\"domain\" label=\"x\" send=\"x\" when=\"field=url\"/>", &q)),
        ("layout-target", q.replace("send=\"layout:Number\"", "send=\"layout:Emoji\"")),
        ("name-no-slash", q.replace("shortcut=\"full/q\"", "shortcut=\"mine\"")),
        ("label-long", q.replace("label=\"拼\"", &format!("label=\"{}\"", "拼".repeat(17)))),
    ];
    for (key, text) in cases {
        assert!(errors(&text).contains(&key.into()), "{key}");
        let r = check_with(&text, false, "0.6.1");
        assert!(r.errors.is_empty(), "{key}");
        assert!(r.warnings.iter().any(|w| w.key == key), "{key}: {:?}", r.warnings);
    }
}

// @Uat("KB-135")
#[test]
fn the_features_table_is_the_readers() {
    let q = qwerty062();
    let samples = [
        ("meta", q.replacen("<defaults", "<meta author=\"me\"/>\n  <defaults", 1)),
        ("based-on", q.clone()),
        ("pads", number062().replacen("family=\"number\"", "family=\"number\" pads=\"full\"", 1)),
        ("rows-middle", q.replace("<key id=\"g\" label", "<key id=\"g\" rows=\"2\" label")),
        ("row-when gap", q.replace("</keyboard>", "<row when=\"field=url\"><gap id=\"g1\" width=\"1\"/><key id=\"zz\" label=\"x\"/></row>\n<row when=\"!field=url\"><gap id=\"g1\" width=\"1\"/></row>\n</keyboard>")),
        ("row-when", q.replace("</keyboard>", "<row when=\"field=url\"><key id=\"zz\" label=\"x\"/></row>\n<row when=\"!field=url\"><key id=\"zz\" label=\"y\"/></row>\n</keyboard>")),
        ("table-lookup", qwerty()),
        ("commands-063", with_row("<key id=\"cm\" kind=\"function\" label=\"命\" send=\"shortcut:switch_input_method\"/>", &q)),
        ("commands-063 choose", with_row("<key id=\"cm\" kind=\"function\" label=\"命\" send=\"shortcut:choose_input_method\"/>", &q)),
        ("commands-063 select", with_row("<key id=\"cm\" kind=\"function\" label=\"命\" send=\"shortcut:select_to_start\"/>", &q)),
        ("scroll", q.replace("</keyboard>", "<row><slot kind=\"scroll\" list=\"nine\" direction=\"horizontal\"/></row>\n</keyboard>")),
        ("number-lock", with_row("<key id=\"lk\" kind=\"function\" label=\"锁\" send=\"panel-lock\"/>", &number062())),
        ("backspace-top", test_data("expanded-side.xml")),
        ("zhuyin", own("zhuyin")),
        ("zhuyin nine", own("zhuyin-nine")),
        ("luan17", own_luan17()),
        ("expanded-bottom", test_data("expanded-bottom.xml")),
        ("expanded-bottom action", with_row("<key id=\"fc\" kind=\"function\" label=\"×\" send=\"action:filter-clear\"/>", &q)),
        ("commands-080", with_row("<key id=\"cm\" kind=\"function\" label=\"命\" send=\"shortcut:chaizi\"/>", &q)),
        ("sp-keys", with_row("<key id=\"sp\" kind=\"letter\" label=\"{sp-keys:qw;}\" send=\"q\"/>", &q)),
        ("commands-081", with_row("<key id=\"cm\" kind=\"function\" label=\"命\" send=\"shortcut:press_z\"/>", &q)),
        ("commands-081 repeat", with_row("<key id=\"rp\" kind=\"function\" label=\"重\" send=\"shortcut:repeat_commit\"/>", &q)),
        ("commands-081 word", with_row("<key id=\"rp\" kind=\"function\" label=\"重\" send=\"shortcut:delete_word\"/>", &q)),
        ("commands-081 method", with_row("<key id=\"rp\" kind=\"function\" label=\"重\" send=\"shortcut:im_wubi_pinyin\"/>", &q)),
        ("limits-081", with_row(&(0..130).map(|i| format!("<key id=\"x{i}\" label=\"x\" send=\"x\"/>")).collect::<String>(), &q)),
    ];
    let mut named: Vec<&str> = samples.iter().map(|(s, _)| s.split(' ').next().unwrap()).collect();
    named.dedup();
    let table: Vec<&str> =
        check::FEATURES.iter().map(|(f, _)| *f).filter(|f| !["lacks", "row-wide"].contains(f)).collect();
    assert_eq!(table, named);
    for (sample, text) in &samples {
        let feature = sample.split(' ').next().unwrap();
        let layout = reader::layout(text).or_null().unwrap();
        assert!(check::features(&layout).contains(&feature), "{feature}");
        let v = check::FEATURES.iter().find(|(f, _)| *f == feature).unwrap().1;
        assert_eq!(v, check::min_app(&layout), "{feature}");
    }
    for id in BOARDS
        .iter()
        .filter(|b| !["qwerty", "k14", "k18", "nine", "number", "expanded-side", "expanded-bottom"].contains(b))
    {
        let l = reader::layout(&test_data(&format!("{id}.xml"))).or_null().unwrap();
        assert_eq!(check::BASE_VERSION, check::min_app(&l), "{id}");
    }
    let nine = reader::layout(&test_data("nine.xml")).or_null().unwrap();
    assert!(!check::features(&nine).contains(&"rows-middle"));
}

// @Uat("KB-135")
#[test]
fn backspace_top_on_a_board_of_its_own_is_told_not_checked_as_on() {
    let nine = own("nine")
        .replace("<key id=\"backspace\" role=\"backspace\"", "<key id=\"backspace\" when=\"!backspace-top\" role=\"backspace\"")
        .replace("</keyboard>", "<row when=\"backspace-top\"><key id=\"bk2\" label=\"x\" send=\"commit:x\" width=\"90\"/></row>\n</keyboard>");
    let r = check_with(&nine, true, "0.6.3");
    assert!(r.errors.is_empty());
    assert_eq!(
        vec![found(0, "backspace-top", &[])],
        r.warnings.iter().filter(|w| w.key == "backspace-top").cloned().collect::<Vec<_>>()
    );
    assert_eq!("0.7.0", r.min_app);
    assert!(check::features(&reader::layout(&nine).or_null().unwrap()).contains(&"backspace-top"));
    assert!(check_with(&own("nine"), true, "0.6.3").warnings.iter().all(|w| w.key != "backspace-top"));
}

#[test]
fn the_bars_flags_and_actions_on_another_board_are_told() {
    let nine = own("nine").replace("</keyboard>", "<row when=\"filter-tones\"><key id=\"t1\" label=\"ˉ\" send=\"action:tone-1\" width=\"90\"/></row>\n</keyboard>");
    let r = check_with(&nine, true, "0.6.3");
    assert!(r.errors.is_empty());
    assert_eq!(
        vec![found(0, "expanded-bottom", &[])],
        r.warnings.iter().filter(|w| w.key == "expanded-bottom").cloned().collect::<Vec<_>>()
    );
    assert_eq!("0.7.3", r.min_app);
    let pressed = with_row("<key id=\"fc\" kind=\"function\" label=\"×\" send=\"action:filter-clear\"/>", &own("nine"));
    assert!(check_with(&pressed, true, "0.6.3").warnings.iter().any(|w| w.key == "expanded-bottom"));
    assert!(check_with(&own("nine"), true, "0.6.3").warnings.iter().all(|w| w.key != "expanded-bottom"));
}

// @Uat("KB-495")
#[test]
fn a_letters_board_is_told_which_key_of_which_table_it_lacks() {
    let q = qwerty();
    let lacks = |t: &str| -> Vec<String> {
        let r = check(t);
        assert!(r.errors.is_empty(), "{:?}", r.errors);
        let told: Vec<&Finding> = r.warnings.iter().filter(|w| w.key.starts_with("table-")).collect();
        assert_eq!(told.iter().any(|w| w.key == "table-none"), !r.ims.contains(&"table".into()), "{:?}", r.ims);
        assert!(["pinyin", "shuangpin", "english"].iter().all(|im| r.ims.contains(&im.to_string())));
        told.iter().map(|w| w.args.join(" ")).collect()
    };
    let semicolon = vec!["engine-erbi ;"];
    assert!(lacks(&q).is_empty());
    assert_eq!(semicolon, lacks(&replace_key(&q, "semicolon", "")));
    assert_eq!(vec!["engine-erbi ,"], lacks(&replace_key(&q, "comma", "")));
    assert!(lacks(&replace_key(&q, "star", "")).is_empty(), "a wildcard is in no code");
    // 五笔 is typed without a z, 仓颉, 自然码 and 二笔 not; none without a c
    assert_eq!(
        vec!["engine-cangjie z", "engine-ziranma z", "engine-erbi z"],
        lacks(&q.replace("send=\"z\"", "send=\"commit:z\""))
    );
    assert_eq!(vec!["c"], lacks(&q.replace("send=\"c\"", "send=\"commit:c\"")));
    let with = |keys: &str| replace_key(&q, "semicolon", keys);
    let key = |id: &str, send: &str, more: &str| {
        format!("<key id=\"{id}\" label=\"1\" send=\"{send}\" width=\"0.5\" split=\"after\" {more}/>")
    };
    // tapped, the mark's key or 按键 as its tap, always there: not 微软's alone, nor in a row that is not
    assert!(lacks(&with(&key("x1", ";", ""))).is_empty());
    assert!(lacks(&with(&key("x1", "shortcut:press_u003b", ""))).is_empty());
    let some = "when=\"ime=shuangpin scheme-types=semicolon\"";
    assert_eq!(semicolon, lacks(&with(&key("x1", ";", some))));
    let row = format!("<row {some}>{}</row>\n</keyboard>", key("x1", ";", ""));
    assert_eq!(semicolon, lacks(&with("").replace("</keyboard>", &row)));
    // no swipe or long press of the file's counts, on a key of any name
    for ways in ["swipe-up=\"shortcut:press_u003b\"", "long-press=\"shortcut:press_u003b\""] {
        assert_eq!(semicolon, lacks(&with(&key("x1", "1", ways))));
        assert_eq!(semicolon, lacks(&with(&key("x1", "1", &format!("shortcut=\"mine/x\" {ways}")))));
    }
    assert!(!check(&own("nine")).warnings.iter().any(|w| w.key.starts_with("table-")));
}

#[test]
fn the_bar_is_checked_with_its_tones_and_with_its_strokes() {
    let bar =
        check::scenes(&reader::layout(&test_data("expanded-bottom.xml")).or_null().unwrap(), &["pinyin".into()], &[]);
    let tones: Vec<&check::Scene> = bar.iter().filter(|s| s.name.ends_with(" tones")).collect();
    let strokes: Vec<&check::Scene> = bar.iter().filter(|s| s.name.ends_with(" strokes")).collect();
    assert!(!tones.is_empty() && tones.len() == strokes.len());
    assert!(tones.iter().all(|s| s.env.input.filter_tones && s.env.input.filter_kinds && !s.env.input.filter_singles));
    assert!(strokes.iter().all(|s| !s.env.input.filter_tones && s.env.input.filter_singles));
    // 笔画 types by strokes: its bar has the tones alone, and no key between
    let own = bar.iter().filter(|s| s.name.ends_with(" stroke")).collect::<Vec<_>>();
    assert!(own.len() == tones.len() && !bar.iter().any(|s| s.name.ends_with(" table")));
    assert!(own.iter().all(|s| s.env.input.filter_strokes && s.env.input.filter_tones && !s.env.input.filter_kinds));
    let qwerty = check::scenes(&reader::layout(&qwerty()).or_null().unwrap(), &["pinyin".into()], &[]);
    assert!(qwerty.iter().all(|s| !s.env.input.filter_kinds));
}

#[test]
fn the_scenes_are_the_screens_of_the_wide_as_landscape_rule() {
    let scenes = check::scenes(&reader::layout(&qwerty()).or_null().unwrap(), &["pinyin".into()], &[]);
    let at = |n: &str| scenes.iter().find(|s| s.name == n).unwrap();
    assert!(at("600dp").env.landscape);
    assert!(!at("412dp").env.landscape);
    assert!(scenes.iter().any(|s| s.name == "800dp turned split"));
    assert!((at("800dp turned").env.height - 4.0 * 48.0 * 2.625).abs() < 1e-9);
    assert!((at("600dp").env.height - 4.0 * 56.0 * 2.625).abs() < 1e-9);
    assert!((at("800dp turned 144dp").env.height - 4.0 * 36.0 * 2.625).abs() < 1e-9);
    assert!(scenes.iter().all(|s| !s.env.input.under_backspace_on_top));
    let side =
        check::scenes(&reader::layout(&test_data("expanded-side.xml")).or_null().unwrap(), &["pinyin".into()], &[]);
    let on: Vec<&check::Scene> = side.iter().filter(|s| s.env.input.under_backspace_on_top).collect();
    let off: Vec<String> = side
        .iter()
        .filter(|s| !s.env.input.under_backspace_on_top && !s.name.contains("field="))
        .map(|s| format!("{} backspace-top", s.name))
        .collect();
    assert_eq!(off, on.iter().map(|s| s.name.clone()).collect::<Vec<_>>());
    assert!(on.iter().any(|s| s.env.compact && s.env.landscape));
    let low = on.iter().find(|s| s.name == "800dp turned 144dp backspace-top").unwrap();
    assert!((low.env.height - 4.0 * 36.0 * 2.625).abs() < 1e-9);
}

#[test]
fn what_a_key_types_is_seen_and_a_letter_runs_no_command() {
    let q = qwerty();
    for send in ["commit:a&#x202E;b", "commit:&#x200F;", "commit:a&#9;b", "&#x2066;", "code:U+061C", "code:U+E0041"] {
        let text = q.replace("send=\"commit:/\"", &format!("send=\"{send}\""));
        assert_eq!(vec!["hidden-chars"], errors(&text), "{send}");
        assert_eq!(
            vec!["hidden-chars"],
            only(keys(&check_with(&text, false, "0.6.1").warnings), "hidden-chars"),
            "{send}"
        );
    }
    assert!(errors(&q.replace("send=\"commit:/\"", "send=\"commit:é😀\"")).is_empty());
    let clear = q.replace(
        "<key id=\"q\" label=\"{case:q}\" send=\"q\"",
        "<key id=\"q\" label=\"{case:q}\" send=\"shortcut:clear\"",
    );
    assert_eq!(vec![found(17, "command", &["q", "shortcut:clear"])], check(&clear).errors);
    assert_eq!(vec!["command"], only(keys(&check_with(&clear, false, "0.6.1").warnings), "command"));
    let picker = q.replace(
        "<key id=\"a\" label=\"{case:a}\" send=\"a\"",
        "<key id=\"a\" label=\"{case:a}\" send=\"ime-picker\" kind=\"letter\"",
    );
    assert_eq!(vec!["command"], errors(&picker));
    let mine = q.replace(
        "</keyboard>",
        "<row><key id=\"paste\" kind=\"function\" label=\"贴\" send=\"shortcut:paste\" shortcut=\"my-qwerty/paste\"/></row>\n</keyboard>",
    );
    assert!(only(errors(&mine), "command").is_empty());
}

#[test]
fn a_lists_texts_and_a_letters_names_and_symbols_are_held_as_what_they_do() {
    let q = qwerty();
    let listed = |items: &[String]| {
        let items: String = items.iter().map(|i| format!("<item text=\"{i}\"/>")).collect();
        with_row(
            &format!(
                "<key id=\"it\" kind=\"function\" label=\"x\" send=\"commit:xy\" shortcut=\"my-qwerty/it\"><popup from=\"list\">{items}</popup></key>"
            ),
            &q,
        )
    };
    // what is written for a long press is never typed: told of, not judged
    let many: Vec<String> = (0..=check::MAX_COMMITS).map(|i| format!("w{i}")).collect();
    for items in [vec!["a&#x202E;b".into()], vec!["x".repeat(check::MAX_COMMIT + 1)], many] {
        assert!(errors(&listed(&items)).is_empty(), "{:?}", errors(&listed(&items)));
        assert_eq!(vec![found(0, "gestures", &["1"])], told(&listed(&items), "gestures"));
        assert_eq!(check(&listed(&["ok".into()])).commits, check(&listed(&items)).commits);
    }
    let named = q.replace("send=\"e\" shortcut=\"full/e\"", "send=\"e\" shortcut=\"backspace\"");
    assert_eq!(vec![found(19, "command", &["e", "shortcut=fn/backspace"])], check(&named).errors);
    let again = q.replace(
        "</keyboard>",
        "<row><key id=\"apostrophe-2\" role=\"apostrophe\" kind=\"function\" label=\"分词\" send=\"'\" shortcut=\"separator\"/></row>\n</keyboard>",
    );
    assert!(only(errors(&again), "command").is_empty());
    assert_eq!(vec!["command"], loaded(&named));
    assert_eq!(
        vec!["command"],
        only(errors(&q.replace("send=\"e\" shortcut=\"full/e\"", "send=\"e\" shortcut=\"space\"")), "command")
    );
}

type Both = (Vec<String>, Vec<String>);

fn commands(text: &str) -> Both {
    (distinct(only(errors(text), "command")), distinct(only(loaded(text), "command")))
}

fn command_both() -> Both {
    (vec!["command".into()], vec!["command".into()])
}

fn refused_on(key: &str, board: &str) {
    assert_eq!(command_both(), commands(&with_row(key, board)), "{key}");
}

fn refused(key: &str) {
    refused_on(key, &qwerty());
}

fn passes(key: &str) {
    let t = with_row(key, &qwerty());
    assert!(errors(&t).is_empty(), "{key}: {:?}", errors(&t));
    assert!(loaded(&t).is_empty(), "{key}");
}

/// A key deleting that shows [label].
fn deleting(label: &str) -> String {
    format!("<key id=\"x2\" kind=\"function\" label=\"{label}\" send=\"sym:BackSpace\" shortcut=\"backspace\"/>")
}

/// Every `<key id="id" …>` tag of [text] made by [made] (given whether it closes itself).
fn retag(text: &str, id: &str, made: impl Fn(&str) -> String) -> String {
    let head = format!("<key id=\"{id}\"");
    let mut out = String::new();
    let mut rest = text;
    while let Some(i) = rest.find(&head) {
        let end = i + rest[i..].find('>').unwrap() + 1;
        out += &rest[..i];
        out += &made(&rest[i..end]);
        rest = &rest[end..];
    }
    out + rest
}

#[test]
fn every_state_of_a_key_is_judged_and_only_a_true_copy_borrows_a_name() {
    let q = qwerty();
    let e = "<key id=\"e\" label=\"{case:e}\" send=\"e\" shortcut=\"full/e\">";
    for name in ["backspace", "return"] {
        assert_eq!(
            command_both(),
            commands(&q.replace(e, &format!("<key id=\"e\" label=\"{{case:e}}\" shortcut=\"{name}\">"))),
            "{name}"
        );
    }
    assert_eq!(
        command_both(),
        commands(&q.replace(e, "<key id=\"e\" label=\"{case:e}\" letters=\"e\" shortcut=\"backspace\">"))
    );
    refused("<key id=\"bs\" kind=\"letter\" label=\"x\" shortcut=\"backspace\"/>");
    assert_eq!(
        command_both(),
        commands(&q.replace(
            "send=\"sym:space\" swipe-axis=\"both\" shortcut=\"space\"",
            "swipe-axis=\"both\" shortcut=\"return\""
        ))
    );
    refused("<key id=\"bs\" label=\"e\" shortcut=\"backspace\"/>");
    refused(
        "<key id=\"fx\" kind=\"function\" label=\"x\" send=\"lang\" shortcut=\"backspace\"><variant when=\"!composing\" label=\"e\" send=\"e\"/></key>",
    );
    refused(
        "<key id=\"fx\" kind=\"function\" icon=\"backspace\" a11y=\"a11y_key_backspace\" shortcut=\"backspace\"><variant when=\"composing\" label=\"e\"/></key>",
    );
    refused(
        "<key id=\"rx\" kind=\"function\" icon=\"{return-icon}\" a11y=\"{return}\" send=\"sym:Return\" shortcut=\"return\"><variant when=\"composing\" label=\"e\" send=\"e\"/></key>",
    );
    for name in ["backspace", "return"] {
        refused(&format!("<key id=\"sx\" kind=\"function\" label=\"x\" send=\"sym:space\" shortcut=\"{name}\"/>"));
    }
    for send in ["lang", "caps", "picker:emoji", "sym:e"] {
        refused(&format!("<key id=\"cx\" kind=\"function\" label=\"e\" send=\"{send}\" shortcut=\"backspace\"/>"));
    }
    refused("<key id=\"cx\" label=\"{case:e}\" send=\"layout:Number\" shortcut=\"backspace\"/>");
    refused("<key id=\"dx\" kind=\"function\" label=\"5\" send=\"keypad:5\" shortcut=\"backspace\"/>");
    passes(
        "<key id=\"apostrophe-2\" role=\"apostrophe\" kind=\"function\" label=\"分词\" send=\"'\" shortcut=\"separator\"/>",
    );
    passes("<key id=\"space-2\" role=\"space\" kind=\"space\" label=\"x\" send=\"sym:space\" shortcut=\"space\"/>");
    refused("<key id=\"space-2\" role=\"space\" kind=\"space\" label=\"x\" send=\"sym:space\" shortcut=\"return\"/>");
    for label in ["⌫", "删", "DEL"] {
        passes(&format!(
            "<key id=\"bs\" kind=\"function\" label=\"{label}\" send=\"sym:BackSpace\" shortcut=\"backspace\"/>"
        ));
    }
    refused("<key id=\"bs\" kind=\"function\" label=\"e\" send=\"sym:BackSpace\" shortcut=\"backspace\"/>");
    for send in ["layout:Number", "ime-picker"] {
        passes(&format!("<key id=\"go\" kind=\"function\" label=\"符\" send=\"{send}\" shortcut=\"my-qwerty/go\"/>"));
    }
    let grouped =
        q.replace("family=\"letters\"", "family=\"grouped\"").replace("based-on=\"qwerty\"", "based-on=\"k18\"");
    assert!(check(&grouped).errors.iter().all(|e| !(e.key == "command" && e.args[0] == "shift")));
    let shift = check(&grouped.replace("shortcut=\"shift\"", "shortcut=\"backspace\"")).errors;
    assert_eq!(
        vec!["shift"],
        shift.iter().filter(|e| e.key == "command").map(|e| e.args[0].clone()).collect::<Vec<_>>()
    );
    for id in BOARDS.iter().filter(|b| **b != "emoticon") {
        assert!(check(&own(id)).errors.iter().all(|e| e.key != "command"), "{id}");
    }
}

#[test]
fn a_letter_shown_is_a_letter_and_a_base_functions_id_typing_loses_its_name() {
    let copy = "<key id=\"bs2\" kind=\"function\" label=\"⌫\" send=\"sym:BackSpace\" shortcut=\"backspace\"/>";
    for (id, name) in [("backspace", "backspace"), ("enter", "return")] {
        let made = retag(&qwerty(), id, |tag| {
            format!(
                "<key id=\"{id}\" label=\"e\" send=\"e\" shortcut=\"{name}\"{}",
                if tag.ends_with("/>") { "/>" } else { ">" }
            )
        });
        assert_eq!(command_both(), commands(&made), "{id}");
        assert_eq!(command_both(), commands(&with_row(copy, &made)), "{id} with a copy");
    }
    for label in ["e", "{case:e}"] {
        refused(&format!(
            "<key id=\"bs\" kind=\"function\" label=\"{label}\" send=\"sym:BackSpace\" shortcut=\"backspace\"/>"
        ));
    }
}

#[test]
fn a_command_showing_a_letter_is_no_copy_and_a_letter_is_what_the_eye_takes_for_one() {
    let q = qwerty();
    let nine = own("nine");
    for label in ["e", "{case:e}", "{group:we}"] {
        refused(&format!(
            "<key id=\"r2\" kind=\"function\" label=\"{label}\" send=\"sym:Return\" shortcut=\"return\"/>"
        ));
    }
    let enter = "width=\"1.5\" icon=\"{return-icon}\" a11y=\"{return}\"";
    assert_eq!(1, q.matches(enter).count());
    assert_eq!(command_both(), commands(&q.replace(enter, "width=\"1.5\" label=\"e\"")), "enter labelled e");
    refused("<key id=\"l2\" kind=\"function\" label=\"e\" send=\"lang\" shortcut=\"lang\"/>");
    refused_on("<key id=\"r2\" kind=\"function\" label=\"e\" send=\"sym:Escape\" shortcut=\"retype\"/>", &nine);
    assert_eq!(command_both(), commands(&nine.replace("label=\"重输\"", "label=\"e\"")), "retype labelled e");
    for label in ["{punct:e}", "{punct:5}", " e", "e\u{200B}", "ｅ", "\u{0435}", "é", "e\u{0301}", "ab", "E;"] {
        refused(&deleting(label));
    }
    refused_on(&deleting("abc"), &nine);
    refused_on(&deleting("qw"), &own("k18"));
    for label in ["符", "123", "拼", "中", "Emoji", ".com", "{punct:,}", "ㄅ", "あ", "한"] {
        passes(&deleting(label));
    }
}

#[test]
fn a_base_function_key_shown_as_a_letter_keeps_no_command_and_what_draws_nothing_is_not_seen() {
    fn shown_as_e(board: &str, id: &str) -> String {
        let head = format!("<key id=\"{id}\"");
        let i = board.find(&head).unwrap();
        let key = &board[i..i + board[i..].find('>').unwrap() + 1];
        let mut made = key.to_string();
        for attr in ["icon", "a11y", "label", "shortcut"] {
            let a = format!(" {attr}=\"");
            while let Some(s) = made.find(&a) {
                let e = s + a.len() + made[s + a.len()..].find('"').unwrap() + 1;
                made.replace_range(s..e, "");
            }
        }
        let made = made.replacen(&head, &format!("{head} label=\"e\""), 1);
        board.replacen(key, &made, 1)
    }
    for id in ["enter", "backspace", "lang"] {
        assert_eq!(command_both(), commands(&shown_as_e(&qwerty(), id)), "{id}");
    }
    assert_eq!(command_both(), commands(&shown_as_e(&own("nine"), "reset")), "reset");
    for pad in [
        "\u{E0020}",
        "\u{E0001}",
        "\u{E0100}",
        "\u{3164}",
        "\u{115F}",
        "\u{1160}",
        "\u{FFA0}",
        "\u{2800}",
        "\u{00AD}",
        "\u{FE0F}",
    ] {
        for (send, name) in [("sym:BackSpace", "backspace"), ("sym:Return", "return")] {
            let key =
                format!("<key id=\"c2\" kind=\"function\" label=\"e{pad}\" send=\"{send}\" shortcut=\"{name}\"/>");
            assert_eq!(command_both(), commands(&with_row(&key, &qwerty())), "{name} {pad:?}");
        }
    }
    for label in ["\u{1F130}", "\u{1F150}", "\u{1F170}", "\u{1F1EA}"] {
        assert_eq!(command_both(), commands(&with_row(&deleting(label), &qwerty())), "{label}");
    }
}

#[test]
fn a_mark_beyond_the_bmp_is_not_seen_and_every_enclosed_capital_is_a_letter() {
    let text = |cp: u32| char::from_u32(cp).unwrap().to_string();
    let q = qwerty();
    for pad in [0x1D165, 0x1D167, 0x1D16E, 0x101FD, 0x1E944, 0x1D159] {
        let label = format!("e{}", text(pad));
        for (send, name) in [("sym:BackSpace", "backspace"), ("sym:Return", "return")] {
            let key =
                format!("<key id=\"c2\" kind=\"function\" label=\"{label}\" send=\"{send}\" shortcut=\"{name}\"/>");
            assert_eq!(command_both(), commands(&with_row(&key, &q)), "{name} {pad:x}");
        }
    }
    for cp in [0x1F110, 0x1F129, 0x1F12B, 0x1F12E, 0x1F12A, 0x1F18A, 0x1D18F, 0x1D194, 0x1FBF0, 0x1FBF9] {
        assert_eq!(command_both(), commands(&with_row(&deleting(&text(cp)), &q)), "{cp:x}");
    }
}

fn line_of(text: &str, part: &str) -> i32 {
    text.lines().position(|l| l.contains(part)).map_or(0, |i| i as i32 + 1)
}

fn told(text: &str, key: &str) -> Vec<Finding> {
    check(text).warnings.into_iter().filter(|w| w.key == key).collect()
}

fn thirteen_groups() -> String {
    (1..=13)
        .map(|i| format!("<key id=\"g{i}\" width=\"1\" label=\"{{group:a}}\" letters=\"a\" shortcut=\"my-k18/g{i}\"/>"))
        .collect()
}

// @Uat("ST-188")
#[test]
fn what_a_file_writes_held_or_swiped_is_told_once() {
    let q = qwerty();
    let k18 = own("k18");
    let gestures = |n: &str| vec![found(0, "gestures", &[n])];
    assert!(told(&k18, "gestures").is_empty());
    let swiped = k18.replace("letters=\"h\" shortcut=\"g18/h\"", "letters=\"h\" shortcut=\"g18/h\" swipe-down=\"x\"");
    assert_eq!(gestures("1"), told(&swiped, "gestures"));
    let borrowed =
        "<key id=\"h2\" label=\"H\" send=\"commit:h\" shortcut=\"g18/h\" alt=\"!\" swipe-up=\"commit:嗨\"/>\n"
            .to_owned();
    let mine = "<key id=\"h3\" label=\"H\" send=\"commit:h\" shortcut=\"my-qwerty/h3\" long-press=\"commit:嗨\"/>";
    let both = with_row(&(borrowed + mine), &q);
    assert_eq!(gestures("2"), told(&both, "gestures"));
    assert_eq!(vec!["h", "h"], check(&both).commits);
    let bare = own("number").replacen("send=\"sym:KP_Equal\"", "send=\"sym:KP_Equal\" swipe-up=\"x\"", 1);
    assert_eq!(gestures("1"), told(&bare, "gestures"));
}

// @Uat("ST-188")
#[test]
fn a_key_of_the_apps_name_is_the_apps_key_each_told_and_popups_too() {
    let q = qwerty();
    let k18 = own("k18");
    let held = |text: &str| -> Vec<Finding> {
        check(text).warnings.into_iter().filter(|w| w.key.starts_with("held") && w.key != "held-popups").collect()
    };
    let merged = k18.replace("letters=\"h\" shortcut=\"g18/h\"", "letters=\"hjk\" shortcut=\"g18/h\"");
    let line = line_of(&merged, "letters=\"hjk\"");
    assert_eq!(vec![found(line, "held-letters", &["g18/h", "k18"])], held(&merged));
    assert!(held(&merged.replace("shortcut=\"g18/h\"", "shortcut=\"my-k18/hjk\"")).is_empty());
    assert!(held(&with_row("<key id=\"h2\" label=\"H\" send=\"h\" shortcut=\"g18/h\"/>", &q)).is_empty());
    let off = k18.replacen("family=\"grouped\"", "family=\"grouped\" popups=\"off\"", 1);
    assert_eq!(vec![found(0, "held-popups", &["k18"])], told(&off, "held-popups"));
    assert!(told(&k18, "held-popups").is_empty());
}

#[test]
fn a_keys_id_and_name_hold_nothing_unseen() {
    let row = |attrs: &str| with_row(&format!("<key {attrs} label=\"Z\" send=\"commit:z\"/>"), &qwerty());
    let id = row("id=\"z&#x202E;z\" shortcut=\"my-qwerty/zz\"");
    let line = line_of(&id, "z&#x202E;z");
    let hidden =
        |r: &Report| -> Vec<Finding> { r.errors.iter().filter(|e| e.key == "hidden-chars").cloned().collect() };
    assert_eq!(vec![found(line, "hidden-chars", &["zz"])], hidden(&check(&id)));
    assert_eq!(vec!["hidden-chars"], only(keys(&check_with(&id, false, "0.6.1").warnings), "hidden-chars"));
    assert!(only(loaded(&id), "hidden-chars").is_empty());
    let name = row("id=\"zz\" shortcut=\"my-qwerty/z&#x202E;z\"");
    assert_eq!(vec![vec!["my-qwerty/zz"]], args_of(&check(&name).errors, "hidden-chars"));
    assert!(hidden(&check(&row("id=\"zz\" shortcut=\"my-qwerty/zz\""))).is_empty());
}

#[test]
fn a_name_given_elsewhere_holds_nothing_unseen_either() {
    let hidden = "my-qwerty/z&#x202E;y";
    let q = qwerty();
    let variant = with_row(
        &format!(
            "<key id=\"zz\" label=\"Z\" send=\"commit:z\" shortcut=\"my-qwerty/zz\"><variant when=\"ime=english\" shortcut=\"{hidden}\"/></key>"
        ),
        &q,
    );
    let layout_defaults = q.replacen("<defaults", &format!("<defaults shortcut=\"{hidden}\""), 1);
    let row_defaults =
        with_row(&format!("<defaults shortcut=\"{hidden}\"/><key id=\"zz\" label=\"Z\" send=\"commit:z\"/>"), &q);
    let told = |line: i32| vec![found(line, "hidden-chars", &["my-qwerty/zy"])];
    for (text, want) in [
        (&variant, told(line_of(&variant, "shortcut=\"my-qwerty/zz\"><variant"))),
        (&layout_defaults, told(0)),
        (&row_defaults, told(line_of(&row_defaults, "<row><defaults"))),
    ] {
        let got: Vec<Finding> = check(text).errors.into_iter().filter(|e| e.key == "hidden-chars").collect();
        assert_eq!(want, got);
    }
}

// @Uat("ST-192")
#[test]
fn a_grouped_layout_on_the_twenty_six_keys_is_held_to_the_eighteen_but_told_of_its_own_base() {
    let grouped = own("k18").replace("based-on=\"k18\"", "based-on=\"qwerty\"");
    assert_eq!(Some("k18".to_string()), check::base_id(&reader::layout(&grouped).or_null().unwrap(), &sources()));
    let swiped = grouped.replacen("shortcut=\"backspace\"", "shortcut=\"backspace\" swipe-down=\"x\"", 1);
    assert_eq!(vec![found(0, "gestures", &["1"])], told(&swiped, "gestures"));
    let mint = test_data("mint-k17/layouts/k18.xml").replace("id=\"k18\"", "id=\"my-k17\" based-on=\"qwerty\"");
    assert!(told(&mint, "gestures").is_empty());
}

#[test]
fn a_corner_of_a_files_own_is_neither_typed_nor_judged() {
    let q = qwerty();
    for alt in ["\u{202E}moc.live", "code:U+202E", "zz!", "ime-picker"] {
        let xml = with_row(
            &format!("<key id=\"zz\" label=\"Z\" send=\"commit:z\" shortcut=\"my-qwerty/zz\" alt=\"{alt}\"/>"),
            &q,
        );
        assert!(errors(&xml).is_empty(), "{alt}: {:?}", errors(&xml));
        assert_eq!(vec!["z"], check(&xml).commits, "{alt}");
        assert_eq!(vec![found(0, "gestures", &["1"])], told(&xml, "gestures"), "{alt}");
    }
}

// @Uat("ST-602")
#[test]
fn a_row_wider_than_the_board_is_squeezed_told_and_asks_for_081() {
    let q = qwerty();
    let keys = |n: usize, width: &str| -> String {
        (0..n).map(|i| format!("<key id=\"x{i}\" label=\"x\" send=\"x\" width=\"{width}\"/>")).collect()
    };
    let wide = with_row(&keys(13, "1"), &q);
    let r = check_with(&wide, true, "0.8.1");
    assert!(r.errors.is_empty(), "{:?}", r.errors);
    assert_eq!(vec![vec!["13", "10"]], args_of(&r.warnings, "row-wide"));
    assert_eq!("0.8.1", r.min_app);
    assert_ne!("0.8.1", check_with(&with_row(&keys(10, "1"), &q), true, "0.8.1").min_app);
    let theirs = check_with(&wide.replace(" based-on=\"qwerty\"", ""), false, "0.8.1");
    assert_ne!("0.8.1", theirs.min_app, "a theme's own board 0.8.0 takes: it draws the app's in its place");
    let many = with_row(&keys(200, "0.05"), &q);
    assert_eq!("0.8.1", check_with(&many, true, "0.8.1").min_app, "over the keys 0.8.0 takes");
}

#[test]
fn a_layout_read_to_be_drawn_is_held_to_what_needs_no_scene() {
    let q = qwerty();
    for id in ["qwerty", "k14", "k18", "nine", "number", "symbols"] {
        assert!(loaded(&own(id)).is_empty(), "{id}");
    }
    assert!(loaded(&q.replace("role=\"backspace\" ", "")).is_empty(), "lacking ⌫: drawn");
    assert_eq!(vec!["groups"], loaded(&with_row(&thirteen_groups(), &own("k18"))));
    assert_eq!(vec!["name-no-slash"], loaded(&q.replace("shortcut=\"full/q\"", "shortcut=\"mine\"")));
    assert_eq!(vec!["hidden-chars"], loaded(&q.replace("send=\"commit:/\"", "send=\"commit:&#x202E;\"")));
    assert_eq!(vec!["layout-target"], loaded(&q.replace("send=\"commit:/\"", "send=\"layout:Emoji\"")));
    assert_eq!(vec!["id-built-in"], loaded(&q.replace("id=\"my-qwerty\"", "id=\"k18\"")));
    assert!(loaded(&q.replace("name=\"26 键\"", "name=\"26&#x202E;键\"")).is_empty());
    let meta = q.replacen("<defaults", "<meta min-app=\"9.0.0\"/>\n  <defaults", 1);
    assert_eq!(vec!["newer"], loaded(&meta));
}

#[test]
fn the_category_table_is_unicodes() {
    use youmo_scene::categories::{Cat, of};
    let cases = [
        ('a', Some(Cat::Letter)),
        ('名', Some(Cat::Letter)),
        ('\u{02C9}', Some(Cat::Letter)),
        ('5', Some(Cat::Number)),
        ('\u{2163}', Some(Cat::Number)),
        ('\n', Some(Cat::Control)),
        ('\u{2028}', Some(Cat::Control)),
        ('\u{202E}', Some(Cat::Format)),
        ('\u{0301}', Some(Cat::Mark)),
        ('\u{20DD}', Some(Cat::Mark)),
        (' ', None),
        (',', None),
        ('\u{FFFF}', None),
        ('\u{1F600}', None),
    ];
    for (c, cat) in cases {
        assert_eq!(cat, of(c), "{:04X}", u32::from(c));
    }
}

/// The same file holds the Kotlin check and the web page.
#[test]
fn each_table_is_told_the_keys_a_layout_lacks_the_same_everywhere() {
    for line in test_data("layout-check/tables.tsv").lines().filter(|l| !l.starts_with('#')) {
        let [board, puts, lacks] = line.split('\t').collect::<Vec<_>>()[..] else { panic!("{line}") };
        let mut text = own(board);
        for (from, to) in puts.split(" | ").filter_map(|p| p.split_once(" => ")) {
            assert!(text.contains(from), "{line}");
            text = text.replace(from, to);
        }
        let r = check(&text);
        let said: Vec<&str> =
            r.tables.iter().map(|(_, lacks)| if lacks.is_empty() { "-" } else { lacks.as_str() }).collect();
        assert_eq!(lacks, if said.is_empty() { "none".into() } else { said.join(" ") }, "{line} {:?}", r.errors);
        let ims: Vec<&str> = r.tables.iter().map(|(im, _)| *im).collect();
        assert!(said.is_empty() || ims == table_keys::TABLES.map(|(im, _)| im));
    }
}

// the check draws one of the scenes alike by `Asks` and no other: rows or a drawing that read more of the input would
// leave a mistake untold
#[test]
fn scenes_alike_to_the_check_are_drawn_alike() {
    use youmo_scene::engine::env::{Env, Input};
    use youmo_scene::engine::expand::{self, Asks};
    use youmo_scene::engine::measure::{FixedMeasurer, Material};
    use youmo_scene::engine::scene_builder::SceneBuilder;
    let mut theme =
        youmo_scene::theme::reader::theme_plain(&test_data("material-light.xml")).or_null().expect("a theme");
    theme.styles = Vec::new().into();
    let theme = std::rc::Rc::new(theme);
    let s = sources();
    let bindings = r#"<key id="b1" label="{nine-letters:5}"/><key id="b2" label="{group:qw}"/>
        <key id="b3" label="{sp-keys:qw}"/><key id="b4" label="x" badge="{hold-badge}"/><key id="b5" icon="{shift-icon}" a11y="s"/>"#;
    let mut texts: Vec<String> = BOARDS.iter().map(|b| own(b)).collect();
    texts.push(with_row(bindings, &qwerty()));
    let include = "<include src=\"grouped-bottom\"";
    let some = own("k18").replacen(include, &format!("{include} when=\"!scheme=Xiaohe\""), 1);
    assert!(some.contains("!scheme=Xiaohe"));
    texts.push(some);
    texts.push(every());
    let (mut all, mut drawn) = (0, 0);
    for text in &texts {
        let parsed = reader::layout(text);
        let layout = parsed.value().unwrap_or_else(|| panic!("{:?}", parsed.problems()));
        let fragments = check::base_fragments(layout, &s);
        let ims = ["pinyin", "shuangpin", "english", "table"].map(String::from);
        let asks = Asks::new(layout, &fragments);
        let mut seen: Vec<((Vec<bool>, Env), String)> = Vec::new();
        let mut scenes = check::scenes(layout, &ims, layout.pads.as_deref().unwrap_or(&[]));
        // what the check itself never sets
        for (roots, hold_voice) in [(false, false), (true, false), (false, true)] {
            let mut env = scenes[0].env.clone();
            env.texts.other = vec![("root:q".into(), "金".into())];
            (env.input.roots, env.input.hold_voice) = (roots, hold_voice);
            scenes.push(check::Scene { name: format!("roots {roots} hold-voice {hold_voice}"), env });
        }
        for scene in scenes {
            let rows = expand::rows(layout, &fragments, &scene.env, None);
            let builder = SceneBuilder::new(theme.clone(), &scene.env, &FixedMeasurer, &Material, None);
            let built = builder.build(layout, &fragments);
            assert!(format!("{:?}", builder.build_of(layout, &fragments, &rows)) == format!("{built:?}"));
            let shown = format!("{rows:?}\n{built:?}");
            let board = (asks.of(&scene.env), Env { input: Input::default(), ..scene.env.clone() });
            all += 1;
            match seen.iter().find(|(b, _)| *b == board) {
                Some((_, first)) => assert!(*first == shown, "{} {}", layout.id, scene.name),
                None => {
                    drawn += 1;
                    seen.push((board, shown));
                }
            }
        }
    }
    assert!(drawn * 2 < all, "{drawn} of {all}");
}

#[test]
fn a_full_width_space_is_a_character_like_another() {
    for key in [
        "<key id=\"x\u{3000}2\" label=\"\u{3000}\" send=\"commit:\u{3000}\"/>",
        "<key id=\"x2\" label=\"\u{3000}\" send=\"commit:\u{3000}\" shortcut=\"own/x\u{3000}2\"/>",
    ] {
        let text = qwerty().replacen("</row>", &format!("{key}</row>"), 1);
        assert!(errors(&text).is_empty(), "{key}: {:?}", errors(&text));
    }
}
