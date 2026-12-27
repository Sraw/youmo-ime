//! Kotlin PackSeparatorTest: a pack's qwerty.xml of before 0.6.1 given the app's 分词 in Shift's place while pinyin is
//! typed, two places of its text changed, the rest as it was.
use youmo_scene::built_in;
use youmo_scene::engine::env::{Env, Input};
use youmo_scene::engine::expand::{self, Item};
use youmo_scene::layout::key_data::{self, Mode};
use youmo_scene::layout::model::*;
use youmo_scene::layout::pack_layouts::{self, MAX_BYTES};
use youmo_scene::layout::pack_separator::{self, Rewrite, Texts};
use youmo_scene::layout::reader;

const V060: &str = include_str!("../../../keyboard-scene/src/commonTest/data/qwerty-060.xml");
const SHIFT060: &str = "<key id=\"shift\" role=\"shift\" kind=\"function\" width=\"1.5\" icon=\"{shift-icon}\" a11y=\"a11y_key_shift\" shortcut=\"shift\"\n         send=\"caps\" double-tap=\"caps:lock\" when=\"!table\"/>";

fn bottom() -> &'static str {
    built_in::layout("grouped-bottom").unwrap()
}

fn rewrite(text: &str, own: Option<&str>) -> Rewrite {
    let own = |id: &str| own.filter(|_| id == "grouped-bottom").map(String::from);
    let app = |id: &str| (id == "grouped-bottom").then(|| bottom().into());
    pack_separator::add_separator(text, &Texts { own: &own, app: &app }, &pack_layouts::app_board("qwerty").unwrap())
}

fn done(text: &str) -> String {
    match rewrite(text, None) {
        Rewrite::Done(t) => t,
        Rewrite::Kept(why) => panic!("kept: {why}"),
    }
}

fn kept(text: &str, why: &str, own: Option<&str>) {
    match rewrite(text, own) {
        Rewrite::Kept(w) => assert!(w.contains(why), "{w}, not {why}"),
        Rewrite::Done(_) => panic!("rewritten, not {why}"),
    }
}

fn swapped(text: &str, was: &str, is: &str) -> String {
    assert!(text.contains(was), "no {was}");
    text.replace(was, is)
}

fn with_shift(shift: &str) -> String {
    swapped(V060, SHIFT060, shift)
}

fn read(text: &str) -> Layout {
    reader::layout(text).or_null().unwrap()
}

fn whens(l: &Layout) -> Vec<String> {
    let rows = l.parts.iter().filter_map(|p| if let Part::Row(r) = p { Some(r) } else { None });
    rows.flat_map(|r| &r.cells)
        .filter_map(|c| if let Cell::Key(k) = c { Some(k) } else { None })
        .map(|k| format!("{} {}", k.id, k.condition.as_ref().map(Condition::to_string).unwrap_or_default()))
        .collect()
}

#[test]
fn the_file_of_060_becomes_the_apps_own_two_places_changed() {
    let out = done(V060);
    // its keys show where the app's qwerty's of now do, but for 分词 while 五笔 is typed in whole sentences (table-extra)
    let app = built_in::layout("qwerty").unwrap();
    let app =
        swapped(app, ", table !table-lookup !composing, table !table-lookup !table-extra", ", table !table-lookup");
    let app = swapped(&app, ", composing table-extra=apostrophe", "");
    let held = key_data::of("qwerty", &read(&out), &Vec::new(), Mode::Pack, None, None);
    assert_eq!(whens(&read(&app)), whens(&held.layout));
    let separator = "<key id=\"apostrophe\" role=\"apostrophe\" kind=\"function\" width=\"1.5\" label=\"分词\" text-size=\"16\" a11y=\"a11y_key_separator\" send=\"'\" shortcut=\"separator\" when=\"composing !table\"/>";
    let shift = SHIFT060.replace("when=\"!table\"", "when=\"!table !composing\"");
    assert_eq!(out, V060.replace(SHIFT060, &format!("{shift}\n    {separator}")));
}

#[test]
fn what_shift_and_separator_are_where_shift_had_no_when() {
    let shift = "<key id=\"shift\" role=\"shift\" kind=\"function\" width=\"1.5\" icon=\"{shift-icon}\" a11y=\"a11y_key_shift\" send=\"caps\"";
    let out = done(&with_shift(&format!("{shift}/>")));
    assert!(out.contains(&format!("{shift} when=\"!composing, table\"/>\n    <key id=\"apostrophe\"")), "{out}");
    assert!(out.contains("when=\"composing !table\"/>\n    <key id=\"lookup\""));
}

#[test]
fn separator_takes_where_shift_is_and_how_it_looks_as_written() {
    let of = |attrs: &str| {
        let out = done(&with_shift(&format!(
            "<key id=\"shift\" role=\"shift\"{attrs} icon=\"{{shift-icon}}\" a11y=\"a11y_key_shift\" send=\"caps\" when=\"!table\"/>"
        )));
        out.lines().find(|l| l.contains("id=\"apostrophe\"")).unwrap().to_string()
    };
    let attrs = " kind=\"function\" width=\"fill\" rows=\"1\" split=\"after\" face=\"keep\" class=\"big\"";
    let line = of(attrs);
    assert!(line.contains(attrs) && !line.contains("icon="), "{line}");
    // none written, none taken: the row's defaults are both's
    assert!(!of("").contains("width="));
}

#[test]
fn the_text_around_is_kept_however_written() {
    let quoted = done(&with_shift("<key id='shift' role='shift' width='1.5' send='caps'\n         when = '!table'/>"));
    assert!(quoted.contains("when = '!table !composing'/>\n    <key id=\"apostrophe\""), "{quoted}");
    // `>` in a value, children: after its end tag
    let children = done(&with_shift(
        "<key id=\"shift\" role=\"shift\" width=\"1.5\" label=\"a&gt;b\" send=\"caps\" when=\"!table\"><variant when=\"roots\" label=\">\"/></key>",
    ));
    assert!(children.contains("<variant when=\"roots\" label=\">\"/></key>\n    <key id=\"apostrophe\""), "{children}");
    let tight = done(&with_shift("<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\"/>"));
    assert!(tight.contains("send=\"caps\" when=\"!composing, table\"/>"), "{tight}");
    // the break of Shift's line
    let crlf = done(&V060.replace('\n', "\r\n"));
    assert!(crlf.contains("\r\n    <key id=\"apostrophe\"") && !crlf.replace("\r\n", "").contains('\n'));
    let cr = done(&V060.replace('\n', "\r"));
    assert!(cr.contains("\r    <key id=\"apostrophe\"") && !cr.contains('\n'));
    let mixed = done(&with_shift(&SHIFT060.replace('\n', "\r\n")));
    assert!(mixed.contains("\n    <key id=\"apostrophe\"") && !mixed.contains("\r\n    <key id=\"apostrophe\""));
    let one = done(&V060.lines().map(str::trim_start).collect::<Vec<_>>().join(" "));
    assert!(one.contains("when=\"!table !composing\"/> <key id=\"apostrophe\"") && !one.contains('\n'), "{one}");
}

const ROW: &str = "<row split=\"halves\">\n    <!-- 码表时";

#[test]
fn a_rows_condition_is_separators_too() {
    let text = swapped(V060, ROW, "<row split=\"halves\" when=\"!landscape\">\n    <!-- 码表时");
    let out = done(&text);
    let from = out.find("when=\"!landscape\">").unwrap();
    let row = &out[from..from + out[from..].find("</row>").unwrap()];
    assert!(row.contains("id=\"shift\"") && row.contains("id=\"apostrophe\""), "{row}");
    // in landscape neither, typing or not
    let fragments = vec![("grouped-bottom".into(), reader::fragment(bottom()).or_null().unwrap())];
    for composing in [false, true] {
        let mut env = Env::new(2340.0, 600.0, 2.625);
        env.landscape = true;
        env.input = Input { composing, ..Input::default() };
        let rows = expand::rows(&read(&out), &fragments, &env, None).or_null().unwrap();
        let shown = |id: &str| rows.iter().flat_map(|r| &r.items).any(|i| matches!(i, Item::Key(k) if k.key.id == id));
        assert!(shown("a") && !shown("shift") && !shown("apostrophe"));
    }
}

// one 分词 each where they never show together while typed, by their rows' conditions or their own; none where both would
// be 分词 at once (and the other Shift types ')
#[test]
fn two_shifts_get_one_each_where_they_never_show_together() {
    let portrait = swapped(V060, ROW, "<row split=\"halves\" when=\"!landscape\">\n    <!-- 码表时");
    let with_row = |when: &str| {
        let row = format!(
            "  <row when=\"{when}\"><key id=\"shift2\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"!table\"/></row>\n</keyboard>"
        );
        portrait.replace("</keyboard>", &row)
    };
    let two = |a: &str, id: &str, width: &str, b: &str| {
        with_shift(&format!(
            "<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"{a}\"/>\n    <key id=\"{id}\" role=\"shift\" width=\"{width}\" send=\"caps\" when=\"{b}\"/>"
        ))
    };
    let separators = |text: &str| done(text).matches("id=\"apostrophe\"").count();
    assert_eq!(separators(&with_row("landscape")), 2, "one in portrait, one in landscape");
    let own_width = two("!table !landscape", "shift", "2", "!table landscape");
    assert_eq!(separators(&own_width), 2);
    assert!(done(&own_width).contains("width=\"2\" label=\"分词\""));
    kept(&with_row("!compact"), "two Shifts", None);
    kept(&two("!table", "shift2", "1.5", "!table"), "two Shifts", None);
    assert_eq!(separators(&two("!table", "shift2", "1.5", "table looking-up")), 1, "the other never while typed");
}

#[test]
fn a_pack_with_a_separator_or_what_shift_cannot_give_way_to_is_kept() {
    let beside = |key: &str| with_shift(&format!("{SHIFT060}\n    {key}"));
    let when =
        |w: &str| with_shift(&format!("<key id=\"shift\" role=\"shift\" width=\"1.5\" send=\"caps\" when=\"{w}\"/>"));
    let long = format!("<!--{}-->\n</keyboard>", "x".repeat(MAX_BYTES));
    let rows = [
        (done(V060), "a key apostrophe"),
        (beside("<key id=\"sep\" label=\"'\" send=\"'\" shortcut=\"separator\" when=\"!table\"/>"), "a 分词"),
        (beside("<key id=\"sep\" label=\"'\" send=\"'\" when=\"composing\"/>"), "a ' key while typing"),
        (
            beside(
                "<key id=\"sep\" label=\"'\" send=\"'\" when=\"!composing\"><variant when=\"composing\" shortcut=\"fn/separator\"/></key>",
            ),
            "a 分词",
        ),
        (when("table"), "never shows"),
        (when("!table !composing"), "never shows"),
        (when("composing !table"), "only while pinyin"),
        (with_shift(""), "no Shift"),
        ("<keyboard".into(), "does not read"),
        (swapped(V060, "family=\"letters\"", "family=\"nine\""), "not drawn"),
        (V060.replace("</keyboard>", &long), "bytes"),
    ];
    for (text, why) in rows {
        kept(&text, why, None);
    }
    // a ' key of its own, not while typing: given 分词 all the same
    done(&beside("<key id=\"quote\" label=\"'\" send=\"'\" width=\"0\" when=\"field=never\"/>"));
}

// a 分词 there counts, and a Shift there is not in this file: left as it is, not one 分词 beside it
#[test]
fn the_packs_own_fragment_counts() {
    let including = V060.replace("</keyboard>", "  <include src=\"grouped-bottom\"/>\n</keyboard>");
    let own = |key: &str| bottom().replace("</row>", &format!("{key}</row>"));
    let separator = own("<key id=\"sep\" send=\"'\" shortcut=\"separator\" when=\"field=never\"/>");
    kept(&including, "a 分词", Some(&separator));
    let shift = own("<key id=\"shift2\" role=\"shift\" send=\"caps\" when=\"field=never\"/>");
    kept(&including, "a Shift in a fragment", Some(&shift));
    kept(&including, "a fragment it includes", Some("<rows"));
}

#[test]
fn a_shift_and_its_row_of_too_many_alternatives_are_kept() {
    let of = |n: usize| {
        let alternatives = |under: &str, name: &str| {
            let ime = (1..n - 1).map(|i| format!("ime={name}{i}"));
            let all = ["landscape".into(), "!landscape".into()].into_iter().chain(ime);
            all.map(|a: String| format!("{under}{a}")).collect::<Vec<_>>().join(", ")
        };
        let shift = SHIFT060.replace("when=\"!table\"", &format!("when=\"{}\"", alternatives("!table ", "b")));
        let row = format!("<row split=\"halves\" when=\"{}\">\n    <!-- 码表时", alternatives("", "a"));
        swapped(&with_shift(&shift), ROW, &row)
    };
    kept(&of(17), "alternatives", None);
    assert!(!matches!(rewrite(&of(16), None), Rewrite::Kept(why) if why.contains("alternatives")));
}

#[test]
fn a_key_named_shift_by_send_alone_is_one() {
    let out = done(&with_shift("<key id=\"up\" kind=\"function\" width=\"1.5\" send=\"caps:lock\" when=\"!table\"/>"));
    assert!(out.contains("send=\"caps:lock\" when=\"!table !composing\"/>"), "{out}");
}
