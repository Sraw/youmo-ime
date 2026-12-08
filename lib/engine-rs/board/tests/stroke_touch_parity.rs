//! Glides and strokes as Kotlin's ime-core reads them (parity/touch/, written by ime-eval's StrokeTouchParityTest):
//! made-up touches and a device's recorded ones, a line for each script line. Floats are their bits.

use youmo_board::glide::{GlideDown, GlideKeys, GlideTouch, Route, Ways, in_split_gap};
use youmo_board::page_stroke::{self, PageLimits, PageStrokeTouch};
use youmo_board::stroke_shape::classify;

fn same(name: &str, mut run: impl FnMut(&[&str]) -> String) {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../parity/touch");
    let input = std::fs::read_to_string(format!("{dir}/{name}-in.txt")).unwrap();
    let expected = std::fs::read_to_string(format!("{dir}/{name}.tsv")).unwrap();
    assert_eq!(input.lines().count(), expected.lines().count(), "{name}: line count");
    for (i, (l, e)) in input.lines().zip(expected.lines()).enumerate() {
        assert_eq!(run(&l.split(' ').collect::<Vec<_>>()), e, "{name}.tsv line {}: {l}", i + 1);
    }
}

fn floats(f: &[&str]) -> Vec<f32> {
    f.iter().map(|v| v.parse().unwrap()).collect()
}

fn bits(v: f32) -> String {
    format!("{:x}", v.to_bits())
}

fn word(route: Route) -> String {
    match route {
        Route::Keys => "KEYS",
        Route::CancelKeys => "CANCEL_KEYS",
        Route::Glide => "GLIDE",
        Route::TapKey => "TAP_KEY",
    }
    .into()
}

#[test]
fn glide_touch_as_kotlin() {
    let mut touch = GlideTouch::new(0.0);
    let mut now = 1000;
    let mut asked = 0;
    same("glide-touch", |f| {
        let n = |i: usize| f[i].parse::<f32>().unwrap();
        let id = |i: usize| f[i].parse::<i32>().unwrap();
        let on = |i: usize| f[i] == "1";
        if matches!(f[0], "down" | "again" | "move") {
            now += f[f.len() - 1].parse::<i64>().unwrap();
        }
        let result = match f[0] {
            "new" => {
                touch = GlideTouch::new(n(1));
                "-".into()
            }
            "down" => {
                touch.down(GlideDown {
                    pointer: id(1),
                    x: n(2),
                    y: n(3),
                    time: now,
                    on_letter: on(4),
                    keys: GlideKeys {
                        width: n(5),
                        height: n(6),
                        long_press_ms: 300,
                        stroke: on(7),
                        stroke_distance: n(10),
                    },
                    in_gap: on(8),
                    writes: on(9),
                    lift_distance: n(11),
                });
                "-".into()
            }
            "again" => touch.down_again(id(1), n(2), n(3), now, on(4)).to_string(),
            "swallows" => touch.swallows(on(1), on(2)).to_string(),
            "other" => word(touch.other_down()),
            "missing" => word(touch.missing()),
            "pup" => word(touch.pointer_up(id(1), n(2), n(3))),
            "up" => word(touch.up(n(1), n(2), on(3))),
            "add" => {
                touch.add(n(1), n(2));
                "-".into()
            }
            "take" => {
                touch.take_glided().map_or("null".into(), |p| p.iter().map(|&v| bits(v)).collect::<Vec<_>>().join(","))
            }
            "move" => word(touch.moved(n(1), n(2), now, || {
                asked += 1;
                Ways { up: on(3), down: on(4) }
            })),
            _ => panic!("{f:?}"),
        };
        let (gliding, shown, again) = (touch.gliding(), touch.shown(), touch.writes_again());
        format!("{result}\t{gliding} {shown} {again} {} {} {asked}", touch.pointer(), touch.points().len())
    });
}

#[test]
fn page_stroke_as_kotlin() {
    let mut touch = PageStrokeTouch::default();
    let mut now = 1000;
    same("page-stroke", |f| {
        let n = |i: usize| f[i].parse::<f32>().unwrap();
        let id = |i: usize| f[i].parse::<i32>().unwrap();
        if matches!(f[0], "down" | "up" | "pup" | "move") {
            now += f[f.len() - 1].parse::<i64>().unwrap();
        }
        let route = match f[0] {
            "new" => {
                touch = PageStrokeTouch::default();
                None
            }
            "down" => {
                let limits = PageLimits { start: n(4), lift: n(5), slop: n(6), long_press_ms: 300 };
                Some(touch.down(id(1), n(2), n(3), now, limits))
            }
            "up" => Some(touch.up(n(1), n(2), now)),
            "pup" => Some(touch.pointer_up(id(1), n(2), n(3), now)),
            "cancel" => {
                touch.cancel();
                None
            }
            // another finger down holds, whatever the state
            "other" => Some(page_stroke::Route::Hold),
            "add" => {
                touch.add(n(1), n(2));
                None
            }
            "move" => Some(touch.moved(n(1), n(2), now)),
            _ => panic!("{f:?}"),
        };
        let said = match route {
            None => "-".into(),
            Some(page_stroke::Route::List) => "LIST".into(),
            Some(page_stroke::Route::Hold) => "HOLD".into(),
            Some(page_stroke::Route::CancelList) => "CANCEL_LIST".into(),
            Some(page_stroke::Route::Tap) => "TAP".into(),
            Some(page_stroke::Route::None) => "NONE".into(),
            Some(page_stroke::Route::Stroke(kind)) => format!("STROKE {kind}"),
        };
        let (x, y) = touch.down_at();
        let (active, shown) = (touch.active(), touch.shown());
        format!("{said}\t{active} {shown} {} {} {},{}", touch.pointer(), touch.points().len(), bits(x), bits(y))
    });
}

#[test]
fn stroke_shape_as_kotlin() {
    same("stroke-shape", |f| classify(&floats(f)).map_or("null".into(), |c| c.to_string()));
}

#[test]
fn split_gap_as_kotlin() {
    same("split-gap", |f| {
        let v = floats(f);
        let boxes: Vec<[f32; 4]> = v[2..].chunks_exact(4).map(|b| [b[0], b[1], b[2], b[3]]).collect();
        in_split_gap(&boxes, v[0], v[1], 100.0).to_string()
    });
}
