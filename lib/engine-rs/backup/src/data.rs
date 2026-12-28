//! The backup's JSON items as this phone takes them: the settings it has, the input methods it offers, the favorites.
//! Read straight into what they hold, as the manifest is.

use crate::inspect::{Platform, SkipReason};
use crate::limits::{ENTRIES, SMALL_BYTES};
use crate::manifest::Few;
use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use youmo_board::clip_folders::merged;
use youmo_board::renamed_keys;
use youmo_engine::runtime::im::{ENGLISH, INSTALLED};
use youmo_host::quickphrase_book::files::clip_folder;
use youmo_settings::schema::{
    Check, Kind, LONG_TEXT_MAX, SETTINGS_V, SettingDef, TextRule, Value, backup_json, find, migrate,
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

/// The version of a theme (has light, has dark) the setting `key` is given by `asked` (`#light`, `#dark` or ""), as
/// every app writes it: "" for a theme of one, which is shown whichever is asked. None for any other word asked.
pub(crate) fn version_for(key: &str, asked: &str, (light, dark): (bool, bool)) -> Option<&'static str> {
    match (asked, light && dark) {
        // one its theme had alone, the other added since
        ("", true) => Some(if key == "light_mode_theme" { "#light" } else { "#dark" }),
        ("#light", true) => Some("#light"),
        ("#dark", true) => Some("#dark"),
        (_, false) => Some(""),
        _ => None,
    }
}

/// An empty list of the layouts offered is none ever saved, no choice of the user's.
fn never_saved(d: &SettingDef, v: &Value) -> bool {
    d.key == "keyboard_layouts_offered" && matches!(v, Value::Text(t) if t.is_empty())
}

const TABLE_KEYBOARDS: [&str; 5] =
    ["wubi_keyboard", "cangjie_keyboard", "ziranma_keyboard", "erbi_keyboard", "wubipinyin_keyboard"];

/// A backup that says what the tables are typed on says it of each: a table it has no keyboard of its own for (none in
/// one of 0.8.0) is on the tables' one there, whatever this phone had chosen for it.
pub(crate) fn settle_tables(values: &mut BTreeMap<&'static str, Value>) {
    if !values.contains_key("table_keyboard_layout") && !TABLE_KEYBOARDS.iter().any(|k| values.contains_key(k)) {
        return;
    }
    for key in TABLE_KEYBOARDS {
        values.entry(key).or_insert_with(|| Value::Text(String::new()));
    }
}

/// A theme a backup names without its `_kept` is one an app before 0.8.1 chose, whatever this phone's own was; the
/// `_kept` of one not restored would be taken for this phone's own theme's. One named with no version is of one alone, and
/// follows the system should it get two.
pub(crate) fn settle_themes(values: &mut BTreeMap<&'static str, Value>) {
    for (key, kept) in [
        ("light_mode_theme", "light_mode_theme_kept"),
        ("dark_mode_theme", "dark_mode_theme_kept"),
        ("normal_mode_theme", "normal_mode_theme_kept"),
    ] {
        match values.get(key) {
            Some(Value::Text(t)) if t.ends_with("#light") || t.ends_with("#dark") => {
                values.entry(kept).or_insert(Value::Bool(false));
            }
            Some(_) => {
                values.insert(kept, Value::Bool(false));
            }
            None => {
                values.remove(kept);
            }
        }
    }
}

/// The settings of a settings.json that `platform` has, by key. `theme`: the value of the theme setting of a key as
/// this phone writes it, None for a theme or a version it has not.
pub(crate) fn settings(
    bytes: &[u8],
    defs: &[SettingDef],
    platform: &str,
    theme: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<(BTreeMap<&'static str, Value>, Left), SkipReason> {
    read_settings(bytes, defs, platform, false, theme)
}

/// The changed keys of 乱序17 and 笔画, as the backup of `from` means them: Android's of before those had keys of their own
/// typed with the 26 and the nine keys' and has them copied; no other platform ever copied them, so theirs is marked and
/// Android's next start copies nothing. [to]: the platform that stores them, the writer of a backup at an export.
pub(crate) fn settle_keys(values: &mut BTreeMap<&'static str, Value>, from: &str, to: Platform) {
    type Turn = fn(&str) -> Option<String>;
    let android = from == Platform::Android.name();
    let lists: Turn = if android { renamed_keys::lists_copied } else { renamed_keys::lists_as_they_are };
    let swipes: Turn = if android { renamed_keys::swipes_copied } else { renamed_keys::swipes_as_they_are };
    for (key, turn) in [("key_lists", lists), ("key_swipes", swipes)] {
        if let Some(Value::Text(t)) = values.get_mut(key)
            // past it a backup's reader takes no setting; Android's store has no such limit, and its start would copy a
            // text left without the marks, which is longer still
            && let Some(new) = turn(t).filter(|n| to == Platform::Android || n.len() <= LONG_TEXT_MAX)
        {
            *t = new;
        }
    }
}

/// A settings.json's text setting as it is there; None for one not there or a file that does not read.
pub(crate) fn text_of(bytes: &[u8], key: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_slice(bytes).ok()?;
    Some(v.get("values")?.get(key)?.as_str()?.to_owned())
}

/// The phone's own settings as a backup has them, each it gives none of at its default. `theme`: a theme setting's
/// value, as this phone writes it, as a backup does.
pub(crate) fn own_settings(
    bytes: &[u8],
    defs: &[SettingDef],
    platform: &str,
    theme: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<(BTreeMap<&'static str, Value>, Left), SkipReason> {
    let (mut out, left) = read_settings(bytes, defs, platform, true, theme)?;
    for d in defs.iter().filter(|d| d.carried() && d.platforms.contains(&platform)) {
        if let Some(v) = &d.default
            && !never_saved(d, v)
            && !left.iter().any(|(_, k)| find(defs, k).is_some_and(|l| l.key == d.key))
        {
            out.entry(d.key).or_insert_with(|| v.clone());
        }
    }
    Ok((out, left))
}

// an install's own record or a setting an older app's backup has, gone from the schema since: dropped, as
// [SettingDef::local] is, not left as a later app's setting (calculation_replaces_sum: both of the sum's results
// offered; */OfferWords: the tables and strokes learn their words unasked)
const RETIRED: &[&str] = &[
    "stroke_page_hint_shown",
    "scheme_retired_told",
    "scheme_retired_unseen",
    "calculation_replaces_sum",
    "Wubi/OfferWords",
    "Cangjie/OfferWords",
    "Ziranma/OfferWords",
    "Erbi/OfferWords",
    "WubiPinyin/OfferWords",
    "Stroke/OfferWords",
];

fn read_settings(
    bytes: &[u8],
    defs: &[SettingDef],
    platform: &str,
    own: bool,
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
        (Value::Text(_), Kind::Text(TextRule::Checked(Check::ThemeRef))) if own => Some(v.clone()),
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
            Some(d) if d.carried() && !d.platforms.contains(&platform) => SkipReason::SettingHidden,
            Some(d) if d.carried() => match (value.and_then(|v| accept(d, v)), &d.kind) {
                (None, _) => SkipReason::BadValue,
                (Some(Value::Text(t)), Kind::Text(TextRule::Checked(Check::ThemeRef))) => match theme(d.key, &t) {
                    Some(t) => {
                        out.insert(d.key, Value::Text(t));
                        continue;
                    }
                    None => SkipReason::ThemeMissing,
                },
                (Some(v), _) if never_saved(d, &v) => continue,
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

/// What goes with the quick phrases: the built-in tables turned off, and `mine.used` as it is.
#[derive(Deserialize)]
pub(crate) struct QuickPhraseState {
    off: Few<String>,
    #[serde(default)]
    pub used: Option<String>,
}

impl QuickPhraseState {
    pub fn read(bytes: &[u8]) -> Result<QuickPhraseState, SkipReason> {
        version(bytes, DATA_V)?;
        body(bytes)
    }

    pub fn is_off(&self, table: &str) -> bool {
        self.off.0.iter().flatten().any(|t| t == table)
    }
}

pub(crate) fn quick_phrase_state_json(off: &[&str], used: Option<&str>) -> String {
    let mut o = serde_json::Map::from_iter([("v".to_owned(), DATA_V.into()), ("off".to_owned(), off.into())]);
    o.extend(used.map(|u| ("used".to_owned(), u.into())));
    format!("{}\n", serde_json::Value::Object(o))
}

/// Those a restore leaves in use: the backup's, then the phone's others: none the user put there is taken away. A phone's
/// list still as installed nobody chose, and it gives way to one that types Chinese.
pub fn merged_input_methods(backup: Vec<String>, phone: Vec<String>) -> Vec<String> {
    let phone = if phone == INSTALLED && backup.iter().any(|i| i != ENGLISH) { Vec::new() } else { phone };
    let mut seen = HashSet::new();
    backup.into_iter().chain(phone).filter(|i| seen.insert(i.clone())).collect()
}

#[derive(Deserialize)]
struct InputMethodsFile {
    enabled: Few<String>,
    offered: Few<String>,
}

/// The input methods in use, in their order, and all a phone has: `offered` is for 0.8.0, which reads no file without it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct InputMethods {
    pub enabled: Vec<String>,
    offered: Vec<String>,
}

impl InputMethods {
    pub(crate) fn read(bytes: &[u8]) -> Result<InputMethods, SkipReason> {
        version(bytes, DATA_V)?;
        match body(bytes)? {
            InputMethodsFile { enabled: Few(Some(enabled)), offered: Few(Some(offered)) } => {
                Ok(InputMethods { enabled, offered })
            }
            _ => Err(SkipReason::BadItem),
        }
    }

    /// Those in use that `here`, the phone's, has not are dropped.
    pub(crate) fn only(&mut self, here: &[String]) -> Left {
        let (on, off) = std::mem::take(&mut self.enabled).into_iter().partition(|i| here.contains(i));
        self.enabled = on;
        Vec::into_iter(off).map(|i| (SkipReason::NotOnThisPlatform, i)).collect()
    }

    pub(crate) fn merged(self, phone: InputMethods) -> InputMethods {
        InputMethods { enabled: merged_input_methods(self.enabled, phone.enabled), offered: phone.offered }
    }

    pub(crate) fn json(&self) -> String {
        format!("{}\n", json!({"v": DATA_V, "enabled": self.enabled, "offered": self.offered}))
    }
}

#[derive(Deserialize)]
struct FavoritesFile {
    items: Few<FavoriteItem>,
}

#[derive(Deserialize)]
struct FoldersFile {
    #[serde(default)]
    folders: Vec<Json>,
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
    /// the user's own folder it is in, "" for none
    pub folder: String,
}

/// The favorites.json of the user's `folders` and of those not sensitive, each text once, the latest first; how many it has,
/// and of how many: past what a reader takes the oldest are left out. The folders have the room the favourites leave. `v`
/// stays 1 with folders: 0.8.0 passes over them.
pub(crate) fn favorites_json(folders: &[String], mut all: Vec<Favorite>) -> (String, u64, u64) {
    let hidden: HashSet<String> = all.iter().filter(|f| f.sensitive).map(|f| f.text.clone()).collect();
    all.retain(|f| !hidden.contains(&f.text));
    all.sort_by(|a, b| (b.time, &a.text).cmp(&(a.time, &b.text)));
    let mut seen = HashSet::new();
    all.retain(|f| seen.insert(f.text.clone()));
    let mut bytes = 64;
    let mut fits = |text: &str| {
        let with = bytes + text.len() as u64 + 1;
        let fits = with <= SMALL_BYTES;
        if fits {
            bytes = with;
        }
        fits
    };
    let mut items: Vec<Json> = Vec::new();
    for f in &all {
        let item = json!({"text": f.text, "time": f.time});
        if items.len() as u64 + 1 == ENTRIES || !fits(&item.to_string()) {
            break;
        }
        items.push(item);
    }
    let mut names = merged(&[], folders);
    names.retain(|f| fits(&json!(f).to_string()));
    let named: HashSet<&str> = names.iter().map(String::as_str).collect();
    for (item, f) in items.iter_mut().zip(&all) {
        if named.contains(f.folder.as_str()) && fits(&format!("\"folder\":{}", json!(f.folder))) {
            item["folder"] = json!(f.folder);
        }
    }
    let folders = if names.is_empty() { String::new() } else { format!("\"folders\":{},", json!(names)) };
    let items: Vec<String> = items.iter().map(Json::to_string).collect();
    let n = items.len() as u64;
    (format!("{{\"v\":{DATA_V},{folders}\"items\":[{}]}}\n", items.join(",")), n, all.len() as u64)
}

/// How many a favorites.json has; of one of folders alone, how many of those: it is told what the restore brings.
pub(crate) fn favorites(bytes: &[u8]) -> Result<u64, SkipReason> {
    version(bytes, DATA_V)?;
    let FavoritesFile { items: Few(items) } = body(bytes)?;
    match items.map(|i| i.len() as u64).ok_or(SkipReason::BadItem)? {
        // folders that do not read are none, as in the restore
        0 => Ok(serde_json::from_slice(bytes).map_or(0, |FoldersFile { folders }| {
            let names: Vec<String> = folders.iter().filter_map(|f| clip_folder(f.as_str()?).ok()).collect();
            merged(&[], &names).len() as u64
        })),
        n => Ok(n),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_engine::runtime::im;
    use youmo_settings::schema::{IOS, OHOS, Store, schema};

    fn take(json: &str, platform: &str) -> Result<(String, Vec<(SkipReason, String)>), SkipReason> {
        let theme = |_: &str, t: &str| (t != "gone").then(|| t.to_owned());
        settings(json.as_bytes(), &schema(), platform, &theme).map(|(v, left)| (settings_json(&v), left))
    }

    fn one(key: &str, value: &str) -> (String, Vec<(SkipReason, String)>) {
        take(&format!("{{\"v\":1,\"values\":{{\"{key}\":{value}}}}}"), "android").unwrap()
    }

    // @Uat("PR-153")
    #[test]
    fn a_list_as_installed_gives_way_to_the_backups() {
        let v = |s: &[&str]| -> Vec<String> { s.iter().map(|s| s.to_string()).collect() };
        let merged = |backup: &[&str], phone: &[String]| merged_input_methods(v(backup), phone.to_vec());
        let new = v(&[im::PINYIN, im::ENGLISH]);
        let first = merged(&[im::WUBI, im::ENGLISH], &new);
        assert_eq!(first, [im::WUBI, im::ENGLISH]);
        assert_eq!(merged(&[im::WUBI, im::ENGLISH], &first), first, "the same file again");
        assert_eq!(merged(&[im::STROKE], &first), [im::STROKE, im::WUBI, im::ENGLISH], "another");
        assert_eq!(merged(&[], &new), new);
        assert_eq!(merged(&[im::ENGLISH], &new), [im::ENGLISH, im::PINYIN], "no Chinese left of the backup's");
        // changed: another order, one more, one less
        for phone in [&[im::ENGLISH, im::PINYIN][..], &[im::PINYIN, im::ENGLISH, im::STROKE], &[im::PINYIN]] {
            assert_eq!(merged(&[im::WUBI], &v(phone)), [&[im::WUBI], phone].concat());
        }
    }

    // each crate names the schemes itself: the settings' table stands without the engine
    #[test]
    fn a_scheme_is_a_setting_where_it_is_one_to_the_engine() {
        use youmo_engine::pinyin::scheme_file::{is_id, ready_made};
        use youmo_engine::runtime::settings::SCHEMES;
        let ids = SCHEMES.iter().map(|(n, _)| *n).chain(ready_made().map(|(id, _)| id));
        let odd = [
            "own-3f9a1c07",
            "own-3F9A1C07",
            "own-3f9a1c0",
            "own-3f9a1c077",
            "own-",
            "",
            "xiaohe",
            "../a",
            "own-3f9a1c0g",
        ];
        for s in ids.chain(odd) {
            let known = SCHEMES.iter().any(|(n, _)| *n == s) || is_id(s);
            assert_eq!(Check::Scheme.takes(s), known, "{s}");
        }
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
                Kind::Text(TextRule::Long) => {
                    bad.extend(["1".into(), format!("\"{}\"", "x".repeat(LONG_TEXT_MAX + 1))])
                }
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
    fn a_073_backups_offer_of_words_is_dropped_not_left() {
        let json = r#"{"v":1,"values":{"Wubi/OfferWords":true,"Cangjie/OfferWords":true,"Ziranma/OfferWords":false,
            "Erbi/OfferWords":true,"WubiPinyin/OfferWords":true,"Stroke/OfferWords":true,"floating_portrait_x":0.5}}"#;
        for platform in ["android", IOS, OHOS] {
            let (values, left) = take(json, platform).unwrap();
            assert!(left.is_empty(), "{platform}: {left:?}");
            assert!(!values.contains("OfferWords"), "{values}");
        }
    }

    // @Uat("ST-83")
    #[test]
    fn a_theme_an_older_backup_names_follows_the_system_as_it_did() {
        let kept = |json: &str| {
            let json = format!(r#"{{"v":1,"values":{{{json}}}}}"#);
            let (mut v, left) = settings(json.as_bytes(), &schema(), "ohos", &|_, t| Some(t.into())).unwrap();
            assert!(left.is_empty(), "{left:?}");
            settle_themes(&mut v);
            v.get("normal_mode_theme_kept").cloned()
        };
        assert_eq!(kept(r#""normal_mode_theme":"user:mine#dark""#), Some(Value::Bool(false)), "over this phone's own");
        let now = r#""normal_mode_theme":"user:mine#dark","normal_mode_theme_kept":true"#;
        assert_eq!(kept(now), Some(Value::Bool(true)));
        let of_one = r#""normal_mode_theme":"user:mine","normal_mode_theme_kept":true"#;
        assert_eq!(kept(of_one), Some(Value::Bool(false)), "the theme's one version is no choice");
        assert_eq!(kept(r#""normal_mode_theme_kept":true"#), None, "its theme is not there: this phone's stays");
    }

    #[test]
    fn a_backup_says_of_every_table_what_it_is_typed_on() {
        let tables = im::TABLES.map(|t| format!("{}_keyboard", t.trim_start_matches("engine-")));
        assert_eq!(TABLE_KEYBOARDS.map(String::from), tables, "every table there is");
        let all = |old: &str, own: &str| {
            let json = format!(r#"{{"v":1,"values":{{{old}{own}}}}}"#);
            let (mut v, _) = settings(json.as_bytes(), &schema(), "android", &|_, t| Some(t.into())).unwrap();
            settle_tables(&mut v);
            TABLE_KEYBOARDS.map(|k| match v.get(k) {
                Some(Value::Text(t)) => t.clone(),
                _ => "unset".into(),
            })
        };
        // 0.8.0's: each table on the tables' one, whatever it was here
        assert_eq!(all(r#""table_keyboard_layout":"abc""#, ""), ["", "", "", "", ""]);
        assert_eq!(all("", r#""english_auto_caps":true"#), ["unset"; 5], "it says nothing of them");
        let own = r#""wubi_keyboard":"Keys14","erbi_keyboard":"Keys99""#;
        assert_eq!(all("", own), ["Keys14", "", "", "Keys99", ""], "a later version's is kept");
        assert_eq!(all(r#""table_keyboard_layout":"abc","#, own), ["Keys14", "", "", "Keys99", ""]);
    }

    // @Uat("ST-599")
    #[test]
    fn a_backup_of_an_older_version_leaves_the_new_corrections_off() {
        let new = ["Fuzzy/KEY_TWICE", "Fuzzy/KEY_MISSED", "Fuzzy/KEYS_SWAPPED"];
        let on = r#"{"v":1,"values":{"Fuzzy/NG_GN":false,"Fuzzy/KEY_TWICE":true,"Fuzzy/KEYS_SWAPPED":true}}"#;
        for platform in ["android", IOS, OHOS] {
            let (values, left) = take(r#"{"v":1,"values":{"Fuzzy/NG_GN":false}}"#, platform).unwrap();
            assert!(left.is_empty() && values.contains(r#""Fuzzy/NG_GN":false"#), "{platform}: {values}");
            assert!(!new.iter().any(|k| values.contains(k)), "{values}");
            let (values, left) = take(on, platform).unwrap();
            assert!(left.is_empty(), "{platform}: {left:?}");
            assert!(
                values.contains(r#""Fuzzy/KEYS_SWAPPED":true,"Fuzzy/KEY_TWICE":true,"Fuzzy/NG_GN":false"#),
                "{values}"
            );
        }
        // 0.8.0's own table lacks them
        let was: Vec<SettingDef> = schema().iter().filter(|d| !new.contains(&d.key)).cloned().collect();
        let (values, left) = read_settings(on.as_bytes(), &was, "android", false, &|_, _| None).unwrap();
        assert_eq!(values.into_iter().collect::<Vec<_>>(), [("Fuzzy/NG_GN", Value::Bool(false))]);
        assert_eq!(
            left,
            [(SkipReason::UnknownSetting, new[0].to_owned()), (SkipReason::UnknownSetting, new[2].to_owned())]
        );
    }

    // @Uat("PR-148")
    #[test]
    fn a_backup_carries_the_two_ways_into_the_aux_code() {
        let ways = ["AuxCodeButton", "AuxCodeDirect"];
        let on = r#"{"v":1,"values":{"AuxCode":"Ziranma","AuxCodeButton":false,"AuxCodeDirect":true}}"#;
        for platform in ["android", IOS, OHOS] {
            let (values, left) = take(on, platform).unwrap();
            assert!(left.is_empty(), "{platform}: {left:?}");
            assert!(values.contains(r#""AuxCodeButton":false,"AuxCodeDirect":true"#), "{values}");
            let (values, left) = take(r#"{"v":1,"values":{"AuxCode":"Ziranma"}}"#, platform).unwrap();
            assert!(left.is_empty() && !ways.iter().any(|k| values.contains(k)), "{platform}: {values}");
        }
        // 0.8.0's own table lacks them
        let was: Vec<SettingDef> = schema().iter().filter(|d| !ways.contains(&d.key)).cloned().collect();
        let (values, left) = read_settings(on.as_bytes(), &was, "android", false, &|_, _| None).unwrap();
        assert_eq!(values.into_iter().collect::<Vec<_>>(), [("AuxCode", Value::Text("Ziranma".into()))]);
        assert_eq!(left, ways.map(|k| (SkipReason::UnknownSetting, k.to_owned())));
    }

    // the phone moves the old firsts by it, restored before the learning (Learner::old_order)
    // @Uat("TBL-103")
    #[test]
    fn an_old_phones_table_order_comes_back_and_is_never_left() {
        let json = r#"{"v":1,"values":{"Wubi/OrderPolicy":"Freq","Erbi/OrderPolicy":"No","Stroke/OrderPolicy":"No"}}"#;
        for platform in ["android", IOS, OHOS] {
            let (values, left) = take(json, platform).unwrap();
            assert!(left.is_empty(), "{platform}: {left:?}");
            assert!(values.contains(r#""Wubi/OrderPolicy":"Freq""#), "{values}");
            assert!(values.contains(r#""Stroke/OrderPolicy":"No""#), "{values}");
        }
    }

    // @Uat("TB-13")
    #[test]
    fn what_this_phone_has_no_setting_for_is_left() {
        let json = r#"{"later":{},"v":1,"values":{"later_key":"x","keyboard_height_level":"x","handwriting_pause":"Fast",
            "pid":7,"first_run":true,"stroke_page_hint_shown":1,"floating_portrait_x":0.30000001192092896,"light_mode_theme":"gone",
            "dark_mode_theme":"pixel#dark","calculation_replaces_sum":true,"clipboard_clear_urls":false}}"#;
        let (values, left) = take(json, IOS).unwrap();
        assert_eq!(
            values,
            "{\"v\":1,\"values\":{\"clipboard_clear_urls\":false,\"dark_mode_theme\":\"pixel#dark\",\"floating_portrait_x\":0.3}}\n",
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
        let there = take(json, OHOS).unwrap().0;
        assert!(there.contains("\"handwriting_pause\":\"Fast\"") && there.contains("\"clipboard_clear_urls\":false"));
    }

    #[test]
    fn a_renamed_settings_old_key_is_read_unless_the_new_one_is_there() {
        let mut defs = schema();
        let at = defs.iter().position(|d| d.carried() && d.kind == Kind::Bool && d.store == Store::App).unwrap();
        defs[at].renamed_from = &["old_key"];
        let key = defs[at].key;
        let read = |json: String| settings(json.as_bytes(), &defs, "android", &|_, _| None).unwrap();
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

    // @Uat("PR-153")
    #[test]
    fn input_methods_are_the_backups_then_the_phones_others() {
        let ims = |enabled: &[&str], offered: &[&str]| InputMethods {
            enabled: enabled.iter().map(|s| s.to_string()).collect(),
            offered: offered.iter().map(|s| s.to_string()).collect(),
        };
        let here = ["pinyin", "wubi98", "stroke", "en"];
        for (backup, offered, phone, merged) in [
            // the backup's order; one the writer had and did not use stays
            (
                &["en", "pinyin"][..],
                &["pinyin", "en", "stroke"][..],
                &["pinyin", "stroke"][..],
                &["en", "pinyin", "stroke"][..],
            ),
            // the phone's others in theirs
            (&["pinyin"], &["pinyin"], &["wubi98", "pinyin", "en"], &["pinyin", "wubi98", "en"]),
            // one the phone has not
            (&["cangjie", "en", "en"], &["cangjie", "en"], &["en"], &["en"]),
            // none left: the phone's as they are
            (&["cangjie"], &["cangjie", "en", "pinyin"], &["pinyin", "en"], &["pinyin", "en"]),
            (&[], &["pinyin", "en"], &["stroke", "en"], &["stroke", "en"]),
        ] {
            let mut b = InputMethods::read(ims(backup, offered).json().as_bytes()).unwrap();
            let left = b.only(&here.map(str::to_owned));
            assert_eq!(left.len(), usize::from(backup.contains(&"cangjie")));
            assert_eq!(b.merged(ims(phone, &here)), ims(merged, &here));
            // the same file again
            let mut b = ims(backup, offered);
            b.only(&here.map(str::to_owned));
            assert_eq!(b.merged(ims(merged, &here)), ims(merged, &here));
        }
    }
}
