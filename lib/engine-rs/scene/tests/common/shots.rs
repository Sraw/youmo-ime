//! Kotlin `Shots` (SnapshotTest.kt): the snapshot shots, their environments as Forms.kt and Fixtures.kt make them.
use super::{forms, qwerty_readings, test_data};
use std::rc::Rc;
use youmo_scene::engine::env::{Env, Shift};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::keys::scroll_defaults;
use youmo_scene::kt::OMap;
use youmo_scene::scene::KeyState;
use youmo_scene::theme::Theme;

/// A shot: its name, board, environment and theme.
pub type Shot = (&'static str, &'static str, Env, Rc<Theme>);

pub fn theme(file: &str) -> Rc<Theme> {
    Rc::new(youmo_scene::theme::reader::theme_plain(&test_data(file)).or_null().expect("reads"))
}

pub fn styled(styles: &[&str], fonts: &str) -> Rc<Theme> {
    let t = test_data("material-light.xml")
        .replace("</colors>", &format!("</colors>{fonts}"))
        .replace("</theme>", &format!("{}\n</theme>", styles.join("\n")));
    Rc::new(youmo_scene::theme::reader::theme_plain(&t).or_null().expect("reads"))
}

pub fn block() -> Env {
    forms::all().remove(0).1
}

fn on(board: &str, f: impl Fn(&mut Env)) -> Env {
    let mut e = forms::env(board, &block());
    f(&mut e);
    e
}

/// Kotlin `Shots.states`.
pub fn states() -> Vec<Shot> {
    let light = theme("material-light.xml");
    let dark = theme("material-dark.xml");
    let flat = forms::all().into_iter().find(|f| f.0 == "flat").expect("flat").1;
    let scroll: OMap<String, Vec<scroll_defaults::ScrollItem>> =
        scroll_defaults::IDS.iter().map(|id| (id.to_string(), scroll_defaults::of(id).unwrap_or_default())).collect();
    let alts: Vec<String> = qwerty_readings().into_iter().map(|(k, _)| k[5..].to_string()).collect();
    let locked = |e: &mut Env| e.states = vec![("lock".into(), [KeyState::Locked].into_iter().collect())];
    let mut dark_flat = forms::env("qwerty", &flat);
    dark_flat.dark = true;
    vec![
        ("qwerty-dark", "qwerty", on("qwerty", |e| e.dark = true), dark.clone()),
        ("qwerty-dark-flat", "qwerty", dark_flat, dark.clone()),
        (
            "qwerty-table-looking-up",
            "qwerty",
            on("qwerty", |e| {
                e.input.ime = Some("table".into());
                e.input.table = Some("erbi".into());
                e.input.composing = true;
                e.input.looking_up = true;
                e.input.table_look_up = true;
            }),
            light.clone(),
        ),
        (
            "qwerty-table-roots",
            "qwerty",
            on("qwerty", |e| {
                e.input.ime = Some("table".into());
                e.input.table = Some("wbx".into());
                e.input.roots = true;
                e.texts.alts = Some(alts.iter().map(|k| (format!("full/{k}"), k.clone())).collect());
                let mut other: OMap<String, String> = alts.iter().map(|k| (format!("root:{k}"), k.clone())).collect();
                for (k, v) in
                    [("root:g", "王一\n五戋"), ("root:f", "土士二干\n十寸雨"), ("root:q", "金"), ("root:y", "言文方")]
                {
                    youmo_scene::kt::oput(&mut other, k.into(), v.into());
                }
                e.texts.other = other;
                for k in &alts {
                    youmo_scene::kt::oput(
                        &mut e.marks.shortcuts,
                        format!("full/{k}:up"),
                        MarkContent::Symbol(k.clone()),
                    );
                }
            }),
            light.clone(),
        ),
        (
            "qwerty-table-wubi-shifted",
            "qwerty",
            on("qwerty", |e| {
                e.input.ime = Some("table".into());
                e.input.table = Some("wbx".into());
                e.input.composing = true;
                e.input.roots = true;
                e.shift = Shift::Once;
            }),
            light.clone(),
        ),
        (
            "qwerty-shuangpin-semicolon",
            "qwerty",
            on("qwerty", |e| {
                e.input.ime = Some("shuangpin".into());
                e.input.scheme_types = vec!["semicolon".into()];
            }),
            light.clone(),
        ),
        ("qwerty-caps-lock", "qwerty", on("qwerty", |e| e.shift = Shift::Lock), light.clone()),
        (
            "nine-english-shifted",
            "nine",
            on("nine", |e| {
                e.input.ime = Some("english".into());
                e.shift = Shift::Once;
                e.texts.punctuation = Vec::new();
            }),
            light.clone(),
        ),
        ("nine-composing", "nine", on("nine", |e| e.input.composing = true), light.clone()),
        (
            "k18-shuangpin-semicolon",
            "k18",
            on("k18", |e| {
                e.input.ime = Some("shuangpin".into());
                e.input.scheme_types = vec!["semicolon".into()];
            }),
            light.clone(),
        ),
        ("k14-url", "k14", on("k14", |e| e.input.field = Some("url".into())), light.clone()),
        ("zhuyin-nine-composing", "zhuyin-nine", on("zhuyin-nine", |e| e.input.composing = true), light.clone()),
        ("symbols-locked", "symbols", on("symbols", locked), light.clone()),
        ("number-locked", "number", on("number", locked), light.clone()),
        (
            "expanded-side-backspace-top",
            "expanded-side",
            on("expanded-side", |e| e.input.under_backspace_on_top = true),
            light.clone(),
        ),
        (
            "expanded-bottom-tones",
            "expanded-bottom",
            on("expanded-bottom", |e| {
                e.input.composing = true;
                e.input.filter_kinds = true;
                e.input.filter_strokes = true;
                e.input.filter_tones = true;
            }),
            light.clone(),
        ),
        (
            "expanded-bottom-strokes-singles",
            "expanded-bottom",
            on("expanded-bottom", |e| {
                e.input.composing = true;
                e.input.filter_kinds = true;
                e.input.filter_strokes = true;
                e.input.filter_singles = true;
            }),
            light.clone(),
        ),
        (
            "expanded-bottom-table",
            "expanded-bottom",
            on("expanded-bottom", |e| {
                e.input.composing = true;
                e.input.filter_strokes = true;
            }),
            light.clone(),
        ),
        (
            "expanded-bottom-stroke",
            "expanded-bottom",
            on("expanded-bottom", |e| {
                e.input.composing = true;
                e.input.filter_singles = true;
            }),
            light.clone(),
        ),
        ("expanded-bottom-predicting", "expanded-bottom", on("expanded-bottom", |_| {}), light.clone()),
        (
            "number-items-full",
            "number",
            on("number", |e| {
                e.input.pad = Some("full".into());
                e.scroll_items = Some(scroll.clone());
            }),
            light.clone(),
        ),
        ("nine-items", "nine", on("nine", |e| e.scroll_items = Some(scroll.clone())), light.clone()),
    ]
}

/// Kotlin `Shots.looks`.
pub fn looks() -> Vec<Shot> {
    let b = forms::env("qwerty", &block());
    let with = |f: &dyn Fn(&mut Env)| {
        let mut e = b.clone();
        f(&mut e);
        e
    };
    vec![
        ("qwerty-align-top-left", "qwerty", b.clone(), styled(&[r#"<style select="key" align="top-left"/>"#], "")),
        ("qwerty-align-top-center", "qwerty", b.clone(), styled(&[r#"<style select="key" align="top-center"/>"#], "")),
        (
            "nine-align-top-left-round",
            "nine",
            forms::env("nine", &block()),
            styled(&[r#"<style select="key" align="top-left" radius="50%"/>"#], ""),
        ),
        (
            "qwerty-letter-spacing",
            "qwerty",
            b.clone(),
            styled(&[r#"<style select="key" letter-spacing="0.2em"/>"#], ""),
        ),
        (
            "qwerty-stroke-shadow",
            "qwerty",
            b.clone(),
            styled(
                &[
                    r#"<style select="key" stroke="1dp #000000" text-shadow="0 1dp 2dp #80000000"/>"#,
                    r#"<style select="key mark" stroke="0 #000000"/>"#,
                ],
                "",
            ),
        ),
        (
            "qwerty-fonts",
            "qwerty",
            with(&|e| e.texts.ime_name = "拼音 Pinyin".into()),
            styled(
                &[r#"<style select="key" font-han="kai" font-latin="mono"/>"#],
                "\n<font name=\"kai\" src=\"kai.ttf\"/>\n<font name=\"mono\" src=\"mono.ttf\"/>",
            ),
        ),
        (
            "qwerty-space-content",
            "qwerty",
            b.clone(),
            styled(&[r#"<style select="*/space" space-content="text(空格)"/>"#], ""),
        ),
        (
            "qwerty-return-icon",
            "qwerty",
            with(&|e| e.texts.return_icon = "send".into()),
            styled(&[r#"<style select="*/enter" return-icon-send="text(发送)"/>"#], ""),
        ),
        (
            "qwerty-hint-mark-hidden",
            "qwerty",
            b.clone(),
            styled(&[r#"<style select="key hint" hidden="true"/>"#, r#"<style select="key mark" hidden="true"/>"#], ""),
        ),
        (
            "qwerty-return-long",
            "qwerty",
            with(&|e| e.texts.return_icon = "send".into()),
            styled(&[r#"<style select="*/enter" return-icon-send="text(发送这条消息)"/>"#], ""),
        ),
        (
            "qwerty-sticker",
            "qwerty",
            b.clone(),
            styled(
                &[
                    r#"<style select="qwerty/q" sticker="st-q.png"/>"#,
                    r#"<style select="qwerty/q:pressed" sticker="st-q-p.webp"/>"#,
                    r#"<style select="qwerty/q label" hidden="true"/>"#,
                    r#"<style select="*/space" sticker="st-space.png"/>"#,
                ],
                "",
            ),
        ),
    ]
}

/// Kotlin `Shots.shapes`.
pub fn shapes() -> Vec<Shot> {
    let b = forms::env("qwerty", &block());
    let path = "path(M0 .15 Q0 0 .15 0 C.4 .05 .6 .05 .85 0 Q1 0 1 .15 V.85 Q1 1 .85 1 H.15 Q0 1 0 .85 Z)";
    vec![
        (
            "qwerty-path",
            "qwerty",
            b.clone(),
            styled(&[&format!(r#"<style select="key" shape="{path}" border="1dp #40000000"/>"#)], ""),
        ),
        (
            "qwerty-inner-shadow",
            "qwerty",
            b.clone(),
            styled(&[r#"<style select="key" inner-shadow="0 1dp 3dp #60000000"/>"#], ""),
        ),
        ("qwerty-depth", "qwerty", b.clone(), styled(&[r#"<style select="key" depth="3dp"/>"#], "")),
        (
            "qwerty-cap",
            "qwerty",
            b.clone(),
            styled(
                &[&format!(
                    r##"<style select="key" shape="{path}" depth="2dp" depth-color="#ff9e9e9e" inner-shadow="0 -1dp 2dp #50ffffff"/>"##
                )],
                "",
            ),
        ),
    ]
}

/// Kotlin `Forms.boards`.
pub const BOARDS: [&str; 13] = [
    "qwerty",
    "nine",
    "k14",
    "k18",
    "zhuyin",
    "zhuyin-nine",
    "number",
    "symbols",
    "emoji",
    "emoticon",
    "emoji-search",
    "expanded-side",
    "number-row",
];

/// Kotlin `Shots.drawn`: every board in every form, then the states', the looks' and the shapes' shots.
pub fn drawn() -> Vec<(String, &'static str, Env, Rc<Theme>)> {
    let light = theme("material-light.xml");
    let mut out = Vec::new();
    for board in BOARDS {
        for (form, env) in forms::all() {
            out.push((format!("{board}-{form}"), board, forms::env(board, &env), light.clone()));
        }
    }
    for (n, b, e, t) in states().into_iter().chain(looks()).chain(shapes()) {
        out.push((n.to_string(), b, e, t));
    }
    out
}
