//! settings.json as a desktop has it: one object, each setting by the schema's key with a JSON value (`"PageSize": 5`),
//! a setting not in it Android's default; `input_methods` is the enabled ones in order. Kept to what a person may edit
//! by hand: a line that is wrong is left out and said, and the others hold.

use crate::bindings::{Bindings, DESK_SHORTCUTS};
use crate::system::Computer;
use serde_json::{Map, Value as Json};
use youmo_desk_voice::line::Manner;
use youmo_engine::runtime::im;
use youmo_engine::runtime::settings::SCHEMES;
use youmo_settings::schema::{self, Check, Kind, SettingDef, Store, TextRule, Value};
use youmo_themes::{BUILT_IN, Slots};
use youmo_voice::end::Mode;
use youmo_voice::quiet::Sensitivity;

/// The enabled input methods' key: each platform keeps those its own way, so the schema has none.
pub const METHODS: &str = "input_methods";
/// Those in use where the last restore came from, and which of them were taken here: for the way back. [HINTS_OFF] in it:
/// that restore left a phone's default of 单词提示 out.
pub const METHODS_AWAY: &str = "input_methods_away";
pub(crate) const HINTS_OFF: &str = "hints_off";
/// 用我的输入习惯.
pub(crate) const HABITS: &str = "learning.use_habits";
const AUTO_BACKUP: &str = "learning.auto_backup";
const SWITCHING: &str = "hardware_switch_shortcuts";
const ORIENTATION: &str = "candidates_window_orientation";
pub(crate) const FONT_SIZE: &str = "candidates_window_font_size";
const FOLLOW: &str = "follow_system_dark_mode";
const LIGHT: &str = "light_mode_theme";
const DARK: &str = "dark_mode_theme";
const NORMAL: &str = "normal_mode_theme";
// picked in one version on a phone, a theme of the user's keeps it here
const LIGHT_KEPT: &str = "light_mode_theme_kept";
const DARK_KEPT: &str = "dark_mode_theme_kept";
const NORMAL_KEPT: &str = "normal_mode_theme_kept";
/// A computer's own (the schema has it on computers alone): a backup carries it, and a phone restoring one skips it.
pub const AUTOCORRECT: &str = "desk_english_autocorrect";
// a computer's own as well
const PAGE_KEYS: &str = "desk_page_keys";
const VOICE_KEY: &str = "desk_voice_key";
const END_MARK: &str = "voice_end_mark";
const MARKS_AS_SPACES: &str = "voice_marks_as_spaces";
const UNITS: &str = "voice_unit_symbols";
const SENSITIVITY: &str = "voice_sensitivity";

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    /// The engine's own, for `Typist::set_options`.
    pub options: Vec<(String, String)>,
    pub methods: Vec<String>,
    pub use_habits: bool,
    /// The learning copied every few days by the engine.
    pub auto_backup: bool,
    /// A tap of Shift switches.
    pub switching: bool,
    pub theme: Slots,
    /// The candidates one under another, or side by side; none: as what is typed asks.
    pub vertical: Option<bool>,
    /// The candidates', in dp.
    pub font_size: Option<u16>,
    /// Readings stand over the candidates; zhuyin stands beside them.
    pub reads: bool,
    /// English corrects a word not in the dictionary as it goes in (自动纠错); off, what was typed goes in.
    pub autocorrect: bool,
    /// The shortcuts as the user set them.
    pub shortcuts: Bindings,
    /// The keys that turn the page back and on, beside `-` `=`.
    pub page_keys: Option<(char, char)>,
    /// The key to speak by, as the setting has it ([crate::voice::key]).
    pub voice_key: String,
    /// How what is said is written; [Settings::use_habits] is not in it.
    pub voice: Manner,
    /// What was left out, and why.
    pub wrong: Vec<String>,
    /// Nobody's: settings.json is not read yet, or does not read.
    pub stand_in: bool,
}

/// Where a desktop's default is not a phone's: the next words offered after each pick suit a phone's keyboard more than
/// typing at a desk, and English goes straight into the program, as Windows' own keyboards have it. A setting not in
/// settings.json is this; a backup taken back to a phone has the phone's.
const DESK_DEFAULTS: [(&str, bool); 2] = [("Prediction", false), (HINTS, false)];
/// 单词提示.
pub(crate) const HINTS: &str = "EnglishSuggest";

/// A phone's choices that have no meaning with a computer's keyboard, and what is typed with in their place: 乱序17 is
/// laid out for 17 keys on a screen; without 形 on the bar ` would open no auxiliary code either, here its only way in. Kept as they are in settings.json, so a backup goes back to a phone unchanged.
const TOUCH_ONLY: [(&str, &str, &str); 2] =
    [("ShuangpinProfile", "Luan17", "Xiaohe"), ("AuxCodeButton", "False", "True")];

// what is typed with for `value` of `key`
pub(crate) fn here_as(key: &str, value: String) -> String {
    TOUCH_ONLY.iter().find(|(k, v, _)| *k == key && *v == value).map_or(value, |(_, _, instead)| (*instead).to_owned())
}

impl Default for Settings {
    fn default() -> Settings {
        let methods = [im::PINYIN, im::ENGLISH].map(str::to_owned).to_vec();
        Settings {
            options: DESK_DEFAULTS.iter().map(|(key, on)| ((*key).to_owned(), text(&Value::Bool(*on)))).collect(),
            methods,
            use_habits: true,
            auto_backup: true,
            switching: true,
            theme: Slots::default(),
            vertical: None,
            font_size: None,
            reads: false,
            autocorrect: false,
            shortcuts: Bindings::default(),
            page_keys: None,
            voice_key: String::new(),
            voice: Manner::default(),
            wrong: Vec::new(),
            stand_in: true,
        }
    }
}

impl Settings {
    /// Err: not JSON, and where it stops being that; what was read before then still holds.
    pub fn read(bytes: &[u8]) -> Result<Settings, String> {
        let all = object(bytes)?;
        let defs = schema::schema();
        let mut out = Settings { stand_in: false, ..Settings::default() };
        for (key, json) in &all {
            if key == METHODS {
                match json.as_array().map(|a| a.iter().map(|m| m.as_str().map(str::to_owned)).collect()) {
                    Some(Some(methods)) => out.methods = methods,
                    _ => out.wrong.push(format!("{METHODS}: not a list of names")),
                }
                continue;
            }
            if key == METHODS_AWAY || youmo_backup::RETIRED.contains(&key.as_str()) {
                continue;
            }
            if key == AUTOCORRECT {
                match json.as_bool() {
                    Some(on) => out.autocorrect = on,
                    None => out.wrong.push(format!("{key}: {json} is not true or false")),
                }
                continue;
            }
            let Some(def) =
                defs.iter().find(|d| d.key == key && matches!(d.store, Store::Engine | Store::App | Store::Theme))
            else {
                out.wrong.push(format!("{key}: no such setting"));
                continue;
            };
            let Some(value) = value(json).and_then(|v| def.kind.accept(&v)) else {
                out.wrong.push(format!("{key}: {json} is not {}", takes(&def.kind)));
                continue;
            };
            match (def.store, &value, key.as_str()) {
                (Store::Engine, value, _) => {
                    let value = here_as(key, text(value));
                    if key == READING {
                        out.reads = value == "Pinyin";
                    }
                    out.options.retain(|(k, _)| k != key);
                    out.options.push((key.clone(), value));
                }
                (_, Value::Bool(on), HABITS) => out.use_habits = *on,
                (_, Value::Bool(on), AUTO_BACKUP) => out.auto_backup = *on,
                (_, Value::Bool(on), SWITCHING) => out.switching = *on,
                (_, Value::Bool(on), FOLLOW) => out.theme.follow = Some(*on),
                (_, Value::Text(t), LIGHT) => out.theme.light = Some(t.clone()),
                (_, Value::Text(t), DARK) => out.theme.dark = Some(t.clone()),
                (_, Value::Text(t), NORMAL) => out.theme.normal = Some(t.clone()),
                (_, Value::Bool(on), LIGHT_KEPT) => out.theme.light_kept = *on,
                (_, Value::Bool(on), DARK_KEPT) => out.theme.dark_kept = *on,
                (_, Value::Bool(on), NORMAL_KEPT) => out.theme.normal_kept = *on,
                (_, Value::Text(t), ORIENTATION) => out.vertical = (t != "Automatic").then(|| t == "Vertical"),
                (_, Value::Int(n), FONT_SIZE) => out.font_size = u16::try_from(*n).ok(),
                (_, Value::Text(t), PAGE_KEYS) => {
                    out.page_keys = match t.as_str() {
                        "Brackets" => Some(('[', ']')),
                        "CommaPeriod" => Some((',', '.')),
                        _ => None,
                    }
                }
                (_, Value::Text(t), VOICE_KEY) => out.voice_key.clone_from(t),
                (_, Value::Text(t), END_MARK) => out.voice.end = Mode::by_name(t),
                (_, Value::Text(t), SENSITIVITY) => out.voice.sensitivity = Sensitivity::by_name(t),
                (_, Value::Bool(on), MARKS_AS_SPACES) => out.voice.marks_as_spaces = *on,
                (_, Value::Bool(on), UNITS) => out.voice.units = *on,
                (_, Value::Text(t), DESK_SHORTCUTS) => {
                    let (set, wrong) = Bindings::read(t);
                    out.shortcuts = set;
                    out.wrong.extend(wrong);
                }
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

/// settings.json's lines as they are, known here or not.
pub fn object(bytes: &[u8]) -> Result<Map<String, Json>, String> {
    // Notepad may write a byte order mark
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    match serde_json::from_slice(bytes).map_err(|e| e.to_string())? {
        Json::Object(all) => Ok(all),
        _ => Err("not an object".into()),
    }
}

/// `all` as the file.
pub fn file(all: &Map<String, Json>) -> String {
    format!("{:#}\n", Json::Object(all.clone()))
}

/// The settings `computer` has.
pub fn here(computer: Computer) -> impl Iterator<Item = SettingDef> {
    schema::schema().into_iter().filter(move |d| d.on(computer.name())).map(|mut d| {
        if let Some((_, on)) = DESK_DEFAULTS.iter().find(|(key, _)| *key == d.key) {
            d.default = Some(Value::Bool(*on));
        }
        d
    })
}

pub(crate) fn value(json: &Json) -> Option<Value> {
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
        Kind::Text(TextRule::Checked(Check::Scheme)) => {
            let names: Vec<String> = SCHEMES
                .iter()
                .filter(|(n, _)| !TOUCH_ONLY.iter().any(|(_, v, _)| v == n))
                .map(|(n, _)| format!("\"{n}\""))
                .collect();
            names.join(" ")
        }
        Kind::Text(_) => "text it takes".into(),
    }
}

/// 单词提示 as a restore of 0.8.0-test.3 wrote it for the user, taken out of `all` once: before anything else is written
/// to it, or a choice made since would go too. Whether anything changed.
pub(crate) fn take_back_hints(all: &mut Map<String, Json>) -> bool {
    let Some(Json::Object(away)) = all.get_mut(METHODS_AWAY) else { return false };
    if away.insert(HINTS_OFF.into(), Json::Bool(true)).is_some() {
        return false;
    }
    if all.get(HINTS) == Some(&Json::Bool(true)) {
        all.remove(HINTS);
    }
    true
}

/// What a first settings.json is.
pub fn first() -> String {
    let methods = Settings::default().methods;
    format!("{{\n  \"{METHODS}\": {}\n}}\n", Json::from(methods))
}

const READING: &str = "CandidateReading";

/// Every setting a desktop has, with what it takes and its default, for a person editing settings.json; `methods`: the
/// input methods there are.
pub fn guide(computer: Computer, methods: &[String]) -> String {
    let mut out = format!(
        "settings.json: {{ \"key\": value, ... }}. A setting not in it is its default. Read again as you go back to typing.\n\n\
         {METHODS}: a list, the first one typed with at the start, Shift going between {english} and the Chinese one last used\n    {}\n    default [\"{}\", \"{english}\"]\n",
        methods.join(" "),
        im::PINYIN,
        english = im::ENGLISH,
    );
    // OrderPolicy: read for 0.7.3's old order alone
    for d in here(computer).filter(|d| !d.key.ends_with("/OrderPolicy")) {
        if d.key == FONT_SIZE {
            out += &format!("{FONT_SIZE}: {}, as large as the system's own where not set\n", takes(&d.kind));
        } else if let Some(default) = &d.default {
            out += &format!("{}: {}, default {}\n", d.key, takes(&d.kind), schema::backup_json(default));
        }
    }
    let themes: Vec<&str> = BUILT_IN.iter().map(|b| b.id).collect();
    out += &format!(
        "\nA theme is one of {}, or user:<the folder it has in themes>; one of two versions takes #light or #dark after it.\n",
        themes.join(" ")
    );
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
        assert_eq!(
            options(&s),
            [
                ("Prediction", "False"),
                ("EnglishSuggest", "False"),
                ("Fuzzy/L_N", "True"),
                ("PageSize", "5"),
                ("WubiVersion", "98")
            ]
        );
        assert!(!s.use_habits && !s.switching && s.wrong.is_empty());
        assert_eq!(Settings::read(b"{}"), Ok(Settings { stand_in: false, ..Settings::default() }));
        // a setting gone since is nobody's mistake
        assert_eq!(Settings::read(br#"{"Wubi/OfferWords": false}"#), Settings::read(b"{}"));
    }

    #[test]
    fn a_wrong_line_is_left_out_and_said_and_the_others_hold() {
        let s = Settings::read(
            br#"{"PageSize": 99, "Pagesize": 5, "WubiVersion": 86, "Prediction": false, "input_methods": "pinyin"}"#,
        )
        .unwrap();
        assert_eq!(options(&s), [("EnglishSuggest", "False"), ("Prediction", "False")]);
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
    fn next_words_and_englishs_words_are_off_on_a_desk_until_the_user_turns_them_on() {
        for key in ["Prediction", "EnglishSuggest"] {
            let told = |json: String| {
                let options = Settings::read(json.as_bytes()).unwrap().options;
                let all: Vec<_> = options.iter().filter(|(k, _)| k == key).map(|(_, v)| v.clone()).collect();
                all
            };
            assert_eq!(told("{}".into()), ["False"]);
            assert_eq!(told(format!("{{\"{key}\": true}}")), ["True"]);
            assert_eq!(told(format!("{{\"{key}\": \"yes\"}}")), ["False"]);
            let def = here(Computer::Windows).find(|d| d.key == key).unwrap();
            assert_eq!(def.default, Some(Value::Bool(false)));
            // a phone's own default is untouched
            let phones = schema::schema().into_iter().find(|d| d.key == key).unwrap().default;
            assert_eq!(phones, Some(Value::Bool(true)));
        }
    }

    #[test]
    fn a_version_picked_on_a_phone_of_a_theme_of_the_users_is_the_one_here() {
        let read = |kept| {
            let json = format!(r#"{{"normal_mode_theme": "user:mine#light", "normal_mode_theme_kept": {kept}}}"#);
            Settings::read(json.as_bytes()).unwrap()
        };
        for (kept, dark) in [(true, false), (false, true)] {
            let slots = Slots { follow: Some(false), ..read(kept).theme };
            assert_eq!(youmo_themes::shown(&slots, true, |_, _| Some((true, true))).dark, dark, "kept {kept}");
        }
    }

    #[test]
    fn a_phones_luan17_is_typed_as_xiaohe_and_its_bar_takes_no_way_in_from_here() {
        let s = Settings::read(br#"{"ShuangpinProfile": "Luan17"}"#).unwrap();
        assert!(s.options.contains(&("ShuangpinProfile".into(), "Xiaohe".into())) && s.wrong.is_empty(), "{s:?}");
        let s = Settings::read(br#"{"ShuangpinProfile": "Ziranma"}"#).unwrap();
        assert!(s.options.contains(&("ShuangpinProfile".into(), "Ziranma".into())));
        // the user's own, brought by a backup
        let s = Settings::read(br#"{"ShuangpinProfile": "own-3f9a1c07"}"#).unwrap();
        assert!(s.options.contains(&("ShuangpinProfile".into(), "own-3f9a1c07".into())), "{s:?}");
        let s = Settings::read(br#"{"AuxCodeButton": false}"#).unwrap();
        assert!(s.options.contains(&("AuxCodeButton".into(), "True".into())), "{s:?}");
        assert!(!here(Computer::Windows).any(|d| d.key == "AuxCodeButton"));
    }

    #[test]
    fn the_level_is_timed_where_the_user_set_none() {
        let timed = |json: &str| Settings::read(json.as_bytes()).unwrap().times_level();
        assert!(timed("{}") && timed(r#"{"ModelLevel": "Auto"}"#));
        assert!(!timed(r#"{"ModelLevel": "High"}"#) && !timed(r#"{"ModelLevel": "Low"}"#));
    }

    #[test]
    fn the_first_file_is_the_defaults_and_the_guides_defaults_are_taken() {
        assert_eq!(Settings::read(first().as_bytes()), Ok(Settings { stand_in: false, ..Settings::default() }));
        let guide = guide(Computer::Windows, &["engine-pinyin".into()]);
        for line in guide.lines().filter(|l| l.contains(", default ")) {
            let (key, default) = (line.split_once(": ").unwrap().0, line.rsplit_once(", default ").unwrap().1);
            let one = format!("{{\"{key}\": {default}}}");
            let read = Settings::read(one.as_bytes()).unwrap();
            assert!(read.wrong.is_empty(), "{one}: {:?}", read.wrong);
        }
        assert!(guide.contains("\nWubiVersion: \"86\" \"98\", default \"86\"\n"), "{guide}");
    }
}
