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

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Bool,
    /// Inclusive; `step` is the slider's.
    Int {
        min: i64,
        max: i64,
        step: i64,
    },
    /// Inclusive; held as an f32, as Android keeps it.
    Float {
        min: f64,
        max: f64,
    },
    Text(TextRule),
    /// Stored by name, in the order offered.
    Choice(Vec<&'static str>),
}

/// What a text setting may hold, for what a backup carries of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextRule {
    /// Any text up to [TEXT_MAX] bytes.
    Free,
    /// Any text up to [LONG_TEXT_MAX] bytes; exported as [TextRule::Free], the platforms' readers knowing no other.
    Long,
    /// Only what the check takes.
    Checked(Check),
}

/// A [TextRule::Checked] setting's check, by name (a function pointer would not compare).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// A built-in theme's schema name (`amoled-black`) or `user:<id>`, then `#light` or `#dark` for one of a theme's
    /// two versions: a theme setting's value as a backup writes it.
    ThemeRef,
    /// 双拼's scheme: the app's own by [SCHEMES]' names, or a user's id as the engine's `scheme_file::is_id` has it.
    Scheme,
}

/// The app's own 双拼 schemes, then those it adds with one tap, as [Check::Scheme] takes them.
pub const SCHEMES: [&str; 11] = [
    "Ziranma",
    "MS",
    "Xiaohe",
    "Shoudao",
    "Luan17",
    "ABC",
    "PinyinJiajia",
    "Ziguang",
    "GB Standard",
    "Zhongwenzhixing",
    "Sogou",
];

impl Check {
    pub fn takes(self, s: &str) -> bool {
        match self {
            Check::ThemeRef => {
                let (name, _) = theme_version(s);
                let (id, user) = name.strip_prefix("user:").map_or((name, false), |id| (id, true));
                let fits = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || (user && c == '_');
                !id.is_empty() && id.len() <= 64 && id.chars().all(fits)
            }
            Check::Scheme => {
                let own = |h: &str| h.len() == 8 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
                SCHEMES.contains(&s) || s.strip_prefix("own-").is_some_and(own)
            }
        }
    }
}

/// A theme setting's value as the theme and its version (`#light`, `#dark` or "").
pub fn theme_version(s: &str) -> (&str, &str) {
    let name = s.strip_suffix("#light").or_else(|| s.strip_suffix("#dark")).unwrap_or(s);
    (name, &s[name.len()..])
}

/// The longest [TextRule::Free] value a backup carries, in bytes.
pub const TEXT_MAX: usize = 4096;

/// [TextRule::Long]'s: every key's swipes, four ways each, or every key's long press list, a dozen layouts of 300 keys
/// among them. 0.8.0 took 16384: a longer one in a backup is the one setting it leaves out, and says so.
pub const LONG_TEXT_MAX: usize = 131_072;

/// The version of a backup's settings.json: up by one when a setting's written form changes, with a step in [MIGRATIONS].
pub const SETTINGS_V: u32 = 1;

type Values = Vec<(String, Value)>;

/// `MIGRATIONS[i]` takes settings.json's values from `v` i + 1 to i + 2.
const MIGRATIONS: &[fn(Values) -> Values] = &[];
const _: () = assert!(MIGRATIONS.len() + 1 == SETTINGS_V as usize);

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
    ("pinyin_nine_drawn", "pinyin's keyboard draws as the nine keys"),
    ("english_nine_drawn", "English's keyboard draws as the nine keys"),
    ("code_row_inside", "the code row is in the keyboard whatever code_row_style says"),
];

pub const ANDROID: &str = "android";
pub const IOS: &str = "ios";
pub const OHOS: &str = "ohos";
pub const WINDOWS: &str = "windows";
pub const MACOS: &str = "macos";
pub const LINUX: &str = "linux";
/// Those with a keyboard of their own and a candidate window.
pub const COMPUTERS: &[&str] = &[WINDOWS, MACOS, LINUX];
/// Where the keyboard is on the screen.
pub const TOUCH: &[&str] = &[ANDROID, IOS, OHOS];
pub const EVERY: &[&str] = &[ANDROID, IOS, OHOS, WINDOWS, MACOS, LINUX];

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
    /// The keys it had before, newest first: a backup's value under one of them is this setting's.
    pub renamed_from: &'static [&'static str],
    /// This install's own record, not the user's choice: never in a backup's settings.json ([SettingDef::carried]).
    pub local: bool,
}

impl SettingDef {
    /// Whether `platform` has it; a desktop keeps one it has not for the phones its backups go back to.
    pub fn on(&self, platform: &str) -> bool {
        self.platforms.contains(&platform)
    }

    /// Whether a backup's settings.json has it.
    pub fn carried(&self) -> bool {
        !self.local && self.store != Store::Row
    }
}

impl Kind {
    /// A backup's value as this setting's, None for one it cannot hold. A JSON number comes as [Value::Int] when
    /// written whole and [Value::Float] otherwise: an Int takes `3.0` (as 3) but not `3.5`, a Float rounds to f32.
    pub fn accept(&self, v: &Value) -> Option<Value> {
        let ok = match (self, v) {
            (Kind::Bool, Value::Bool(_)) => true,
            (Kind::Int { min, max, step }, _) => {
                let n = match *v {
                    Value::Int(n) => n,
                    // i64::MAX as f64 rounds up to 2^63, out of i64
                    Value::Float(f) if f.fract() == 0.0 && f >= i64::MIN as f64 && f < i64::MAX as f64 => f as i64,
                    _ => return None,
                };
                return (*min <= n && n <= *max && on_step(n, *min, *step)).then_some(Value::Int(n));
            }
            (Kind::Float { min, max }, _) => {
                let f = match *v {
                    Value::Int(n) => n as f64,
                    Value::Float(f) => f,
                    _ => return None,
                };
                let f = f64::from(f as f32);
                return (*min <= f && f <= *max).then_some(Value::Float(f));
            }
            (Kind::Text(rule), Value::Text(s)) => match rule {
                TextRule::Free => s.len() <= TEXT_MAX,
                TextRule::Long => s.len() <= LONG_TEXT_MAX,
                TextRule::Checked(check) => check.takes(s),
            },
            (Kind::Choice(names), Value::Text(s)) => names.contains(&s.as_str()),
            _ => false,
        };
        ok.then(|| v.clone())
    }
}

/// A value as a backup's settings.json writes it: a float as the shortest text that reads back the same f32 (`0.3`,
/// not `0.30000001192092896`), so a round trip keeps the bytes. For a value [Kind::accept] took.
pub fn backup_json(v: &Value) -> String {
    let mut out = String::new();
    match v {
        Value::Float(f) => {
            let _ = write!(out, "{}", *f as f32);
        }
        v => value(&mut out, v),
    }
    out
}

/// A backup's settings.json values brought from its `v` to [SETTINGS_V]; None for a `v` this version does not know.
pub fn migrate(v: u32, values: Values) -> Option<Values> {
    let from = usize::try_from(v).ok().filter(|v| (1..=SETTINGS_V as usize).contains(v))?;
    Some(MIGRATIONS[from - 1..].iter().fold(values, |values, step| step(values)))
}

/// The setting a backup's key names: its key now, or one it was [SettingDef::renamed_from].
pub fn find<'a>(defs: &'a [SettingDef], key: &str) -> Option<&'a SettingDef> {
    defs.iter().find(|d| d.key == key).or_else(|| defs.iter().find(|d| d.renamed_from.contains(&key)))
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
        // an old key read as two settings, or as one that is still there
        for old in def.renamed_from {
            if seen.contains(old) || defs.iter().filter(|d| d.renamed_from.contains(old)).count() > 1 {
                problems.push(format!("{}: renamed from {old}, a key taken", def.key));
            }
        }
    }
    problems
}

fn fits(kind: &Kind, value: &Value) -> bool {
    match (kind, value) {
        // a default is in the platform's own form, which a backup's [TextRule::Checked] need not take
        (Kind::Bool, Value::Bool(_)) | (Kind::Text(_), Value::Text(_)) => true,
        (Kind::Float { min, max }, Value::Float(v)) => min <= v && v <= max,
        (Kind::Int { min, max, step }, Value::Int(v)) => min <= v && v <= max && on_step(*v, *min, *step),
        (Kind::Choice(names), Value::Text(v)) => names.contains(&v.as_str()),
        _ => false,
    }
}

fn on_step(v: i64, min: i64, step: i64) -> bool {
    step > 0 && (i128::from(v) - i128::from(min)) % i128::from(step) == 0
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
        Kind::Float { min, max } => {
            let _ = write!(out, ",\"type\":\"float\",\"min\":{min:?},\"max\":{max:?}");
        }
        Kind::Text(rule) => {
            let rule = match rule {
                TextRule::Free | TextRule::Long => "free",
                TextRule::Checked(_) => "checked",
            };
            let _ = write!(out, ",\"type\":\"text\",\"text\":\"{rule}\"");
        }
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
    for (name, keys) in [("platforms", def.platforms), ("renamedFrom", def.renamed_from)] {
        if name == "platforms" || !keys.is_empty() {
            let _ = write!(out, ",\"{name}\":[");
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                string(out, k);
            }
            out.push(']');
        }
    }
    if def.local {
        out.push_str(",\"local\":true");
    }
    out.push('}');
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
    fn a_backup_value_is_checked_against_its_kind() {
        let int = Kind::Int { min: 0, max: 100, step: 5 };
        assert_eq!(int.accept(&Value::Int(15)), Some(Value::Int(15)));
        assert_eq!(int.accept(&Value::Float(15.0)), Some(Value::Int(15)));
        for bad in
            [Value::Float(15.5), Value::Int(16), Value::Int(105), Value::Int(-5), Value::Float(f64::NAN), text("15")]
        {
            assert_eq!(int.accept(&bad), None, "{bad:?}");
        }
        let wide = Kind::Int { min: i64::MIN, max: i64::MAX, step: 1 };
        assert_eq!(wide.accept(&Value::Float(9.3e18)), None);
        assert_eq!(wide.accept(&Value::Int(i64::MAX)), Some(Value::Int(i64::MAX)));
        let float = Kind::Float { min: -1.0, max: 1.0 };
        assert_eq!(float.accept(&Value::Int(1)), Some(Value::Float(1.0)));
        assert_eq!(float.accept(&Value::Float(0.3)), Some(Value::Float(f64::from(0.3f32))));
        for bad in
            [Value::Float(1.5), Value::Int(-2), Value::Float(f64::NAN), Value::Float(f64::INFINITY), Value::Bool(true)]
        {
            assert_eq!(float.accept(&bad), None, "{bad:?}");
        }
        let free = Kind::Text(TextRule::Free);
        assert_eq!(free.accept(&text(&"字".repeat(1365))), Some(text(&"字".repeat(1365))));
        assert_eq!(free.accept(&text(&"字".repeat(1366))), None, "over 4 KB");
        let theme = Kind::Text(TextRule::Checked(Check::ThemeRef));
        for good in ["pixel", "amoled-black", "pixel#dark", "user:mine_2", "user:mine_2#light"] {
            assert!(theme.accept(&text(good)).is_some(), "{good}");
        }
        for bad in [
            "",
            "#dark",
            "pixel#",
            "pixel#dark#dark",
            "Pixel",
            "user:",
            "user:#dark",
            "user:../x",
            "user:a/b",
            "user:Mine",
        ] {
            assert_eq!(theme.accept(&text(bad)), None, "{bad}");
        }
        let choice = Kind::Choice(vec!["Lower", "Upper"]);
        assert_eq!(choice.accept(&text("Upper")), Some(text("Upper")));
        assert_eq!(choice.accept(&text("upper")), None);
        assert_eq!(Kind::Bool.accept(&Value::Int(1)), None);
    }

    #[test]
    fn a_float_is_written_as_the_f32_it_is_and_reads_back_to_the_same_bytes() {
        assert_eq!(backup_json(&Value::Float(f64::from(0.3f32))), "0.3");
        assert_eq!(backup_json(&Value::Float(-1.0)), "-1");
        let kind = Kind::Float { min: -1.0, max: 4096.0 };
        for x in [0.3f32, 0.1, 1.0 / 3.0, -0.999_999_9, 4095.9, 1e-7, f32::MIN_POSITIVE, 123.456] {
            let written = backup_json(&Value::Float(f64::from(x)));
            let read: f64 = written.parse().unwrap();
            let read = if read.fract() == 0.0 { Value::Int(read as i64) } else { Value::Float(read) };
            let back = kind.accept(&read).unwrap();
            assert_eq!(back, Value::Float(f64::from(x)), "{x} as {written}");
            assert_eq!(backup_json(&back), written);
        }
    }

    #[test]
    fn every_float_and_text_setting_says_what_a_backup_may_hold() {
        for def in schema().iter().filter(|d| d.store != Store::Row) {
            match (&def.kind, &def.default) {
                (Kind::Float { min, max }, Some(Value::Float(d))) => {
                    assert!(min < max && min <= d && d <= max, "{}", def.key)
                }
                (Kind::Float { .. }, d) => panic!("{}: default {d:?}", def.key),
                _ => {}
            }
        }
        let json = schema_json();
        assert!(
            json.matches("\"type\":\"float\"").count() == json.matches("\"type\":\"float\",\"min\":").count(),
            "a float without min/max"
        );
        assert!(json.contains(
            "\"key\":\"floating_portrait_width_dp\",\"store\":\"app\",\"type\":\"float\",\"min\":-1.0,\"max\":4096.0"
        ));
        assert!(
            json.contains("\"key\":\"dark_mode_theme\",\"store\":\"theme\",\"type\":\"text\",\"text\":\"checked\"")
        );
    }

    #[test]
    fn an_installs_own_record_is_in_no_backup() {
        let defs = schema();
        for key in crate::plain::LOCAL {
            let def = defs.iter().find(|d| d.key == *key).unwrap_or_else(|| panic!("no setting {key}"));
            assert!(def.local && !def.carried(), "{key}");
        }
        assert_eq!(defs.iter().filter(|d| d.local).count(), crate::plain::LOCAL.len());
        // handwriting stays open until the user closes it: a choice
        assert!(defs.iter().any(|d| d.key == "handwriting_open" && d.carried()));
        // one that says an upgrade ran is named so: a backup of another platform's would have it run again
        for d in defs.iter().filter(|d| d.carried()) {
            let state = ["_told", "_unseen", "_shown", "_seen", "_settled", "_looked", "_retired", "_061"];
            assert!(!state.iter().any(|s| d.key.ends_with(s)), "{}", d.key);
        }
        let mut out = String::new();
        setting(&mut out, find(&defs, "pid").unwrap());
        assert!(out.ends_with(",\"local\":true}"), "{out}");
    }

    #[test]
    fn a_renamed_key_finds_its_setting_and_check_finds_one_taken() {
        let mut defs = schema();
        defs[0].renamed_from = &["old_first"];
        assert_eq!(find(&defs, "old_first").map(|d| d.key), Some(defs[0].key));
        assert_eq!(find(&defs, defs[1].key).map(|d| d.key), Some(defs[1].key));
        assert_eq!(find(&defs, "nothing"), None);
        assert_eq!(check(&defs), Vec::<String>::new());
        defs[1].renamed_from = &["old_first"];
        defs[2].renamed_from = &["first_run"];
        let problems = check(&defs);
        assert_eq!(problems.len(), 3, "{problems:?}");
        let mut out = String::new();
        setting(&mut out, &defs[0]);
        assert!(out.ends_with(",\"renamedFrom\":[\"old_first\"]}"), "{out}");
    }

    #[test]
    fn a_settings_v_this_version_knows_is_migrated_and_a_newer_one_refused() {
        let values = vec![("first_run".to_string(), Value::Bool(false))];
        assert_eq!(migrate(SETTINGS_V, values.clone()), Some(values.clone()));
        assert_eq!(migrate(SETTINGS_V + 1, values.clone()), None);
        assert_eq!(migrate(0, values), None);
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
