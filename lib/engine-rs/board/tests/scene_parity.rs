//! What a drawn key does, how a screen reader finds it, a layout's letter groups and a theme's scenes, as Kotlin's ime-core
//! has them (parity/panels/).

mod keys;

use keys::{or_null, said, same};
use youmo_board::a11y_tree::{self, KeyA11y, KeyTaps, Told};
use youmo_board::field::EditorTraits;
use youmo_board::key_output::SceneAction;
use youmo_board::scene_behavior::{LongPopup, SceneBehavior};
use youmo_board::scene_groups::{self, Taken, Typist};
use youmo_board::scene_typing;
use youmo_engine::pinyin::NineKeyLetters;
use youmo_scene::layout::model::{Face, Letters, MenuItem, Popup};
use youmo_scene::layout::reader;
use youmo_scene::parsed::Parsed;
use youmo_scene::scene::{KeyNode, KeyState, Op, Scene, States};
use youmo_scene::shape::{Point, Rect, Shape};
use youmo_scene::theme::colors::Argb;

const NONE: &str = "∅";

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse().ok().unwrap()
}

fn joined<T: ToString>(all: &[T], by: &str) -> String {
    all.iter().map(T::to_string).collect::<Vec<_>>().join(by)
}

fn opt(s: &str) -> Option<String> {
    (s != NONE).then(|| s.into())
}

fn list(s: &str, by: char) -> Vec<&str> {
    s.split(by).filter(|p| !p.is_empty()).collect()
}

fn pairs(s: &str, by: char) -> Vec<(String, String)> {
    list(s, by).into_iter().map(|p| p.split_once('=').unwrap()).map(|(k, v)| (k.into(), v.into())).collect()
}

fn key(bounds: Rect, states: States, ops: Vec<Op>, a11y: &str, label: Option<String>) -> KeyNode {
    KeyNode {
        id: "k".into(),
        copy: 0,
        kind: "letter".into(),
        role: None,
        shape: Shape::Rect(bounds, [0.0; 4]),
        bounds,
        hit: Shape::Rect(bounds, [0.0; 4]),
        anchor: Point { x: 0.0, y: 0.0 },
        up: Point { x: 0.0, y: 0.0 },
        faces: [(states.clone(), ops)].into(),
        states,
        a11y: a11y.into(),
        actions: vec![],
        label,
        alt: None,
        alt_raw: None,
        popup: None,
        menu: vec![],
        sound: "standard".into(),
        own_sound: None,
        shortcut: None,
        letters: None,
        lean: false,
        face: Face::Default,
        margin: true,
        motion: None,
        fates: vec![],
        head: bounds,
        content: bounds,
    }
}

fn node(f: &[&str]) -> KeyNode {
    let states = list(f[6], '¦').into_iter().map(|s| KeyState::of(&s.to_lowercase()).unwrap()).collect();
    let b: Vec<f64> = f[13].split('¦').map(num).collect();
    let popup = opt(f[11]).map(|p| {
        let p: Vec<&str> = p.split('¦').collect();
        let items = list(p[2], '§').into_iter().map(|i| (i.into(), None)).collect();
        Popup { from: p[0].into(), preset: opt(p[1]), items, options: pairs(p[3], '§') }
    });
    let menu = list(f[12], '¦').into_iter().map(|m| {
        let m: Vec<&str> = m.split('§').collect();
        MenuItem { label: m[0].into(), icon: opt(m[1]), action: m[2].into() }
    });
    KeyNode {
        id: f[0].into(),
        role: opt(f[1]),
        kind: f[2].into(),
        alt: opt(f[5]),
        actions: pairs(f[7], '¦'),
        sound: f[8].into(),
        own_sound: None,
        shortcut: opt(f[9]),
        letters: opt(f[10]).map(|l| Letters::of(&l)),
        popup,
        menu: menu.collect(),
        ..key(Rect::new(b[0], b[1], b[2], b[3]), states, vec![], f[4], opt(f[3]))
    }
}

fn act(a: Option<&SceneAction>) -> String {
    use SceneAction::*;
    let Some(a) = a else { return "null".into() };
    match a {
        Key(s) => format!("Key {s}"),
        Sym(s) => format!("Sym {s}"),
        Layout(s) => format!("Layout {s}"),
        Picker(s) => format!("Picker {}", or_null(s.as_ref())),
        Commit(s) => format!("Commit {s}"),
        Code(c) => format!("Code {c}"),
        Keypad(d) => format!("Keypad {d}"),
        Caps { lock } => format!("Caps {lock}"),
        Shortcut(s) => format!("Shortcut {s}"),
        EmojiSearch { on } => format!("EmojiSearch {on}"),
        Command(s) => format!("Command {s}"),
        Placeholder(s) => format!("Placeholder {s}"),
        Group(s) => format!("Group {s}"),
    }
}

#[test]
fn behavior_as_kotlin() {
    same("panels/scene-behavior", |f| {
        let b = SceneBehavior::of(&node(f));
        let popup = b.popup.as_ref().map(|p| match p {
            LongPopup::Preset { label, transform_punctuation } => format!("Preset {label} {transform_punctuation}"),
            LongPopup::Listed { items, as_is } => format!("Listed {} {as_is}", items.join(" ")),
            LongPopup::Letters(letters) => format!("Letters {letters}"),
            LongPopup::Composed(from) => format!("Composed {from}"),
        });
        let menu =
            b.menu.iter().map(|m| format!("{} {} {}", m.label, or_null(m.icon.as_ref()), act(m.action.as_ref())));
        said![
            b.id,
            or_null(b.role.as_ref()),
            act(b.press.as_ref()),
            act(b.long_press.as_ref()),
            b.repeat,
            act(b.swipe.as_ref()),
            act(b.double_tap.as_ref()),
            or_null(b.bubble.as_ref().map(|u| format!("{}¦{}", u.content, or_null(u.corner.as_ref())))),
            or_null(popup),
            menu.collect::<Vec<_>>().join("¦"),
            b.sound.word().to_uppercase(),
            b.system_sound.word().to_uppercase(),
            b.both_ways,
            or_null(b.shortcut.as_ref()),
            b.types(),
        ]
    });
}

#[test]
fn a11y_as_kotlin() {
    let string = |name: &str| (!name.len().is_multiple_of(4)).then(|| format!("<{name}>"));
    same("panels/scene-a11y", |f| {
        let taps = Some(num::<i32>(f[15])).filter(|t| *t > 0);
        let taps = taps.map(|t| KeyTaps { enabled: t != 1, long_clickable: t != 2 });
        let n = KeyA11y::of(&node(f), opt(f[14]).as_deref(), taps, string);
        let s = &n.said;
        said![
            s.text,
            s.description,
            or_null(s.resource_name),
            or_null(s.state.as_ref()),
            or_null(s.alt.as_ref()),
            s.id,
            s.enabled,
            or_null(s.long_click.as_ref()),
            joined(&n.bounds, " "),
            n.enabled,
            n.clickable,
            n.long_clickable,
            n.clicks(),
            n.long_clicks(),
        ]
    });
    same("panels/scene-told", |f| {
        let states = [None, Some(a11y_tree::SHIFT_ONCE), Some(a11y_tree::CAPS_LOCK)];
        let told = |l: &str| -> Vec<Told> {
            let one = |t: &str| Told {
                id: t[..1].into(),
                copy: num(&t[1..2]),
                state: states[num::<usize>(&t[2..3])],
                description: t[3..].into(),
            };
            list(l, ' ').into_iter().map(one).collect()
        };
        let (states, words) = a11y_tree::changed(&told(f[0]), &told(f[1]));
        said![joined(&states, " "), joined(&words, " ")]
    });
    same("panels/scene-popup-a11y", |f| {
        let keys = f[0].split('¦').map(|k| {
            let p: Vec<&str> = k.split(' ').collect();
            let (x, y, flags): (f64, f64, i32) = (num(p[0]), num(p[1]), num(p[4]));
            let (bx, color) = (Rect::new(x, y, x + 40.0, y + 48.0), Argb(0));
            let states = [(1, KeyState::Selected), (2, KeyState::Disabled)].into_iter().filter(|s| flags & s.0 > 0);
            let op = if flags & 4 == 4 {
                Op::Icon { name: "x".into(), bx, tint: color, rotation: 0.0, raster: false, tint_mask: false }
            } else {
                Op::Fill { shape: Shape::Rect(bx, [0.0; 4]), color, less: None }
            };
            let said = |s: &str| (s != "-").then(|| s.to_string());
            key(bx, states.map(|s| s.1).collect(), vec![op], &said(p[2]).unwrap_or_default(), said(p[3]))
        });
        let scene = Scene::new(240.0, 60.0, vec![], keys.collect(), vec![]);
        let (outset, x, y) = ((num(f[1]), num(f[2])), num(f[3]), num(f[4]));
        let nodes: Vec<String> = a11y_tree::popup_nodes(&scene, outset)
            .iter()
            .map(|n| said![n.key, n.words, n.text, joined(&n.bounds, " "), n.selected, n.enabled, n.image].join(" "))
            .collect();
        let place = |at: Option<usize>| at.map_or(-1, |i| i as i32);
        said![nodes.join("¦"), place(a11y_tree::popup_at(&scene, outset, x, y)), place(a11y_tree::at(&scene, x, y))]
    });
}

#[test]
fn groups_as_kotlin() {
    let xmlns = "xmlns=\"https://youmo-ime/layout/1\"";
    same("panels/scene-groups", |f| {
        let key = |(i, g): (usize, &str)| {
            let lean = match g.chars().last() {
                Some('-') => " lean=\"off\"",
                Some('+') => " lean=\"on\"",
                _ => "",
            };
            format!("<key id=\"k{i}\" label=\"x\" letters=\"{}\"{lean}/>", g.trim_end_matches(['-', '+']))
        };
        let keys: Vec<String> = f[0].split(',').enumerate().map(key).collect();
        let (first, rest) = keys.split_at(num(f[1]));
        let root = format!("{xmlns} id=\"t\" name=\"t\" family=\"grouped\" columns=\"100\"");
        let rows = format!("<row>{}</row><include src=\"f\"/><include src=\"g\"/>", rest.concat());
        let Parsed::Ok { value: layout, .. } = reader::layout(&format!("<keyboard {root}>{rows}</keyboard>")) else {
            return said!["unread"];
        };
        let mut fragments = vec![];
        if !first.is_empty() {
            let text = format!("<fragment {xmlns} id=\"f\"><row>{}</row></fragment>", first.concat());
            let Parsed::Ok { value, .. } = reader::fragment(&text) else { panic!("{text}") };
            fragments.push(("f".to_string(), value));
        }
        let all = [NineKeyLetters::g14(), NineKeyLetters::g18(), NineKeyLetters::standard()];
        let expected = all[num::<usize>(f[2])];
        let groups = scene_groups::of(&layout, &fragments);
        let typist = if f[3] == "1" { Typist::Pinyin } else { Typist::Shuangpin { semicolon: true } };
        let taken = match scene_groups::taken(&groups, expected, typist) {
            Taken::BuiltIn => "BuiltIn".into(),
            Taken::Own(letters) => format!("Own {}", letters.tag()),
            Taken::Refused(why) => format!("Refused {why:?}"),
        };
        let leaning = |groups| {
            let mut leaning = scene_groups::leaning(expected, groups);
            leaning.sort();
            leaning.join(",")
        };
        let of =
            |part: fn(&scene_groups::Group) -> &String| groups.iter().map(part).cloned().collect::<Vec<_>>().join(",");
        said![of(|g| &g.letters), of(|g| &g.written), of(|g| &g.id), leaning(Some(&groups)), leaning(None), taken]
    });
}

#[test]
fn typing_as_kotlin() {
    same("panels/scene-typing", |f| {
        let traits =
            EditorTraits { is_uri: f[1] == "1", is_email: f[2] == "1", is_number: f[3] == "1", ..Default::default() };
        let field = scene_typing::field(&traits, f[4] == "1");
        said![or_null(field), scene_typing::scenes(opt(f[0]).as_deref(), field).join(" ")]
    });
}
