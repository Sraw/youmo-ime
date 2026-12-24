//! What 备份与恢复 asks of the engine besides the backup crate's own calls: the settings in a backup's form and back,
//! the learning held while files are put in place, and the engine's own part of a restore and of an undo.

use crate::settings_door::SettingValue;
use crate::{Keyboard, TypingError, failed};
use serde_json::{Map, Value, json};
use std::collections::HashMap;
use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use youmo_kept::files::Kept;
use youmo_settings::schema::{IOS, SETTINGS_V, SettingDef, schema};
use youmo_typist::typist::{OpenError, lock_user_dir};
use youmo_typist::word_files::MAX_WORDS;

/// An undo's alone: what was stored, put back as it was and where it was none, none again.
const WAS: &str = "was";

/// What to store, what to take away.
#[derive(Debug, PartialEq, uniffi::Record)]
pub struct SettingsChange {
    pub puts: HashMap<String, SettingValue>,
    pub removes: Vec<String>,
}

fn carried() -> impl Iterator<Item = SettingDef> {
    schema().into_iter().filter(|d| d.carried() && d.platforms.contains(&IOS))
}

fn json_of(v: &SettingValue) -> Value {
    match v {
        SettingValue::Bool { on } => json!(on),
        SettingValue::Int { number } => json!(number),
        SettingValue::Float { number } => json!(number),
        SettingValue::Text { text } => json!(text),
    }
}

fn value_of(v: &Value) -> Option<SettingValue> {
    Some(match v {
        Value::Bool(on) => SettingValue::Bool { on: *on },
        Value::String(text) => SettingValue::Text { text: text.clone() },
        Value::Number(n) => match n.as_i64() {
            Some(number) => SettingValue::Int { number },
            None => SettingValue::Float { number: n.as_f64()? },
        },
        _ => return None,
    })
}

// not its text: it holds the user's values
fn unread<E>(_: E) -> TypingError {
    failed("the restored settings do not read".to_string())
}

/// What is [stored] as a backup's `settings.json`, for an export and for an undo.
#[uniffi::export]
pub fn backup_settings(stored: HashMap<String, SettingValue>) -> String {
    let (mut values, mut was) = (Map::new(), Map::new());
    for d in carried() {
        let Some(v) = stored.get(d.key) else { continue };
        was.insert(d.key.into(), json_of(v));
        // one no backup may have as it is: the export leaves it out and says so, rather than putting the default in it
        values.insert(d.key.into(), d.kind.accept(&v.value()).map_or_else(|| json_of(v), |v| json_of(&v.into())));
    }
    json!({"v": SETTINGS_V, "values": values, WAS: was}).to_string()
}

/// What a restore or an undo has to store of [json], a `settings` step's.
#[uniffi::export]
pub fn restored_settings(json: String) -> Result<SettingsChange, TypingError> {
    let root: Value = serde_json::from_str(&json).map_err(unread)?;
    let undo = root.get(WAS).is_some();
    let values = root[if undo { WAS } else { "values" }].as_object().ok_or(()).map_err(unread)?;
    let mut out = SettingsChange { puts: HashMap::new(), removes: Vec::new() };
    for d in carried() {
        match values.get(d.key).and_then(value_of) {
            Some(v) if undo => _ = out.puts.insert(d.key.into(), v),
            Some(v) => {
                if let Some(v) = d.kind.accept(&v.value()) {
                    out.puts.insert(d.key.into(), v.into());
                }
            }
            None if undo => out.removes.push(d.key.into()),
            None => {}
        }
    }
    Ok(out)
}

/// `youmo_backup::Undone`.
#[derive(uniffi::Record, Debug, Default, PartialEq)]
pub struct RestoredUndone {
    /// A command's or a button's key each, or `space:` and the long press's value.
    pub commands: Vec<String>,
    /// Whose keyboard does them: a preview's platform.
    pub works_on: String,
}

/// What a restore brought that this keyboard does not do, [json] its `settings` step's, [from] the preview's platform,
/// [layouts] where the user's are, [buttons] the bar's here.
#[uniffi::export]
pub fn restored_undone(json: String, from: String, layouts: String, buttons: Vec<String>) -> RestoredUndone {
    let does = youmo_backup::Does { commands: &crate::touch_door::DONE, buttons: &buttons, space: &[] };
    let u = youmo_backup::undone(&json, &from, layouts.as_ref(), &does);
    RestoredUndone { commands: u.commands, works_on: u.works_on.into() }
}

/// The input methods as a backup's `input-methods.json`: [enabled] in order of all this app has ([offered]), [stored]
/// the setting they are kept in.
#[uniffi::export]
pub fn backup_methods(stored: Option<String>, enabled: Vec<String>, offered: Vec<String>) -> String {
    json!({"v": 1, "enabled": enabled, "offered": offered, WAS: stored}).to_string()
}

/// What to store of [json], an `input-methods` step's; nil: nothing, as it was.
#[uniffi::export]
pub fn restored_methods(json: String) -> Result<Option<String>, TypingError> {
    let root: Value = serde_json::from_str(&json).map_err(unread)?;
    match root.get(WAS) {
        Some(Value::Null) => Ok(None),
        Some(Value::String(was)) => Ok(Some(was.clone())),
        Some(_) => Err(unread(())),
        None if root["enabled"].is_array() => Ok(Some(root["enabled"].to_string())),
        None => Err(unread(())),
    }
}

/// What a restore's files take the place of, kept from either process while it puts them in place: the learning from
/// any engine, 快速输入's and the clipboard's files from a change (their `.lock`s, as HarmonyOS's `LearningHold`).
#[derive(uniffi::Object)]
pub struct StoreHold(Mutex<Option<[File; 3]>>);

#[uniffi::export]
impl StoreHold {
    /// [dir]: the learning's directory, in the App Group; Busy where its engine does not let go within [wait_ms], or a
    /// change to the phrases or the clipboard goes on.
    #[uniffi::constructor]
    pub fn new(dir: String, wait_ms: u32) -> Result<Arc<Self>, TypingError> {
        let dir = Path::new(&dir);
        let learning = match lock_user_dir(dir, Duration::from_millis(u64::from(wait_ms))) {
            Ok(Some(file)) => file,
            Ok(None) => return Err(failed("the learning's lock cannot be taken".to_string())),
            Err(OpenError::Busy) => return Err(TypingError::Busy),
            Err(OpenError::Failed(m)) => return Err(failed(m)),
        };
        let group = dir.parent().unwrap_or(dir);
        let kept = |name: &str| match Kept::new(group.join(name)).hold() {
            Err(e) if e.kind() == ErrorKind::WouldBlock => Err(TypingError::Busy),
            held => held.map_err(|e| failed(e.to_string())),
        };
        let held = [learning, kept("host/data/quickphrase.d")?, kept("clipboard")?];
        Ok(Arc::new(StoreHold(Mutex::new(Some(held)))))
    }

    pub fn release(&self) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take();
    }
}

#[uniffi::export]
impl Keyboard {
    /// The learning as before the last restore, an undo's `learning` step.
    pub fn revert_learning(&self) -> Result<(), TypingError> {
        self.typist().revert_words().map_err(failed)
    }

    /// After an open on [user_dir] that merged a restore: its imported words past what the keyboard's memory holds taken
    /// back, how many.
    pub fn trim_restored(&self, user_dir: String) -> Result<u64, TypingError> {
        self.typist().trim_restored(Path::new(&user_dir), MAX_WORDS).map_err(failed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> SettingValue {
        SettingValue::Text { text: t.into() }
    }

    fn stored() -> HashMap<String, SettingValue> {
        HashMap::from([
            ("Prediction".into(), SettingValue::Bool { on: false }),
            ("keyboard_long_press_delay".into(), SettingValue::Int { number: 450 }),
            ("ModelLevel".into(), text("Highest")),
            ("dark_mode_theme".into(), text("user:mint#dark")),
            ("later".into(), SettingValue::Int { number: 7 }),
        ])
    }

    // left out here, the backup would have the setting's default, which a restore puts over what the user has
    // @Uat("ST-493")
    #[test]
    fn a_value_no_backup_may_have_is_handed_on_for_it_to_refuse() {
        let root: Value = serde_json::from_str(&backup_settings(stored())).unwrap();
        let expected = json!({"Prediction": false, "keyboard_long_press_delay": 450, "ModelLevel": "Highest",
            "dark_mode_theme": "user:mint#dark"});
        assert_eq!(root["values"], expected);
    }

    #[test]
    fn a_restore_stores_the_backups_and_leaves_the_others() {
        let json = r#"{"v":1,"values":{"Prediction":true,"ModelLevel":"Low","PageSize":"x","later":1}}"#;
        let change = restored_settings(json.into()).unwrap();
        let puts =
            HashMap::from([("Prediction".into(), SettingValue::Bool { on: true }), ("ModelLevel".into(), text("Low"))]);
        assert_eq!(change, SettingsChange { puts, removes: vec![] });
        assert!(restored_settings("{".into()).is_err() && restored_settings("{}".into()).is_err());
    }

    #[test]
    fn an_undo_stores_what_was_and_takes_the_others_away() {
        let mut was = stored();
        let change = restored_settings(backup_settings(was.clone())).unwrap();
        was.remove("later");
        assert_eq!(change.puts, was, "a value this version does not know among them");
        assert!(change.removes.contains(&"PageSize".to_string()));
        assert!(!change.removes.iter().any(|k| was.contains_key(k) || k == "later"));
    }

    #[test]
    fn the_input_methods_are_the_backups_or_as_they_were() {
        let all = || vec!["a".to_string(), "b".into()];
        let undo =
            |stored: Option<&str>| restored_methods(backup_methods(stored.map(Into::into), all(), all())).unwrap();
        assert_eq!(undo(None), None);
        assert_eq!(undo(Some("[later]")).as_deref(), Some("[later]"));
        let restored = restored_methods(r#"{"v":1,"enabled":["b","a"],"offered":[]}"#.into()).unwrap();
        assert_eq!(restored.as_deref(), Some(r#"["b","a"]"#));
        assert!(restored_methods("{}".into()).is_err());
    }

    #[test]
    fn the_learning_held_is_no_engines() {
        let dir = youmo_pack::testing::scratch("store-hold").join("engine");
        let dir = || dir.to_string_lossy().into_owned();
        let hold = StoreHold::new(dir(), 0).unwrap();
        assert!(matches!(StoreHold::new(dir(), 0), Err(TypingError::Busy)));
        hold.release();
        assert!(StoreHold::new(dir(), 0).is_ok());
    }

    #[test]
    fn a_change_to_the_phrases_or_the_clipboard_holds_a_restore_off() {
        let group = youmo_pack::testing::scratch("store-hold-kept");
        let dir = group.join("engine").to_string_lossy().into_owned();
        for name in ["host/data/quickphrase.d", "clipboard"] {
            let changing = Kept::new(group.join(name)).hold().unwrap();
            assert!(matches!(StoreHold::new(dir.clone(), 0), Err(TypingError::Busy)), "{name}");
            drop(changing);
            StoreHold::new(dir.clone(), 0).unwrap().release();
        }
    }
}
