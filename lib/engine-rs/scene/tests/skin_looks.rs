//! Looks made here, without a skin's files, written as themes: what of a skin a theme and its pack have room for, as
//! Kotlin's SkinThemeFeaturesTest and SkinLooksTest have them.
#[path = "common/skins.rs"]
mod skins;

use skins::Fixtures;
use std::rc::Rc;
use youmo_scene::layout::check::{self, Sources};
use youmo_scene::layout::reader as layouts;
use youmo_scene::parsed::Parsed;
use youmo_scene::skin::SkinError;
use youmo_scene::skin::files::SkinPlatform;
use youmo_scene::skin::icons;
use youmo_scene::skin::look::{
    SkinAction, SkinBoard, SkinFill, SkinIcon, SkinKey, SkinKeyBox, SkinLook, SkinNote, SkinSource, Variant,
};
use youmo_scene::skin::pixels::{Pixels, PxBox, SkinImage, argb_of};
use youmo_scene::skin::theme::{self, SkinConversion, SkinOutput, SkinTheme, png_bound};
use youmo_scene::theme::Theme;
use youmo_scene::theme::model::SystemColors;
use youmo_scene::theme::reader;

const BLACK: i32 = 0xFF00_0000u32 as i32;
const WHITE: i32 = -1;
const GREY: i32 = 0xFF80_8080u32 as i32;
const BLUE: i32 = 0xFF33_6699u32 as i32;

/// SkinFixtures.source.
struct Made {
    light: SkinLook,
    dark: Option<SkinLook>,
}

impl SkinSource for Made {
    fn name(&self) -> String {
        "Made".into()
    }

    fn author(&self) -> String {
        String::new()
    }

    fn preview(&self) -> Option<Vec<u8>> {
        None
    }

    fn variants(&self) -> Vec<Variant> {
        if self.dark.is_some() { vec![Variant::Light, Variant::Dark] } else { vec![Variant::Light] }
    }

    fn look(&self, variant: Variant) -> Result<SkinLook, SkinError> {
        Ok(if variant == Variant::Dark { self.dark.clone().unwrap() } else { self.light.clone() })
    }
}

fn converted_on(platform: &dyn SkinPlatform, light: SkinLook, dark: Option<SkinLook>) -> SkinConversion {
    SkinTheme::new(&Made { light, dark }, &|_| None, "file", platform).write().unwrap()
}

fn converted(light: SkinLook, dark: Option<SkinLook>) -> SkinConversion {
    converted_on(&Fixtures, light, dark)
}

fn read(xml: &str) -> Theme {
    match reader::theme(xml, &SystemColors::default(), Some("0.6.3"), reader::PACK_MAX_STYLES) {
        Parsed::Ok { value, warnings } if warnings.is_empty() => value,
        other => panic!("{other:?}\n{xml}"),
    }
}

fn gradient(w: i32, h: i32, from: i32, to: i32) -> Pixels {
    let argb = (0..w * h).map(|i| {
        let t = (i / w) as f64 / h as f64;
        let ch = |s: i32| ((from >> s & 0xFF) as f64 * (1.0 - t) + (to >> s & 0xFF) as f64 * t) as i32;
        argb_of(0xFF, ch(16), ch(8), ch(0))
    });
    Pixels::with(w, h, argb.collect())
}

fn face(side: i32, margin: i32, color: i32) -> Pixels {
    let mut p = Pixels::new(side, side);
    p.paste(&Pixels::filled(side - 2 * margin, side - 2 * margin, color), margin, margin);
    p
}

fn solid(argb: i32) -> Option<SkinFill> {
    Some(SkinFill::Color(argb))
}

fn look(dark: bool) -> SkinLook {
    let mut l = SkinLook::new(1080);
    let (from, to) = if dark { (0xFF20_2020u32, 0xFF10_1010u32) } else { (0xFFE0_E0E0, 0xFFC0_C0C0) };
    l.board = Some(gradient(1080, 600, from as i32, to as i32));
    l.put_key("key", SkinKey::new(solid(WHITE), solid(GREY), Some(BLACK), None, false));
    l.put_key("key.function", SkinKey::new(solid(GREY), solid(WHITE), Some(WHITE), Some(BLACK), true));
    l
}

fn lines<'c>(c: &'c SkinConversion, select: &str) -> Vec<&'c str> {
    let of = format!("select=\"{select}\"");
    c.theme_xml.lines().map(str::trim).filter(|l| l.contains(&of)).collect()
}

// the one line of [select] with [attr]
fn line<'c>(c: &'c SkinConversion, select: &str, attr: &str) -> &'c str {
    let of: Vec<&str> = lines(c, select).into_iter().filter(|l| l.contains(attr)).collect();
    assert_eq!(of.len(), 1, "{attr} on {select} in\n{}", c.theme_xml);
    of[0]
}

#[track_caller]
fn has(text: &str, all: &[&str]) {
    for a in all {
        assert!(text.contains(a), "no {a} in\n{text}");
    }
}

fn names(c: &SkinConversion) -> Vec<&str> {
    c.files.iter().map(SkinOutput::name).collect()
}

fn picture<'c>(c: &'c SkinConversion, name: &str) -> &'c Pixels {
    match c.files.iter().find(|f| f.name() == name) {
        Some(SkinOutput::Image { pixels, .. }) => pixels,
        other => panic!("{name}: {other:?} of {:?}", names(c)),
    }
}

fn noted(c: &SkinConversion) -> Vec<SkinNote> {
    c.notes.0.iter().map(|(n, _)| *n).collect()
}

fn args(c: &SkinConversion, note: SkinNote) -> Option<Vec<&str>> {
    c.notes.get(note).map(|a| a.iter().map(String::as_str).collect())
}

#[test]
fn a_look_of_keys_and_a_board_is_a_theme_of_the_first_version() {
    let c = converted(look(false), None);
    has(&c.theme_xml, &["min-app=\"0.6.0\""]);
    assert_eq!(c.theme_xml, c.theme_xml_with_layouts);
    assert!(c.layouts.is_empty());
    assert!(["<icon ", "sticker", "variant=\"dark\" src"].iter().all(|x| !c.theme_xml.contains(x)));
    assert_eq!(names(&c), ["board.png"]);
    read(&c.theme_xml);
}

#[test]
fn a_keys_icons_and_the_pressed_ones() {
    let mut l = look(false);
    l.icon("backspace", &face(64, 8, WHITE), Some(&face(64, 8, GREY)));
    l.icon("enter", &face(64, 8, WHITE), Some(&gradient(64, 64, WHITE, BLUE)));
    l.icon("shift-locked", &face(64, 8, BLUE), Some(&gradient(64, 64, WHITE, BLUE)));
    l.icon("emoji", &gradient(300, 300, WHITE, BLUE), None);
    l.icon("not-a-name", &face(64, 8, WHITE), None);
    let c = converted(l, None);
    has(
        &c.theme_xml,
        &[
            r#"<icon name="backspace" src="icon-backspace.png" tint="true"/>"#,
            r##"<style select="key[role=backspace]" icon-color="#ffffff"/>"##,
            r##"<style select="key[role=backspace]:pressed" icon-color="#808080"/>"##,
            r#"<icon name="enter-pressed" src="icon-enter-p.png"/>"#,
            r#"<style select="key.enter:pressed icon" return-icon-newline="icon(enter-pressed)"/>"#,
            // a state's icon only in its state, a bar's drawn as it is
            r##"<style select="key[role=shift]:locked" icon-color="#336699"/>"##,
            r#"<icon name="emoji" src="icon-emoji.png"/>"#,
            r#"min-app="0.6.3""#,
        ],
    );
    assert!(!names(&c).contains(&"icon-shift-locked-p.png"));
    assert!(lines(&c, "key[role=shift]:shifted:pressed icon").is_empty());
    assert_eq!(picture(&c, "icon-emoji.png").width, 256);
    assert_eq!(noted(&c), [SkinNote::KeyIcons]);
    assert!(read(&c.theme_xml).icons.iter().any(|(n, _)| n == "enter-pressed"));
}

// `:pressed` selects a shifted or locked one too: those keep their own picture
#[test]
fn shifts_pressed_picture_is_only_the_unshifted_ones() {
    let mut l = look(false);
    l.icon("shift", &face(64, 8, WHITE), Some(&gradient(64, 64, WHITE, BLUE)));
    let c = converted(l, None);
    has(
        &c.theme_xml,
        &[
            r#"<style select="key[role=shift]:pressed icon" content="icon(shift-pressed)"/>"#,
            r#"<style select="key[role=shift]:shifted:pressed icon" content="icon(shift-once)"/>"#,
            r#"<style select="key[role=shift]:locked:pressed icon" content="icon(shift-locked)"/>"#,
        ],
    );
    read(&c.theme_xml);
}

#[test]
fn letters_as_stickers() {
    let mut l = look(false);
    l.letter_image('A', &face(300, 10, BLUE), Some(&face(300, 10, GREY)));
    l.letter_image('b', &face(100, 10, BLUE), Some(&face(100, 10, BLUE)));
    l.letter_image('1', &face(100, 10, BLUE), None);
    let c = converted(l, None);
    assert_eq!(lines(&c, "qwerty/a"), [r#"<style select="qwerty/a" sticker="st-a.png"/>"#]);
    assert_eq!((lines(&c, "qwerty/a label").len(), lines(&c, "qwerty/a:pressed").len()), (1, 1));
    assert!(lines(&c, "qwerty/b:pressed").is_empty());
    assert_eq!(picture(&c, "st-a.png").width, theme::MAX_STICKER_SIDE);
    read(&c.theme_xml);
}

#[test]
fn an_icon_or_a_letter_not_the_apps_is_not_kept() {
    let mut l = SkinLook::new(1080);
    l.icon("F999", &face(64, 8, WHITE), None);
    l.letter_image('1', &face(64, 8, WHITE), None);
    l.letter_image('Q', &gradient(600, 600, WHITE, BLUE), None);
    l.letter_image('q', &face(64, 8, WHITE), None);
    assert!(l.icons.is_empty());
    assert_eq!(l.notes.0.iter().map(|(n, _)| *n).collect::<Vec<_>>(), [SkinNote::KeyIcons]);
    // the first of a letter twice
    assert_eq!(l.letter_images.iter().map(|(k, i)| (*k, i.normal.width)).collect::<Vec<_>>(), [('q', 256)]);
}

#[test]
fn a_keys_text_and_press_as_the_skin_has_them() {
    let key = SkinKey::new(solid(WHITE), solid(GREY), Some(BLACK), None, false);
    let mut l = look(false);
    l.put_key(
        "key",
        SkinKey {
            pressed_icon_color: Some(BLUE),
            mark_color: Some(GREY),
            pressed_mark_color: Some(BLUE),
            scale: Some(110),
            weight: Some(700),
            press_scale: Some(95),
            transition_ms: Some(60),
            press_sink: Some(2.0),
            ..key.clone()
        },
    );
    let c = converted(l, None);
    has(line(&c, "key", "scale"), &[r#"scale="110%""#, r#"weight="700""#]);
    has(
        line(&c, "key:pressed", "press-scale"),
        &[r##"icon-color="#336699""##, r#"press-scale="95%""#, r#"transition="60ms ease-out""#, r#"press-sink="2dp""#],
    );
    assert_eq!((lines(&c, "key mark").len(), lines(&c, "key:pressed mark").len()), (1, 1));
    has(&c.theme_xml, &[r#"min-app="0.6.0""#]);
    read(&c.theme_xml);

    // past what a theme takes: held to it
    let mut l = look(false);
    l.put_key(
        "key",
        SkinKey {
            scale: Some(140),
            weight: Some(500),
            press_scale: Some(120),
            transition_ms: Some(900),
            press_sink: Some(-1.0),
            ..key
        },
    );
    let function = SkinKey::new(solid(GREY), None, Some(WHITE), None, true);
    l.put_key(
        "key.function",
        SkinKey { scale: Some(10), press_scale: Some(10), press_sink: Some(f64::NAN), ..function },
    );
    let c = converted(l, None);
    let at_rest = line(&c, "key", "scale");
    assert!(at_rest.contains(r#"scale="130%""#) && !at_rest.contains("weight"), "{at_rest}");
    has(
        line(&c, "key:pressed", "press-scale"),
        &[r#"press-scale="110%""#, r#"transition="600ms ease-out""#, r#"press-sink="0dp""#],
    );
    has(line(&c, "key.function", "scale"), &[r#"scale="85%""#]);
    assert!(!line(&c, "key.function:pressed", "press-scale").contains("press-sink"));
    read(&c.theme_xml);
}

#[test]
fn a_dark_board_of_its_own() {
    let mut l = look(false);
    l.dark_picture = Some(gradient(1080, 600, 0xFF10_1010u32 as i32, BLACK));
    // one version: no dark version to draw it in, and nothing wrong with the picture to tell of
    let one = converted(l, None);
    assert!(!one.notes.has(SkinNote::DarkPicture) && !names(&one).contains(&theme::DARK_BOARD_FILE));
    let two = converted(look(false), Some(look(true)));
    has(&two.theme_xml, &[r#"<picture variant="dark" src="board-dark.png">"#]);
    assert!(names(&two).contains(&theme::DARK_BOARD_FILE));
    read(&two.theme_xml);
}

#[test]
fn a_second_board_is_made_small_and_one_like_the_first_is_none() {
    let board = |w, h, from, to| {
        let mut l = SkinLook::new(1080);
        l.board = Some(gradient(w, h, from, to));
        l
    };
    let dark = |light, dark| picture(&converted(light, Some(dark)), theme::DARK_BOARD_FILE).width;
    assert_eq!(dark(board(3000, 200, WHITE, GREY), board(3000, 200, GREY, BLACK)), theme::DARK_PICTURE_SIDE);
    assert_eq!(dark(board(800, 200, WHITE, GREY), board(1600, 400, GREY, BLACK)), 800);
    let same = converted(board(800, 200, WHITE, GREY), Some(board(800, 200, WHITE, GREY)));
    assert!(!names(&same).contains(&theme::DARK_BOARD_FILE) && !same.notes.has(SkinNote::DarkPicture));
}

#[test]
fn returns_icons_in_colours_of_their_own_are_drawn_as_they_are() {
    let of = |search: i32| {
        let mut l = look(false);
        l.icon("enter", &face(64, 8, WHITE), None);
        l.icon("search", &face(64, 8, search), None);
        converted(l, None)
    };
    let coloured = |c: &SkinConversion| lines(c, "key.enter").iter().filter(|l| l.contains("icon-color")).count();
    let two = of(BLUE);
    has(
        &two.theme_xml,
        &[r#"<icon name="enter" src="icon-enter.png"/>"#, r#"<icon name="search" src="icon-search.png"/>"#],
    );
    // the function keys' alone, for the app's own icons: none of the skin's icons'
    assert_eq!(coloured(&two), 1);
    read(&two.theme_xml);
    let one = of(WHITE);
    has(&one.theme_xml, &[r#"<icon name="search" src="icon-search.png" tint="true"/>"#]);
    assert_eq!(coloured(&one), 2);
}

// @Uat("ST-217")
#[test]
fn every_icon_and_sticker_fits_the_pack_with_or_without_key_faces() {
    use youmo_scene::icons::{COMMANDS, KEYS, PANEL, RETURN, TOOLBAR};
    let icons_all: Vec<&str> =
        [&RETURN[..], &COMMANDS, &KEYS, &TOOLBAR, &PANEL].concat().into_iter().filter(|n| icons::is_name(n)).collect();
    // 48 faces at a key's largest side, some 50 MB, go in first: they count against the pack too
    for faces in [false, true] {
        let mut l = look(false);
        for (i, ch) in ('a'..='x').enumerate().filter(|_| faces) {
            let side = theme::MAX_KEY_SIDE;
            let fill = |from, to: i32| Some(SkinFill::image(Rc::new(gradient(side, side, from, BLACK | to)), None));
            let key = SkinKey::new(fill(WHITE, i as i32), fill(GREY, (i as i32) << 8), Some(BLACK), None, false);
            l.put_key(format!("qwerty/{ch}"), key);
        }
        for n in &icons_all {
            l.icon(n, &gradient(256, 256, WHITE, BLUE), Some(&gradient(256, 256, BLUE, WHITE)));
        }
        for ch in 'a'..='z' {
            l.letter_image(ch, &gradient(256, 256, WHITE, GREY), Some(&gradient(256, 256, GREY, WHITE)));
        }
        let c = converted(l, None);
        assert_eq!(names(&c).iter().filter(|n| n.starts_with("l-qwerty-")).count(), if faces { 48 } else { 0 });
        let bytes: i64 = c
            .files
            .iter()
            .map(|f| match f {
                SkinOutput::Bytes { bytes, .. } => bytes.len() as i64,
                SkinOutput::Image { pixels, max_bytes, shrink, .. } => {
                    let b = png_bound(pixels.width, pixels.height);
                    if *shrink { b.min(*max_bytes) } else { b }
                }
            })
            .sum();
        assert!(bytes <= theme::MAX_PACK_BYTES - theme::MAX_THEME_XML_BYTES, "{bytes}");
        assert!(c.files.len() < theme::MAX_PACK_ENTRIES, "{}", c.files.len());
        assert!(c.theme_xml.len() as i64 <= theme::MAX_THEME_XML_BYTES);
        // the ones left out told of, not the import refused
        let told = [SkinNote::KeyIcons, SkinNote::ToolbarIcons, SkinNote::LetterImages];
        assert_eq!(told.iter().any(|n| c.notes.has(*n)), faces, "{:?}", c.notes);
        read(&c.theme_xml);
    }
}

// the pack filled by a font but for [room] bytes: what is left out after it, in order
fn filled(room: i64) -> SkinConversion {
    let mut l = look(false);
    let taken = png_bound(1080, 600) + room;
    let font = theme::MAX_PACK_BYTES - theme::MAX_THEME_XML_BYTES - taken;
    l.font = Some(("f.ttf".into(), vec![0; font as usize]));
    l.icon("backspace", &face(64, 8, WHITE), Some(&gradient(64, 64, WHITE, BLUE)));
    l.icon("clipboard", &face(64, 8, WHITE), None);
    l.letter_image('a', &face(100, 10, BLUE), None);
    converted(l, Some(look(true)))
}

// @Uat("ST-217")
#[test]
fn what_the_pack_has_no_room_for_is_left_out_in_its_order_and_told_of() {
    use SkinNote::{DarkPicture, KeyIcons, LetterImages, ToolbarIcons};
    let (board, icon) = (png_bound(1080, 600), png_bound(64, 64));
    let made = |c: &SkinConversion| -> Vec<String> {
        let of = |n: &&&str| **n == theme::DARK_BOARD_FILE || n.starts_with("icon-") || n.starts_with("st-");
        let mut l: Vec<String> = names(c).iter().filter(of).map(|n| n.to_string()).collect();
        l.sort();
        l
    };
    let told = |c: &SkinConversion| [DarkPicture, KeyIcons, ToolbarIcons, LetterImages].map(|n| c.notes.has(n));
    let none = filled(0);
    assert_eq!((made(&none), told(&none)), (vec![], [true; 4]));
    // the dark picture first, then icons at rest, then the pressed ones, then stickers
    let dark = filled(board + 1000);
    assert_eq!((made(&dark), told(&dark)), (vec!["board-dark.png".to_string()], [false, true, true, true]));
    let at_rest = filled(board + 2 * icon + 1000);
    assert_eq!(made(&at_rest), ["board-dark.png", "icon-backspace.png", "icon-clipboard.png"]);
    assert_eq!(told(&at_rest), [false, true, false, true]);
    let all = filled(board + 3 * icon + png_bound(100, 100) + 1000);
    assert_eq!(
        made(&all),
        ["board-dark.png", "icon-backspace-p.png", "icon-backspace.png", "icon-clipboard.png", "st-a.png"]
    );
    assert_eq!(told(&all), [false; 4]);
    read(&all.theme_xml);
}

fn role(r: &str) -> SkinAction {
    SkinAction::Role(r.into())
}

fn row(y: f64, mut x: f64, keys: Vec<(SkinAction, f64)>) -> Vec<SkinKeyBox> {
    let mut out = Vec::new();
    for (action, w) in keys {
        out.push(SkinKeyBox { x, y, w, h: 150.0, action });
        x += w;
    }
    out
}

fn roles(all: &[(&str, f64)]) -> Vec<(SkinAction, f64)> {
    all.iter().map(|(r, w)| (role(r), *w)).collect()
}

fn letters(s: &str, w: f64) -> Vec<(SkinAction, f64)> {
    s.chars().map(|c| (SkinAction::Letter(c), w)).collect()
}

fn qwerty_rows() -> Vec<Vec<SkinKeyBox>> {
    let third = [roles(&[("shift", 162.0)]), letters("zxcvbnm", 108.0), roles(&[("backspace", 162.0)])].concat();
    let bottom = [
        ("symbols", 120.0),
        ("numbers", 120.0),
        ("comma", 100.0),
        ("space", 480.0),
        ("period", 100.0),
        ("enter", 160.0),
    ];
    vec![
        row(0.0, 0.0, letters("qwertyuiop", 108.0)),
        row(150.0, 54.0, letters("asdfghjkl", 108.0)),
        row(300.0, 0.0, third),
        row(450.0, 0.0, roles(&bottom)),
    ]
}

fn board(id: &str, rows: Vec<Vec<SkinKeyBox>>) -> SkinBoard {
    SkinBoard { id: id.into(), rows, width: 1080.0 }
}

fn boards(l: SkinLook, all: Vec<SkinBoard>) -> SkinLook {
    SkinLook { layouts: all, ..l }
}

fn ids(c: &SkinConversion) -> Vec<&str> {
    c.layouts.iter().map(|(id, _)| id.as_str()).collect()
}

#[test]
fn boards_that_take_and_ones_that_do_not() {
    use SkinNote::{Layout, LayoutExtra, LayoutLacks, LayoutSome};
    let both = || boards(look(false), vec![board("qwerty", qwerty_rows()), board("nine", qwerty_rows())]);
    let c = converted(both(), None);
    assert_eq!((ids(&c), args(&c, LayoutSome)), (vec!["qwerty"], Some(vec!["nine"])));
    assert_eq!((args(&c, LayoutExtra), args(&c, LayoutLacks)), (None, None));
    let written = layouts::layout(&c.layouts[0].1).or_null().unwrap();
    let min = check::min_app(&written);
    assert_eq!(written.meta.unwrap().min_app.as_deref(), Some(min.as_str()));
    has(&c.theme_xml, &[r#"min-app="0.6.0""#]);
    has(&c.theme_xml_with_layouts, &[&format!("min-app=\"{min}\"")]);
    read(&c.theme_xml_with_layouts);

    let alone = |rows| converted(boards(SkinLook::new(1080), vec![board("qwerty", rows)]), None);
    // a row of the skin's own under the keys: left out and said so
    let tool = SkinKeyBox { x: 0.0, y: 600.0, w: 1080.0, h: 100.0, action: role("emoji") };
    let c = alone([qwerty_rows(), vec![vec![tool]]].concat());
    assert_eq!((ids(&c), args(&c, LayoutExtra)), (vec!["qwerty"], Some(vec!["qwerty"])));
    assert_eq!(args(&c, LayoutLacks), None);
    // one without ⇧: written, and what it lacks said with the board's id
    let mut rows = qwerty_rows();
    rows[2].retain(|k| k.action != role("shift"));
    let c = alone(rows);
    assert_eq!((ids(&c), args(&c, LayoutLacks)), (vec!["qwerty"], Some(vec!["qwerty\tshift"])));
    // a board a reader got wrong leaves out its layout, not the skin
    let mut rows = qwerty_rows();
    rows.iter_mut().flatten().for_each(|k| k.x = f64::NAN);
    let c = alone(rows);
    assert!(c.layouts.is_empty() && c.notes.has(Layout));
    read(&c.theme_xml);

    // none that take: the other note
    let c = converted(boards(SkinLook::new(1080), vec![board("nine", qwerty_rows())]), None);
    assert!(c.notes.has(Layout) && !c.notes.has(LayoutSome));
    // and no layouts without the app's
    assert!(converted_on(&Bare, both(), None).layouts.is_empty());
}

// its min-app, and the theme's with it, an app's that takes one lacking keys
#[test]
fn a_nine_key_board_without_0_is_for_a_newer_app() {
    let digits = |y, s, last| row(y, 172.8, [letters(s, 237.6), roles(&[(last, 194.4)])].concat());
    let bottom = [("symbols", 172.8), ("numbers", 151.2), ("emoji", 100.0), ("space", 461.6), ("enter", 194.4)];
    let rows = vec![
        digits(0.0, "123", "backspace"),
        digits(150.0, "456", "reset"),
        digits(300.0, "789", "emoji"),
        row(450.0, 0.0, roles(&bottom)),
    ];
    let c = converted(boards(SkinLook::new(1080), vec![board("nine", rows)]), None);
    assert_eq!(args(&c, SkinNote::LayoutLacks), Some(vec!["nine\tdigits\t0"]));
    has(&c.layouts[0].1, &[r#"min-app="0.6.3""#]);
    has(&c.theme_xml_with_layouts, &[r#"min-app="0.6.3""#]);
}

/// Without the app's layouts.
struct Bare;

impl SkinPlatform for Bare {
    fn image(&self, _: &[u8]) -> Option<Rc<dyn SkinImage>> {
        None
    }

    fn legacy_text(&self, _: &[u8]) -> String {
        String::new()
    }

    fn layout_sources(&self) -> Option<&Sources> {
        None
    }
}

#[test]
fn an_icon_in_the_middle_of_a_key_sized_picture_is_drawn_at_its_size() {
    let mut key = Pixels::new(360, 150);
    key.paste(&Pixels::filled(36, 36, BLUE), 162, 57);
    let SkinIcon { normal, pressed } = icons::close(&key, Some(&key), 72);
    assert_eq!((normal.width, normal.height), (72, 72));
    assert_eq!(normal.opaque_bounds(), Some(PxBox { left: 18, top: 18, right: 54, bottom: 54 }));
    assert_eq!(pressed.map(|p| p.width), Some(72));
    // one that fills its picture as it is
    assert_eq!(icons::close(&Pixels::filled(40, 40, WHITE), None, 72).normal.width, 40);
}

#[test]
fn a_word_of_its_grounds_colour_is_made_one_to_read() {
    let argb = |rgb: i32| BLACK | rgb;
    let key = |fill, color| SkinKey::new(solid(argb(fill)), None, Some(argb(color)), None, true);
    let mut l = SkinLook::new(1080);
    l.board_color = Some(argb(0xEEEEEE));
    l.put_key("key", key(0xFFFFFF, 0x222222));
    l.put_key("key.function", key(0xDDDDDD, 0xE0E0E0));
    l.put_key("key.space", key(0x202020, 0x222222));
    l.put_key("key[role=shift]", key(0xDDDDDD, 0x666666));
    l.first = Some(argb(0xEDEDED));
    l.candidate = Some(argb(0x333333));
    let c = converted(l, None);
    has(line(&c, "key.function", "fill"), &[r##" color="#222222""##]);
    has(line(&c, "key.space", "fill"), &[r##" color="#ffffff""##]);
    has(line(&c, "key[role=shift]", "fill"), &[r##" color="#666666""##]);
    has(&c.theme_xml, &[r##"<color name="first" value="#333333"/>"##]);
}
