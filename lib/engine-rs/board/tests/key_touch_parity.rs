//! What a touch of a key types as Kotlin's ime-core has it (parity/keys/):
//! every built-in key resolved with made-up user lists and slots, its swipes, a scroll column's menu and the space's lines. A
//! key's whole touch is youmo-replay's (`key_swipe_touch`).

mod keys;

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};

use keys::{or_null, said, same};
use youmo_board::glide::Ways;
use youmo_board::key_lists::KeyLists;
use youmo_board::key_output::{KeyOutput, SceneAction};
use youmo_board::key_resolver::{KeyPopup, KeyResolver, KeyState};
use youmo_board::key_swipe::{self, Lift, Outcome, Preview, SwipedKey};
use youmo_board::scroll_list_menu::{Op, ScrollListMenu};
use youmo_board::scroll_list_store::ScrollListStore;
use youmo_board::shortcut::{KeyCommand, KeyShortcut, press_key};
use youmo_board::space_cursor::{Line, LineRush, sendable, to_edge, vertical};
use youmo_board::swipe_slots::{SwipeSlot, SwipeSlots, types_a_char};
use youmo_engine::phrase::{Now, Rate};
use youmo_scene::built_in;
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::default_marks;
use youmo_scene::keys::key_defaults::NodeFacts;
use youmo_scene::keys::scroll_defaults::ScrollItem;
use youmo_scene::keys::{Commit, Form, Item, KeyId, KeyboardVariant};
use youmo_scene::kt::{OMap, oget};
use youmo_scene::layout::model::Popup;
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;
use youmo_scene::rules::key_marks::{At, Spots};

const MINT: &str = include_str!("../../../keyboard-scene/src/commonTest/data/mint-k17/layouts/k18.xml");

fn now(minute: i32) -> Now {
    Now::new(2026, 12, 8, 9 + minute / 60, minute % 60, 7)
}

fn ok<T>(parsed: Parsed<T>) -> T {
    match parsed {
        Parsed::Ok { value, .. } => value,
        _ => panic!("a layout not read"),
    }
}

fn nodes(board: &str) -> Vec<(String, NodeFacts)> {
    let built_in = |name: &str| built_in::layout(name).unwrap();
    let fragments = vec![("grouped-bottom".to_string(), ok(reader::fragment(built_in("grouped-bottom"))))];
    let source = if board == "mint" { MINT } else { built_in(board.trim_end_matches(';')) };
    let mut nodes = default_marks::nodes(&ok(reader::layout(source)), &fragments);
    let items = vec![("x".into(), Some("zz:1".into())), ("y".into(), Some("caps".into()))];
    let popup = Popup { from: "list".into(), preset: None, items, options: Vec::new() };
    let none = NodeFacts { place: -1, ..Default::default() };
    nodes.push(("own/a".into(), NodeFacts { popup: Some(popup), ..none.clone() }));
    nodes.push(("own/l".into(), NodeFacts { letters: Some("l;".into()), place: 2, ..none.clone() }));
    nodes.push(("full/;".into(), NodeFacts { text: Some(";".into()), ..none }));
    nodes
}

fn variant(board: &str) -> KeyboardVariant {
    let form = match board {
        "qwerty" | "luan17" => Form::Full,
        "nine" => Form::Nine,
        "k14" => Form::Grouped14,
        "k18" | "k18;" | "mint" => Form::Grouped18,
        "zhuyin" => Form::ZhuyinFull,
        "zhuyin-nine" => Form::ZhuyinNine,
        "number" => Form::Number,
        _ => Form::Panel,
    };
    KeyboardVariant { semicolon: board == "k18;", ..KeyboardVariant::new(form) }
}

fn ways(bits: i32) -> Ways {
    Ways::vertical(bits & 1 != 0, bits & 2 != 0)
}

fn state(f: &[i32]) -> KeyState {
    let at = |i: i32| {
        [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft, At::Top, At::Bottom, At::None][i as usize]
    };
    let root = |c: char| (c, if "aeiou".contains(c) { String::new() } else { format!("R{c}") });
    let marks = [(".", "。"), (",", "，"), ("?", "？"), ("!", "！"), (":", "："), (";", "；"), ("a", "啊"), ("~", "")];
    let marks: OMap<String, String> = marks.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let texts = [(KeyCommand::SwipeSelect, "滑选"), (KeyCommand::Copy, "复制"), (KeyCommand::StrokeZhe, "")];
    KeyState {
        caps: f[0] == 1,
        roots: (f[1] == 1).then(|| Arc::new(('a'..='y').map(root).collect())),
        punctuation: if f[2] == 1 { Arc::new(marks) } else { Arc::default() },
        letter_corners: f[3] == 1,
        ways: ways(f[4]),
        spots: Spots { symbol: at(f[5]), shortcut: at(f[6]) },
        side_spots: (At::Left, At::Right),
        moment: f[7].into(),
        command_texts: if f[9] == 1 { Arc::new(texts.map(|(c, t)| (c, t.into())).into()) } else { Arc::default() },
        beside_one: Default::default(),
    }
}

#[test]
fn key_resolver_as_kotlin() {
    same("key-resolver", |f| {
        let named = nodes(f[0]);
        let names: Vec<String> = if f[3] == "*" {
            named.iter().map(|n| n.0.clone()).collect()
        } else {
            f[3].split(' ').map(Into::into).collect()
        };
        let minute = Arc::new(AtomicI32::new(0));
        let clock = minute.clone();
        let lists = KeyLists::parse(f[1], true).unwrap_or_default();
        let clock = Box::new(move || now(clock.load(Relaxed)));
        let mut r = KeyResolver::new(variant(f[0]), lists, SwipeSlots::parse(f[2]), named, clock);
        let mut out = Vec::new();
        for spec in &f[4..] {
            let s: Vec<i32> = spec.split(',').map(|n| n.parse().unwrap()).collect();
            minute.store(s[8], Relaxed);
            let state = state(&s);
            let marks = r.marks(&state);
            let readings = r.readings(&state);
            for name in &names {
                let k = r.resolve(&KeyId::of(name), &state);
                minute.fetch_add(1, Relaxed);
                let typed = k.first.as_ref().map(|i| r.output(i, k.first_template.as_deref()));
                out.push(
                    said![
                        name,
                        popup(k.popup.as_ref()),
                        or_null(k.first.as_ref().map(item)),
                        or_null(k.first_shown.as_ref()),
                        swiped(&k.swipe),
                        mark(&k.up_mark),
                        mark(&k.down_mark),
                        or_null(k.corner.as_ref()),
                        or_null(k.first_template.as_ref()),
                        or_null(typed),
                        or_null(k.first.as_ref().and_then(KeyOutput::of).map(|o| output(&o))),
                        or_null(oget(&readings, name.as_str())),
                    ]
                    .join(" "),
                );
            }
            let mut user = marks.user.clone();
            user.sort();
            let m = &marks;
            out.push(format!(
                "{:?} {:?} {} {} {} {} {} [{}]",
                m.up_at,
                m.down_at,
                m.symbols,
                m.char_shortcuts,
                m.up_on,
                m.down_on,
                m.first_up,
                user.join(", ")
            ));
            let drawn = |name: &String, way| mark(oget(&m.shortcuts, &format!("{name}:{way}")).unwrap());
            out.push(names.iter().map(|n| drawn(n, "up") + &drawn(n, "down")).collect::<Vec<_>>().join(" "));
            out.push(format!("{} {}", m.shortcuts.len(), readings.len()));
        }
        out.push((r.rate() != Rate::Still).to_string());
        out.extend(names.iter().map(|name| {
            let e = r.edit(&KeyId::of(name));
            format!("{} {} {}", e.items.join(" "), or_null(e.first), e.user.is_some())
        }));
        let unknown = ["g14/as", "g18/l", "t9/5", "full/x", "own/b"];
        out.extend(names.iter().map(String::as_str).chain(unknown).map(|name| {
            let items = r.default_of(&KeyId::of(name), true).map(|d| d.items());
            or_null(items.map(|items| items.iter().map(item).collect::<Vec<_>>().join(" ")))
        }));
        out
    });
}

fn item(i: &Item) -> String {
    i.text.clone()
        + &match &i.commit {
            Commit::AsKey => String::new(),
            Commit::AsIs => "=".into(),
            Commit::Keypad(digit) => format!("#{digit}"),
            Commit::Action(send) => format!("@{send}"),
        }
}

fn popup(p: Option<&KeyPopup>) -> String {
    match p {
        None => "-".into(),
        Some(KeyPopup::Roots(text)) => format!("roots {text}"),
        Some(KeyPopup::Items { items, labels, in_row, focus, own, templates, .. }) => {
            let items = items.iter().map(item).collect::<Vec<_>>().join(" ");
            let templates = templates.iter().map(|t| or_null(t.as_ref())).collect::<Vec<_>>().join(",");
            format!("{items} {} {in_row} {focus} {own} {templates}", labels.concat())
        }
    }
}

fn output(o: &KeyOutput) -> String {
    match o {
        KeyOutput::Press(text) => format!("press {text}"),
        KeyOutput::Text(text) => format!("text {text}"),
        KeyOutput::Keypad(digit) => format!("keypad {digit}"),
        KeyOutput::Action(a) => format!("action {}", action(Some(a))),
    }
}

fn action(a: Option<&SceneAction>) -> String {
    use SceneAction::*;
    match a {
        None => "null".into(),
        Some(Key(v)) => format!("Key {v}"),
        Some(Sym(v)) => format!("Sym {v}"),
        Some(Layout(v)) => format!("Layout {v}"),
        Some(Picker(v)) => format!("Picker {}", or_null(v.as_ref())),
        Some(Commit(v)) => format!("Commit {v}"),
        Some(Code(v)) => format!("Code {v}"),
        Some(Keypad(v)) => format!("Keypad {v}"),
        Some(Caps { lock }) => format!("Caps {lock}"),
        Some(Shortcut(v)) => format!("Shortcut {v}"),
        Some(EmojiSearch { on }) => format!("EmojiSearch {}", if *on { "on" } else { "off" }),
        Some(Command(v)) => format!("Command {v}"),
        Some(Placeholder(v)) => format!("Placeholder {v}"),
        Some(Group(v)) => format!("Group {v}"),
    }
}

fn swiped(k: &SwipedKey) -> String {
    format!("{} {} {} {}", k.char, slot(&k.up), slot(&k.down), k.has_first)
}

fn slot(s: &SwipeSlot) -> String {
    let label = or_null(s.label());
    match s {
        SwipeSlot::First => "first".into(),
        SwipeSlot::Empty => "none".into(),
        SwipeSlot::Text { text, variables, .. } => format!("text {variables} {label} {text}"),
        SwipeSlot::Command { command, as_text, .. } => format!("command {as_text} {label} {}", command.key()),
        SwipeSlot::Press(c) => press_key(*c),
    }
}

fn shortcut(s: &KeyShortcut) -> String {
    match s {
        KeyShortcut::Command(command) => command.key().into(),
        KeyShortcut::Text { text, variables } => format!("text {variables} {text}"),
        KeyShortcut::Press(c) => press_key(*c),
        KeyShortcut::None => "none".into(),
    }
}

fn mark(m: &MarkContent) -> String {
    match m {
        MarkContent::Symbol(text) => format!("s:{text}"),
        MarkContent::Icon(name) => format!("i:{name}"),
        MarkContent::Text { text, shorter, shortest, sign, named } => {
            let shortest = shortest.as_ref().map(|s| format!(",{s}")).unwrap_or_default();
            format!("t:{text},{},{sign},{named}{shortest}", or_null(shorter.as_ref()))
        }
        MarkContent::Empty => "-".into(),
    }
}

#[test]
fn scene_actions_as_kotlin() {
    same("scene-actions", |f| {
        let commit = match f[1] {
            "0" => Commit::AsKey,
            "1" => Commit::AsIs,
            "2" => Commit::Keypad('5'),
            _ => Commit::Action(f[0].into()),
        };
        let typed = KeyOutput::of(&Item { text: f[0].into(), commit });
        said![action(SceneAction::of(f[0]).as_ref()), or_null(typed.as_ref().map(output))]
    });
}

#[test]
fn key_swipe_as_kotlin() {
    same("key-swipe", |f| {
        let slots = SwipeSlots::parse(f[0]);
        let b: Vec<bool> = f[4..].iter().map(|b| *b == "true").collect();
        let id = KeyId::of(f[1]);
        let id = id.name();
        let key = if f[1].is_empty() {
            SwipedKey::unnamed(slots.orientation(), b[4])
        } else {
            let (up, down) = (slots.resolve(id, true), slots.resolve(id, false));
            let (left, right) = (SwipeSlot::Empty, SwipeSlot::Empty);
            SwipedKey {
                char: types_a_char(id),
                sideways: youmo_board::swipe_editor::sideways(id),
                up,
                down,
                left,
                right,
                has_first: b[4],
            }
        };
        let ways = ways(f[2].parse().unwrap());
        let total_y = f[3].parse().unwrap();
        let lift = Lift { total_y, swiped: b[0], consumed: b[1], cancelled: b[2], ..Lift::default() };
        let outcome = match key_swipe::decide(&key, ways, lift, b[3], &|| now(5)) {
            Outcome::Shortcut(s) => shortcut(&s),
            other => format!("{other:?}"),
        };
        let preview = match key_swipe::preview(&key, ways, (0, total_y), b[3], &|| now(5)) {
            Preview::Shortcut(s) => shortcut(&s),
            other => format!("{other:?}"),
        };
        let own = key_swipe::own_ways(&slots, id, ways);
        said![outcome, preview, format!("{} {}", own.up, own.down)]
    });
}

#[test]
fn scroll_menu_as_kotlin() {
    same("scroll-menu", |f| {
        let mut store = ScrollListStore::parse(f[0]);
        let index: usize = f[2].parse().unwrap();
        let zz = ScrollItem::Text { text: "zz".into(), as_is: false };
        let item = store.get(f[1]).get(index).filter(|_| f[3] == "same").cloned().unwrap_or(zz);
        let menu = ScrollListMenu { list: f[1].into(), index, item };
        let read_only = f[6] == "true";
        let op = [Op::ToFront, Op::Edit, Op::Remove].into_iter().find(|o| format!("{o:?}") == f[5]).unwrap();
        let entries = menu
            .entries(&store, read_only)
            .map(|entries| entries.iter().map(|e| format!("{:?} {}", e.op, e.enabled)).collect::<Vec<_>>().join(" "));
        let undo = menu.change(&mut store, Some(f[4]).filter(|s| !s.is_empty()), op, read_only);
        let changed = store.serialize();
        if f[7] == "2" {
            store.to_front(f[1], 1);
        }
        let undone = undo.as_ref().filter(|u| u.undo(&mut store, f[7] == "1")).map(|_| store.serialize());
        said![or_null(entries), changed, undo.is_some(), or_null(undone)]
    });
}

#[test]
fn space_cursor_as_kotlin() {
    let mut rush = LineRush::default();
    let line = |way: &str| if way == "Up" { Line::Up } else { Line::Down };
    same("space-cursor", |f| {
        let op: Vec<&str> = f[0].split(' ').collect();
        let number = |i: usize| op[i].parse::<i32>().unwrap();
        match op[0] {
            "new" => {
                rush = LineRush::default();
                return said![""];
            }
            "lines" => return said![format!("{:?}", vertical(number(1), op[2] == "true", op[3] == "true"))],
            _ => {}
        }
        let (way, now) = (line(op[1]), number(2).into());
        if op[0] == "sent" {
            rush.sent(way, now, number(3), number(4));
            return said![rush.rushed(way, now)];
        }
        let sides = [f[1], f[2]].map(|s| (s != "-").then(|| s.encode_utf16().collect::<Vec<_>>()));
        let (before, after) = (sides[0].as_deref(), sides[1].as_deref());
        said![
            sendable(way, before, after, number(3)),
            to_edge(way, before, after, number(3), op[4] == "true"),
            rush.rushed(way, now),
            rush.unmoved(way, now, before.map_or(-1, |b| b.len() as i32)),
            rush.unlanded(way, now, before),
        ]
    });
}
