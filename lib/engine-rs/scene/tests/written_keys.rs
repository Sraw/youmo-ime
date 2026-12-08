//! Keys written on as Kotlin's HandwritingMode draws them (parity/touch/, written by ime-eval's BoardTouchParityTest).

use youmo_scene::engine::written_keys::{faded, ink_color};
use youmo_scene::scene::{Op, TextOp, TextShadow, TextStroke};
use youmo_scene::shape::{NO_RADII, Rect, Shape};
use youmo_scene::theme::colors::Argb;

const BOX: Rect = Rect { left: 0.0, top: 0.0, right: 10.0, bottom: 10.0 };

fn color(s: &str) -> Argb {
    Argb(u32::from_str_radix(s, 16).unwrap() as i32)
}

fn text(color: Argb) -> Op {
    Op::Text(TextOp {
        text: "q".into(),
        x: 5.0,
        baseline: 8.0,
        font: "system".into(),
        weight: 400,
        size: 20.0,
        color,
        scale_x: 1.0,
        rotation: 0.0,
        letter_spacing: 0.0,
        stroke: Some(TextStroke { width: 1.0, color }),
        shadow: Some(TextShadow { dx: 0.0, dy: 1.0, blur: 0.0, color }),
        part: None,
    })
}

fn said(op: &Op) -> String {
    match op {
        Op::Text(t) => format!("{:x} {:x} {:x}", t.color.0, t.stroke.unwrap().color.0, t.shadow.unwrap().color.0),
        Op::Icon { tint, .. } => format!("{:x}", tint.0),
        Op::Sticker { alpha, stand_in, .. } => format!("{:x} {}", alpha.to_bits(), said(&stand_in[0])),
        _ => panic!("{op:?}"),
    }
}

#[test]
fn written_keys_as_kotlin() {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/touch");
    let input = std::fs::read_to_string(format!("{dir}/written-keys-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/written-keys.tsv")).unwrap();
    assert_eq!(input.lines().count(), expected.lines().count());
    for (l, e) in input.lines().zip(expected.lines()) {
        let f: Vec<&str> = l.split(' ').collect();
        let made = if f[0] == "ink" {
            format!("{:x}", ink_color((f[1] != "-").then(|| color(f[1])), color(f[2]), color(f[3])).0)
        } else {
            let c = color(f[1]);
            let icon = Op::Icon { name: "x".into(), bx: BOX, tint: c, rotation: 0.0, raster: false, tint_mask: false };
            let alpha = f64::from(c.alpha()) / 255.0;
            let sticker = Op::Sticker { file: "q.png".into(), bx: BOX, alpha, stand_in: vec![text(c)] };
            faded(&[text(c), icon, sticker]).iter().map(said).collect::<Vec<_>>().join(" ")
        };
        assert_eq!(made, e, "{l}");
    }
}

#[test]
fn the_face_as_is() {
    let shape = Shape::Rect(BOX, NO_RADII);
    let face = Op::Fill { shape, color: Argb(-1), less: None };
    assert_eq!(faded(std::slice::from_ref(&face)), [face]);
}
