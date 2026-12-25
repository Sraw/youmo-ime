//! Kotlin FacadeShotsTest: the shots' asks as facade/shots.json writes them, each environment reading back as itself.
//! Not ported: aTheme30IsMade40ForTheLibrary (the look package, which stays in Kotlin, xplat.md 1.3).
mod common;
use common::{forms, shots, test_data};
use youmo_scene::engine::env::{Env, Input, MarkSettings, Shift, Texts};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::icons::SHORT_TEXT;
use youmo_scene::json::env_json::{self, AT};
use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::parsed::Parsed;
use youmo_scene::rules::key_marks::At;
use youmo_scene::rules::split_keyboard::Dock;
use youmo_scene::scene::KeyState;

// ------------------------------------------------------------------ Kotlin FacadeShots, the JSON written

fn str(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '\n' => o.push_str("\\n"),
            c if c < ' ' => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

// a whole number without its point, as both targets write it
fn num(v: f64) -> String {
    if v == v.floor() && v < 1e15 { (v as i64).to_string() } else { v.to_string() }
}

fn bool(v: bool, default: bool) -> Option<String> {
    (v != default).then(|| v.to_string())
}

fn nullable(v: &Option<String>) -> String {
    v.as_deref().map_or("null".into(), str)
}

fn arr(items: Vec<String>) -> String {
    format!("[{}]", items.join(", "))
}

// members whose value is none are left out
fn obj(members: Vec<(&str, Option<String>)>) -> String {
    let m: Vec<String> = members.into_iter().filter_map(|(k, v)| v.map(|v| format!("{}: {v}", str(k)))).collect();
    format!("{{{}}}", m.join(", "))
}

fn lower<T: std::fmt::Debug>(v: T) -> String {
    str(&format!("{v:?}").to_lowercase())
}

fn dock(v: Dock, default: Dock) -> Option<String> {
    (v != default).then(|| lower(v))
}

fn map(m: &[(String, String)]) -> String {
    obj(m.iter().map(|(k, v)| (k.as_str(), Some(str(v)))).collect())
}

fn input(i: &Input, d: &Input) -> String {
    let s = |v: &Option<String>, dv: &Option<String>| (v != dv).then(|| nullable(v));
    let mut types = i.scheme_types.clone();
    types.sort();
    obj(vec![
        ("ime", s(&i.ime, &d.ime)),
        ("scheme", s(&i.scheme, &d.scheme)),
        ("schemeTypes", (i.scheme_types != d.scheme_types).then(|| arr(types.iter().map(|t| str(t)).collect()))),
        ("table", s(&i.table, &d.table)),
        ("tableExtra", s(&i.table_extra, &d.table_extra)),
        ("roots", bool(i.roots, d.roots)),
        ("field", s(&i.field, &d.field)),
        ("action", s(&i.action, &d.action)),
        ("voice", bool(i.voice, d.voice)),
        ("holdVoice", bool(i.hold_voice, d.hold_voice)),
        ("langKey", bool(i.lang_key, d.lang_key)),
        ("composing", bool(i.composing, d.composing)),
        ("lookingUp", bool(i.looking_up, d.looking_up)),
        ("tableLookUp", bool(i.table_look_up, d.table_look_up)),
        ("pad", s(&i.pad, &d.pad)),
        ("underBackspaceOnTop", bool(i.under_backspace_on_top, d.under_backspace_on_top)),
        ("filterTones", bool(i.filter_tones, d.filter_tones)),
        ("filterKinds", bool(i.filter_kinds, d.filter_kinds)),
        ("filterSingles", bool(i.filter_singles, d.filter_singles)),
        ("filterStrokes", bool(i.filter_strokes, d.filter_strokes)),
    ])
}

fn texts(t: &Texts, d: &Texts) -> String {
    let s = |v: &String, dv: &String| (v != dv).then(|| str(v));
    let m = |v: &[(String, String)], dv: &[(String, String)]| (v != dv).then(|| map(v));
    obj(vec![
        ("imeName", s(&t.ime_name, &d.ime_name)),
        ("comma", s(&t.comma, &d.comma)),
        ("period", s(&t.period, &d.period)),
        ("returnLabel", s(&t.return_label, &d.return_label)),
        ("returnIcon", s(&t.return_icon, &d.return_icon)),
        ("confirm", s(&t.confirm, &d.confirm)),
        ("back", s(&t.back, &d.back)),
        ("keepUppercase", bool(t.keep_uppercase, d.keep_uppercase)),
        ("letterCase", (t.letter_case != d.letter_case).then(|| lower(t.letter_case))),
        ("alts", (t.alts != d.alts).then(|| t.alts.as_deref().map_or("null".into(), map))),
        ("punctuation", m(&t.punctuation, &d.punctuation)),
        ("nineLetters", m(&t.nine_letters, &d.nine_letters)),
        ("other", m(&t.other, &d.other)),
        ("a11yGrouped", s(&t.a11y_grouped, &d.a11y_grouped)),
        ("a11ySpace", s(&t.a11y_space, &d.a11y_space)),
    ])
}

fn marks(m: &MarkSettings, d: &MarkSettings) -> String {
    let at = |v: At, dv: At| (v != dv).then(|| str(AT.iter().find(|(_, a)| *a == v).expect("an AT").0));
    let shortcuts = m.shortcuts.iter().map(|(k, v)| {
        let o = match v {
            MarkContent::Icon(n) => obj(vec![("icon", Some(str(n)))]),
            MarkContent::Text { text, shorter, shortest, sign, named } => obj(vec![
                ("text", Some(str(text))),
                ("shorter", shorter.as_deref().map(str)),
                ("shortest", shortest.as_deref().map(str)),
                ("sign", (sign != SHORT_TEXT).then(|| str(sign))),
                ("named", bool(*named, sign != SHORT_TEXT)),
            ]),
            MarkContent::Symbol(t) => obj(vec![("symbol", Some(str(t)))]),
            MarkContent::Empty => obj(vec![]),
        };
        (k.as_str(), Some(o))
    });
    obj(vec![
        ("upAt", at(m.up_at, d.up_at)),
        ("downAt", at(m.down_at, d.down_at)),
        ("symbols", bool(m.symbols, d.symbols)),
        ("charShortcuts", bool(m.char_shortcuts, d.char_shortcuts)),
        ("upOn", bool(m.up_on, d.up_on)),
        ("downOn", bool(m.down_on, d.down_on)),
        ("firstUp", bool(m.first_up, d.first_up)),
        ("shortcuts", (m.shortcuts != d.shortcuts).then(|| obj(shortcuts.collect()))),
    ])
}

/// Kotlin `FacadeShots.env`: [env] as EnvJson reads it, only what is not the default.
fn env(env: &Env) -> String {
    let d = Env::new(env.width, env.height, env.density);
    let states = env.states.iter().map(|(k, v)| {
        let mut x: Vec<&str> = v.iter().map(|s| s.xml()).collect();
        x.sort();
        (k.as_str(), Some(arr(x.into_iter().map(str).collect())))
    });
    let scroll = env.scroll_items.as_ref().map(|lists| {
        obj(lists
            .iter()
            .map(|(id, items)| {
                let items = items.iter().map(|it| match it {
                    ScrollItem::Text { text, as_is } => {
                        obj(vec![("text", Some(str(text))), ("asIs", bool(*as_is, false))])
                    }
                    ScrollItem::Command(k) => obj(vec![("command", Some(str(k)))]),
                    ScrollItem::Variables(t) => panic!("{t}"),
                });
                (id.as_str(), Some(arr(items.collect())))
            })
            .collect())
    });
    obj(vec![
        ("width", Some(num(env.width))),
        ("height", Some(num(env.height))),
        ("density", Some(num(env.density))),
        ("landscape", bool(env.landscape, d.landscape)),
        ("compact", bool(env.compact, d.compact)),
        ("floating", (env.floating != d.floating).then(|| env.floating.map_or("null".into(), num))),
        ("split", bool(env.split, d.split)),
        ("oneHanded", dock(env.one_handed, d.one_handed)),
        ("dock", dock(env.dock, d.dock)),
        ("dark", bool(env.dark, d.dark)),
        ("flat", bool(env.flat, d.flat)),
        ("input", (env.input != d.input).then(|| input(&env.input, &d.input))),
        ("shift", (env.shift != d.shift).then(|| lower(env.shift))),
        ("texts", (env.texts != d.texts).then(|| texts(&env.texts, &d.texts))),
        ("marks", (env.marks != d.marks).then(|| marks(&env.marks, &d.marks))),
        ("states", (env.states != d.states).then(|| obj(states.collect()))),
        ("board", (env.board != d.board).then(|| nullable(&env.board))),
        (
            "typed",
            (env.typed != d.typed).then(|| {
                env.typed.as_ref().map_or("null".into(), |t| {
                    let mut t = t.clone();
                    t.sort();
                    arr(t.iter().map(|x| str(x)).collect())
                })
            }),
        ),
        ("scrollItems", scroll),
    ])
}

/// Kotlin `FacadeShots.request`: the popup asks of snapshots.rs's popup_text as the library's buildPopup takes them.
fn request(ask: &str, env: &Env) -> String {
    let s = |v: &str| Some(str(v));
    let ints = |v: &[i32]| Some(arr(v.iter().map(|i| i.to_string()).collect()));
    match ask {
        "preview-symbol" | "preview-words" => obj(vec![
            ("kind", s("preview")),
            ("text", s(if ask == "preview-symbol" { "g" } else { "快速输入" })),
            ("keyWidth", Some(num(36.0 * env.density))),
            ("size", (ask == "preview-words").then(|| str("words"))),
        ]),
        "keys" => obj(vec![
            ("kind", s("keys")),
            ("labels", Some(arr(["a", "b", "c", "d", "e", "f", "g"].into_iter().map(str).collect()))),
            (
                "rows",
                Some(arr(vec![
                    arr(["2", "0", "1", "3"].map(String::from).to_vec()),
                    arr(["6", "4", "5", "-1"].map(String::from).to_vec()),
                ])),
            ),
            ("columns", Some("4".into())),
            ("room", Some(num(env.width))),
            ("selected", Some("0".into())),
        ]),
        "menu-icons" => obj(vec![
            ("kind", s("menu")),
            (
                "cells",
                Some(arr(["select-all", "cut", "copy", "paste", "undo"]
                    .into_iter()
                    .map(|c| obj(vec![("label", s(c)), ("icon", s(c))]))
                    .collect())),
            ),
            ("order", ints(&[0, 1, 2, 3, 4])),
            ("selected", Some("2".into())),
            ("disabled", ints(&[4])),
        ]),
        "menu-words" => obj(vec![
            ("kind", s("menu")),
            ("cells", Some(arr(["关", "拼音", "注音符号"].into_iter().map(|c| obj(vec![("label", s(c))])).collect()))),
            ("order", ints(&[1, 0, 2])),
            ("selected", Some("0".into())),
            ("disabled", ints(&[])),
        ]),
        _ => panic!("no ask {ask}"),
    }
}

/// Kotlin `Shots.popups`: name, ask, environment (snapshots.rs's every_popup).
fn popups() -> Vec<(String, &'static str, Env)> {
    let all = forms::all();
    let mut out = Vec::new();
    for form in ["block", "flat", "floating"] {
        let env = forms::form(form);
        for ask in ["preview-symbol", "preview-words", "keys", "menu-icons", "menu-words"] {
            out.push((format!("popup-{ask}-{form}"), ask, env.clone()));
        }
    }
    for name in ["preview-bubble", "preview-bubble-large-up", "preview-path", "keys-selected-border"] {
        let ask = if name.starts_with("keys") { "keys" } else { "preview-symbol" };
        out.push((format!("popup-{name}-block"), ask, all[0].1.clone()));
    }
    out
}

// the file's theme member of a line: the Rust shots hold the theme read, not its source (snapshots.rs's
// the_facade_shots_read_and_draw_the_same holds each source to its drawing)
fn theme_of(line: &str) -> &str {
    let from = line.find("\"theme\": ").expect("a theme") + "\"theme\": ".len();
    let to = line.find(", \"env\": ").expect("an env");
    &line[from..to]
}

fn name_of(line: &str) -> &str {
    let from = "{\"name\": \"".len();
    &line[from..from + line[from..].find('"').expect("a name")]
}

// contract: the files web/theme-maker/test/engine.test.mjs reads (shots.json), each shot's environment as written here
#[test]
fn the_shots_are_written_for_the_library() {
    let text = test_data("facade/shots.json");
    let lines: Vec<&str> = text.lines().collect();
    let split = lines.iter().position(|l| *l == "\"popups\": [").expect("popups");
    assert_eq!(["{", "\"shots\": ["], lines[..2]);
    assert_eq!(["],", "\"popups\": ["], lines[split - 1..=split]);
    assert_eq!(["]", "}"], lines[lines.len() - 2..]);
    let drawn = shots::drawn();
    let shot_lines = &lines[2..split - 1];
    assert_eq!(83, shot_lines.len());
    // Shots.all is the forms' few and every states', looks' and shapes' shot, in Shots.drawn's order
    let mut at = 0;
    for (i, line) in shot_lines.iter().enumerate() {
        let line = line.strip_suffix(',').unwrap_or(line);
        let name = name_of(line);
        let k = at
            + drawn[at..].iter().position(|d| d.0 == name).unwrap_or_else(|| panic!("{name} in Shots.drawn's order"));
        at = k + 1;
        let (_, board, e, _) = &drawn[k];
        let want = obj(vec![
            ("name", Some(str(name))),
            ("board", Some(str(board))),
            ("theme", Some(theme_of(line).to_string())),
            ("env", Some(env(e))),
        ]);
        assert_eq!(line, want, "shot {i}: {name}");
    }
    let named: Vec<&str> = shot_lines.iter().map(|l| name_of(l)).collect();
    for (n, ..) in shots::states().into_iter().chain(shots::looks()).chain(shots::shapes()) {
        assert!(named.contains(&n), "{n} written");
    }
    let popup_lines = &lines[split + 1..lines.len() - 2];
    let popups = popups();
    assert_eq!(popups.len(), popup_lines.len());
    for ((name, ask, e), line) in popups.iter().zip(popup_lines) {
        let line = line.strip_suffix(',').unwrap_or(line);
        let want = obj(vec![
            ("name", Some(str(name))),
            ("theme", Some(theme_of(line).to_string())),
            ("env", Some(env(e))),
            ("request", Some(request(ask, e))),
        ]);
        assert_eq!(line, want, "{name}");
    }
}

// each environment as written reads back as itself: what the library builds in is the shot's
#[test]
fn every_environment_reads_back_as_itself() {
    let envs =
        shots::drawn().into_iter().map(|(n, _, e, _)| (n, e)).chain(popups().into_iter().map(|(n, _, e)| (n, e)));
    let wrong: Vec<String> = envs
        .filter(|(_, e)| !matches!(env_json::read(&env(e)), Parsed::Ok { ref value, .. } if value == e))
        .map(|(n, _)| n)
        .collect();
    assert!(wrong.is_empty(), "read back otherwise: {wrong:?}");
}

fn pairs(p: &[(&str, &str)]) -> Vec<(String, String)> {
    p.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect()
}

#[test]
fn an_environment_with_every_member_reads_back_as_itself() {
    let mut e = Env::new(787.5, 612.0, 2.625);
    e.landscape = true;
    e.compact = true;
    e.floating = Some(0.85);
    e.split = true;
    e.one_handed = Dock::Left;
    e.dock = Dock::Full;
    e.dark = true;
    e.flat = true;
    e.input = Input {
        ime: Some("table".into()),
        scheme: Some("Ziranma".into()),
        scheme_types: vec!["semicolon".into()],
        table: Some("wbx".into()),
        table_extra: Some("x".into()),
        roots: true,
        field: None,
        action: Some("send".into()),
        voice: true,
        hold_voice: true,
        lang_key: false,
        composing: true,
        looking_up: true,
        table_look_up: true,
        pad: Some("full".into()),
        under_backspace_on_top: true,
        filter_tones: true,
        filter_kinds: true,
        filter_singles: true,
        filter_strokes: true,
    };
    e.shift = Shift::Lock;
    e.texts = Texts {
        ime_name: "拼音".into(),
        comma: "，".into(),
        period: "。".into(),
        return_label: "换行".into(),
        return_icon: "send".into(),
        confirm: "OK".into(),
        back: "Back".into(),
        keep_uppercase: true,
        letter_case: youmo_scene::engine::env::LetterCase::Upper,
        alts: Some(pairs(&[("full/q", "1")])),
        punctuation: pairs(&[(",", "，")]),
        nine_letters: pairs(&[("2", "abc")]),
        other: pairs(&[("root:g", "王\n一")]),
        a11y_grouped: "%1$s；%2$s".into(),
        a11y_space: "空格 %1$s".into(),
    };
    e.marks = MarkSettings {
        up_at: At::BottomLeft,
        down_at: At::None,
        symbols: false,
        char_shortcuts: false,
        up_on: false,
        down_on: false,
        first_up: false,
        shortcuts: vec![
            ("fn/copy:up".into(), MarkContent::Icon("copy".into())),
            ("fn/paste:down".into(), MarkContent::text("粘\"贴\\", None, None)),
            ("full/q:up".into(), MarkContent::Symbol("1".into())),
            ("full/q:down".into(), MarkContent::Symbol("q".into())),
            ("full/w:up".into(), MarkContent::Empty),
            (
                "full/e:up".into(),
                MarkContent::Text {
                    text: "我的邮箱".into(),
                    shorter: Some("邮箱".into()),
                    shortest: None,
                    sign: SHORT_TEXT.into(),
                    named: true,
                },
            ),
            ("full/r:up".into(), MarkContent::text("复制", None, Some("copy".into()))),
        ],
        ..MarkSettings::default()
    };
    e.states = vec![
        ("reading".into(), [KeyState::On].into_iter().collect()),
        ("lock".into(), [KeyState::Locked, KeyState::Disabled].into_iter().collect()),
    ];
    e.board = Some("qwerty".into());
    e.typed = Some(vec!["letters".into()]);
    e.scroll_items = Some(vec![
        (
            "nine".into(),
            vec![
                ScrollItem::Text { text: "，".into(), as_is: false },
                ScrollItem::Text { text: "#".into(), as_is: true },
                ScrollItem::Command("copy".into()),
            ],
        ),
        ("url".into(), vec![]),
    ]);
    match env_json::read(&env(&e)) {
        Parsed::Ok { value, .. } => assert_eq!(e, value),
        Parsed::Failed(p) => panic!("{p:?}"),
    }
}

fn failed(source: &str) -> bool {
    matches!(env_json::read(source), Parsed::Failed(_))
}

fn one_problem(source: &str) -> (i32, String) {
    match env_json::read(source) {
        Parsed::Failed(p) if p.len() == 1 => (p[0].line, p[0].message.clone()),
        p => panic!("{p:?}"),
    }
}

#[test]
fn a_wrong_member_is_a_problem_with_its_line() {
    assert_eq!(2, one_problem("{\"width\": 1, \"height\": 2, \"density\": 1,\n\"shift\": \"twice\"}").0);
    let unknown = one_problem("{\"width\": 1, \"height\": 2, \"density\": 1, \"input\": {\"imee\": \"x\"}}");
    assert!(unknown.1.contains("imee"), "{unknown:?}");
    assert!(failed("{\"width\": 0, \"height\": 2, \"density\": 1}"));
    assert!(failed("{\"height\": 2, \"density\": 1}"));
    assert!(failed("[1]"));
    assert!(failed(
        "{\"width\": 1, \"height\": 2, \"density\": 1, \"marks\": {\"shortcuts\": {\"a:up\": {\"icon\": \"x\", \"text\": \"y\"}}}}"
    ));
    assert!(failed(
        "{\"width\": 1, \"height\": 2, \"density\": 1, \"marks\": {\"shortcuts\": {\"a:up\": {\"corner\": false}}}}"
    ));
    assert!(failed("{\"width\": 1, \"height\": 2, \"density\": 1, \"states\": {\"a\": [\"pressed-ish\"]}}"));
    assert!(failed("{\"width\": \"1\", \"height\": 2, \"density\": 1}"));
    assert!(failed("{\"width\": 1, \"height\": 2, \"density\": 1, \"dark\": 1}"));
    assert!(failed("{"));
    let blank = one_problem("{\"width\": 1, \"height\": 2, \"density\": 1, \"scrollItems\": {\"nine\": [\n{}]}}");
    assert!(blank.0 == 2 && blank.1.contains("command"), "{blank:?}");
}
