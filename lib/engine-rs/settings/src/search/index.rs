//! What a platform's settings search looks through, built from the table of titles ([super::rows]) and of places
//! ([super::pages]) as Android's `SettingsIndex` builds its own: the same ids, paths and choices left out.

use super::pages::{COMMANDS_PAGE, Page, Platform, Section};
use super::rows::{COMMANDS, KEYWORDS, MORE_KEYWORDS, ROWS, Row, STROKES};
use super::words::{Language, list, word};
use super::{Entry, Found, Kind, SettingsSearch, is_worth_a_value};
use crate::device::Level;
use crate::schema;

/// Where a result leads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Place {
    /// [Page::id].
    pub page: &'static str,
    /// The row to point at, "" for the page itself. On [COMMANDS_PAGE] `pet_actions` and `keys/board/scroll` are tabs: to
    /// be selected, as [Place::via] too.
    pub row: &'static str,
    /// The rows to point at instead while [Place::row] is hidden: the first of them shown; the page where none is.
    pub via: Vec<&'static str>,
    /// The input method it is of, "" for all.
    pub im: &'static str,
    /// Where on the page it is where no row can be pointed at ([Platform::in_bar]), "" where one can.
    pub at: &'static str,
    /// A command's name in the hint said once its page is open ([Search::hint]), "" for no hint.
    pub command: &'static str,
}

/// What the index depends on, read when the search opens.
#[derive(Clone, Debug)]
pub struct Now<'a> {
    pub language: Language,
    /// The level 自动 stands for here.
    pub level: Level,
    /// The commands a key can run here, by key.
    pub commands: &'a [&'a str],
}

/// The names of strings said here and not in the tables.
#[cfg(test)]
pub(super) const NAMES: [&str; 8] =
    [IS_CHOICE, IS_COMMAND, NOT_ADDED, ALSO_CALLED, STROKES_ONE, LEVELS[0], LEVELS[1], LEVELS[2]];
const IS_CHOICE: &str = "search_is_choice";
const IS_COMMAND: &str = "search_is_command";
const NOT_ADDED: &str = "search_not_added";
const ALSO_CALLED: &str = "search_also_called";
const STROKES_ONE: &str = "search_strokes_one";
const LEVELS: [&str; 3] = ["device_level_low", "device_level_medium", "device_level_high"];

pub struct Search {
    language: Language,
    hint: &'static str,
    search: SettingsSearch<Place>,
}

impl Search {
    pub fn new(platform: &'static Platform, now: &Now) -> Search {
        Search { language: now.language, hint: platform.hint, search: SettingsSearch::new(entries(platform, now)) }
    }

    pub fn find(&self, query: &str) -> Vec<Found<'_, Place>> {
        self.search.find(query)
    }

    /// Every result there can be: a platform's tests open each.
    pub fn all(&self) -> Vec<Found<'_, Place>> {
        self.search.all()
    }

    /// What is under a result's title: where it is and what it is, then its own summary. [added]: the user's input methods,
    /// None while they are not known.
    pub fn said(&self, found: &Found<'_, Place>, added: Option<&[&str]>) -> String {
        let (e, say) = (found.entry, |name| word(name, self.language).to_string());
        let kind = match e.kind {
            Kind::Value => say(IS_CHOICE),
            Kind::Command => say(IS_COMMAND),
            Kind::Page | Kind::Setting => String::new(),
        };
        let im = e.target.im;
        let not_added =
            if !im.is_empty() && added.is_some_and(|a| !a.contains(&im)) { say(NOT_ADDED) } else { String::new() };
        let alias = found.alias.map_or(String::new(), |a| say(ALSO_CALLED).replace("%1$s", a));
        let at = joined([e.path.join(" › "), kind, say(e.target.at), not_added, alias], " · ");
        joined([at, e.summary.clone()], "\n")
    }

    /// Said on the keys' page a command's result opens.
    pub fn hint(&self, place: &Place) -> String {
        match place.command {
            "" => String::new(),
            name => word(self.hint, self.language).replace("%1$s", word(name, self.language)),
        }
    }
}

fn joined<const N: usize>(parts: [String; N], by: &str) -> String {
    parts.into_iter().filter(|p| !p.is_empty()).collect::<Vec<_>>().join(by)
}

fn row(id: &str) -> Option<&'static Row> {
    ROWS.iter().find(|r| r.id == id)
}

/// What a setting's page calls it, whatever platform has it; None for one with no row.
pub fn title(key: &str, language: Language) -> Option<&'static str> {
    row(key).map(|r| word(r.title, language)).filter(|t| !t.is_empty())
}

/// Every entry of [platform], in its pages' order.
pub fn entries(platform: &'static Platform, now: &Now) -> Vec<Entry<Place>> {
    let mut index = Index { platform, now, vias: vias(), out: Vec::new() };
    platform.pages.iter().for_each(|p| index.page(p));
    index.out
}

/// The row a setting hidden by another leads to, as the schema says it.
fn vias() -> Vec<(&'static str, &'static str)> {
    // 辅助码's own, which the schema has as conditions alone, or as no setting
    let aux = [
        ("AuxCodeButton", "AuxCode"),
        ("AuxCodeMode", "AuxCode"),
        ("AuxCodeDirect", "AuxCode"),
        ("aux_code_import", "AuxCode"),
        ("FuzzyEven", "Fuzzy"),
    ];
    // the panels' side only while a way up of this screen splits. 乱序17 has a keyboard of its own alone; a theme for each only while the system's dark mode is followed
    let choices = [
        ("shuangpin_keyboard", "ShuangpinProfile"),
        ("light_mode_theme", "follow_system_dark_mode"),
        ("dark_mode_theme", "follow_system_dark_mode"),
        ("pet_spots_reset", "pet_actions"),
        ("split_dock", "keyboard_style_portrait_list"),
    ];
    schema().iter().filter(|d| !d.via.is_empty()).map(|d| (d.key, d.via)).chain(aux).chain(choices).collect()
}

struct Index<'a> {
    platform: &'static Platform,
    now: &'a Now<'a>,
    vias: Vec<(&'static str, &'static str)>,
    out: Vec<Entry<Place>>,
}

impl Index<'_> {
    fn page(&mut self, page: &'static Page) {
        let place = Place { page: page.id, im: page.sections.first().map_or("", |s| s.im), ..Place::default() };
        // a page of many input methods' rows is none's
        let place = if page.sections.iter().all(|s| s.im == place.im) { place } else { Place { im: "", ..place } };
        let (title, summary) = self.said(&format!("page:{}", page.id), page.title, page.summary);
        let above = self.above(page);
        if page.listed {
            let id = format!("page:{}", page.id);
            self.add(id, Kind::Page, title.clone(), summary, above.clone(), place.clone());
        }
        let path: Vec<String> = above.into_iter().chain([title]).collect();
        for section in page.sections {
            let title =
                Some(self.said(&format!("section:{}", section.title), section.title, "").0).filter(|t| !t.is_empty());
            let path: Vec<String> = path.iter().cloned().chain(title).collect();
            section.rows.iter().for_each(|id| self.row(page, section, id, &path));
        }
        if page.id == COMMANDS_PAGE {
            self.commands(&path, &place);
        }
    }

    /// The titles of the pages [page] is reached through.
    fn above(&self, page: &Page) -> Vec<String> {
        let parent = self.platform.pages.iter().find(|p| p.id == page.under);
        parent.map_or(Vec::new(), |p| self.above(p).into_iter().chain([self.word(p.title)]).collect())
    }

    fn row(&mut self, page: &Page, section: &Section, id: &'static str, path: &[String]) {
        let Some(row) = row(id) else { return };
        // the same row on many pages: each its own id (@name)
        let at = if section.im.is_empty() { String::new() } else { format!("@{}", section.im) };
        let via = self.via(section, id);
        let place = match self.platform.in_bar.iter().find(|r| r.0 == id) {
            Some((_, at)) => Place { page: page.id, im: section.im, at, ..Place::default() },
            None => Place { page: page.id, row: id, via, im: section.im, ..Place::default() },
        };
        let (title, summary) = self.said(id, row.title, row.summary);
        self.add(format!("pref:{id}{at}"), Kind::Setting, title.clone(), summary, path.to_vec(), place.clone());
        for (value, label) in row.choices.iter().filter(|c| !self.platform.without.contains(&(id, c.0))) {
            let (label, _) = self.said(&format!("{id}={value}"), label, "");
            if is_worth_a_value(&label) {
                let path = path.iter().cloned().chain([title.clone()]).collect();
                self.add(format!("value:{id}={value}{at}"), Kind::Value, label, String::new(), path, place.clone());
            }
        }
    }

    /// The rows that show [id], each hidden at most by the next, then the one that shows its input method's rows.
    fn via(&self, section: &Section, id: &'static str) -> Vec<&'static str> {
        let by = |id: &str| self.vias.iter().find(|v| v.0 == id).map_or("", |v| v.1);
        let mut out = Vec::new();
        let mut next = Some(by(id)).filter(|v| !v.is_empty()).unwrap_or(section.via);
        while !next.is_empty() && !out.contains(&next) {
            out.push(next);
            next = by(next);
        }
        if !section.im.is_empty() && !self.platform.hidden_by.is_empty() {
            out.push(self.platform.hidden_by);
        }
        out
    }

    fn commands(&mut self, path: &[String], place: &Place) {
        let done = |key: &str| self.now.commands.contains(&key);
        let mut all: Vec<_> = COMMANDS.iter().filter(|c| done(c.0)).map(|c| (c.0, c.1, c.1)).collect();
        if done("stroke_h") {
            all.push((STROKES.0, STROKES.1, STROKES_ONE));
        }
        for (key, title, command) in all {
            let place = Place { command, ..place.clone() };
            self.add(format!("cmd:{key}"), Kind::Command, self.word(title), String::new(), path.to_vec(), place);
        }
    }

    fn add(&mut self, id: String, kind: Kind, title: String, summary: String, path: Vec<String>, target: Place) {
        // an input method page's id ends @name; its other names are the setting's on any
        let short = id.split('@').next().unwrap_or(&id);
        let of = |k: &&(&[&str], &'static str)| k.0.contains(&id.as_str()) || k.0.contains(&short);
        let arrays = KEYWORDS.iter().find(of).or_else(|| MORE_KEYWORDS.iter().find(of));
        let keywords = arrays.into_iter().flat_map(|k| list(k.1, self.now.language)).map(str::to_string).collect();
        self.out.push(Entry { title, summary, path, target, id, kind, keywords, demoted: false });
    }

    /// The title and the summary of [id], this platform's own where it says otherwise.
    fn said(&self, id: &str, title: &'static str, summary: &'static str) -> (String, String) {
        let own = self.platform.said.iter().find(|s| s.0 == id).map_or(("", ""), |s| (s.1, s.2));
        let or = |own: &'static str, name| self.word(if own.is_empty() { name } else { own });
        (or(own.0, title), or(own.1, summary))
    }

    fn word(&self, name: &'static str) -> String {
        // only 自动's label has one
        word(name, self.now.language).replace("%1$s", word(LEVELS[self.now.level as usize], self.now.language))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::super::pages::{IOS, NO_PAGE_YET, OHOS, PLATFORMS};
    use super::*;
    use crate::schema::Store;

    const ALL_COMMANDS: [&str; 7] =
        ["paste", "undo", "trad_simp", "switch_input_method", "stroke_h", "stroke_s", "filter_kind"];

    fn now(language: Language) -> Now<'static> {
        Now { language, level: Level::High, commands: &ALL_COMMANDS }
    }

    fn ids(platform: &'static Platform, query: &str, language: Language) -> Vec<String> {
        Search::new(platform, &now(language)).find(query).iter().map(|f| f.entry.id.clone()).collect()
    }

    /// Settings marked for a platform (`*`: both) and no row of its pages, and why.
    const NO_ROW: &[(&str, &str, &[&str])] = &[
        ("*", "ticked on an intro itself", &["intro_never"]),
        (
            "*",
            "kept by the keyboard itself as it is used",
            &[
                "symbol_panel_locked",
                "keyboard_button_x",
                "keyboard_button_y",
                "floating_keyboard_x",
                "floating_keyboard_y",
                "voice_board_portrait_x",
                "voice_board_portrait_y",
                "voice_board_landscape_x",
                "voice_board_landscape_y",
                "floating_portrait_x",
                "floating_portrait_y",
                "floating_landscape_x",
                "floating_landscape_y",
                "floating_portrait_width_dp",
                "floating_landscape_width_dp",
                "one_handed_side",
                "pet_spots",
            ],
        ),
        (
            "*",
            "the number behind a level's row",
            &[
                "button_vibration_press_milliseconds",
                "button_vibration_long_press_milliseconds",
                "button_vibration_press_amplitude",
                "button_vibration_long_press_amplitude",
                "keyboard_long_press_delay",
                "keyboard_height_percent",
                "keyboard_height_percent_landscape",
                "keyboard_side_padding",
                "keyboard_side_padding_landscape",
                "keyboard_bottom_padding",
                "keyboard_bottom_padding_landscape",
                "keyboard_bottom_flush",
                "keyboard_bottom_over",
                "keyboard_bottom_over_landscape",
                "keyboard_height_follow_theme",
                "keyboard_side_padding_follow_theme",
                "keyboard_bottom_padding_follow_theme",
            ],
        ),
        (
            "*",
            "written by 竖屏键盘样式's and 横屏键盘样式's rows",
            &[
                "keyboard_style_portrait",
                "keyboard_style_landscape",
                "keyboard_style_portrait_under",
                "keyboard_style_landscape_under",
            ],
        ),
        ("*", "a page's whole contents: the page is found", &["board_styles"]),
        ("*", "a page's whole contents: the page is found", &["key_swipes", "key_lists", "scroll_lists"]),
        ("*", "a page's whole contents: the page is found", &["toolbar_buttons", "keyboard_layouts_offered"]),
        (
            "*",
            "chosen in another row, a keyboard's or 布局's",
            &[
                "pinyin_keyboard_layout",
                "shuangpin_keyboard_layout",
                "english_keyboard_layout",
                "number_keyboard_layout",
                "symbols_panel_layout",
            ],
        ),
        (
            "*",
            "carried by backups: no page offers a table a keyboard of its own yet",
            &[
                "wubi_keyboard",
                "cangjie_keyboard",
                "ziranma_keyboard",
                "erbi_keyboard",
                "wubipinyin_keyboard",
                "wubi_keyboard_layout",
                "cangjie_keyboard_layout",
                "ziranma_keyboard_layout",
                "erbi_keyboard_layout",
                "wubipinyin_keyboard_layout",
            ],
        ),
        (
            "*",
            "滑动方向's and 滑动图标的位置's, a row each",
            &[
                "swipe_up",
                "swipe_down",
                "swipe_left",
                "swipe_right",
                "swipe_up_position",
                "swipe_down_position",
                "swipe_left_position",
                "swipe_right_position",
            ],
        ),
        ("*", "the theme picked on its page while the system's dark mode is not followed", &["normal_mode_theme"]),
        (
            "*",
            "written with a theme chosen",
            &["light_mode_theme_kept", "dark_mode_theme_kept", "normal_mode_theme_kept"],
        ),
        (
            "*",
            "offered on no page, Android's too",
            &[
                "Wubi/OrderPolicy",
                "Cangjie/OrderPolicy",
                "Ziranma/OrderPolicy",
                "Erbi/OrderPolicy",
                "WubiPinyin/OrderPolicy",
                "Stroke/OrderPolicy",
            ],
        ),
        ("ohos", "kept by the keyboard itself as it is used", &["handwriting_open"]),
        ("ohos", "chosen on the page 主题 itself", &["light_mode_theme", "dark_mode_theme"]),
    ];

    fn no_row(platform: &str, key: &str) -> bool {
        NO_ROW.iter().any(|n| (n.0 == "*" || n.0 == platform) && n.2.contains(&key))
            || NO_PAGE_YET.iter().any(|n| n.0 == platform && n.1.contains(&key))
    }

    // the store refuses an app that names another's: a reviewer's search came on one
    #[test]
    fn the_iphone_is_told_of_no_other_platform() {
        for language in [Language::Chinese, Language::English] {
            for e in entries(&IOS, &now(language)) {
                let said = format!("{} {}", e.title, e.summary);
                let named = ["安卓", "鸿蒙", "Android", "HarmonyOS"].iter().any(|p| said.contains(p));
                assert!(!named, "{}: {said}", e.id);
            }
        }
    }

    // a backup of another's brings its settings' titles
    #[test]
    fn no_setting_the_iphone_lacks_names_another_platform() {
        assert_eq!(title("no_such_key", Language::Chinese), None);
        for d in schema().iter().filter(|d| d.carried() && !d.platforms.contains(&IOS.id)) {
            let said = title(d.key, Language::Chinese).unwrap_or_default();
            assert!(!["安卓", "鸿蒙"].iter().any(|p| said.contains(p)), "{}: {said}", d.key);
        }
    }

    // its own name among 'the other versions' is Android's sentence shown there
    #[test]
    fn harmonyos_is_not_told_of_itself_as_another_platform() {
        for language in [Language::Chinese, Language::English] {
            for e in entries(&OHOS, &now(language)) {
                let said = format!("{} {}", e.title, e.summary);
                assert!(!said.contains("鸿蒙") && !said.contains("HarmonyOS"), "{}: {said}", e.id);
            }
        }
        // as the page itself says it
        let page = include_str!("../../../../../harmony/entry/src/main/ets/pages/Backup.ets");
        let all = entries(&OHOS, &now(Language::Chinese));
        let backup = all.iter().find(|e| e.id == "pref:export_user_data").unwrap();
        assert!(page.contains(&format!("'{}'", backup.summary)), "{}", backup.summary);
    }

    // a setting added is to be found: a title in rows.rs and a place in pages.rs, or why it has none
    #[test]
    fn every_setting_a_platform_has_is_found_there() {
        let corrections = ["Fuzzy/NG_GN", "Fuzzy/KEY_TWICE", "Fuzzy/KEY_MISSED", "Fuzzy/KEYS_SWAPPED"];
        for p in PLATFORMS {
            let entries = entries(p, &now(Language::Chinese));
            let found = |key: &str| {
                // 纠错's row keeps its switches beside 模糊音's pairs
                let under =
                    if corrections.contains(&key) { key.replacen("Fuzzy", "Corrections", 1) } else { key.into() };
                let (row, choice) = (format!("pref:{key}"), under.replacen('/', "=", 1));
                entries.iter().any(|e| {
                    let id = e.id.split('@').next().unwrap();
                    id == row || (id == format!("value:{choice}"))
                })
            };
            let mut wrong = Vec::new();
            for d in schema().iter().filter(|d| !d.local && d.store != Store::Row) {
                match (d.platforms.contains(&p.id) && !no_row(p.id, d.key), found(d.key)) {
                    (true, false) => wrong.push(format!("{} is not found: give it a title in search/rows.rs (row(key, title, summary, choices), by the names of \
                         Android's strings), then PARITY_RECORD=1 cargo test -p youmo-settings the_words_are_androids, and \
                         its key in its section in search/pages.rs; or, without a row there, a reason in NO_ROW here", d.key)),
                    (false, true) => wrong.push(format!("{} is found and not on the platform, or in NO_ROW", d.key)),
                    _ => {}
                }
            }
            assert!(wrong.is_empty(), "{}:\n{}", p.id, wrong.join("\n"));
        }
    }

    #[test]
    fn every_result_leads_somewhere() {
        let (mut used, mut seen) = (HashSet::new(), HashSet::new());
        for p in PLATFORMS {
            let pages: HashSet<_> = p.pages.iter().map(|p| p.id).collect();
            assert_eq!(pages.len(), p.pages.len(), "a page twice on {}", p.id);
            for page in p.pages {
                assert!(page.under.is_empty() || pages.contains(page.under), "{} is under no page", page.id);
                for id in page.sections.iter().flat_map(|s| s.rows) {
                    assert!(row(id).is_some(), "{id} of {} has no title in rows.rs", page.id);
                    used.insert(*id);
                }
            }
            let entries = entries(p, &now(Language::Chinese));
            let rows: HashSet<_> = entries.iter().map(|e| e.target.row).collect();
            for e in &entries {
                assert!(!e.title.is_empty() && !e.path.contains(&String::new()), "{e:?}");
                assert!(e.target.via.iter().all(|v| rows.contains(v)), "{} by a row not there", e.id);
                assert!(seen.insert((p.id, e.id.clone())), "{} twice on {}", e.id, p.id);
            }
            let choice = |id: &str, value: &str| row(id).is_some_and(|r| r.choices.iter().any(|c| c.0 == value));
            assert!(p.without.iter().all(|w| choice(w.0, w.1)), "{}: without what is not there", p.id);
            let known = |id: &str| id.split_once('=').map_or(row(id).is_some(), |(id, value)| choice(id, value));
            let titled = |title: &str| p.pages.iter().flat_map(|p| p.sections).any(|s| s.title == title);
            let known = |id: &str| match id.split_once(':') {
                Some(("page", id)) => pages.contains(id),
                Some((_, title)) => titled(title),
                None => known(id),
            };
            assert!(p.said.iter().all(|s| known(s.0)), "{}: said of what is not there", p.id);
        }
        let unused: Vec<_> = ROWS.iter().map(|r| r.id).filter(|id| !used.contains(id)).collect();
        assert!(unused.is_empty(), "rows of no page: {unused:?}");
    }

    #[test]
    fn a_rows_choices_are_its_settings() {
        use crate::schema::Kind::Choice;
        for d in schema() {
            let (Choice(names), Some(row)) = (&d.kind, row(d.key)) else { continue };
            for (value, _) in row.choices {
                assert!(names.contains(value), "{}: no value {value}", d.key);
            }
        }
    }

    #[test]
    fn the_other_names_are_androids() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3).unwrap();
        let at = "app/src/main/java/org/fcitx/fcitx5/android/ui/main/settings/search/SearchKeywords.kt";
        let text = std::fs::read_to_string(root.join(at)).unwrap();
        let theirs: Vec<(Vec<&str>, &str)> = text
            .split("listOf(\"")
            .skip(1)
            .filter_map(|line| {
                let (ids, rest) = line.split_once("\") to R.array.")?;
                let name = rest.split(|c: char| !(c.is_alphanumeric() || c == '_')).next()?;
                Some((ids.split("\", \"").collect(), name))
            })
            .collect();
        let ours: Vec<(Vec<&str>, &str)> = KEYWORDS.iter().map(|k| (k.0.to_vec(), k.1)).collect();
        assert_eq!(ours, theirs);
    }

    #[test]
    fn found_in_androids_order() {
        // the title itself, then the titles with it, then by its other names and where it is
        let found = ids(&OHOS, "键盘高度", Language::Chinese);
        assert_eq!(found[0], "pref:keyboard_height_level");
        assert_eq!(ids(&IOS, "keyboard height", Language::English)[0], "pref:keyboard_height_level");
        assert_eq!(ids(&OHOS, "震感", Language::Chinese)[0], "pref:haptic_on_keypress");
        assert_eq!(ids(&OHOS, "剪贴板", Language::Chinese)[0], "page:ClipboardHistory");
        // a page's title finds the page before its rows
        assert_eq!(ids(&IOS, "通用输入", Language::Chinese)[0], "page:SharedInput");
        // no pinyin, as on Android
        assert!(ids(&OHOS, "jianpan", Language::Chinese).is_empty());
    }

    #[test]
    fn a_choice_says_what_it_is_of() {
        let search = Search::new(&OHOS, &now(Language::Chinese));
        let found = search.find("小鹤");
        let f = found.iter().find(|f| f.entry.id.starts_with("value:ShuangpinProfile=Xiaohe")).unwrap();
        assert_eq!(f.entry.target.row, "ShuangpinProfile");
        assert_eq!(search.said(f, Some(&["engine-pinyin"])), "输入法 › 双拼 › 双拼方案 · 选项 · 未添加");
        let found = search.find("震感");
        assert!(search.said(&found[0], None).contains("也叫 震感"));
    }

    #[test]
    fn what_a_platform_lacks_is_not_offered() {
        let has = |p, id: &str| entries(p, &now(Language::Chinese)).iter().any(|e| e.id == id);
        assert!(has(&OHOS, "value:AuxCode=Moran") && !has(&IOS, "value:AuxCode=Moran"));
        assert!(has(&OHOS, "page:Voice") && !has(&IOS, "page:Voice"));
        let none = Now { commands: &["paste"], ..now(Language::Chinese) };
        let few = entries(&OHOS, &none);
        assert!(!few.iter().any(|e| e.id == "cmd:undo" || e.id == "cmd:stroke"));
        assert!(few.iter().any(|e| e.id == "cmd:paste"));
    }

    #[test]
    fn a_row_that_may_be_hidden_is_reached_by_those_that_show_it() {
        let via = |p, id: &str| {
            entries(p, &now(Language::Chinese)).into_iter().find(|e| e.id == id).map(|e| e.target.via).unwrap()
        };
        assert_eq!(via(&IOS, "pref:t9_multi_tap@engine-pinyin"), ["pinyin_keyboard"]);
        assert_eq!(via(&IOS, "pref:t9_english_typing@keyboard-us"), ["english_keyboard"]);
        assert_eq!(via(&IOS, "pref:t9_letters@engine-wubi"), ["table_keyboard_layout"]);
        // under 乱序17 the keyboard's own row is hidden too
        assert_eq!(via(&IOS, "pref:t9_letters@engine-shuangpin"), ["shuangpin_keyboard", "ShuangpinProfile"]);
        assert_eq!(via(&IOS, "pref:light_mode_theme"), ["follow_system_dark_mode"]);
        // HarmonyOS lists the tables' only once there are some
        assert_eq!(via(&OHOS, "pref:table_blocks"), ["user_words_blocked"]);
        assert_eq!(via(&IOS, "pref:table_blocks"), [""; 0]);
        assert_eq!(via(&OHOS, "pref:split_dock"), ["keyboard_style_portrait_list"]);
        assert_eq!(via(&OHOS, "pref:t9_multi_tap"), ["pinyin_keyboard"]);
        assert_eq!(via(&OHOS, "pref:t9_english_typing"), ["english_keyboard"]);
        // HarmonyOS shows an input method's rows once it is added
        assert_eq!(via(&OHOS, "pref:shuangpin_keyboard@engine-shuangpin"), ["ShuangpinProfile", "methods"]);
        assert_eq!(via(&OHOS, "pref:WubiVersion@engine-wubi"), ["methods"]);
        assert_eq!(via(&OHOS, "pref:table_keyboard_layout@engine-wubi"), ["methods"]);
        for p in PLATFORMS {
            assert_eq!(via(p, "pref:stroke_lift"), ["key_drawing"]);
            assert_eq!(via(p, "pref:pet_spots_reset"), ["pet_actions"]);
            assert_eq!(via(p, "value:AuxCodeMode=Any"), ["AuxCode"]);
            assert_eq!(via(p, "pref:FuzzyEven"), ["Fuzzy"]);
            assert_eq!(
                (via(p, "pref:AuxCodeButton"), via(p, "pref:AuxCodeDirect")),
                (vec!["AuxCode"], vec!["AuxCode"])
            );
        }
        let of_a_method = |e: &Entry<Place>| !e.target.im.is_empty() && !e.target.row.is_empty();
        let ohos = entries(&OHOS, &now(Language::Chinese));
        assert!(ohos.iter().filter(|e| of_a_method(e)).all(|e| e.target.via.last() == Some(&"methods")));
    }

    #[test]
    fn what_is_in_a_title_bar_says_so_and_points_at_no_row() {
        let search = Search::new(&IOS, &now(Language::Chinese));
        let found = search.find("全部恢复默认");
        assert_eq!((found[0].entry.id.as_str(), found[0].entry.target.row), ("pref:keys/reset_all", ""));
        assert_eq!(search.said(&found[0], None), "按键 › 按键字符和快捷键 · 右上角 ⋯ 里");
        let on_the_page = Search::new(&OHOS, &now(Language::Chinese));
        assert_eq!(on_the_page.find("全部恢复默认")[0].entry.target.row, "keys/reset_all");
        for p in PLATFORMS {
            assert!(p.in_bar.iter().all(|r| row(r.0).is_some()), "{}: in the bar what is not there", p.id);
        }
    }

    #[test]
    fn a_page_on_the_apps_first_screen_and_a_list_are_found() {
        for p in PLATFORMS {
            for (query, id) in [
                ("资源包", "page:Packs"),
                ("文字包", "page:Packs"),
                ("滑动列", "pref:keys/board/scroll"),
                ("符号列", "pref:keys/board/scroll"),
                ("两指上滑", "pref:gesture/up"),
                ("宠物位置", "pref:pet_spots_reset"),
                ("竖屏键盘样式", "pref:keyboard_style_portrait_list"),
            ] {
                assert_eq!(ids(p, query, Language::Chinese)[0], id, "{query} on {}", p.id);
            }
        }
    }

    #[test]
    fn other_names_lead_somewhere() {
        // Android's own, of a row neither platform has
        let androids = ["kw_app_language"];
        let ids: HashSet<String> = PLATFORMS
            .iter()
            .flat_map(|p| entries(p, &now(Language::Chinese)))
            .flat_map(|e| [e.id.split('@').next().unwrap().to_string(), e.id])
            .collect();
        let used: HashSet<_> = KEYWORDS
            .iter()
            .chain(MORE_KEYWORDS)
            .filter(|k| k.0.iter().any(|id| ids.contains(*id)))
            .map(|k| k.1)
            .collect();
        let unused: Vec<_> = KEYWORDS.iter().chain(MORE_KEYWORDS).map(|k| k.1).filter(|k| !used.contains(k)).collect();
        assert_eq!(unused, androids);
    }

    #[test]
    fn the_download_buttons_are_found_where_the_app_has_them() {
        for (words, id) in [("GitHub 下载", "pref:pack_download_GitHub"), ("123 云盘", "pref:pack_download_Share123")]
        {
            assert_eq!(ids(&OHOS, words, Language::Chinese).first().map(String::as_str), Some(id));
            assert!(!ids(&IOS, words, Language::Chinese).iter().any(|i| i == id));
        }
    }

    #[test]
    fn a_commands_result_says_how_to_choose_it() {
        let search = Search::new(&OHOS, &now(Language::Chinese));
        let of = |query| search.hint(&search.find(query)[0].entry.target);
        assert_eq!(of("粘贴"), "点一个键，展开「上滑」或「下滑」，点「换」，选 粘贴");
        assert!(of("笔画：横").contains("五个笔画命令"));
        assert_eq!(of("模糊音"), "");
        // iPhone's editor has 做什么 → 命令
        let search = Search::new(&IOS, &now(Language::Chinese));
        assert!(search.hint(&search.find("粘贴")[0].entry.target).contains("「命令」"));
    }
}
