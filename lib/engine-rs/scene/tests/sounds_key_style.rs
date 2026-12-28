//! Theme sounds icons, key style over.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::bar_look;
use youmo_scene::engine::env::{Env, KeyStyleOver, Level, gap_compact};
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::json::env_json;
use youmo_scene::parsed::Parsed;
use youmo_scene::scene::{KeyNode, KeyState, Op, Scene};
use youmo_scene::shape::Shape;
use youmo_scene::theme::Theme;
use youmo_scene::theme::cascade::Cascades;
use youmo_scene::theme::colors::Argb;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::sound_key::SoundKey;
use youmo_scene::theme::values::Value;

// 060-theme-sounds-icons, a theme read: its `<sounds>`, and its own `<icon>`s named by `icon()`.
fn with(sounds: &str) -> String {
    material_light_source().replace("</theme>", &format!("{sounds}\n</theme>"))
}

fn one(v: Vec<String>, what: &str) {
    assert_eq!(1, v.len(), "{v:?}");
    assert!(v[0].contains(what), "{v:?}");
}

fn pair(a: &str, b: &str) -> (String, String) {
    (a.into(), b.into())
}

// <sounds>, last; a class a <sound>, a later version's warned of and kept
#[test]
fn sounds_are_read() {
    let t = theme_plain(&with(
        "<sounds><sound key=\"letter\" src=\"tap.wav\"/><sound key=\"future\" src=\"f.ogg\" volume=\"50%\"/><sound key=\"space\" src=\"s.mp3\"/></sounds>",
    ));
    assert!(matches!(t, Parsed::Ok { .. }), "{:?}", t.problems());
    let w: Vec<String> = t.warnings().iter().map(|p| p.message.clone()).collect();
    let v = ok(t);
    assert_eq!(vec![pair("letter", "tap.wav"), pair("future", "f.ogg"), pair("space", "s.mp3")], v.sound_files);
    assert_eq!(vec![(SoundKey::Letter, "tap.wav".to_string()), (SoundKey::Space, "s.mp3".to_string())], v.sounds());
    assert_eq!(
        vec![
            "<sound volume=> is not supported by this version, ignored",
            "<sound key=\"future\"> is not supported by this version, ignored"
        ],
        w
    );
    // its other version keeps them
    assert_eq!(v.sound_files, v.variant(!v.dark).sound_files);
    assert_eq!(vec!["<sounds x=> is not supported by this version, ignored"], warnings(&with("<sounds x=\"1\"/>")));
    assert!(warnings(&with("<sounds/>")).is_empty());
    // twice, a class twice, over 16, a missing attribute, a bad file name, another element: refused
    assert_eq!(vec!["<sounds> given twice"], problems(&with("<sounds/><sounds/>")));
    assert_eq!(
        vec!["the sound letter is given twice"],
        problems(&with("<sounds><sound key=\"letter\" src=\"a.wav\"/><sound key=\"letter\" src=\"b.wav\"/></sounds>"))
    );
    let many: String = (1..=17).map(|i| format!("<sound key=\"k{i}\" src=\"{i}.wav\"/>")).collect();
    assert_eq!(vec!["over 16 sounds"], problems(&with(&format!("<sounds>{many}</sounds>"))));
    assert_eq!(vec!["<sound>: src= is required"], problems(&with("<sounds><sound key=\"letter\"/></sounds>")));
    assert_eq!(vec!["<sound>: key= is required"], problems(&with("<sounds><sound src=\"a.wav\"/></sounds>")));
    one(problems(&with("<sounds><sound key=\"letter\" src=\"a/b.wav\"/></sounds>")), "src=");
    one(problems(&with("<sounds><sound key=\"Letter!\" src=\"a.wav\"/></sounds>")), "key=");
    assert_eq!(vec!["<noise> is not allowed in <sounds>"], problems(&with("<sounds><noise/></sounds>")));
    // a <sound> of its own, out of <sounds>: no longer reserved
    one(problems(&with("<sound key=\"letter\" src=\"a.wav\"/>")), "<sound> is not allowed in <theme>");
    // last: after <icon>
    let icon = "<icon name=\"backspace\" src=\"b.svg\"/>";
    one(problems(&with(&format!("<sounds/>{icon}"))), "<icon> is out of order");
    assert!(matches!(theme_plain(&with(&format!("{icon}<sounds/>"))), Parsed::Ok { .. }));
}

// icon() names the app's icons or the theme's own; an <icon> drawn nowhere warned of
#[test]
fn a_themes_own_icons() {
    let star = "<icon name=\"star\" src=\"star.svg\"/>";
    let t = theme_plain(&with_style(&[&format!("<style select=\"*/space\" space-content=\"icon(star)\"/>{star}")]));
    assert!(matches!(t, Parsed::Ok { .. }), "{:?}", t.problems());
    assert!(t.warnings().is_empty(), "{:?}", t.warnings());
    // replacing the app's: drawn, no warning
    assert!(warnings(&with("<icon name=\"backspace\" src=\"b.svg\"/>")).is_empty());
    // a new name nothing names
    assert_eq!(
        vec!["<icon name=\"star\"> is no icon of the app's and no icon() names it: it is not drawn"],
        warnings(&with(star))
    );
}

// The app's 按键样式 over a 4.0 theme's keys, laid on each real key after the cascade: the key's own selectors,
// whatever their shape or order; 无边框 the same for every key, no exceptions.
// material-light less its own @flat styles and its space's and Return's: what the setting makes alone
fn base() -> String {
    material_light_source()
        .lines()
        .filter(|l| !(l.contains("@flat key") || l.contains("\"key.space\"") || l.contains("\"key.enter\"")))
        .collect::<Vec<_>>()
        .join("\n")
}

fn ks_theme(extra: &str, text: &str) -> Rc<Theme> {
    Rc::new(ok(theme_plain(&text.replace("</theme>", &format!("{extra}\n</theme>")))))
}

fn over_env(over: Option<&KeyStyleOver>, env: &Env) -> Env {
    Env { flat: over.is_some_and(|o| o.flat), key_style: over.cloned(), ..env.clone() }
}

fn ks_scene(theme: &Rc<Theme>, over: Option<&KeyStyleOver>, env: &Env) -> Scene {
    scene_of(&over_env(over, env), &qwerty(), theme)
}

fn key<'a>(s: &'a Scene, id: &str) -> &'a KeyNode {
    s.keys.iter().find(|k| k.id == id).unwrap()
}

fn radii(n: &KeyNode) -> [f64; 4] {
    match &n.shape {
        Shape::Rect(_, r) => *r,
        x => panic!("{x:?}"),
    }
}

// the face's inset in the cell, dp: top, right, bottom, left
fn inset(n: &KeyNode) -> Vec<f64> {
    let b = match &n.shape {
        Shape::Rect(b, _) => *b,
        x => panic!("{x:?}"),
    };
    [b.top - n.bounds.top, n.bounds.right - b.right, n.bounds.bottom - b.bottom, b.left - n.bounds.left]
        .iter()
        .map(|v| (v / DENSITY * 10.0).round() / 10.0)
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.6
}

const LOOSE: Level = Level { portrait: 5, landscape: 5 };
const TIGHT: Level = Level { portrait: 5, landscape: 3 };

fn over(across: Option<Level>, up_down: Option<Level>, radius_dp: Option<f64>, flat: bool) -> KeyStyleOver {
    KeyStyleOver { across, up_down, radius_dp, flat }
}

#[test]
fn none_set_is_the_themes_own_scene() {
    let t = ks_theme("", &base());
    let own = ks_scene(&t, None, &portrait());
    let none = ks_scene(&t, Some(&KeyStyleOver::default()), &portrait());
    assert_eq!(
        own.keys.iter().map(|k| &k.shape).collect::<Vec<_>>(),
        none.keys.iter().map(|k| &k.shape).collect::<Vec<_>>()
    );
    assert_eq!(
        own.keys.iter().map(|k| &k.faces).collect::<Vec<_>>(),
        none.keys.iter().map(|k| &k.faces).collect::<Vec<_>>()
    );
}

#[test]
fn the_spacings_are_every_real_keys_whatever_selects_it() {
    // Return's by its role, q's by its name, the landscape's written after Return's
    let t = ks_theme(
        r#"<style select="*/enter" inset="9dp 8dp"/><style select="qwerty/q" inset="1dp 1dp"/><style select="@landscape key" inset="2dp 6dp"/>"#,
        &base(),
    );
    let across = ks_scene(&t, Some(&over(Some(LOOSE), None, None, false)), &portrait());
    for (id, v) in [("enter", 9.0), ("q", 1.0), ("a", 7.0)] {
        let i = inset(key(&across, id));
        assert!(close(i[0], v) && close(i[2], v) && close(i[1], 5.0) && close(i[3], 5.0), "{id} {i:?}");
    }
    let up_down = ks_scene(&t, Some(&over(None, Some(LOOSE), None, false)), &portrait());
    for (id, h) in [("enter", 8.0), ("q", 1.0), ("a", 3.0)] {
        let i = inset(key(&up_down, id));
        assert!(close(i[1], h) && close(i[3], h) && close(i[0], 5.0) && close(i[2], 5.0), "{id} {i:?}");
    }
    // on its side the setting's other level; the other direction the theme's there: `@landscape key` wins a
    // letter (later than `key`), not Return or q (`*/enter`, `qwerty/q` weigh more)
    let land = ks_scene(&t, Some(&over(None, Some(TIGHT), None, false)), &Env { landscape: true, ..portrait() });
    for (id, h) in [("enter", 8.0), ("q", 1.0), ("a", 6.0)] {
        let i = inset(key(&land, id));
        assert!(close(i[0], 3.0) && close(i[1], h), "{id} {i:?}");
    }
    // 紧凑: the level shrunk as a 3.0 theme's
    let compact = ks_scene(&t, Some(&over(None, Some(LOOSE), None, false)), &compact());
    let i = inset(key(&compact, "a"));
    assert!(close(i[0], gap_compact(5) as f64), "{i:?}");
}

#[test]
fn the_themes_uneven_top_and_bottom_are_kept() {
    let t = ks_theme(r#"<style select="key" inset="4dp 3dp 6dp 3dp"/>"#, &base());
    let s = ks_scene(&t, Some(&over(None, Some(Level { portrait: 9, landscape: 6 }), None, false)), &portrait());
    let i = inset(key(&s, "a"));
    assert!(close(i[0], 8.0) && close(i[2], 10.0), "{i:?}");
}

#[test]
fn the_radius_is_every_keys_pressed_too() {
    let t = ks_theme(r#"<style select="*/enter" radius="12dp"/><style select="key:pressed" radius="20dp"/>"#, &base());
    let s = ks_scene(&t, Some(&over(None, None, Some(0.0), false)), &portrait());
    for id in ["a", "enter", "space", "shift"] {
        let n = key(&s, id);
        assert_eq!([0.0; 4], radii(n), "{id}");
        for o in n.faces.values().flatten() {
            if let Op::Fill { shape, .. } = o {
                match shape {
                    Shape::Rect(_, r) => assert_eq!([0.0; 4], *r, "{id} pressed"),
                    x => panic!("{x:?}"),
                }
            }
        }
    }
}

// a theme of no `key.space`, `key.enter` or `@flat` style (天青, 奶油…), with a cap and its shadows: 无边框 flat
// all the same, every key alike, the space and Return too
#[test]
fn without_borders_every_key_is_flat() {
    let t = ks_theme(
        r##"<style select="key" depth="4dp" inner-shadow="0 1dp 0 #ffffff" shadow="0 2dp 2dp #40000000" border="1dp #000000"/>"##,
        &base(),
    );
    let flat = over(None, None, None, true);
    let p = portrait();
    let c = compact();
    for env in [p.clone(), Env { landscape: true, ..p }, c.clone(), Env { landscape: true, ..c }] {
        for n in ks_scene(&t, Some(&flat), &env).keys {
            for (states, ops) in &n.faces {
                assert!(
                    !ops.iter().any(|o| matches!(o, Op::Shadow { .. } | Op::InnerShadow { .. } | Op::Stroke { .. })),
                    "{} {states:?} {ops:?}",
                    n.id
                );
                assert!(
                    !ops.iter().any(
                        |o| matches!(o, Op::Fill { color, .. } if color.alpha() != 0 && !states.contains(&KeyState::Pressed))
                    ),
                    "{} {states:?} {ops:?}",
                    n.id
                );
            }
        }
    }
}

#[test]
fn without_borders_nothing_sinks_or_has_depth() {
    let o = over(None, None, None, true).on(
        &vec![("press-sink".into(), Value::Number(2.0)), ("depth".into(), Value::Number(4.0))],
        false,
        false,
    );
    assert_eq!(Some(&Value::Number(0.0)), youmo_scene::kt::oget(&o, "press-sink"));
    assert_eq!(Some(&Value::Number(0.0)), youmo_scene::kt::oget(&o, "depth"));
}

const WHITE: Argb = Argb(-1);
const INK: Argb = Argb(0xff37474fu32 as i32);

// what the label or icon of key [id] is drawn in without borders, at rest and pressed, on the keyboard's [fill]
fn bare_ink(fill: &str, extra: &str, id: &str, env: &str) -> [Argb; 2] {
    let t = ks_theme(&format!("<style select=\"@flat keyboard\" fill=\"{fill}\"/>{extra}"), &base());
    let env = Env { pictures: ok(env_json::read(env)).pictures, ..portrait() };
    let s = ks_scene(&t, Some(&over(None, None, None, true)), &env);
    let of = |pressed: bool| {
        let ops = key(&s, id).faces.iter().find(|(s, _)| s.contains(&KeyState::Pressed) == pressed).unwrap().1;
        ops.iter()
            .find_map(|o| match o {
                Op::Text(t) if t.part.as_deref() == Some("label") => Some(t.color),
                Op::Icon { tint, .. } => Some(*tint),
                _ => None,
            })
            .unwrap()
    };
    [of(false), of(true)]
}

const DRAWS: &str = r#"{"width": 1, "height": 1, "density": 1}"#;
const DRAWS_NONE: &str = r#"{"width": 1, "height": 1, "density": 1, "pictures": false}"#;

#[test]
fn without_borders_a_gradients_every_stop_is_the_ground() {
    let white = r##"<style select="key" color="#ffffff"/>"##;
    let on = |fill: &str| bare_ink(fill, white, "a", DRAWS)[0];
    assert_eq!(WHITE, on("linear(90deg, #101010 0%, #303040 100%)"));
    assert_eq!(INK, on("linear(90deg, #ffffff 0%, #eceff1 100%)"));
    // read on one stop: left
    assert_eq!(WHITE, on("linear(90deg, #ffffff 0%, #101010 100%)"));
    // the key text's colour reads on one of the two, black on both
    let grey = r##"<style select="key" color="#888888"/>"##;
    let black = Argb(0xff000000u32 as i32);
    assert_eq!(black, bare_ink("linear(90deg, #707070 0%, #909090 100%)", grey, "a", DRAWS)[0]);
    // nothing is known of an image's colours
    assert_eq!(WHITE, on("image(k.png, 1 1 1 1)"));
}

#[test]
fn without_borders_a_pressed_keys_text_is_judged_on_its_overlay() {
    let white = |overlay: &str| {
        let extra =
            format!(r##"<style select="key" color="#ffffff"/><style select="key:pressed" overlay="{overlay}"/>"##);
        bare_ink("#eceff1", &extra, "a", DRAWS)
    };
    assert_eq!([INK, WHITE], white("#ff263238"));
    // a tint: as it rests
    assert_eq!([INK, INK], white("#1f000000"));
    // written for the ground, lost on the overlay
    let dark = r##"<style select="key:pressed" overlay="#ff37474f"/>"##;
    assert_eq!([INK, WHITE], bare_ink("#eceff1", dark, "a", DRAWS));
    // on a gradient it reads on at one end, as at rest
    let thin = r##"<style select="key" color="#ffffff"/><style select="key:pressed" overlay="#1fffffff"/>"##;
    assert_eq!([WHITE, WHITE], bare_ink("linear(90deg, #ffffff 0%, #b0b0b0 100%)", thin, "a", DRAWS));
    // a face pressed lays none
    let faced = format!(r##"<style select="key" color="#ffffff" press="face"/>{dark}"##);
    assert_eq!([INK, INK], bare_ink("#eceff1", &faced, "a", DRAWS));
}

#[test]
fn without_borders_the_ground_is_known_where_no_picture_is_drawn() {
    let white = r##"<style select="key" color="#ffffff"/>"##;
    assert_eq!(WHITE, bare_ink("picture", white, "a", DRAWS)[0]);
    assert_eq!(INK, bare_ink("picture", white, "a", DRAWS_NONE)[0]);
    // what the theme lays over its picture is laid on the background there too
    assert_eq!(WHITE, bare_ink("picture(0dp, 100%, #f0101010)", white, "a", DRAWS_NONE)[0]);
}

#[test]
fn without_borders_an_outline_excuses_the_words_not_the_icons() {
    let outlined = r##"<style select="key" color="#ffffff" icon-color="#ffffff" stroke="1dp #000000"/><style select="key.function" color="#ffffff" icon-color="#ffffff"/>"##;
    assert_eq!(WHITE, bare_ink("#eceff1", outlined, "a", DRAWS)[0]);
    assert_eq!(INK, bare_ink("#eceff1", outlined, "backspace", DRAWS)[0]);
}

#[test]
fn without_borders_a_faint_text_is_made_no_stronger_than_it_must() {
    let faint = r##"<style select="key" color="#30ffffff" icon-color="#30ffffff"/><style select="key.function" color="#30ffffff" icon-color="#30ffffff"/>"##;
    let ground = Argb(0xffeceff1u32 as i32);
    let reads = |c: Argb| bar_look::contrast(bar_look::over(c, ground), ground) >= 2.0;
    let now = bare_ink("#eceff1", faint, "a", DRAWS)[0];
    let of = |alpha: i32| Argb::of(alpha, INK.red(), INK.green(), INK.blue());
    assert_eq!(of(now.alpha()), now);
    assert!(reads(now) && !reads(of(now.alpha() - 1)) && now.alpha() < 160, "{now:?}");
    assert_eq!(now, bare_ink("#eceff1", faint, "backspace", DRAWS)[0]);
    // a file's own colours would come out stronger by its alpha alone
    let own = format!("{faint}<icon name=\"backspace\" src=\"b.svg\"/>");
    assert_eq!(of(0x30), bare_ink("#eceff1", &own, "backspace", DRAWS)[0]);
}

// one theme's cascade kept across its scenes (the app's, by the theme): a scene of another key style or form
// never takes a look worked out for one before
#[test]
fn a_shared_cascade_keeps_each_key_styles_and_forms_own_looks() {
    // no scene selectors (`@landscape key`…): one cascade for every form, as only the key tells the forms apart
    let text = base().lines().filter(|l| !l.contains("select=\"@")).collect::<Vec<_>>().join("\n");
    let t = ks_theme("", &text);
    let shared = Cascades::new(t.clone());
    let built = |o: Option<&KeyStyleOver>, env: &Env| {
        let e = over_env(o, env);
        ok(SceneBuilder::new(t.clone(), &e, &FixedMeasurer, &Material, Some(&shared)).build(&qwerty(), &Vec::new()))
    };
    let own = built(None, &portrait());
    let loose =
        over(Some(Level { portrait: 8, landscape: 8 }), Some(Level { portrait: 9, landscape: 2 }), Some(0.0), false);
    let portrait_ = built(Some(&loose), &portrait());
    let landscape = built(Some(&loose), &Env { landscape: true, ..portrait() });
    assert!(inset(key(&portrait_, "a")) != inset(key(&own, "a")), "{:?}", inset(key(&portrait_, "a")));
    assert!(radii(key(&portrait_, "a")) != radii(key(&own, "a")));
    assert!(inset(key(&landscape, "a"))[0] != inset(key(&portrait_, "a"))[0]);
    let compact = built(Some(&loose), &compact());
    assert!(inset(key(&compact, "a"))[0] != inset(key(&portrait_, "a"))[0]);
    // none again: the theme's own, as before any
    assert_eq!(key(&own, "a").faces, key(&built(None, &portrait()), "a").faces);
    assert_eq!(key(&ks_scene(&t, None, &portrait()), "a").faces, key(&built(None, &portrait()), "a").faces);
}

// ------------------------------------------------------------------ a Baidu and a Sogou skin

mod skin_fixtures {
    use std::path::Path;
    use std::rc::Rc;
    use youmo_scene::layout::check::Sources;
    use youmo_scene::parsed::Parsed;
    use youmo_scene::skin::converter;
    use youmo_scene::skin::files::{Entries, SkinPlatform};
    use youmo_scene::skin::pixels::{Pixels, PixelsImage, SkinImage, argb_of};
    use youmo_scene::theme::Theme;
    use youmo_scene::theme::model::SystemColors;
    use youmo_scene::theme::reader::{MAX_STYLES, theme};

    const HEAD: usize = 11;

    fn be32(b: &[u8], at: usize) -> i32 {
        i32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
    }

    struct Platform(Sources);

    impl SkinPlatform for Platform {
        fn image(&self, b: &[u8]) -> Option<Rc<dyn SkinImage>> {
            if b.len() < HEAD || &b[..3] != b"IMG" {
                return None;
            }
            let (w, h) = (be32(b, 3), be32(b, 7));
            let argb = (0..(w * h) as usize).map(|i| be32(b, HEAD + 4 * i)).collect();
            Some(Rc::new(PixelsImage(Pixels::with(w, h, argb))))
        }

        fn legacy_text(&self, b: &[u8]) -> String {
            format!("LEGACY:{}", b.len())
        }

        fn layout_sources(&self) -> Option<&Sources> {
            Some(&self.0)
        }
    }

    fn app_layouts() -> Sources {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../keyboard-scene/src/commonMain/layouts");
        let mut texts: Vec<(String, String)> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "xml"))
            .map(|p| (p.file_stem().unwrap().to_string_lossy().to_string(), std::fs::read_to_string(&p).unwrap()))
            .collect();
        texts.sort();
        let (fragments, layouts) = texts.into_iter().partition(|(id, _)| id == "grouped-bottom");
        Sources::new(layouts, fragments)
    }

    fn img(p: &Pixels) -> Vec<u8> {
        let mut out = b"IMG".to_vec();
        out.extend(p.width.to_be_bytes());
        out.extend(p.height.to_be_bytes());
        p.argb.iter().for_each(|v| out.extend(v.to_be_bytes()));
        out
    }

    fn c(argb: u32) -> i32 {
        argb as i32
    }

    // a key face: an opaque body of [color] inside a transparent [margin]
    fn face(w: i32, h: i32, margin: i32, color: u32) -> Pixels {
        let mut p = Pixels::new(w, h);
        p.paste(&Pixels::filled(w - 2 * margin, h - 2 * margin, c(color)), margin, margin);
        p
    }

    fn gradient(w: i32, h: i32, from: u32, to: u32) -> Pixels {
        let (from, to) = (c(from), c(to));
        let argb = (0..w * h)
            .map(|i| {
                let t = (i / w) as f64 / h as f64;
                let ch = |s: i32| (((from >> s) & 0xFF) as f64 * (1.0 - t) + ((to >> s) & 0xFF) as f64 * t) as i32;
                argb_of(0xFF, ch(16), ch(8), ch(0))
            })
            .collect();
        Pixels::with(w, h, argb)
    }

    fn text(s: &str) -> Vec<u8> {
        s.as_bytes().to_vec()
    }

    fn wav(ms: i32, rate: i32, channels: i32) -> Vec<u8> {
        let n = (rate * ms / 1000 * channels) as usize;
        let mut out = vec![0u8; 44 + 2 * n];
        let le =
            |out: &mut Vec<u8>, at: usize, v: i32, k: usize| (0..k).for_each(|i| out[at + i] = (v >> (8 * i)) as u8);
        out[0..4].copy_from_slice(b"RIFF");
        le(&mut out, 4, 36 + 2 * n as i32, 4);
        out[8..16].copy_from_slice(b"WAVEfmt ");
        le(&mut out, 16, 16, 4);
        le(&mut out, 20, 1, 2);
        le(&mut out, 22, channels, 2);
        le(&mut out, 24, rate, 4);
        le(&mut out, 28, rate * channels * 2, 4);
        le(&mut out, 32, channels * 2, 2);
        le(&mut out, 34, 16, 2);
        out[36..40].copy_from_slice(b"data");
        le(&mut out, 40, 2 * n as i32, 4);
        for i in 0..n {
            le(&mut out, 44 + 2 * i, (i as i32 % 64 - 32) * 500, 2);
        }
        out
    }

    /// One version at the top, Android's way.
    pub fn baidu() -> Entries {
        let mut f = Entries::new();
        f.put("Info.txt".into(), text("[Info]\nName=Sea Breeze\nAuthor=Ann\nVersion=1\n"));
        f.put("demo.png".into(), img(&gradient(400, 300, 0xFF336699, 0xFF99CCFF)));
        let mut atlas = Pixels::new(600, 260);
        atlas.paste(&face(162, 180, 6, 0xFFFFFFFF), 0, 0);
        atlas.paste(&face(162, 180, 6, 0xFF8899AA), 200, 0);
        atlas.paste(&face(162, 180, 6, 0xFF4477FF), 400, 0);
        let mut glyph = Pixels::new(40, 40);
        glyph.paste(&Pixels::filled(20, 30, c(0xFF102030)), 10, 5);
        atlas.paste(&glyph, 0, 210);
        f.put("res/keys.png".into(), img(&atlas));
        f.put(
            "res/keys.til".into(),
            text(
                "[IMG1]\nSOURCE_RECT=0,0,162,180\nINNER_RECT=30,30,102,120\n[IMG2]\nSOURCE_RECT=200,0,162,180\nINNER_RECT=230,30,102,120\n\
                 [IMG3]\nSOURCE_RECT=400,0,162,180\n[IMG4]\nSOURCE_RECT=0,210,40,40\n",
            ),
        );
        f.put("res/panel.png".into(), img(&gradient(1080, 600, 0xFFE0E8F0, 0xFF8090A0)));
        f.put("res/panel.til".into(), text("[IMG1]\nSOURCE_RECT=0,0,1080,600\nINNER_RECT=10,10,1060,580\n"));
        f.put("res/click.wav".into(), wav(80, 44100, 1));
        f.put(
            "port/res/default.css".into(),
            text(
                "[STYLE1]\nNM_IMG=keys,1\nHL_IMG=keys,3\n[STYLE2]\nNM_IMG=keys,2\nHL_IMG=keys,3\n[STYLE3]\nNM_COLOR=222222\nHL_COLOR=ff0000\n\
                 [STYLE4]\nNM_IMG=panel,1\n[STYLE5]\nNM_COLOR=CC336699\n[STYLE6]\nNM_COLOR=ff6600\n[STYLE7]\nPRESS_SOUND_PATH=click.wav\n\
                 [STYLE8]\nNM_IMG=keys,4\n[STYLE9]\nNM_IMG=keys,1\nPRESS_ANIM=1\n",
            ),
        );
        f.put(
            "port/gen.ini".into(),
            text("[PANEL]\nSIZE=1080,600\nBACK_STYLE=4,5\nSOUND_STYLE=7\n[CAND]\nLAYOUT_NAME=cand1\nVIEW_RECT=0,0,1080,126\n[INPUT]\nFORE_STYLE=6\n"),
        );
        f.put("port/cand1.cnd".into(), text("[CAND]\nBACK_STYLE=5\nFORE_STYLE=3\nFIRST_FORE=6\n"));
        f.put("port/hint1.pop".into(), text("[HINT]\nBACK_ICON=1\n[ICON1]\nBACK_STYLE=1\nFORE_STYLE=3\n"));
        let mut keys = String::new();
        let mut n = 0;
        for (y, row) in ["qwertyuiop", "asdfghjkl", "zxcvbnm"].iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                n += 1;
                keys += &format!(
                    "[KEY{n}]\nVIEW_RECT={},{},108,150\nBACK_STYLE=1\nFORE_STYLE=8\nCENTER={ch}\n",
                    x * 108 + y * 54,
                    y * 150
                );
            }
        }
        for (code, style) in [("F38", 2), ("F39", 9), ("F36", 2), ("F10", 2), ("F12", 2)] {
            n += 1;
            keys += &format!("[KEY{n}]\nVIEW_RECT=0,450,160,150\nBACK_STYLE={style}\nFORE_STYLE=3\nCENTER={code}\n");
        }
        // a sticker: drawn, no action
        keys += "[KEY99]\nVIEW_RECT=0,0,50,50\nBACK_STYLE=8\n";
        f.put("port/py_26.ini".into(), text(&keys));
        f
    }

    /// A day period and a night one.
    pub fn sogou() -> Entries {
        let mut f = Entries::new();
        f.put("phoneTheme.ini".into(), text("[General]\nskin_name=Warm Orange\nskin_author=Bo\nskin_version=1\n"));
        f.put(
            "time.ini".into(),
            text(
                "[General]\nSUPPORT_SCREEN=720,1080\n[1080]\nSTATUS_LIST=status1,status2\n\
                 [status1]\nSTART=6\nEND=18\n[status2]\nSTART=18,0\nEND=24,6\n",
            ),
        );
        f.put("preview_main.png".into(), img(&gradient(300, 200, 0xFFFF9900, 0xFFFFCC66)));
        f.put(
            "default/sound_android.ini".into(),
            text("[Key]\nsound=tick\n[Key_Space]\nsound=space\n[Key_Enter]\nsound=nothing\n"),
        );
        f.put("default/tick.wav".into(), wav(60, 44100, 1));
        f.put("default/space.wav".into(), wav(3000, 48000, 2));
        f.put("default/font.ttf".into(), text("font"));
        for i in 1..=2 {
            let r = format!("1080/status{i}/");
            let night = i > 1;
            f.put(
                format!("{r}bg.png"),
                img(&gradient(1080, 700, if night { 0xFF202020 } else { 0xFFFFE0B0 }, 0xFF805020)),
            );
            f.put(format!("{r}cand.png"), img(&Pixels::filled(40, 126, c(0x80FFFFFF))));
            f.put(format!("{r}key.png"), img(&face(106, 156, 4, if night { 0xFF444444 } else { 0xFFFFF5E8 })));
            f.put(format!("{r}key_p.png"), img(&face(106, 156, 4, 0xFFFFAA44)));
            f.put(format!("{r}fn.png"), img(&face(106, 156, 4, 0xFFDDAA77)));
            f.put(format!("{r}enter.png"), img(&face(106, 156, 4, 0xFFFF7700)));
            f.put(format!("{r}q.png"), img(&face(106, 156, 4, 0xFF00AA00)));
            f.put(
                format!("{r}phoneSkin.ini"),
                text(
                    "[RootView]\nBG_IMAGE=bg.png,10,1070,10,690\n[CandidateView]\nBG_IMAGE=cand.png\n\
                     [KeyBg_Default]\nNORMAL=key.png,20,86,20,136\nPRESSED=key_p.png,20,86,20,136\n\
                     [KeyBg_Function_Qwerty]\nNORMAL=fn.png,20,86,20,136\n[KeyBg_Enter]\nNORMAL=enter.png,20,86,20,136\n\
                     [Key_Enter_Qwerty]\nBG_IMAGES=KeyBg_Enter\n[KeyBg_Q]\nNORMAL=q.png\n[Key_Q]\nBG_IMAGES=KeyBg_Q\n\
                     [TextStyle_Qwerty]\nTEXT_COLOR=0xFF331100\nTEXT_COLOR_PRESSED=0xFFFFFFFF\nTYPEFACE=font.ttf\nTEXT_SIZE=20\n\
                     [TextStyle_FuncKey_26char]\nTEXT_COLOR=0xFF553311\n[TextStyle_Candidate]\nTEXT_COLOR=0xFF222222\n\
                     [TextStyle_Candidate_Highlight]\nTEXT_COLOR=0xFFFF6600\n[TextStyle_Composing]\nTEXT_COLOR=0xFF666666\n",
                ),
            );
        }
        f
    }

    /// Sogou's light look of [files], as the converter reads it.
    pub fn sogou_look(files: &Entries) -> youmo_scene::skin::look::SkinLook {
        use youmo_scene::skin::look::{SkinSource, Variant};
        let platform = Platform(app_layouts());
        let f = youmo_scene::skin::files::SkinFiles::new(files, &platform);
        youmo_scene::skin::sogou::SogouSkin::new(&f).unwrap().look(Variant::Light).unwrap()
    }

    /// Converted, its theme.xml read with no problem or warning.
    pub fn converted(files: &Entries) -> Rc<Theme> {
        let c = converter::convert(files, &Platform(app_layouts()), "file").unwrap_or_else(|e| panic!("{e:?}"));
        match theme(&c.theme_xml, &SystemColors::default(), Some("0.6.3"), MAX_STYLES) {
            Parsed::Ok { value, warnings } if warnings.is_empty() => Rc::new(value),
            p => panic!("{p:?}\n{}", c.theme_xml),
        }
    }
}

// a band begun before the picture's edge is none there: else the middle drawn wider than the keyboard
#[test]
fn a_sogou_band_before_the_pictures_edge_starts_at_it() {
    use youmo_scene::skin::look::SkinFill;
    use youmo_scene::skin::pixels::PxBox;
    let insets = |files: &youmo_scene::skin::files::Entries| match skin_fixtures::sogou_look(files)
        .keys
        .into_iter()
        .find(|(k, _)| k == "key")
        .unwrap()
        .1
        .fill
    {
        Some(SkinFill::Image(i)) => i.insets,
        f => panic!("{f:?}"),
    };
    let mut files = skin_fixtures::sogou();
    // key.png is 106 × 156
    assert_eq!(insets(&files), Some(PxBox { left: 20, top: 20, right: 20, bottom: 20 }));
    let ini = "1080/status1/phoneSkin.ini";
    let text = String::from_utf8(files.get(ini).unwrap().to_vec()).unwrap();
    files.put(ini.into(), text.replace("NORMAL=key.png,20,86,20,136", "NORMAL=key.png,-5,86,-5,136").into_bytes());
    assert_eq!(insets(&files), Some(PxBox { left: 0, top: 0, right: 20, bottom: 20 }));
}

// no exceptions: a converted skin's pictured keys lose their pictures too (what is set is what is drawn)
#[test]
fn without_borders_a_converted_skins_pictures_go_too() {
    let nine = |ops: &Vec<Op>| ops.iter().any(|o| matches!(o, Op::NineSlice { .. }));
    for files in [skin_fixtures::baidu(), skin_fixtures::sogou()] {
        let t = skin_fixtures::converted(&files);
        assert!(ks_scene(&t, None, &portrait()).keys.iter().any(|k| k.faces.values().any(nine)), "{}", t.name);
        for k in ks_scene(&t, Some(&over(None, None, None, true)), &portrait()).keys {
            assert!(!k.faces.values().any(nine), "{} {}: {:?}", t.name, k.id, k.faces);
        }
    }
}

// A theme's sounds of single keys: `<sound key="keys">`'s `<key select src>`, in <style>'s words for a key.
const KEYS: &str = "<sounds><sound key=\"letter\" src=\"tap.wav\"/><sound key=\"keys\" src=\"a.wav\"><key select=\"qwerty/a, */shift\" src=\"a.wav\"/><key select=\"qwerty/s\" src=\"s.wav\"/></sound></sounds>";

fn keys(inner: &str) -> String {
    with(&format!("<sounds><sound key=\"keys\" src=\"a.wav\">{inner}</sound></sounds>"))
}

#[test]
fn single_keys_sounds_are_read_and_written() {
    let read = theme_plain(&with(KEYS));
    assert!(read.warnings().is_empty(), "{:?}", read.warnings());
    let t = ok(read);
    // as an older version keeps them, which reads the five kinds alone
    assert_eq!(vec![pair("letter", "tap.wav"), pair("keys", "a.wav")], t.sound_files);
    assert_eq!(vec![(SoundKey::Letter, "tap.wav".to_string())], t.sounds());
    assert_eq!(vec!["a.wav", "s.wav"], t.key_sounds.iter().map(|k| k.file.as_str()).collect::<Vec<_>>());
    let text = youmo_scene::theme::writer::write(&t).unwrap();
    assert!(
        text.contains(
            "    <sound key=\"keys\" src=\"a.wav\">\n      <key select=\"qwerty/a, */shift\" src=\"a.wav\"/>\n      <key select=\"qwerty/s\" src=\"s.wav\"/>\n    </sound>\n"
        ),
        "{text}"
    );
    assert_eq!(t.key_sounds, ok(theme_plain(&text)).key_sounds);
    assert_eq!("/p/s.wav", t.with_paths(&|f| format!("/p/{f}")).key_sounds[1].file);
    assert_eq!(t.key_sounds, t.variant(!t.dark).key_sounds);
    let files = youmo_scene::theme::pack_check::files(&t);
    assert_eq!(vec!["a.wav", "s.wav", "tap.wav"], files.sounds.into_iter().collect::<Vec<_>>());
    // an older version's export: none left
    let old = theme_plain(&keys(""));
    assert!(old.warnings().is_empty());
    assert!(ok(old).key_sounds.is_empty());
}

#[test]
fn a_single_keys_sound_that_does_not_say_which_is_refused() {
    let one_key = |select: &str| problems(&keys(&format!("<key select=\"{select}\" src=\"a.wav\"/>")));
    assert_eq!(vec!["select=\"qwerty/\" is no selector"], one_key("qwerty/"));
    for s in ["@dark qwerty/a", "qwerty/a:pressed", "qwerty/a label", "popup", "qwerty/a, bar"] {
        assert_eq!(
            vec![format!("select=\"{s}\": a key's sound is chosen by the key alone, no scene, state or part")],
            one_key(s)
        );
    }
    one(problems(&keys("<key src=\"a.wav\"/>")), "select= is required");
    one(problems(&keys("<key select=\"qwerty/a\"/>")), "src= is required");
    one(problems(&keys("<key select=\"qwerty/a\" src=\"a/b.wav\"/>")), "src=");
    // a name of 128 characters, one outside the BMP counted as one
    let named = |n: usize| keys(&format!("<key select=\"qwerty/a\" src=\"{}.wav\"/>", "🎹".repeat(n)));
    assert!(problems(&named(125)).len() == 1 && theme_plain(&named(124)).problems().is_empty());
    let many: String = (0..257).map(|i| format!("<key select=\"qwerty/k{i}\" src=\"a.wav\"/>")).collect();
    assert_eq!(vec!["over 256 single keys' sounds"], problems(&keys(&many)));
    let list = (0..1001).map(|i| format!("qwerty/k{i}")).collect::<Vec<_>>().join(", ");
    assert_eq!(vec!["over 1000 selectors in <sounds>"], one_key(&list));
    // a later version's
    assert_eq!(
        vec!["<key volume=> is not supported by this version, ignored"],
        warnings(&keys("<key select=\"qwerty/a\" src=\"a.wav\" volume=\"1\"/>"))
    );
    assert_eq!(
        vec!["<chord> in <sound> is not supported by this version, ignored"],
        warnings(&keys("<chord src=\"a.wav\"/>"))
    );
    assert_eq!(
        vec!["<key> in <sound> is not supported by this version, ignored"],
        warnings(&with(
            "<sounds><sound key=\"letter\" src=\"a.wav\"><key select=\"qwerty/a\" src=\"b.wav\"/></sound></sounds>"
        ))
    );
}

#[test]
fn a_keys_own_sound_is_the_most_specific_that_selects_it() {
    let t = Rc::new(ok(theme_plain(&keys(
        "<key select=\"qwerty/a\" src=\"a.wav\"/><key select=\"key.letter\" src=\"any.wav\"/><key select=\"*/shift\" src=\"shift.wav\"/><key select=\"key.function\" src=\"fn.wav\"/><key select=\"qwerty/s\" src=\"s1.wav\"/><key select=\"qwerty/s\" src=\"s2.wav\"/><key select=\"k18/d\" src=\"d.wav\"/>",
    ))));
    let s = scene_of(&portrait(), &qwerty(), &t);
    let own = |id: &str| key(&s, id).own_sound.clone();
    assert_eq!(Some("a.wav".into()), own("a"));
    assert_eq!(Some("any.wav".into()), own("d"), "another board's d");
    assert_eq!(Some("s2.wav".into()), own("s"), "the later of two as specific");
    let shift = s.keys.iter().find(|k| k.role.as_deref() == Some("shift")).unwrap();
    assert_eq!(Some("shift.wav".into()), shift.own_sound);
    // the user's own layout made on it
    let mine = Env { base: Some("k18".into()), ..portrait() };
    assert_eq!(Some("d.wav".into()), key(&scene_of(&mine, &qwerty(), &t), "d").own_sound);
    // a theme of none
    let plain = scene_of(&portrait(), &qwerty(), &material_light());
    assert!(plain.keys.iter().all(|k| k.own_sound.is_none()));
}

// the import's limits over all of a theme's sound files
#[test]
fn a_themes_sounds_are_held_to_a_number_and_a_size_decoded() {
    use youmo_scene::theme::sound_file::{Format, Info, Over, over};
    let info = |channels, rate, ms| Info { format: Format::Wav, channels, rate, ms };
    assert_eq!(192_000, info(2, 48000, 1000).decoded());
    assert_eq!(None, over(&[]));
    assert_eq!(None, over(&vec![info(1, 44100, 1000); 64]));
    assert_eq!(Some(Over::Files), over(&vec![info(1, 8000, 10); 65]));
    assert_eq!(Some(Over::Decoded), over(&vec![info(2, 48000, 1000); 46]));
}

// @Uat("ST-95")
#[test]
fn the_compact_gap_is_forty_percent_to_the_nearest_dp() {
    assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 9, 10, 24].map(gap_compact), [0, 1, 1, 1, 2, 2, 2, 3, 4, 4, 10]);
}
