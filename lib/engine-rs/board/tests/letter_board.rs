// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! parity/keys/letter-board.tsv: each press and what it sends. The app's `LetterBoardParityTest` holds its own keyboards
//! to the same file, so the same taps are the same codes (whose candidates the engine's golden files hold).

use youmo_board::im_keyboards::Layout;
use youmo_board::letter_board::{Face, LetterBoard, Now, Sent, chaizi_key, chaizi_pick, marked, ones_marks};
use youmo_engine::runtime::im;
use youmo_scene::layout::model::{Fragment, Layout as KeysLayout};
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;

const GOLDEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/keys/letter-board.tsv");
const K17: &str = include_str!("../../../keyboard-scene/src/commonTest/data/k17.xml");

fn read<T>(p: Parsed<T>) -> T {
    match p {
        Parsed::Ok { value, .. } => value,
        _ => panic!("a layout that does not read"),
    }
}

fn layout(text: &str) -> KeysLayout {
    read(reader::layout(text))
}

fn fragments() -> Vec<(String, Fragment)> {
    let bottom = youmo_scene::built_in::layout("grouped-bottom").expect("the bottom row");
    vec![("grouped-bottom".into(), read(reader::fragment(bottom)))]
}

fn board(kind: Layout, semicolon: bool, tap_ms: i64) -> LetterBoard {
    let file = match kind {
        Layout::Pinyin14 | Layout::Shuangpin14 | Layout::Table14 => "k14",
        Layout::Pinyin18 | Layout::Shuangpin18 | Layout::Table18 => "k18",
        _ => "nine",
    };
    let drawn = layout(youmo_scene::built_in::layout(file).expect("a layout"));
    let (board, refused) = LetterBoard::new(kind, semicolon, tap_ms, Some((&drawn, &fragments()))).expect("a board");
    assert!(!refused);
    board
}

fn said(sent: Option<Sent>) -> String {
    match sent {
        None => "-".into(),
        Some(Sent::Key(c)) => format!("U+{:04X}", c as u32),
        Some(Sent::Commit { text, replacing }) => format!("{text}<{replacing}"),
    }
}

fn groups(out: &mut String, name: &str, b: &mut LetterBoard, letters: &str) {
    for group in letters.split(',') {
        let face = Face { letters: group, ..Face::default() };
        for at in ["-", "0 0", "0.2 0.9", "0.5 0.5", "0.53 0.1", "0.9 0.3", "1 1"] {
            let place = at.split_once(' ').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap()));
            let sent = said(b.press(face, place, Now::default()));
            *out += &format!("group\t{name}\t{group}\t{at}\t{sent}\n");
        }
    }
}

const G14: &str = "qw,er,ty,ui,op,as,df,gh,jk,l,zx,cv,bn,m";
const G18: &str = "q,we,rt,y,u,io,p,a,sd,fg,h,jk,l;,z,xc,v,bn,m";

/// A digit (`=a` a long press's letter, `R` the run ended), its time, and the flags it is pressed with: composing,
/// spells, upper.
const RUNS: [&str; 10] = [
    "2@0 2@300 2@900 2@1000 3@1100 0@1200 1@1300",
    "2@0c 2@300c 1@350c 7@500c 7@600c 7@700c 7@800c 7@900c 0@1000c",
    "1@0 1@100 1@200 1@300 1@400 1@1200 2@1300 1@1400",
    "2@0u 2@100 2@200 2@300 3@400u 3@500u 3@2000",
    "4@0s 6@10cs 6@20cs 3@30csu 1@40cs 0@50cs",
    "1@0 2@100c 1@200c 1@300",
    "9@0 9@100 9@200 9@300 9@400",
    "5@0c 5@700c 5@1300c",
    "2@0 R@100 2@200 2@300 =b@400 2@500 2@600",
    "3@0u =e@100 3@200u 3@300 =!@400 3@500 R@550 3@600",
];

fn runs(out: &mut String, name: &str, make: impl Fn() -> LetterBoard) {
    // drawn with the first of its long press
    let ones = if name.contains('~') { ["～", "@", "……"].map(String::from).to_vec() } else { Vec::new() };
    let marks = [(",".to_string(), "，".to_string()), ("?".to_string(), "？".to_string())];
    for run in RUNS {
        let mut b = make();
        let sent: Vec<String> = run
            .split(' ')
            .map(|press| {
                let (send, rest) = press.split_once('@').unwrap();
                let flags = rest.trim_start_matches(|c: char| c.is_ascii_digit());
                let now = Now {
                    time: rest[..rest.len() - flags.len()].parse().unwrap(),
                    composing: flags.contains('c'),
                    nine_one: &ones,
                    marks: if name.starts_with("EnglishNine") { &[] } else { &marks },
                    upper: flags.contains('u'),
                    spells: flags.contains('s'),
                };
                let sent = match send.strip_prefix('=') {
                    Some(c) => said(b.picked(c.parse().unwrap(), now)),
                    None if send == "R" => {
                        b.reset();
                        "R".into()
                    }
                    None => said(b.press(Face { send, label: &ones.concat(), ..Face::default() }, None, now)),
                };
                let started = if send != "R" && b.started() { "*" } else { "" };
                // what the key pressed again would type, for its bubble
                let next = b.peek(send, now.time + 100).map(|c| format!("?{c}")).unwrap_or_default();
                format!("{sent}{started}{next}")
            })
            .collect();
        *out += &format!("run\t{name}\t{run}\t{}\n", sent.join(" "));
    }
}

fn picks(out: &mut String, name: &str, b: &mut LetterBoard) {
    for c in ['a', 'U', 'u', 'Z', '3', '!', 'ㄉ', 'ㄦ', '˙'] {
        for spells in if name == "EnglishNine" { &[false, true][..] } else { &[false] } {
            let sent = said(b.picked(c, Now { spells: *spells, ..Now::default() }));
            *out += &format!("pick\t{name}\t{c}\t{}\t{sent}\n", if *spells { "s" } else { "-" });
        }
    }
}

fn zhuyin(out: &mut String, name: &str, kind: Layout, file: &str) {
    let mut b = board(kind, false, 0);
    let text = youmo_scene::built_in::layout(file).expect("a layout");
    for key in text.split("<key").skip(1) {
        let (send, label) = (attr(key, "send"), attr(key, "label"));
        if !send.starts_with("action:") {
            continue;
        }
        for composing in [false, true] {
            let sent = said(b.press(
                Face { send: &send, label: &label, ..Face::default() },
                None,
                Now { composing, ..Now::default() },
            ));
            *out += &format!("zhuyin\t{name}\t{send}\t{label}\t{}\t{sent}\n", if composing { "c" } else { "-" });
        }
    }
}

// a key's attribute as the file has it
fn attr(key: &str, name: &str) -> String {
    key.split_once(&format!(" {name}=\"")).map(|(_, v)| v.split('"').next().unwrap().to_string()).unwrap_or_default()
}

// 二笔, whose table reads the marks: each key while something is typed, and those of its code with nothing typed
fn tables(out: &mut String, name: &str, kind: Layout, file: &str) {
    let mut b = board(kind, false, 0);
    b.set_table_keys(";,.");
    let text = youmo_scene::built_in::layout(file).expect("a layout");
    for key in text.split("<key ").skip(1) {
        let key = format!(" {}", key.split('>').next().unwrap());
        let (id, send, letters) = (attr(&key, "id"), attr(&key, "send"), attr(&key, "letters"));
        let digit = send.len() == 1 && send.as_bytes()[0].is_ascii_digit();
        let code = !letters.is_empty() || matches!(send.as_str(), ";" | "," | "." | "code:U+F0104");
        for composing in [false, true] {
            // 拼 lit sends what it does unlit
            if id == "lookup-on" || !(code || digit && (composing || !matches!(send.as_str(), "0" | "1"))) {
                continue;
            }
            let face = Face { id: &id, send: &send, letters: &letters, ..Face::default() };
            let sent = said(b.press(face, Some((0.5, 0.5)), Now { composing, ..Now::default() }));
            *out += &format!("table\t{name}\t{id}\t{}\t{sent}\n", if composing { "c" } else { "-" });
        }
    }
    for c in ['a', 'U'] {
        *out += &format!("table-pick\t{name}\t{c}\t{}\n", said(b.picked(c, Now::default())));
    }
}

// each key's character for the taps between neighbours
fn typing(out: &mut String, name: &str, b: &LetterBoard, text: &str) {
    let mut keys: Vec<String> = text
        .split("<key ")
        .skip(1)
        .filter_map(|key| {
            let key = format!(" {}", key.split('>').next().unwrap());
            let (id, send, label) = (attr(&key, "id"), attr(&key, "send"), attr(&key, "label"));
            let letters = attr(&key, "letters").replace(' ', "");
            let c = b.typing_char(Face { id: &id, send: &send, label: &label, letters: &letters })?;
            Some(format!("{id}=U+{:04X}", c as u32))
        })
        .collect();
    keys.sort();
    keys.dedup();
    *out += &format!("typing\t{name}\t{}\n", keys.join(" "));
}

#[test]
fn every_press_sends_what_androids_does() {
    let mut out = String::new();
    groups(&mut out, "Pinyin14", &mut board(Layout::Pinyin14, false, 0), G14);
    groups(&mut out, "Pinyin18", &mut board(Layout::Pinyin18, false, 0), G18);
    groups(&mut out, "Shuangpin14", &mut board(Layout::Shuangpin14, false, 0), G14);
    groups(&mut out, "Shuangpin18", &mut board(Layout::Shuangpin18, true, 0), G18);
    let k17 = layout(K17);
    let (mut own, refused) = LetterBoard::new(Layout::Pinyin14, false, 0, Some((&k17, &fragments()))).unwrap();
    assert!(!refused);
    let written = own.own().expect("groups of its own").join(",");
    out += &format!("own\t{written}\n");
    groups(&mut out, "Own", &mut own, &written.replace(' ', ""));
    for (name, tap_ms) in [("PinyinNine", 0), ("PinyinNine+400", 400), ("PinyinNine~+400", 400)] {
        runs(&mut out, name, || board(Layout::PinyinNine, false, tap_ms));
    }
    runs(&mut out, "ShuangpinNine", || board(Layout::ShuangpinNine, false, 0));
    runs(&mut out, "ShuangpinNine;", || board(Layout::ShuangpinNine, true, 0));
    for (name, tap_ms) in [("EnglishNine", 0), ("EnglishNine+400", 400), ("EnglishNine~+400", 400)] {
        runs(&mut out, name, || board(Layout::EnglishNine, false, tap_ms));
    }
    for (name, kind) in [
        ("Pinyin14", Layout::Pinyin14),
        ("Pinyin18", Layout::Pinyin18),
        ("Shuangpin14", Layout::Shuangpin14),
        ("Shuangpin18", Layout::Shuangpin18),
        ("PinyinNine", Layout::PinyinNine),
        ("ShuangpinNine", Layout::ShuangpinNine),
        ("EnglishNine", Layout::EnglishNine),
        ("ZhuyinNine", Layout::ZhuyinNine),
        ("ZhuyinFull", Layout::ZhuyinFull),
    ] {
        picks(&mut out, name, &mut board(kind, false, 0));
    }
    picks(&mut out, "Own", &mut own);
    zhuyin(&mut out, "ZhuyinNine", Layout::ZhuyinNine, "zhuyin-nine");
    zhuyin(&mut out, "ZhuyinFull", Layout::ZhuyinFull, "zhuyin");
    for (name, kind, file) in [
        ("Table18", Layout::Table18, "k18"),
        ("Table14", Layout::Table14, "k14"),
        ("TableNine", Layout::TableNine, "nine"),
    ] {
        tables(&mut out, name, kind, file);
        typing(&mut out, name, &board(kind, false, 0), youmo_scene::built_in::layout(file).expect("a layout"));
    }
    for (name, kind, file) in [
        ("Pinyin14", Layout::Pinyin14, "k14"),
        ("Pinyin18", Layout::Pinyin18, "k18"),
        ("Shuangpin14", Layout::Shuangpin14, "k14"),
        ("Shuangpin18", Layout::Shuangpin18, "k18"),
        ("PinyinNine", Layout::PinyinNine, "nine"),
        ("ShuangpinNine", Layout::ShuangpinNine, "nine"),
        ("EnglishNine", Layout::EnglishNine, "nine"),
        ("ZhuyinNine", Layout::ZhuyinNine, "zhuyin-nine"),
        ("ZhuyinFull", Layout::ZhuyinFull, "zhuyin"),
    ] {
        typing(&mut out, name, &board(kind, false, 0), youmo_scene::built_in::layout(file).expect("a layout"));
    }
    youmo_golden::hold(GOLDEN, &out);
}

#[test]
fn the_built_in_keys_undrawn_send_what_they_do_drawn() {
    for (kind, letters) in
        [(Layout::Pinyin14, G14), (Layout::Pinyin18, G18), (Layout::Shuangpin14, G14), (Layout::Shuangpin18, G18)]
    {
        let (mut drawn, mut undrawn) = (String::new(), String::new());
        groups(&mut drawn, "", &mut board(kind, true, 0), letters);
        groups(&mut undrawn, "", &mut LetterBoard::new(kind, true, 0, None).unwrap().0, letters);
        assert_eq!(drawn, undrawn, "{kind:?}");
    }
}

// 双拼's codes are its own, a leaning key's with where it was tapped: after a switch pinyin never reads one still on its way
// @Uat("SP-111")
#[test]
fn a_layouts_own_groups_send_shuangpin_its_own_codes() {
    use youmo_engine::pinyin::place;
    use youmo_engine::runtime::keyboard::{SHUANGPIN_OWN, SHUANGPIN_PLACES, chaizi_session, untapped};
    let k17 = layout(K17);
    for kind in [Layout::Shuangpin14, Layout::Shuangpin18] {
        let (mut b, refused) = LetterBoard::new(kind, false, 0, Some((&k17, &fragments()))).unwrap();
        assert!(!refused);
        let written = b.own().expect("groups of its own").to_vec();
        for (n, group) in written.iter().map(|g| g.replace(' ', "")).enumerate() {
            let mut press = |at| match b.press(Face { letters: &group, ..Face::default() }, at, Now::default()) {
                Some(Sent::Key(c)) => c as i32,
                other => panic!("{group}: {other:?}"),
            };
            let alone = SHUANGPIN_OWN.0 + n as i32;
            assert_eq!(press(None), alone, "{group}");
            let tapped = press(Some((0.125, 0.5)));
            if group == "abc" {
                assert_eq!(tapped, alone, "lean=off");
            } else {
                assert!(SHUANGPIN_PLACES.has(tapped), "{group}");
                assert_eq!(untapped(tapped), (0xF840 + n as u16, place(0.125, 0.5)), "{group}");
            }
        }
        let Some(Sent::Key(u)) = b.picked('U', Now::default()) else { panic!("U") };
        assert_eq!(chaizi_session(u as i32), im::SHUANGPIN_KEYS_OWN);
        assert_eq!(chaizi_key(im::SHUANGPIN, kind, true, true), Some(u as i32));
    }
}

// @Uat("SP-126")
#[test]
fn shuangpins_nine_keys_send_where_across_the_digit_the_tap_fell() {
    use youmo_engine::runtime::keyboard::untapped;
    let mut b = board(Layout::ShuangpinNine, false, 0);
    let mut press = |at| match b.press(Face { send: "9", ..Face::default() }, at, Now::default()) {
        Some(Sent::Key(c)) => c as i32,
        other => panic!("{other:?}"),
    };
    assert_eq!(untapped(press(Some((0.75, 0.1)))), (0xF8FB, 0.75));
    assert_eq!(press(None), 0xF8FB);
    assert_eq!(press(Some((f32::NAN, 0.5))), 0xF8FB);
}

#[test]
fn groups_of_another_keyboard_are_refused() {
    let k17 = layout(K17);
    // 微软's ; is on none of its keys
    let (b, refused) = LetterBoard::new(Layout::Shuangpin14, true, 0, Some((&k17, &fragments()))).unwrap();
    assert!(refused && b.own().is_none());
    assert!(LetterBoard::new(Layout::Text, false, 0, None).is_none());
}

#[test]
fn a_run_of_taps_shows_the_letter_to_come_and_ends_where_told() {
    let mut b = board(Layout::EnglishNine, false, 0);
    let two = |time, upper| (Face { send: "2", ..Face::default() }, Now { time, upper, ..Now::default() });
    let (face, now) = two(0, true);
    assert_eq!(b.press(face, None, now), Some(Sent::Commit { text: "A".into(), replacing: "".into() }));
    assert!(b.started());
    assert_eq!(b.peek("2", 100).as_deref(), Some("B"));
    let (face, now) = two(100, false);
    assert_eq!(b.press(face, None, now), Some(Sent::Commit { text: "B".into(), replacing: "A".into() }));
    assert!(!b.started());
    b.reset();
    assert_eq!(b.peek("2", 150), None);
    assert_eq!(
        b.press(face, None, Now { time: 150, ..now }),
        Some(Sent::Commit { text: "a".into(), replacing: "".into() })
    );
}

#[test]
fn a_typing_key_is_filed_by_what_its_session_reads() {
    let face = |send, label, letters| Face { id: "", send, label, letters };
    let of = |kind, f| board(kind, false, 0).typing_char(f).map(|c| c as u32);
    assert_eq!(of(Layout::Pinyin18, face("", "", "we")), Some(0xF8C0 + 22));
    assert_eq!(of(Layout::Shuangpin14, face("", "", "qw")), Some(0xF8DA + 16));
    assert_eq!(of(Layout::ShuangpinNine, face("3", "", "")), Some(0xF8F5));
    assert_eq!(of(Layout::EnglishNine, face("3", "", "")), Some('3' as u32));
    assert_eq!(of(Layout::EnglishNine, face("1", "", "")), None);
    assert_eq!(of(Layout::ZhuyinFull, face("action:zhuyin", "ㄆ", "")), Some(0xF881));
    assert_eq!(of(Layout::ZhuyinFull, face("action:tone-3", "ˇ", "")), None);
    assert_eq!(of(Layout::ZhuyinNine, face("action:zhuyin", "ㄅㄉㄚ", "")), Some(0xF880 + 37));
}

#[test]
fn a_stacked_key_is_marked_with_its_character() {
    // QW as a layout stacks it, and ER as the app has it
    let drawn = youmo_scene::built_in::layout("k14").unwrap().replace("letters=\"qw\"", "letters=\"q w\"");
    let (b, refused) =
        LetterBoard::new(Layout::Shuangpin14, false, 0, Some((&layout(&drawn), &fragments()))).expect("a board");
    assert!(!refused);
    let mark = |letters| b.typing_mark(Face { letters, ..Face::default() });
    let (qw, er) = (mark("qw"), mark("er"));
    assert_eq!(marked(&format!("{qw}{er}")).iter().map(|k| k.1).collect::<Vec<_>>(), [true, false]);
    assert_eq!(b.typing_mark(Face { send: "sym:space", ..Face::default() }), "");
}

#[test]
fn the_nine_keys_type_the_users_letters_and_a_key_left_with_none_its_digit() {
    use youmo_engine::pinyin::NineKeyLetters;
    let mine = NineKeyLetters::parse("abcd,ef,ghi,jkl,mno,pqrs,tuv,wxyz");
    let mut b = board(Layout::EnglishNine, false, 0);
    b.set_nine_letters(&mine);
    let two = |time| (Face { send: "2", ..Face::default() }, Now { time, ..Now::default() });
    for (t, letter) in [(0, "a"), (10, "b"), (20, "c"), (30, "d")] {
        let (face, now) = two(t);
        let Some(Sent::Commit { text, .. }) = b.press(face, None, now) else { panic!("a letter") };
        assert_eq!(text, letter);
    }
    let none = NineKeyLetters::parse(",abcdef,ghi,jkl,mno,pqrs,tuv,wxyz");
    b.set_nine_letters(&none);
    let (face, now) = two(5000);
    assert_eq!(b.press(face, None, now), Some(Sent::Key('2')));
    // pinyin's alike; 14 keys keep their own
    let mut p = board(Layout::PinyinNine, false, 0);
    p.set_nine_letters(&none);
    assert_eq!(p.press(face, None, Now { time: 0, ..Now::default() }), Some(Sent::Key('2')));
    assert_eq!(NineKeyLetters::parse("abc,def"), *NineKeyLetters::standard(), "not eight keys: a phone's");
}

// @Uat("KB-391")
#[test]
fn the_chaizi_command_types_what_opens_it_on_each_keyboard() {
    use youmo_engine::runtime::{im, keyboard as codes};
    let key = |name, kind| chaizi_key(name, kind, false, true);
    assert_eq!(key(im::PINYIN, Layout::Text), Some('u' as i32), "full pinyin's u, strokes after it too");
    for kind in [Layout::Text, Layout::Shuangpin17] {
        assert_eq!(key(im::SHUANGPIN, kind), Some('U' as i32));
    }
    let grouped = [
        (im::PINYIN, Layout::Pinyin14),
        (im::PINYIN, Layout::Pinyin18),
        (im::PINYIN, Layout::PinyinNine),
        (im::SHUANGPIN, Layout::Shuangpin14),
        (im::SHUANGPIN, Layout::Shuangpin18),
        (im::SHUANGPIN, Layout::ShuangpinNine),
    ];
    for (name, kind) in grouped {
        let Some(Sent::Key(picked)) = board(kind, false, 0).picked('U', Now::default()) else { panic!("{kind:?}") };
        assert_eq!(key(name, kind), Some(picked as i32), "as a long press's U");
        assert_eq!(codes::chaizi_im(key(name, kind).unwrap()), name);
        assert_eq!(chaizi_key(name, kind, false, false), None, "turned off in the settings");
    }
    assert_eq!(chaizi_key(im::PINYIN, Layout::Text, false, false), None);
    assert_eq!(chaizi_pick(im::PINYIN, "Text", true), Some("u"));
    assert_eq!(chaizi_pick(im::SHUANGPIN, "Shuangpin17", true), Some("U"));
    assert_eq!(chaizi_pick(im::PINYIN, "PinyinNine", true), Some("U"));
    assert_eq!(chaizi_pick(im::WUBI, "Text", true), None);
    for (name, kind) in [
        (im::PINYIN, Layout::ZhuyinNine),
        (im::PINYIN, Layout::ZhuyinFull),
        (im::ENGLISH, Layout::Text),
        (im::ENGLISH, Layout::EnglishNine),
        (im::WUBI, Layout::Text),
        (im::STROKE, Layout::Stroke),
    ] {
        assert_eq!(key(name, kind), None, "{name} {kind:?}");
    }
}

#[test]
fn one_types_what_it_is_drawn_with() {
    let nine_one = ["～", "@"].map(String::from);
    let marks = [(",".to_string(), "，".to_string())];
    assert_eq!(ones_marks("～@", &nine_one, &marks), nine_one);
    assert_eq!(ones_marks("标点", &nine_one, &marks), ["，", ".", "?", "!"], "a layout's own label");
    assert_eq!(ones_marks("", &[], &marks), ["，", ".", "?", "!"]);
    assert_eq!(ones_marks("分词", &nine_one, &marks), nine_one, "tapped before 分词 is off the key");
}

#[test]
fn one_with_a_mark_alone_types_it_at_each_press() {
    let nine_one = ["～".to_string()];
    let mut b = board(Layout::PinyinNine, false, 600);
    for time in [0, 100, 200] {
        let sent = b.press(
            Face { send: "1", label: "～", ..Face::default() },
            None,
            Now { time, nine_one: &nine_one, ..Now::default() },
        );
        assert_eq!(sent, Some(Sent::Commit { text: "～".into(), replacing: String::new() }), "{time}");
    }
}
