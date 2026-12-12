//! A key's popups as Kotlin's ime-core has them: where they go, what the finger picks, the preview's words, a list as edited,
//! how far what is drawn reaches (parity/panels/, written by ime-eval's PopupParityTest). A float answered is its bits, a
//! reach in 1024ths (hypot's last bit is each platform's own).

mod keys;

use keys::{or_null, said, same};
use std::collections::HashSet;
use youmo_board::ink_extent;
use youmo_board::key_lists::{ItemMark, MAX_ITEMS};
use youmo_board::notice_place::Frame;
use youmo_board::popup_editor::{self, PopupEditor};
use youmo_board::popup_focus::PopupFocus;
use youmo_board::popup_layout::{self, FixedMenu, Placed, PopupKeysLayout, PopupKeysSize, PopupMenuLayout};
use youmo_board::preview_label;
use youmo_scene::kt::round_long;
use youmo_scene::scene::{Op, Scene, TextOp, TextShadow, TextStroke};
use youmo_scene::shape::{Rect, Shape};
use youmo_scene::theme::colors::Argb;

fn num<T: std::str::FromStr>(s: &str) -> T {
    s.parse().ok().unwrap()
}

fn ints(s: &str) -> Vec<i32> {
    s.split(' ').map(num).collect()
}

fn joined<T: ToString>(all: &[T]) -> String {
    all.iter().map(T::to_string).collect::<Vec<_>>().join(" ")
}

fn boxes(s: &str) -> (Frame, Frame) {
    let n = ints(s);
    let frame = |n: &[i32]| Frame { left: n[0], top: n[1], right: n[2], bottom: n[3] };
    (frame(&n[..4]), frame(&n[4..]))
}

fn placed(p: &Placed, mut focus: PopupFocus, path: &str) -> Vec<String> {
    let rows: Vec<String> = p.rows.iter().map(|r| joined(r)).collect();
    let start = focus.focused().unwrap_or(-1);
    let picked = path.split(' ').map(|to| {
        let (x, y) = to.split_once(',').unwrap();
        focus.move_to(num(x), num(y)).unwrap_or(-1)
    });
    let picked = joined(&picked.collect::<Vec<_>>());
    said![p.x, p.y, rows.join("/"), p.start.0, p.start.1, p.first(), start, picked]
}

#[test]
fn keys_and_menus_as_kotlin() {
    same("panels/popup-keys", |f| {
        let (outer, trigger) = boxes(f[0]);
        let size = PopupKeysSize { key_height: num(f[1]), lift: num(f[2]) };
        let l = PopupKeysLayout::new(outer, trigger, size, num(f[3]), num(f[4]), num(f[5]));
        let width: i32 = num(f[7]);
        let p = l.place(l.room().map_or(width, |r| width.min(r / l.columns as i32)), num(f[6]));
        let mut out = said![l.columns, or_null(l.room())];
        out.extend(placed(&p, l.focus(&p), f[8]));
        out
    });
    same("panels/popup-menu", |f| {
        let (outer, trigger) = boxes(f[0]);
        let at = (f[6] != "-").then(|| ints(f[6])).map(|n| (n[0], n[1]));
        let fixed = f[5].parse().ok().map(|start| FixedMenu { start, at, down: f[7] == "1" });
        let m = PopupMenuLayout { cell: (num(f[1]), num(f[2])), count: num(f[3]), lift: num(f[4]), fixed };
        let p = m.place(&outer, &trigger);
        placed(&p, m.focus(&p, &trigger), f[8])
    });
}

#[test]
fn preview_as_kotlin() {
    same("panels/popup-preview", |f| {
        let n: Vec<i32> = f.iter().map(|s| num(s)).collect();
        let key = Frame { left: n[0], top: n[2], right: n[0] + n[1], bottom: n[2] + 90 };
        let (left, top) = popup_layout::preview_at(&key, (n[3], n[4]), n[5], n[6]);
        let since = n[7].into();
        let moves =
            popup_layout::preview_moves(since, (n[10] & 1 == 1).then_some(n[8]), (n[10] & 2 == 2).then_some(n[9]));
        said![left, top, or_null(popup_layout::preview_left(since)), moves]
    });
    same("panels/popup-labels", |f| {
        let items: Vec<String> = f[0].split(' ').map(String::from).collect();
        let labels = popup_layout::labels(&items, num(f[1]), f[2] == "1", |s| format!("<{s}>"));
        said![labels.join(" "), joined(&items.iter().map(|i| popup_layout::types_as_key(i)).collect::<Vec<_>>())]
    });
    same("panels/popup-words", |f| {
        let [key, size, least, padding, unit] = [1, 2, 3, 4, 5].map(|i| num::<f32>(f[i]));
        let room = preview_label::room(key, size, padding);
        let fit = preview_label::fit(f[0], size, least, room, |s, px| s.encode_utf16().count() as f32 * px * unit);
        let bits = |v: f32| format!("{:x}", v.to_bits());
        said![preview_label::is_words(f[0]), bits(room), fit.text, bits(fit.size)]
    });
}

#[test]
fn editor_as_kotlin() {
    let keys: HashSet<String> = [".", "!", "$year", "Tab", "--"].map(String::from).into();
    let mark = |name: &str| match name {
        "Variables" => Some(ItemMark::Variables),
        "AsIs" => Some(ItemMark::AsIs),
        _ => None,
    };
    let empty = || PopupEditor::new(&[], None, &[], MAX_ITEMS);
    let mut e = empty();
    same("panels/popup-editor", |f| {
        let op: Vec<&str> = f[0].split('|').collect();
        let mut said = String::new();
        match op[0] {
            "new" => e = empty(),
            "list" => {
                let items: Vec<String> = op[1].split(' ').filter(|i| !i.is_empty()).map(String::from).collect();
                let marks: Vec<_> = mark(op[4]).map(|m| (op[3].to_string(), m)).into_iter().collect();
                e = PopupEditor::new(&items, Some(op[2]), &marks, num(op[5]));
            }
            "tap" => e.tap(num(op[1])),
            "first" => e.make_first(),
            "left" => e.selected().and_then(|i| Some((i, i.checked_sub(1)?))).map_or((), |(i, to)| e.shift(i, to)),
            "right" => e.selected().map_or((), |i| e.shift(i, i + 1)),
            "move" => e.shift(num(op[1]), num(op[2])),
            "delete" => e.delete(),
            "toggle" => e.toggle(mark(op[1]).unwrap()),
            _ => {
                let fits = e.add(op[2], mark(op[1]), &keys);
                said = format!("{fits} {}", or_null(popup_editor::key_code_in(op[2])));
            }
        }
        let items: Vec<String> =
            e.items().iter().map(|i| format!("{i} {}", or_null(e.mark(i).map(|m| format!("{m:?}"))))).collect();
        let marks = [ItemMark::Variables, ItemMark::AsIs].map(|m| e.can_mark(m, &keys));
        let can = [e.can_make_first(), e.can_move_left(), e.can_move_right(), marks[0], marks[1]].map(u8::from);
        said![said, items.join("|"), or_null(e.first()), e.selected().map_or(-1, |s| s as i32), joined(&can)]
    });
}

#[test]
fn ink_as_kotlin() {
    let color = Argb(0);
    same("panels/ink-extent", |f| {
        let ops = f[2].split('|').filter(|o| !o.is_empty()).map(|s| {
            let p: Vec<&str> = s.split(' ').collect();
            let v: Vec<f64> = p[1..].iter().map(|s| num(s)).collect();
            let bx = Rect::new(v[0], v[1], v[2], v[3]);
            let shape = Shape::Rect(bx, [0.0; 4]);
            match p[0] {
                "fill" => Op::Fill { shape, color, less: None },
                "shadow" => Op::Shadow { shape, blur: v[6], color },
                "stroke" => Op::Stroke { shape, width: v[6], color },
                "inner" => Op::InnerShadow { hole: shape.clone(), shape, ring: bx, blur: v[6], color },
                "icon" => {
                    Op::Icon { name: "x".into(), bx, tint: color, rotation: v[4], raster: false, tint_mask: false }
                }
                "sticker" => {
                    let stand_in = vec![Op::Shadow { shape, blur: v[6], color }];
                    Op::Sticker { file: "x".into(), bx, alpha: 1.0, stand_in }
                }
                kind => Op::Text(TextOp {
                    text: "字a😀".into(),
                    x: v[0],
                    baseline: v[1],
                    font: "f".into(),
                    weight: 400,
                    size: v[6],
                    color,
                    scale_x: 0.75,
                    rotation: v[4],
                    letter_spacing: v[5],
                    stroke: (kind == "stroked").then_some(TextStroke { width: v[7], color }),
                    shadow: (kind == "shadowed").then_some(TextShadow { dx: v[7], dy: v[8], blur: 3.5, color }),
                    part: None,
                }),
            }
        });
        let ops: Vec<Op> = ops.collect();
        let (w, h) = (num(f[0]), num(f[1]));
        let e = ink_extent::extent(Rect::new(0.0, 0.0, w, h), &ops, 1.5);
        let mut out: Vec<String> =
            [e.left, e.top, e.right, e.bottom].iter().map(|v| round_long(v * 1024.0).to_string()).collect();
        out.push(joined(&ink_extent::popup_outset(&Scene::new(w, h, ops, vec![], vec![]))));
        out
    });
}

// no caller sends no keys or a start past them, but a door's slip must not kill the keyboard: one empty slot instead
#[test]
fn no_keys_is_an_empty_popup() {
    let outer = Frame { left: 0, top: 0, right: 1080, bottom: 2000 };
    let trigger = Frame { left: 500, top: 1500, right: 600, bottom: 1600 };
    let size = PopupKeysSize { key_height: 100, lift: 10 };
    for in_row in [-1, 0] {
        let layout = PopupKeysLayout::new(outer, trigger, size, 0, 0, in_row);
        let placed = layout.place(100, -1);
        assert_eq!((placed.rows.clone(), placed.first()), (vec![vec![-1]], -1));
        assert_eq!(layout.focus(&placed).move_to(550.0, 1400.0), None);
    }
    for fixed in [None, Some(FixedMenu { start: 3, at: None, down: false })] {
        let menu = PopupMenuLayout { count: 0, cell: (100, 100), lift: 10, fixed };
        let placed = menu.place(&outer, &trigger);
        assert_eq!((placed.rows.clone(), placed.first()), (vec![vec![-1]], -1));
    }
    let past = PopupMenuLayout {
        count: 2,
        cell: (100, 100),
        lift: 10,
        fixed: Some(FixedMenu { start: 5, at: None, down: false }),
    };
    assert_eq!(past.place(&outer, &trigger).first(), 1);
}
