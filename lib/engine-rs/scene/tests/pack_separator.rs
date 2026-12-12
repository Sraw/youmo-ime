//! Kotlin PackSeparatorTest: a pack's qwerty.xml of before 0.6.1 given the app's 分词 in Shift's place while pinyin is
//! typed, two places of its text changed, the rest as it was.
mod common;
use common::assert_rows;
use std::path::PathBuf;
use youmo_scene::kt::OMap;
use youmo_scene::layout::key_data::{self, Mode};
use youmo_scene::layout::model::*;
use youmo_scene::layout::pack_separator::{self, Rewrite};
use youmo_scene::layout::reader;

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

fn v060() -> String {
    test_data("qwerty-060.xml")
}

fn app_fragments() -> OMap<String, Fragment> {
    vec![("grouped-bottom".into(), reader::fragment(&test_data("grouped-bottom.xml")).or_null().unwrap())]
}

fn app() -> Layout {
    reader::layout(&test_data("qwerty.xml")).or_null().unwrap()
}

fn rewrite(text: &str, own: &[(&str, &str)]) -> Rewrite {
    let own: Vec<(String, String)> = own.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    let own_text = move |id: &str| own.iter().find(|(k, _)| k == id).map(|(_, v)| v.clone());
    let bottom = test_data("grouped-bottom.xml");
    let app_text = move |id: &str| (id == "grouped-bottom").then(|| bottom.clone());
    pack_separator::add_separator(text, &own_text, &app_text, &app(), &app_fragments())
}

fn done_with(text: &str, own: &[(&str, &str)]) -> String {
    match rewrite(text, own) {
        Rewrite::Done(t) => t,
        Rewrite::Kept(why) => panic!("kept: {why}"),
    }
}

fn done(text: &str) -> String {
    done_with(text, &[])
}

fn kept_with(text: &str, why: &str, own: &[(&str, &str)]) {
    match rewrite(text, own) {
        Rewrite::Kept(w) => assert!(w.contains(why), "{w}, not {why}"),
        Rewrite::Done(_) => panic!("done, not kept: {why}"),
    }
}

fn kept(text: &str, why: &str) {
    kept_with(text, why, &[]);
}

const SHIFT_060: &str = "<key id=\"shift\" role=\"shift\" kind=\"function\" width=\"1.5\" icon=\"{shift-icon}\" a11y=\"a11y_key_shift\" shortcut=\"shift\"\n         send=\"caps\" double-tap=\"caps:lock\" when=\"!table\"/>";

fn with_shift(shift: &str) -> String {
    let out = v060().replace(SHIFT_060, shift);
    assert!(out != v060() || shift == SHIFT_060);
    out
}

fn parse(c: &str) -> Condition {
    Condition::parse(c).or_null().unwrap()
}

fn line_with(text: &str, part: &str) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| l.contains(part)).collect();
    assert_eq!(1, lines.len(), "{part}");
    lines[0].to_string()
}

#[test]
fn the_file_of_060_becomes_the_apps_own_two_places_changed() {
    let out = done(&v060());
    let whens = |l: &Layout| -> Vec<(String, Option<String>)> {
        l.parts
            .iter()
            .filter_map(|p| if let Part::Row(r) = p { Some(r) } else { None })
            .flat_map(|r| &r.cells)
            .filter_map(|c| {
                if let Cell::Key(k) = c {
                    Some((k.id.clone(), k.condition.as_ref().map(|c| c.to_string())))
                } else {
                    None
                }
            })
            .collect()
    };
    let read = reader::layout(&out).or_null().unwrap();
    assert_eq!(whens(&app()), whens(&key_data::of("qwerty", &read, &Vec::new(), Mode::Pack, None, None).layout));
    let separator = "<key id=\"apostrophe\" role=\"apostrophe\" kind=\"function\" width=\"1.5\" label=\"分词\" text-size=\"16\" a11y=\"a11y_key_separator\" send=\"'\" shortcut=\"separator\" when=\"composing !table\"/>";
    let expected = v060().replace(
        SHIFT_060,
        &format!("{}\n    {separator}", SHIFT_060.replace("when=\"!table\"", "when=\"!table !composing\"")),
    );
    assert_eq!(expected, out);
}

#[test]
fn what_shift_and_separator_are_where_shift_had_no_when() {
    let out = done(&with_shift(
        "<key id=\"shift\" role=\"shift\" kind=\"function\" width=\"1.5\" icon=\"{shift-icon}\" a11y=\"a11y_key_shift\" send=\"caps\"/>",
    ));
    assert!(out.contains("<key id=\"shift\" role=\"shift\" kind=\"function\" width=\"1.5\" icon=\"{shift-icon}\" a11y=\"a11y_key_shift\" send=\"caps\" when=\"!composing, table\"/>\n    <key id=\"apostrophe\""), "{out}");
    assert!(out.contains("when=\"composing !table\"/>\n    <key id=\"lookup\""));
}

struct Flags<'a> {
    table: Option<&'a str>,
    flags: [(&'a str, bool); 3],
}

impl Facts for Flags<'_> {
    fn has(&self, name: &str, values: Option<&[String]>) -> bool {
        if name == "table" {
            self.table.is_some_and(|t| values.is_none_or(|v| v.iter().any(|x| x == t)))
        } else {
            self.flags.iter().any(|(n, on)| *n == name && *on)
        }
    }
}

#[test]
fn the_conditions_split_where_shift_was_and_nowhere_else() {
    let whens = [
        None,
        Some("!table"),
        Some("table"),
        Some("table=wbx"),
        Some("!table=wbx"),
        Some("!composing"),
        Some("composing"),
        Some("landscape, compact"),
        Some("!table landscape, table=wbx"),
        Some("composing !table"),
        Some("!table=wbx compact"),
        Some("table !composing, landscape"),
    ];
    for w in whens {
        let original = w.map(parse);
        let groups = original.as_ref().map_or_else(|| vec![Vec::new()], |c| c.any_of.clone());
        let shift = Condition { any_of: pack_separator::shift_groups(&groups) };
        let separator = Condition { any_of: pack_separator::separator_groups(&groups) };
        for table in [None, Some("wbx"), Some("cj")] {
            for bits in 0..8 {
                let facts = Flags {
                    table,
                    flags: [("composing", bits & 1 != 0), ("landscape", bits & 2 != 0), ("compact", bits & 4 != 0)],
                };
                let was = original.as_ref().is_none_or(|c| c.holds(&facts));
                let s = !shift.any_of.is_empty() && shift.holds(&facts);
                let p = !separator.any_of.is_empty() && separator.holds(&facts);
                let at = format!("when={w:?} table={table:?} bits={bits}");
                assert_eq!(was, s || p, "{at}");
                assert!(!(s && p), "{at}");
                assert_eq!(was && bits & 1 != 0 && table.is_none(), p, "{at}");
            }
        }
    }
    let shown = |g: Vec<Vec<Term>>| Condition { any_of: g }.to_string();
    assert_eq!("!table !composing", shown(pack_separator::shift_groups(&parse("!table").any_of)));
    assert_eq!(
        "!table=wbx !composing, !table=wbx table",
        shown(pack_separator::shift_groups(&parse("!table=wbx").any_of))
    );
    assert_eq!("!table=wbx composing !table", shown(pack_separator::separator_groups(&parse("!table=wbx").any_of)));
}

#[test]
fn separator_takes_where_shift_is_and_how_it_looks_as_written() {
    let shift = "<key id=\"shift\" role=\"shift\" kind=\"function\" width=\"fill\" rows=\"1\" split=\"after\" class=\"big\" face=\"keep\" icon=\"{shift-icon}\" a11y=\"a11y_key_shift\" send=\"caps\" when=\"!table\"/>";
    let line = line_with(&done(&with_shift(shift)), "id=\"apostrophe\"");
    for a in ["kind=\"function\"", "width=\"fill\"", "rows=\"1\"", "split=\"after\"", "class=\"big\"", "face=\"keep\""]
    {
        assert!(line.contains(a), "{a}: {line}");
    }
    assert!(!line.contains("icon="), "{line}");
    let bare = done(&with_shift(
        "<key id=\"shift\" role=\"shift\" icon=\"{shift-icon}\" a11y=\"a11y_key_shift\" send=\"caps\" when=\"!table\"/>",
    ));
    assert!(!line_with(&bare, "id=\"apostrophe\"").contains("width="));
}

#[test]
fn the_text_around_is_kept_however_written() {
    type Row = (&'static str, Box<dyn Fn()>);
    let rows: Vec<Row> = vec![
        (
            "single quotes and space about `=`, a line break in the tag",
            Box::new(|| {
                let quoted = done(&with_shift(
                    "<key id='shift' role='shift' width='1.5' send='caps'\n         when = '!table'/>",
                ));
                assert!(quoted.contains("when = '!table !composing'/>\n    <key id=\"apostrophe\""), "{quoted}");
            }),
        ),
        (
            "`>` in a value, children: after its end tag",
            Box::new(|| {
                let children = done(&with_shift(
                    "<key id=\"shift\" role=\"shift\" width=\"1.5\" label=\"a&gt;b\" send=\"caps\" when=\"!table\"><variant when=\"roots\" label=\">\"/></key>",
                ));
                assert!(
                    children.contains("<variant when=\"roots\" label=\">\"/></key>\n    <key id=\"apostrophe\""),
                    "{children}"
                );
            }),
        ),
        (
            "no space before `/>`",
            Box::new(|| {
                let tight = done(&with_shift("<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\"/>"));
                assert!(tight.contains("send=\"caps\" when=\"!composing, table\"/>"), "{tight}");
            }),
        ),
        (
            "CRLF: the break of Shift's line",
            Box::new(|| {
                let crlf = done(&v060().replace('\n', "\r\n"));
                assert!(crlf.contains("\r\n    <key id=\"apostrophe\"") && !crlf.replace("\r\n", "").contains('\n'));
            }),
        ),
        (
            "CR: the break of Shift's line",
            Box::new(|| {
                let cr = done(&v060().replace('\n', "\r"));
                assert!(cr.contains("\r    <key id=\"apostrophe\"") && !cr.contains('\n'));
            }),
        ),
        (
            "mixed: the break of Shift's line",
            Box::new(|| {
                let mixed = v060().replace(SHIFT_060, &SHIFT_060.replace('\n', "\r\n"));
                assert!(done(&mixed).contains("\n    <key id=\"apostrophe\""));
            }),
        ),
        (
            "one line: a space",
            Box::new(|| {
                let mut one = String::new();
                let mut skipping = false;
                for c in v060().chars() {
                    if c == '\n' {
                        one.push(' ');
                        skipping = true;
                    } else if skipping && c.is_whitespace() {
                        continue;
                    } else {
                        skipping = false;
                        one.push(c);
                    }
                }
                let out = done(&one);
                assert!(out.contains("when=\"!table !composing\"/> <key id=\"apostrophe\""), "{out}");
                assert!(!out.contains('\n'));
            }),
        ),
    ];
    assert_rows(rows, |r| r.0.to_string(), |r| (r.1)());
}

const ROW_HEAD: &str = "<row split=\"halves\">\n    <!-- 码表时";

fn portrait() -> String {
    let out = v060().replace(ROW_HEAD, "<row split=\"halves\" when=\"!landscape\">\n    <!-- 码表时");
    assert!(out != v060());
    out
}

#[test]
fn a_rows_condition_is_separators_too() {
    let out = done(&portrait());
    let from = out.find("when=\"!landscape\">").unwrap();
    let row = &out[from..from + out[from..].find("</row>").unwrap()];
    assert!(row.contains("id=\"shift\"") && row.contains("id=\"apostrophe\""), "{row}");
    let layout = reader::layout(&out).or_null().unwrap();
    for composing in [false, true] {
        let mut env = youmo_scene::engine::env::Env::new(2340.0, 600.0, 2.625);
        env.landscape = true;
        env.input = youmo_scene::engine::env::Input { ime: Some("pinyin".into()), composing, ..Default::default() };
        let rows = youmo_scene::engine::expand::rows(&layout, &app_fragments(), &env, None).or_null().unwrap();
        let ids: Vec<String> = rows
            .iter()
            .flat_map(|r| &r.items)
            .filter_map(
                |i| if let youmo_scene::engine::expand::Item::Key(k) = i { Some(k.key.id.clone()) } else { None },
            )
            .collect();
        assert!(!ids.iter().any(|i| i == "shift" || i == "apostrophe"), "{ids:?}");
    }
}

#[test]
fn two_shifts_get_one_each_where_they_never_show_together() {
    let with_row = |row_when: &str| {
        portrait().replace(
            "</keyboard>",
            &format!("  <row when=\"{row_when}\"><key id=\"shift2\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"!table\"/></row>\n</keyboard>"),
        )
    };
    let apostrophes = |text: &str| done(text).matches("id=\"apostrophe\"").count();
    type Row<'a> = (&'static str, Box<dyn Fn() + 'a>);
    let rows: Vec<Row> = vec![
        (
            "by their rows' when=: one in portrait, one in landscape",
            Box::new(|| assert_eq!(2, apostrophes(&with_row("landscape")))),
        ),
        (
            "by their keys' when=: each its own width",
            Box::new(|| {
                let two = with_shift(
                    "<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"!table !landscape\"/>\n    <key id=\"shift\" role=\"shift\" width=\"2\" send=\"caps\" when=\"!table landscape\"/>",
                );
                assert_eq!(2, apostrophes(&two));
                assert!(done(&two).contains("width=\"2\" label=\"分词\""));
            }),
        ),
        (
            "shown together by their rows (both in portrait unless compact): kept",
            Box::new(|| kept(&with_row("!compact"), "two Shifts")),
        ),
        (
            "shown together by their keys: kept",
            Box::new(|| {
                kept(
                    &with_shift(
                        "<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"!table\"/>\n    <key id=\"shift2\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"!table\"/>",
                    ),
                    "two Shifts",
                )
            }),
        ),
        (
            "the other only under a table, never while typed: one 分词, the other left alone",
            Box::new(|| {
                let other = with_shift(
                    "<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"!table\"/>\n    <key id=\"shift2\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"table looking-up\"/>",
                );
                assert_eq!(1, apostrophes(&other));
            }),
        ),
    ];
    assert_rows(rows, |r| r.0.to_string(), |r| (r.1)());
}

#[test]
fn a_pack_with_a_separator_or_what_shift_cannot_give_way_to_is_kept() {
    let no_shift = {
        let v = v060();
        let i = v.find("<key id=\"shift\"").unwrap();
        let end = i + v[i..].find('>').unwrap() + 1;
        format!("{}{}", &v[..i], &v[end..])
    };
    let rows: Vec<(String, &str)> = vec![
        (done(&v060()), "a key apostrophe"),
        (
            with_shift(&format!(
                "{SHIFT_060}\n    <key id=\"sep\" label=\"'\" send=\"'\" shortcut=\"separator\" when=\"!table\"/>"
            )),
            "a 分词",
        ),
        (
            with_shift(&format!("{SHIFT_060}\n    <key id=\"sep\" label=\"'\" send=\"'\" when=\"composing\"/>")),
            "a ' key while typing",
        ),
        (
            with_shift(&format!(
                "{SHIFT_060}\n    <key id=\"sep\" label=\"'\" send=\"'\" when=\"!composing\"><variant when=\"composing\" shortcut=\"fn/separator\"/></key>"
            )),
            "a 分词",
        ),
        (with_shift("<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"table\"/>"), "never shows"),
        (
            with_shift("<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"!table !composing\"/>"),
            "never shows",
        ),
        (
            with_shift("<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"composing !table\"/>"),
            "only while pinyin",
        ),
        (no_shift, "no Shift"),
        ("<keyboard".into(), "does not read"),
        (v060().replace("family=\"letters\"", "family=\"nine\""), "not drawn"),
        (
            v060().replace(
                "</keyboard>",
                &format!("<!--{}-->\n</keyboard>", "x".repeat(youmo_scene::layout::pack_layouts::MAX_BYTES)),
            ),
            "bytes",
        ),
    ];
    assert_rows(rows, |(_, why)| why.to_string(), |(text, why)| kept(text, why));
    done(&with_shift(&format!(
        "{SHIFT_060}\n    <key id=\"quote\" label=\"'\" send=\"'\" width=\"0\" when=\"field=never\"/>"
    )));
}

#[test]
fn a_separator_in_the_packs_own_fragment_counts_and_a_shift_there_is_kept() {
    let including = v060().replace("</keyboard>", "  <include src=\"grouped-bottom\"/>\n</keyboard>");
    let bottom = test_data("grouped-bottom.xml");
    let sep =
        bottom.replace("</row>", "<key id=\"sep\" send=\"'\" shortcut=\"separator\" when=\"field=never\"/></row>");
    assert!(sep != bottom);
    kept_with(&including, "a 分词", &[("grouped-bottom", &sep)]);
    let shift =
        bottom.replace("</row>", "<key id=\"shift2\" role=\"shift\" send=\"caps\" when=\"field=never\"/></row>");
    kept_with(&including, "a Shift in a fragment", &[("grouped-bottom", &shift)]);
}

#[test]
fn a_shift_and_its_row_of_too_many_alternatives_are_kept() {
    let alternatives = |n: usize, under: &str, name: &str| {
        ["landscape".to_string(), "!landscape".into()]
            .into_iter()
            .chain((1..=n - 2).map(|i| format!("ime={name}{i}")))
            .map(|a| format!("{under} {a}").trim().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    };
    let of = |n: usize| {
        let t =
            with_shift(&SHIFT_060.replace("when=\"!table\"", &format!("when=\"{}\"", alternatives(n, "!table", "b"))))
                .replace(
                    ROW_HEAD,
                    &format!("<row split=\"halves\" when=\"{}\">\n    <!-- 码表时", alternatives(n, "", "a")),
                );
        assert!(t.contains("ime=a1"));
        t
    };
    kept(&of(17), "alternatives");
    assert!(!matches!(rewrite(&of(16), &[]), Rewrite::Kept(why) if why.contains("alternatives")));
}

#[test]
fn a_key_named_shift_by_send_alone_is_one() {
    let out = done(&with_shift("<key id=\"up\" kind=\"function\" width=\"1.5\" send=\"caps:lock\" when=\"!table\"/>"));
    assert!(out.contains("send=\"caps:lock\" when=\"!table !composing\"/>"), "{out}");
}

#[test]
fn the_check_after_finds_what_would_be_drawn_otherwise() {
    let original = reader::layout(&v060()).or_null().unwrap();
    let shifts: Vec<Key> = original
        .parts
        .iter()
        .filter_map(|p| if let Part::Row(r) = p { Some(r) } else { None })
        .flat_map(|r| &r.cells)
        .filter_map(|c| if let Cell::Key(k) = c { Some(k.clone()) } else { None })
        .filter(|k| k.id == "shift")
        .collect();
    let bottom = test_data("grouped-bottom.xml");
    let app_text = move |id: &str| (id == "grouped-bottom").then(|| bottom.clone());
    let check = |text: &str| {
        pack_separator::checked(text, &original, &Vec::new(), &|_| None, &app_text, &app(), &app_fragments(), &shifts)
    };
    let good = done(&v060());
    assert!(matches!(check(&good), Rewrite::Done(_)));
    let wider = good.replace("width=\"1.5\" label=\"分词\"", "width=\"2\" label=\"分词\"");
    let both = good.replace("when=\"!table !composing\"", "when=\"!table\"");
    let always = good.replace("when=\"composing !table\"", "when=\"!table\"");
    for bad in [wider, both, always] {
        assert!(bad != good);
        assert!(matches!(check(&bad), Rewrite::Kept(_)), "{bad}");
    }
}
