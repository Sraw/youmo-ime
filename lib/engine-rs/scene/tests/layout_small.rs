//! Kotlin GroupsTest, LoadedLayoutReadsTest and BuiltInKeyDataTest's rules of the names.
use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use youmo_scene::layout::key_data::{self, built_in_boards};
use youmo_scene::layout::model::groups;
use youmo_scene::layout::{check, pack_layouts, reader};

fn k14() -> Vec<String> {
    ["q", "we", "rt", "yu", "io", "p", "as", "df", "gh", "jk", "l", "zx", "cv", "bn", "m"].map(String::from).into()
}

#[test]
fn each_key_one_to_five_letters_and_the_missing_apart() {
    let with = |more: &[&str]| groups::shape(&[k14(), more.iter().map(|s| s.to_string()).collect()].concat());
    assert_eq!(None, with(&[]));
    assert_eq!(None, with(&["pq rs", "ab;"]));
    assert_eq!(Some("0 keys, not 1 to 30".into()), groups::shape(&[]));
    assert_eq!(Some("31 keys, not 1 to 30".into()), with(&["a"; 16]));
    assert_eq!(Some("\"abcdef\" is not 1 to 5 letters".into()), with(&["abcdef"]));
    assert_eq!(Some("\"\" is not 1 to 5 letters".into()), with(&[""]));
    assert_eq!(Some("\"aB\" is not letters in rows".into()), with(&["aB"]));
    assert_eq!(Some("\"a  b\" is not letters in rows".into()), with(&["a  b"]));
    assert_eq!(Some("\"aba\" has a letter twice".into()), with(&["aba"]));
    let without: Vec<String> = k14().into_iter().filter(|g| g != "we").collect();
    assert_eq!(None, groups::shape(&without));
    assert_eq!("ew", groups::missing(&without));
    assert_eq!("", groups::missing(&k14()));
}

fn own(id: &str) -> String {
    let text = youmo_scene::built_in::layout(id).unwrap();
    text.replacen(&format!("id=\"{id}\""), &format!("id=\"my-{id}\" based-on=\"{id}\""), 1)
}

#[test]
fn a_users_copy_of_any_board_loads_and_a_name_of_no_board_does_not() {
    let boards = check::BASES.iter().map(|id| (id.to_string(), youmo_scene::built_in::layout(id).unwrap().into()));
    let bottom = youmo_scene::built_in::layout("grouped-bottom").unwrap();
    let sources = check::Sources::new(boards.collect(), vec![("grouped-bottom".into(), bottom.into())]);
    let loaded = |text: &str| check::loaded(&reader::layout(text).or_null().unwrap(), &sources, "99");
    for id in check::BASES {
        assert_eq!(Vec::<check::Finding>::new(), loaded(&own(id)), "{id}");
    }
    let named = own("qwerty").replacen("send=\"q\" shortcut=\"full/q\"", "send=\"q\" shortcut=\"full/nokey\"", 1);
    assert_eq!(vec!["name-prefix"], loaded(&named).iter().map(|f| f.key.as_str()).collect::<Vec<_>>());
}

#[test]
fn a_pack_replaces_every_board_but_the_listed_ones_and_the_fragments() {
    for (id, _) in built_in_boards() {
        assert_eq!(!key_data::LISTED.contains(&id.as_str()), pack_layouts::replaces(id), "{id}");
    }
    assert!(pack_layouts::FRAGMENTS.iter().all(|id| pack_layouts::replaces(id)));
    assert!(!pack_layouts::replaces("mine"));
}

// a name is one key's wherever it is: KeyData looks one up on any board
#[test]
fn each_name_is_the_same_on_every_board_and_the_golden_keys() {
    let mut seen = HashMap::new();
    for (board, b) in built_in_boards() {
        for (name, held) in &b.named {
            assert_eq!(seen.entry(name.clone()).or_insert_with(|| held.clone()), held, "{name} on {board}");
        }
    }
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ime-core/src/test/resources/keys-golden.tsv");
    let golden = std::fs::read_to_string(golden).unwrap();
    let keys = golden.lines().skip(1).filter(|l| !l.trim().is_empty());
    let keys: BTreeSet<&str> = keys.map(|l| l.split('\t').next().unwrap()).collect();
    assert_eq!(keys, seen.keys().map(String::as_str).collect());
}
