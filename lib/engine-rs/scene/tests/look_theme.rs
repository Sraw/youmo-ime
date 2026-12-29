//! A theme 3.0's look made a theme 4.0: its text as the files of data/look-theme (the look `<name>.json`), and drawn on
//! the keys as 3.0 drew it.
mod common;
use common::{forms, hold_data, material_light, ok, scene_of, shots, test_data};
use std::rc::Rc;
use youmo_scene::engine::bar_look::BarLook;
use youmo_scene::engine::env::Env;
use youmo_scene::engine::popups::MenuCell;
use youmo_scene::engine::window_looks::{self, SideButton, WindowLooks};
use youmo_scene::look::theme::{CANDIDATE_FONT, KEY_FONT, MAX_STYLES, file_names, xml};
use youmo_scene::look::{
    BarBase, BoardBase, COLORS, Crop, Gap, KeyFill, KeyLabel, KeyOverride, KeyPressed, Keys, KindStyle, NineSlice,
    Palette, Picture, PressEffect, ThemeLook, ThemeLookFile, Units, default_look, reader as looks,
};
use youmo_scene::scene::{KeyNode, KeyState, Op, Scene};
use youmo_scene::scene_text;
use youmo_scene::shape::{Rect, Shape};
use youmo_scene::theme::blank_keys::{self, Board};
use youmo_scene::theme::cascade::{Cascades, TextLook};
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::model::{SystemColors, Theme};
use youmo_scene::theme::reader;
use youmo_scene::theme::selector::{Set, Target};
use youmo_scene::theme::values::Value;

fn units(s: &str) -> Units {
    s.encode_utf16().collect()
}

fn palette(t: &Theme) -> Palette {
    Palette(COLORS.map(|(_, name)| t.colors.iter().find(|c| c.0 == name).expect(name).1.0))
}

fn material() -> ThemeLook {
    default_look(palette(&material_light()), None)
}

fn color(look: &ThemeLook, name: &str) -> Argb {
    Argb(look.palette.0[COLORS.iter().position(|c| c.1 == name).expect(name)])
}

fn argb(v: u32) -> Argb {
    Argb(v as i32)
}

fn set(s: &[&str]) -> Set {
    s.iter().map(|x| x.to_string()).collect()
}

fn slice(file: &str) -> NineSlice {
    NineSlice { file: units(&format!("/data/themes/t/{file}")), insets: [1, 1, 1, 1], px_per_dp: 1 }
}

fn image(file: &str) -> KeyFill {
    KeyFill::Image(slice(file))
}

fn down(file: &str) -> KeyPressed {
    KeyPressed::Image(slice(file))
}

fn kind(fill: KeyFill, pressed: KeyPressed) -> KindStyle {
    KindStyle { fill, pressed }
}

fn own(fill: Option<KeyFill>, pressed: Option<KeyPressed>, label: KeyLabel) -> KeyOverride {
    KeyOverride { fill, pressed, label }
}

fn keyed(look: ThemeLook, overrides: Vec<(&str, KeyOverride)>) -> ThemeLook {
    let overrides = overrides.into_iter().map(|(k, o)| (units(k), o)).collect();
    ThemeLook { keys: Keys { overrides, ..look.keys }, ..look }
}

fn text(look: &ThemeLook, name: &str, dark: bool) -> String {
    xml(&ThemeLookFile { name: units(name), dark, look: look.clone() }).expect("a theme")
}

fn read(xml: &str, max_styles: usize) -> Rc<Theme> {
    Rc::new(ok(reader::theme(xml, &SystemColors::default(), None, max_styles)))
}

fn theme(look: &ThemeLook) -> Rc<Theme> {
    read(&text(look, "T", false), reader::MAX_STYLES)
}

fn portrait() -> Env {
    let mut e = Env::new(1080.0, 720.0, 2.625);
    e.input.lang_key = true;
    e.texts.ime_name = "拼音".into();
    e.texts.return_label = "换行".into();
    e
}

fn flat() -> Env {
    Env { flat: true, ..portrait() }
}

fn landscape() -> Env {
    Env { landscape: true, width: 2000.0, ..portrait() }
}

fn drawn(look: &ThemeLook, env: &Env) -> Scene {
    scene_of(env, &common::qwerty(), &theme(look))
}

fn key<'a>(s: &'a Scene, id: &str) -> &'a KeyNode {
    s.keys.iter().find(|k| k.id == id).unwrap_or_else(|| panic!("no key {id}"))
}

/// The images of a face: file, insets and the colour under it.
fn images(ops: &[Op]) -> Vec<(&str, &[i32], Option<Argb>)> {
    let of = |o| {
        if let &Op::NineSlice { ref file, ref insets, fallback, .. } = o {
            Some((file, insets, fallback))
        } else {
            None
        }
    };
    ops.iter().filter_map(of).map(|(f, i, c): (&String, &Vec<i32>, _)| (f.as_str(), i.as_slice(), c)).collect()
}

fn files(ops: &[Op]) -> Vec<&str> {
    images(ops).into_iter().map(|i| i.0).collect()
}

fn fills(ops: &[Op]) -> Vec<Argb> {
    ops.iter().filter_map(|o| if let Op::Fill { color, .. } = o { Some(*color) } else { None }).collect()
}

fn pictures(ops: &[Op]) -> Vec<Option<Argb>> {
    ops.iter().filter_map(|o| if let Op::Picture { over, .. } = o { Some(*over) } else { None }).collect()
}

fn words(ops: &[Op]) -> bool {
    ops.iter().any(|o| matches!(o, Op::Text(_)))
}

fn icon(ops: &[Op]) -> bool {
    ops.iter().any(|o| matches!(o, Op::Icon { .. }))
}

/// Whether a face draws anything of its own: a picture, an image, a colour not transparent.
fn shown(ops: &[Op]) -> bool {
    !images(ops).is_empty() || !pictures(ops).is_empty() || fills(ops).iter().any(|c| !c.transparent())
}

const LOOKS: [&str; 8] = [
    "default",
    "default-dark",
    // the old settings: flat, square, no gaps, a stroke, a ripple; the bar its colour
    "legacy-flat",
    "legacy-blocks",
    "picture",
    // the picture under the keys only, the board and bar of colours
    "picture-keys",
    // single keys of each face, over kinds of each fill; a ripple
    "single-keys",
    // names a selector reads otherwise, two files of one name in two folders, a name to escape
    "names-dark",
];

// contract: the theme 3.0 text users exported and shared reads back as these files
#[test]
fn the_text_is_the_files_and_reads() {
    let made = LOOKS.map(|name| {
        let file = ok(looks::read(&test_data(&format!("look-theme/{name}.json")), Keys::MAX_OVERRIDES));
        assert_eq!(file.dark, name.ends_with("dark"));
        (format!("look-theme/{name}.xml"), xml(&file).expect("a theme"))
    });
    for (_, xml) in &made {
        read(xml, MAX_STYLES);
    }
    hold_data(&made);
}

// a key one cannot type without hides its words only with an image face of its own (what 3.0 showed then); without one it
// keeps them, so the theme converted is one the app imports (pack_check::hides_required)
#[test]
fn a_required_key_hides_its_label_only_behind_its_own_image() {
    let of = |o| text(&keyed(material(), o), "t", false);
    let behind = of(vec![("*/enter", own(Some(image("enter.png")), None, KeyLabel::Hide))]);
    assert!(behind.contains(r#"<style select="*/enter" fill="image("#), "{behind}");
    assert!(behind.contains(r#"<style select="*/enter label" hidden="true"/>"#), "{behind}");
    let bare = of(vec![
        ("*/space", own(None, None, KeyLabel::Hide)),
        ("qwerty/enter", own(Some(KeyFill::Color), None, KeyLabel::Hide)),
        ("qwerty/w", own(None, None, KeyLabel::Hide)),
    ]);
    let hidden: Vec<&str> = bare.lines().map(str::trim).filter(|l| l.contains("hidden=\"true\"")).collect();
    assert_eq!(hidden, [r#"<style select="qwerty/w label" hidden="true"/>"#], "{bare}");
}

// where its pressed face is an image (its own, its kind's) or Darken over its image, its words stay hidden as 3.0 drew
// them (once they showed over the kind's pressed image, the words twice)
#[test]
fn a_required_key_hidden_behind_its_image_shows_its_words_pressed_only_over_a_colour() {
    let colour = || KeyPressed::Color(0xff112233_u32 as i32);
    let rows = [
        ("enter", Some(colour()), down("down.png"), true, "a pressed colour of its own: no image there"),
        ("enter", None, colour(), true, "none of its own, its kind's a colour"),
        ("enter", None, down("down.png"), false, "none of its own, its kind's an image: that image is what shows"),
        ("enter", None, KeyPressed::Darken, false, "none of its own, its kind's Darken: its own image tinted"),
        ("enter", Some(down("down.png")), colour(), false, "a pressed image of its own"),
        ("shift", None, colour(), true, "a function key, its kind's a colour"),
        ("shift", None, down("down.png"), false, "a function key, its kind's an image"),
    ];
    common::assert_rows(
        rows,
        |r| r.4.to_string(),
        |(id, mine, kinds, told, _)| {
            let base = material();
            let k = kind(KeyFill::Color, kinds.clone());
            let base = ThemeLook { keys: Keys { function: k.clone(), enter: k, ..base.keys }, ..base };
            let hidden = own(Some(image("own.png")), mine.clone(), KeyLabel::Hide);
            let theme = theme(&keyed(base, vec![(&format!("*/{id}"), hidden)]));
            let as_kind = key(&scene_of(&portrait(), &common::qwerty(), &theme), id).kind.clone();
            // the words pressed as the cascade settles them: the engine settles a key's from its unpressed face
            let target = Target {
                board: Some("qwerty".into()),
                key: Some(id.to_string()),
                role: Some(id.to_string()),
                classes: set(&[&as_kind]),
                states: set(&["pressed"]),
                part: Some("label".into()),
                ..Target::widget("key")
            };
            let cascades = Cascades::new(theme.clone());
            let of = cascades.of(&set(&[]));
            assert_eq!(*told, !TextLook::new(&of.of(&target), &theme).hidden());
            assert!(
                blank_keys::find(&theme, &[Board::new(common::qwerty())], 10).is_empty(),
                "never blank: it imports"
            );
        },
    );
}

#[test]
fn a_star_key_that_is_no_role_and_an_overlong_name_are_left_out() {
    let over = || own(Some(KeyFill::Color), None, KeyLabel::Hide);
    let long = format!("qwerty/{}", "q".repeat(33));
    let names = ["*/Shift", "*/,", "*/f1", long.as_str(), "*/shift"];
    let text = text(&keyed(material(), names.map(|n| (n, over())).to_vec()), "names", false);
    read(&text, reader::MAX_STYLES);
    assert!(text.contains("*/shift"), "{text}");
    assert!(!["*/Shift", "*/,", "*/f1", &"q".repeat(33)].iter().any(|n| text.contains(n)), "{text}");
}

const FILES: [&str; 8] = [
    "monet.xml",
    "material.xml",
    "pixel.xml",
    "nord.xml",
    "deep-blue.xml",
    "monokai.xml",
    "amoled-black.xml",
    "transparent.xml",
];

/// Each built-in theme's variants: which, whether dark and it.
fn built_in() -> Vec<(String, bool, Rc<Theme>)> {
    let variants = FILES.into_iter().flat_map(|file| {
        let read = ok(reader::theme_plain(&test_data(file)));
        let has = read.variants;
        [(false, has.0), (true, has.1)].into_iter().filter(|(_, has)| *has).map(move |(dark, _)| {
            (format!("{file} {}", if dark { "dark" } else { "light" }), dark, Rc::new(read.variant(dark)))
        })
    });
    variants.collect()
}

// in the forms a theme's scenes tell apart; one-handed (no built-in theme styles it) and the landscape mixes draw the
// same styles narrower
#[test]
fn every_built_in_theme_draws_as_its_colours_with_the_default_look() {
    let forms = common::forms::all();
    let forms =
        || forms.iter().filter(|f| ["block", "flat", "compact", "landscape", "floating", "split"].contains(&f.0));
    for (what, dark, theme) in built_in() {
        let look = default_look(palette(&theme), None);
        let converted = read(&text(&look, &theme.name, dark), MAX_STYLES);
        for (form, env) in forms() {
            let env = Env { dark, ..env.clone() };
            for board in shots::BOARDS {
                let e = common::forms::env(board, &env);
                let of = |t| scene_text::of(&common::forms::scene_in(board, &e, t));
                assert_eq!(of(&theme), of(&converted), "{what} {board} {form}");
            }
            for ask in ["preview-symbol", "preview-words", "keys", "menu-icons", "menu-words"] {
                let of = |t| scene_text::of(&shots::popup(ask, &env, t));
                assert_eq!(of(&theme), of(&converted), "{what} popup {ask} {form}");
            }
        }
    }
}

// and the file written by hand for the default colours
#[test]
fn a_theme_draws_as_its_hand_written_file() {
    for file in ["material-light.xml", "material-dark.xml"] {
        let written = Rc::new(ok(reader::theme_plain(&test_data(file))));
        let look = default_look(palette(&written), None);
        let converted = read(&text(&look, &written.name, written.dark), reader::MAX_STYLES);
        for env in [portrait(), flat(), landscape()] {
            let of = |t| scene_text::of(&scene_of(&env, &common::qwerty(), t));
            assert_eq!(of(&written), of(&converted), "{file} {env:?}");
        }
    }
}

#[test]
fn the_built_in_files_are_their_names_and_variants() {
    let both = ["material", "pixel", "nord", "monet", "transparent"];
    for file in FILES {
        let theme = ok(reader::theme_plain(&test_data(file)));
        assert_eq!(theme.name, file.trim_end_matches(".xml"));
        assert_eq!(theme.variants, (both.contains(&theme.name.as_str()), true), "{file}");
    }
}

// the edit menu's cell in focus told from the others at a glance (0.6.1: all were Return's colour, the one in focus 12-20%
// darker or lighter, 1.05-1.44 to 1): its face against theirs, each over white (light) or black (dark). WCAG's 3 to 1 is
// for what must be read; a fill's edge, less
// @Uat("KB-105")
#[test]
fn the_menus_cell_in_focus_stands_out_in_every_built_in_theme() {
    let cells = ["select-all", "cut", "copy", "paste", "undo"]
        .map(|c| MenuCell { label: c.to_string(), icon: Some(c.to_string()) });
    for (what, dark, theme) in built_in() {
        let env = Env { dark, ..common::forms::block() };
        let menu = shots::builder(&env, &theme).popups().menu(&cells, &[0, 1, 2, 3, 4], 2, &[]);
        let ground = argb(if dark { 0xff000000 } else { 0xffffffff });
        let faces: Vec<Argb> = menu.keys.iter().map(|k| face(&k.faces[&k.states], ground)).collect();
        for (i, other) in faces.iter().enumerate().filter(|(i, _)| *i != 2) {
            let ratio = common::contrast(faces[2], *other);
            assert!(ratio >= 1.6, "{what}: cell {i} {other:?}, in focus {:?}, {ratio} to 1", faces[2]);
        }
    }
}

/// A cell's fills over [ground] in turn. Only plain ones are read: a theme drawing another fails here until this reads it.
fn face(ops: &[Op], ground: Argb) -> Argb {
    let unread = |o: &Op| {
        matches!(o, Op::Gradient { .. } | Op::NineSlice { .. } | Op::Picture { .. } | Op::Fill { less: Some(_), .. })
    };
    assert!(!ops.iter().any(unread) && !fills(ops).is_empty(), "a face not of plain fills: {ops:?}");
    fills(ops).into_iter().fold(ground, |under, top| common::over(top, under))
}

fn shape(k: &KeyNode) -> (Rect, [f64; 4]) {
    if let Shape::Rect(b, radii) = &k.shape { (*b, *radii) } else { panic!("{:?}", k.shape) }
}

#[test]
fn the_keys_shape_and_press_are_the_looks() {
    let base = material();
    let gap = Gap::new(5, 6, 1, 2).unwrap();
    let keys = Keys { radius_dp: 8, border_dp: 2, shadow_dp: 0, gap, press: PressEffect::Ripple, ..base.keys };
    let scene = drawn(&ThemeLook { keys, ..base }, &portrait());
    let q = key(&scene, "q");
    let strokes: Vec<f64> = q
        .ops(false)
        .iter()
        .filter_map(|o| if let Op::Stroke { width, .. } = o { Some(*width) } else { None })
        .collect();
    assert_eq!(strokes, [2.0 * 2.625]);
    assert!(!q.ops(false).iter().any(|o| matches!(o, Op::Shadow { .. })));
    let (b, radii) = shape(q);
    common::near(q.bounds.top + 6.0 * 2.625, b.top, "the gap over it");
    common::near(q.bounds.left + 5.0 * 2.625, b.left, "the gap beside it");
    common::near(8.0 * 2.625, radii[0], "its corner");
    assert!(q.ops(true).iter().any(|o| matches!(o, Op::Ripple { .. })));
}

// @Uat("ST-95")
#[test]
fn at_compact_the_rows_are_closer() {
    let base = material();
    let look = ThemeLook { keys: Keys { gap: Gap::new(5, 9, 2, 6).unwrap(), ..base.keys }, ..base };
    let compact = |e: Env| Env { compact: true, ..e };
    for (env, v, h) in [
        (portrait(), 9.0, 5.0),
        (compact(portrait()), 4.0, 5.0),
        (landscape(), 6.0, 2.0),
        (compact(landscape()), 2.0, 2.0),
    ] {
        let scene = drawn(&look, &env);
        let q = key(&scene, "q");
        common::near(v * 2.625, shape(q).0.top - q.bounds.top, "the gap over it");
        common::near(h * 2.625, shape(q).0.left - q.bounds.left, "the gap beside it");
    }
    let (normal, close) = (drawn(&look, &portrait()), drawn(&look, &compact(portrait())));
    assert_eq!((normal.width, normal.height), (close.width, close.height), "the keyboard's size");
    let cells = |s: &Scene| s.keys.iter().map(|k| k.bounds).collect::<Vec<_>>();
    assert_eq!(cells(&normal), cells(&close));
    assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 24].map(Gap::compact), [0, 1, 1, 1, 2, 2, 2, 3, 4, 4, 10]);
}

// over the reader's 24 dp it refused the whole theme and nothing was drawn
#[test]
fn a_radius_of_24_with_a_gap_reads() {
    let base = material();
    let gap = Gap::new(3, 7, 3, 4).unwrap();
    let theme = theme(&ThemeLook { keys: Keys { radius_dp: Keys::MAX_RADIUS_DP, gap, ..base.keys }, ..base });
    assert_eq!(keyboard_radius(&Cascades::new(theme), &set(&["floating"])), [24.0; 4]);
}

fn keyboard_radius(cascades: &Cascades, scenes: &Set) -> [f64; 4] {
    let v = cascades.of(scenes).of(&Target::widget("keyboard"));
    match v.iter().find(|(k, _)| k == "radius").map(|(_, v)| v) {
        Some(Value::OfRadius(r)) => r.corners,
        x => panic!("{x:?}"),
    }
}

const RADII: [i32; 6] = [0, 1, 4, 7, 12, Keys::MAX_RADIUS_DP];
const GAPS: [[i32; 4]; 6] = [[3, 7, 3, 4], [0; 4], [5, 2, 9, 1], [1, 9, 6, 0], [24; 4], [0, 24, 24, 0]];

// the keys' radius (square keys, square corners; flat ones drawn square, none of it) and their least margin, the
// keyboard's size not in it: at every radius and margin, flat or not, upright and turned, compact or not
#[test]
fn the_floating_keyboard_is_as_round_as_its_frame() {
    for (r, [h, v, h_land, v_land], blocks) in
        RADII.into_iter().flat_map(|r| GAPS.into_iter().flat_map(move |g| [(r, g, true), (r, g, false)]))
    {
        let base = material();
        let gap = Gap::new(h, v, h_land, v_land).unwrap();
        let theme = theme(&ThemeLook { keys: Keys { radius_dp: r, gap, blocks, ..base.keys }, ..base });
        let (cascades, windows) = (Cascades::new(theme.clone()), WindowLooks::new(Cascades::new(theme)));
        for (landscape, compact) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut scenes = set(&["floating"]);
            scenes.extend(
                [(landscape, "landscape"), (compact, "compact"), (!blocks, "flat")]
                    .iter()
                    .filter(|s| s.0)
                    .map(|s| s.1.to_string()),
            );
            let (h, v) = if landscape { (h_land, v_land) } else { (h, v) };
            let margin = h.min(if compact { Gap::compact(v) } else { v });
            let corner = if r == 0 { 0 } else { margin + if blocks { r } else { 0 } };
            let frame = windows.frame(&scenes).radius_dp;
            assert_eq!(frame, f64::from(corner), "r={r} {gap:?} {scenes:?}");
            if !compact {
                // up to the most a theme's radius is read as; the frame, the app's outline, has no such limit
                let most = keyboard_radius(&cascades, &scenes).into_iter().fold(0.0, f64::max);
                assert_eq!(frame.min(f64::from(Keys::MAX_RADIUS_DP)), most, "r={r} {gap:?} {scenes:?}");
            }
        }
    }
}

/// Each of r, g, b 10% of the way to the ink, rounded; the base's alpha.
fn mix(base: Argb, ink: Argb) -> Argb {
    let ch = |b: i32, i: i32| (b as f32 + (i - b) as f32 * 0.1).round() as i32;
    Argb::of(base.alpha(), ch(base.red(), ink.red()), ch(base.green(), ink.green()), ch(base.blue(), ink.blue()))
}

#[test]
fn the_window_is_the_apps_of_before() {
    for (file, scenes) in [("material-light.xml", set(&[])), ("material-dark.xml", set(&["dark"]))] {
        let look = default_look(palette(&ok(reader::theme_plain(&test_data(file)))), None);
        let windows = WindowLooks::new(Cascades::new(theme(&look)));
        let frame = windows.frame(&scenes);
        assert_eq!(
            (frame.elevation_dp, frame.shadow_color, frame.border.is_none(), frame.round),
            (6.0, None, true, false)
        );
        let ink = color(&look, "altKeyText");
        let top = windows.handle(&scenes, true);
        assert_eq!(top.fill, Some(mix(color(&look, "bar"), color(&look, "keyText"))));
        assert_eq!((top.color, top.icon_color, top.width_dp, top.height_dp), (ink, ink, 36.0, 4.0));
        assert_eq!(windows.handle(&scenes, false).fill, None);
        let mut one_handed = scenes.clone();
        one_handed.extend(set(&["one-handed"]));
        let side = SideButton {
            fill: None,
            icon_color: ink,
            circle: true,
            radius_dp: 0.0,
            round: false,
            pressed: color(&look, "keyPressHighlight"),
        };
        assert_eq!(windows.side_button(&one_handed), side);
        assert_eq!(windows.navbar(&scenes), None);
    }
}

// every pair of a channel's values, each channel in turn, the alpha one of a few
#[test]
fn the_handles_shade_is_the_old_ones_to_the_last_channel() {
    for (b, i) in (0..=255).flat_map(|b| (0..=255).map(move |i| (b, i))) {
        for shift in [0, 8, 16] {
            let alpha = [0xFF_u32, 0x80, 0][((b + i) % 3) as usize] << 24;
            let base = argb(alpha | b << shift | 0x33 << ((shift + 8) % 24));
            let ink = argb(0xC0 << 24 | i << shift);
            assert_eq!(window_looks::handle_color(base, ink), mix(base, ink), "{b} {i} {shift}");
        }
    }
}

#[test]
fn the_candidates_font_is_the_themes() {
    let base = material();
    let plain = theme(&base);
    let bar = |t: &Rc<Theme>| BarLook::of(&Cascades::new(t.clone()), &set(&[]), false);
    assert_eq!(bar(&plain).plain.font, None);
    assert!(!plain.styles.iter().any(|s| s.selectors.iter().any(|x| x.widget == "candidate")));
    let with = |key_font: Option<&str>, font: Option<&str>| {
        let of = |f: Option<&str>| f.map(units);
        let text = youmo_scene::look::Text {
            key_font: of(key_font),
            candidate_font: of(font),
            candidate_weight: 700,
            ..base.text.clone()
        };
        theme(&ThemeLook { text, ..base.clone() })
    };
    let t = with(Some("/data/themes/t/k.ttf"), Some("/data/themes/t/kai.ttf"));
    assert_eq!(
        t.fonts,
        [(CANDIDATE_FONT, "kai.ttf"), (KEY_FONT, "k.ttf")].map(|(a, b)| (a.to_string(), b.to_string()))
    );
    for look in [bar(&t).plain, bar(&t).selected] {
        assert_eq!((look.font.as_deref(), look.weight), (Some(CANDIDATE_FONT), Some(700)));
    }
    let bold = with(None, None);
    assert_eq!((bar(&bold).plain.font.as_deref(), bar(&bold).plain.weight), (Some("system"), Some(700)));
    assert!(bold.fonts.is_empty());
}

#[test]
fn images_pictures_and_pressed_faces_of_their_own() {
    let base = material();
    let key_png = NineSlice { insets: [1, 2, 3, 4], px_per_dp: 2, ..slice("key.png") };
    let crop = |f: &str| Crop::new(units(&format!("/data/themes/t/{f}")), None, 0).unwrap();
    let look = ThemeLook {
        picture: Some(
            Picture::new(units("/data/themes/t/src.jpg"), crop("p.jpg"), Some(crop("l.jpg")), 80, 5).unwrap(),
        ),
        base: BoardBase::Picture,
        bar: BarBase::picture(3, 70).unwrap(),
        keys: Keys {
            letter: kind(KeyFill::Image(key_png.clone()), down("key-down.png")),
            function: kind(KeyFill::picture(4, 90).unwrap(), KeyPressed::Color(0xff112233_u32 as i32)),
            ..base.keys.clone()
        },
        text: youmo_scene::look::Text {
            key_font: Some(units("/data/themes/t/f.ttf")),
            key_weight: 700,
            key_scale: 120,
            ..base.text.clone()
        },
        ..base
    };
    let look = keyed(
        look,
        vec![
            ("qwerty/w", own(Some(KeyFill::Color), None, KeyLabel::Hide)),
            ("*/space", own(Some(KeyFill::Image(key_png)), None, KeyLabel::Show)),
        ],
    );
    let theme = read(&text(&look, "A \"name\" & <more>", true), reader::MAX_STYLES);
    assert_eq!(theme.name, "A \"name\" & <more>");
    let picture = theme.picture.as_ref().expect("a picture");
    assert_eq!(picture.src, "src.jpg");
    assert_eq!(
        picture.cuts,
        [("portrait", "p.jpg"), ("landscape", "l.jpg")].map(|(a, b)| (a.to_string(), b.to_string()))
    );
    let scene = scene_of(&portrait(), &common::qwerty(), &theme);
    assert!(!pictures(&scene.base).is_empty());
    let (letters, functions) = (color(&look, "key"), color(&look, "altKey"));
    let q = key(&scene, "q");
    assert_eq!(images(q.ops(false)), [("key.png", &[1, 2, 3, 4][..], Some(letters))]);
    assert!(images(q.ops(true)).contains(&("key-down.png", &[1, 1, 1, 1], Some(letters))));
    let label = q.ops(false).iter().find_map(|o| if let Op::Text(t) = o { Some(t) } else { None }).expect("its letter");
    assert_eq!((label.font.as_str(), label.weight), (KEY_FONT, 700));
    let shift = key(&scene, "shift");
    assert_eq!(pictures(shift.ops(false)), [Some(functions)]);
    assert!(fills(shift.ops(true)).contains(&argb(0xff112233)));
    let w = key(&scene, "w").ops(false);
    assert!(!w.iter().any(|o| matches!(o, Op::Text(t) if t.text == "w")));
    assert!(files(w).is_empty() && fills(w).contains(&letters));
    assert_eq!(files(key(&scene, "space").ops(false)), ["key.png"]);
}

// theme 4 takes four digits at most, so 10000 unclamped would leave the theme written unread
#[test]
fn an_inset_past_any_images_side_is_that_side() {
    const MAX: i32 = NineSlice::MAX_SIDE;
    let big = NineSlice { insets: [10_000, 0, MAX, 10_000], ..slice("key.png") };
    let base = material();
    let letter = kind(KeyFill::Image(big.clone()), KeyPressed::Image(big));
    let scene = drawn(&ThemeLook { keys: Keys { letter, ..base.keys }, ..base }, &portrait());
    for pressed in [false, true] {
        let ops = key(&scene, "q").ops(pressed);
        assert!(!files(ops).is_empty() && images(ops).iter().all(|i| i.1 == [MAX, 0, MAX, MAX]), "{ops:?}");
    }
}

#[test]
fn a_single_keys_face_has_its_kinds_colour() {
    let base = material();
    let src = units("/data/themes/t/src.jpg");
    let crop = Crop::new(units("/data/themes/t/p.jpg"), None, 0).unwrap();
    let look = ThemeLook {
        picture: Some(Picture::new(src, crop, None, 80, 0).unwrap()),
        keys: Keys {
            function: kind(KeyFill::picture(4, 90).unwrap(), KeyPressed::Darken),
            space: kind(KeyFill::Color, down("down.png")),
            ..base.keys.clone()
        },
        ..base
    };
    let look = keyed(
        look,
        vec![
            ("qwerty/q", own(Some(KeyFill::picture(2, 80).unwrap()), None, KeyLabel::Show)),
            ("*/shift", own(Some(image("key.png")), Some(down("down.png")), KeyLabel::Show)),
            ("*/backspace", own(Some(KeyFill::Color), None, KeyLabel::Show)),
            ("*/enter", own(None, Some(down("down.png")), KeyLabel::Show)),
            ("qwerty/w", own(Some(image("key.png")), Some(KeyPressed::Color(0xff445566_u32 as i32)), KeyLabel::Show)),
        ],
    );
    let (letters, functions, accent) = (color(&look, "key"), color(&look, "altKey"), color(&look, "accentKey"));
    let one = [1; 4];
    let pressed = |s: &Scene, id: &str, c| images(key(s, id).ops(true)).contains(&("down.png", &one, Some(c)));
    let scene = drawn(&look, &portrait());
    assert_eq!(pictures(key(&scene, "q").ops(false)), [Some(letters)]);
    assert_eq!(images(key(&scene, "shift").ops(false)), [("key.png", &one[..], Some(functions))]);
    assert!(pressed(&scene, "shift", functions) && pressed(&scene, "enter", accent));
    let backspace = key(&scene, "backspace").ops(false);
    assert!(pictures(backspace).is_empty() && fills(backspace).contains(&functions), "{backspace:?}");
    let on_flat = drawn(&look, &flat());
    assert!(pressed(&on_flat, "space", color(&look, "spaceBar")) && pressed(&on_flat, "enter", accent));
    for (id, press) in
        [("q", false), ("backspace", false), ("w", false), ("shift", false), ("w", true), ("shift", true)]
    {
        assert!(!shown(key(&on_flat, id).ops(press)), "{id} {press}");
    }
    let rippled = drawn(&ThemeLook { keys: Keys { press: PressEffect::Ripple, ..look.keys.clone() }, ..look }, &flat());
    for id in ["w", "shift"] {
        let ops = key(&rippled, id).ops(true);
        assert!(!shown(ops) && ops.iter().any(|o| matches!(o, Op::Ripple { .. })), "{id} {ops:?}");
    }
}

#[test]
fn a_single_keys_darken_is_its_own() {
    let base = material();
    let letter = kind(KeyFill::Color, down("down.png"));
    let look = ThemeLook { keys: Keys { letter, ..base.keys }, ..base };
    let look = keyed(look, vec![("qwerty/e", own(None, Some(KeyPressed::Darken), KeyLabel::Show))]);
    let scene = drawn(&look, &portrait());
    assert_eq!(files(key(&scene, "q").ops(true)), ["down.png"]);
    let e = key(&scene, "e").ops(true);
    assert!(files(e).is_empty(), "{e:?}");
    assert!(fills(e).contains(&color(&look, "key")) && fills(e).contains(&color(&look, "keyPressHighlight")), "{e:?}");
}

// 3.0 drew it so: its Darken tints the role's fill, not its kind's
#[test]
fn a_board_keys_darken_tints_its_roles_fill() {
    let look = keyed(
        material(),
        vec![
            ("*/shift", own(Some(image("shift.png")), None, KeyLabel::Show)),
            ("qwerty/shift", own(None, Some(KeyPressed::Darken), KeyLabel::Show)),
        ],
    );
    let scene = drawn(&look, &portrait());
    for pressed in [false, true] {
        assert!(files(key(&scene, "shift").ops(pressed)).contains(&"shift.png"), "{pressed}");
    }
    assert!(fills(key(&scene, "shift").ops(true)).contains(&color(&look, "keyPressHighlight")));
}

#[test]
fn a_board_keys_own_wins_over_its_roles() {
    let all = || ("*/shift", own(Some(image("all.png")), Some(down("all-down.png")), KeyLabel::Hide));
    let mine = ("qwerty/shift", own(Some(image("own.png")), None, KeyLabel::Show));
    assert!(!icon(key(&drawn(&keyed(material(), vec![all()]), &portrait()), "shift").ops(false)));
    let scene = drawn(&keyed(material(), vec![all(), mine]), &portrait());
    let shift = key(&scene, "shift");
    assert!(icon(shift.ops(false)));
    assert!(files(shift.ops(false)).contains(&"own.png"), "{:?}", shift.ops(false));
    assert!(files(shift.ops(true)).contains(&"all-down.png"), "{:?}", shift.ops(true));
}

#[test]
fn a_single_keys_own_face_is_pressed_as_its_kind() {
    let base = material();
    let kinds = Keys {
        letter: kind(KeyFill::Color, KeyPressed::Color(0xff123456_u32 as i32)),
        function: kind(KeyFill::Color, down("down.png")),
        space: kind(KeyFill::Color, KeyPressed::Color(0xff654321_u32 as i32)),
        ..base.keys.clone()
    };
    let mine = || own(Some(image("own.png")), None, KeyLabel::Show);
    let plain = ThemeLook { keys: kinds, ..base.clone() };
    let look = keyed(plain.clone(), vec![("qwerty/q", mine()), ("*/shift", mine()), ("qwerty/space", mine())]);
    for env in [portrait(), flat()] {
        let (kinds, scene) = (drawn(&plain, &env), drawn(&look, &env));
        for id in ["q", "shift", "space"] {
            let faces = |s: &Scene| {
                let ops = key(s, id).ops(true);
                (fills(ops), images(ops).iter().map(|i| (i.0.to_string(), i.2)).collect::<Vec<_>>())
            };
            assert_eq!(faces(&kinds), faces(&scene), "{id} flat {}", env.flat);
        }
        assert!(env.flat || files(key(&scene, "q").ops(false)).contains(&"own.png"));
    }
    let letter = kind(KeyFill::Color, KeyPressed::Darken);
    let darken = keyed(ThemeLook { keys: Keys { letter, ..base.keys }, ..base }, vec![("qwerty/q", mine())]);
    let scene = drawn(&darken, &portrait());
    let q = key(&scene, "q").ops(true);
    assert!(files(q).contains(&"own.png") && fills(q).contains(&color(&darken, "keyPressHighlight")), "{q:?}");
}

#[test]
fn the_most_single_keys_of_their_own_read() {
    let base = material();
    let names: Vec<String> = (0..Keys::MAX_OVERRIDES).map(|i| format!("b{i}/k")).collect();
    let face = |i: usize, pressed| own(Some(image(&format!("k{i}.png"))), Some(pressed), KeyLabel::Hide);
    let imaged = names.iter().enumerate().map(|(i, n)| (n.as_str(), face(i, down(&format!("d{i}.png"))))).collect();
    let mut most: Vec<(&str, KeyOverride)> =
        names[2..].iter().enumerate().map(|(i, n)| (n.as_str(), face(i, KeyPressed::Darken))).collect();
    most.push(("*/shift", own(Some(KeyFill::Color), None, KeyLabel::Hide)));
    most.push(("qwerty/shift", own(None, None, KeyLabel::Show)));
    let k = || kind(KeyFill::Color, down("down.png"));
    let kinds = Keys { letter: k(), function: k(), enter: k(), space: k(), ..base.keys.clone() };
    for look in [keyed(base.clone(), imaged), keyed(ThemeLook { keys: kinds, ..base }, most)] {
        let styles = read(&text(&look, "T", false), MAX_STYLES).styles.len();
        assert!((reader::MAX_STYLES + 1..=MAX_STYLES).contains(&styles), "{styles}");
    }
}

fn imaged(board: &str, pad: Option<&str>, names: &[&str]) -> (Scene, Vec<String>) {
    let hidden = || own(Some(image("key.png")), None, KeyLabel::Hide);
    let named: Vec<String> = names.iter().map(|n| format!("{board}/{n}")).collect();
    let theme = theme(&keyed(material(), named.iter().map(|n| (n.as_str(), hidden())).collect()));
    let mut env = portrait();
    env.input.pad = pad.map(String::from);
    let scene = common::forms::scene_in(board, &env, &theme);
    let ids = scene.keys.iter().filter(|k| !files(k.ops(false)).is_empty()).map(|k| k.id.clone()).collect();
    (scene, ids)
}

// 大千's , . ; / - selected as the keys of those ids, a selector's comma not read as the list's; a digit pad's and
// 注音九键's places as the keys there
#[test]
fn a_single_key_of_any_name_is_the_key_of_that_id_alone() {
    for (board, pad, names) in [
        ("zhuyin", None, vec![",", ".", ";", "/", "-", "q"]),
        ("zhuyin-nine", None, vec!["r1c1", "r1c2", "r4c4", "r2c5", "backspace"]),
        ("number", Some("full"), vec!["="]),
        ("number", Some("full"), vec!["."]),
        ("number", Some("full"), vec!["0"]),
    ] {
        let (scene, mut ids) = imaged(board, pad, &names);
        ids.sort();
        ids.dedup();
        let mut expected = names.clone();
        expected.sort();
        assert_eq!(ids, expected, "{board}");
        for id in names.iter().filter(|_| board != "zhuyin-nine") {
            assert!(!words(key(&scene, id).ops(false)), "{board}/{id}");
        }
    }
    let star = keyed(material(), vec![("number/*", own(None, None, KeyLabel::Hide))]);
    assert!(text(&star, "T", false).contains("number/\\*"));
}

#[test]
fn any_name_of_a_file_or_theme_reads() {
    let base = material();
    let at = |path: &str| NineSlice { file: units(path), ..slice("") };
    let (long, longer) = (format!("/t/{}.png", "x".repeat(200)), format!("/v/{}.png", "x".repeat(200)));
    let odd = "/t/b,c:d?\"e\"<f>|g*h\\i.png";
    let keys = Keys {
        letter: kind(KeyFill::Image(at("/t/a (1).png")), KeyPressed::Image(at("/u/a_(1).png"))),
        function: kind(KeyFill::Image(at(&long)), KeyPressed::Image(at(odd))),
        space: kind(KeyFill::Image(at("/t/ta\tb.png")), KeyPressed::Image(at("/t/"))),
        enter: kind(KeyFill::Image(at(&longer)), KeyPressed::Image(at("/t/a\u{1}.png"))),
        ..base.keys.clone()
    };
    let look = ThemeLook { keys, ..base.clone() };
    let names = file_names(&look);
    let name = |path: &str| {
        let made = &names.iter().find(|(p, _)| **p == units(path)).expect(path).1;
        String::from_utf16(made).unwrap()
    };
    assert_eq!(name("/t/a (1).png"), "a__1_.png");
    assert_eq!(name("/u/a_(1).png"), "a__1_~2.png");
    assert_eq!(name(odd), "b_c_d__e__f__g_h_i.png");
    assert_eq!(name(&long), format!("{}.png", "x".repeat(124)));
    assert_eq!(name(&longer), format!("{}~2.png", "x".repeat(122)));
    assert_eq!(name("/t/"), "_");
    assert_eq!(name("/t/a\u{1}.png"), "a_.png");
    for (given, shown) in [
        ("名".repeat(80), "名".repeat(64)),
        (String::new(), "theme".into()),
        ("  ".into(), "theme".into()),
        ("a".into(), "a".into()),
        (format!("a{}", "😀".repeat(40)), format!("a{}", "😀".repeat(31))),
    ] {
        assert_eq!(read(&text(&look, &given, false), MAX_STYLES).name, shown);
    }
    let scene = drawn(&look, &portrait());
    assert_eq!(files(key(&scene, "q").ops(false)), ["a__1_.png"]);
    assert!(files(key(&scene, "q").ops(true)).contains(&"a__1_~2.png"));
    // dots alone name no file, and two folders' files of one name stay two
    let keys = Keys {
        letter: kind(KeyFill::Image(at("/t/a/key.png")), KeyPressed::Image(at("/t/b/key.png"))),
        function: kind(KeyFill::Image(at("/t/c/key")), KeyPressed::Image(at("/t/d/key"))),
        space: kind(KeyFill::Image(at("/t/...")), KeyPressed::Darken),
        ..base.keys.clone()
    };
    let look = ThemeLook { keys, ..base };
    let names: Vec<String> = file_names(&look).into_iter().map(|(_, n)| String::from_utf16(&n).unwrap()).collect();
    assert_eq!(names, ["key.png", "key~2.png", "key", "key~2", "_"]);
    let scene = drawn(&look, &portrait());
    assert_eq!(files(key(&scene, "q").ops(false)), ["key.png"]);
    assert!(files(key(&scene, "q").ops(true)).contains(&"key~2.png"));
}

#[test]
fn a_look_without_picture_or_font_names_none() {
    let xml = text(&material(), "T", false);
    assert!(!xml.contains("<picture") && !xml.contains("<font"), "{xml}");
}

// @Uat("PAN-42")
#[test]
fn the_default_look_tints_a_locked_number_pads_lock_the_accent() {
    let look = material();
    let mut env = forms::env("number", &forms::block());
    env.states = vec![("lock".into(), [KeyState::Locked].into_iter().collect())];
    let s = forms::scene_in("number", &env, &theme(&look));
    let lock = |o: &Op| if let Op::Icon { name, tint, .. } = o { (name == "lock").then_some(*tint) } else { None };
    let tints: Vec<Argb> = key(&s, "back").ops(false).iter().filter_map(lock).collect();
    assert_eq!(vec![color(&look, "accentKey")], tints);
}
