//! Kotlin keys/KeyDefaultsTest. The expected lists are the app's before 060-keys-unify, not read from the generators,
//! except where the design changed them.
use youmo_scene::keys::key_defaults::{self, NodeFacts};
use youmo_scene::keys::{Commit, DefaultList, Form, Item, KeyId, KeyboardVariant, preset_lists};
use youmo_scene::layout::model::Popup;

fn nine() -> KeyboardVariant {
    KeyboardVariant::new(Form::Nine)
}

fn texts(l: &Option<DefaultList>) -> Option<Vec<String>> {
    l.as_ref().map(|l| l.items().into_iter().map(|i| i.text).collect())
}

fn strs(s: &[&str]) -> Option<Vec<String>> {
    Some(s.iter().map(|s| s.to_string()).collect())
}

fn id(s: &str) -> Option<KeyId> {
    Some(KeyId(s.into()))
}

fn popup(from: &str, items: &[(&str, Option<&str>)], options: &[(&str, &str)]) -> Option<Popup> {
    Some(Popup {
        from: from.into(),
        preset: None,
        items: items.iter().map(|(a, b)| (a.to_string(), b.map(String::from))).collect(),
        options: options.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
    })
}

fn s(v: &str) -> Option<String> {
    Some(v.into())
}

fn item(t: &str, c: Commit) -> Item {
    Item { text: t.into(), commit: c }
}

fn of(k: &str, v: &KeyboardVariant, n: NodeFacts) -> Option<DefaultList> {
    key_defaults::of(id(k).as_ref(), v, &n, false)
}

#[test]
fn a_nine_digits_row_is_capitals_digit_letters() {
    let two = of("t9/2", &nine(), NodeFacts { popup: popup("nine", &[], &[]), ..Default::default() });
    assert_eq!(strs(&["A", "B", "C", "2", "a", "b", "c", "@", "!", "\""]), texts(&two));
    let two = two.unwrap();
    assert_eq!(Some(item("2", Commit::Keypad('2'))), two.first);
    assert_eq!(3, two.focus);
    assert_eq!(vec!["@", "!", "\""], two.symbols.iter().map(|i| i.text.as_str()).collect::<Vec<_>>());
}

#[test]
fn nine_ones_marks_go_through_the_punctuation() {
    let one = key_defaults::nine('1', &nine());
    assert_eq!(Some(item("1", Commit::Keypad('1'))), one.first);
    // as the punctuation maps them from (… 、 “ as Chinese punctuation has them), typed as keys, as ，'s are
    assert_eq!(
        vec!["^", ":", ";", "~", ".", "-", "@", "\\", "\""],
        one.symbols.iter().map(|i| i.text.as_str()).collect::<Vec<_>>()
    );
    assert!(one.symbols.iter().all(|i| i.commit == Commit::AsKey));
}

#[test]
fn shuangpins_nine_letters_come_from_the_variant() {
    let mut sp = nine();
    sp.nine_letters.iter_mut().find(|(c, _)| *c == '7').unwrap().1 = "pqrs;".into();
    assert_eq!(
        vec!["P", "Q", "R", "S", ";", "7", "p", "q", "r", "s", ";"],
        key_defaults::nine('7', &sp).row.iter().map(|i| i.text.as_str()).collect::<Vec<_>>()
    );
}

#[test]
fn a_groups_corner_is_first_and_its_symbols_the_letters_own() {
    let g14 = KeyboardVariant::new(Form::Grouped14);
    let qw =
        of("g14/qw", &g14, NodeFacts { letters: s("qw"), layout_first: s("keypad:1"), place: 0, ..Default::default() });
    assert_eq!(strs(&["Q", "W", "1", "q", "w"]), texts(&qw));
    let qw = qw.unwrap();
    assert_eq!(Some(item("1", Commit::Keypad('1'))), qw.first);
    assert_eq!(2, qw.focus);
    // no theme corner: the built-in one of its place
    let as_group = of("g14/as", &g14, NodeFacts { letters: s("as"), place: 5, ..Default::default() });
    assert_eq!(strs(&["A", "S", "6", "a", "s", "@", "*"]), texts(&as_group));
    // a theme's swipe-up= that types nothing (an action, an empty commit:) is no first, as on any other key
    for written in ["sym:BackSpace", "commit:"] {
        let g = of(
            "g14/as",
            &g14,
            NodeFacts { letters: s("as"), layout_first: s(written), place: 5, ..Default::default() },
        );
        assert_eq!(strs(&["A", "S", "6", "a", "s", "@", "*"]), texts(&g), "{written}");
        assert_eq!(Some(item("6", Commit::Keypad('6'))), g.unwrap().first, "{written}");
    }
    let zx = key_defaults::grouped("zx", Some("~"));
    assert_eq!(Some(Item::new("~")), zx.first);
    assert_eq!(vec!["Z", "X", "~", "z", "x"], zx.row.iter().map(|i| i.text.as_str()).collect::<Vec<_>>());
}

#[test]
fn a_semicolons_capital_is_a_colon() {
    assert_eq!(
        vec!["L", ":", "l", ";"],
        key_defaults::grouped("l;", None).row.iter().map(|i| i.text.as_str()).collect::<Vec<_>>()
    );
}

fn typed(text: &str) -> NodeFacts {
    NodeFacts { text: s(text), typing: true, ..Default::default() }
}

#[test]
fn the_full_keyboards_letters_are_presets() {
    let full = KeyboardVariant::new(Form::Full);
    let q = of("full/q", &full, NodeFacts { layout_first: s("1"), ..typed("q") });
    assert_eq!(strs(&["1", "Q"]), texts(&q));
    assert_eq!(Some(Item::new("1")), q.unwrap().first);
    assert_eq!(strs(&["1", "q"]), texts(&key_defaults::of(id("full/q").as_ref(), &full, &typed("q"), true)));
}

#[test]
fn comma_and_period_are_the_same_on_every_keyboard() {
    let comma = of("fn/comma", &nine(), NodeFacts::default());
    assert_eq!(strs(&[".", "?", "!", ":", ";", "\"", "'", "(", ")", "~"]), texts(&comma));
    assert_eq!(Some(Item::new(".")), comma.unwrap().first);
    assert_eq!(Some(",".to_string()), key_defaults::function("period").and_then(|l| l.first).map(|i| i.text));
    assert_eq!(None, key_defaults::function("space"));
}

#[test]
fn a_lists_items_keep_their_actions() {
    let p = popup("list", &[("˙", Some("action:tone-5"))], &[]);
    let tone = key_defaults::of(
        None,
        &KeyboardVariant::new(Form::ZhuyinNine),
        &NodeFacts { popup: p, layout_first: s("action:tone-5"), ..Default::default() },
        false,
    )
    .unwrap();
    assert_eq!(Some(item("˙", Commit::Action("action:tone-5".into()))), tone.first);
    let as_is = popup("list", &[("。", None), ("？", None)], &[("as-is", "true")]).unwrap();
    assert_eq!(Some(item("。", Commit::AsIs)), key_defaults::listed(&as_is).and_then(|l| l.first));
}

#[test]
fn a_zhuyin_group_has_its_symbols_and_no_first() {
    let g = of(
        "zy9/1",
        &KeyboardVariant::new(Form::ZhuyinNine),
        NodeFacts { text: s("ㄅㄉㄚ"), popup: popup("group", &[], &[]), ..Default::default() },
    );
    assert_eq!(strs(&["ㄅ", "ㄉ", "ㄚ"]), texts(&g));
    assert_eq!(None, g.unwrap().first);
}

// 注音九键's ? and ! (function keys, no `<popup>`): their character's list, ¿ ‽ and ¡, but no first drawn or swiped to
#[test]
fn a_function_keys_character_list_has_no_first() {
    let zy9 = KeyboardVariant::new(Form::ZhuyinNine);
    let q = of("zy9/question", &zy9, NodeFacts { function: true, ..typed("?") });
    assert_eq!(strs(&["¿", "‽"]), texts(&q));
    assert_eq!(None, q.unwrap().first);
    assert_eq!(Some("¿".to_string()), of("zy9/question", &zy9, typed("?")).unwrap().first.map(|i| i.text));
}

#[test]
fn none_and_keys_that_do_not_type_have_none() {
    assert_eq!(
        None,
        of(
            "zyfull/1",
            &KeyboardVariant::new(Form::ZhuyinFull),
            NodeFacts { popup: popup("none", &[], &[]), ..typed("ㄅ") }
        )
    );
    assert_eq!(
        None,
        key_defaults::of(
            None,
            &KeyboardVariant::new(Form::Full),
            &NodeFacts { text: s("q"), ..Default::default() },
            false
        )
    );
}

#[test]
fn a_themes_first_is_its_swipes_text_as_it_types() {
    // a theme's `swipe-up=` as the scene reads it: text typed as is, a key's, a code point's; an
    // action no list has offers no first
    assert_eq!(item("qq", Commit::AsIs), key_defaults::item_of("commit:qq"));
    assert_eq!(Item::new("!"), key_defaults::item_of("key:!"));
    assert_eq!(Item::new("\u{1F600}"), key_defaults::item_of("code:U+1F600"));
    assert_eq!(Item::new("、"), key_defaults::item_of("code:U+3001"));
    assert_eq!(item("", Commit::Action("sym:BackSpace".into())), key_defaults::item_of("sym:BackSpace"));
    let full = KeyboardVariant::new(Form::Full);
    let qq = of("full/q", &full, NodeFacts { layout_first: s("commit:qq"), ..typed("q") });
    assert_eq!(strs(&["qq", "1", "Q"]), texts(&qq));
    assert_eq!(Some(item("qq", Commit::AsIs)), qq.unwrap().first);
    // the list's own 1, not a second
    let one = of("full/q", &full, NodeFacts { layout_first: s("commit:1"), ..typed("q") });
    assert_eq!(strs(&["1", "Q"]), texts(&one));
    assert_eq!(Some(Item::new("1")), one.unwrap().first);
    let action = of("full/q", &full, NodeFacts { layout_first: s("sym:BackSpace"), ..typed("q") });
    assert_eq!(strs(&["1", "Q"]), texts(&action));
}

#[test]
fn a_themes_first_not_in_the_list_goes_first_among_the_symbols() {
    let l = of("full/q", &KeyboardVariant::new(Form::Full), NodeFacts { layout_first: s("!"), ..typed("q") });
    assert_eq!(strs(&["!", "1", "Q"]), texts(&l));
    assert_eq!(0, l.unwrap().focus);
}

// a user's layout's new key of no list (it types `commit:` text): the first it writes alone; none written, none
#[test]
fn a_first_written_on_a_key_of_no_list_is_its_list_alone() {
    let full = KeyboardVariant::new(Form::Full);
    let first = |w: &str| NodeFacts { layout_first: s(w), ..Default::default() };
    let l = of("mine/ha", &full, first("commit:哈哈"));
    assert_eq!(strs(&["哈哈"]), texts(&l));
    assert_eq!(Some(item("哈哈", Commit::AsIs)), l.unwrap().first);
    assert_eq!(None, of("mine/ha", &full, NodeFacts::default()));
    // one that writes `<popup from="none"/>` has none, its swipe-up= or alt= aside
    let none = popup("none", &[], &[]);
    assert_eq!(None, of("mine/ha", &full, NodeFacts { popup: none.clone(), ..first("commit:哈哈") }));
    assert_eq!(None, of("full/q", &full, NodeFacts { popup: none, layout_first: s("commit:qq"), ..typed("q") }));
    // an action first names no item of a list: none
    assert_eq!(None, of("mine/ha", &full, first("sym:BackSpace")));
    // nor a bare word of the vocabulary: an action, never its letters typed
    for word in ["ime-picker", "lang", "panel-back", "space-long-press", "caps"] {
        assert_eq!(None, of("mine/globe", &full, first(word)), "{word}");
        assert_eq!(item("", Commit::Action(word.into())), key_defaults::item_of(word));
    }
    // on a key of a list: no first of it either
    assert_eq!(
        of("full/q", &full, typed("q")),
        of("full/q", &full, NodeFacts { layout_first: s("lang"), ..typed("q") })
    );
}

#[test]
fn the_preset_table_reads_marks_as_written() {
    assert_eq!(strs(&["¢", "€", "£", "¥", "₹", "₽", "₺", "₩", "₱", "₿"]), preset_lists::of("$"));
    assert_eq!(strs(&["1", "Q"]), preset_lists::of("q"));
    assert_eq!(None, preset_lists::of("ㄅ"));
}

#[test]
fn typing_follows_the_node() {
    assert!(key_defaults::typing(Some("comma"), None, None, None));
    assert!(key_defaults::typing(None, Some("letter"), Some("q"), None));
    assert!(!key_defaults::typing(None, Some("letter"), Some("q"), Some("off")));
    assert!(!key_defaults::typing(None, Some("function"), Some("⌫"), None));
}
