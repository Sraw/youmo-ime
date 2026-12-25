//! Kotlin `LayoutReaderTest`'s checking cases: what an imported layout gets wrong is a problem with its line.
use youmo_scene::layout::model::{
    Cell, DEFAULT_SHOW, Direction, Face, Key, Layout, LayoutMeta, Letters, OnSplit, Part, Row, RowSplit, Slot, Text,
    Width,
};
use youmo_scene::layout::reader::{self, NAMESPACE};
use youmo_scene::parsed::Parsed;

fn board_with(rows: &str, extra: &str) -> String {
    format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"test\" name=\"t\" family=\"symbols\" columns=\"10\"{extra}>\n{rows}\n</keyboard>"
    )
}

fn board(rows: &str) -> String {
    board_with(rows, "")
}

fn problems(source: &str) -> Vec<String> {
    reader::layout(source).problems().iter().map(ToString::to_string).collect()
}

fn single(p: Vec<String>, has: &str) {
    assert!(p.len() == 1 && p[0].contains(has), "{p:?} says {has}");
}

fn none(source: &str) {
    assert_eq!(Vec::<String>::new(), problems(source), "{source}");
}

fn some(source: &str) {
    assert!(!problems(source).is_empty(), "{source}");
}

fn literal(s: &str) -> Option<Text> {
    Some(Text::Literal(s.into()))
}

fn binding(name: &str, arg: Option<&str>) -> Option<Text> {
    Some(Text::Binding { name: name.into(), arg: arg.map(Into::into) })
}

#[test]
fn unknown_attribute_is_a_problem_with_its_line() {
    let p = problems(&board("<row>\n<key id=\"a\" label=\"a\" colour=\"red\"/>\n</row>"));
    assert_eq!(vec!["line 3: <key>: unknown attribute colour=".to_string()], p);
}

#[test]
fn ids_are_unique_and_never_view() {
    single(
        problems(&board("<row><key id=\"a\" label=\"a\"/></row>\n<row><key id=\"a\" label=\"b\"/></row>")),
        "the id \"a\" is used twice",
    );
    single(problems(&board("<row><key id=\"view:3\" label=\"a\"/></row>")), "not starting view:");
}

#[test]
fn keys_across_rows_a_letterless_letters_board_and_an_icon_key_without_a11y() {
    none(&board("<row><key id=\"a\" label=\"a\" rows=\"2\"/></row>"));
    single(problems(&board("<row><key id=\"a\" icon=\"x\"/></row>")), "a11y");
    none(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"qwerty\" name=\"t\" family=\"letters\" columns=\"10\"><row><key id=\"q\" label=\"q\"/></row></keyboard>"
    ));
}

#[test]
fn actions_are_of_the_vocabulary() {
    for ok in [
        "sym:BackSpace",
        "caps:lock",
        "code:U+F0104",
        ":",
        "action:tone-5",
        "action:zhuyin-slot",
        "code:U+0000",
        "code:U+D7FF",
        "code:U+E000",
        "code:U+10FFFF",
        "emoji-search:off",
    ] {
        assert_eq!(Some(ok.to_string()), reader::action(ok), "{ok}");
    }
    for bad in [
        "launch:rockets",
        "::",
        "action:tone",
        "action:tone-6",
        "action:anything",
        "action:group",
        "code:U+110000",
        "code:U+FFFFFF",
        "code:U+D800",
        "code:U+DBFF",
        "code:U+DC00",
        "code:U+DFFF",
        "code:U+12",
        "code:U+d800",
        "layout:",
        "emoji-search:maybe",
        "emoji-search:",
    ] {
        assert_eq!(None, reader::action(bad), "{bad}");
    }
    single(problems(&board("<row><key id=\"a\" label=\"a\" send=\"launch:rockets\"/></row>")), "send=");
    assert_eq!(Some(0x10FFFF), reader::code_point("code:U+10FFFF"));
    assert_eq!(None, reader::code_point("code:U+DFFF"));
}

#[test]
fn split_side_is_refused_on_a_board_split_in_halves() {
    let asks = "<row><key id=\"a\" label=\"a\" send=\"commit:a\" when=\"split-side=left\"/></row>";
    single(problems(&board_with(asks, " on-split=\"split\"")), "not supported yet");
    none(&board(asks));
}

#[test]
fn texts_and_bindings() {
    assert_eq!(literal("a"), reader::text("a"));
    assert_eq!(binding("case", Some("q")), reader::text("{case:q}"));
    assert_eq!(binding("comma", None), reader::text("{comma}"));
    assert_eq!(None, reader::text("{nonsense}"));
}

#[test]
fn wrong_root_and_malformed_xml() {
    assert!(matches!(reader::layout(&format!("<fragment xmlns=\"{NAMESPACE}\" id=\"x\"/>")), Parsed::Failed(_)));
    assert!(matches!(reader::layout("<keyboard"), Parsed::Failed(_)));
    some(&board("<row/>"));
    some(&board_with("<row><key id=\"a\" label=\"a\"/></row>", " on-split=\"sideways\""));
    some(
        "<keyboard xmlns=\"x\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\"><row><key id=\"a\" label=\"a\"/></row></keyboard>",
    );
}

#[test]
fn fragments_and_includes() {
    let f = reader::fragment(&format!(
        "<fragment xmlns=\"{NAMESPACE}\" id=\"bottom\"><defaults kind=\"function\"/><row><key id=\"x\" label=\"x\"/></row></fragment>"
    ))
    .or_null()
    .unwrap();
    assert_eq!("bottom", f.id);
    assert_eq!(Some("function"), f.defaults.kind.as_deref());
    assert_eq!(1, f.rows.len());
}

#[test]
fn an_id_twice_is_fine_where_each_has_a_condition() {
    none(&board(
        "<row><key id=\"a\" label=\"a\" when=\"field=url\"/></row>\n<row><key id=\"a\" label=\"b\" when=\"field=email\"/></row>",
    ));
    single(
        problems(&board(
            "<row><key id=\"a\" label=\"a\" when=\"field=url\"/></row>\n<row><key id=\"a\" label=\"b\"/></row>",
        )),
        "used twice",
    );
    none(&board(
        "<row when=\"field=url\"><key id=\"a\" label=\"a\"/></row>\n<row when=\"field=email\"><key id=\"a\" label=\"b\"/></row>",
    ));
}

#[test]
fn popups_are_checked() {
    let popup = |p: &str| board(&format!("<row><key id=\"a\" label=\"a\">{p}</key></row>"));
    none(&popup("<popup from=\"nine\"/>"));
    none(&popup("<popup preset=\"q\" symbols-from=\"2\"/>"));
    for bad in [
        "<popup preset=\"a b\"/>",
        "<popup from=\"none\" preset=\"q\"/>",
        "<popup symbols-from=\"many\"/>",
        "<popup from=\"list\"/>",
        "<popup from=\"nine\"><item text=\"x\"/></popup>",
    ] {
        some(&popup(bad));
    }
}

#[test]
fn bad_bindings_and_numbers_are_problems() {
    let key = |attrs: &str| board(&format!("<row><key id=\"a\" {attrs}/></row>"));
    some(&key("icon=\"x\" a11y=\"{nonsense}\""));
    // a number the JVM and JS would read differently is not one
    for w in ["1e1", "0x10", " 2"] {
        some(&key(&format!("label=\"a\" width=\"{w}\"")));
    }
    none(&key("label=\"a\" width=\".5\""));
    some(&key("label=\"a\" rows=\"+2\""));
    assert_eq!(binding("punct", Some("，")), reader::text("{punct:，}"));
    assert_eq!(None, reader::text("{punct: }"));
    none(&key("label=\"{punct:,.?!}\""));
    // basic plane alone, so the JVM and the theme maker's JS count a run alike
    some(&key("label=\"{punct:😀}\""));
    for attr in ["alt", "a11y"] {
        some(&key(&format!("label=\"a\" {attr}=\"{{punct:,.}}\"")));
        none(&key(&format!("label=\"a\" {attr}=\"{{punct:,}}\"")));
    }
}

#[test]
fn a_group_binding_is_of_one_or_two_letters_and_longer_groups_are_written_out() {
    assert_eq!(binding("group", Some("qw")), reader::text("{group:qw}"));
    assert_eq!(binding("group", Some("l;")), reader::text("{group:l;}"));
    assert_eq!(None, reader::text("{group:hjk}"));
    some(&board("<row><key id=\"hjk\" label=\"{group:hjk}\" letters=\"hjk\"/></row>"));
    let l = reader::layout(&board("<row><key id=\"hjk\" label=\"HJK\" letters=\"hjk\"/></row>")).or_null().unwrap();
    let keys: Vec<_> = l
        .parts
        .iter()
        .filter_map(|p| if let Part::Row(r) = p { Some(r) } else { None })
        .flat_map(|r| r.cells.iter())
        .filter_map(|c| if let Cell::Key(k) = c { Some(k) } else { None })
        .collect();
    assert_eq!(1, keys.len());
    assert_eq!(literal("HJK"), keys[0].attrs.label);
    assert_eq!(Some("hjk".to_string()), keys[0].letters.as_ref().map(|l| l.group()));
}

fn scroll_board(cells: &str, family: &str, row: &str) -> String {
    format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"test\" name=\"t\" family=\"{family}\" columns=\"10\">\n{row}{cells}<key id=\"1\" label=\"1\"/></row>\n</keyboard>"
    )
}

#[test]
fn a_scroll_slot_written_wrong_does_not_read() {
    let slot = "<slot kind=\"scroll\" list=\"nine\"/>";
    let wrong = [
        (scroll_board("<slot kind=\"scroll\"/>", "number", "<row>"), "list= is required"),
        (scroll_board("<slot kind=\"scroll\" list=\"symbols\"/>", "number", "<row>"), "list=\"symbols\" is not"),
        (scroll_board("<slot kind=\"nine-side\" list=\"nine\"/>", "nine", "<row>"), "list= is a scroll slot's"),
        (
            scroll_board("<slot kind=\"nine-side\" direction=\"vertical\"/>", "nine", "<row>"),
            "direction= is a scroll slot's",
        ),
        (scroll_board("<slot kind=\"scroll\" list=\"nine\" show=\"0\"/>", "number", "<row>"), "show=\"0\" is not"),
        (scroll_board("<slot kind=\"scroll\" list=\"nine\" show=\"21\"/>", "number", "<row>"), "show=\"21\" is not"),
        (
            scroll_board("<slot kind=\"scroll\" list=\"nine\" direction=\"diagonal\"/>", "number", "<row>"),
            "direction=\"diagonal\" is not",
        ),
        (
            scroll_board("<slot kind=\"scroll\" list=\"nine\"><item text=\"a\"/></slot>", "number", "<row>"),
            "<item> is not allowed in <slot>",
        ),
        (scroll_board(&slot.repeat(11), "number", "<row>"), "more than 10 scroll slots"),
        (scroll_board(slot, "symbols", "<row>"), "not symbols"),
        (scroll_board(slot, "emoji-search", "<row>"), "not emoji-search"),
        (scroll_board(slot, "letters", "<row split=\"halves\">"), "split in halves"),
    ];
    for (text, says) in wrong {
        let p = problems(&text);
        assert!(p.iter().any(|m| m.contains(says)), "{p:?} says {says}");
    }
    none(
        &scroll_board(slot, "letters", "<row split=\"halves\">")
            .replace("scroll", "nine-side")
            .replace(" list=\"nine\"", ""),
    );
    none(&scroll_board(&slot.repeat(2), "number", "<row>"));
    let fragment = format!("<fragment xmlns=\"{NAMESPACE}\" id=\"f\"><row>{slot}</row></fragment>");
    assert!(reader::fragment(&fragment).problems().iter().any(|p| p.message.contains("not a fragment")));
}

fn read(source: &str) -> Layout {
    match reader::layout(source) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => panic!("{source}: {p:?}"),
    }
}

/// A built-in layout (Forms.layout).
fn built_in(name: &str) -> Layout {
    let path = format!("{}/../../keyboard-scene/src/commonMain/layouts/{name}.xml", env!("CARGO_MANIFEST_DIR"));
    read(&std::fs::read_to_string(path).expect(name))
}

fn rows(l: &Layout) -> Vec<&Row> {
    l.parts
        .iter()
        .filter_map(|p| match p {
            Part::Row(r) => Some(r),
            _ => None,
        })
        .collect()
}

fn keys(l: &Layout) -> Vec<&Key> {
    rows(l).into_iter().flat_map(|r| r.cells.iter()).filter_map(as_key).collect()
}

fn as_key(c: &Cell) -> Option<&Key> {
    match c {
        Cell::Key(k) => Some(k),
        _ => None,
    }
}

fn key<'a>(r: &'a Row, id: &str) -> &'a Key {
    r.cells.iter().filter_map(as_key).find(|k| k.id == id).unwrap_or_else(|| panic!("no {id}"))
}

fn action<'a>(k: &'a Key, name: &str) -> Option<&'a str> {
    k.attrs.actions.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str())
}

// contract: the committed example layout reads as written; a reader change that breaks a shared layout fails here
#[test]
fn the_qwerty_example_reads() {
    let l = built_in("qwerty");
    assert_eq!("qwerty", l.id);
    assert_eq!(10.0, l.columns);
    assert_eq!(OnSplit::Split, l.on_split);
    let rows = rows(&l);
    assert_eq!(4, rows.len());
    assert_eq!(
        vec![RowSplit::Halves, RowSplit::Halves, RowSplit::Halves, RowSplit::Scale],
        rows.iter().map(|r| r.split).collect::<Vec<_>>()
    );
    let q = as_key(&rows[0].cells[0]).expect("a key");
    assert_eq!(binding("case", Some("q")), q.attrs.label);
    assert_eq!(None, q.attrs.alt);
    assert_eq!(1, q.variants.len());
    assert_eq!(binding("root", Some("q")), q.variants[0].attrs.label);
    assert_eq!(Some("q"), action(q, "send"));
    assert_eq!(None, action(q, "swipe-up"));
    assert_eq!(Some("full/q".to_string()), q.attrs.shortcut);
    let theirs = read(&board(r#"<row><key id="q" label="q" alt="{alt:q}" swipe-up="1" shortcut="q"/></row>"#));
    let theirs = keys(&theirs)[0].clone();
    assert_eq!(binding("alt", Some("q")), theirs.attrs.alt);
    assert_eq!(Some("1"), action(&theirs, "swipe-up"));
    let space = key(rows[3], "space");
    assert_eq!(Some(Width::Fill), space.attrs.width);
    assert_eq!(Some(Face::Special), space.attrs.face);
    assert_eq!(binding("hold-badge", None), space.attrs.badge);
    let semicolon = key(rows[1], "semicolon");
    assert_eq!(Some(true), semicolon.attrs.split_after);
    assert_eq!(Some(false), semicolon.attrs.mark);
    let enter = key(rows[3], "enter");
    assert_eq!(vec!["newline", "picker:"], enter.menu.iter().map(|m| m.action.as_str()).collect::<Vec<_>>());
    let domain = key(rows[3], "domain");
    assert_eq!(
        Some(vec![".com", ".cn", ".net", ".org"]),
        domain.popup.as_ref().map(|p| p.items.iter().map(|i| i.0.as_str()).collect::<Vec<_>>())
    );
    assert_eq!(Some("true"), action(key(rows[2], "backspace"), "repeat"));
}

// 0.6.0's handwriting keyboard's 注: a layout written for it still reads, warned of, the key doing nothing of it
#[test]
fn the_handwriting_keyboards_reading_key_is_warned_of_and_read() {
    let l = reader::layout(&board(concat!(
        r#"<row><key id="a" label="注" role="reading" send="reading" long-press="reading:tone">"#,
        r#"<popup from="list"><item text="x" send="reading"/></popup>"#,
        r#"<menu><item label="y" do="reading"/><item label="z" do="lang"/></menu></key></row>"#,
    )));
    assert!(l.problems().is_empty(), "{:?}", l.problems());
    assert_eq!(5, l.warnings().len(), "{:?}", l.warnings());
    assert!(l.warnings().iter().all(|w| w.message.contains("注 is gone")), "{:?}", l.warnings());
    let only = reader::layout(&board(
        r#"<row><key id="a" label="注"><menu><item label="y" do="reading:tone"/><item label="z" do="reading:style"/></menu></key></row>"#,
    ));
    assert!(only.problems().is_empty(), "{:?}", only.problems());
    assert_eq!(2, only.warnings().len(), "{:?}", only.warnings());
    assert!(keys(&only.or_null().expect("reads"))[0].menu.is_empty());
    some(&board(r#"<row><key id="a" label="a"><menu></menu></key></row>"#));
    some(&board(r#"<row><key id="a" label="a" role="reading:tone"/></row>"#));
}

#[test]
fn a_keys_preview_is_on_or_off() {
    let l = built_in("zhuyin-nine");
    let nine = keys(&l);
    let preview = |id: &str| action(nine.iter().find(|k| k.id == id).expect(id), "preview");
    assert_eq!(Some("on"), preview("r1c1"));
    assert_eq!(Some("on"), preview("r2c5"));
    assert_eq!(Some("off"), preview("r4c4"));
    assert_eq!(None, preview("r1c2"));
    single(problems(&board(r#"<row><key id="a" label="a" preview="maybe"/></row>"#)), "preview");
}

// a key's letters as one group, the key's own (no variant's, no default's), row by row as they sit on the key
#[test]
fn a_group_keys_letters_are_its_own() {
    let l18 = built_in("k18");
    let k18 = keys(&l18);
    let of = |ks: &[&Key], id: &str| ks.iter().find(|k| k.id == id).expect(id).letters.clone();
    assert_eq!(Some(Letters { rows: vec!["we".into()] }), of(&k18, "r1c2"));
    assert_eq!(Some("l;".to_string()), of(&k18, "r2c6").map(|l| l.group()));
    assert_eq!(None, of(&k18, "apostrophe"));
    assert_eq!(
        vec!["we", "rt", "io", "sd", "fg", "jk", "l;", "xc", "bn"],
        k18.iter().filter(|k| k.leans()).map(|k| k.letters.as_ref().unwrap().group()).collect::<Vec<_>>()
    );
    let l14 = built_in("k14");
    let k14 = keys(&l14);
    assert_eq!(Some(Letters { rows: vec!["as".into()] }), of(&k14, "r2c1"));
    let leans = |ks: &[&Key], id: &str| ks.iter().find(|k| k.id == id).expect(id).leans();
    assert_eq!((true, false), (leans(&k14, "r2c1"), leans(&k14, "r2c5")));
    none(&board(r#"<row><key id="g" label="PQRS" letters="pqrs"/></row>"#));
    let grid = read(&board(
        r#"<row><key id="g" label="PQRS" letters="pq rs"/><key id="h" label="T" letters="tu" lean="off"/></row>"#,
    ));
    let grid = keys(&grid);
    let g = grid[0].letters.as_ref().unwrap();
    assert_eq!(vec!["pq", "rs"], g.rows);
    assert_eq!("pqrs", g.group());
    assert_eq!("pq rs", g.to_string());
    assert_eq!(vec![true, false], grid.iter().map(|k| k.leans()).collect::<Vec<_>>());
    for bad in ["PQ", "abcdef", "ab cd ef", "a  b", " ab", "ab ", "", "ü"] {
        single(problems(&board(&format!(r#"<row><key id="g" label="x" letters="{bad}"/></row>"#))), "letters=");
    }
    for twice in ["aba", "ab a"] {
        single(problems(&board(&format!(r#"<row><key id="g" label="x" letters="{twice}"/></row>"#))), "twice");
    }
    single(problems(&board(r#"<row><key id="g" label="x" letters="ab" lean="no"/></row>"#)), "lean=");
    single(problems(&board(r#"<row><key id="g" label="x" lean="off"/></row>"#)), "lean=");
    some(&board(r#"<row><key id="g" label="x" letters="a"><variant when="ime=pinyin" letters="b"/></key></row>"#));
    some(&board(r#"<defaults letters="a"/><row><key id="g" label="x"/></row>"#));
}

#[test]
fn conditions_read_with_their_or_groups() {
    let l = built_in("qwerty");
    let semicolon = rows(&l)[1].cells.iter().find(|c| c.id() == Some("semicolon")).expect("semicolon");
    assert_eq!(Some(2), semicolon.condition().map(|c| c.any_of.len()));
}

/// The text of each warning's first match of `pick`, a `"…"` or a `pad=…`.
fn picked(w: &[youmo_scene::parsed::Problem], quoted: bool) -> Vec<String> {
    w.iter()
        .map(|p| {
            let m = &p.message;
            if quoted {
                let a = m.find('"').expect("quoted") + 1;
                m[a..a + m[a..].find('"').expect("closed")].to_string()
            } else {
                let a = m.find("pad=").expect("pad=");
                let n = m[a + 4..].find(|c: char| !(c.is_ascii_lowercase() || c == '-')).unwrap_or(m.len() - a - 4);
                m[a..a + 4 + n].to_string()
            }
        })
        .collect()
}

#[test]
fn a_layout_of_its_own_says_who_made_it_what_it_is_based_on_and_its_pads() {
    let row = r#"<row><key id="a" label="a"/></row>"#;
    let meta =
        r#"<meta author="某人" version="1.2" license="CC-BY-4.0" min-app="0.6.1" description="H 和 JK 并成一个键"/>"#;
    let l = read(&board_with(&format!("{meta}\n<defaults kind=\"letter\"/>\n{row}"), r#" based-on="symbols""#));
    assert_eq!(
        Some(LayoutMeta {
            author: Some("某人".into()),
            version: Some("1.2".into()),
            license: Some("CC-BY-4.0".into()),
            min_app: Some("0.6.1".into()),
            description: Some("H 和 JK 并成一个键".into()),
        }),
        l.meta
    );
    assert_eq!(Some("symbols".to_string()), l.based_on);
    assert_eq!(None, l.pads);
    assert_eq!(1, l.parts.len(), "<meta> is no part");
    let q = built_in("qwerty");
    assert_eq!((None, None), (q.meta, q.based_on));
    single(problems(&board(&format!("{row}\n{meta}"))), "<meta> must come first");
    single(problems(&board(&format!("{meta}\n{meta}\n{row}"))), "twice");
    single(problems(&board(&format!("<meta min-app=\"next\"/>\n{row}"))), "min-app");
    single(problems(&board(&format!("<meta author=\"{}\"/>\n{row}", "x".repeat(65)))), "author");
    single(problems(&board(&format!("<meta><x/></meta>\n{row}"))), "not allowed");
    single(problems(&board_with(row, r#" based-on="Qwerty""#)), "based-on");
    let number =
        |pads: &str| board_with(row, &format!(" pads=\"{pads}\"")).replace("family=\"symbols\"", "family=\"number\"");
    let full = Some(vec!["full".to_string()]);
    assert_eq!(full, read(&number("full")).pads);
    // the fields of the pads merged (0.6.3's digits…, 0.7.1's phone and datetime) have the full one: a board for them is for it, with a warning
    let merged = reader::layout(&number("full digits decimal phone datetime"));
    assert_eq!(vec!["digits", "decimal", "phone", "datetime"], picked(merged.warnings(), true));
    assert_eq!(full, merged.or_null().expect("reads").pads);
    assert_eq!(full, read(&number("signed signed-decimal")).pads);
    assert_eq!(full, read(&number("phone")).pads);
    // a key only for a pad merged shows nowhere now: told, still read
    let old = reader::layout(&number("full").replace("<key ", r#"<key when="pad=full|digits, !pad=decimal" "#));
    assert_eq!(vec!["pad=digits", "pad=decimal"], picked(old.warnings(), false));
    let phone = reader::layout(&number("full").replace("<key ", r#"<key when="pad=full|phone, !pad=datetime" "#));
    assert_eq!(vec!["pad=phone", "pad=datetime"], picked(phone.warnings(), false));
    assert!(reader::layout(&number("full").replace("<key ", r#"<key when="pad=full" "#)).warnings().is_empty());
    single(problems(&number("full abacus")), "abacus");
    single(problems(&number("full full")), "twice");
    single(problems(&board_with(row, r#" pads="full""#)), "number board");
}

#[test]
fn variants_gaps_with_a_look_and_board_switches() {
    let l = read(&board_with(
        concat!(
            r#"<row><key id="a" label="a"><variant when="composing" label="分词" text-size="16"/></key>"#,
            r#"<gap width="1" look="function" class="blank"/><slot id="s" kind="nine-side" width="2" look="function" face="keep"/></row>"#
        ),
        r#" preview="off" popups="off""#,
    ));
    assert_eq!((false, false), (l.preview, l.popups));
    let cells = &rows(&l)[0].cells;
    let Cell::Key(a) = &cells[0] else { panic!("{:?}", cells[0]) };
    assert_eq!(1, a.variants.len());
    assert_eq!(literal("分词"), a.variants[0].attrs.label);
    assert_eq!(Some(16.0), a.variants[0].attrs.text_size);
    // a 0.6.0 gap's look and class read, drawn no more (NumberPadsTest)
    let Cell::Gap(g) = &cells[1] else { panic!("{:?}", cells[1]) };
    assert_eq!(Width::Units(1.0), g.width);
    let Cell::Slot(s) = &cells[2] else { panic!("{:?}", cells[2]) };
    assert_eq!(Some("function".to_string()), s.look);
    single(problems(&board(r#"<row><key id="a" label="a"><variant label="b"/></key></row>"#)), "when");
    some(&board(r#"<row><gap width="1"><key id="a" label="a"/></gap><key id="b" label="b"/></row>"#));
}

#[test]
fn a_composed_key_written_with_no_name_is_named_as_the_apps_are() {
    let names = |family: &str, rows: &str| -> Vec<Option<String>> {
        let l = read(&format!(
            "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"{family}\" columns=\"10\">{rows}</keyboard>"
        ));
        keys(&l).iter().map(|k| k.attrs.shortcut.clone()).collect()
    };
    let s = |v: &[Option<&str>]| v.iter().map(|x| x.map(String::from)).collect::<Vec<_>>();
    let nine = concat!(
        r#"<row><key id="1" label="1"><popup from="nine"/></key><key id="2" label="ABC" shortcut="t9/9"><popup from="nine"/></key>"#,
        r#"<key id="x" label="x"><popup from="nine"/></key><key id="3" label="3"/></row>"#
    );
    assert_eq!(s(&[Some("t9/1"), Some("t9/9"), None, None]), names("nine", nine));
    assert_eq!(s(&[None, Some("t9/9"), None, None]), names("symbols", nine));
    let groups = concat!(
        r#"<row><key id="a" label="ㄅㄉㄚ"><popup from="group"/></key><key id="b" label="ㄍ" shortcut="zy9/7"><popup from="group"/></key>"#,
        r#"<key id="c" label="ㄓ"><popup from="group"/></key></row>"#
    );
    assert_eq!(s(&[Some("zy9/1"), Some("zy9/7"), Some("zy9/3")]), names("zhuyin-nine", groups));
    // a name another key wrote is not given twice (two keys would share one list): left unnamed, warned
    let taken = concat!(
        r#"<row><key id="a" label="ㄅㄉㄚ" shortcut="zy9/2"><popup from="group"/></key><key id="b" label="ㄍ"><popup from="group"/></key>"#,
        r#"<key id="c" label="ㄓ"><popup from="group"/></key></row>"#
    );
    assert_eq!(s(&[Some("zy9/2"), None, Some("zy9/3")]), names("zhuyin-nine", taken));
    let twice = concat!(
        r#"<row><key id="2" label="ABC" shortcut="t9/9"><popup from="nine"/></key>"#,
        r#"<key id="9" label="WXYZ"><popup from="nine"/></key></row>"#
    );
    assert_eq!(s(&[Some("t9/9"), None]), names("nine", twice));
}

fn first_slot(l: &Layout) -> Slot {
    match &rows(l)[0].cells[0] {
        Cell::Slot(s) => s.clone(),
        c => panic!("{c:?}"),
    }
}

// a layout names a scroll column's category and look; its items are the app's
#[test]
fn a_scroll_slot_reads_its_list_direction_and_show() {
    let l = read(&scroll_board(
        r#"<slot id="s" kind="scroll" list="url" direction="horizontal" show="6" width="3"/>"#,
        "number",
        "<row>",
    ));
    let s = first_slot(&l);
    assert_eq!("scroll", s.kind);
    assert_eq!(Some("url".to_string()), s.list);
    assert_eq!(Direction::Horizontal, s.direction);
    assert_eq!(6, s.show);
    let d = first_slot(&read(&scroll_board(r#"<slot kind="scroll" list="nine"/>"#, "number", "<row>")));
    assert_eq!(Direction::Vertical, d.direction);
    assert_eq!(DEFAULT_SHOW, d.show);
    // drawn on the function keys' block when the layout says nothing
    assert_eq!((Some("function".to_string()), Face::Keep), (d.look, d.face));
    let own = first_slot(&read(&scroll_board(
        r#"<slot kind="scroll" list="nine" look="letter" face="default"/>"#,
        "number",
        "<row>",
    )));
    assert_eq!((Some("letter".to_string()), Face::Default), (own.look, own.face));
    for family in reader::SCROLL_FAMILIES {
        assert_eq!(
            Vec::<String>::new(),
            problems(&scroll_board(r#"<slot kind="scroll" list="nine"/>"#, family, "<row>")),
            "on {family}"
        );
    }
}

// 0.7.0's phone and date lists: their fields have the number pad's now, so a column of them is read as it, told
#[test]
fn a_scroll_slot_of_a_list_merged_is_the_number_pads_with_a_warning() {
    for list in ["phone", "datetime"] {
        let read = reader::layout(&scroll_board(&format!(r#"<slot kind="scroll" list="{list}"/>"#), "number", "<row>"));
        let w = read.warnings().to_vec();
        assert!(w.len() == 1 && w[0].message.contains(&format!("\"{list}\" is the number pad's list now")), "{w:?}");
        assert_eq!(Some("number".to_string()), first_slot(&read.or_null().expect("reads")).list);
    }
}
