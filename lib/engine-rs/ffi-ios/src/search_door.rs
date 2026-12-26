//! The app's settings search for Swift: youmo-settings' index of this app's pages (`search::pages::IOS`), found in as
//! Android finds.

use crate::DONE;
use youmo_settings::device::Level;
use youmo_settings::search::Found;
use youmo_settings::search::index::{Now, Place, Search};
use youmo_settings::search::pages::IOS;
use youmo_settings::search::words::Language;

pub(crate) fn language(english: bool) -> Language {
    if english { Language::English } else { Language::Chinese }
}

/// A result: [said] goes under [title]; opening it opens [page] (`search::pages`' id) and points at [row] (empty: the
/// page itself), or while that is hidden at the first of [via] that is shown, then says [hint] if any. `pet_actions`
/// and `keys/board/scroll` are tabs of 按键字符和快捷键, to be selected. [im]: the input method it is of.
#[derive(uniffi::Record, Clone, Debug, PartialEq, Eq)]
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

/// Made as the search page opens.
#[derive(uniffi::Object)]
pub struct SettingsFinder(Search);

#[uniffi::export]
impl SettingsFinder {
    /// [table_layouts]: the user has a layout of letters, so code tables' 键盘 is a choice.
    #[uniffi::constructor]
    pub fn new(english: bool, table_layouts: bool) -> Self {
        let commands: Vec<&str> = DONE.iter().map(|c| c.key()).collect();
        // 自动 is 高 on every iPhone the app runs on
        let now = Now { language: language(english), level: Level::High, table_layouts, commands: &commands };
        SettingsFinder(Search::new(&IOS, &now))
    }

    /// The best first; none for a blank query. [added]: the user's input methods, nil while not known.
    pub fn find(&self, query: String, added: Option<Vec<String>>) -> Vec<FoundSetting> {
        self.told(self.0.find(&query), added)
    }

    /// Every result there can be, for the tests, which open each.
    pub fn all(&self) -> Vec<FoundSetting> {
        self.told(self.0.all(), None)
    }
}

impl SettingsFinder {
    fn told(&self, found: Vec<Found<'_, Place>>, added: Option<Vec<String>>) -> Vec<FoundSetting> {
        let added: Option<Vec<&str>> = added.as_ref().map(|a| a.iter().map(String::as_str).collect());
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_setting_is_found_with_its_place() {
        let all = SettingsFinder::new(false, false);
        let found = all.find("模糊音".into(), None);
        let first = &found[0];
        assert_eq!((first.page.as_str(), first.row.as_str(), first.hint.as_str()), ("SharedInput", "Fuzzy", ""));
        assert!(first.said.starts_with("通用输入 › "), "{}", first.said);
        assert_eq!(all.find("  ".into(), None), []);
        // an iPhone's keyboard gets no microphone, and no page of the app has it
        assert_eq!(all.find("语音输入".into(), None), []);
        assert!(!all.find("语音".into(), None).iter().any(|f| f.page == "Voice"));
    }

    #[test]
    fn an_input_method_not_added_says_so_and_a_command_how_it_is_set() {
        let all = SettingsFinder::new(false, false);
        let wubi = |added: Option<Vec<String>>| all.find("五笔".into(), added)[0].clone();
        assert_eq!(wubi(None).im, "engine-wubi");
        assert!(!wubi(None).said.contains("未添加"));
        assert!(wubi(Some(vec!["engine-pinyin".into()])).said.contains("未添加"));
        assert!(!wubi(Some(vec!["engine-wubi".into()])).said.contains("未添加"));
        let paste = &all.find("粘贴".into(), None)[0];
        assert_eq!((paste.id.as_str(), paste.page.as_str()), ("cmd:paste", "PopupOverrides"));
        assert!(paste.hint.contains("粘贴"), "{}", paste.hint);
    }

    #[test]
    fn english_is_searched_in_english() {
        assert_eq!(SettingsFinder::new(true, false).find("fuzzy pinyin".into(), None)[0].row, "Fuzzy");
    }
}
