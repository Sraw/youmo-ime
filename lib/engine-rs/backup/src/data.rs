//! The backup's JSON items as this phone takes them: the settings it has, the input methods it offers, the favorites.
//! Read straight into what they hold, as the manifest is.

use crate::inspect::SkipReason;
use crate::limits::{ENTRIES, SMALL_BYTES};
use crate::manifest::Few;
use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::json;
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use youmo_settings::schema::{
    Check, Kind, SETTINGS_V, SettingDef, TextRule, Value, WINDOWS, backup_json, find, migrate,
};

/// The `v` of input-methods.json and favorites.json.
const DATA_V: u64 = 1;

/// What of an item is not restored, each by its setting's key or its input method's id.
pub(crate) type Left = Vec<(SkipReason, String)>;

#[derive(Deserialize)]
struct Head {
    v: u64,
}

/// Its `v`, looked at before the rest: a later one may be of another shape.
fn version(bytes: &[u8], known: u64) -> Result<u64, SkipReason> {
    match serde_json::from_slice(bytes) {
        Ok(Head { v }) if v > known => Err(SkipReason::NewerItem),
        Ok(Head { v }) if v > 0 => Ok(v),
        _ => Err(SkipReason::BadItem),
    }
}

fn body<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T, SkipReason> {
    serde_json::from_slice(bytes).map_err(|_| SkipReason::BadItem)
}

/// A setting's value; None for what no setting holds (a list, an object, null).
struct Scalar(Option<Value>);

impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Any;
        impl<'de> Visitor<'de> for Any {
            type Value = Scalar;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a value")
            }

            fn visit_bool<E>(self, b: bool) -> Result<Scalar, E> {
                Ok(Scalar(Some(Value::Bool(b))))
            }

            fn visit_i64<E>(self, n: i64) -> Result<Scalar, E> {
                Ok(Scalar(Some(Value::Int(n))))
            }

            fn visit_u64<E>(self, n: u64) -> Result<Scalar, E> {
                Ok(Scalar(Some(i64::try_from(n).map_or(Value::Float(n as f64), Value::Int))))
            }

            fn visit_f64<E>(self, f: f64) -> Result<Scalar, E> {
                Ok(Scalar(Some(Value::Float(f))))
            }

            fn visit_str<E>(self, s: &str) -> Result<Scalar, E> {
                Ok(Scalar(Some(Value::Text(s.to_owned()))))
            }

            fn visit_unit<E>(self) -> Result<Scalar, E> {
                Ok(Scalar(None))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Scalar, A::Error> {
                while a.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Scalar(None))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Scalar, A::Error> {
                while a.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(Scalar(None))
            }
        }
        d.deserialize_any(Any)
    }
}

/// More than the schema will ever have.
const SETTINGS: usize = 4096;

/// An object's values in its order, refused past [SETTINGS] of them.
struct Values(Vec<(String, Scalar)>);

impl<'de> Deserialize<'de> for Values {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Pairs;
        impl<'de> Visitor<'de> for Pairs {
            type Value = Values;

            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("the settings")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Values, A::Error> {
                let mut out = Vec::new();
                while let Some(e) = a.next_entry()? {
                    if out.len() == SETTINGS {
                        return Err(serde::de::Error::custom("too many"));
                    }
                    out.push(e);
                }
                Ok(Values(out))
            }
        }
        d.deserialize_map(Pairs)
    }
}

#[derive(Deserialize)]
struct SettingsFile {
    values: Values,
}

/// The version of a theme (has light, has dark) the setting `key` is given by `asked` (`#light`, `#dark` or ""), as every
/// app writes it: "" for a theme of one. None where it has not that one.
pub(crate) fn version_for(key: &str, asked: &str, (light, dark): (bool, bool)) -> Option<&'static str> {
    match (asked, light && dark) {
        // one its theme had alone, the other added since
        ("", true) => Some(if key == "light_mode_theme" { "#light" } else { "#dark" }),
        ("#light", true) => Some("#light"),
        ("#dark", true) => Some("#dark"),
        ("", false) => Some(""),
        (_, false) => (if asked == "#light" { light } else { dark }).then_some(""),
        _ => None,
    }
}

/// No choice of the user's: an empty list of the layouts offered, none ever saved; and on Windows the size a phone's window of
/// candidates has by default, its own being the theme's where none is set. `from`: the platform it was saved on.
fn never_saved(d: &SettingDef, v: &Value, platform: &str, from: &str) -> bool {
    match d.key {
        "keyboard_layouts_offered" => matches!(v, Value::Text(t) if t.is_empty()),
        "candidates_window_font_size" => platform == WINDOWS && from != WINDOWS && d.default.as_ref() == Some(v),
        _ => false,
    }
}

/// Whether one the platform does nothing with is left out: a computer keeps it, for the phone its next backup goes to.
fn hidden(d: &SettingDef, platform: &str) -> bool {
    !d.on(platform) && platform != WINDOWS
}

/// The settings of a settings.json of the platform `from` that `platform` has or keeps, by key. `theme`: the value of the theme setting of a key as this
/// phone writes it, None for a theme or a version it has not.
pub(crate) fn settings(
    bytes: &[u8],
    defs: &[SettingDef],
    platform: &str,
    from: &str,
    theme: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<(BTreeMap<&'static str, Value>, Left), SkipReason> {
    read_settings(bytes, defs, platform, Some(from), theme)
}

/// The phone's own settings as a backup has them, each it gives none of at its default. `theme`: a theme setting's
/// value, as this phone writes it, as a backup does.
pub(crate) fn own_settings(
    bytes: &[u8],
    defs: &[SettingDef],
    platform: &str,
    theme: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<(BTreeMap<&'static str, Value>, Left), SkipReason> {
    let (mut out, left) = read_settings(bytes, defs, platform, None, theme)?;
    for d in defs.iter().filter(|d| d.carried() && d.on(platform)) {
        if let Some(v) = &d.default
            && !never_saved(d, v, platform, "")
            && !left.iter().any(|(_, k)| find(defs, k).is_some_and(|l| l.key == d.key))
        {
            out.entry(d.key).or_insert_with(|| v.clone());
        }
    }
    Ok((out, left))
}

// an install's own record an older app's backup has, gone from the schema since: dropped, as [SettingDef::local] is,
// not left as a later app's setting
const RETIRED: &[&str] = &["stroke_page_hint_shown"];

fn read_settings(
    bytes: &[u8],
    defs: &[SettingDef],
    platform: &str,
    from: Option<&str>,
    theme: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<(BTreeMap<&'static str, Value>, Left), SkipReason> {
    let v = version(bytes, u64::from(SETTINGS_V))?;
    let SettingsFile { values: Values(read) } = body(bytes)?;
    let mut none = Vec::new();
    let mut values = Vec::new();
    for (key, Scalar(value)) in read {
        match value {
            Some(v) => values.push((key, v)),
            None => none.push(key),
        }
    }
    let values = u32::try_from(v).ok().and_then(|v| migrate(v, values)).ok_or(SkipReason::BadItem)?;
    // the phone's own theme may have any name
    let accept = |d: &SettingDef, v: &Value| match (v, &d.kind) {
        (Value::Text(_), Kind::Text(TextRule::Checked(Check::ThemeRef))) if from.is_none() => Some(v.clone()),
        _ => d.kind.accept(v),
    };
    let (mut out, mut left) = (BTreeMap::new(), Left::new());
    // the key it has now over one it had
    let now: HashSet<&str> = values.iter().map(|(k, _)| k.as_str()).collect();
    for (key, value) in values.iter().map(|(k, v)| (k, Some(v))).chain(none.iter().map(|k| (k, None))) {
        let reason = match find(defs, key) {
            // an earlier app's, this install's own since
            Some(d) if d.local => continue,
            Some(d) if d.key != key && now.contains(d.key) => continue,
            Some(d) if d.carried() && hidden(d, platform) => SkipReason::SettingHidden,
            Some(d) if d.carried() => match (value.and_then(|v| accept(d, v)), &d.kind) {
                (None, _) => SkipReason::BadValue,
                (Some(Value::Text(t)), Kind::Text(TextRule::Checked(Check::ThemeRef))) => match theme(d.key, &t) {
                    Some(t) => {
                        out.insert(d.key, Value::Text(t));
                        continue;
                    }
                    None => SkipReason::ThemeMissing,
                },
                (Some(v), _) if never_saved(d, &v, platform, from.unwrap_or(platform)) => continue,
                (Some(v), _) => {
                    out.insert(d.key, v);
                    continue;
                }
            },
            None if RETIRED.contains(&key.as_str()) => continue,
            _ => SkipReason::UnknownSetting,
        };
        left.push((reason, key.clone()));
    }
    Ok((out, left))
}

/// A settings.json, the same bytes for the same values whoever wrote them.
pub(crate) fn settings_json(values: &BTreeMap<&'static str, Value>) -> String {
    let values: Vec<String> = values.iter().map(|(k, v)| format!("\"{k}\":{}", backup_json(v))).collect();
    format!("{{\"v\":{SETTINGS_V},\"values\":{{{}}}}}\n", values.join(","))
}

#[derive(Deserialize)]
struct InputMethodsFile {
    enabled: Few<String>,
    offered: Few<String>,
    #[serde(default)]
    all: Vec<String>,
}

/// The input methods in use, in their order, and all a phone has.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct InputMethods {
    pub enabled: Vec<String>,
    offered: Vec<String>,
    /// Told to a desktop alone: those in use where the backup was made, the desktop's or not.
    all: Vec<String>,
}

impl InputMethods {
    pub(crate) fn read(bytes: &[u8]) -> Result<InputMethods, SkipReason> {
        version(bytes, DATA_V)?;
        match body(bytes)? {
            InputMethodsFile { enabled: Few(Some(enabled)), offered: Few(Some(offered)), all } => {
                Ok(InputMethods { enabled, offered, all })
            }
            _ => Err(SkipReason::BadItem),
        }
    }

    /// Those in use that `here`, the phone's, has not are dropped; `keeps`: told of all the same, to go back to a phone.
    pub(crate) fn only(&mut self, here: &[String], keeps: bool) -> Left {
        self.all = if keeps { self.enabled.clone() } else { Vec::new() };
        let (on, off) = std::mem::take(&mut self.enabled).into_iter().partition(|i| here.contains(i));
        self.enabled = on;
        Vec::into_iter(off).map(|i| (SkipReason::NotOnThisPlatform, i)).collect()
    }

    /// These in use, then the phone's that their writer had none of; none at all, the phone's as they are.
    pub(crate) fn merged(self, phone: InputMethods) -> InputMethods {
        let offered: HashSet<String> = self.offered.into_iter().collect();
        let own = phone.enabled.iter().filter(|i| !offered.contains(*i)).cloned();
        let mut seen = HashSet::new();
        let mut enabled: Vec<String> = self.enabled.into_iter().chain(own).collect();
        enabled.retain(|i| seen.insert(i.clone()));
        let enabled = if enabled.is_empty() { phone.enabled } else { enabled };
        InputMethods { enabled, offered: phone.offered, all: self.all }
    }

    pub(crate) fn json(&self) -> String {
        let mut json = json!({"v": DATA_V, "enabled": self.enabled, "offered": self.offered});
        if !self.all.is_empty() {
            json["all"] = json!(self.all);
        }
        format!("{json}\n")
    }
}

/// The input methods a desktop's backup has in use, for a phone: `all` were in use where the last restore came from,
/// of which it has those `offered` and took `took`. With `now` still `took` they are `all` again, else `now` in the
/// places of those offered.
pub fn sent_home(now: &[String], took: &[String], all: &[String], offered: &[String]) -> Vec<String> {
    if now == took {
        return all.to_vec();
    }
    let mut left = now.iter();
    let mut out: Vec<String> =
        all.iter().filter_map(|i| if offered.contains(i) { left.next() } else { Some(i) }).cloned().collect();
    out.extend(left.cloned());
    out
}

#[derive(Deserialize)]
struct FavoritesFile {
    items: Few<FavoriteItem>,
}

#[derive(Deserialize)]
struct FavoriteItem {
    #[serde(rename = "text")]
    _text: String,
    #[serde(rename = "time")]
    _time: i64,
}

/// One of the clipboard's favorites.
#[derive(Clone, Debug)]
pub struct Favorite {
    pub text: String,
    pub time: i64,
    /// marked so by the app it was copied in: in no backup
    pub sensitive: bool,
}

/// The favorites.json of those not sensitive, each text once, the latest first; how many it has, and of how many: past
/// what a reader takes the oldest are left out.
pub(crate) fn favorites_json(mut all: Vec<Favorite>) -> (String, u64, u64) {
    let hidden: HashSet<String> = all.iter().filter(|f| f.sensitive).map(|f| f.text.clone()).collect();
    all.retain(|f| !hidden.contains(&f.text));
    all.sort_by(|a, b| (b.time, &a.text).cmp(&(a.time, &b.text)));
    let mut seen = HashSet::new();
    all.retain(|f| seen.insert(f.text.clone()));
    let mut items: Vec<String> = Vec::new();
    let mut bytes = 64;
    for f in &all {
        let item = json!({"text": f.text, "time": f.time}).to_string();
        bytes += item.len() as u64 + 1;
        if bytes > SMALL_BYTES || items.len() as u64 + 1 == ENTRIES {
            break;
        }
        items.push(item);
    }
    let n = items.len() as u64;
    (format!("{{\"v\":{DATA_V},\"items\":[{}]}}\n", items.join(",")), n, all.len() as u64)
}

/// How many a favorites.json has.
pub(crate) fn favorites(bytes: &[u8]) -> Result<u64, SkipReason> {
    version(bytes, DATA_V)?;
    let FavoritesFile { items: Few(items) } = body(bytes)?;
    items.map(|i| i.len() as u64).ok_or(SkipReason::BadItem)
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_settings::schema::{IOS, OHOS, Store, schema};

    fn take(json: &str, platform: &str) -> Result<(String, Vec<(SkipReason, String)>), SkipReason> {
        let theme = |_: &str, t: &str| (t != "gone").then(|| t.to_owned());
        settings(json.as_bytes(), &schema(), platform, "android", &theme).map(|(v, left)| (settings_json(&v), left))
    }

    fn one(key: &str, value: &str) -> (String, Vec<(SkipReason, String)>) {
        take(&format!("{{\"v\":1,\"values\":{{\"{key}\":{value}}}}}"), "android").unwrap()
    }

    #[test]
    fn every_setting_takes_its_default_and_no_value_of_another_kind_or_range() {
        for d in schema().iter().filter(|d| d.carried()) {
            let mut bad = vec!["null".to_owned(), "[1]".into(), "{\"a\":1}".into()];
            match &d.kind {
                Kind::Bool => bad.extend(["1".into(), "\"true\"".into()]),
                Kind::Int { min, max, step } => {
                    bad.extend([format!("{min}.5"), (i128::from(*min) - 1).to_string(), "\"1\"".into()]);
                    bad.extend([(i128::from(*max) + i128::from(*step)).to_string(), "18446744073709551615".into()]);
                    if *step > 1 {
                        bad.push((min + 1).to_string());
                    }
                    assert_eq!(one(d.key, &format!("{min}.0")), one(d.key, &min.to_string()), "{}", d.key);
                }
                Kind::Float { min, max } => bad.extend([(min - 1.0).to_string(), (max + 1.0).to_string()]),
                Kind::Text(TextRule::Free) => bad.extend(["1".into(), format!("\"{}\"", "x".repeat(4097))]),
                Kind::Text(TextRule::Long) => bad.extend(["1".into(), format!("\"{}\"", "x".repeat(16385))]),
                Kind::Text(_) | Kind::Choice(_) => bad.extend(["1".into(), "\"No Such\"".into()]),
            }
            for b in bad {
                let (json, left) = one(d.key, &b);
                assert_eq!(left, [(SkipReason::BadValue, d.key.to_owned())], "{b:.60}");
                assert_eq!(json, "{\"v\":1,\"values\":{}}\n");
            }
            let default = backup_json(d.default.as_ref().unwrap());
            let (json, left) = one(d.key, &default);
            assert!(left.is_empty(), "{left:?}");
            if d.key == "keyboard_layouts_offered" {
                assert_eq!(json, "{\"v\":1,\"values\":{}}\n", "the phone's list stays");
                continue;
            }
            assert_eq!(json, format!("{{\"v\":1,\"values\":{{\"{}\":{default}}}}}\n", d.key));
            assert_eq!(take(&json, "android").unwrap().0, json, "written again as it was");
        }
    }

    #[test]
    fn what_this_phone_has_no_setting_for_is_left() {
        let json = r#"{"later":{},"v":1,"values":{"later_key":"x","keyboard_height_level":"x","handwriting_pause":"Fast",
            "pid":7,"first_run":true,"stroke_page_hint_shown":1,"floating_portrait_x":0.30000001192092896,"light_mode_theme":"gone",
            "dark_mode_theme":"pixel#dark"}}"#;
        let (values, left) = take(json, IOS).unwrap();
        assert_eq!(
            values, "{\"v\":1,\"values\":{\"dark_mode_theme\":\"pixel#dark\",\"floating_portrait_x\":0.3}}\n",
            "an install's own record is never restored"
        );
        let left: Vec<_> = left.iter().map(|(r, k)| (*r, k.as_str())).collect();
        assert_eq!(
            left,
            [
                (SkipReason::UnknownSetting, "later_key"),
                (SkipReason::UnknownSetting, "keyboard_height_level"),
                (SkipReason::SettingHidden, "handwriting_pause"),
                (SkipReason::ThemeMissing, "light_mode_theme"),
            ]
        );
        assert!(take(json, OHOS).unwrap().0.contains("\"handwriting_pause\":\"Fast\""));
    }

    #[test]
    fn a_computer_keeps_a_phones_settings_and_gives_them_back() {
        let json = r#"{"v":1,"values":{"keyboard_long_press_delay":450,"PageSize":5,"haptic_on_keypress":"loud",
            "candidates_window_font_size":20,"dark_mode_theme":"gone","later_key":1}}"#;
        let (values, left) = take(json, WINDOWS).unwrap();
        assert_eq!(values, "{\"v\":1,\"values\":{\"PageSize\":5,\"keyboard_long_press_delay\":450}}\n");
        let left: Vec<_> = left.iter().map(|(_, k)| k.as_str()).collect();
        assert_eq!(left, ["haptic_on_keypress", "dark_mode_theme", "later_key"]);
        let own = |json: &str| {
            let (v, left) = own_settings(json.as_bytes(), &schema(), WINDOWS, &|_, t| Some(t.to_owned())).unwrap();
            assert!(left.is_empty(), "{left:?}");
            v
        };
        let back = own(&values);
        assert_eq!(back.get("keyboard_long_press_delay"), Some(&Value::Int(450)));
        assert_eq!(back.get("PageSize"), Some(&Value::Int(5)));
        assert_eq!(back.get("Prediction"), Some(&Value::Bool(true)), "its own at their defaults");
        assert!(!back.contains_key("swipe_up") && !back.contains_key("candidates_window_font_size"));
        assert_eq!(
            own(r#"{"v":1,"values":{"candidates_window_font_size":20}}"#).get("candidates_window_font_size"),
            Some(&Value::Int(20)),
            "chosen on this computer, though it is a phone's default"
        );
        let (theirs, _) = settings(json.as_bytes(), &schema(), WINDOWS, WINDOWS, &|_, _| None).unwrap();
        assert_eq!(theirs.get("candidates_window_font_size"), Some(&Value::Int(20)));
    }

    #[test]
    fn a_renamed_settings_old_key_is_read_unless_the_new_one_is_there() {
        let mut defs = schema();
        let at = defs.iter().position(|d| d.carried() && d.kind == Kind::Bool && d.store == Store::App).unwrap();
        defs[at].renamed_from = &["old_key"];
        let key = defs[at].key;
        let read = |json: String| settings(json.as_bytes(), &defs, "android", "android", &|_, _| None).unwrap();
        for b in [true, false] {
            let expected = (BTreeMap::from([(key, Value::Bool(b))]), vec![]);
            assert_eq!(read(format!("{{\"v\":1,\"values\":{{\"old_key\":{b}}}}}")), expected);
            for both in [format!("\"old_key\":{},\"{key}\":{b}", !b), format!("\"{key}\":{b},\"old_key\":{}", !b)] {
                assert_eq!(read(format!("{{\"v\":1,\"values\":{{{both}}}}}")), expected);
            }
        }
    }

    #[test]
    fn a_file_that_is_not_one_is_left_whole() {
        let many: Vec<String> = (0..=SETTINGS).map(|i| format!("\"k{i}\":1")).collect();
        let many = format!("{{\"v\":1,\"values\":{{{}}}}}", many.join(","));
        for bad in ["", "[]", "{}", r#"{"v":0,"values":{}}"#, r#"{"v":1}"#, r#"{"v":1,"values":[]}"#, &many] {
            assert_eq!(take(bad, IOS).err(), Some(SkipReason::BadItem), "{bad:.40}");
        }
        assert_eq!(take(r#"{"v":2,"values":7}"#, IOS).err(), Some(SkipReason::NewerItem));
        for bad in ["{}", r#"{"v":1,"enabled":["a"]}"#, r#"{"v":1,"enabled":[1],"offered":[]}"#] {
            assert_eq!(InputMethods::read(bad.as_bytes()), Err(SkipReason::BadItem), "{bad}");
        }
        assert_eq!(InputMethods::read(br#"{"v":2}"#), Err(SkipReason::NewerItem));
        assert_eq!(favorites(r#"{"v":1,"items":[{"text":"字","time":1},{"text":"","time":0}]}"#.as_bytes()), Ok(2));
        assert_eq!(favorites(br#"{"v":1,"items":[{"text":1,"time":1}]}"#), Err(SkipReason::BadItem));
        assert_eq!(favorites(br#"{"v":2}"#), Err(SkipReason::NewerItem));
    }

    #[test]
    fn input_methods_are_the_backups_then_the_phones_its_writer_lacked() {
        let ims = |enabled: &[&str], offered: &[&str]| InputMethods {
            enabled: enabled.iter().map(|s| s.to_string()).collect(),
            offered: offered.iter().map(|s| s.to_string()).collect(),
            all: Vec::new(),
        };
        let here = ["pinyin", "wubi98", "stroke", "en"];
        for (backup, offered, phone, merged) in [
            // the backup's order; one the writer had off is off here
            (&["en", "pinyin"][..], &["pinyin", "en", "stroke"][..], &["pinyin", "stroke"][..], &["en", "pinyin"][..]),
            // the phone's own, its writer had none of
            (&["pinyin"], &["pinyin"], &["wubi98", "pinyin", "en"], &["pinyin", "wubi98", "en"]),
            // one the phone has not
            (&["cangjie", "en", "en"], &["cangjie", "en"], &["en"], &["en"]),
            // none left: the phone's stay
            (&["cangjie"], &["cangjie", "en", "pinyin"], &["pinyin", "en"], &["pinyin", "en"]),
        ] {
            let mut b = InputMethods::read(ims(backup, offered).json().as_bytes()).unwrap();
            let left = b.only(&here.map(str::to_owned), false);
            assert_eq!(left.len(), usize::from(backup.contains(&"cangjie")));
            assert_eq!(b.merged(ims(phone, &here)), ims(merged, &here));
            // a desktop is told what there was, too, and no phone is, whatever a backup says
            let mut b = InputMethods::read(ims(backup, offered).json().as_bytes()).unwrap();
            b.only(&here.map(str::to_owned), true);
            let mut told = InputMethods::read(b.merged(ims(phone, &here)).json().as_bytes()).unwrap();
            assert_eq!((&told.all, &told.enabled), (&ims(backup, &[]).enabled, &ims(merged, &[]).enabled));
            told.only(&here.map(str::to_owned), false);
            assert!(told.all.is_empty() && !told.json().contains("all"));
        }
    }

    #[test]
    fn a_phones_input_methods_go_home_in_their_places() {
        let list = |s: &str| -> Vec<String> { s.split_whitespace().map(str::to_owned).collect() };
        let (all, took, here) = ("stroke shuangpin t9 en", "shuangpin en", "pinyin shuangpin wubi en");
        for (now, goes) in [
            (took, all),
            ("en shuangpin", "stroke en t9 shuangpin"),
            ("wubi shuangpin en", "stroke wubi t9 shuangpin en"),
            ("shuangpin", "stroke shuangpin t9"),
            ("pinyin", "stroke pinyin t9"),
        ] {
            assert_eq!(sent_home(&list(now), &list(took), &list(all), &list(here)), list(goes), "{now}");
        }
        // none of the phone's are here: the desktop's own stood in, and stay here while nothing changes
        assert_eq!(sent_home(&list("pinyin"), &list("pinyin"), &list("stroke t9"), &list(here)), list("stroke t9"));
        assert_eq!(sent_home(&list("wubi"), &list("pinyin"), &list("stroke t9"), &list(here)), list("stroke t9 wubi"));
    }
}
