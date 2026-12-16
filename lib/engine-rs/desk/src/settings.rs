//! settings.json as a desktop has it: one object, each setting by the schema's key with a JSON value (`"PageSize": 5`),
//! a setting not in it Android's default; `input_methods` is the enabled ones in order. Kept to what a person may edit
//! by hand: a line that is wrong is left out and said, and the others hold.

use serde_json::Value as Json;
use youmo_engine::runtime::im;
use youmo_settings::schema::{self, Kind, Store, Value};

/// The enabled input methods' key: each platform keeps those its own way, so the schema has none.
pub const METHODS: &str = "input_methods";
const HABITS: &str = "learning.use_habits";
const SWITCHING: &str = "hardware_switch_shortcuts";

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The engine's own, for `Typist::set_options`.
    pub options: Vec<(String, String)>,
    pub methods: Vec<String>,
    pub use_habits: bool,
    /// A tap of Shift switches.
    pub switching: bool,
    /// What was left out, and why.
    pub wrong: Vec<String>,
}

impl Default for Settings {
    fn default() -> Settings {
        let methods = [im::PINYIN, im::ENGLISH].map(str::to_owned).to_vec();
        Settings { options: Vec::new(), methods, use_habits: true, switching: true, wrong: Vec::new() }
    }
}

impl Settings {
    /// Err: not JSON, and where it stops being that; what was read before then still holds.
    pub fn read(bytes: &[u8]) -> Result<Settings, String> {
        // Notepad may write a byte order mark
        let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
        let Json::Object(all) = serde_json::from_slice(bytes).map_err(|e| e.to_string())? else {
            return Err("not an object".into());
        };
        let defs = schema::schema();
        let mut out = Settings::default();
        for (key, json) in &all {
            if key == METHODS {
                match json.as_array().map(|a| a.iter().map(|m| m.as_str().map(str::to_owned)).collect()) {
                    Some(Some(methods)) => out.methods = methods,
                    _ => out.wrong.push(format!("{METHODS}: not a list of names")),
                }
                continue;
            }
            let Some(def) = defs.iter().find(|d| d.key == key && matches!(d.store, Store::Engine | Store::App)) else {
                out.wrong.push(format!("{key}: no such setting"));
                continue;
            };
            let Some(value) = value(json).and_then(|v| def.kind.accept(&v)) else {
                out.wrong.push(format!("{key}: {json} is not {}", takes(&def.kind)));
                continue;
            };
            match (def.store, &value, key.as_str()) {
                (Store::Engine, _, _) => out.options.push((key.clone(), text(&value))),
                (_, Value::Bool(on), HABITS) => out.use_habits = *on,
                (_, Value::Bool(on), SWITCHING) => out.switching = *on,
                // another platform's, kept for a backup to go back with
                _ => {}
            }
        }
        Ok(out)
    }

    /// Whether the level is left to this machine's timing.
    pub fn times_level(&self) -> bool {
        !self.options.iter().any(|(k, v)| k == "ModelLevel" && v != "Auto")
    }
}

fn value(json: &Json) -> Option<Value> {
    Some(match json {
        Json::Bool(b) => Value::Bool(*b),
        Json::String(s) => Value::Text(s.clone()),
        Json::Number(n) => n.as_i64().map(Value::Int).or_else(|| n.as_f64().map(Value::Float))?,
        _ => return None,
    })
}

// as the engine's options are written
fn text(v: &Value) -> String {
    match v {
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Int(n) => n.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Text(s) => s.clone(),
    }
}

fn takes(kind: &Kind) -> String {
    match kind {
        Kind::Bool => "true or false".into(),
        Kind::Int { min, max, .. } => format!("a whole number from {min} to {max}"),
        Kind::Float { min, max } => format!("a number from {min} to {max}"),
        Kind::Choice(names) => names.iter().map(|n| format!("\"{n}\"")).collect::<Vec<_>>().join(" "),
        Kind::Text(_) => "text it takes".into(),
    }
}

/// What a first settings.json is.
pub fn first() -> String {
    let methods = Settings::default().methods;
    format!("{{\n  \"{METHODS}\": {}\n}}\n", Json::from(methods))
}

// of the screen's keyboards, or of what a candidate window does not show
const NOT_HERE: [&str; 5] =
    ["ShuangpinKeysShown", "EnglishSuggest", "EnglishAutoSpace", "CandidateReading", "StrokeKeyboard"];

/// Every setting a desktop has, with what it takes and its default, for a person editing settings.json; `methods`: the
/// input methods there are.
pub fn guide(methods: &[String]) -> String {
    let mut out = format!(
        "settings.json: {{ \"key\": value, ... }}. A setting not in it is its default. Read again as you go back to typing.\n\n\
         {METHODS}: a list, the first one typed with at the start, Shift going between {english} and the Chinese one last used\n    {}\n    default [\"{}\", \"{english}\"]\n",
        methods.join(" "),
        im::PINYIN,
        english = im::ENGLISH,
    );
    let here = |key: &str| {
        !NOT_HERE.contains(&key)
            && !key.starts_with("Stroke/")
            && !key.ends_with("/KeyLabels")
            && !key.ends_with("/OfferWords")
    };
    for d in schema::schema() {
        let ours = match d.store {
            Store::Engine => here(d.key),
            _ => [HABITS, SWITCHING].contains(&d.key),
        };
        if let (true, Some(default)) = (ours, &d.default) {
            out += &format!("{}: {}, default {}\n", d.key, takes(&d.kind), schema::backup_json(default));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(s: &Settings) -> Vec<(&str, &str)> {
        s.options.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect()
    }

    #[test]
    fn settings_are_read_by_the_schemas_own_definitions() {
        let s = Settings::read(
            "\u{feff}{\"input_methods\": [\"engine-wubi\", \"keyboard-us\"], \"WubiVersion\": \"98\", \"PageSize\": 5,
              \"Fuzzy/L_N\": true, \"learning.use_habits\": false, \"hardware_switch_shortcuts\": false}"
                .as_bytes(),
        )
        .unwrap();
        assert_eq!(s.methods, ["engine-wubi", "keyboard-us"]);
        assert_eq!(options(&s), [("Fuzzy/L_N", "True"), ("PageSize", "5"), ("WubiVersion", "98")]);
        assert!(!s.use_habits && !s.switching && s.wrong.is_empty());
        assert_eq!(Settings::read(b"{}"), Ok(Settings::default()));
    }

    #[test]
    fn a_wrong_line_is_left_out_and_said_and_the_others_hold() {
        let s = Settings::read(
            br#"{"PageSize": 99, "Pagesize": 5, "WubiVersion": 86, "Prediction": false, "input_methods": "pinyin"}"#,
        )
        .unwrap();
        assert_eq!(options(&s), [("Prediction", "False")]);
        assert_eq!(s.methods, Settings::default().methods);
        assert_eq!(
            s.wrong,
            [
                "PageSize: 99 is not a whole number from 3 to 10",
                "Pagesize: no such setting",
                "WubiVersion: 86 is not \"86\" \"98\"",
                "input_methods: not a list of names"
            ]
        );
        assert!(Settings::read(b"{\"PageSize\": 5,}").unwrap_err().contains("line 1"));
        assert!(Settings::read(b"[]").is_err());
    }

    #[test]
    fn the_level_is_timed_where_the_user_set_none() {
        let timed = |json: &str| Settings::read(json.as_bytes()).unwrap().times_level();
        assert!(timed("{}") && timed(r#"{"ModelLevel": "Auto"}"#));
        assert!(!timed(r#"{"ModelLevel": "High"}"#) && !timed(r#"{"ModelLevel": "Low"}"#));
    }

    #[test]
    fn the_first_file_is_the_defaults_and_the_guides_defaults_are_taken() {
        assert_eq!(Settings::read(first().as_bytes()), Ok(Settings::default()));
        let guide = guide(&["engine-pinyin".into()]);
        for line in guide.lines().filter(|l| l.contains(", default ")) {
            let (key, default) = (line.split_once(": ").unwrap().0, line.rsplit_once(", default ").unwrap().1);
            let one = format!("{{\"{key}\": {default}}}");
            let read = Settings::read(one.as_bytes()).unwrap();
            assert!(read.wrong.is_empty(), "{one}: {:?}", read.wrong);
        }
        assert!(guide.contains("\nWubiVersion: \"86\" \"98\", default \"86\"\n"), "{guide}");
    }
}
