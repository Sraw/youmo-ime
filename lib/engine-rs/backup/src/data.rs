//! The backup's JSON items as this phone takes them: the settings it has, the input methods it offers, the favorites.
//! Read straight into what they hold, as the manifest is.

use crate::inspect::{Platform, SkipReason, StandIn};
use crate::limits::{ENTRIES, SMALL_BYTES};
use crate::manifest::Few;
use serde::Deserialize;
use serde::de::{Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use serde_json::{Value as Json, json};
use std::collections::{BTreeMap, HashSet};
use std::fmt;
use youmo_board::clip_folders::merged;
use youmo_board::renamed_keys;
use youmo_engine::runtime::im::{self, ENGLISH, INSTALLED};
use youmo_host::quickphrase_book::files::clip_folder;
use youmo_settings::schema::{
    COMPUTERS, Check, Kind, LONG_TEXT_MAX, SETTINGS_V, SettingDef, TextRule, Value, backup_json, find, migrate,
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

/// The `build` of a computer's backups, one row of numbers for the three systems: what each means is of the settings
/// they share. Below it 单词提示 on may be the default of then written out, which no user chose.
pub const COMPUTER_BUILD: u64 = 2;

/// No choice of the user's: an empty list of the layouts offered, none ever saved; and on a computer the size a phone's window of
/// candidates has by default, its own being the theme's where none is set. `from`: the platform it was saved on, and that
/// app's `build`.
fn never_saved(d: &SettingDef, v: &Value, platform: &str, from: (&str, u64)) -> bool {
    let default = d.default.as_ref() == Some(v);
    match d.key {
        "keyboard_layouts_offered" => matches!(v, Value::Text(t) if t.is_empty()),
        // a computer's default is not a phone's: a phone's untouched one, or none, leaves the computer's as it is
        "candidates_window_font_size" | "Prediction" | "EnglishSuggest" if !computer(from.0) => {
            computer(platform) && default
        }
        "EnglishSuggest" => from.1 < COMPUTER_BUILD && default,
        _ => false,
    }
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

fn computer(platform: &str) -> bool {
    COMPUTERS.contains(&platform)
}

/// Whether one the platform does nothing with is left out: a computer keeps it, for the phone its next backup goes to.
fn hidden(d: &SettingDef, platform: &str) -> bool {
    !d.on(platform) && !computer(platform)
}

/// The settings of a settings.json that `platform` has or keeps, by key. `from`: the platform it is of, and that app's
/// `build`. `theme`: the value of the theme setting of a key as this phone writes it, None for a theme or a version it
/// has not.
pub(crate) fn settings(
    bytes: &[u8],
    defs: &[SettingDef],
    platform: &str,
    from: (&str, u64),
    theme: &dyn Fn(&str, &str) -> Option<String>,
) -> Result<(BTreeMap<&'static str, Value>, Left), SkipReason> {
    read_settings(bytes, defs, platform, Some(from), theme)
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
    let (mut out, left) = read_settings(bytes, defs, platform, None, theme)?;
    for d in defs.iter().filter(|d| d.carried() && d.on(platform)) {
        if let Some(v) = &d.default
            && !never_saved(d, v, platform, ("", 0))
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
pub const RETIRED: &[&str] = &[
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
    from: Option<(&str, u64)>,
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
                (Some(v), _) if never_saved(d, &v, platform, from.unwrap_or((platform, u64::MAX))) => continue,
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
    #[serde(default)]
    all: Vec<String>,
    #[serde(default)]
    hints_off: bool,
}

/// The input methods in use, in their order, and all a phone has: `offered` is for 0.8.0, which reads no file without it.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct InputMethods {
    pub enabled: Vec<String>,
    offered: Vec<String>,
    /// Told to a desktop alone: those in use where the backup was made, the desktop's or not.
    all: Vec<String>,
    /// Said by a desktop of its own, for the steps of a restore it prepares: another build of it may do them.
    pub hints_off: bool,
}

impl InputMethods {
    pub(crate) fn read(bytes: &[u8]) -> Result<InputMethods, SkipReason> {
        version(bytes, DATA_V)?;
        match body(bytes)? {
            InputMethodsFile { enabled: Few(Some(enabled)), offered: Few(Some(offered)), all, hints_off } => {
                Ok(InputMethods { enabled, offered, all, hints_off })
            }
            _ => Err(SkipReason::BadItem),
        }
    }

    /// Those in use that `here`, the phone's, has not are dropped; `keeps`, for a desktop: told of all the same, to go
    /// back to a phone, and the nine keys are 全拼 where nothing else of them types Chinese.
    pub(crate) fn only(&mut self, here: &[String], keeps: bool) -> Left {
        let all = std::mem::take(&mut self.enabled);
        let pinyin = here
            .iter()
            .find(|i| *i == im::PINYIN)
            .filter(|_| keeps && !all.iter().any(|i| here.contains(i) && chinese(i)));
        let stands = |i: &String| if i == im::T9 { pinyin.cloned() } else { None };
        self.enabled = all.iter().filter_map(|i| if here.contains(i) { Some(i.clone()) } else { stands(i) }).collect();
        let off =
            all.iter().filter(|i| !here.contains(i)).map(|i| (SkipReason::NotOnThisPlatform, i.clone())).collect();
        self.all = if keeps { all } else { Vec::new() };
        off
    }

    /// What types Chinese on a desktop after [InputMethods::only], where it is nothing the backup has in use.
    pub(crate) fn stand_in(&self) -> Option<StandIn> {
        let typed = self.enabled.iter().find(|i| chinese(i));
        match typed {
            _ if self.all.is_empty() => None,
            None => Some(StandIn::Own),
            Some(i) => (!self.all.contains(i)).then_some(StandIn::Pinyin),
        }
    }

    /// [merged_input_methods]; a desktop's own that type Chinese come first where none of these does.
    pub(crate) fn merged(self, phone: InputMethods) -> InputMethods {
        let (own, none) = (self.stand_in() == Some(StandIn::Own), self.enabled.is_empty());
        let mut enabled: Vec<String> = phone.enabled.iter().filter(|i| own && (none || chinese(i))).cloned().collect();
        enabled.extend(merged_input_methods(self.enabled, phone.enabled));
        let mut seen = HashSet::new();
        enabled.retain(|i| seen.insert(i.clone()));
        InputMethods { enabled, offered: phone.offered, all: self.all, hints_off: phone.hints_off }
    }

    pub(crate) fn json(&self) -> String {
        let mut json = json!({"v": DATA_V, "enabled": self.enabled, "offered": self.offered});
        if !self.all.is_empty() {
            json["all"] = json!(self.all);
        }
        if self.hints_off {
            json["hints_off"] = json!(true);
        }
        format!("{json}\n")
    }
}

fn chinese(method: &str) -> bool {
    method != im::ENGLISH
}

/// The input methods a desktop's backup has in use: `now` with those in use where its last restore came from, `all`, of
/// which it `took` some. Those it did not take are where they were, its own in the places of those it took; 全拼 that only
/// stands for the nine keys is them again while nothing changed.
pub fn sent_home(now: &[String], took: &[String], all: &[String]) -> Vec<String> {
    let has = |list: &[String], name: &str| list.iter().any(|i| i == name);
    let stood_in = now == took && has(all, im::T9) && !has(all, im::PINYIN);
    let mut left = now.iter().filter(|i| !(stood_in && *i == im::PINYIN));
    let mut out: Vec<String> = (all.iter())
        .filter_map(|i| if took.contains(i) { left.next() } else { Some(i).filter(|i| !now.contains(i)) })
        .cloned()
        .collect();
    out.extend(left.cloned());
    out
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
    use youmo_settings::schema::{IOS, LINUX, MACOS, OHOS, Store, WINDOWS, schema};

    fn take(json: &str, platform: &str) -> Result<(String, Vec<(SkipReason, String)>), SkipReason> {
        let theme = |_: &str, t: &str| (t != "gone").then(|| t.to_owned());
        settings(json.as_bytes(), &schema(), platform, ("android", 1), &theme)
            .map(|(v, left)| (settings_json(&v), left))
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
        // read as a phone's, so a computer's own are hidden
        for d in schema().iter().filter(|d| d.carried() && d.on("android")) {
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
            let (mut v, left) =
                settings(json.as_bytes(), &schema(), "ohos", ("android", 1), &|_, t| Some(t.into())).unwrap();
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
            let (mut v, _) =
                settings(json.as_bytes(), &schema(), "android", ("android", 1), &|_, t| Some(t.into())).unwrap();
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
        let (values, left) = read_settings(on.as_bytes(), &was, "android", None, &|_, _| None).unwrap();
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
        let (values, left) = read_settings(on.as_bytes(), &was, "android", None, &|_, _| None).unwrap();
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
        assert_eq!(back.get("Prediction"), None, "the phone's default is not the computer's");
        assert_eq!(back.get("PageSize"), Some(&Value::Int(5)), "its own at their defaults");
        assert!(!back.contains_key("swipe_up") && !back.contains_key("candidates_window_font_size"));
        assert_eq!(
            own(r#"{"v":1,"values":{"candidates_window_font_size":20}}"#).get("candidates_window_font_size"),
            Some(&Value::Int(20)),
            "chosen on this computer, though it is a phone's default"
        );
        let (theirs, _) =
            settings(json.as_bytes(), &schema(), WINDOWS, (WINDOWS, COMPUTER_BUILD), &|_, _| None).unwrap();
        assert_eq!(theirs.get("candidates_window_font_size"), Some(&Value::Int(20)));
    }

    #[test]
    fn next_words_and_englishs_words_stay_off_on_a_computer_through_a_backup() {
        for key in ["Prediction", "EnglishSuggest"] {
            let own = |json: &str| {
                let (v, _) = own_settings(json.as_bytes(), &schema(), WINDOWS, &|_, t| Some(t.to_owned())).unwrap();
                settings_json(&v)
            };
            let restored = |json: &str, from: &str| {
                settings(json.as_bytes(), &schema(), WINDOWS, (from, COMPUTER_BUILD), &|_, t| Some(t.to_owned()))
                    .unwrap()
                    .0
                    .get(key)
                    .cloned()
            };
            let set = |on: bool| format!("{{\"v\":1,\"values\":{{\"{key}\":{on}}}}}");
            // the computer's own, never set: not in its backup, so a restore to a computer leaves it off, a phone's as it is
            let untouched = own(r#"{"v":1,"values":{"PageSize":5}}"#);
            assert!(!untouched.contains(&format!("\"{key}\"")), "{untouched}");
            assert_eq!(restored(&untouched, WINDOWS), None);
            // turned on at the computer: back on
            assert_eq!(restored(&own(&set(true)), WINDOWS), Some(Value::Bool(true)));
            // a phone's, at its default or not
            assert_eq!(restored(&set(true), "android"), None, "a phone's default leaves the computer's off");
            assert_eq!(restored(&set(false), "android"), Some(Value::Bool(false)));
            // a phone's own backup still has it
            let (v, _) =
                own_settings(b"{\"v\":1,\"values\":{}}", &schema(), "android", &|_, t| Some(t.to_owned())).unwrap();
            assert_eq!(v.get(key), Some(&Value::Bool(true)));
        }
    }

    #[test]
    fn englishs_words_on_in_an_older_backup_of_a_computer_are_no_choice() {
        let read = |platform: &str, from: (&str, u64), on: bool| {
            let json = format!("{{\"v\":1,\"values\":{{\"EnglishSuggest\":{on},\"Prediction\":{on}}}}}");
            let (v, left) = settings(json.as_bytes(), &schema(), platform, from, &|_, _| None).unwrap();
            assert!(left.is_empty(), "{left:?}");
            let is = |key: &str| match v.get(key) {
                Some(Value::Bool(b)) => Some(*b),
                _ => None,
            };
            (is("EnglishSuggest"), is("Prediction"))
        };
        for platform in [WINDOWS, MACOS, LINUX, "android", IOS, OHOS] {
            assert_eq!(read(platform, (WINDOWS, 1), true), (None, Some(true)), "{platform}");
            assert_eq!(read(platform, (WINDOWS, 1), false), (Some(false), Some(false)), "{platform}");
            assert_eq!(read(platform, (WINDOWS, 2), true), (Some(true), Some(true)), "{platform}");
        }
        assert_eq!(read(IOS, ("android", 1), true), (Some(true), Some(true)), "a phone's own numbers say nothing here");
    }

    // `key` saved on `from` as `set` there, or never, and restored on `to`
    fn over(from: &str, to: &str, key: &'static str, set: Option<&Value>) -> Option<Value> {
        let one = set.map(|v| (key, v.clone())).into_iter().collect::<BTreeMap<_, _>>();
        let as_told = |_: &str, t: &str| Some(t.to_owned());
        let (own, _) = own_settings(settings_json(&one).as_bytes(), &schema(), from, &as_told).unwrap();
        let build = if computer(from) { COMPUTER_BUILD } else { 1 };
        let json = settings_json(&own);
        settings(json.as_bytes(), &schema(), to, (from, build), &as_told).unwrap().0.get(key).cloned()
    }

    #[test]
    fn between_any_two_systems_what_was_chosen_goes_over_and_a_default_changes_nothing() {
        let phones = ["android", IOS, OHOS];
        let sizes = [Value::Int(16), Value::Int(20), Value::Int(24)];
        let bools = [Value::Bool(false), Value::Bool(true)];
        let all: [(&'static str, &[Value]); 3] =
            [("Prediction", &bools), ("EnglishSuggest", &bools), ("candidates_window_font_size", &sizes)];
        for (key, values) in all {
            let phones_default = find(&schema(), key).unwrap().default.clone();
            for from in COMPUTERS.iter().chain(&phones) {
                for to in COMPUTERS.iter().chain(&phones) {
                    let way = format!("{key} {from} -> {to}");
                    if computer(from) || computer(to) {
                        assert_eq!(over(from, to, key, None), None, "{way}, never set");
                    }
                    for v in values {
                        // a phone's own at its default is not told from one never set
                        let untold = computer(to) && !computer(from) && phones_default.as_ref() == Some(v);
                        let expected = (!untold).then(|| v.clone());
                        assert_eq!(over(from, to, key, Some(v)), expected, "{way}, {v:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn every_computer_keeps_what_only_a_phone_has_for_its_next_backup() {
        let v = Value::Int(450);
        for at in COMPUTERS {
            assert_eq!(over("android", at, "keyboard_long_press_delay", Some(&v)).as_ref(), Some(&v), "{at}");
            assert_eq!(over(at, "android", "keyboard_long_press_delay", Some(&v)).as_ref(), Some(&v), "{at}");
        }
    }

    #[test]
    fn a_renamed_settings_old_key_is_read_unless_the_new_one_is_there() {
        let mut defs = schema();
        let at = defs.iter().position(|d| d.carried() && d.kind == Kind::Bool && d.store == Store::App).unwrap();
        defs[at].renamed_from = &["old_key"];
        let key = defs[at].key;
        let read = |json: String| settings(json.as_bytes(), &defs, "android", ("android", 1), &|_, _| None).unwrap();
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
            all: Vec::new(),
            hints_off: false,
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
            let left = b.only(&here.map(str::to_owned), false);
            assert_eq!(left.len(), usize::from(backup.contains(&"cangjie")));
            assert_eq!(b.merged(ims(phone, &here)), ims(merged, &here));
            // the same file again
            let mut b = ims(backup, offered);
            b.only(&here.map(str::to_owned), false);
            assert_eq!(b.merged(ims(merged, &here)), ims(merged, &here));
            // a desktop is told what there was, too, and no phone is, whatever a backup says
            let mut b = InputMethods::read(ims(backup, offered).json().as_bytes()).unwrap();
            b.only(&here.map(str::to_owned), true);
            let mut told = InputMethods::read(b.merged(ims(phone, &here)).json().as_bytes()).unwrap();
            assert_eq!((&told.all, &told.enabled), (&ims(backup, &[]).enabled, &ims(merged, &[]).enabled));
            told.only(&here.map(str::to_owned), false);
            assert!(told.all.is_empty() && !told.json().contains("all"));
        }
    }

    fn list(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_owned).collect()
    }

    #[test]
    fn a_phones_input_methods_go_home_in_their_places() {
        let (all, took) = ("stroke shuangpin engine-t9 keyboard-us", "shuangpin keyboard-us");
        for (all, took, now, goes) in [
            (all, took, took, all),
            (all, took, "keyboard-us shuangpin", "stroke keyboard-us engine-t9 shuangpin"),
            (all, took, "wubi shuangpin keyboard-us", "stroke wubi engine-t9 shuangpin keyboard-us"),
            (all, took, "shuangpin", "stroke shuangpin engine-t9"),
            (all, took, "engine-pinyin", "stroke engine-pinyin engine-t9"),
            // none of the phone's are here: the desktop's own go into its backup, changed or not
            ("stroke", "wubi keyboard-us", "wubi keyboard-us", "stroke wubi keyboard-us"),
            ("stroke keyboard-us", "wubi keyboard-us", "wubi keyboard-us", "stroke wubi keyboard-us"),
            ("stroke engine-t9", "wubi", "wubi engine-pinyin", "stroke engine-t9 wubi engine-pinyin"),
            // 全拼 for the nine keys is the phone's nine keys, and the user's own once something changed
            (
                "engine-t9 keyboard-us",
                "engine-pinyin keyboard-us",
                "engine-pinyin keyboard-us",
                "engine-t9 keyboard-us",
            ),
            ("engine-t9 keyboard-us", "engine-pinyin keyboard-us", "engine-pinyin", "engine-t9 engine-pinyin"),
            // a pack since has one of them, and the user has it on
            ("cangjie wubi keyboard-us", "wubi keyboard-us", "wubi cangjie keyboard-us", "wubi cangjie keyboard-us"),
        ] {
            assert_eq!(sent_home(&list(now), &list(took), &list(all)), list(goes), "{all}: {now}");
        }
    }

    #[test]
    fn a_desktop_types_chinese_after_a_restore_as_before_it() {
        let here = list("engine-pinyin engine-shuangpin engine-wubi keyboard-us");
        let ims = |enabled: &str, offered: &[String]| {
            let json = json!({"v": 1, "enabled": list(enabled), "offered": offered}).to_string();
            InputMethods::read(json.as_bytes()).unwrap()
        };
        let phones = list("engine-pinyin engine-t9 engine-stroke engine-shuangpin engine-wubi keyboard-us");
        for (phone, desktop, after, stands) in [
            ("engine-t9 keyboard-us", "engine-pinyin keyboard-us", "engine-pinyin keyboard-us", Some(StandIn::Pinyin)),
            ("engine-stroke engine-t9", "engine-wubi", "engine-pinyin engine-wubi", Some(StandIn::Pinyin)),
            ("engine-t9 engine-shuangpin", "engine-pinyin", "engine-shuangpin engine-pinyin", None),
            ("engine-stroke keyboard-us", "engine-wubi keyboard-us", "engine-wubi keyboard-us", Some(StandIn::Own)),
            ("engine-stroke", "engine-pinyin keyboard-us", "engine-pinyin keyboard-us", Some(StandIn::Own)),
            ("engine-stroke keyboard-us", "keyboard-us", "keyboard-us", Some(StandIn::Own)),
        ] {
            let mut b = ims(phone, &phones);
            b.only(&here, true);
            assert_eq!(b.stand_in(), stands, "{phone}");
            assert_eq!(b.merged(ims(desktop, &here)).enabled, list(after), "{phone} on {desktop}");
            // a phone's as it was
            let mut b = ims(phone, &phones);
            b.only(&here, false);
            assert!(b.stand_in().is_none() && !b.enabled.contains(&"engine-pinyin".to_owned()));
        }
    }
}
