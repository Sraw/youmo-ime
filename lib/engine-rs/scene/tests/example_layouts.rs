//! Kotlin layout/ExampleLayoutsTest and GroupsTest: the layout maker's examples, each checked clean and drawn as the app
//! draws a layout of the user's; a grouped keyboard's letters.
mod common;
use common::forms::{self, fragments};
use common::{material_light, ok, src, test_data};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::keys::default_marks;
use youmo_scene::layout::check::{self, Sources};
use youmo_scene::layout::key_data::{self, Mode};
use youmo_scene::layout::model::groups;
use youmo_scene::layout::reader;
use youmo_scene::scene_text;

const IDS: [&str; 4] = ["k17", "xiaohe17", "azerty", "big-number"];

fn example(id: &str) -> String {
    std::fs::read_to_string(src().join(format!("../../../web/theme-maker/examples/layouts/{id}.layout"))).unwrap()
}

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

fn strs(s: &[&str]) -> Vec<String> {
    s.iter().map(|s| s.to_string()).collect()
}

#[test]
fn each_checks_clean_where_it_says_it_is_used() {
    let used = [
        ("k17", "0.6.1", strs(&["pinyin", "shuangpin", "table"]), strs(&[])),
        ("xiaohe17", "0.8.1", strs(&["pinyin", "shuangpin", "table"]), strs(&[])),
        ("azerty", "0.6.1", strs(&["pinyin", "shuangpin", "english", "table"]), strs(&[])),
        ("big-number", "0.6.1", strs(&[]), strs(&["full"])),
    ];
    let s = sources();
    for (id, app, ims, pads) in used {
        let r = check::check(&example(id), &s, app, Some(&material_light()), true);
        assert!(r.errors.is_empty(), "{id}: {:?}", r.errors);
        // 二笔's `;` is no key of a 双拼 layout's
        let told: Vec<&str> = r.warnings.iter().map(|w| w.key.as_str()).collect();
        assert_eq!(told, if id == "xiaohe17" { vec!["table-some"] } else { vec![] }, "{id}: {:?}", r.warnings);
        assert_eq!((ims, pads), (r.ims, r.pads), "{id}");
        assert_eq!(app, r.min_app, "{id}");
    }
}

// each drawn, by its snapshot's name, block's text (the other forms' None)
fn shots() -> Vec<(String, Option<String>)> {
    let theme = material_light();
    let mut out = Vec::new();
    for id in IDS {
        let read = ok(reader::layout(&example(id)));
        // the app's fragments (grouped-bottom): what an include of a layout of the user's reads
        let held = key_data::of(&read.id, &read, &fragments(), Mode::Own, read.based_on.as_deref(), None);
        let variant = default_marks::variant_of(&held.layout, None);
        let pads: Vec<(String, Option<String>)> = if read.family == "number" {
            read.pads.clone().unwrap_or_else(|| vec!["full".into()]).into_iter().map(|p| (p.clone(), Some(p))).collect()
        } else {
            vec![(String::new(), None)]
        };
        for form in ["block", "landscape", "compact", "split"] {
            for (pad_name, pad) in &pads {
                let mut told = forms::form(form);
                told.input.pad = pad.clone();
                let marks = default_marks::shortcuts(
                    &variant,
                    &told.texts.punctuation,
                    told.marks.first_up,
                    &default_marks::nodes(&held.layout, &held.fragments),
                );
                let alts = marks
                    .iter()
                    .filter_map(|(k, v)| match v {
                        MarkContent::Symbol(t) => k.strip_suffix(":up").map(|k| (k.to_string(), t.clone())),
                        _ => None,
                    })
                    .collect();
                told.marks.shortcuts = marks;
                told.texts.alts = Some(alts);
                let scene = ok(SceneBuilder::new(theme.clone(), &told, &FixedMeasurer, &Material, None)
                    .build(&held.layout, &held.fragments));
                assert!(scene.warnings.is_empty(), "{id} {form} {pad_name}: {:?}", scene.warnings);
                let name = [id, form, pad_name.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>();
                out.push((name.join("-"), (form == "block").then(|| scene_text::of(&scene))));
            }
        }
    }
    out
}

#[test]
fn each_drawn_in_every_form_as_held() {
    let shots: Vec<(String, String)> = shots().into_iter().filter_map(|(n, t)| t.map(|t| (n, t))).collect();
    let failed: Vec<String> = shots
        .iter()
        .filter(|(name, text)| test_data(&format!("example-layouts/{name}.txt")) != *text)
        .map(|(name, _)| format!("example-layouts/{name}.txt differs"))
        .collect();
    assert!(failed.is_empty(), "{failed:?}");
    let mut written: Vec<String> = shots.iter().map(|(n, _)| format!("{n}.txt")).collect();
    written.sort();
    let mut held: Vec<String> = std::fs::read_dir(src().join("commonTest/data/example-layouts"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    held.sort();
    assert_eq!(written, held, "a snapshot no shot writes");
}

const K14: [&str; 15] = ["q", "we", "rt", "yu", "io", "p", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"];

fn k14_and(more: &[&str]) -> Vec<String> {
    K14.iter().chain(more).map(|s| s.to_string()).collect()
}

#[test]
fn each_key_one_to_five_letters_and_the_missing_apart() {
    let shape = |more: &[&str]| groups::shape(&k14_and(more));
    let s = |t: &str| Some(t.to_string());
    assert_eq!(None, shape(&[]));
    assert_eq!(None, shape(&["pq rs", "ab;"]), "a letter on two keys, rows, ;");
    assert_eq!(s("0 keys, not 1 to 30"), groups::shape(&[]));
    assert_eq!(s("31 keys, not 1 to 30"), shape(&["a"; 16]));
    assert_eq!(s("\"abcdef\" is not 1 to 5 letters"), shape(&["abcdef"]));
    assert_eq!(s("\"\" is not 1 to 5 letters"), shape(&[""]));
    assert_eq!(s("\"aB\" is not letters in rows"), shape(&["aB"]));
    assert_eq!(s("\"a  b\" is not letters in rows"), shape(&["a  b"]));
    assert_eq!(s("\"aba\" has a letter twice"), shape(&["aba"]));
    let no_we: Vec<String> = k14_and(&[]).into_iter().filter(|g| g != "we").collect();
    assert_eq!(None, groups::shape(&no_we), "letters on no key are no shape's");
    assert_eq!("ew", groups::missing(&no_we));
    assert_eq!("", groups::missing(&k14_and(&[])));
}
