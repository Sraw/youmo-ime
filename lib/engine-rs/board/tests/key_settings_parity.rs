//! What the user set on the keys as Kotlin's ime-core reads, changes, migrates and writes it (parity/keys/).

mod keys;

use keys::{or_null, said, same};
use youmo_board::key_lists::{First, ItemMark, KeyLists, UserList};
use youmo_board::key_lists_migration::{migrate, upgrade};
use youmo_board::mark_text;
use youmo_board::renamed_keys::{self, KeyCopy};
use youmo_board::scroll_list_store::ScrollListStore;
use youmo_board::shortcut::{KeyCommand, KeyShortcuts, clip, press_key, typed};
use youmo_board::swipe_slots::{
    Layer, Migrated, SwipeLayers, SwipeOrientation, SwipeSlot, SwipeSlots, Way, label_of, types_a_char,
};
use youmo_engine::phrase::{Now, Rate};
use youmo_scene::keys::scroll_defaults::{self, ScrollItem};
use youmo_scene::keys::{DefaultList, Form, KeyId, KeyboardVariant, key_defaults};
use youmo_scene::rules::key_marks::At;

fn said_slot(slot: &SwipeSlot) -> String {
    match slot {
        SwipeSlot::First => "first".into(),
        SwipeSlot::Empty => "none".into(),
        SwipeSlot::Text { text, variables, label } => format!("text {variables} {} {text}", or_null(label.as_ref())),
        SwipeSlot::Command { command: c, as_text, label } => {
            let (label, stroke) = (or_null(label.as_ref()), or_null(c.stroke()));
            format!("command {as_text} {label} {} {:?} {stroke} {}", c.key(), c.group(), c.reads_field())
        }
        SwipeSlot::Press(c) => press_key(*c),
    }
}

#[test]
fn commands_in_their_order() {
    for (i, (command, key, ..)) in KeyCommand::ALL.into_iter().enumerate() {
        assert_eq!((command as usize, KeyCommand::of_key(key)), (i, Some(command)));
    }
}

#[test]
fn key_shortcuts_as_kotlin() {
    same("key-shortcuts", |f| {
        let s = KeyShortcuts::parse(f[0]);
        let mut out = said![s.is_empty(), s.names().collect::<Vec<_>>().join(" "), s.serialize()];
        let names = ["full/a", "t9/2", "fn/space.up", "fn/backspace.down", "fn/backspace", "other/b", "g14/op"];
        out.extend(names.map(|n| said_slot(&s.resolve(n).into())));
        out
    });
}

/// KeySettingsParityTest's, by number.
fn slot(i: &str) -> SwipeSlot {
    let command =
        |command, as_text, label: Option<&str>| SwipeSlot::Command { command, as_text, label: label.map(String::from) };
    match i {
        "0" => SwipeSlot::First,
        "1" => SwipeSlot::Empty,
        "2" => SwipeSlot::text("$year\t年".into(), true, Some("年\n".into())),
        "3" => SwipeSlot::text("x y".into(), false, None),
        "4" => command(KeyCommand::Copy, false, None),
        "5" => command(KeyCommand::SelectAll, true, Some("全")),
        _ => command(KeyCommand::StrokeZhe, true, None),
    }
}

#[test]
fn swipe_slots_as_kotlin() {
    same("swipe-slots", |f| {
        let s = SwipeSlots::parse(f[0]);
        let op: Vec<&str> = f[1].split(' ').collect();
        let mut changed = s.clone();
        match op[0] {
            "reset" => changed.reset(&op[1..]),
            "flip" => changed.flip(&op[1..]),
            "flipall" => changed.flip_all(&op[1..]),
            "apply" => changed.apply(SwipeOrientation::of_key(op[1]).unwrap()),
            "copied" => changed.mark_copied(op[1]),
            "all" => changed.set_all(&op[3..], (op[1] != "both").then_some(op[1] == "up"), &slot(op[2])),
            _ => changed.set(op[3], op[1] == "up", slot(op[2])),
        }
        let key = op[op.len() - 1];
        said![
            SwipeSlots::is_later(f[0]),
            s.rate() != Rate::Still,
            s.keys().join(" "),
            s.serialize(),
            changed.serialize(),
            changed == s,
            changed.is_set(key, true),
            said_slot(&changed.resolve(key, true)),
            said_slot(&changed.resolve(key, false)),
            types_a_char(key),
        ]
    });
}

#[test]
fn swipe_slots_four_ways_as_kotlin() {
    same("swipe-slots-ways", |f| {
        let s = SwipeSlots::parse(f[0]);
        let op: Vec<&str> = f[1].split(' ').collect();
        let mut changed = s.clone();
        match op[0] {
            "reset" => changed.reset(&op[1..]),
            "flip" => changed.flip(&op[1..]),
            "flipall" => changed.flip_all(&op[1..]),
            "all" => changed.set_all_ways(&op[3..], Way::of_key(op[1]), &slot(op[2])),
            _ => changed.set_way(op[3], Way::of_key(op[1]).unwrap(), slot(op[2])),
        }
        let key = op[op.len() - 1];
        let mut out = said![
            s.serialize(),
            changed.serialize(),
            changed == s,
            Way::ALL.iter().any(|&w| changed.is_set_way(key, w)),
        ];
        out.extend(Way::ALL.map(|w| said_slot(&changed.resolve_way(key, w))));
        out
    });
}

#[test]
fn swipe_migration_as_kotlin() {
    use Layer::{Off, Shortcut, Symbol};
    let entries = [
        (Shortcut, Symbol),
        (Symbol, Shortcut),
        (Off, Symbol),
        (Symbol, Off),
        (Shortcut, Off),
        (Off, Shortcut),
        (Off, Off),
    ];
    let at = |name: &str| {
        let all = [At::TopRight, At::BottomRight, At::TopLeft, At::BottomLeft, At::Top, At::Bottom, At::None];
        all.into_iter().find(|a| format!("{a:?}") == name).unwrap()
    };
    same("swipe-migration", |f| {
        let shortcuts = KeyShortcuts::parse(f[2]);
        let layers = entries.get(f[0].parse::<usize>().unwrap()).map(|&(up, down)| SwipeLayers { up, down });
        let each = [layers, Some(SwipeLayers::from_legacy(Some(f[5])))].map(|layers| {
            let r = Migrated::of(layers, f[1] == "true", &shortcuts, at(f[3]), at(f[4]));
            said![r.slots.serialize(), r.up, r.down, format!("{:?}", r.up_at), format!("{:?}", r.down_at)]
        });
        each.concat()
    });
}

fn default(i: &str) -> Option<DefaultList> {
    match i {
        "0" => None,
        "1" => key_defaults::function("comma"),
        _ => Some(key_defaults::nine('2', &KeyboardVariant::new(Form::Nine))),
    }
}

/// KeySettingsParityTest's, by number.
fn list(i: &str, default: Option<&DefaultList>) -> Option<UserList> {
    const LONG: &str = "twenty characters xx";
    let literal = |t: &str| First::Literal(t.into());
    Some(match i {
        "0" => return None,
        "1" => UserList::off(),
        "2" => UserList::set(vec![], First::None),
        "3" => {
            let items = default.iter().flat_map(|d| d.items()).map(|i| i.text).collect();
            let first = default.and_then(|d| d.first.as_ref()).map_or(First::None, |f| literal(&f.text));
            UserList::set(items, first)
        }
        "4" => UserList {
            items: ["a", "$year", LONG, "a", "\u{E001}", " "].map(String::from).into(),
            first: literal(LONG),
            marks: vec![(LONG.into(), ItemMark::AsIs), ("$year".into(), ItemMark::Variables)],
            off: false,
        },
        "5" => {
            let mut l = list("3", default)?;
            l.marks = l.items.first().map(|i| (i.clone(), ItemMark::AsIs)).into_iter().collect();
            l
        }
        _ => UserList::set(('a'..='t').map(String::from).collect(), First::Default),
    })
}

#[test]
fn key_lists_as_kotlin() {
    let standard = KeyboardVariant::new(Form::Nine).nine_letters;
    let mut own = standard.clone();
    own[0].1 = "qa".into();
    same("key-lists", |f| {
        let parsed = KeyLists::parse(f[0], true);
        let op: Vec<&str> = f[1].split(' ').collect();
        let s = parsed.clone().unwrap_or_default();
        let id = |name: &str| KeyId(name.into());
        let mut changed = s.clone();
        match op[0] {
            "clear" => changed.clear(),
            "copied" => changed.mark_copied(op[1]),
            "reset" => changed.reset(&op[1..].iter().map(|n| id(n)).collect::<Vec<_>>()),
            "put" => changed.put(id(op[2]), &list(op[1], None).unwrap_or_else(UserList::off)),
            _ => {
                let d = default(op[3]);
                changed.set(id(op[2]), list(op[1], d.as_ref()).as_ref(), d.as_ref());
            }
        }
        said![
            KeyLists::needs_migration(f[0]),
            KeyLists::is_version_1(f[0]),
            or_null(parsed.map(|p| p.serialize())),
            changed.serialize(),
            changed == s,
            upgrade(f[0], &standard),
            upgrade(f[0], &own),
            s.lists().iter().map(|(_, l)| or_null(l.first.of(&l.items))).collect::<Vec<_>>().join(" "),
        ]
    });
}

#[test]
fn key_lists_migration_as_kotlin() {
    let standard = KeyboardVariant::new(Form::Nine).nine_letters;
    same("key-lists-migration", |f| {
        let m = migrate(f[0], f[1]);
        said![m.text, m.lost.join("\n"), upgrade(&m.text, &standard)]
    });
}

fn said_items(items: &[ScrollItem]) -> String {
    let said = |i: &ScrollItem| match i {
        ScrollItem::Text { text, as_is } => format!("{as_is}:{text}"),
        ScrollItem::Command(key) => key.clone(),
        ScrollItem::Variables(text) => format!("variables:{text}"),
    };
    items.iter().map(said).collect::<Vec<_>>().join(" ")
}

#[test]
fn scroll_lists_as_kotlin() {
    same("scroll-lists", |f| {
        let s = ScrollListStore::parse(f[0]);
        let [op, id, i] = f[1].split(' ').collect::<Vec<_>>()[..] else { panic!("{f:?}") };
        let i: usize = i.parse().unwrap();
        let mut some = scroll_defaults::of(id).unwrap_or_default();
        if i != 5 {
            some.truncate(i);
        }
        let mut changed = s.clone();
        match op {
            "remove" => changed.remove(id, i),
            "front" => changed.to_front(id, i),
            "set" => changed.set(id, some),
            "restore" => changed.restore(id, some),
            _ => changed.reset(&[id]),
        }
        let (stored, shown) = (said_items(&s.stored(id)), said_items(&s.get(id)));
        said![s.newer(), s.serialize(), s.is_set(id), stored, shown, changed.serialize()]
    });
}

#[test]
fn renamed_keys_as_kotlin() {
    let renames = [("full/a", "own/a"), ("t9/2", "full/q"), ("full/q", "own/q"), ("fn/space", "fn/comma")]
        .map(|(old, new)| (old.to_string(), new.to_string()));
    same("renamed-keys", |f| {
        let copies = [KeyCopy::Luan17, KeyCopy::Stroke, KeyCopy::StrokeZero];
        let mut out: Vec<Option<String>> = copies.iter().flat_map(|c| [c.lists(f[0]), c.swipes(f[1])]).collect();
        out.extend([renamed_keys::key_lists(f[0], &renames), renamed_keys::key_swipes(f[1], &renames)]);
        out.into_iter().map(or_null).collect()
    });
}

#[test]
fn mark_text_as_kotlin() {
    let now = Now::new(2026, 12, 8, 9, 5, 7);
    same("mark-text", |f| {
        said![
            mark_text::of(f[0]),
            or_null(mark_text::shorter(f[0])),
            mark_text::line(f[0]),
            clip(f[0], f[1].parse().unwrap()),
            or_null(label_of(f[0])),
            typed(f[0], true, &now),
            matches!(SwipeSlot::text(f[0].into(), true, None), SwipeSlot::Text { variables: true, .. }),
        ]
    });
}

/// `\s` is White_Space on Android, ASCII's alone on the JVM that writes the golden files.
#[test]
fn a_wide_space_inside_is_one_space() {
    assert_eq!(mark_text::line("a\u{3000}\u{A0}b"), "a b");
}
