//! The scene layer: SceneDump's scripts, each line `> shot <a shot of facade/shots.json, as JSON>` echoed and followed
//! by its scene's SceneText. Text is measured by [FixedMeasurer], so no platform's fonts enter the answer.

use std::fmt::Write;
use std::path::Path;
use std::rc::Rc;

use youmo_scene::engine::measure::{FixedMeasurer, Material};
use youmo_scene::engine::scene_builder::SceneBuilder;
use youmo_scene::json::{JsonValue, env_json, parse};
use youmo_scene::kt::OMap;
use youmo_scene::layout::model::Fragment;
use youmo_scene::layout::reader;
use youmo_scene::parsed::{Parsed, Problem};

use crate::read_text;

pub(crate) const SRC: &str = "lib/keyboard-scene/src";
pub(crate) const SHOTS: &str = "commonTest/data/facade/shots.json";

/// Kotlin `testData`: the test data, else a built-in layout or theme of that name.
fn data(root: &Path, name: &str) -> String {
    for dir in ["commonTest/data", "commonMain/layouts", "commonMain/themes"] {
        if let Ok(t) = std::fs::read_to_string(root.join(SRC).join(dir).join(name)) {
            return t;
        }
    }
    panic!("no {name} under {SRC}")
}

fn field<'v>(o: &'v [(String, JsonValue)], k: &str) -> Option<&'v JsonValue> {
    o.iter().find(|(n, _)| n == k).map(|(_, v)| v)
}

fn str_of(v: Option<&JsonValue>) -> Option<&str> {
    match v {
        Some(JsonValue::Str(s, _)) => Some(s),
        _ => None,
    }
}

fn problems(out: &mut String, p: &[Problem]) {
    for p in p {
        let _ = writeln!(out, "! {} {}", p.line, p.message.replace('\n', "\\n"));
    }
}

/// One shot's SceneText, or the problems that refused it.
fn shot(root: &Path, json: &str, out: &mut String) {
    let Parsed::Ok { value: JsonValue::Object(s, _), .. } = parse(json) else {
        out.push_str("! 0 not a shot\n");
        return;
    };
    let (Some(board), Some(JsonValue::Object(t, _)), Some(env)) =
        (str_of(field(&s, "board")), field(&s, "theme"), field(&s, "env"))
    else {
        out.push_str("! 0 a shot needs a board, a theme and an env\n");
        return;
    };
    let styles: Vec<&str> = match field(t, "styles") {
        Some(JsonValue::Array(a, _)) => a.iter().filter_map(|x| str_of(Some(x))).collect(),
        _ => Vec::new(),
    };
    let fonts = str_of(field(t, "fonts")).unwrap_or("");
    let source = data(root, str_of(field(t, "file")).unwrap_or("material-light.xml"))
        .replace("</colors>", &format!("</colors>{fonts}"))
        .replace("</theme>", &format!("{}\n</theme>", styles.join("\n")));
    let theme = match youmo_scene::theme::reader::theme_plain(&source) {
        Parsed::Ok { value, .. } => Rc::new(value),
        Parsed::Failed(p) => return problems(out, &p),
    };
    let env = match env_json::read_value(env) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => return problems(out, &p),
    };
    let layout = match reader::layout(&data(root, &format!("{board}.xml"))) {
        Parsed::Ok { value, .. } => value,
        Parsed::Failed(p) => return problems(out, &p),
    };
    let fragments: OMap<String, Fragment> = match reader::fragment(&data(root, "grouped-bottom.xml")) {
        Parsed::Ok { value, .. } => vec![("grouped-bottom".into(), value)],
        Parsed::Failed(p) => return problems(out, &p),
    };
    match SceneBuilder::new(theme, &env, &FixedMeasurer, &Material, None).build(&layout, &fragments) {
        Parsed::Ok { value, .. } => out.push_str(&youmo_scene::scene_text::of(&value)),
        Parsed::Failed(p) => problems(out, &p),
    }
}

pub(crate) fn run(root: &Path, script: &str) -> String {
    let mut out = String::new();
    for l in script.lines() {
        out.push_str(l);
        out.push('\n');
        match l.strip_prefix("> shot ") {
            Some(json) => shot(root, json, &mut out),
            None if l.is_empty() || l.starts_with('#') => {}
            None => out.push_str("! 0 not a SceneDump line\n"),
        }
    }
    out
}

/// facade/shots.json's shots, each a case: its name, its one-line script, its snapshot as expected.
pub(crate) fn cases(root: &Path) -> Vec<(String, String, String)> {
    let text = read_text(&root.join(SRC).join(SHOTS));
    let Parsed::Ok { value: JsonValue::Object(top, _), .. } = parse(&text) else { panic!("{SHOTS} reads") };
    let Some(JsonValue::Array(shots, _)) = field(&top, "shots") else { panic!("{SHOTS}: shots") };
    shots
        .iter()
        .map(|shot| {
            let JsonValue::Object(s, _) = shot else { panic!("{SHOTS}: a shot") };
            let name = str_of(field(s, "name")).expect("a shot's name").to_string();
            let mut script = String::from("> shot ");
            json(shot, &mut script);
            let expected = format!("{script}\n{}", data(root, &format!("snapshots/{name}.txt")));
            (name, script, expected)
        })
        .collect()
}

/// [v] as one line of JSON.
fn json(v: &JsonValue, out: &mut String) {
    match v {
        JsonValue::Object(members, _) => {
            out.push('{');
            for (i, (k, v)) in members.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                string(k, out);
                out.push_str(": ");
                json(v, out);
            }
            out.push('}');
        }
        JsonValue::Array(items, _) => {
            out.push('[');
            for (i, v) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                json(v, out);
            }
            out.push(']');
        }
        JsonValue::Str(s, _) => string(s, out),
        JsonValue::Number(n, _) => out.push_str(n),
        JsonValue::Bool(b, _) => out.push_str(if *b { "true" } else { "false" }),
        JsonValue::Null(_) => out.push_str("null"),
    }
}

fn string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}
