//! Kotlin keys/KeyIdTest, SlotDefaultsTest and ScrollListsTest.
use youmo_scene::keys::KeyId;
use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::scroll_lists::{self, Shown, Typed};
use youmo_scene::keys::slot_defaults::{self, Slot};
use youmo_scene::kt::OMap;

fn id(s: &str) -> KeyId {
    KeyId(s.into())
}

#[test]
fn splits_at_the_first_slash() {
    let id = id("zyfull//");
    assert_eq!("zyfull", id.form());
    assert_eq!("/", id.key());
    let g = KeyId("g14/qw".into());
    assert_eq!(("g14", "qw"), (g.form(), g.key()));
}

#[test]
fn a_bare_layout_name_is_a_function_keys() {
    assert_eq!(id("fn/comma"), KeyId::of("comma"));
    assert!(KeyId::of("backspace").is_function());
    assert_eq!(id("full/q"), KeyId::of("full/q"));
    assert!(!KeyId::of("full/q").is_function());
    assert_eq!(KeyId::of("space"), KeyId::function("space"));
}

fn cmd(s: &str) -> Slot {
    Slot::Command(s.into())
}

#[test]
fn a_character_keys_first_is_on_the_orientations_side() {
    assert_eq!(Slot::First, slot_defaults::of(&id("full/c"), true, true));
    assert_eq!(cmd("copy"), slot_defaults::of(&id("full/c"), false, true));
    assert_eq!(cmd("copy"), slot_defaults::of(&id("full/c"), true, false));
    assert_eq!(Slot::None, slot_defaults::of(&id("full/q"), false, true));
}

#[test]
fn a_group_takes_its_most_asked_command() {
    assert_eq!(Some("paste".into()), slot_defaults::command(&id("g18/cv")));
    assert_eq!(Some("select_all".into()), slot_defaults::command(&id("g14/as")));
    // 2 is abc: copy before select all
    assert_eq!(Some("copy".into()), slot_defaults::command(&id("t9/2")));
    assert_eq!(None, slot_defaults::command(&id("zy9/1")));
}

#[test]
fn function_keys_have_their_commands_both_ways() {
    assert_eq!(cmd("edit_menu"), slot_defaults::of(&id("fn/space"), true, false));
    assert_eq!(cmd("restore"), slot_defaults::of(&id("fn/backspace"), false, true));
    assert_eq!(Slot::None, slot_defaults::of(&id("fn/comma"), true, true));
}

#[test]
fn icons_are_the_scenes_names() {
    assert_eq!("content-paste", slot_defaults::icon("paste"));
    assert_eq!("cursor-move", slot_defaults::icon("edit_menu"));
    assert_eq!("undo", slot_defaults::icon("undo"));
}

fn texts(items: Option<Vec<ScrollItem>>) -> Option<Vec<String>> {
    items.map(|v| {
        v.into_iter()
            .map(|i| match i {
                ScrollItem::Text { text, .. } => text,
                ScrollItem::Command(c) | ScrollItem::Variables(c) => panic!("{c}"),
            })
            .collect()
    })
}

fn strs(s: &[&str]) -> Option<Vec<String>> {
    Some(s.iter().map(|s| s.to_string()).collect())
}

// contract: each category's built-in list, which 恢复默认, the store's 「is it the default」 and a backup lean on
#[test]
fn each_categorys_default_is_062s_or_as_chosen() {
    assert_eq!(["nine", "nine-english", "number", "url", "email"], scroll_defaults::IDS);
    assert_eq!(strs(&[",", ".", "?", "!", "…", "、", ":", "~", "@"]), texts(scroll_defaults::of("nine")));
    assert_eq!(strs(&[",", ".", "?", "!", "'", "-", ":", ";", "@"]), texts(scroll_defaults::of("nine-english")));
    assert_eq!(strs(&["+", "-", "*", "/", "%", ",", ":", "(", ")", "#"]), texts(scroll_defaults::of("number")));
    assert_eq!(
        strs(&["/", ".", ".com", ":", "-", "_", "?", "=", "&", "#", ".cn", ".net", ".org"]),
        texts(scroll_defaults::of("url"))
    );
    assert_eq!(strs(&["@", ".", ".com", "-", "_", "+", ".cn", ".net", ".org"]), texts(scroll_defaults::of("email")));
    assert_eq!(None, scroll_defaults::of("symbols"));
    // 0.7.0's phone and date lists: their fields have the number pad and its list now
    assert_eq!(None, scroll_defaults::of("phone"));
    assert_eq!(None, scroll_defaults::of("datetime"));
    assert_eq!(["phone", "datetime"], scroll_defaults::MERGED);
}

struct S<'a> {
    kind: &'a str,
    list: Option<&'a str>,
    field: Option<&'a str>,
    ime: Option<&'a str>,
    composing: bool,
}

const S0: S = S { kind: "scroll", list: Some("number"), field: Some("text"), ime: Some("pinyin"), composing: false };

fn shown(s: S) -> Shown {
    scroll_lists::shown(s.kind, s.list, s.field, s.ime, s.composing)
}

fn cat(s: &str) -> Shown {
    Shown::Category(s.into())
}

#[test]
fn the_field_decides_over_the_layout_then_the_layouts_list() {
    let side = S { kind: "nine-side", list: None, ..S0 };
    assert_eq!(Shown::Syllables, shown(S { composing: true, ..side }));
    assert_eq!(Shown::Syllables, shown(S { ime: Some("shuangpin"), composing: true, ..side }));
    // English's nine keys type no syllables
    assert_eq!(cat("nine-english"), shown(S { ime: Some("english"), composing: true, ..side }));
    // a scroll slot never shows syllables
    assert_eq!(cat("nine"), shown(S { list: Some("nine"), composing: true, ..S0 }));
    assert_eq!(cat("url"), shown(S { field: Some("url"), ..S0 }));
    assert_eq!(cat("email"), shown(S { field: Some("email"), composing: false, ..side }));
    // a number field (a phone's, a date's) changes no list: the layout's, the nine keys' own
    assert_eq!(cat("nine"), shown(S { list: Some("nine"), field: Some("number"), ..S0 }));
    assert_eq!(cat("number"), shown(S { field: Some("number"), ..S0 }));
    assert_eq!(cat("nine"), shown(S { field: Some("number"), ..side }));
    assert_eq!(cat("nine"), shown(side));
    assert_eq!(cat("nine-english"), shown(S { list: Some("nine-english"), ..S0 }));
}

fn marks() -> OMap<String, String> {
    [(",", "，"), (".", "。"), ("?", "？"), ("#", "＃")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

fn text(t: &str) -> ScrollItem {
    ScrollItem::Text { text: t.into(), as_is: false }
}

fn as_is(t: &str) -> ScrollItem {
    ScrollItem::Text { text: t.into(), as_is: true }
}

fn commit(t: &str, punctuation: bool) -> Typed {
    Typed::Commit { text: t.into(), punctuation }
}

// a category × the input method, each cell; 0.6.2's own pairs typed as there (T9Keyboard.pick, the number pad's keys)
#[test]
fn what_a_tap_types_by_category_and_input_method() {
    let mut taps: Vec<(&str, String, ScrollItem, &str, Typed)> = Vec::new();
    for nine in ["nine", "nine-english"] {
        let n = nine.to_string();
        taps.push((
            "English types a single character as a key of its own",
            n.clone(),
            text(","),
            "english",
            Typed::English(",".into()),
        ));
        taps.push(("English commits a longer text", n.clone(), text(".com"), "english", commit(".com", false)));
        taps.push((
            "marked, an ASCII mark held back as punctuation",
            n.clone(),
            text(","),
            "pinyin",
            commit("，", true),
        ));
        taps.push(("marked, not ASCII: no punctuation", n.clone(), text("…"), "pinyin", commit("…", false)));
        taps.push(("shuangpin as pinyin", n.clone(), text("@"), "shuangpin", commit("@", true)));
        taps.push(("不转中文标点", n, as_is("#"), "pinyin", commit("#", false)));
    }
    for ime in ["english", "pinyin"] {
        let pad = [
            ("+", "KP_Add"),
            ("-", "KP_Subtract"),
            ("*", "KP_Multiply"),
            ("/", "KP_Divide"),
            (",", "KP_Separator"),
            (".", "KP_Decimal"),
            ("=", "KP_Equal"),
        ];
        for (t, sym) in pad {
            taps.push(("the pad's keypad key", "number".into(), text(t), ime, Typed::Keypad(sym.into())));
        }
        // the 0.6.2 number board's # ( ) : were commit:
        for t in ["#", "(", ")", ":", "%"] {
            taps.push(("a pad's other mark committed", "number".into(), text(t), ime, commit(t, false)));
        }
    }
    for address in ["url", "email"] {
        for ime in ["english", "pinyin"] {
            for t in ["/", ".com", "@", "#"] {
                taps.push(("an address's as it is", address.into(), text(t), ime, commit(t, false)));
            }
        }
    }
    for id in scroll_defaults::IDS {
        for ime in ["english", "pinyin"] {
            taps.push((
                "a command on any list",
                id.into(),
                ScrollItem::Command("copy".into()),
                ime,
                Typed::Command("copy".into()),
            ));
        }
    }
    let m = marks();
    let wrong: Vec<String> = taps
        .iter()
        .filter(|(_, c, item, ime, want)| scroll_lists::typed(c, item, Some(ime), &m) != *want)
        .map(|(why, c, item, ime, _)| format!("{c} {ime} {item:?}: {why}"))
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn an_item_shows_as_it_types() {
    let m = marks();
    let label = |c: &str, i: ScrollItem, ime: &str| scroll_lists::label(c, &i, Some(ime), &m);
    assert_eq!(Some("，".into()), label("nine", text(","), "pinyin"));
    assert_eq!(Some("，".into()), label("nine-english", text(","), "pinyin"), "English's list on pinyin is marked too");
    assert_eq!(Some(",".into()), label("nine", text(","), "english"));
    assert_eq!(Some("#".into()), label("nine", as_is("#"), "pinyin"));
    assert_eq!(Some(",".into()), label("number", text(","), "pinyin"));
    assert_eq!(None, label("number", ScrollItem::Command("copy".into()), "pinyin"), "a command is its icon");
}
