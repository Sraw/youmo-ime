//! The shared settings table for Swift: the app's pages drawn from it, the keyboard's engine told by it. The values
//! stay in the App Group's UserDefaults, under the table's keys.

use crate::panics::calm;
use std::collections::HashMap;
use youmo_settings::schema::{IOS, Kind, SettingDef, Store, Value, schema};

/// [Value], as UserDefaults keeps it.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SettingValue {
    Bool { on: bool },
    Int { number: i64 },
    Float { number: f64 },
    Text { text: String },
}

impl SettingValue {
    pub fn value(&self) -> Value {
        match self {
            SettingValue::Bool { on } => Value::Bool(*on),
            SettingValue::Int { number } => Value::Int(*number),
            SettingValue::Float { number } => Value::Float(*number),
            SettingValue::Text { text } => Value::Text(text.clone()),
        }
    }
}

impl From<Value> for SettingValue {
    fn from(v: Value) -> Self {
        match v {
            Value::Bool(on) => SettingValue::Bool { on },
            Value::Int(number) => SettingValue::Int { number },
            Value::Float(number) => SettingValue::Float { number },
            Value::Text(text) => SettingValue::Text { text },
        }
    }
}

/// What a row of a page edits.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum SettingKind {
    Switch,
    Number { min: i64, max: i64, step: i64 },
    Choice { values: Vec<String> },
    Other,
}

/// A setting as it is now: [value] as stored, the default where none is or it cannot be this setting's.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct SettingRow {
    pub kind: SettingKind,
    pub value: SettingValue,
    pub enabled: bool,
    pub shown: bool,
}

/// The keys iOS keeps values under; [engine]: the engine's options alone.
#[uniffi::export]
pub fn setting_keys(engine: bool) -> Vec<String> {
    calm(Vec::new, || {
        let kept = |store| store == Store::Engine || (!engine && store != Store::Row);
        schema().iter().filter(|d| kept(d.store) && d.platforms.contains(&IOS)).map(|d| d.key.to_string()).collect()
    })
}

/// What is [stored] of [d], None for a value the iPhone does not offer: it reads as the default, and stays stored for a
/// backup. 魔然's table is not in the iPhone's pack (EngineDataPlugin.AUX_MORAN_TASK).
fn here(d: &SettingDef, stored: &HashMap<String, SettingValue>) -> Option<Value> {
    let set = d.kind.accept(&stored.get(d.key)?.value())?;
    (d.key != "AuxCode" || set != Value::Text("Moran".into())).then_some(set)
}

/// Each setting of iOS by its key, over what is [stored]; [facts]: those of the table's that hold, past those every iPhone has.
#[uniffi::export]
pub fn setting_rows(stored: HashMap<String, SettingValue>, facts: Vec<String>) -> HashMap<String, SettingRow> {
    calm(HashMap::new, || {
        let defs = schema();
        let values: HashMap<&str, Value> =
            defs.iter().filter_map(|d| Some((d.key, here(d, &stored).or_else(|| d.default.clone())?))).collect();
        let read = |key: &str| values.get(key).cloned();
        let fact = |name: &str| facts.iter().any(|f| f == name) || name == "code_row_inside";
        defs.iter()
            .filter(|d| d.platforms.contains(&IOS))
            .filter_map(|d| {
                let kind = match &d.kind {
                    Kind::Bool => SettingKind::Switch,
                    Kind::Int { min, max, step } => SettingKind::Number { min: *min, max: *max, step: *step },
                    Kind::Choice(names) => {
                        SettingKind::Choice { values: names.iter().map(|n| n.to_string()).collect() }
                    }
                    Kind::Float { .. } | Kind::Text(_) => SettingKind::Other,
                };
                let holds = |c: &Option<youmo_settings::schema::Cond>| c.as_ref().is_none_or(|c| c.holds(&read, &fact));
                let row = SettingRow {
                    kind,
                    value: read(d.key)?.into(),
                    enabled: holds(&d.enabled_when),
                    shown: holds(&d.shown_when),
                };
                Some((d.key.to_string(), row))
            })
            .collect()
    })
}

/// What is [stored] for the engine, as [crate::Keyboard::set_options] takes it: those apart from their defaults. Not
/// the models' level, which the keyboard lowers by itself when short of memory.
#[uniffi::export]
pub fn engine_options(stored: HashMap<String, SettingValue>) -> HashMap<String, String> {
    calm(HashMap::new, || {
        schema()
            .into_iter()
            .filter(|d| d.store == Store::Engine && d.key != "ModelLevel" && d.platforms.contains(&IOS))
            .filter_map(|d| {
                let set = here(&d, &stored)?;
                // a stored TopOnNext goes even as its default: without it the engine takes AutoSelect's value for it
                if d.default.as_ref() == Some(&set) && !d.key.ends_with("/TopOnNext") {
                    return None;
                }
                let text = match set {
                    Value::Bool(on) => if on { "True" } else { "False" }.to_string(),
                    Value::Int(n) => n.to_string(),
                    Value::Float(n) => n.to_string(),
                    Value::Text(t) => t,
                };
                Some((d.key.to_string(), text))
            })
            .collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn on(on: bool) -> SettingValue {
        SettingValue::Bool { on }
    }

    fn text(t: &str) -> SettingValue {
        SettingValue::Text { text: t.into() }
    }

    #[test]
    fn a_row_has_what_is_stored_or_the_default_and_the_tables_conditions() {
        let rows = setting_rows(HashMap::new(), vec![]);
        assert_eq!(rows["Prediction"].value, on(true));
        assert_eq!(rows["Prediction"].kind, SettingKind::Switch);
        assert!(!rows["ShuangpinUnpairedSlips"].enabled && !rows["stroke_lift"].shown);
        assert_eq!(rows["clipboard_clear_urls"].value, on(true));
        assert!(!rows.contains_key("voice_key"), "not a setting of iOS");
        let stored = HashMap::from([
            ("Abbreviations".to_string(), on(false)),
            ("key_drawing".to_string(), text("StrokeFilter")),
            ("ModelLevel".to_string(), text("Highest")),
            ("PageSize".to_string(), SettingValue::Int { number: 99 }),
        ]);
        let rows = setting_rows(stored, vec![]);
        assert!(rows["ShuangpinUnpairedSlips"].enabled && rows["stroke_lift"].shown);
        assert_eq!(rows["ModelLevel"].value, text("Auto"), "a later version's value");
        assert_eq!(rows["PageSize"].value, SettingValue::Int { number: 7 });
    }

    #[test]
    fn a_choice_the_iphone_has_no_table_for_is_off() {
        let chosen = |scheme: &str| HashMap::from([("AuxCode".to_string(), text(scheme))]);
        let rows = setting_rows(chosen("Moran"), vec![]);
        assert_eq!((&rows["AuxCode"].value, rows["AuxCodeMode"].shown), (&text("Off"), false));
        assert!(engine_options(chosen("Moran")).is_empty());
        assert!(crate::restore_door::backup_settings(chosen("Moran")).contains("Moran"), "kept for the next backup");
        assert!(!rows["AuxCodeButton"].shown && !rows["AuxCodeDirect"].shown);
        let rows = setting_rows(chosen("Hexing"), vec![]);
        assert!(["AuxCodeButton", "AuxCodeMode", "AuxCodeDirect"].iter().all(|k| rows[*k].shown));
        let bool = |on| SettingValue::Bool { on };
        assert_eq!((&rows["AuxCodeButton"].value, &rows["AuxCodeDirect"].value), (&bool(true), &bool(false)));
        assert_eq!(engine_options(chosen("Hexing")).len(), 1);
    }

    #[test]
    fn the_engine_is_told_what_is_not_its_default() {
        let stored = HashMap::from([
            ("Prediction".to_string(), on(false)),
            ("Emoji".to_string(), on(true)),
            ("Fuzzy/L_N".to_string(), on(true)),
            ("PageSize".to_string(), SettingValue::Int { number: 5 }),
            ("ShuangpinProfile".to_string(), text("MS")),
            ("WubiVersion".to_string(), text("2000")),
            ("ModelLevel".to_string(), text("High")),
            ("popup_on_key_press".to_string(), on(false)),
            ("Wubi/AutoSelect".to_string(), on(false)),
            ("Wubi/TopOnNext".to_string(), on(true)),
        ]);
        let mut told: Vec<(String, String)> = engine_options(stored).into_iter().collect();
        told.sort();
        let expected = [
            ("Fuzzy/L_N", "True"),
            ("PageSize", "5"),
            ("Prediction", "False"),
            ("ShuangpinProfile", "MS"),
            ("Wubi/AutoSelect", "False"),
            ("Wubi/TopOnNext", "True"),
        ];
        assert_eq!(told, expected.map(|(k, v)| (k.to_string(), v.to_string())));
        assert!(setting_keys(true).iter().all(|k| k != "popup_on_key_press"));
        assert!(setting_keys(false).contains(&"popup_on_key_press".to_string()));
    }
}
