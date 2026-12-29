//! The window around the keys, read from a theme.
mod common;
use std::rc::Rc;
use youmo_scene::engine::window_looks::{Frame, Handle, Line, SideButton, WindowLooks, handle_color};
use youmo_scene::kt::oget;
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::selector::Set;

fn source() -> String {
    std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../keyboard-scene/src/commonTest/data/material-light.xml"
    ))
    .expect("material-light")
}

fn theme(styles: &[&str]) -> Rc<Theme> {
    let s = source().replace("</theme>", &format!("{}\n</theme>", styles.join("\n")));
    Rc::new(youmo_scene::theme::reader::theme_plain(&s).or_null().expect("reads"))
}

fn looks(styles: &[&str]) -> WindowLooks {
    WindowLooks::new(Cascades::new(theme(styles)))
}

fn set(s: &[&str]) -> Set {
    s.iter().map(|x| x.to_string()).collect()
}

fn argb(v: u32) -> Argb {
    Argb(v as i32)
}

#[test]
fn the_frame_not_set_is_as_round_as_the_keys_on_their_margins() {
    let l = looks(&[]);
    assert_eq!(
        Frame { radius_dp: 7.0, round: false, border: None, elevation_dp: 6.0, shadow_color: None },
        l.frame(&set(&[]))
    );
    assert_eq!(7.0, l.frame(&set(&["landscape"])).radius_dp);
    assert_eq!(3.0, l.frame(&set(&["flat"])).radius_dp, "flat: the margin alone");
    assert_eq!(3.0, l.frame(&set(&["flat", "landscape", "dark"])).radius_dp);
    let square = looks(&[r#"<style select="key" radius="0"/>"#]);
    assert_eq!(0.0, square.frame(&set(&[])).radius_dp);
    assert_eq!(0.0, square.frame(&set(&["flat"])).radius_dp);
    assert_eq!(
        10.0,
        looks(&[r#"<style select="key" radius="2dp 9dp 0 0" inset="5dp 6dp 1dp 8dp"/>"#]).frame(&set(&[])).radius_dp
    );
    assert_eq!(3.0, looks(&[r#"<style select="key" radius="50%"/>"#]).frame(&set(&[])).radius_dp);
    assert_eq!(7.0, looks(&[r#"<style select="key.function" radius="12dp"/>"#]).frame(&set(&[])).radius_dp);
    assert_eq!(15.0, looks(&[r#"<style select="@floating key.letter" radius="12dp"/>"#]).frame(&set(&[])).radius_dp);
}

#[test]
fn the_frame_a_theme() {
    let l = looks(&[
        r##"<style select="frame" radius="12dp" border="2dp @keyText" shadow="0 0 10dp #80ff0000"/>"##,
        r#"<style select="@landscape frame" radius="50%" shadow="none" border="none"/>"#,
    ]);
    let border = Some(Line { width_dp: 2.0, color: argb(0xff37474f) });
    assert_eq!(
        Frame { radius_dp: 12.0, round: false, border, elevation_dp: 10.0, shadow_color: Some(argb(0x80ff0000)) },
        l.frame(&set(&[]))
    );
    assert_eq!(
        Frame { radius_dp: 0.0, round: true, border: None, elevation_dp: 0.0, shadow_color: None },
        l.frame(&set(&["landscape"]))
    );
    assert_eq!(9.0, looks(&[r#"<style select="@floating frame" radius="9dp"/>"#]).frame(&set(&[])).radius_dp);
}

#[test]
fn the_handle_not_set_is_the_apps_of_before() {
    let l = looks(&[]);
    let strip = Argb::of(0xff, 211, 215, 218);
    let grip = argb(0xff7a858a);
    assert_eq!(
        Handle { fill: Some(strip), color: grip, icon_color: grip, width_dp: 36.0, height_dp: 4.0 },
        l.handle(&set(&[]), true)
    );
    assert_eq!(
        Handle { fill: None, color: grip, icon_color: grip, width_dp: 36.0, height_dp: 4.0 },
        l.handle(&set(&[]), false)
    );
    assert_eq!(argb(0xFFE6E6E6), handle_color(argb(0xFFFFFFFF), argb(0xFF000000)));
    assert_eq!(argb(0xFF1A1A1A), handle_color(argb(0xFF000000), argb(0xFFFFFFFF)));
    assert_eq!(argb(0x80F2ECE9), handle_color(argb(0x80FFFFFF), argb(0x00804020)));
    assert_eq!(Argb::of(0x40, 26, 26, 26), handle_color(Argb::of(0x40, 0, 0, 0), Argb::of(0xff, 255, 255, 255)));
}

#[test]
fn the_handle_a_theme() {
    let styles = [
        r##"<style select="handle" fill="@keyboard" color="#ff0000" icon-color="#00ff00" width="48dp" height="6dp"/>"##,
        r##"<style select="@dark handle" color="#0000ff"/>"##,
    ];
    let t = theme(&styles);
    let keyboard = *oget(&t.colors, "keyboard").expect("keyboard");
    let l = looks(&styles);
    assert_eq!(
        Handle {
            fill: Some(keyboard),
            color: argb(0xffff0000),
            icon_color: argb(0xff00ff00),
            width_dp: 48.0,
            height_dp: 6.0
        },
        l.handle(&set(&[]), true)
    );
    assert_eq!(Some(keyboard), l.handle(&set(&[]), false).fill, "the bottom one's set too");
    assert_eq!(argb(0xff0000ff), l.handle(&set(&["dark"]), true).color);
    assert_eq!(
        argb(0xffff0000),
        looks(&[r##"<style select="handle" color="#ff0000"/>"##]).handle(&set(&[]), true).icon_color
    );
}

#[test]
fn a_side_button() {
    let plain = looks(&[]).side_button(&set(&["one-handed"]));
    assert_eq!(
        SideButton {
            fill: None,
            icon_color: argb(0xff7a858a),
            circle: true,
            radius_dp: 0.0,
            round: false,
            pressed: argb(0x1f000000)
        },
        plain
    );
    let s = [
        r##"<style select="side-button" fill="@key" icon-color="@keyText" shape="rect" radius="8dp" overlay="#33000000"/>"##,
    ];
    let key = *oget(&theme(&s).colors, "key").expect("key");
    assert_eq!(
        SideButton {
            fill: Some(key),
            icon_color: argb(0xff37474f),
            circle: false,
            radius_dp: 8.0,
            round: false,
            pressed: argb(0x33000000)
        },
        looks(&s).side_button(&set(&["one-handed"]))
    );
    assert_eq!(
        argb(0x44000000),
        looks(&[r##"<style select="side-button:pressed" overlay="#44000000"/>"##]).side_button(&set(&[])).pressed
    );
    let both = looks(&[
        r##"<style select="side-button:pressed" overlay="#44000000"/>"##,
        r##"<style select="side-button" overlay="#33000000"/>"##,
    ]);
    assert_eq!(argb(0x44000000), both.side_button(&set(&[])).pressed, "the state's, more specific, wins");
}

#[test]
fn the_navigation_bar_follows_unless_set() {
    assert_eq!(None, looks(&[]).navbar(&set(&[])));
    let s = [r#"<style select="navbar" color="@bar"/><style select="@landscape navbar" color="follow"/>"#];
    assert_eq!(oget(&theme(&s).colors, "bar").copied(), looks(&s).navbar(&set(&[])));
    assert_eq!(None, looks(&s).navbar(&set(&["landscape"])), "follow, later, wins");
}

#[test]
fn the_keyboards_bottom_is_the_one_colour_its_fill_lays_there() {
    let material = theme(&[]);
    assert_eq!(oget(&material.colors, "background").copied(), looks(&[]).keyboard_bottom(&set(&[])));
    assert_eq!(oget(&material.colors, "keyboard").copied(), looks(&[]).keyboard_bottom(&set(&["flat"])));
    let bottom =
        |fill: &str| looks(&[&format!(r#"<style select="keyboard" fill="{fill}"/>"#)]).keyboard_bottom(&set(&[]));
    assert_eq!(Some(argb(0x80202830)), bottom("#80202830"));
    assert_eq!(None, bottom("transparent"), "nothing laid: what is under it shows");
    assert_eq!(None, bottom("picture"), "the picture seen through");
    assert_eq!(Some(argb(0x40ff0000)), bottom("picture(0dp, 90%, #40ff0000)"));
    assert_eq!(None, bottom("image(k.png, 1 1 1 1)"));
    assert_eq!(Some(argb(0xff00ff00)), bottom("image(k.png, 1 1 1 1, #00ff00)"));
    assert_eq!(Some(argb(0xff0000ff)), bottom("linear(180deg, #ff0000 0%, #0000ff 100%)"));
    assert_eq!(Some(argb(0xff0000ff)), bottom("linear(180deg, #ff0000 0%, #0000ff 60%)"), "past the last stop");
    assert_eq!(Some(argb(0xffff0000)), bottom("linear(0deg, #ff0000 0%, #0000ff 100%)"));
    assert_eq!(Some(argb(0xff00ff00)), bottom("linear(90deg, #ff0000 0%, #00ff00 50%, #0000ff 100%)"));
    assert_eq!(
        Some(argb(0xff00ff00)),
        bottom("linear(180deg, #ff0000 0%, #0000ff 80%, #00ff00 40%)"),
        "a stop out of order"
    );
    assert_eq!(Some(argb(0xff000064)), bottom("linear(90deg, #000000 0%, #0000c8 100%)"));
    assert_eq!(Some(argb(0xff4000bf)), bottom("linear(135deg, #ff0000 0%, #0000ff 100%)"));
}

#[test]
fn the_split_gap_is_drawn_where_set() {
    use youmo_scene::scene::Op;
    let split = common::landscape();
    let plain = common::scene(&split, &theme(&[]));
    let red = |o: &Op| matches!(o, Op::Fill { color, .. } if *color == argb(0xffff0000));
    assert!(!plain.base.iter().any(red));
    let t = theme(&[r##"<style select="split-gap" fill="#ff0000" radius="2dp"/>"##]);
    let gapped = common::scene(&split, &t);
    let (gaps, rest): (Vec<Op>, Vec<Op>) = gapped.base.iter().cloned().partition(red);
    // the three rows of letters split in two, each its room between
    assert_eq!(3, gaps.len(), "{gaps:?}");
    for g in &gaps {
        let Op::Fill { shape: youmo_scene::shape::Shape::Rect(rect, radii), .. } = g else { panic!("{g:?}") };
        assert!(rect.left >= split.width * 0.25 && rect.right <= split.width * 0.75, "{rect:?}");
        assert_eq!(&[2.0 * common::DENSITY; 4], radii);
    }
    assert_eq!(plain.base, rest, "the rest as it was");
    assert_eq!(plain.keys, gapped.keys, "the keys as they were");
    assert!(!common::scene(&common::portrait(), &t).base.iter().any(red), "not split");
}

#[test]
fn the_windows_widgets_say_what_they_do_not_read() {
    let style = |select: &str, rest: &str| common::with_style(&[&format!("<style select=\"{select}\" {rest}/>")]);
    let warned = |select: &str, rest: &str| common::warnings(&style(select, rest));
    let refused = |select: &str, rest: &str| common::problems(&style(select, rest)).join("\n");
    assert!(refused("handle", "width=\"161dp\"").contains("width=\"161dp\" is not 0–160dp"));
    assert!(refused("handle", "height=\"25dp\"").contains("is not 0–24dp"));
    assert!(!refused("handle", "height=\"30%\"").is_empty());
    assert!(refused("bar", "height=\"6dp\"").contains("is not 80%–140%"));
    assert!(!refused("navbar", "color=\"folow\"").is_empty());
    for (select, rest, said) in [
        ("handle, bar", "height=\"6dp\"", "height= is not supported"),
        ("preview", "color=\"follow\"", "color=\"follow\" is the navigation bar's alone: ignored"),
        ("navbar, key", "color=\"follow\"", "navigation bar's alone"),
        ("frame", "shadow=\"0 2dp 8dp #000000\"", "its x and y are ignored"),
        ("navbar", "fill=\"#ff0000\"", "fill= on navbar does nothing: it reads color"),
        ("frame", "fill=\"#ff0000\"", "fill= on frame does nothing: it reads radius border shadow"),
        ("handle", "radius=\"4dp\"", "radius= on handle does nothing: it reads fill color icon-color width height"),
        (
            "side-button",
            "color=\"#ff0000\"",
            "color= on side-button does nothing: it reads fill icon-color shape radius overlay",
        ),
        ("split-gap, key", "color=\"#ff0000\"", "color= on split-gap does nothing: it reads fill radius"),
        // pressed, a side button's overlay alone; another state of the window, nothing
        ("side-button:pressed", "fill=\"#ff0000\"", "fill= on side-button:pressed does nothing: it reads overlay"),
        (
            "navbar:pressed",
            "color=\"#ff0000\"",
            "color= on navbar:pressed does nothing: it reads nothing in that state",
        ),
        ("handle:locked", "fill=\"#ff0000\"", "fill= on handle:locked does nothing: it reads nothing in that state"),
        (
            "side-button:disabled",
            "overlay=\"#ff0000\"",
            "overlay= on side-button:disabled does nothing: it reads nothing in that state",
        ),
    ] {
        let w = warned(select, rest);
        assert!(w.len() == 1 && w[0].contains(said), "{select} {rest}: {w:?}");
    }
    for (select, rest) in [
        ("handle", "width=\"0\" height=\"24dp\""),
        ("navbar", "color=\"follow\""),
        ("frame", "shadow=\"0 0 8dp #000000\""),
        ("frame", "radius=\"8dp\" border=\"1dp #ff0000\" shadow=\"none\""),
        ("handle", "fill=\"#ff0000\" color=\"#ff0000\" icon-color=\"#ff0000\" width=\"40dp\" height=\"4dp\""),
        ("side-button", "fill=\"#ff0000\" icon-color=\"#ff0000\" shape=\"rect\" radius=\"4dp\" overlay=\"#ff0000\""),
        ("side-button:pressed", "overlay=\"#ff0000\""),
        ("split-gap", "fill=\"#ff0000\" radius=\"4dp\""),
        ("@dark side-button", "fill=\"#ff0000\""),
    ] {
        assert_eq!(Vec::<String>::new(), warned(select, rest), "{select} {rest}");
    }
}
