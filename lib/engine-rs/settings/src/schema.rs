//! Each setting's definition (Kotlin: `AppPrefs`, `ThemePrefs`, `EngineOptions`'s option table, and the conditions of
//! `enableUiOn`, `InputMethodSettings`' `shown` and `Unless`), and the JSON the platforms build their pages from.

use std::fmt::Write;

/// Where a platform keeps it. Android: `App` and `Theme` SharedPreferences, `Engine` fcitx's `conf/androidengine.conf`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Store {
    App,
    Theme,
    Engine,
    /// A row that stores nothing itself (a `Levels` list writing others, a group of rows).
    Row,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kind {
    Bool,
    /// Inclusive; `step` is the slider's.
    Int {
        min: i64,
        max: i64,
        step: i64,
    },
    Float,
    Text,
    /// Stored by name, in the order offered.
    Choice(Vec<&'static str>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

/// When a row is enabled or shown: other settings' values and facts only the platform knows (`fact`).
#[derive(Clone, Debug, PartialEq)]
pub enum Cond {
    Is(&'static str, Value),
    Not(Box<Cond>),
    All(Vec<Cond>),
    Any(Vec<Cond>),
    /// Named in [FACTS].
    Fact(&'static str),
}

/// What a platform answers for [Cond::Fact]; one it cannot know answers false.
pub const FACTS: &[(&str, &str)] = &[
    ("amplitude_control", "the vibrator can be told how strong"),
    ("split_dock_offered", "the screen is wide enough for a split keyboard"),
    ("swipe_strokes", "a key's swipe is set to a stroke"),
    ("pinyin_nine_drawn", "pinyin's keyboard draws as the nine keys"),
    ("english_nine_drawn", "English's keyboard draws as the nine keys"),
    ("user_letter_layouts", "the user has made a letter layout of their own"),
];

pub const ANDROID: &str = "android";
pub const IOS: &str = "ios";
pub const OHOS: &str = "ohos";
pub const EVERY: &[&str] = &[ANDROID, IOS, OHOS];

#[derive(Clone, Debug, PartialEq)]
pub struct SettingDef {
    /// Android's preference key; an engine option's path (`Fuzzy/L_N`).
    pub key: &'static str,
    pub store: Store,
    pub kind: Kind,
    /// None for a [Store::Row].
    pub default: Option<Value>,
    /// The page and section it is on (Android's category and section titles, by resource name); "" for none (a stored state).
    pub page: &'static str,
    pub section: &'static str,
    /// Greyed out while false (`enableUiOn`, `Unless`).
    pub enabled_when: Option<Cond>,
    /// Said under it while greyed (`Unless.why`), by resource name.
    pub disabled_note: &'static str,
    /// Hidden while false (`shown`).
    pub shown_when: Option<Cond>,
    /// The row settings search opens while this one is hidden (`via`).
    pub via: &'static str,
    pub platforms: &'static [&'static str],
}

impl Cond {
    /// [read]: a setting's value as stored or its default, None for no such setting (which is no match).
    pub fn holds(&self, read: &dyn Fn(&str) -> Option<Value>, fact: &dyn Fn(&str) -> bool) -> bool {
        match self {
            Cond::Is(key, value) => read(key).as_ref() == Some(value),
            Cond::Not(c) => !c.holds(read, fact),
            Cond::All(cs) => cs.iter().all(|c| c.holds(read, fact)),
            Cond::Any(cs) => cs.iter().any(|c| c.holds(read, fact)),
            Cond::Fact(name) => fact(name),
        }
    }

    fn tests<'a>(&'a self, out: &mut Vec<(&'a str, &'a Value)>) {
        match self {
            Cond::Is(key, value) => out.push((key, value)),
            Cond::Not(c) => c.tests(out),
            Cond::All(cs) | Cond::Any(cs) => cs.iter().for_each(|c| c.tests(out)),
            Cond::Fact(_) => {}
        }
    }
}

/// Every setting, in Android's page order.
pub fn schema() -> Vec<SettingDef> {
    crate::table::all()
}

/// The schema as the platforms read it: one setting a line, the same bytes every run.
pub fn schema_json() -> String {
    let mut out = String::from("{\"version\":1,\"facts\":[");
    for (i, (name, _)) in FACTS.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        string(&mut out, name);
    }
    out.push_str("],\"settings\":[\n");
    let defs = schema();
    for (i, def) in defs.iter().enumerate() {
        setting(&mut out, def);
        out.push_str(if i + 1 < defs.len() { ",\n" } else { "\n" });
    }
    out.push_str("]}\n");
    out
}

/// Problems a table edit could bring: a key twice, a default out of its range, a condition on no setting or fact.
pub fn check(defs: &[SettingDef]) -> Vec<String> {
    let mut problems = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for def in defs {
        if !seen.insert(def.key) {
            problems.push(format!("{} twice", def.key));
        }
        match &def.default {
            None if def.store != Store::Row => problems.push(format!("{} has no default", def.key)),
            Some(v) if !fits(&def.kind, v) => problems.push(format!("{}: default {v:?} is no {:?}", def.key, def.kind)),
            _ => {}
        }
    }
    for def in defs {
        let mut tests = Vec::new();
        let mut facts = Vec::new();
        for cond in def.enabled_when.iter().chain(def.shown_when.iter()) {
            cond.tests(&mut tests);
            facts_of(cond, &mut facts);
        }
        for (key, value) in tests {
            // a value its setting can never hold makes the test always false, and the row always (or never) greyed
            match defs.iter().find(|d| d.key == key) {
                None => problems.push(format!("{}: condition on no setting {key}", def.key)),
                Some(on) if !fits(&on.kind, value) => {
                    problems.push(format!("{}: condition {key} = {value:?} is no {:?}", def.key, on.kind))
                }
                Some(_) => {}
            }
        }
        for name in facts.into_iter().filter(|f| FACTS.iter().all(|(n, _)| n != f)) {
            problems.push(format!("{}: no fact {name}", def.key));
        }
        if !def.via.is_empty() && !seen.contains(def.via) {
            problems.push(format!("{}: via no setting {}", def.key, def.via));
        }
    }
    problems
}

fn fits(kind: &Kind, value: &Value) -> bool {
    match (kind, value) {
        (Kind::Bool, Value::Bool(_)) | (Kind::Float, Value::Float(_)) | (Kind::Text, Value::Text(_)) => true,
        (Kind::Int { min, max, .. }, Value::Int(v)) => min <= v && v <= max,
        (Kind::Choice(names), Value::Text(v)) => names.contains(&v.as_str()),
        _ => false,
    }
}

fn facts_of<'a>(cond: &'a Cond, out: &mut Vec<&'a str>) {
    match cond {
        Cond::Fact(name) => out.push(name),
        Cond::Not(c) => facts_of(c, out),
        Cond::All(cs) | Cond::Any(cs) => cs.iter().for_each(|c| facts_of(c, out)),
        Cond::Is(..) => {}
    }
}

fn setting(out: &mut String, def: &SettingDef) {
    out.push_str("{\"key\":");
    string(out, def.key);
    out.push_str(",\"store\":");
    string(out, store_name(def.store));
    match &def.kind {
        Kind::Bool => out.push_str(",\"type\":\"bool\""),
        Kind::Int { min, max, step } => {
            let _ = write!(out, ",\"type\":\"int\",\"min\":{min},\"max\":{max},\"step\":{step}");
        }
        Kind::Float => out.push_str(",\"type\":\"float\""),
        Kind::Text => out.push_str(",\"type\":\"text\""),
        Kind::Choice(names) => {
            out.push_str(",\"type\":\"choice\",\"values\":[");
            for (i, name) in names.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                string(out, name);
            }
            out.push(']');
        }
    }
    if let Some(v) = &def.default {
        out.push_str(",\"default\":");
        value(out, v);
    }
    for (name, text) in
        [("page", def.page), ("section", def.section), ("disabledNote", def.disabled_note), ("via", def.via)]
    {
        if !text.is_empty() {
            let _ = write!(out, ",\"{name}\":");
            string(out, text);
        }
    }
    for (name, cond) in [("enabledWhen", &def.enabled_when), ("shownWhen", &def.shown_when)] {
        if let Some(c) = cond {
            let _ = write!(out, ",\"{name}\":");
            condition(out, c);
        }
    }
    out.push_str(",\"platforms\":[");
    for (i, p) in def.platforms.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        string(out, p);
    }
    out.push_str("]}");
}

fn store_name(store: Store) -> &'static str {
    match store {
        Store::App => "app",
        Store::Theme => "theme",
        Store::Engine => "engine",
        Store::Row => "row",
    }
}

fn condition(out: &mut String, cond: &Cond) {
    match cond {
        Cond::Is(key, v) => {
            out.push_str("{\"is\":[");
            string(out, key);
            out.push(',');
            value(out, v);
            out.push_str("]}");
        }
        Cond::Not(c) => {
            out.push_str("{\"not\":");
            condition(out, c);
            out.push('}');
        }
        Cond::All(cs) | Cond::Any(cs) => {
            out.push_str(if matches!(cond, Cond::All(_)) { "{\"all\":[" } else { "{\"any\":[" });
            for (i, c) in cs.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                condition(out, c);
            }
            out.push_str("]}");
        }
        Cond::Fact(name) => {
            out.push_str("{\"fact\":");
            string(out, name);
            out.push('}');
        }
    }
}

fn value(out: &mut String, v: &Value) {
    match v {
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Int(i) => {
            let _ = write!(out, "{i}");
        }
        // Debug writes the shortest form that reads back the same, `-1.0` and `0.5`, as JSON takes them
        Value::Float(f) => {
            let _ = write!(out, "{f:?}");
        }
        Value::Text(s) => string(out, s),
    }
}

fn string(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(s: &str) -> Value {
        Value::Text(s.to_string())
    }

    #[test]
    fn the_table_has_no_problems() {
        assert_eq!(check(&schema()), Vec::<String>::new());
    }

    #[test]
    fn a_condition_reads_settings_and_facts() {
        let haptic = Cond::Not(Box::new(Cond::Is("haptic_on_keypress", text("Disabled"))));
        let amplitude = Cond::All(vec![haptic.clone(), Cond::Fact("amplitude_control")]);
        let read = |key: &str| (key == "haptic_on_keypress").then(|| text("Enabled"));
        assert!(haptic.holds(&read, &|_| false));
        assert!(!amplitude.holds(&read, &|_| false));
        assert!(amplitude.holds(&read, &|f| f == "amplitude_control"));
        // an unknown setting is no match, so `not` of it holds
        assert!(Cond::Not(Box::new(Cond::Is("nothing", Value::Bool(true)))).holds(&read, &|_| false));
        assert!(!Cond::Any(vec![]).holds(&read, &|_| true));
    }

    #[test]
    fn check_finds_what_a_table_edit_could_break() {
        let mut defs = schema();
        defs.push(defs[0].clone());
        defs[0].default = Some(Value::Int(3));
        defs[1].shown_when = Some(Cond::All(vec![Cond::Is("nothing", Value::Bool(true)), Cond::Fact("no_fact")]));
        assert_eq!(check(&defs).len(), 4, "{:?}", check(&defs));
        // a misspelt choice, a Bool tested as text, an Int out of its range: each would never match
        let choice = defs.iter().find(|d| matches!(d.kind, Kind::Choice(_))).unwrap().key;
        let flag = defs.iter().find(|d| d.kind == Kind::Bool).unwrap().key;
        let (int, max) = defs
            .iter()
            .find_map(|d| if let Kind::Int { max, .. } = d.kind { Some((d.key, max)) } else { None })
            .unwrap();
        defs[2].enabled_when = Some(Cond::Any(vec![
            Cond::Not(Box::new(Cond::Is(choice, Value::Text("Disable".into())))),
            Cond::Is(flag, Value::Text("true".into())),
            Cond::Is(int, Value::Int(max + 1)),
        ]));
        let problems = check(&defs);
        assert_eq!(problems.len(), 7, "{problems:?}");
    }

    #[test]
    fn the_json_escapes_and_is_the_same_every_run() {
        let mut out = String::new();
        string(&mut out, "a\"b\\c\nd\u{1}");
        assert_eq!(out, r#""a\"b\\c\nd\u0001""#);
        let mut out = String::new();
        value(&mut out, &Value::Float(-1.0));
        assert_eq!(out, "-1.0");
        assert_eq!(schema_json(), schema_json());
    }
}
