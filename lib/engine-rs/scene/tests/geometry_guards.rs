//! The engine's guards at the edges of its geometry and paint (no stop drawn, corners
//! unequal, a squeeze on a squeeze, nothing spaced), each a case only its guard gets right.
use std::rc::Rc;
use youmo_scene::engine::content;
use youmo_scene::engine::drawn::Part;
use youmo_scene::engine::measure::{FixedMeasurer, TextMeasurer};
use youmo_scene::engine::paint::Paint;
use youmo_scene::engine::window_looks::WindowLooks;
use youmo_scene::scene::Op;
use youmo_scene::shape::{Rect, Shape};
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::{Cascade, Cascades, TextLook};
use youmo_scene::theme::colors::{Argb, ColorExpr};
use youmo_scene::theme::selector::{Set, Target};
use youmo_scene::theme::values::{self, Fill};

fn source() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../keyboard-scene/src/commonTest/data/material-light.xml"
    ))
    .expect("material-light")
}

fn theme(text: &str) -> Rc<Theme> {
    Rc::new(youmo_scene::theme::reader::theme_plain(text).or_null().expect("reads"))
}

fn square() -> Shape {
    Shape::Rect(Rect::new(0.0, 0.0, 10.0, 10.0), [0.0; 4])
}

// a gradient whose every stop is transparent draws nothing, as a transparent solid does
#[test]
fn a_gradient_of_nothing_but_transparent_is_not_drawn() {
    let t = theme(&source());
    let paint = Paint { theme: &t, density: 1.0, bare: None };
    let clear = ColorExpr::Literal(Argb::TRANSPARENT);
    let none = Fill::Linear { angle: 90.0, stops: vec![(clear.clone(), 0.0), (clear.clone(), 100.0)] };
    assert!(paint.fill(&square(), Some(&none)).is_none());
    let some = Fill::Linear {
        angle: 90.0,
        stops: vec![(clear, 0.0), (ColorExpr::Literal(Argb(0xff000000_u32 as i32)), 100.0)],
    };
    assert!(paint.fill(&square(), Some(&some)).is_some());
}

// a theme writes a stop's place in percent, the painters take 0..1; one written before the stop ahead of it is moved up to it (CSS)
// @Uat("ST-266")
#[test]
fn a_gradients_stops_are_placed_as_the_theme_writes_them() {
    let t = theme(&source());
    let paint = Paint { theme: &t, density: 1.0, bare: None };
    let at = |fill: &str| match paint.fill(&square(), values::fill(fill).as_ref()) {
        Some(Op::Gradient { stops, .. }) => stops.iter().map(|s| s.1).collect::<Vec<_>>(),
        o => panic!("{o:?}"),
    };
    assert_eq!(vec![0.0, 0.5, 1.0], at("linear(90deg, #ff0000 0%, #00ff00 50%, #0000ff 100%)"));
    assert_eq!(vec![0.6, 0.6, 1.0], at("linear(90deg, #ff0000 60%, #00ff00 20%, #0000ff 100%)"));
}

// a frame's corners set unequal: the window rounded as its roundest corner
#[test]
fn a_frames_unequal_corners_give_its_roundest() {
    let s = source().replace("</theme>", "<style select=\"frame\" radius=\"2dp 9dp 4dp 1dp\"/>\n</theme>");
    assert_eq!(9.0, WindowLooks::new(Cascades::new(theme(&s))).frame(&Set::new()).radius_dp);
}

// squeezed again, the squeeze is on top of the one it had, not instead of it
#[test]
fn a_text_squeezed_twice_is_squeezed_by_both() {
    let t = theme(&source());
    let target = Target {
        board: Some("qwerty".into()),
        key: Some("q".into()),
        role: Some("q".into()),
        part: Some("label".into()),
        ..Target::widget("key")
    };
    let values = Cascade::new(t.clone(), &Set::new()).of(&target);
    let look = TextLook::new(&values, &t);
    let m = content::measure(&FixedMeasurer, "Pinyin", &look, 400, 20.0);
    let half = m.squeezed(m.bx.width() / 2.0);
    let quarter = half.squeezed(m.bx.width() / 4.0);
    let texts = quarter.from(0.0, 0.0, Part::Label).texts;
    assert_eq!(1, texts.len());
    assert!((texts[0].scale_x - 0.25).abs() < 1e-9, "{}", texts[0].scale_x);
}

// letter spacing on no text at all leaves it as it is (no ink turned inside out)
#[test]
fn no_text_spaced_is_no_text_at_all() {
    assert_eq!(FixedMeasurer.measure("", "sans", 400, 20.0), FixedMeasurer.measure_spaced("", "sans", 400, 20.0, 0.5));
}
