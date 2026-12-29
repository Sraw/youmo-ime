//! Includes, `when=`, bindings, defaults.
mod common;
use common::*;
use std::collections::BTreeSet;
use youmo_scene::engine::env::{Env, Input, LetterCase, Shift, Texts};
use youmo_scene::engine::expand::{self, ExpandedKey, ExpandedRow, Item};
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::{KeyAttrs, Layout, Text};
use youmo_scene::layout::reader::{self, NAMESPACE};
use youmo_scene::parsed::Parsed;
use youmo_scene::scene::KeyState;

fn rows(l: &Layout, e: &Env) -> Parsed<Vec<ExpandedRow>> {
    expand::rows(l, &Vec::new(), e, None)
}

fn key(i: &Item) -> &ExpandedKey {
    match i {
        Item::Key(k) => k,
        i => panic!("{i:?}"),
    }
}

fn ids(e: &Env, row: usize) -> Vec<String> {
    ok(rows(&qwerty(), e))[row].items.iter().map(|i| key(i).key.id.clone()).collect()
}

fn with_input(input: Input) -> Env {
    Env { input, ..portrait() }
}

fn b(name: &str, arg: Option<&str>) -> Text {
    Text::Binding { name: name.into(), arg: arg.map(String::from) }
}

fn m(pairs: &[(&str, &str)]) -> OMap<String, String> {
    pairs.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn set(v: &[&str]) -> BTreeSet<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn problem(p: Parsed<Vec<ExpandedRow>>) -> String {
    let ps = p.problems();
    assert_eq!(1, ps.len(), "{ps:?}");
    ps[0].message.clone()
}

#[test]
fn the_keys_shown_are_as_the_input_is() {
    let env = portrait();
    assert_eq!(s(&["a", "s", "d", "f", "g", "h", "j", "k", "l"]), ids(&env, 1));
    let shuangpin =
        with_input(Input { ime: Some("shuangpin".into()), scheme_types: s(&["semicolon"]), ..Input::default() });
    assert_eq!("semicolon", ids(&shuangpin, 1).last().unwrap());
    let table_input = Input {
        ime: Some("table".into()),
        table: Some("erbi".into()),
        table_extra: Some("star".into()),
        table_look_up: true,
        ..Input::default()
    };
    let table = with_input(table_input.clone());
    assert_eq!("star", ids(&table, 1).last().unwrap());
    assert_eq!("lookup", ids(&table, 2)[0], "a table's lookup key: 拼 instead of ⇧");
    assert_eq!("lookup-on", ids(&with_input(Input { looking_up: true, ..table_input.clone() }), 2)[0]);
    let wubi_input = Input { ime: Some("table".into()), table: Some("wubi".into()), ..Input::default() };
    assert_eq!("shift", ids(&with_input(wubi_input.clone()), 2)[0], "五笔 looks up with z: ⇧ stays");
    assert_eq!("shift", ids(&with_input(Input { composing: true, ..wubi_input }), 2)[0], "and while a code is typed");
    let url = with_input(Input { field: Some("url".into()), ..Input::default() });
    assert_eq!(s(&["symbols", "numbers", "slash", "space", "dot", "domain", "lang", "enter"]), ids(&url, 3));
    let composing_table = with_input(Input { composing: true, ..table_input });
    assert_eq!("confirm", ids(&composing_table, 3).last().unwrap());
    assert_eq!(
        s(&["symbols", "numbers", "comma", "space", "period", "enter"]),
        ids(&with_input(Input { lang_key: false, ..Input::default() }), 3)
    );
}

fn with_eq(e: &Env) -> BTreeSet<String> {
    e.scenes().into_iter().filter(|x| x.contains('=')).collect()
}

// 060-render-p3 T5: the input method, the field and the board as the theme's scenes; the field's kinds
// past an address's (a password, a number) leave the keys shown as they were
#[test]
fn the_nine_keys_1_says_what_it_does_in_a_tables_code() {
    let nine = ok(reader::layout(&test_data("nine.xml")));
    let shown = |ime: &str, table: Option<&str>, composing: bool, looking_up: bool| {
        let table = table.map(Into::into);
        let input = Input { ime: Some(ime.into()), table, composing, looking_up, ..Input::default() };
        ok(rows(&nine, &with_input(input)))[0]
            .items
            .iter()
            .find_map(|i| match i {
                Item::Key(k) if k.key.id == "1" => k.label.clone(),
                _ => None,
            })
            .unwrap()
    };
    let one = |ime: &str, table: Option<&str>, composing: bool| shown(ime, table, composing, false);
    assert_eq!(one("pinyin", None, true), "分词");
    assert_eq!(one("table", Some("wubi"), true), "万能");
    assert_eq!(one("table", Some("ziranma"), true), "1", "its codes have no wildcard");
    assert_eq!(shown("table", Some("wubi"), true, true), "分词", "its characters looked up by pinyin");
    assert_eq!(one("table", Some("wubi"), false), one("pinyin", None, false));
}

#[test]
fn what_is_typed_is_the_themes_scenes() {
    let env = portrait();
    let typed = Env {
        input: Input {
            ime: Some("table".into()),
            table: Some("wubi".into()),
            field: Some("password".into()),
            ..Input::default()
        },
        board: Some("nine".into()),
        ..portrait()
    };
    let base: BTreeSet<String> = env.scenes().into_iter().filter(|x| !x.starts_with("im=")).collect();
    let got: BTreeSet<String> = typed.scenes().into_iter().filter(|x| !base.contains(x)).collect();
    assert_eq!(set(&["im=table", "im=wubi", "field=password", "keyboard=nine"]), got);
    // keys of several letters tell the table alone
    let table = with_input(Input { ime: None, table: Some("wubi".into()), ..Input::default() });
    assert_eq!(set(&["im=table", "im=wubi"]), with_eq(&table));
    assert_eq!(set(&["im=pinyin"]), with_eq(&env), "a text field and no board: the input method alone");
    assert_eq!(
        set(&["im=shuangpin", "field=url"]),
        with_eq(&with_input(Input { ime: Some("shuangpin".into()), field: Some("url".into()), ..Input::default() }))
    );
    assert!(with_eq(&with_input(Input { ime: None, field: None, ..Input::default() })).is_empty());
    // the input method's own word of it, where the app knows it: the board's Input left to its when=
    let told = Env {
        input: Input { ime: Some("pinyin".into()), field: Some("url".into()), ..Input::default() },
        typed: Some(s(&["im=english", "field=number"])),
        ..portrait()
    };
    assert_eq!(set(&["im=english", "field=number"]), with_eq(&told));
    for field in ["password", "number"] {
        for row in 0..=3 {
            let e = with_input(Input { field: Some(field.into()), ..env.input.clone() });
            assert_eq!(ids(&env, row), ids(&e, row), "{field}, row {row}");
        }
    }
}

#[test]
fn bindings() {
    let texts = Texts {
        ime_name: "拼音".into(),
        comma: "，".into(),
        period: "。".into(),
        return_label: "发送".into(),
        keep_uppercase: false,
        alts: Some(m(&[("full/q", "!")])),
        punctuation: m(&[("?", "？")]),
        other: m(&[("zhuyin-group:1", "ㄅ")]),
        ..Texts::default()
    };
    let e = Env { texts: texts.clone(), ..portrait() };
    let t = |x: Text, e: &Env| expand::text(&x, e);
    assert_eq!("q", t(b("case", Some("q")), &e));
    assert_eq!("Q", t(b("case", Some("q")), &Env { shift: Shift::Once, ..e.clone() }));
    let keep = Env { texts: Texts { keep_uppercase: true, ..texts.clone() }, ..e.clone() };
    assert_eq!("Q", t(b("case", Some("q")), &keep));
    assert_eq!("!", t(b("alt", Some("q")), &e));
    assert_eq!("", t(b("alt", Some("w")), &e));
    assert_eq!("？", t(b("punct", Some("?")), &e));
    assert_eq!("!", t(b("punct", Some("!")), &e));
    assert_eq!("，", t(b("comma", None), &e));
    assert_eq!("。", t(b("period", None), &e));
    assert_eq!("拼音", t(b("ime-name", None), &e));
    assert_eq!("发送", t(b("return", None), &e));
    // a table's 确定 as the app's language has it (key_confirm), 确定 by default
    assert_eq!("确定", t(b("confirm", None), &e));
    let ok_ = Env { texts: Texts { confirm: "OK".into(), ..texts.clone() }, ..e.clone() };
    assert_eq!("OK", t(b("confirm", None), &ok_));
    // rules C §2: pinyin's in capitals, English's as Shift has them
    assert_eq!("ABC", t(b("nine-letters", Some("2")), &e));
    let english = Env { input: Input { ime: Some("english".into()), ..Input::default() }, ..e.clone() };
    assert_eq!("wxyz", t(b("nine-letters", Some("9")), &english));
    assert_eq!("WXYZ", t(b("nine-letters", Some("9")), &Env { shift: Shift::Once, ..english }));
    let nine = Env { texts: Texts { nine_letters: m(&[("5", "jkl;")]), ..texts.clone() }, ..e.clone() };
    assert_eq!("JKL;", t(b("nine-letters", Some("5")), &nine));
    assert_eq!("ㄅ", t(b("zhuyin-group", Some("1")), &e));
    assert_eq!("", t(b("nine-letters", Some("1")), &e));
}

fn one_key_layout() -> Layout {
    layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\">\
         <row><key id=\"one\" label=\"{{punct:,.?!}}\" text-size=\"16\" alt=\"1\">\
         <variant when=\"composing ime=english\" label=\"'\"/><variant when=\"composing\" label=\"分词\"/>\
         </key></row></keyboard>"
    ))
}

#[test]
fn the_first_variant_that_holds_is_laid_over() {
    let l = one_key_layout();
    let one = |e: &Env| -> ExpandedKey {
        let r = ok(rows(&l, e));
        assert_eq!(1, r.len());
        assert_eq!(1, r[0].items.len());
        key(&r[0].items[0]).clone()
    };
    let env = portrait();
    let zh = m(&[(",", "，"), (".", "。"), ("?", "？"), ("!", "！")]);
    let zh_env = Env { texts: Texts { punctuation: zh, ..env.texts.clone() }, ..portrait() };
    assert_eq!(Some("，。？！"), one(&zh_env).label.as_deref(), "each as punctuation maps it");
    assert_eq!(Some(",.?!"), one(&env).label.as_deref(), "none mapped: as written");
    let composing = with_input(Input { composing: true, ..Input::default() });
    assert_eq!(Some("分词"), one(&composing).label.as_deref());
    assert_eq!(Some(16.0), one(&composing).attrs.text_size, "the rest the key's");
    assert_eq!(Some("1"), one(&composing).alt.as_deref());
    let english = with_input(Input { ime: Some("english".into()), composing: true, ..Input::default() });
    assert_eq!(Some("'"), one(&english).label.as_deref(), "the first that holds");
}

#[test]
fn two_keys_of_one_id_shown_is_a_problem() {
    let l = layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\">\
         <row><key id=\"minus\" label=\"-\" when=\"field=text|url\"/>\
         <key id=\"minus\" label=\"-\" when=\"field=text|email\"/></row></keyboard>"
    ));
    let email = ok(rows(&l, &with_input(Input { field: Some("email".into()), ..Input::default() })));
    assert_eq!(1, email.len());
    assert_eq!(1, email[0].items.len());
    let text = rows(&l, &with_input(Input { field: Some("text".into()), ..Input::default() }));
    assert!(problem(text).contains("two keys"));
}

#[test]
fn icon_bindings() {
    let env = portrait();
    let i = |x: Text, e: &Env| expand::icon(&x, e);
    assert_eq!(Some("shift".into()), i(b("shift-icon", None), &env));
    assert_eq!(Some("shift-once".into()), i(b("shift-icon", None), &Env { shift: Shift::Once, ..portrait() }));
    assert_eq!(Some("shift-locked".into()), i(b("shift-icon", None), &Env { shift: Shift::Lock, ..portrait() }));
    assert_eq!(Some("enter".into()), i(b("return-icon", None), &env));
    assert_eq!(Some("lock-open".into()), i(b("lock-icon", None), &env));
    let locked = Env { states: vec![("lock".into(), [KeyState::Locked].into_iter().collect())], ..portrait() };
    assert_eq!(Some("lock".into()), i(b("lock-icon", None), &locked));
    assert_eq!(None, i(b("hold-badge", None), &env));
    let voice = with_input(Input { hold_voice: true, ..Input::default() });
    assert_eq!(Some("voice".into()), i(b("hold-badge", None), &voice));
    assert_eq!(None, i(b("other", None), &env));
}

#[test]
fn a_keys_attributes_over_its_rows_over_its_files() {
    let l = layout(&format!(
        r#"<keyboard xmlns="{NAMESPACE}" id="t" name="t" family="symbols" columns="10">
  <defaults kind="letter" text-size="20"/>
  <row><defaults text-size="16" kind="function"/><key id="a" label="a" kind="space"/><key id="b" label="b"/></row>
  <row><key id="c" label="c"/></row>
</keyboard>"#
    ));
    let r = ok(rows(&l, &portrait()));
    let (a, b_) = (key(&r[0].items[0]), key(&r[0].items[1]));
    assert_eq!(2, r[0].items.len());
    assert_eq!(1, r[1].items.len());
    let c = key(&r[1].items[0]);
    assert_eq!(("space", Some(16.0)), (a.kind(), a.attrs.text_size));
    assert_eq!(("function", Some(16.0)), (b_.kind(), b_.attrs.text_size));
    assert_eq!(("letter", Some(20.0)), (c.kind(), c.attrs.text_size));
    assert_eq!("a", a.a11y, "a label is what a screen reader says where no a11y=");
}

#[test]
fn includes_put_a_fragments_rows_in_with_its_defaults() {
    let l = layout(&format!(
        r#"<keyboard xmlns="{NAMESPACE}" id="t" name="t" family="symbols" columns="10">
  <row><key id="a" label="a"/></row>
  <include src="bottom"/>
  <include src="never" when="split"/>
</keyboard>"#
    ));
    let bottom = ok(reader::fragment(&format!(
        "<fragment xmlns=\"{NAMESPACE}\" id=\"bottom\"><defaults kind=\"function\"/>\
         <row><key id=\"x\" label=\"x\"/></row><row when=\"split\"><key id=\"y\" label=\"y\"/></row></fragment>"
    )));
    let r = ok(expand::rows(&l, &vec![("bottom".into(), bottom)], &portrait(), None));
    assert_eq!(2, r.len());
    assert_eq!(1, r[1].items.len());
    assert_eq!("function", key(&r[1].items[0]).kind());
    let missing = problem(rows(&l, &portrait()));
    assert!(missing.contains("no such fragment"), "{missing}");
}

#[test]
fn a_row_with_nothing_shown_is_a_problem() {
    let l = layout(&format!(
        "<keyboard xmlns=\"{NAMESPACE}\" id=\"t\" name=\"t\" family=\"symbols\" columns=\"10\">\
         <row><key id=\"a\" label=\"a\" when=\"split\"/></row></keyboard>"
    ));
    assert!(problem(rows(&l, &portrait())).contains("nothing shown"));
}

// @Uat("KB-68")
#[test]
fn letter_case_setting_cases_the_letter_faces_only() {
    let env = portrait();
    let lower = Env { texts: Texts { letter_case: LetterCase::Lower, ..Texts::default() }, ..portrait() };
    let upper = Env { texts: Texts { letter_case: LetterCase::Upper, ..Texts::default() }, ..portrait() };
    let t = |x: Text, e: &Env| expand::text(&x, e);
    let q = || b("case", Some("q"));
    assert_eq!("q", t(q(), &Env { shift: Shift::Lock, ..lower.clone() }));
    let keep = Env { texts: Texts { keep_uppercase: true, ..lower.texts.clone() }, ..lower.clone() };
    assert_eq!("q", t(q(), &keep));
    assert_eq!("Q", t(q(), &upper));
    // 14/18 键: capitals following Shift (none there), as before; the setting over them
    assert_eq!("QW", t(b("group", Some("qw")), &env));
    assert_eq!("qw", t(b("group", Some("qw")), &lower));
    assert_eq!("l;", t(b("group", Some("l;")), &lower));
    // 九键 pinyin: capitals, or the setting's
    assert_eq!("ABC", t(b("nine-letters", Some("2")), &env));
    assert_eq!("abc", t(b("nine-letters", Some("2")), &lower));
    // a table's letter with no root: its letter as {case:x}; one with its root as given
    assert_eq!("Z", t(b("root", Some("z")), &upper));
    let shift_case = Env { texts: Texts { letter_case: LetterCase::Shift, ..upper.texts.clone() }, ..upper.clone() };
    assert_eq!("z", t(b("root", Some("z")), &shift_case));
    let rooted = Env { texts: Texts { other: m(&[("root:g", "王")]), ..upper.texts.clone() }, ..upper.clone() };
    assert_eq!("王", t(b("root", Some("g")), &rooted));
    // the punctuation a case binding may carry is as it was
    assert_eq!(",", t(b("case", Some(",")), &upper));
}

// @Uat("SP-121")
#[test]
fn a_key_of_several_letters_shows_what_double_pinyin_has_on_them() {
    let l = layout(&format!(
        r#"<keyboard xmlns="{NAMESPACE}" id="t" name="t" family="symbols" columns="10">
  <row><key id="v" label="{{sp-keys:vq}}" letters="vq"/><key id="q" label="q" alt="{{sp-hint:q}}"/></row>
</keyboard>"#
    ));
    let keys = |e: &Env| -> Vec<ExpandedKey> { ok(rows(&l, e))[0].items.iter().map(|i| key(i).clone()).collect() };
    let of = |other: &[(&str, &str)]| {
        let texts = Texts { other: m(other), letter_case: LetterCase::Upper, ..portrait().texts };
        let k = keys(&Env { texts, ..portrait() });
        (k[0].label.clone().unwrap(), k[0].a11y.clone(), k[1].alt.clone())
    };
    // the initials of both before their finals, one on both keys once
    let xiaohe = of(&[("sp-hint:v", "zh ui üe"), ("sp-hint:q", "iu üe")]);
    assert_eq!(xiaohe, ("VQ\nzh ui üe iu".into(), "V Q".into(), Some("iu üe".into())));
    // another input method's: the letters alone
    assert_eq!(of(&[]).0, "VQ");
    assert!(reader::layout(&format!(
        r#"<keyboard xmlns="{NAMESPACE}" id="t" name="t" family="symbols" columns="10"><row><key id="v" label="v" alt="{{sp-keys:vq}}"/></row></keyboard>"#
    ))
    .or_null()
    .is_none());
}

// @Uat("KB-68")
#[test]
fn a_screen_reader_hears_the_letter_as_following_shift_shows_it() {
    let l = layout(&format!(
        r#"<keyboard xmlns="{NAMESPACE}" id="t" name="t" family="symbols" columns="10">
  <row><key id="q" label="{{case:q}}"/><key id="g" label="{{group:qw}}" letters="qw" alt="1"/></row>
</keyboard>"#
    ));
    let keys = |e: &Env| -> Vec<ExpandedKey> { ok(rows(&l, e))[0].items.iter().map(|i| key(i).clone()).collect() };
    let env = portrait();
    let shown = keys(&env);
    let cased = |c: LetterCase| Env { texts: Texts { letter_case: c, ..env.texts.clone() }, ..portrait() };
    for c in [LetterCase::Lower, LetterCase::Upper] {
        let k = keys(&cased(c));
        let a: Vec<&String> = shown.iter().map(|x| &x.a11y).collect();
        let b_: Vec<&String> = k.iter().map(|x| &x.a11y).collect();
        assert_eq!(a, b_, "{c:?}");
    }
    assert_eq!(Some("Q"), keys(&cased(LetterCase::Upper))[0].label.as_deref());
    assert_eq!("q", shown[0].a11y);
    assert_eq!("Q W, 1", shown[1].a11y);
}

#[test]
fn a_space_with_no_name_is_still_said() {
    let space = KeyAttrs { role: Some("space".into()), ..KeyAttrs::default() };
    // an input method with no name, or a scene built before it is known: TalkBack says "Space", not nothing
    assert_eq!("a11y_key_space", expand::spoken(&space, false, Some(""), None, &Texts::default()));
    // a name not known at all (null): the same
    assert_eq!("a11y_key_space", expand::spoken(&space, false, None, None, &Texts::default()));
}
