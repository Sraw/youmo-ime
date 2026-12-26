//! The app's settings search for ArkTS: youmo-settings' index of this app's pages (`search::pages::OHOS`), found in as
//! Android finds.

use crate::scene::DONE;
use youmo_settings::device::Level;
use youmo_settings::search::Found;
use youmo_settings::search::index::{Now, Place, Search};
use youmo_settings::search::pages::OHOS;
use youmo_settings::search::words::Language;

pub(crate) fn language(english: bool) -> Language {
    if english { Language::English } else { Language::Chinese }
}

/// A result: [said] goes under [title]; opening it opens [page] (`search::pages`' id) and points at [row] (empty: the
/// page itself), or while that is hidden at the first of [via] that is shown, then says [hint] if any. `pet_actions`
/// and `keys/board/scroll` are tabs of 按键字符和快捷键, to be selected. [im]: the input method it is of.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundSetting {
    pub id: String,
    pub title: String,
    pub said: String,
    pub page: String,
    pub row: String,
    pub via: Vec<String>,
    pub im: String,
    pub hint: String,
}

/// The level 自动 stands for here, as `auto_model_level` names it.
fn level(name: &str) -> Level {
    match name {
        "HIGH" => Level::High,
        "MEDIUM" => Level::Medium,
        _ => Level::Low,
    }
}

pub struct Finder(Search);

impl Finder {
    pub fn new(english: bool, auto_level: &str, table_layouts: bool) -> Self {
        let commands: Vec<&str> = DONE.iter().map(|c| c.key()).collect();
        let now = Now { language: language(english), level: level(auto_level), table_layouts, commands: &commands };
        Finder(Search::new(&OHOS, &now))
    }

    pub fn find(&self, query: &str, added: Option<&[String]>) -> Vec<FoundSetting> {
        self.told(self.0.find(query), added)
    }

    pub fn all(&self) -> Vec<FoundSetting> {
        self.told(self.0.all(), None)
    }

    fn told(&self, found: Vec<Found<'_, Place>>, added: Option<&[String]>) -> Vec<FoundSetting> {
        let added: Option<Vec<&str>> = added.map(|a| a.iter().map(String::as_str).collect());
        found
            .iter()
            .map(|f| {
                let (e, at) = (f.entry, &f.entry.target);
                FoundSetting {
                    id: e.id.clone(),
                    title: e.title.clone(),
                    said: self.0.said(f, added.as_deref()),
                    page: at.page.into(),
                    row: at.row.into(),
                    via: at.via.iter().map(|v| v.to_string()).collect(),
                    im: at.im.into(),
                    hint: self.0.hint(at),
                }
            })
            .collect()
    }
}

/// Made as the search page opens.
#[cfg(target_env = "ohos")]
#[napi_derive_ohos::napi]
pub struct SettingsFinder(Finder);

#[cfg(target_env = "ohos")]
#[napi_derive_ohos::napi]
impl SettingsFinder {
    /// [auto_level]: `auto_model_level`'s. [table_layouts]: the user has a layout of letters, so code tables' 键盘 is a
    /// choice.
    #[napi(constructor, catch_unwind)]
    pub fn new(english: bool, auto_level: String, table_layouts: bool) -> Self {
        SettingsFinder(Finder::new(english, &auto_level, table_layouts))
    }

    /// The best first; none for a blank query. [added]: the user's input methods, null while not known.
    #[napi(catch_unwind)]
    pub fn find(&self, query: String, added: Option<Vec<String>>) -> Vec<FoundSetting> {
        self.0.find(&query, added.as_deref())
    }

    /// Every result there can be, for the tests, which open each.
    #[napi(catch_unwind)]
    pub fn all(&self) -> Vec<FoundSetting> {
        self.0.all()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_found_with_its_place() {
        let all = Finder::new(false, "MEDIUM", false);
        let first = &all.find("模糊音", None)[0];
        assert_eq!((first.page.as_str(), first.row.as_str(), first.hint.as_str()), ("SharedInput", "Fuzzy", ""));
        assert_eq!(all.find("  ", None), []);
        assert_eq!(all.find("语音输入", None)[0].page, "Voice");
        assert_eq!(all.find("自动 CPU", None)[0].title, "自动：根据 CPU 性能推荐（本机：中）");
    }

    #[test]
    fn code_tables_keyboard_is_found_with_a_layout_for_them() {
        let row = |layouts| {
            let found = Finder::new(false, "LOW", layouts).find("码表键盘", None);
            found.iter().any(|f| f.row == "table_keyboard_layout")
        };
        assert!(row(true) && !row(false));
    }

    #[test]
    fn an_input_method_not_added_says_so_and_a_command_how_it_is_set() {
        let all = Finder::new(false, "HIGH", false);
        let version =
            |added: &[String]| all.find("五笔 版本", Some(added)).into_iter().find(|f| f.row == "WubiVersion");
        assert!(version(&["engine-pinyin".into()]).unwrap().said.contains("未添加"));
        assert!(!version(&["engine-wubi".into()]).unwrap().said.contains("未添加"));
        let paste = &all.find("粘贴", None)[0];
        assert_eq!((paste.id.as_str(), paste.page.as_str()), ("cmd:paste", "PopupOverrides"));
        assert!(paste.hint.contains("粘贴"), "{}", paste.hint);
    }
}
