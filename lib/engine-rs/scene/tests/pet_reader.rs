//! Kotlin `PetReaderTest`: `<pet>` as theme.xml writes it, each attribute's bounds, and anything wrong a warning that
//! leaves the pet out, never the theme.
use std::path::PathBuf;
use youmo_scene::pet::{self as limits, Align, Name, Pet, PetState, Place};
use youmo_scene::theme::Theme;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::writer;

const IDLE: &str = r#"<state name="idle" sheet="pet-idle.png" frames="4" columns="4" fps="4"/>"#;

fn material_light() -> String {
    let p =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonTest/data/material-light.xml");
    std::fs::read_to_string(p).unwrap()
}

fn source(pet: &str) -> String {
    material_light().replace("</theme>", &format!("{pet}\n</theme>"))
}

fn pet(attrs: &str, states: &[&str]) -> String {
    let states = if states.is_empty() { IDLE.to_string() } else { states.concat() };
    format!("<pet{attrs}>{states}</pet>")
}

fn read(pet: &str) -> Theme {
    let r = theme_plain(&source(pet));
    r.value().cloned().unwrap_or_else(|| panic!("{:?}", r.problems()))
}

fn the_pet(p: &str) -> Pet {
    read(p).pet.expect("a pet")
}

fn warnings(pet: &str) -> Vec<String> {
    theme_plain(&source(pet))
        .warnings()
        .iter()
        .map(|w| w.message.clone())
        .filter(|m| !m.starts_with("the theme uses what "))
        .collect()
}

fn left_out(pet: &str, why: &str) {
    assert!(read(pet).pet.is_none(), "left out: {why}");
    let w = warnings(pet);
    assert!(w.iter().any(|m| m.starts_with("<pet> left out:") && m.contains(why)), "{w:?} says {why}");
}

fn state(sheet: &str, frames: i32, columns: i32, fps: i32, looped: bool) -> PetState {
    PetState { sheet: sheet.into(), frames, columns, fps, looped }
}

fn placed(p: &Pet) -> (f64, f64, f64) {
    (p.size_dp, p.offset_x_dp, p.offset_y_dp)
}

#[test]
fn the_designs_example_reads() {
    let p = the_pet(
        r#"<pet place="keyboard" align="top-end" size="48dp" offset-x="-4dp" offset-y="2dp">
          <state name="idle"   sheet="pet-idle.png"  frames="4" columns="4" fps="4"/>
          <state name="typing" sheet="pet-peck.png"  frames="6" columns="6" fps="12"/>
          <state name="delete" sheet="pet-shake.png" frames="5" fps="12"/>
          <state name="sleep"  sheet="pet-sleep.png" frames="4" fps="2" loop="true"/>
        </pet>"#,
    );
    assert_eq!(Place::Keyboard, p.place);
    assert_eq!(Align::TopEnd, p.align);
    assert_eq!((48.0, -4.0, 2.0), placed(&p));
    assert_eq!(Some(&state("pet-shake.png", 5, 5, 12, false)), p.state(Name::Delete));
    assert_eq!(Some(&state("pet-sleep.png", 4, 4, 2, true)), p.state(Name::Sleep));
    assert_eq!(2, state("a.png", 5, 3, 8, false).rows());
}

#[test]
fn defaults_are_the_tables_ones() {
    let p = the_pet(&pet("", &[r#"<state name="idle" sheet="i.webp"/>"#, r#"<state name="enter" sheet="e.png"/>"#]));
    assert_eq!(Place::Keyboard, p.place);
    assert_eq!(Align::TopEnd, p.align);
    assert_eq!((limits::DEFAULT_SIZE_DP, 0.0, 0.0), placed(&p));
    assert_eq!(&state("i.webp", 1, 1, 8, true), p.idle());
    assert_eq!(Some(&state("e.png", 1, 1, 8, false)), p.state(Name::Enter));
}

#[test]
fn sizes_offsets_and_fps_out_of_range_are_clamped_with_a_warning() {
    let p = the_pet(&pet(
        r#" size="80dp" offset-x="-40dp" offset-y="33dp""#,
        &[r#"<state name="idle" sheet="i.png" fps="40"/>"#],
    ));
    assert_eq!((64.0, -32.0, 32.0), placed(&p));
    assert_eq!(30, p.idle().fps);
    let w = warnings(&pet(
        r#" size="8dp" offset-x="-40dp" offset-y="33dp""#,
        &[r#"<state name="idle" sheet="i.png" fps="0"/>"#],
    ));
    assert_eq!(4, w.len(), "{w:?}");
    assert_eq!(16.0, the_pet(&pet(r#" size="8dp""#, &[])).size_dp);
    assert_eq!(1, the_pet(&pet("", &[r#"<state name="idle" sheet="i.png" fps="0"/>"#])).idle().fps);
    assert_eq!((16.0, 32.0, -32.0), placed(&the_pet(&pet(r#" size="16dp" offset-x="32dp" offset-y="-32dp""#, &[]))));
    assert!(warnings(&pet(r#" size="64dp""#, &[])).is_empty());
}

#[test]
fn a_bad_place_align_or_length_leaves_the_pet_out() {
    left_out(&pet(r#" place="corner""#, &[]), "place=");
    left_out(&pet(r#" align="middle""#, &[]), "align=");
    left_out(&pet(r#" size="big""#, &[]), "size=");
    left_out(&pet(r#" colour="red""#, &[]), "unknown attribute colour=");
    let w = warnings(&pet(r#" place="bar-end" align="top-start""#, &[]));
    assert!(w.iter().any(|m| m == "<pet>: align= does nothing at the bar's end"), "{w:?}");
    let bar = pet(r#" place="bar-end" offset-x="4dp" offset-y="-2dp""#, &[]);
    let p = the_pet(&bar);
    assert_eq!((Place::BarEnd, 0.0, 0.0), (p.place, p.offset_x_dp, p.offset_y_dp));
    assert_eq!(2, warnings(&bar).iter().filter(|m| m.contains("does nothing at the bar's end")).count());
}

#[test]
fn frames_and_columns_out_of_range_are_errors() {
    for (s, why) in [
        (r#"<state name="idle" sheet="i.png" frames="0"/>"#, "frames="),
        (r#"<state name="idle" sheet="i.png" frames="25"/>"#, "frames="),
        (r#"<state name="idle" sheet="i.png" frames="4" columns="5"/>"#, "columns="),
        (r#"<state name="idle" sheet="i.png" frames="4" columns="0"/>"#, "columns="),
        (r#"<state name="idle" sheet="i.png" loop="yes"/>"#, "loop="),
    ] {
        left_out(&pet("", &[s]), why);
    }
    let p = the_pet(&pet("", &[r#"<state name="idle" sheet="i.png" frames="24" columns="1"/>"#]));
    assert_eq!(&state("i.png", 24, 1, 8, true), p.idle());
}

#[test]
fn a_state_missing_twice_or_unknown() {
    left_out(&pet("", &[r#"<state name="typing" sheet="t.png"/>"#]), "needs a <state name=\"idle\">");
    left_out(&pet("", &[IDLE, IDLE]), "the state idle is given twice");
    left_out(&pet("", &[IDLE, "<frame/>"]), "<frame> is not allowed in <pet>");
    left_out(&pet("", &[r#"<state sheet="i.png"/>"#]), "name= is required");
    // a later version's state is not read at all
    let later = pet("", &[IDLE, r#"<state name="dance" sheet="d.png" tempo="fast"/>"#]);
    assert_eq!(vec![Name::Idle], the_pet(&later).states.iter().map(|(n, _)| *n).collect::<Vec<_>>());
    assert!(warnings(&later).iter().any(|m| m.contains("the state dance is not one this version knows, ignored")));
}

#[test]
fn a_sheet_is_a_plain_png_or_webp_name() {
    left_out(&pet("", &[r#"<state name="idle" sheet="pets/idle.png"/>"#]), "sheet=");
    left_out(&pet("", &[r#"<state name="idle" sheet="..\idle.png"/>"#]), "sheet=");
    left_out(&pet("", &[r#"<state name="idle" sheet="idle.gif"/>"#]), "is not a .png or .webp");
    left_out(&pet("", &[r#"<state name="idle"/>"#]), "sheet= is required");
}

#[test]
fn idle_always_loops() {
    let p = r#"<state name="idle" sheet="i.png" loop="false"/>"#;
    assert!(the_pet(&pet("", &[p])).idle().looped);
    assert!(warnings(&pet("", &[p])).iter().any(|m| m.contains("loop=\"false\" on idle is taken as true")));
    let sleep = the_pet(&pet("", &[IDLE, r#"<state name="sleep" sheet="s.png" loop="false"/>"#]));
    assert!(!sleep.state(Name::Sleep).unwrap().looped);
}

#[test]
fn over_ninety_six_frames_in_all_is_an_error() {
    let four: Vec<String> =
        Name::ALL[..4].iter().map(|n| format!(r#"<state name="{0}" sheet="{0}.png" frames="24"/>"#, n.id())).collect();
    let four: Vec<&str> = four.iter().map(String::as_str).collect();
    assert_eq!(96, limits::total(&the_pet(&pet("", &four))));
    let mut five = four.clone();
    five.push(r#"<state name="sleep" sheet="s.png"/>"#);
    left_out(&pet("", &five), "over 96 frames in all");
}

#[test]
fn given_twice_is_left_out() {
    let twice = format!("{}{}", pet("", &[]), pet("", &[]));
    assert!(read(&twice).pet.is_none());
    assert!(warnings(&twice).iter().any(|m| m.contains("<pet> given twice")));
}

#[test]
fn a_wrong_pet_leaves_the_rest_of_the_theme_as_it_is() {
    let t = read(&pet("", &[r#"<state name="typing" sheet="t.png"/>"#]));
    let plain = theme_plain(&material_light()).or_null().unwrap();
    assert_eq!(plain.styles.len(), t.styles.len());
    assert_eq!(plain.colors, t.colors);
    // out of order is still the theme's error, as any element's
    let out = theme_plain(&material_light().replace("<colors", &format!("{}\n<colors", pet("", &[]))));
    assert!(out.problems().iter().any(|p| p.message.contains("out of order")), "{:?}", out.problems());
}

#[test]
fn written_and_read_back_it_is_the_same() {
    let all: Vec<String> = Name::ALL
        .iter()
        .map(|n| format!(r#"<state name="{0}" sheet="{0}&amp;1.png" frames="3" columns="2" fps="5"/>"#, n.id()))
        .collect();
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    for attrs in [
        r#" size="48.5dp" offset-x="-4dp" offset-y="2dp" align="bottom-start""#,
        r#" place="bar-end" size="20dp""#,
        r#" place="bar-end" align="top-start""#,
        r#" place="above" align="top-start" size="56dp" offset-x="8dp" offset-y="32dp""#,
        "",
    ] {
        let t = read(&pet(attrs, &all));
        let written = writer::write(&t).unwrap();
        let again = theme_plain(&written).or_null().unwrap();
        assert_eq!(t.pet, again.pet, "{attrs}");
        assert_eq!(written, writer::write(&again).unwrap());
    }
    let plain = theme_plain(&material_light()).or_null().unwrap();
    assert!(!writer::write(&plain).unwrap().contains("pet"));
}

#[test]
fn above_pet_stands_on_the_top_edge_and_sinks_into_the_bar() {
    let p = the_pet(&pet(r#" place="above" align="top-start" size="56dp" offset-x="8dp" offset-y="20dp""#, &[]));
    assert_eq!((Place::Above, Align::TopStart), (p.place, p.align));
    assert_eq!((56.0, 8.0, 20.0), placed(&p));
    assert_eq!(Align::TopEnd, the_pet(&pet(r#" place="above""#, &[])).align);
    assert!(warnings(&pet(r#" place="above" align="top-end" offset-y="32dp""#, &[])).is_empty());
}

#[test]
fn above_a_bottom_align_or_an_upward_offset_is_a_warning() {
    let bottom = pet(r#" place="above" align="bottom-start""#, &[]);
    assert_eq!(Align::TopStart, the_pet(&bottom).align);
    assert_eq!(
        vec!["<pet>: align=\"bottom-start\" is taken as top-start: above, the pet stands on the top edge"],
        warnings(&bottom)
    );
    assert_eq!(Align::TopEnd, the_pet(&pet(r#" place="above" align="bottom-end""#, &[])).align);
    let up = pet(r#" place="above" offset-y="-8dp""#, &[]);
    assert_eq!(0.0, the_pet(&up).offset_y_dp);
    assert_eq!(
        vec!["<pet>: offset-y=\"-8dp\" is taken as 0: above, offset-y sinks the pet into the bar, 0–32dp"],
        warnings(&up)
    );
    let out = pet(r#" place="above" offset-x="-8dp""#, &[]);
    assert_eq!(0.0, the_pet(&out).offset_x_dp);
    assert_eq!(
        vec!["<pet>: offset-x=\"-8dp\" is taken as 0: above, the pet stays over the keyboard, 0–32dp"],
        warnings(&out)
    );
    assert_eq!(-8.0, the_pet(&pet(r#" offset-x="-8dp""#, &[])).offset_x_dp, "on the keyboard: as written");
}

#[test]
fn the_tap_and_drag_states_are_read() {
    let states = [
        r#"<state name="tap" sheet="t.png" frames="3"/>"#,
        r#"<state name="drag" sheet="d.png" frames="2" loop="true"/>"#,
    ];
    let p = the_pet(&pet("", &[IDLE, states[0], states[1]]));
    assert_eq!(Some(&state("t.png", 3, 3, 8, false)), p.state(Name::Tap));
    assert_eq!(Some(&state("d.png", 2, 2, 8, true)), p.state(Name::Drag));
    // dragged only above: elsewhere kept but said; tapped anywhere
    assert_eq!(
        vec!["<pet>: the state drag plays only on a pet standing above (place=\"above\"), ignored here"],
        warnings(&pet("", &[IDLE, states[0], states[1]]))
    );
    assert!(warnings(&pet(r#" place="above""#, &[IDLE, states[0], states[1]])).is_empty());
}

#[test]
fn the_dark_version_and_a_packs_paths_keep_it() {
    let t = read(&pet("", &[]));
    assert_eq!(t.pet, t.variant(!t.dark).pet);
    assert_eq!("/p/pet-idle.png", t.with_paths(&|f| format!("/p/{f}")).pet.unwrap().idle().sheet);
}
