//! Kotlin MotionTest: `transition`, `press-scale`, `press-sink`, `effect`, `appear` read, cascaded and put in the
//! scene as a key's Motion or a popup's.
mod common;
use common::*;
use std::rc::Rc;
use youmo_scene::engine::env::{Env, Shift};
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::popups::PopupMotion;
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::kt::oget;
use youmo_scene::scene::{KeyEffect, KeyNode, Motion, Scene};
use youmo_scene::scene_text;
use youmo_scene::theme::Theme;
use youmo_scene::theme::reader::theme_plain;
use youmo_scene::theme::values::{self, Appear, Effect, Transition, Value};
use youmo_scene::theme::writer;

fn tr(ms: i32, easing: &str) -> Transition {
    Transition { ms, easing: easing.into() }
}

fn read(p: &str, raw: &str) -> Option<Value> {
    values::read(p, raw)
}

fn rewritten(t: &Theme) -> Theme {
    ok(theme_plain(&writer::write(t).unwrap()))
}

/// Kotlin `assertSameTheme`.
fn assert_same_theme(e: &Theme, a: &Theme) {
    assert_eq!(
        (&e.name, e.dark, &e.version, e.variants, &e.colors, &e.base_colors, &e.dark_colors),
        (&a.name, a.dark, &a.version, a.variants, &a.colors, &a.base_colors, &a.dark_colors)
    );
    assert_eq!((&e.fonts, &e.icons, &e.meta, &e.sound_files), (&a.fonts, &a.icons, &a.meta, &a.sound_files));
    let pic = |t: &Theme| t.picture.as_ref().map(|p| (p.src.clone(), p.brightness, p.blur_dp, p.cuts.clone()));
    assert_eq!(pic(e), pic(a));
    let styles = |t: &Theme| {
        t.styles
            .iter()
            .filter(|s| !s.values.is_empty())
            .map(|s| (s.selectors.clone(), s.values.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(styles(e), styles(a));
}

fn light_scene(env: &Env, t: &Rc<Theme>) -> Scene {
    scene(env, t)
}

fn key(s: &Scene, f: impl Fn(&KeyNode) -> bool) -> &KeyNode {
    s.keys.iter().find(|k| f(k)).unwrap()
}

#[test]
fn values_read_in_range_and_refused_out() {
    assert_eq!(Some(Value::OfTransition(tr(150, "ease-out"))), read("transition", "150ms ease-out"));
    assert_eq!(Some(Value::OfTransition(tr(0, "linear"))), read("transition", "0ms linear"));
    assert_eq!(Some(Value::OfTransition(tr(600, "ease-in-out"))), read("transition", "600ms ease-in-out"));
    for bad in ["601ms ease", "150ms bounce", "150 ease", "fast", "150ms", "-1ms ease"] {
        assert_eq!(None, read("transition", bad), "{bad}");
    }
    assert_eq!(Some(Value::Number(95.0)), read("press-scale", "95%"));
    assert_eq!(Some(Value::Number(85.0)), read("press-scale", "85%"));
    assert_eq!(Some(Value::Number(110.0)), read("press-scale", "110%"));
    for bad in ["84%", "111%", "0.95", "95"] {
        assert_eq!(None, read("press-scale", bad), "{bad}");
    }
    assert_eq!(Some(Value::Number(2.0)), read("press-sink", "2dp"));
    assert_eq!(Some(Value::Number(0.0)), read("press-sink", "0"));
    for bad in ["5dp", "-1dp", "2px"] {
        assert_eq!(None, read("press-sink", bad), "{bad}");
    }
    assert!(!problems(&with_style(&["<style select=\"key:pressed\" press-scale=\"80%\"/>"])).is_empty());
    assert!(!problems(&with_style(&["<style select=\"key\" transition=\"700ms ease\"/>"])).is_empty());
}

#[test]
fn written_and_read_back() {
    let t = theme(&[
        "<style select=\"key\" transition=\"150ms ease-out\"/>",
        "<style select=\"key:pressed\" transition=\"60ms ease\" press-scale=\"95%\" press-sink=\"2.5dp\"/>",
    ]);
    assert_same_theme(&t, &rewritten(&t));
}

#[test]
fn a_theme_without_motion_moves_no_key() {
    let s = light_scene(&portrait(), &material_light());
    assert!(s.keys.iter().all(|k| k.motion.is_none()));
    assert!(!scene_text::of(&s).contains("motion"));
}

fn motion(transition: Option<Transition>, press: Option<Transition>, scale: f64, sink: f64) -> Motion {
    Motion { transition, press, press_scale: scale, press_sink: sink, effect: None }
}

#[test]
fn a_keys_motion_is_its_looks() {
    let t = theme(&[
        "<style select=\"key\" transition=\"150ms ease-out\"/>",
        "<style select=\"key:pressed\" transition=\"120ms ease\" press-scale=\"95%\" press-sink=\"2dp\"/>",
        "<style select=\"key.function\" transition=\"0ms linear\"/>",
        "<style select=\"key:shifted\" transition=\"200ms linear\"/>",
    ]);
    let s = light_scene(&portrait(), &t);
    // the press no longer than 80 ms; the sink in px
    let q = key(&s, |k| k.id == "q");
    assert_eq!(Some(motion(Some(tr(150, "ease-out")), Some(tr(80, "ease")), 0.95, 2.0 * DENSITY)), q.motion);
    // 0 ms: no transition, pressed too (key.function's after key:pressed, as specific); scaled at once
    let bs = key(&s, |k| k.role.as_deref() == Some("backspace"));
    assert_eq!(Some(motion(None, None, 0.95, 2.0 * DENSITY)), bs.motion);
    // Shift on: its own state's transition
    let shifted_scene = light_scene(&Env { shift: Shift::Once, ..portrait() }, &t);
    let shifted = key(&shifted_scene, |k| k.role.as_deref() == Some("shift"));
    assert_eq!(Some(tr(200, "linear")), shifted.motion.as_ref().and_then(|m| m.transition.clone()));
    assert!(scene_text::of(&s).contains("  motion transition=150ms,ease-out press=80ms,ease scale=0.95 sink=5.25"));
}

#[test]
fn a_scale_with_no_transition_is_at_once() {
    let s = light_scene(&portrait(), &theme(&["<style select=\"key:pressed\" press-scale=\"90%\"/>"]));
    assert_eq!(Some(motion(None, None, 0.9, 0.0)), key(&s, |k| k.id == "q").motion);
    // a pressed transition and nothing to move: none
    let s = light_scene(&portrait(), &theme(&["<style select=\"key:pressed\" transition=\"60ms ease\"/>"]));
    assert_eq!(None, key(&s, |k| k.id == "q").motion);
}

// `effect=`'s two forms and none, in range, read; out of range or of another form, refused
#[test]
fn effects_read_in_range_and_refused_out() {
    let ripple =
        |f: &str, r: f64, ms: i32| Some(Value::OfEffect(Some(Effect::Ripple { file: f.into(), radius: r, ms })));
    let particles = |f: &str, count: i32, spread: f64, ms: i32| {
        Some(Value::OfEffect(Some(Effect::Particles { file: f.into(), count, spread, ms })))
    };
    assert_eq!(ripple("ring.png", 80.0, 300), read("effect", "ripple-image(ring.png, 80%, 300ms)"));
    assert_eq!(ripple("ring.webp", 10.0, 1), read("effect", "ripple-image(ring.webp,10%,1ms)"));
    assert_eq!(particles("star.png", 12, 24.0, 600), read("effect", "particles(star.png, 12, 24dp, 600ms)"));
    assert_eq!(particles("star.png", 1, 0.0, 50), read("effect", "particles(star.png, 1, 0, 50ms)"));
    assert_eq!(Some(Value::OfEffect(None)), read("effect", "none"));
    for b in [
        "ripple-image(ring.png, 9%, 300ms)",
        "ripple-image(ring.png, 201%, 300ms)",
        "ripple-image(ring.png, 80%, 0ms)",
        "ripple-image(ring.png, 80%, 601ms)",
        "ripple-image(ring.png, 80%)",
        "ripple-image(a/b.png, 80%, 300ms)",
        "particles(star.png, 13, 24dp, 600ms)",
        "particles(star.png, 0, 24dp, 600ms)",
        "particles(star.png, 12, 65dp, 600ms)",
        "particles(star.png, 12, -1dp, 600ms)",
        "particles(star.png, 12, 24dp, 601ms)",
        "sparkles(star.png)",
    ] {
        assert_eq!(None, read("effect", b), "{b}");
    }
}

#[test]
fn effects_written_and_read_back() {
    let t = theme(&[
        "<style select=\"key:pressed\" effect=\"ripple-image(ring.png, 72.5%, 300ms)\"/>",
        "<style select=\"key.function:pressed\" effect=\"particles(star.png, 12, 24.5dp, 600ms)\"/>",
        "<style select=\"key.space:pressed\" effect=\"none\"/>",
    ]);
    assert_same_theme(&t, &rewritten(&t));
}

#[test]
fn a_keys_effect_is_its_pressed_looks_in_px() {
    let t = theme(&[
        "<style select=\"key:pressed\" effect=\"ripple-image(ring.png, 100%, 300ms)\"/>",
        "<style select=\"key.function:pressed\" effect=\"particles(star.png, 12, 24dp, 600ms)\"/>",
        "<style select=\"key.space:pressed\" effect=\"none\"/>",
    ]);
    let s = light_scene(&portrait(), &t);
    let q = key(&s, |k| k.id == "q");
    let face = q.shape.bounds();
    // 100%: the face's half diagonal; nothing else moves
    let ripple =
        KeyEffect::Ripple { file: "ring.png".into(), radius: face.width().hypot(face.height()) / 2.0, ms: 300 };
    assert_eq!(Some(Motion { effect: Some(ripple), ..motion(None, None, 1.0, 0.0) }), q.motion);
    assert_eq!(
        Some(KeyEffect::Particles { file: "star.png".into(), count: 12, spread: 24.0 * DENSITY, ms: 600 }),
        key(&s, |k| k.role.as_deref() == Some("backspace")).motion.as_ref().and_then(|m| m.effect.clone())
    );
    // none takes it away: no motion at all
    assert_eq!(None, key(&s, |k| k.role.as_deref() == Some("space")).motion);
    let text = scene_text::of(&s);
    assert!(text.contains("  effect ripple \"ring.png\" radius="), "{text}");
    assert!(text.contains("  effect particles \"star.png\" 12 spread=63 600ms"));
}

// a fixed seed's flight, the same as kotlin.random's on the JVM and in JS
const PINNED: [i64; 4] = [44354, 13760, 45286, 33561];

#[test]
fn particles_fly_the_same_way_for_the_same_seed() {
    let p = KeyEffect::Particles { file: "star.png".into(), count: 12, spread: 60.0, ms: 600 };
    let a = p.ends(7);
    assert_eq!(a, p.ends(7));
    assert_ne!(a, p.ends(8));
    assert_eq!(24, a.len());
    for i in 0..12 {
        let d = a[2 * i].hypot(a[2 * i + 1]);
        assert!((30.0..=60.0 + 1e-9).contains(&d), "{i}: {d}");
    }
    assert_eq!(PINNED.to_vec(), a.iter().take(4).map(|x| (x * 1000.0).round() as i64).collect::<Vec<_>>());
}

fn styled_warnings(style: &[&str]) -> Vec<String> {
    warnings(&with_style(style))
}

#[test]
fn effect_where_it_does_nothing_warned() {
    assert!(
        styled_warnings(&["<style select=\"key:pressed\" effect=\"particles(star.png, 3, 8dp, 300ms)\"/>"]).is_empty()
    );
    assert_eq!(
        vec!["effect= on popup does nothing: only a key moves"],
        styled_warnings(&["<style select=\"popup\" effect=\"particles(star.png, 3, 8dp, 300ms)\"/>"])
    );
    assert_eq!(
        vec!["effect= on a key's label does nothing: the key moves as a whole"],
        styled_warnings(&["<style select=\"key label\" effect=\"none\"/>"])
    );
}

#[test]
fn motion_where_it_does_nothing_warned() {
    assert!(
        styled_warnings(&[
            "<style select=\"key\" transition=\"150ms ease\"/>",
            "<style select=\"key:pressed\" press-scale=\"95%\" press-sink=\"1dp\"/>"
        ])
        .is_empty()
    );
    // a popup's and a bubble's going, their and a menu's coming up
    assert!(
        styled_warnings(&[
            "<style select=\"popup\" transition=\"150ms ease\" appear=\"scale 150ms\"/>",
            "<style select=\"preview\" transition=\"100ms linear\" appear=\"rise 80ms\"/>",
            "<style select=\"menu\" appear=\"fade 100ms\"/>"
        ])
        .is_empty()
    );
    let one = |w: &str, style: &str| assert_eq!(vec![w.to_string()], styled_warnings(&[style]), "{style}");
    one("transition= on menu does nothing: a menu goes at once", "<style select=\"menu\" transition=\"150ms ease\"/>");
    one(
        "appear= on popup in a state or a part does nothing: a popup moves as a whole",
        "<style select=\"popup:selected\" appear=\"scale 150ms\"/>",
    );
    one("press-scale= on popup does nothing: only a key moves", "<style select=\"popup\" press-scale=\"95%\"/>");
    one(
        "appear= on key does nothing: only a popup, a preview or a menu comes up",
        "<style select=\"key\" appear=\"fade 100ms\"/>",
    );
    one(
        "transition= on a key's label does nothing: the key moves as a whole",
        "<style select=\"key label\" transition=\"150ms ease\"/>",
    );
    // read on a key in any state: `key` selects a pressed key too
    assert!(styled_warnings(&["<style select=\"key\" press-sink=\"1dp\"/>"]).is_empty());
}

fn appear(kind: &str, ms: i32) -> Appear {
    Appear { kind: kind.into(), ms }
}

#[test]
fn appear_read_in_range_and_refused_out() {
    assert_eq!(Some(Value::OfAppear(appear("scale", 150))), read("appear", "scale 150ms"));
    assert_eq!(Some(Value::OfAppear(appear("rise", 250))), read("appear", "rise 250ms"));
    assert_eq!(Some(Value::OfAppear(appear("fade", 0))), read("appear", "fade 0ms"));
    for bad in ["fade 251ms", "slide 100ms", "fade", "100ms", "fade 100"] {
        assert_eq!(None, read("appear", bad), "{bad}");
    }
    assert!(!problems(&with_style(&["<style select=\"popup\" appear=\"fade 300ms\"/>"])).is_empty());
    // written back as read
    let text =
        writer::write(&theme(&["<style select=\"popup\" appear=\"scale 150ms\" transition=\"120ms ease-in\"/>"]))
            .unwrap();
    assert!(text.contains("transition=\"120ms ease-in\" appear=\"scale 150ms\""), "{text}");
    let back = ok(theme_plain(&text));
    assert_eq!(Some(&Value::OfAppear(appear("scale", 150))), oget(&back.styles.last().unwrap().values, "appear"));
}

#[test]
fn a_popups_motion_from_its_look() {
    let motion = |widget: &str, style: &[&str]| {
        let env = portrait();
        ok(SceneBuilder::new(theme(style), &env, &FixedMeasurer, &Material, None).popup_motion(widget))
    };
    // none set: as ever
    for w in ["popup", "preview", "menu"] {
        assert_eq!(None, motion(w, &[]), "{w}");
    }
    let styles = [
        "<style select=\"popup\" appear=\"scale 150ms\" transition=\"120ms ease-in\"/>",
        "<style select=\"preview\" appear=\"rise 0ms\" transition=\"90ms linear\"/>",
        "<style select=\"menu\" appear=\"fade 100ms\"/>",
    ];
    assert_eq!(
        Some(PopupMotion { appear: Some(appear("scale", 150)), going: Some(tr(120, "ease-in")) }),
        motion("popup", &styles)
    );
    // 0 ms: none
    assert_eq!(Some(PopupMotion { appear: None, going: Some(tr(90, "linear")) }), motion("preview", &styles));
    assert_eq!(Some(PopupMotion { appear: Some(appear("fade", 100)), going: None }), motion("menu", &styles));
    // a key's own transition is not its popup's
    assert_eq!(None, motion("popup", &["<style select=\"key\" transition=\"150ms ease\"/>"]));
}
