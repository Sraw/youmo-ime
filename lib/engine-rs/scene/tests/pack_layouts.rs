//! Kotlin PackLayoutsTest and PackConvertTest: a pack's boards drawn only where the app would draw them, and made the
//! user's own alike everywhere (the example pack's file byte for byte).
use std::path::PathBuf;
use youmo_scene::keys::{Form, KeyId, KeyboardVariant, default_marks, key_defaults};
use youmo_scene::kt::{OMap, oget};
use youmo_scene::layout::check::{self, Finding, Sources};
use youmo_scene::layout::key_data::{self, Mode};
use youmo_scene::layout::model::*;
use youmo_scene::layout::pack_layouts::{self, Converted};
use youmo_scene::layout::reader;
use youmo_scene::theme::blank_keys::Board;
use youmo_scene::theme::model::Meta;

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

fn sources() -> Sources {
    Sources::new(
        BOARDS.iter().map(|b| (b.to_string(), test_data(&format!("{b}.xml")))).collect(),
        vec![("grouped-bottom".into(), test_data("grouped-bottom.xml"))],
    )
}

fn layout(text: &str) -> Layout {
    reader::layout(text).or_null().expect("reads")
}

fn fragments() -> OMap<String, Fragment> {
    vec![("grouped-bottom".into(), reader::fragment(&test_data("grouped-bottom.xml")).or_null().unwrap())]
}

fn keys_of(l: &Layout) -> Vec<Key> {
    l.parts
        .iter()
        .filter_map(|p| match p {
            Part::Row(r) => Some(r),
            _ => None,
        })
        .flat_map(|r| &r.cells)
        .filter_map(|c| match c {
            Cell::Key(k) => Some(k.clone()),
            _ => None,
        })
        .collect()
}

fn key<'a>(keys: &'a [Key], id: &str) -> &'a Key {
    keys.iter().find(|k| k.id == id).unwrap()
}

/// The first self-closing tag holding [mark] dropped.
fn drop_tag(text: &str, tag: &str, mark: &str) -> String {
    let at = text.find(mark).unwrap();
    let start = text[..at].rfind(&format!("<{tag} ")).unwrap();
    let end = at + text[at..].find("/>").unwrap() + 2;
    format!("{}{}", &text[..start], &text[end..])
}

/// Kotlin's `<key id="id"[^>]*>[\s\S]*?</key>`, the first, dropped.
fn drop_key_with_body(text: &str, id: &str) -> String {
    let i = text.find(&format!("<key id=\"{id}\"")).unwrap();
    let end = i + text[i..].find("</key>").unwrap() + 6;
    format!("{}{}", &text[..i], &text[end..])
}

fn k17() -> String {
    test_data("mint-k17/layouts/k18.xml")
}

fn meta() -> Meta {
    Meta {
        author: Some("小明".into()),
        version: Some("1.0".into()),
        license: Some("CC-BY-4.0".into()),
        min_app: None,
        preview: None,
    }
}

fn convert_with(text: &str, id: &str, theme: &str, fragments: &[(&str, &str)], m: Option<&Meta>) -> Converted {
    let packs: OMap<String, String> = fragments.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
    pack_layouts::convert(theme, m, id, text, &packs, &sources(), "0.6.1", None)
}

fn convert(text: &str) -> Converted {
    convert_with(text, "k18", "薄荷", &[], Some(&meta()))
}

struct Done {
    id: String,
    name: String,
    text: String,
    renames: OMap<String, String>,
    problems: Vec<Finding>,
    own: String,
    commits: Vec<String>,
    refused_by_060: bool,
}

fn done(c: Converted) -> Done {
    match c {
        Converted::Done { id, name, text, renames, problems, own, commits, refused_by_060 } => {
            Done { id, name, text, renames, problems, own, commits, refused_by_060 }
        }
        Converted::Not(why) => panic!("not made: {why}"),
    }
}

fn not(c: Converted) -> String {
    match c {
        Converted::Not(why) => why,
        Converted::Done { .. } => panic!("made"),
    }
}

fn renames(pairs: &[(&str, &str)]) -> OMap<String, String> {
    pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

fn args_of(f: &[Finding], key: &str) -> Vec<Vec<String>> {
    f.iter().filter(|w| w.key == key).map(|w| w.args.clone()).collect()
}

// PackLayoutsTest

fn including(src: &str) -> String {
    test_data("qwerty.xml").replace("</keyboard>", &format!("  <include src=\"{src}\"/>\n</keyboard>"))
}

#[test]
fn a_packs_board_is_drawn_only_where_the_app_would_draw_it() {
    let q = test_data("qwerty.xml");
    let bottom = test_data("grouped-bottom.xml");
    let app = Board::new(layout(&q));
    let app_text = |id: &str| (id == "grouped-bottom").then(|| bottom.clone());
    let no_backspace = {
        let i = q.find("<key id=\"backspace\"").unwrap();
        let end = i + q[i..].find('>').unwrap() + 1;
        format!("{}{}", &q[..i], &q[end..])
    };
    let mine = bottom.replace("id=\"grouped-bottom\"", "id=\"mine\"");
    type Files<'a> = Vec<(&'a str, String)>;
    let rows: Vec<(Files, bool, &str)> = vec![
        (vec![], false, "no file of the board's id"),
        (vec![("qwerty", "<keyboard".into())], false, "a file that does not read"),
        (vec![("qwerty", q.clone())], true, "a file that reads and keeps what the app's must have"),
        (vec![("qwerty", including("grouped-bottom"))], true, "an include the pack has not, read from the app's"),
        (vec![("qwerty", including("mine")), ("mine", mine)], true, "an include of the pack's own"),
        (vec![("qwerty", including("nowhere"))], false, "an include neither has"),
        (vec![("qwerty", including("mine")), ("mine", "<fragment".into())], false, "an include that does not read"),
        (vec![("qwerty", q.replace("family=\"letters\"", "family=\"nine\""))], false, "another family"),
        (vec![("qwerty", no_backspace)], false, "a board without Backspace"),
    ];
    for (own, packs, why) in rows {
        let own: OMap<String, String> = own.into_iter().map(|(a, b)| (a.to_string(), b)).collect();
        let board = oget(&own, "qwerty").and_then(|t| pack_layouts::pack_board(&app, t, &own, &app_text));
        assert_eq!(packs, board.is_some(), "{why}");
        assert_eq!(1, pack_layouts::drawn(std::slice::from_ref(&app), &own, app_text).len());
    }
}

// Android's judge asks a pack's emoticon.xml for its file's name, whatever the app's own file says
#[test]
fn a_packs_emoticons_are_of_their_own_id() {
    let app = youmo_scene::built_in::layout("emoticon").unwrap();
    assert!(app.contains("id=\"emoji\""));
    let taken = |text: String| pack_layouts::own_board("emoticon", &vec![("emoticon".into(), text)]).is_some();
    assert!(taken(app.replacen("id=\"emoji\"", "id=\"emoticon\"", 1)));
    assert!(!taken(app.into()));
}

// what a board may cost: far over any of the app's, and one over it is the app's
#[test]
fn a_board_that_would_cost_too_much_is_not_the_packs() {
    let text = |id: &str| youmo_scene::built_in::layout(id).unwrap().to_string();
    let most = youmo_scene::built_in::LAYOUTS
        .iter()
        .filter(|(id, _)| pack_layouts::replaces(id) && !pack_layouts::FRAGMENTS.contains(id))
        .map(|(id, t)| {
            let b = pack_layouts::app_board(id).unwrap();
            let (cells, size) = pack_layouts::cost(&b.layout, &b.fragments).expect(id);
            [t.len() * 7, cells * 7, size * 7]
        })
        .reduce(|a, b| [a[0].max(b[0]), a[1].max(b[1]), a[2].max(b[2])])
        .unwrap();
    assert!(most[0] < pack_layouts::MAX_BOARD_BYTES && most[1] < pack_layouts::MAX_BOARD_CELLS, "{most:?}");
    assert!(most[2] < pack_layouts::MAX_BOARD_SIZE, "{most:?}");

    let taken = |emoji: String, bottom: String| {
        let own = vec![("emoji".to_string(), emoji), ("grouped-bottom".to_string(), bottom)];
        pack_layouts::own_board("emoji", &own).is_some()
    };
    let more = |with: &str| text("emoji").replace("</keyboard>", &format!("{with}</keyboard>"));
    let asks = |n: usize| (0..n).map(|i| format!("ime=a{i}")).collect::<Vec<_>>().join(", ");
    let bottom = |n: usize| text("grouped-bottom").replacen("<row", &format!("<row when=\"{}\"", asks(n)), 1);
    let included = |n: usize| more(&format!("<include src=\"grouped-bottom\" when=\"{}\"/>", asks(n)));
    assert!(taken(included(20), bottom(20)));
    assert!(!taken(included(1500), bottom(1500)), "every alternative of the include with every one of the row");
    let gaps = |n: usize| more(&format!("<row>{}</row>", "<gap width=\"0\"/>".repeat(n)));
    assert!(taken(gaps(400), text("grouped-bottom")));
    assert!(!taken(gaps(600), text("grouped-bottom")), "too many keys");
    let row = "<row when=\"landscape\"><gap width=\"1\"/></row>".repeat(100);
    let label = |n: usize| more(&row).replacen("<row", &format!("<defaults label=\"{}\"/><row", "a".repeat(n)), 1);
    assert!(taken(label(100), text("grouped-bottom")));
    assert!(!taken(label(40_000), text("grouped-bottom")), "a long text on every key");
    // reading takes 40 times the text, so what has too many of anything is not read
    let marks = |n: usize| more(&"<!---->".repeat(n));
    assert!(taken(marks(1500), text("grouped-bottom")));
    assert!(!taken(marks(2000), text("grouped-bottom")));
    let long = |n: usize| more(&format!("<!--{}-->", "a".repeat(n)));
    assert!(taken(long(60_000), text("grouped-bottom")));
    assert!(!taken(long(pack_layouts::MAX_BOARD_BYTES), text("grouped-bottom")));
}

#[test]
fn a_packs_luan17_is_judged_by_the_apps_seventeen_letters() {
    let app = layout(&test_data("luan17.xml"));
    let f = fragments();
    assert_eq!(None, pack_layouts::judge("luan17", &app, &f, Some(&app), &f, true));
    let qwerty = layout(&test_data("qwerty.xml"));
    let no_q = layout(&test_data("qwerty.xml").replace("<key id=\"q\"", "<key id=\"myq\""));
    assert_eq!(
        Some("it has no key [q]".to_string()),
        pack_layouts::judge("qwerty", &no_q, &f, Some(&qwerty), &f, true)
    );
}

#[test]
fn an_old_packs_luan17_is_read_with_its_keys_own_names() {
    let app = layout(&test_data("luan17.xml"));
    let f = fragments();
    let files =
        vec![("luan17".to_string(), test_data("luan17-full-names.xml")), ("qwerty".into(), test_data("qwerty.xml"))];
    let read = pack_layouts::readable(&files, |_| true);
    let l = layout(oget(&read, "luan17").unwrap());
    assert_eq!(None, pack_layouts::judge("luan17", &l, &f, Some(&app), &f, true));
    let made = key_data::of("luan17", &l, &f, Mode::Pack, None, None).layout;
    let d = keys_of(&made).into_iter().find(|k| k.id == "d").unwrap();
    let items: Vec<String> = d.popup.unwrap().items.into_iter().map(|(t, _)| t).collect();
    assert_eq!(vec!["+", "D", "ð", "U"], items);
    assert_eq!(&test_data("qwerty.xml"), oget(&read, "qwerty").unwrap());
}

#[test]
fn only_the_files_the_app_reads_are_the_packs() {
    let has = |id: &str| id == "qwerty" || id == "grouped-bottom";
    let files =
        renames(&[("qwerty", "\u{FEFF}<keyboard/>"), ("grouped-bottom", "<fragment/>"), ("my-bottom", "<fragment/>")]);
    assert_eq!(
        renames(&[("qwerty", "<keyboard/>"), ("grouped-bottom", "<fragment/>")]),
        pack_layouts::readable(&files, has)
    );
    let big = "x".repeat(pack_layouts::MAX_BYTES + 1);
    assert!(pack_layouts::readable(&vec![("qwerty".into(), big)], has).is_empty());
    let wide = "字".repeat(pack_layouts::MAX_BYTES / 3 + 1);
    assert!(pack_layouts::readable(&vec![("qwerty".into(), wide)], has).is_empty());
}

// PackConvertTest

#[test]
fn the_hash_is_fnv1a_of_the_utf8() {
    assert_eq!("811c9dc5", pack_layouts::hash(""));
    assert_eq!("e40c292c", pack_layouts::hash("a"));
    assert_eq!("1e9de8c1", pack_layouts::hash("é"));
    assert_eq!("698bc6f4", pack_layouts::hash("薄荷 17 键"));
}

#[test]
fn an_include_and_its_rows_of_too_many_alternatives_are_not_taken() {
    let alternatives = |n: usize, name: &str| {
        ["landscape".to_string(), "!landscape".into()]
            .into_iter()
            .chain((1..=n - 2).map(|i| format!("ime={name}{i}")))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let of = |n: usize| {
        let bottom =
            test_data("grouped-bottom.xml").replacen("<row", &format!("<row when=\"{}\"", alternatives(n, "a")), 1);
        let text = k17().replace(
            "<include src=\"grouped-bottom\"/>",
            &format!("<include src=\"grouped-bottom\" when=\"{}\"/>", alternatives(n, "b")),
        );
        assert!(text != k17() && bottom.contains("ime=a1"));
        convert_with(&text, "k18", "薄荷", &[("grouped-bottom", &bottom)], Some(&meta()))
    };
    assert!(not(of(17)).contains("alternatives"));
    assert!(!matches!(of(16), Converted::Not(why) if why.contains("alternatives")));
}

#[test]
fn the_example_pack_makes_the_same_file_everywhere() {
    let c = done(convert_with(&k17(), "k18", "薄荷 17 键", &[], Some(&meta())));
    assert_eq!(format!("t{}-k18", pack_layouts::hash("薄荷 17 键")), c.id);
    assert_eq!("薄荷 17 键 · 17 键", c.name);
    assert_eq!(renames(&[("g18/h", &format!("{}/hjk", c.id))]), c.renames);
    assert_eq!(test_data("convert/k17-motion.layout"), c.text);
    let read = layout(&c.text);
    assert_eq!(Some("k18".to_string()), read.based_on);
    assert_eq!(
        Some(LayoutMeta {
            author: Some("小明".into()),
            version: None,
            license: Some("CC-BY-4.0".into()),
            min_app: None,
            description: None
        }),
        read.meta
    );
    assert!(check::loaded(&read, &sources(), "0.6.1").is_empty());
}

#[test]
fn the_packs_own_bottom_row_is_written_in() {
    let bottom = test_data("grouped-bottom.xml").replace("<fragment", "<!-- mine -->\n<fragment");
    let at = bottom.find("label=\"").unwrap();
    let end = at + 7 + bottom[at + 7..].find('"').unwrap() + 1;
    let bottom = format!("{}label=\"PK\"{}", &bottom[..at], &bottom[end..]);
    let with = done(convert_with(&k17(), "k18", "薄荷", &[("grouped-bottom", &bottom)], Some(&meta())));
    assert!(!with.text.contains("<include"));
    assert!(with.text.contains("label=\"PK\""));
    let ids: Vec<String> = keys_of(&layout(&with.text)).into_iter().map(|k| k.id).collect();
    let frag = reader::fragment(&bottom).or_null().unwrap();
    for r in &frag.rows {
        for c in &r.cells {
            if let Cell::Key(k) = c {
                assert!(ids.contains(&k.id), "{}", k.id);
            }
        }
    }
    assert!(done(convert(&k17())).text.contains("<include src=\"grouped-bottom\"/>"));
    let other = done(convert_with(&k17(), "k18", "薄荷", &[("mine", &bottom)], Some(&meta())));
    assert!(other.text.contains("<include src=\"grouped-bottom\"/>"));
}

#[test]
fn an_includes_when_and_the_fragments_defaults_go_on_its_rows() {
    let bottom = "<fragment xmlns=\"https://youmo-ime/layout/1\" id=\"grouped-bottom\"><defaults text-size=\"11\"/><row when=\"landscape\"><key id=\"x1\" label=\"1\"/></row><row><key id=\"x2\" label=\"2\"/></row></fragment>";
    let term = |n: &str| Term { name: n.into(), values: None, negated: false };
    let inc = Part::Include(Include {
        src: "grouped-bottom".into(),
        condition: Some(Condition { any_of: vec![vec![term("compact")], vec![term("split")]] }),
        line: 1,
    });
    let own = vec![("grouped-bottom".to_string(), reader::fragment(bottom).or_null().unwrap())];
    let rows: Vec<Row> = pack_layouts::convert_rows(&[inc], &own)
        .into_iter()
        .filter_map(|p| match p {
            Part::Row(r) => Some(r),
            _ => None,
        })
        .collect();
    let shown: Vec<String> = rows.iter().map(|r| r.condition.as_ref().unwrap().to_string()).collect();
    assert_eq!(vec!["compact landscape, split landscape", "compact, split"], shown);
    assert!(rows.iter().all(|r| r.defaults.text_size == Some(11.0)));
}

#[test]
fn names_the_rule_refuses_are_renamed_once_each() {
    let text = k17()
        .replace("shortcut=\"g18/q\"", "shortcut=\"mine\"")
        .replace("shortcut=\"g18/we\"", "shortcut=\"mine\"")
        .replace("shortcut=\"g18/rt\"", "shortcut=\"g18/nope\"");
    let c = done(convert(&text));
    let id = &c.id;
    assert_eq!(
        renames(&[
            ("fn/mine", &format!("{id}/r1c1")),
            ("g18/nope", &format!("{id}/r1c3")),
            ("g18/h", &format!("{id}/hjk"))
        ]),
        sorted_like(&c.renames, &["fn/mine", "g18/nope", "g18/h"])
    );
    let made = layout(&c.text);
    assert_eq!(Some(format!("{id}/r1c1")), key(&keys_of(&made), "r1c2").attrs.shortcut);
    assert!(check::loaded(&made, &sources(), "0.6.1").is_empty());
}

/// Kotlin compares maps: [m] in [order], each once.
fn sorted_like(m: &OMap<String, String>, order: &[&str]) -> OMap<String, String> {
    assert_eq!(order.len(), m.len(), "{m:?}");
    order.iter().map(|k| (k.to_string(), oget(m, *k).cloned().unwrap_or_default())).collect()
}

#[test]
fn a_variants_name_is_renamed_apart_from_its_keys() {
    let k = k17();
    let i = k.find("<key id=\"r1c1\"").unwrap();
    let end = i + k[i..].find("/>").unwrap();
    let tag = k[i..end].replace("shortcut=\"g18/q\"", "shortcut=\"a\"");
    let text = format!("{}{tag}><variant when=\"landscape\" shortcut=\"b\"/></key>{}", &k[..i], &k[end + 2..]);
    let c = done(convert(&text));
    let id = &c.id;
    assert_eq!(
        renames(&[("fn/a", &format!("{id}/r1c1")), ("fn/b", &format!("{id}/r1c1-2")), ("g18/h", &format!("{id}/hjk"))]),
        sorted_like(&c.renames, &["fn/a", "fn/b", "g18/h"])
    );
}

#[test]
fn a_name_a_defaults_gives_is_renamed_as_a_keys() {
    let text = k17().replace("<defaults kind=\"letter\"", "<defaults shortcut=\"mine\" kind=\"letter\"").replacen(
        "<row>",
        "<row id=\"top\"><defaults shortcut=\"g18/nope\"/>",
        1,
    );
    let gb = test_data("grouped-bottom.xml");
    let rest = gb.split_once("<row").map_or("", |(_, r)| r);
    let bottom = format!(
        "<fragment xmlns=\"https://youmo-ime/layout/1\" id=\"grouped-bottom\"><defaults shortcut=\"theirs\"/><row{rest}"
    );
    let c = done(convert_with(&text, "k18", "薄荷", &[("grouped-bottom", &bottom)], Some(&meta())));
    let id = &c.id;
    assert_eq!(Some(&format!("{id}/keys")), oget(&c.renames, "fn/mine"));
    assert_eq!(Some(&format!("{id}/top")), oget(&c.renames, "g18/nope"));
    assert!(oget(&c.renames, "fn/theirs").unwrap().starts_with(&format!("{id}/row")), "{:?}", c.renames);
    let made = layout(&c.text);
    assert_eq!(Some(format!("{id}/keys")), made.defaults.shortcut);
    let first = made.parts.iter().find_map(|p| match p {
        Part::Row(r) => Some(r),
        _ => None,
    });
    assert_eq!(Some(format!("{id}/top")), first.unwrap().defaults.shortcut);
    assert!(check::loaded(&made, &sources(), "0.6.1").is_empty());
}

#[test]
fn the_id_it_is_given_is_the_one_made_and_its_keys_named_under() {
    let text = k17().replace("shortcut=\"g18/q\"", "shortcut=\"mine\"");
    let c = done(pack_layouts::convert(
        "薄荷",
        Some(&meta()),
        "k18",
        &text,
        &Vec::new(),
        &sources(),
        "0.6.1",
        Some("t1-k18-2"),
    ));
    assert_eq!("t1-k18-2", c.id);
    assert_eq!(
        renames(&[("fn/mine", "t1-k18-2/r1c1"), ("g18/h", "t1-k18-2/hjk")]),
        sorted_like(&c.renames, &["fn/mine", "g18/h"])
    );
    assert_eq!(format!("t{}-k18", pack_layouts::hash("薄荷")), pack_layouts::id_of("薄荷", "k18"));
}

#[test]
fn a_key_of_the_apps_name_with_letters_of_its_own_is_a_key_of_its_own() {
    let c = done(convert(&k17()));
    let read = layout(&c.text);
    let keys = keys_of(&read);
    assert_eq!(Some(format!("{}/hjk", c.id)), key(&keys, "r2c4").attrs.shortcut);
    assert_eq!(Some("g18/sd".to_string()), key(&keys, "r2c2").attrs.shortcut);
    assert_eq!(Some("g18/l".to_string()), key(&keys, "r2c6").attrs.shortcut);
    assert!(c.problems.iter().all(|p| !p.key.starts_with("held")), "{:?}", c.problems);
    let s = sources();
    let board = |id: &str| s.layout(id).map(|l| (l.clone(), check::base_fragments(l, &s)));
    let nodes = default_marks::own_nodes(&read, &fragments(), read.based_on.as_deref(), &board);
    let hjk_name = format!("{}/hjk", c.id);
    let facts = &nodes.iter().find(|(n, _)| *n == hjk_name).unwrap().1;
    let hjk =
        key_defaults::of(Some(&KeyId(hjk_name.clone())), &KeyboardVariant::new(Form::Grouped18), facts, false).unwrap();
    assert!(["h", "j", "k"].iter().all(|l| hjk.items().iter().any(|i| i.text == *l)), "{:?}", hjk.items());
    let same = done(convert(&k17().replace("letters=\"hjk\"", "letters=\"h\"")));
    assert!(same.text.contains("shortcut=\"g18/h\""));
    assert!(same.renames.is_empty());
    let semi =
        done(convert(&k17().replace("letters=\"hjk\"", "letters=\"hjkl\"").replace("letters=\"l;\"", "letters=\";\"")));
    let id = &semi.id;
    assert_eq!(
        renames(&[("g18/h", &format!("{id}/hjkl")), ("g18/l", &format!("{id}/keys"))]),
        sorted_like(&semi.renames, &["g18/h", "g18/l"])
    );
}

#[test]
fn one_for_a_newer_app_is_not_made() {
    not(convert(&k17().replace("<defaults kind", "<meta min-app=\"9.0.0\"/>\n<defaults kind")));
    done(convert(&k17().replace("<defaults kind", "<meta min-app=\"0.6.0\"/>\n<defaults kind")));
}

#[test]
fn its_new_commits_are_counted() {
    assert!(done(convert(&k17())).commits.is_empty());
    let own = done(convert(
        &k17().replace("swipe-up=\"keypad:1\"\nshortcut=\"g18/q\"", "swipe-up=\"commit:hello\"\nshortcut=\"fn/mine\""),
    ));
    assert!(own.commits.is_empty());
    let held = done(convert(&k17().replace("swipe-up=\"keypad:1\"", "swipe-up=\"commit:hello\"")));
    assert!(held.commits.is_empty());
    assert!(held.problems.iter().any(|p| p.key == "gestures"), "{:?}", held.problems);
}

#[test]
fn a_number_board_without_pads_is_made_for_the_full_pad() {
    let number = test_data("number.xml");
    let as_number = |t: &str| done(convert_with(t, "number", "薄荷", &[], Some(&meta())));
    let all = layout(&as_number(&number).text);
    assert_eq!(Some(reader::PADS.iter().map(|p| p.to_string()).collect::<Vec<_>>()), all.pads);
    let no_backspace = drop_tag(&number, "key", "id=\"backspace\"");
    assert!(no_backspace != number);
    let full = as_number(&no_backspace);
    assert_eq!(Some(vec!["full".to_string()]), layout(&full.text).pads);
    assert_eq!(vec![vec!["backspace"]], args_of(&full.problems, "lacks"));
    let written = as_number(&no_backspace.replacen("family=\"number\"", "family=\"number\" pads=\"full phone\"", 1));
    assert_eq!(Some(vec!["full".to_string()]), layout(&written.text).pads);
    assert_eq!(vec![vec!["backspace"]], args_of(&written.problems, "lacks"));
}

#[test]
fn a_packs_number_board_keeps_its_marks_or_its_scroll_column() {
    let as_number = |t: &str| done(convert_with(t, "number", "薄荷", &[], Some(&meta())));
    let old = as_number(&test_data("layout-check/number-062.xml"));
    let told: Vec<&Finding> =
        old.problems.iter().filter(|p| p.key == "unnamed" || p.key == "commits" || p.key == "pad-lacks").collect();
    assert!(told.is_empty(), "{told:?}");
    let ids: Vec<String> = keys_of(&layout(&old.text)).into_iter().map(|k| k.id).collect();
    assert!(["+", "-", "*", "/", "#", ":"].iter().all(|i| ids.contains(&i.to_string())), "{ids:?}");
    let column = test_data("number.xml")
        .replace("kind=\"scroll\" list=\"number\"", "kind=\"scroll\" list=\"url\" direction=\"horizontal\" show=\"3\"");
    let made = layout(&as_number(&column).text);
    let slots: Vec<Slot> = made
        .parts
        .iter()
        .filter_map(|p| match p {
            Part::Row(r) => Some(r),
            _ => None,
        })
        .flat_map(|r| &r.cells)
        .filter_map(|c| match c {
            Cell::Slot(s) => Some(s.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(1, slots.len());
    assert_eq!((Some("url"), "horizontal", 3), (slots[0].list.as_deref(), slots[0].direction.xml(), slots[0].show));
}

#[test]
fn only_the_boards_listed_and_those_taken_in_060_are_made_ones() {
    not(convert_with(&test_data("zhuyin.xml"), "zhuyin", "薄荷", &[], Some(&meta())));
    not(convert("<keyboard"));
    not(convert_with(&k17(), "k14", "薄荷", &[], Some(&meta())));
    let c = done(convert(&drop_tag(&k17(), "key", "id=\"backspace\"")));
    assert_eq!(vec![vec!["backspace"]], args_of(&c.problems, "lacks"));
    for id in key_data::LISTED {
        done(convert_with(&test_data(&format!("{id}.xml")), id, "薄荷", &[], Some(&meta())));
    }
}

#[test]
fn one_the_060_check_takes_is_made_one_without_the_strict_checks_words() {
    let text = k17().replace("label=\"{group:q}\"", &format!("label=\"{}\"", "q".repeat(check::MAX_LABEL + 1)));
    let c = done(convert(&text));
    assert!(!check::check(&c.text, &sources(), "0.6.1", None, true).ok());
    assert!(!c.problems.is_empty());
    assert!(c.problems.iter().all(|p| p.key != "gap-look" && p.key != "bottom-left"), "{:?}", c.problems);
}

#[test]
fn a_packs_letters_board_lacking_a_letter_is_made_and_told() {
    let app = test_data("qwerty.xml");
    let as_qwerty = |t: &str| done(convert_with(t, "qwerty", "薄荷", &[], Some(&meta())));
    assert!(args_of(&as_qwerty(&app).problems, "lacks").is_empty());
    assert_eq!(vec![vec!["letters", "q"]], args_of(&as_qwerty(&drop_key_with_body(&app, "q")).problems, "lacks"));
}

#[test]
fn what_lacking_060_refused_the_board_for_is_marked() {
    let qwerty = test_data("qwerty.xml");
    let refused = |t: &str, id: &str| done(convert_with(t, id, "薄荷", &[], Some(&meta()))).refused_by_060;
    assert!(!refused(&qwerty, "qwerty"));
    assert!(refused(&drop_key_with_body(&qwerty, "q"), "qwerty"));
    assert!(refused(&drop_tag(&qwerty, "key", "id=\"backspace\""), "qwerty"));
    assert!(!refused(&drop_tag(&qwerty, "key", "id=\"shift\""), "qwerty"));
    assert!(!refused(&drop_tag(&test_data("k14.xml"), "key", "letters=\"qw\""), "k14"));
}

#[test]
fn the_name_is_within_the_limit_and_shows_nothing_unseen() {
    let long = done(convert_with(&k17(), "k18", "一个名字非常非常非常非常非常长的主题\u{202E}", &[], Some(&meta())));
    assert!(youmo_scene::kt::len16(&long.name) <= check::MAX_NAME);
    assert!(long.name.ends_with(" · 17 键"), "{}", long.name);
    assert!(!long.name.chars().any(check::hidden));
    assert_eq!("17 键", long.own);
    let bare = done(convert_with(&k17(), "k18", "", &[], None));
    assert_eq!("17 键", bare.name);
    assert_eq!(None, layout(&bare.text).meta);
}

// Kotlin's `(shortcut\s*=\s*["'])full/`: Java's \s is ASCII only
#[test]
fn a_luan17_shortcut_is_aliased_across_ascii_spaces_only() {
    use youmo_scene::layout::pack_layouts::aliased;
    assert_eq!("shortcut =\t\"luan17/q\"", aliased("luan17", "shortcut =\t\"full/q\""));
    for kept in ["shortcut\u{3000}=\"full/q\"", "shortcut=\u{A0}'full/q'"] {
        assert_eq!(kept, aliased("luan17", kept));
    }
    assert_eq!("shortcut=\"full/q\"", aliased("qwerty", "shortcut=\"full/q\""));
}
