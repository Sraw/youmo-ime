//! Kotlin ShapeTest: a key's shape and touch area are shapes, Rect or Path; SceneText's numbers and ops; ShapePath.
use youmo_scene::scene::{Op, Scene, SlotNode, TextOp};
use youmo_scene::scene_text;
use youmo_scene::shape::{NO_RADII, PathOp, Rect, Shape};
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::shape_path::{self, MAX_FLAT_POINTS, MAX_LENGTH, Segment, ShapePath, TOLERANCE};

use PathOp::{Close, LineTo, MoveTo};

fn r(l: f64, t: f64, rt: f64, b: f64) -> Rect {
    Rect::new(l, t, rt, b)
}

#[test]
fn boxes() {
    let b = r(0.0, 0.0, 10.0, 20.0);
    assert!(b.contains(0.0, 0.0));
    assert!(!b.contains(10.0, 5.0), "half-open: the next key's");
    assert_eq!(r(1.0, 2.0, 7.0, 16.0), b.inset(1.0, 2.0, 3.0, 4.0));
    assert_eq!(r(5.0, 5.0, 10.0, 20.0), b.intersect(&r(5.0, 5.0, 30.0, 30.0)));
    assert_eq!(r(0.0, 0.0, 30.0, 30.0), b.union(&r(5.0, 5.0, 30.0, 30.0)));
    assert!(!r(0.0, 0.0, 0.0, 5.0).has_size());
}

#[test]
fn a_rounded_rect_leaves_its_corners_out() {
    let b = r(0.0, 0.0, 100.0, 100.0);
    let s = Shape::Rect(b, [20.0, 0.0, 20.0, 0.0]);
    assert!(!s.contains(1.0, 1.0), "outside the top-left curve");
    assert!(s.contains(99.0, 1.0), "a square top-right");
    assert!(s.contains(50.0, 50.0));
    assert!(!s.contains(99.0, 99.0), "outside the bottom-right curve");
    assert!(s.contains(1.0, 99.0));
    assert_eq!(b, s.bounds());
}

#[test]
fn a_path_by_even_odd() {
    // a triangle with a triangle cut out
    let p = Shape::Path(vec![
        MoveTo(0.0, 0.0),
        LineTo(100.0, 0.0),
        LineTo(0.0, 100.0),
        Close,
        MoveTo(10.0, 10.0),
        LineTo(30.0, 10.0),
        LineTo(10.0, 30.0),
        Close,
    ]);
    assert_eq!(r(0.0, 0.0, 100.0, 100.0), p.bounds());
    assert!(p.contains(5.0, 50.0));
    assert!(!p.contains(15.0, 15.0), "the hole");
    assert!(!p.contains(80.0, 80.0));
    assert!(!Shape::Path(Vec::new()).contains(0.0, 0.0));
}

#[test]
fn scene_text_numbers_are_the_same_everywhere() {
    assert_eq!("12", scene_text::n(12.0));
    assert_eq!("12.5", scene_text::n(12.5));
    assert_eq!("12.05", scene_text::n(12.049));
    assert_eq!("-0.25", scene_text::n(-0.25));
    assert_eq!("0", scene_text::n(-0.001));
    assert_eq!("1078.88", scene_text::n(411.0 * 2.625));
}

#[test]
fn scene_text_ops() {
    let s = Shape::rect(r(0.0, 0.0, 1.0, 2.0));
    let c = Argb(0x11223344);
    assert_eq!(
        "gradient rect(0,0,1,2) 90 #11223344@0 #11223344@1",
        scene_text::op(&Op::Gradient { shape: s.clone(), angle: 90.0, stops: vec![(c, 0.0), (c, 1.0)] })
    );
    assert_eq!(
        "nine-slice rect(0,0,1,2) \"k.png\" 1,2,3,4 3",
        scene_text::op(&Op::NineSlice {
            shape: s.clone(),
            file: "k.png".into(),
            insets: vec![1, 2, 3, 4],
            px_per_dp: 3,
            fallback: None
        })
    );
    assert_eq!(
        "picture rect(0,0,1,2) blur=- brightness=50",
        scene_text::op(&Op::Picture { shape: s.clone(), blur_dp: None, brightness: Some(50.0), over: None })
    );
    assert_eq!("ripple rect(0,0,1,2) #11223344", scene_text::op(&Op::Ripple { shape: s.clone(), color: c }));
    let t = TextOp {
        text: "a\"".into(),
        x: 1.0,
        baseline: 2.0,
        font: "system".into(),
        weight: 400,
        size: 3.0,
        color: c,
        scale_x: 0.5,
        rotation: 90.0,
        letter_spacing: 0.0,
        stroke: None,
        shadow: None,
        part: None,
    };
    assert_eq!("text \"a\\\"\" 1,2 system 400 3 #11223344 scale-x=0.5 rotate=90", scene_text::op(&Op::Text(t)));
    let icon = Op::Icon { name: "x".into(), bx: s.bounds(), tint: c, rotation: 45.0, raster: false, tint_mask: false };
    assert_eq!("icon x 0,0,1,2 #11223344 rotate=45", scene_text::op(&icon));
    assert_eq!("path(M0,0 L1,0 Z)", scene_text::shape(&Shape::Path(vec![MoveTo(0.0, 0.0), LineTo(1.0, 0.0), Close])));
    let scene = Scene::new(
        1.0,
        1.0,
        Vec::new(),
        Vec::new(),
        vec![SlotNode::new("handwriting-pad".into(), None, r(0.0, 0.0, 1.0, 1.0))],
    );
    assert_eq!("scene 1x1\nslot handwriting-pad 0,0,1,1\n", scene_text::of(&scene));
}

fn parse(s: &str) -> Option<ShapePath> {
    ShapePath::parse(s)
}

fn flat(p: &ShapePath, b: Rect) -> Shape {
    p.flatten(b, TOLERANCE)
}

fn ops(s: &Shape) -> &[PathOp] {
    match s {
        Shape::Path(o) => o,
        x => panic!("{x:?}"),
    }
}

// `shape="path(…)"` read as SVG's path data, 0–1 in the face's box
#[test]
fn a_path_reads_as_svgs() {
    let square = parse("M0 0 H1 V1 H0 Z").unwrap();
    // an exponent is read; an 'e' with no digits is no number
    assert!(parse("M0 0 H1e0 V5e-1 H0 Z").is_some());
    assert!(parse("M0 0 H1e V1 H0 Z").is_none());
    let bx = r(10.0, 20.0, 110.0, 70.0);
    assert_eq!(
        vec![MoveTo(10.0, 20.0), LineTo(110.0, 20.0), LineTo(110.0, 70.0), LineTo(10.0, 70.0), Close],
        ops(&flat(&square, bx))
    );
    // relative, commas, implicit lines after a move, SVG's ".5.5" (two numbers): the same outline
    assert_eq!(Some(square), parse("m0,0 h1 v1 h-1 z"));
    assert_eq!(parse("M0 0 L1 0 L1 1 L0 1 Z"), parse("M0 0 1 0 1 1 0 1Z"));
    assert_eq!(parse("M0.5 0.5 L1 1 L0 1 Z"), parse("M.5.5L1 1 0 1z"));
    assert_eq!(parse("M0.5 0 L1 1 L0 1 Z"), parse("m.5 0 l.5 1 h-1 z"));
    // every point to six decimals, a second Z in a row dropped
    assert_eq!(parse("M0.1 0 L0.3 0 L0.123457 1 Z"), parse("m.1 0 h.2 L.1234567 1 Z z Z"));
    // a Z goes back to its sub-path's start; two sub-paths, each its own outline
    let two = flat(&parse("M0 0 H.4 V1 Z M.6 0 H1 V1 Z").unwrap(), r(0.0, 0.0, 10.0, 10.0));
    assert_eq!(2, ops(&two).iter().filter(|o| matches!(o, MoveTo(..))).count());
    assert!(two.contains(3.5, 5.0) && !two.contains(5.0, 5.0) && two.contains(9.5, 5.0));
    // a curve starts where the last ended, ends where it says
    let curved = flat(&parse("M0 1 Q.5 0 1 1 C1 .5 0 .5 0 1 Z").unwrap(), bx);
    assert_eq!(MoveTo(10.0, 70.0), ops(&curved)[0]);
    assert!(ops(&curved).contains(&LineTo(110.0, 70.0)));
}

#[test]
fn a_bad_path_is_refused() {
    for p in [
        "",
        " ",
        "Z",
        "L1 1",
        "0 0 L1 1",
        "M0 0 L1 1",
        "M0 0 Z",
        "M0 0 L1 1 Z",
        "M0 0 L.5 .5 L1 1 Z",
        "M0 0 H1 M0 1 H1",
        "m.2 .2 l.1 .1 l.2 .2 z",
        "M0 0 L1 0 L1 1 Z 0",
        "M0 0 L1.5 0 L1 1 Z",
        "M0 0 L1 0 L1 -0.1 Z",
        "M.5 .5 l.6 0 l0 .1 z",
        "M0 0 Q2 0 1 1 Z",
        "M0 0 L1 0 L1",
        "M0 0 C1 0 1 1 Z",
        "M0 0 A.5 .5 0 0 1 1 1 Z",
        "M0 0 S1 1 0 1 Z",
        "M0 0 L1 0 L1 1 Z x",
        "M0 0 L. 0 L1 1 Z",
        "M0 0 L- 0 L1 1 Z",
    ] {
        assert!(parse(p).is_none(), "\"{p}\"");
    }
    // 256 points at most, a curve's control points counted
    let lines: Vec<String> = (1..=254).map(|i| format!("L{} {:?}", i % 2, (i % 3) as f64 / 2.0)).collect();
    let lines = lines.join(" ");
    assert!(parse(&format!("M0 0 L1 1 {lines} Z")).is_some(), "256");
    assert!(parse(&format!("M0 0 L1 1 {lines} L0 1 Z")).is_none(), "257");
    let curves: Vec<&str> = (1..=85).map(|_| "C0 0 1 1 0 1").collect();
    assert!(parse(&format!("M0 0 L1 1 {} Z", curves.join(" "))).is_none(), "2 + 255");
    assert!(parse(&format!("M0 0 L1 1 L0 1 Z{}", " ".repeat(MAX_LENGTH))).is_none(), "too long");
}

#[test]
fn a_curve_is_flattened_within_half_a_pixel() {
    let (w, h) = (400.0, 300.0);
    let bx = r(0.0, 0.0, w, h);
    for data in [
        "M0 1 Q.5 0 1 1 Z",
        "M0 .5 C0 0 1 0 1 .5 C1 1 0 1 0 .5 Z",
        "M0 0 C1 0 0 1 1 1 L0 1 Z",
        "M.1 .1 Q.11 .1 .12 .1 L.1 .2 Z",
        "M0 0 C1 1 0 1 1 0 Z",
    ] {
        let p = parse(data).unwrap();
        let f = flat(&p, bx);
        let pts: Vec<(f64, f64)> = ops(&f)
            .iter()
            .filter_map(|o| match *o {
                MoveTo(x, y) | LineTo(x, y) => Some((x, y)),
                Close => None,
            })
            .collect();
        // each curve sampled finely: every sample within half a pixel of the polyline
        let (mut x, mut y) = (0.0, 0.0);
        for s in &p.segments {
            let samples: Vec<(f64, f64)> = (0..=1000)
                .map(|i| i as f64 / 1000.0)
                .filter_map(|t| {
                    let u = 1.0 - t;
                    match *s {
                        Segment::Quad(cx, cy, ex, ey) => Some((
                            u * u * x + 2.0 * u * t * cx * w + t * t * ex * w,
                            u * u * y + 2.0 * u * t * cy * h + t * t * ey * h,
                        )),
                        Segment::Cubic(c1x, c1y, c2x, c2y, ex, ey) => Some((
                            u * u * u * x + 3.0 * u * u * t * c1x * w + 3.0 * u * t * t * c2x * w + t * t * t * ex * w,
                            u * u * u * y + 3.0 * u * u * t * c1y * h + 3.0 * u * t * t * c2y * h + t * t * t * ey * h,
                        )),
                        _ => None,
                    }
                })
                .collect();
            let worst = samples
                .iter()
                .map(|&(sx, sy)| {
                    pts.windows(2)
                        .map(|ab| shape_path::distance(sx, sy, ab[0].0, ab[0].1, ab[1].0, ab[1].1))
                        .fold(f64::INFINITY, f64::min)
                })
                .fold(0.0, f64::max);
            assert!(worst <= TOLERANCE, "{data} {s:?}: {worst} px off");
            let end = match *s {
                Segment::Move(a, b) | Segment::Line(a, b) | Segment::Quad(_, _, a, b) => Some((a, b)),
                Segment::Cubic(_, _, _, _, a, b) => Some((a, b)),
                Segment::Close => None,
            };
            if let Some((ex, ey)) = end {
                x = ex * w;
                y = ey * h;
            }
        }
        assert!(pts.len() < 200, "{data}: a key's few edges ({})", pts.len());
    }
    // a curve with no bend is one edge
    let straight = flat(&parse("M0 0 Q.5 0 1 0 L1 1 Z").unwrap(), bx);
    assert_eq!(2, ops(&straight).iter().filter(|o| matches!(o, LineTo(..))).count());
    // one curve and its Z enclose something; a line and a sub-path of nothing beside an outline are fine
    assert!(parse("M0 1 Q.5 0 1 1 Z").is_some());
    assert!(parse("M0 0 L1 1 Z M0 0 H1 V1 Z").is_some());
    // crossing itself, its signed area nought, but filling some: a bowtie, a figure of eight
    assert!(parse("M0 0 L1 1 L1 0 L0 1 Z").is_some());
    assert!(parse("M.5 .5 C1 0 1 1 .5 .5 C0 0 0 1 .5 .5 Z").is_some());
    assert!(parse("M0 0 L1 1 V0 L0 1 Z M.2 .2 L.4 .4 Z").is_some(), "a line beside it");
}

// so many curves from corner to corner of a big box: no more than 1024 points in all, the whole path coarser
#[test]
fn a_flattened_path_has_a_thousand_points_at_most() {
    // a lens drawn over 42 times and a half: 256 points written, some 40 chords a curve at half a pixel
    let curves: Vec<&str> = (1..=85).map(|i| if i % 2 == 1 { "C1 0 1 0 1 1" } else { "C0 1 0 1 0 0" }).collect();
    let p = parse(&format!("M0 0 {}", curves.join(" "))).unwrap();
    let big = flat(&p, r(0.0, 0.0, 1000.0, 1000.0));
    let o = ops(&big);
    let points = o.iter().filter(|x| **x != Close).count();
    assert!((MAX_FLAT_POINTS / 2..=MAX_FLAT_POINTS).contains(&points), "{points} points");
    // each curve still ends where it says, the coarser chords between
    assert_eq!(43, o.iter().filter(|x| **x == LineTo(1000.0, 1000.0)).count());
    assert_eq!(42, o.iter().filter(|x| **x == LineTo(0.0, 0.0)).count());
    // at a key's size it is under the most: as fine as ever
    let small = flat(&p, r(0.0, 0.0, 50.0, 40.0));
    assert!((2 * 85..=MAX_FLAT_POINTS).contains(&ops(&small).len()), "{} points", ops(&small).len());
}

#[test]
fn a_rounded_outline_and_its_tail() {
    let bx = r(0.0, 0.0, 100.0, 60.0);
    assert_eq!(bx, shape_path::rounded_outline(bx, &NO_RADII, None, TOLERANCE).bounds());
    let round = shape_path::rounded_outline(bx, &[10.0; 4], None, TOLERANCE);
    assert_eq!(bx, round.bounds());
    assert!(!round.contains(0.5, 0.5), "its corner cut");
    // a corner's points on its circle
    for p in ops(&round) {
        if let LineTo(x, y) = *p
            && x > 90.0
            && y < 10.0
        {
            assert!(((x - 90.0).hypot(y - 10.0) - 10.0).abs() < 1e-9, "{p:?}");
        }
    }
    let tailed = shape_path::rounded_outline(bx, &[10.0; 4], Some((8.0, 12.0)), TOLERANCE);
    assert_eq!(r(0.0, 0.0, 100.0, 72.0), tailed.bounds());
    assert!(tailed.contains(50.0, 70.0) && !tailed.contains(42.0, 70.0), "a tail down from its middle");
    // moved: every point as much
    let moved = round.moved(3.0, -2.0);
    assert_eq!(round.bounds().moved(3.0, -2.0), moved.bounds());
    assert_eq!(ops(&round).len(), ops(&moved).len());
    assert_eq!(
        Shape::Rect(r(3.0, -2.0, 103.0, 58.0), [1.0, 2.0, 3.0, 4.0]),
        Shape::Rect(bx, [1.0, 2.0, 3.0, 4.0]).moved(3.0, -2.0)
    );
}
