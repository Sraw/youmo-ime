//! An icon's path data made absolute, and its refusals.
use youmo_scene::theme::icon_path::{self, MAX_ARC_CUBICS, MAX_NUMBERS, Read, java_double};
use youmo_scene::theme::shape_path::Segment::{self, Close, Cubic, Line, Move, Quad};

fn ok(d: &str) -> Vec<Segment> {
    match icon_path::parse(d, MAX_NUMBERS) {
        Read::Ok { segments, .. } => segments,
        r => panic!("{d}: {r:?}"),
    }
}

fn bad(d: &str) -> String {
    match icon_path::parse(d, MAX_NUMBERS) {
        Read::Bad(m) => m,
        r => panic!("{d}: {r:?}"),
    }
}

fn r(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

#[test]
fn relative_and_shorthand_commands_are_made_absolute() {
    assert_eq!(
        vec![Move(1.0, 2.0), Line(4.0, 2.0), Line(4.0, 6.0), Line(5.0, 7.0), Line(6.0, 8.0), Close, Line(2.0, 3.0)],
        ok("M1 2 H4 v4 l1 1 1 1 z l1 1")
    );
    assert_eq!(vec![Move(1.0, 1.0), Line(2.0, 3.0)], ok("m1 1 1 2"));
    assert_eq!(
        vec![Move(0.0, 0.0), Quad(1.0, 1.0, 2.0, 0.0), Cubic(3.0, 0.0, 4.0, 1.0, 5.0, 1.0)],
        ok("M0 0q1 1 2 0c1 0 2 1 3 1")
    );
}

#[test]
fn smooth_curves_reflect_the_last_control_point() {
    assert_eq!(
        vec![
            Move(0.0, 0.0),
            Cubic(0.0, 1.0, 1.0, 1.0, 2.0, 0.0),
            Cubic(3.0, -1.0, 4.0, 1.0, 5.0, 0.0),
            Line(6.0, 0.0),
            Cubic(6.0, 0.0, 7.0, 1.0, 8.0, 0.0)
        ],
        ok("M0 0C0 1 1 1 2 0S4 1 5 0L6 0S7 1 8 0")
    );
    assert_eq!(
        vec![
            Move(0.0, 0.0),
            Quad(1.0, 1.0, 2.0, 0.0),
            Quad(3.0, -1.0, 4.0, 0.0),
            Quad(5.0, 1.0, 6.0, 0.0),
            Line(7.0, 0.0),
            Quad(7.0, 0.0, 8.0, 0.0)
        ],
        ok("M0 0Q1 1 2 0T4 0t2 0L7 0T8 0")
    );
}

#[test]
fn an_arc_is_cubics_on_the_ellipse() {
    let half = ok("M0 0A1 1 0 0 1 2 0");
    assert_eq!(3, half.len(), "{half:?}");
    let ends: Vec<(f64, f64)> =
        half.iter().filter_map(|s| if let Cubic(_, _, _, _, x, y) = s { Some((r(*x), r(*y))) } else { None }).collect();
    assert_eq!(vec![(1.0, -1.0), (2.0, 0.0)], ends);
    assert_eq!(ok("M0 0a1 1 0 0 1 1 1"), ok("M0 0a1 1 0 011 1"));
    assert!(ok("M0 0A1 1 0 1 1 0.01 0").len() <= 1 + MAX_ARC_CUBICS as usize);
}

#[test]
fn degenerate_arcs_are_what_svg_draws() {
    assert_eq!(vec![Move(0.0, 0.0), Line(3.0, 4.0)], ok("M0 0A0 1 0 0 1 3 4"));
    assert_eq!(vec![Move(1.0, 1.0)], ok("M1 1A5 5 0 0 1 1 1"));
    let small: Vec<Segment> = ok("M0 0A0.1 0.1 0 0 1 4 0").into_iter().filter(|s| matches!(s, Cubic(..))).collect();
    assert_eq!(2, small.len());
    let Cubic(_, _, _, _, _, y) = small[0] else { panic!() };
    assert_eq!(-2.0, r(y));
    assert_eq!(ok("M0 0A1 1 0 0 1 2 0"), ok("M0 0A-1 -1 0 0 1 2 0"));
    assert_eq!(vec![Move(0.0, 0.0), Line(1.0, 1.0)], ok("M0 0A1e-200 1e-200 0 0 1 1 1"));
    assert_eq!(vec![Move(0.0, 0.0), Line(1e-170, 0.0)], ok("M0 0A1 1 0 0 1 1e-170 0"));
    assert_eq!(vec![Move(0.0, 0.0), Line(1.0, 1.0), Line(2.0, 1.0)], ok("M0 0A1e-200 1e-200 0 0 1 1 1h1"));
}

#[test]
fn bad_path_data_says_why() {
    assert_eq!("a path starts with M", bad("L0 0"));
    assert_eq!("a path starts with M", bad("0 0"));
    assert_eq!("empty", bad(" "));
    assert_eq!("'x' at 4 is no command or number", bad("M0 x"));
    assert_eq!("L needs 2 numbers at 7", bad("M0 0L1"));
    assert_eq!("'5' at 6: Z takes no numbers", bad("M0 0Z5"));
    assert_eq!("'2' at 14 is no arc flag (0 or 1)", bad("M0 0A1 1 0 0 2 1 1"));
    assert_eq!("1e999 at 2 is past a number's range", bad("M1e999 0"));
}

#[test]
fn more_numbers_than_the_budget_are_too_many() {
    assert_eq!(Read::TooMany, icon_path::parse("M0 0 1 1", 3));
    assert!(matches!(icon_path::parse("M0 0 1 1", 4), Read::Ok { numbers: 4, .. }));
}

#[test]
fn the_text_is_kotlins() {
    assert_eq!("M1 2 L0.5 1.0E-5 Z", icon_path::text(&[Move(1.0, 2.0), Line(0.5, 1e-5), Close]));
    for (v, s) in [
        (1e-5, "1.0E-5"),
        (1.5e7, "1.5E7"),
        (0.001, "0.001"),
        (1234567.5, "1234567.5"),
        (1e15, "1.0E15"),
        (-2.5e-4, "-2.5E-4"),
    ] {
        assert_eq!(s, java_double(v));
    }
}
