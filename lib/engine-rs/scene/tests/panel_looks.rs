//! Kotlin PanelLooksTest: the panels, `clipboard`, `picker`, `editing`, `voice`, and the handwriting pad's ink and grid.
mod common;
use common::{forms, material_light, material_light_source, ok, problems, qwerty, theme, warnings, with_style};
use std::rc::Rc;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::pads;
use youmo_scene::engine::panel_looks::{self, Categories, Clipboard, Editing, Pad, PanelLooks, Voice};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::layout::reader;
use youmo_scene::scene::{Ink, Op, Scene};
use youmo_scene::scene_text;
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::selector::Set;
use youmo_scene::theme::values;

fn looks_in(t: Rc<Theme>) -> PanelLooks {
    PanelLooks::new(Cascades::new(t))
}

fn looks() -> PanelLooks {
    looks_in(material_light())
}

/// material-light with [style] added.
fn looks_with(style: &str) -> PanelLooks {
    looks_in(theme(&[style]))
}

fn set(s: &[&str]) -> Set {
    s.iter().map(|x| x.to_string()).collect()
}

fn none() -> Set {
    set(&[])
}

fn argb(v: u32) -> Argb {
    Argb(v as i32)
}

fn ws(style: &str) -> String {
    with_style(&[style])
}

// material-light's colours
const KEY_TEXT: u32 = 0xff37474f;
const CLIPBOARD_ENTRY: u32 = 0xfffbfbfc;
const BAR: u32 = 0xffe4e7e9;
const KEYBOARD: u32 = 0xffeceff1;
const ACCENT: u32 = 0xff5cb5ab;

#[test]
fn the_clipboard_not_set_is_the_apps_of_before() {
    // ThemeColors.entryRadius's: half the keys' radius (4dp), flat or not
    let want = Clipboard { fill: argb(CLIPBOARD_ENTRY), radius_dp: 2.0, round: false, color: argb(KEY_TEXT) };
    assert_eq!(want, looks().clipboard(&none()));
    assert_eq!(want, looks().clipboard(&set(&["flat", "dark", "landscape"])));
    assert_eq!(0.0, looks_with(r#"<style select="key" radius="0"/>"#).clipboard(&none()).radius_dp);
    assert_eq!(6.0, looks_with(r#"<style select="key" radius="12dp"/>"#).clipboard(&none()).radius_dp);
    // a pill's keys, a pill
    assert!(looks_with(r#"<style select="key" radius="50%"/>"#).clipboard(&none()).round);
}

#[test]
fn the_clipboard_a_theme() {
    let t = looks_with(
        r##"<style select="clipboard" fill="@altKey" radius="10dp" color="#ff0000"/><style select="@dark clipboard" fill="#000000" radius="50%"/>"##,
    );
    assert_eq!(
        Clipboard { fill: argb(0xffdfe2e4), radius_dp: 10.0, round: false, color: argb(0xffff0000) },
        t.clipboard(&none())
    );
    assert_eq!(
        Clipboard { fill: argb(0xff000000), radius_dp: 0.0, round: true, color: argb(0xffff0000) },
        t.clipboard(&set(&["dark"]))
    );
    // a fill but a colour's (a picture, a gradient): the default
    let gradient = looks_with(r#"<style select="clipboard" fill="linear(90deg, @key 0%, @altKey 100%)"/>"#);
    assert_eq!(argb(CLIPBOARD_ENTRY), gradient.clipboard(&none()).fill);
}

#[test]
fn the_picker_not_set_is_the_apps_of_before() {
    let side = looks().picker(&none(), true);
    assert_eq!(None, side.fill);
    // PickerSideUi's: the bar's colour, its text the keys' at 60%; the one shown the keyboard's, the text whole
    assert_eq!(Categories { fill: Some(argb(BAR)), color: argb(0x9937474f) }, side.categories);
    assert_eq!(Categories { fill: Some(argb(KEYBOARD)), color: argb(KEY_TEXT) }, side.selected);
    // PickerTabsUi's: on the bar's own, at 50%
    let tabs = looks().picker(&set(&["dark"]), false);
    assert_eq!(Categories { fill: None, color: argb(0x8037474f) }, tabs.categories);
    assert_eq!(Categories { fill: None, color: argb(KEY_TEXT) }, tabs.selected);
}

#[test]
fn the_picker_a_theme() {
    let t = looks_with(concat!(
        r##"<style select="picker" fill="#101010" color="#202020"/>"##,
        r##"<style select="picker categories" fill="#303030"/>"##,
        r##"<style select="picker:selected categories" fill="#404040" color="#505050"/>"##,
    ));
    for side in [true, false] {
        let p = t.picker(&none(), side);
        assert_eq!(Some(argb(0xff101010)), p.fill, "{side}");
        // the picker's colour its categories', inherited
        assert_eq!(Categories { fill: Some(argb(0xff303030)), color: argb(0xff202020) }, p.categories, "{side}");
        assert_eq!(Categories { fill: Some(argb(0xff404040)), color: argb(0xff505050) }, p.selected, "{side}");
    }
    // the categories' alone set: the one shown as they are (a cascade), but what it sets of its own
    let plain =
        looks_with(r##"<style select="picker categories" fill="#303030" color="#202020"/>"##).picker(&none(), true);
    assert_eq!(Categories { fill: Some(argb(0xff303030)), color: argb(0xff202020) }, plain.selected);
    // the state written after the part, as the format documents it
    let after = looks_with(r##"<style select="picker categories:selected" fill="#404040" color="#505050"/>"##)
        .picker(&none(), false);
    assert_eq!(Categories { fill: Some(argb(0xff404040)), color: argb(0xff505050) }, after.selected);
    // nothing but the min-app= it needs (theme_min_app.rs)
    let w = warnings(&ws(r#"<style select="picker categories:selected" fill="@key" color="@keyText"/>"#));
    assert_eq!(Vec::<String>::new(), w.into_iter().filter(|m| !m.contains("min-app")).collect::<Vec<_>>());
}

#[test]
fn the_category_shown_is_the_keys_text_opaque() {
    // the app's alpha(1f) of before: a key text half seen, the one shown whole; the others at their fade
    let t = material_light_source()
        .replace(r##"<color name="keyText" value="#37474f"/>"##, r##"<color name="keyText" value="#80212121"/>"##);
    let l = looks_in(Rc::new(ok(theme_plain(&t))));
    for side in [true, false] {
        let p = l.picker(&none(), side);
        assert_eq!(argb(0xff212121), p.selected.color);
        assert_eq!(
            if side { panel_looks::SIDE_FADE } else { panel_looks::TAB_FADE },
            (p.categories.color.0 as u32 >> 24) as i32
        );
    }
}

#[test]
fn the_editing_panel_not_set_is_the_apps_of_before() {
    assert_eq!(Editing { fill: None, radius_dp: None, round: false, key_radius_dp: 4.0 }, looks().editing(&none()));
    assert_eq!(4.0, looks().editing(&set(&["flat"])).key_radius_dp, "the keys' radius as set, flat or not");
    let t = looks_with(
        r#"<style select="editing" fill="@accentKey" radius="8.5dp"/><style select="@landscape editing" radius="50%"/>"#,
    );
    assert_eq!(
        Editing { fill: Some(argb(ACCENT)), radius_dp: Some(8.5), round: false, key_radius_dp: 4.0 },
        t.editing(&none())
    );
    assert_eq!(
        Editing { fill: Some(argb(ACCENT)), radius_dp: Some(0.0), round: true, key_radius_dp: 4.0 },
        t.editing(&set(&["landscape"]))
    );
    // pill keys, the buttons not set: pills too
    assert!(looks_with(r#"<style select="key" radius="50%"/>"#).editing(&none()).round);
}

#[test]
fn the_voice_mask_not_set_is_the_apps_of_before() {
    // VoiceStyle.mask's: the keyboard's colour at 0xE0 of its alpha; the pill the accent at 0x29, its bars the accent
    assert_eq!(
        Voice { fill: argb(0xe0eceff1), blur_dp: None, mic_fill: argb(0x295cb5ab), mic_color: argb(ACCENT) },
        looks().voice(&none())
    );
    assert_eq!(argb(0x70123456), panel_looks::mask(argb(0x80123456)), "0x80 × 0xE0 / 0xFF, truncated");
    let t = looks_with(concat!(
        r##"<style select="voice" fill="#80000000" blur="25dp" icon-color="#ff0000"/>"##,
        r#"<style select="@dark voice" blur="0"/><style select="voice mic" fill="@altKey"/>"#,
    ));
    // a theme's mask as it says, not made less translucent; the icon colour the mic's, inherited
    assert_eq!(
        Voice { fill: argb(0x80000000), blur_dp: Some(25.0), mic_fill: argb(0xffdfe2e4), mic_color: argb(0xffff0000) },
        t.voice(&none())
    );
    assert_eq!(Some(0.0), t.voice(&set(&["dark"])).blur_dp);
}

#[test]
fn the_blur_and_the_ink_in_range() {
    assert_eq!(
        Vec::<String>::new(),
        problems(&ws(r#"<style select="voice" blur="0"/><style select="key" ink-width="1dp"/>"#))
    );
    for attr in [r#"blur="25.5dp""#, r#"blur="-1dp""#, r#"blur="12""#] {
        let p = problems(&ws(&format!(r#"<style select="voice" fill="@key" {attr}/>"#)));
        assert!(p.len() == 1 && p[0].contains("blur="), "{attr}: {p:?}");
    }
    for attr in [
        r#"ink-width="0""#,
        r#"ink-width="0.5dp""#,
        r#"ink-width="8.5dp""#,
        r#"grid="yes""#,
        r#"ink-color="rgb(0,0,0)""#,
    ] {
        let p = problems(&ws(&format!(r#"<style select="handwriting/pad" fill="@key" {attr}/>"#)));
        let name = attr.split('=').next().unwrap();
        assert!(p.len() == 1 && p[0].contains(name), "{attr}: {p:?}");
    }
    assert_eq!(
        vec!["<style>: @keyShadw is no colour".to_string()],
        problems(&ws(r#"<style select="handwriting/pad" grid-color="@keyShadw"/>"#))
    );
    let known = values::properties();
    for p in ["blur", "ink-color", "ink-width", "grid-color", "grid"] {
        assert!(known.iter().any(|k| k == p) && !values::RESERVED_NAMES.contains(&p), "{p}");
    }
}

#[test]
fn what_a_panel_does_not_read_is_warned_of() {
    let w = |s: &str| warnings(&ws(s));
    let one = |s: &str| vec![s.to_string()];
    let empty = Vec::<String>::new();
    assert_eq!(empty, w(r#"<style select="clipboard" fill="@key" radius="2dp" color="@keyText"/>"#));
    assert_eq!(empty, w(r#"<style select="picker:selected categories, picker" fill="@key" color="@keyText"/>"#));
    assert_eq!(
        one("shadow= on clipboard does nothing: it reads fill radius color"),
        w(r##"<style select="clipboard" shadow="0 1dp 0 #000000"/>"##)
    );
    assert_eq!(
        one("radius= on voice mic does nothing: it reads fill icon-color"),
        w(r#"<style select="voice mic" radius="2dp"/>"#)
    );
    assert_eq!(
        one("fill= on editing:pressed does nothing: it reads nothing in that state"),
        w(r#"<style select="editing:pressed" fill="@key"/>"#)
    );
    // the blur the voice mask's alone, the ink and grid a key's (the pad's)
    assert_eq!(one("blur= on key does nothing: it is the voice mask's"), w(r#"<style select="key" blur="4dp"/>"#));
    assert_eq!(
        one("grid= on keyboard does nothing: it is the handwriting ink's (handwriting/pad)"),
        w(r#"<style select="keyboard" grid="true"/>"#)
    );
    assert_eq!(
        one("grid= on clipboard does nothing: it reads fill radius color"),
        w(r#"<style select="clipboard" grid="true"/>"#)
    );
    // the one shown with no part: the colour its categories inherit, no fill of its own
    assert_eq!(
        one("fill= on picker:selected does nothing: it reads color"),
        w(r#"<style select="picker:selected" fill="@key" color="@keyText"/>"#)
    );
    // a window widget's warned of once, by what it reads
    let handle = w(r#"<style select="handle" ink-color="@keyText"/>"#);
    assert!(handle.len() == 1 && handle[0].starts_with("ink-color= on handle does nothing"), "{handle:?}");
    // a key named that is not the pad: none of it read (a class may be the pad's)
    assert_eq!(
        one("ink-width= on qwerty/q does nothing: it is the handwriting ink's (handwriting/pad)"),
        w(r#"<style select="qwerty/q, handwriting/pad, key.pen" ink-width="2dp"/>"#)
    );
    // the handwriting keyboard gone: its rules select nothing but the pad's ink, its grid not drawn
    let gone =
        "does nothing: handwriting is written over the letters, only its pad's ink-color= and ink-width= are read";
    assert_eq!(
        vec![
            format!("fill= on the handwriting keyboard {gone}"),
            format!("ink-width= on the handwriting keyboard {gone}")
        ],
        w(r#"<style select="handwriting/*" fill="@key" ink-width="2dp"/>"#)
    );
    assert_eq!(
        vec![format!("grid= on the handwriting keyboard {gone}")],
        w(r##"<style select="handwriting/pad" ink-color="#ff0000" grid="true"/>"##)
    );
    assert_eq!(
        one(
            "@im=handwriting selects nothing: handwriting is no input method now, it is written over the letters of the one in use"
        ),
        w(r#"<style select="@im=handwriting key" fill="@key"/>"#)
    );
    // a panel's fill a colour alone: the native view's
    let picture = w(r#"<style select="picker" fill="picture"/>"#);
    assert!(
        picture.iter().any(|m| m == "fill= on picker is no colour: a panel's fill is a colour alone, ignored"),
        "{picture:?}"
    );
}

// the ink of handwriting over the letters: the pad's style, the app's where none is set
#[test]
fn the_ink_over_the_letters_is_the_pads_style() {
    assert_eq!(Pad { color: None, width_dp: None }, looks().pad(&none()));
    let t = looks_with(concat!(
        r##"<style select="handwriting/pad" ink-color="#ff0000" ink-width="6dp"/>"##,
        r#"<style select="@dark handwriting/pad" ink-color="@accentKey"/>"#,
    ));
    assert_eq!(Pad { color: Some(argb(0xffff0000)), width_dp: Some(6.0) }, t.pad(&none()));
    assert_eq!(Pad { color: Some(argb(ACCENT)), width_dp: Some(6.0) }, t.pad(&set(&["dark"])));
    // theme 3.0's look: the letters' (`.letter`), which the pad was
    assert_eq!(
        Pad { color: Some(argb(0xff00ff00)), width_dp: None },
        looks_with(r##"<style select="key.letter" ink-color="#00ff00"/>"##).pad(&none())
    );
}

fn build(t: &Rc<Theme>, env: &Env, layout_text: &str) -> Scene {
    ok(SceneBuilder::new(t.clone(), env, &FixedMeasurer, &Material, None)
        .build(&ok(reader::layout(layout_text)), &forms::fragments()))
}

// a layout of the user's may still have a pad (a slot of kind handwriting-pad): drawn as before
fn pad_scene(env: &Env, t: &Rc<Theme>) -> Scene {
    build(
        t,
        env,
        &format!(
            "<keyboard xmlns=\"{}\" id=\"handwriting\" name=\"t\" family=\"handwriting\" columns=\"100\">\
             <row><slot id=\"pad\" kind=\"handwriting-pad\" width=\"85\" rows=\"2\" look=\"letter\" face=\"keep\"/>\
             <key id=\"backspace\" role=\"backspace\" kind=\"function\" width=\"15\" icon=\"backspace\" a11y=\"a11y_key_backspace\" send=\"sym:BackSpace\"/></row>\
             <row><key id=\"comma\" role=\"comma\" kind=\"function\" width=\"15\" label=\",\" send=\",\"/></row></keyboard>",
            reader::NAMESPACE
        ),
    )
}

fn the_pad(s: &Scene) -> &youmo_scene::scene::SlotNode {
    let mut p = s.slots.iter().filter(|x| x.kind == pads::KIND);
    let one = p.next().expect("a pad");
    assert!(p.next().is_none(), "one pad");
    one
}

fn fill_of(o: &Op) -> (&youmo_scene::shape::Shape, Argb) {
    match o {
        Op::Fill { shape, color, .. } => (shape, *color),
        other => panic!("a fill: {other:?}"),
    }
}

#[test]
fn the_pads_ink_not_set_is_the_apps_of_before() {
    let d = forms::block().density;
    let s = pad_scene(&forms::block(), &material_light());
    let pad = the_pad(&s);
    assert_eq!(Some(Ink { color: argb(KEY_TEXT), width: 3.5 * d }), pad.ink);
    assert!(
        pad.ops.len() == 2 && matches!(pad.ops[0], Op::Shadow { .. }) && matches!(pad.ops[1], Op::Fill { .. }),
        "its face alone (its shadow, its fill), no grid: {:?}",
        pad.ops
    );
}

#[test]
fn the_pads_ink_and_grid_a_theme() {
    let d = forms::block().density;
    let t = theme(&[r##"<style select="handwriting/pad" ink-color="#ff0000" ink-width="6dp" grid="true"/>"##]);
    let scene = pad_scene(&forms::block(), &t);
    let pad = the_pad(&scene);
    assert_eq!(Some(Ink { color: argb(0xffff0000), width: 6.0 * d }), pad.ink);
    let face = fill_of(&pad.ops[1]).0.bounds();
    let lines: Vec<_> = pad.ops[2..].iter().map(fill_of).collect();
    // the divider's colour, 1dp wide (3px at 2.625), on whole pixels, within the face
    assert!(lines.iter().all(|(_, c)| *c == argb(0x1f000000)), "{lines:?}");
    let w = 3.0;
    let across = lines.last().unwrap().0.bounds();
    assert_eq!(w, across.height());
    assert!(lines[..lines.len() - 1].iter().all(|(s, _)| {
        let b = s.bounds();
        b.width() == w && b.top == face.top && b.bottom == face.bottom
    }));
    assert!(lines.iter().all(|(s, _)| {
        let b = s.bounds();
        b.left == b.left.floor() && b.left >= face.left && b.right <= face.right
    }));
    // squares as tall as the face, as many as fit: each halved down, the inner edges between them
    let n = (face.width() / face.height()).floor() as usize;
    let edges = if face.width() - n as f64 * face.height() >= 2.0 * w { 2 } else { 0 };
    assert_eq!(2 * n - 1 + edges, lines.len() - 1);
    // the grid's colour of its own; under @flat as the scene's
    let coloured = theme(&[concat!(
        r#"<style select="handwriting/pad" grid="true" grid-color="@accentKey"/>"#,
        r#"<style select="@flat handwriting/pad" grid="false"/>"#,
    )]);
    let gs = pad_scene(&forms::block(), &coloured);
    let g = the_pad(&gs);
    assert!(g.ops.len() > 2 && g.ops[2..].iter().all(|o| fill_of(o).1 == argb(ACCENT)));
    assert_eq!(2, the_pad(&pad_scene(&forms::form("flat"), &coloured)).ops.len());
    // printed as the scene's text
    assert!(scene_text::of(&scene).contains(&format!("  ink #ffff0000 {}", scene_text::n(6.0 * d))));
}

// the pad's ink is the pad's alone: a slot of another kind beside it, and the letters' board, which
// handwriting is written over now, draw none whatever `handwriting/pad` sets
#[test]
fn no_slot_but_the_pad_has_ink() {
    let t = theme(&[r##"<style select="handwriting/pad" ink-color="#ff0000" ink-width="6dp" grid="true"/>"##]);
    let side = build(
        &t,
        &forms::block(),
        &format!(
            "<keyboard xmlns=\"{}\" id=\"handwriting\" name=\"t\" family=\"handwriting\" columns=\"100\">\
             <row><slot id=\"pad\" kind=\"handwriting-pad\" width=\"70\" look=\"letter\"/>\
             <slot id=\"side\" kind=\"nine-side\" width=\"15\"/>\
             <key id=\"backspace\" role=\"backspace\" kind=\"function\" width=\"15\" icon=\"backspace\" a11y=\"a11y_key_backspace\" send=\"sym:BackSpace\"/></row></keyboard>",
            reader::NAMESPACE
        ),
    );
    let inked: Vec<(&str, bool)> = side.slots.iter().map(|s| (s.kind.as_str(), s.ink.is_some())).collect();
    assert_eq!(vec![(pads::KIND, true), ("nine-side", false)], inked);
    let letters =
        ok(SceneBuilder::new(t, &forms::block(), &FixedMeasurer, &Material, None).build(&qwerty(), &Vec::new()));
    assert!(letters.slots.iter().all(|s| s.ink.is_none()), "{:?}", letters.slots);
    assert!(!scene_text::of(&letters).contains("  ink "));
}

#[test]
fn a_shell_takes_only_what_the_theme_writes() {
    let s = looks().shell(&none());
    assert_eq!((s.preedit, s.cursor, s.divider, s.spaced), (None, None, None, false));
    assert_eq!(
        (s.tool_fill, s.tool_on_fill, s.tool_radius, s.tool_pressed, s.candidate_pressed),
        (None, None, None, None, None)
    );
    assert_eq!(
        (s.clipboard_fill, s.clipboard_color, s.clipboard_radius),
        (argb(CLIPBOARD_ENTRY), argb(KEY_TEXT), None)
    );
    assert_eq!(
        (s.editing_fill, s.editing_radius, s.voice_fill, s.voice_blur_dp, s.wave, s.wave_fill),
        (None, None, None, None, None, None)
    );
    assert_eq!((s.side_fill, s.side_icon, s.side_radius, s.side_pressed), (None, None, None, None));

    let radius = |dp: f64| Some(values::Radius { corners: [dp; 4], half: false });
    let red = Some(argb(0xffff0000));
    let s = looks_with(
        r##"<style select="preedit" color="#ff0000"/>
        <style select="toolbar" radius="3dp"/><style select="toolbar:selected" fill="#ff0000"/>
        <style select="toolbar:pressed, candidate:pressed, side-button:pressed" overlay="#ff0000"/>
        <style select="candidates-divider" fill="#ff0000"/><style select="candidate" gap="2dp"/>
        <style select="clipboard" radius="4dp"/><style select="editing" fill="#ff0000" radius="5dp"/>
        <style select="voice" fill="#ff0000" blur="6dp"/><style select="voice mic" fill="#ff0000" icon-color="#ff0000"/>
        <style select="side-button" fill="#ff0000" icon-color="#ff0000" shape="rect" radius="7dp"/>"##,
    )
    .shell(&none());
    assert_eq!((s.preedit, s.cursor), (red, red), "the cursor in the code's colour");
    assert_eq!((s.tool_fill, s.tool_on_fill, s.tool_radius), (None, red, radius(3.0)));
    assert_eq!((s.tool_pressed, s.candidate_pressed, s.side_pressed), (red, red, red));
    assert_eq!((s.divider, s.spaced, s.clipboard_radius), (red, true, radius(4.0)));
    assert_eq!((s.editing_fill, s.editing_radius), (red, radius(5.0)));
    assert_eq!((s.voice_fill, s.voice_blur_dp, s.wave, s.wave_fill), (red, Some(6.0), red, red));
    assert_eq!((s.side_fill, s.side_icon, s.side_radius), (red, red, radius(7.0)));

    let s = looks_with(
        r##"<style select="toolbar, side-button" fill="#ff0000"/><style select="clipboard" radius="8dp 0 0 2dp"/>
        <style select="voice" blur="6dp"/>"##,
    )
    .shell(&none());
    assert!(s.tool_pressed.is_some() && s.tool_pressed == s.side_pressed, "a press over a fill shows as a key's");
    assert_eq!(s.clipboard_radius, radius(8.0), "the largest all round");
    assert!(s.voice_fill.is_some_and(|c| (1..255).contains(&c.alpha())), "a blur is seen through the fill of none");
}

#[test]
fn a_categorys_colour_alone_is_the_themes() {
    assert!(!looks().picker(&none(), false).written);
    let p = looks_with(r##"<style select="picker:selected categories" color="#ff0000"/>"##).picker(&none(), false);
    assert_eq!((p.written, p.selected.fill, p.selected.color), (true, None, argb(0xffff0000)));
}
