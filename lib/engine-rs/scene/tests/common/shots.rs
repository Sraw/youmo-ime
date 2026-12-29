//! The snapshot shots, their environments as Forms.kt and Fixtures.kt make them.
use super::{forms, qwerty_readings, test_data};
use std::rc::Rc;
use youmo_scene::engine::env::{Env, Shift};
use youmo_scene::engine::mark_content::MarkContent;
use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::keys::scroll_defaults;
use youmo_scene::kt::OMap;
use youmo_scene::scene::{KeyState, Scene};
use youmo_scene::theme::Theme;

/// A theme as facade/shots.json names it: a file of the test data, styles and fonts added.
#[derive(Clone)]
pub struct Source {
    pub file: &'static str,
    pub styles: Vec<String>,
    pub fonts: &'static str,
}

impl Source {
    pub fn read(&self) -> Rc<Theme> {
        let mut t = test_data(self.file).replace("</colors>", &format!("</colors>{}", self.fonts));
        if !self.styles.is_empty() {
            t = t.replace("</theme>", &format!("{}\n</theme>", self.styles.join("\n")));
        }
        Rc::new(youmo_scene::theme::reader::theme_plain(&t).or_null().expect("reads"))
    }
}

/// A shot: its name, board, environment and theme.
pub type Shot = (&'static str, &'static str, Env, Source);

pub fn theme(file: &'static str) -> Source {
    Source { file, styles: Vec::new(), fonts: "" }
}

pub fn styled(styles: &[&str], fonts: &'static str) -> Source {
    Source { styles: styles.iter().map(|s| s.to_string()).collect(), fonts, ..theme("material-light.xml") }
}

pub fn block() -> Env {
    forms::all().remove(0).1
}

fn on(board: &str, f: impl Fn(&mut Env)) -> Env {
    let mut e = forms::env(board, &block());
    f(&mut e);
    e
}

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
            "expanded-bottom-stroke",
            "expanded-bottom",
            on("expanded-bottom", |e| {
                e.input.composing = true;
                e.input.filter_strokes = true;
                e.input.filter_tones = true;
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

/// Every board in every form, then the states', the looks' and the shapes' shots.
pub fn drawn() -> Vec<(String, &'static str, Env, Source)> {
    let forms = BOARDS.into_iter().flat_map(|board| {
        let shot = move |(form, env): (&str, Env)| {
            (format!("{board}-{form}"), board, forms::env(board, &env), theme("material-light.xml"))
        };
        forms::all().into_iter().map(shot)
    });
    let more = states().into_iter().chain(looks()).chain(shapes());
    forms.chain(more.map(|(n, b, e, t)| (n.to_string(), b, e, t))).collect()
}

/// The shots with a snapshot: of every board but the first, three forms.
pub fn all() -> Vec<(String, &'static str, Env, Source)> {
    let mut of_forms = BOARDS.len() * forms::all().len();
    let held = |(name, board, ..): &(String, &str, Env, Source)| {
        let form = of_forms > 0;
        of_forms = of_forms.saturating_sub(1);
        !form || *board == "qwerty" || ["block", "split", "landscape"].iter().any(|f| *name == format!("{board}-{f}"))
    };
    let mut all = drawn();
    all.retain(held);
    all
}

/// The popups' shots: name, ask, environment and theme.
pub fn popups() -> Vec<(String, &'static str, Env, Source)> {
    let mut out = Vec::new();
    for form in ["block", "flat", "floating"] {
        for ask in ["preview-symbol", "preview-words", "keys", "menu-icons", "menu-words"] {
            out.push((format!("popup-{ask}-{form}"), ask, forms::form(form), theme("material-light.xml")));
        }
    }
    for (name, style) in [
        ("preview-bubble", r#"<style select="preview" shape="bubble"/>"#),
        ("preview-bubble-large-up", r#"<style select="preview" shape="bubble" size="130%" offset="-6dp"/>"#),
        (
            "preview-path",
            r#"<style select="preview" shape="path(M0 0 H1 V.6 L.6 .6 L.5 .75 L.4 .6 L0 .6 Z)" inner-shadow="0 2dp 2dp #30000000"/>"#,
        ),
        ("keys-selected-border", r##"<style select="popup:selected" radius="8dp" border="1dp #ff1565c0"/>"##),
    ] {
        let ask = if name.starts_with("keys") { "keys" } else { "preview-symbol" };
        out.push((format!("popup-{name}-block"), ask, block(), styled(&[style], "")));
    }
    out
}

pub fn builder<'a>(env: &'a Env, theme: &Rc<Theme>) -> SceneBuilder<'a> {
    SceneBuilder::new(theme.clone(), env, &FixedMeasurer, &Material, None)
}

/// The popup [popups] asks for by [name].
pub fn popup(name: &str, env: &Env, theme: &Rc<Theme>) -> Scene {
    use youmo_scene::engine::popups::{self, MenuCell};
    let b = builder(env, theme);
    let p = b.popups();
    let d = env.density;
    let letters: Vec<String> = ["a", "b", "c", "d", "e", "f", "g"].iter().map(|s| s.to_string()).collect();
    let edit: Vec<MenuCell> = ["select-all", "cut", "copy", "paste", "undo"]
        .iter()
        .map(|s| MenuCell { label: s.to_string(), icon: Some(s.to_string()) })
        .collect();
    let reading: Vec<MenuCell> =
        ["关", "拼音", "注音符号"].iter().map(|s| MenuCell { label: s.to_string(), icon: None }).collect();
    match name {
        "preview-symbol" => p.preview("g", 36.0 * d, None),
        "preview-words" => p.preview("快速输入", 36.0 * d, Some(p.words_size().0)),
        "keys" => {
            let keys = p.popup_keys(
                &letters,
                4,
                Some(env.width),
                popups::px(popups::KEY_MIN_WIDTH_DP, d),
                popups::px(popups::KEY_HEIGHT_DP, d),
            );
            p.popup(&letters, &[vec![2, 0, 1, 3], vec![6, 4, 5, -1]], keys, 0)
        }
        "menu-icons" => p.menu(&edit, &[0, 1, 2, 3, 4], 2, &[4]),
        "menu-words" => p.menu(&reading, &[1, 0, 2], 0, &[]),
        _ => panic!("no ask {name}"),
    }
}
