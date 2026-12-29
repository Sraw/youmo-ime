// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! 我的双拼方案 as the settings page goes through it, over a user directory.

use youmo_board::im_keyboards::{CustomChoice, ImKeyboard, choices, effective, has_14, own_keyboard, usable};
use youmo_board::letter_keys::semicolon_key;
use youmo_board::scheme_page::{self as page, Look};
use youmo_engine::pinyin::scheme_file::SchemeKeys;
use youmo_engine::runtime::im::SHUANGPIN;

struct Dir(std::path::PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("youmo-scheme-page-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Dir(dir)
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn xiaohe() -> String {
    let text = SchemeKeys::built_in("XIAOHE").unwrap().write("我的小鹤", "");
    text.replace("编号=\n", "")
}

fn names(dir: &Dir, stored: &str) -> Vec<String> {
    let mark = |r: &page::Row| format!("{}{}", r.name, if r.in_use { "*" } else { "" });
    page::rows(dir.path(), stored).iter().map(mark).collect()
}

// @Uat("SP-113")
#[test]
fn a_file_is_looked_at_kept_and_chosen() {
    let d = Dir::new("import");
    let file = xiaohe().replace("ing=K", "ing=;").replace("方案名称=我的小鹤\n", "") + "pia=pa\n";
    let l = page::look(d.path(), file.as_bytes(), "群友的方案.txt");
    assert_eq!((l.error.as_deref(), l.name.as_str(), &l.same_as, &l.twin), (None, "群友的方案", &None, &None));
    assert!(l.notes[0].ends_with("没有 pia 这个音"), "{:?}", l.notes);
    let row: Vec<String> = l.map.rows[1].iter().map(|k| format!("{}{}/{}", k.key, k.initials, k.finals)).collect();
    assert_eq!(row.last().unwrap(), ";/ing");
    assert_eq!(l.map.rows[2][3], page::MapKey { key: "V".into(), initials: "zh".into(), finals: "ui".into() });
    assert!(l.map.zero.starts_with("a AA  ai AI"), "{}", l.map.zero);
    let id = page::keep(d.path(), file.as_bytes(), &l.name, "").unwrap().id;
    assert_eq!(names(&d, &id), ["自然码", "微软", "小鹤", "首道", "乱序17", "群友的方案*"]);
    // its `;` is a key of the boards', once read
    let now = page::in_use(d.path(), &id);
    assert_eq!((now.stored.as_str(), now.scheme.as_str(), &now.notice), (id.as_str(), id.as_str(), &None));
    assert!(semicolon_key(SHUANGPIN, &now.scheme) && !has_14(&now.scheme) && !own_keyboard(&now.scheme));
    assert_eq!(choices(SHUANGPIN, &now.scheme), [ImKeyboard::Full, ImKeyboard::Keys18, ImKeyboard::NineKeys]);
    let hints = page::key_hints(&now.scheme);
    let hint = |k: &str| hints.iter().find(|(name, _)| name == k).map(|(_, said)| said.as_str());
    assert_eq!(
        (hint("sp-hint:v"), hint("sp-hint:l"), hint("sp-hint:;")),
        (Some("zh ui"), Some("iang uang"), Some("ing"))
    );
}

// their 1 key parts syllables
// @Uat("SP-116")
#[test]
fn no_nine_keys_where_a_semicolon_starts_a_syllable() {
    let d = Dir::new("initial");
    let id = page::keep(d.path(), xiaohe().replace("zh=V", "zh=;").as_bytes(), "", "").unwrap().id;
    let scheme = page::in_use(d.path(), &id).scheme;
    assert_eq!(choices(SHUANGPIN, &scheme), [ImKeyboard::Full, ImKeyboard::Keys18]);
    let nine = CustomChoice {
        id: "n".into(),
        name: "n".into(),
        family: "nine".into(),
        based_on: Some("nine".into()),
        groups: vec![],
        drawn: true,
        table_keys: String::new(),
        stamp: String::new(),
        pads: vec![],
    };
    assert!(!usable(SHUANGPIN, &nine, &scheme) && usable(SHUANGPIN, &nine, "MICROSOFT"));
    assert_eq!(effective(SHUANGPIN, ImKeyboard::NineKeys, &scheme, None), ImKeyboard::Full);
}

#[test]
fn what_it_would_replace_or_repeats_is_asked() {
    let d = Dir::new("ask");
    let l = page::look(d.path(), xiaohe().as_bytes(), "");
    assert_eq!(l.same_as, Some(("Xiaohe".into(), "这和自带的小鹤一样".into())));
    let id = page::keep(d.path(), xiaohe().as_bytes(), &l.name, "").unwrap().id;
    let edited = page::text(d.path(), &id).unwrap().replace("ing=K", "ing=;");
    let l = page::look(d.path(), edited.as_bytes(), "x.youmosp");
    let (twin, said) = l.twin.unwrap();
    assert_eq!((twin.as_str(), l.name.as_str()), (id.as_str(), "我的小鹤"));
    assert_eq!(said, "已经有这个方案，键位不同：「我的小鹤」。替换后它学到的顺序都在");
    assert_eq!(page::keep(d.path(), edited.as_bytes(), "", &id).unwrap(), page::Done { id: id.clone(), notes: vec![] });
    assert_eq!(page::file_name(d.path(), &id), "我的小鹤.youmosp");
    page::rename(d.path(), &id, "a/b").unwrap();
    assert_eq!(page::file_name(d.path(), &id), "a_b.youmosp");
}

// @Uat("SP-117")
#[test]
fn a_bad_file_changes_nothing() {
    let d = Dir::new("bad");
    let l = page::look(d.path(), &[0xB7, 0xBD], "a.ini");
    assert_eq!(l, Look { error: Some("文字的编码读不了，请另存为 UTF-8 再导入".into()), ..Look::default() });
    assert!(page::keep(d.path(), b"ch=,", "x", "").unwrap_err().starts_with("第 1 行：ch=,"));
    assert_eq!(page::rows(d.path(), "Xiaohe").len(), 5);
}

// @Uat("SP-115")
#[test]
fn a_ready_made_one_is_added_with_a_tap_or_by_0_4s_setting() {
    let d = Dir::new("ready");
    assert_eq!(page::ready(d.path()).len(), 6);
    assert_eq!(page::add_ready(d.path(), "ABC").unwrap().id, "ABC");
    assert_eq!(names(&d, "Ziguang")[5..], ["智能ABC", "紫光*"]);
    assert_eq!(page::ready(d.path()).iter().map(|r| r.0.as_str()).collect::<Vec<_>>().len(), 4);
    assert!(page::add_ready(d.path(), "Xiaohe").is_err());
}

// @Uat("SP-123")
#[test]
fn a_ready_made_one_in_use_is_deleted_for_good_once_xiaohe_is_chosen() {
    let d = Dir::new("ready-gone");
    let _ = page::rows(d.path(), "Sogou");
    let edited = page::text(d.path(), "Sogou").unwrap().replace("方案名称=搜狗", "方案名称=我的搜狗");
    page::keep(d.path(), edited.as_bytes(), "", "Sogou").unwrap();
    page::delete(d.path(), "Sogou").unwrap();
    assert_eq!(names(&d, "Xiaohe"), ["自然码", "微软", "小鹤*", "首道", "乱序17"]);
    assert_eq!(page::ready(d.path()).len(), 6);
}

// @Uat("SP-119")
#[test]
fn an_edit_says_which_lines_it_could_not_use() {
    let d = Dir::new("notes");
    let file = xiaohe() + "pia=pa\n";
    let id = page::keep(d.path(), file.as_bytes(), "", "").unwrap().id;
    let edited = page::text(d.path(), &id).unwrap() + "shi=i\n";
    let done = page::keep(d.path(), edited.as_bytes(), "", &id).unwrap();
    assert!(done.notes.len() == 1 && done.notes[0].contains("shi 的键不对"), "{:?}", done.notes);
}

// @Uat("SP-123")
#[test]
fn deleted_or_broken_xiaohe_stands_in_and_says_so() {
    let d = Dir::new("gone");
    let id = page::keep(d.path(), xiaohe().as_bytes(), "", "").unwrap().id;
    page::delete(d.path(), &id).unwrap();
    let now = page::in_use(d.path(), &id);
    assert_eq!((now.stored.as_str(), now.scheme.as_str()), ("Xiaohe", "XIAOHE"));
    assert_eq!(now.notice.as_deref(), Some("双拼方案「我的小鹤」读不出，暂用小鹤"));
    assert_eq!(page::name_of(d.path(), &id), "我的小鹤（已删除）");
    assert_eq!(
        (page::name_of(d.path(), "MS").as_str(), page::name_of(d.path(), "own-12345678").as_str()),
        ("微软", "")
    );
    assert_eq!(page::name_of(d.path(), "Ziguang"), "紫光");
    for (stored, scheme) in [("", "XIAOHE"), ("Nope", "XIAOHE"), ("Luan17", "LUAN17")] {
        let now = page::in_use(d.path(), stored);
        assert_eq!((now.scheme.as_str(), now.notice), (scheme, None));
    }
}

#[test]
fn every_scheme_has_a_key_map() {
    let d = Dir::new("map");
    page::add_ready(d.path(), "Sogou").unwrap();
    for row in page::rows(d.path(), "Xiaohe") {
        let map = page::map(d.path(), &row.stored).unwrap();
        let semicolon = ["MS", "Sogou"].contains(&row.stored.as_str());
        let own = row.stored == "Luan17";
        let rows = if own { [6, 6, 5] } else { [10, 9 + usize::from(semicolon), 7] };
        assert_eq!(map.rows.iter().map(Vec::len).collect::<Vec<_>>(), rows, "{}", row.name);
    }
    assert_eq!(page::map(d.path(), "own-12345678"), None);
}

/// The layout maker's page has no engine of typing: its preview's schemes are written in it.
#[test]
fn the_web_preview_shows_each_schemes_keys() {
    let js = include_str!("../../../../web/theme-maker/src/layout/layout-maker.js");
    let d = Dir::new("web");
    let ready = page::ready(d.path()).into_iter().map(|(id, _)| id);
    let ids: Vec<String> = page::rows(d.path(), "").into_iter().map(|r| r.stored).chain(ready).collect();
    let said = |id: &String| {
        let _ = page::add_ready(d.path(), id);
        let keys = page::key_hints(&page::in_use(d.path(), id).scheme);
        let keys: Vec<String> = keys.iter().map(|(k, v)| format!("{} {v}", k.trim_start_matches("sp-hint:"))).collect();
        let id = if id.contains(' ') { format!("'{id}'") } else { id.clone() };
        format!("    {id}: '{}',\n", keys.join("|"))
    };
    let table: String = ids.iter().map(said).collect();
    assert!(js.contains(&format!("  const SP_KEYS = {{\n{table}  }};\n")), "{table}");
}

// @Uat("SP-134")
#[test]
fn luan17_is_drawn_as_the_keyboard_it_is_typed_on() {
    let d = Dir::new("luan17");
    let map = page::map(d.path(), "Luan17").unwrap();
    // its layout's letter keys, a row at a time: face and letter sent
    let layout = youmo_scene::built_in::layout("luan17").unwrap();
    let said = |key: &str, name: &str| {
        key.split_once(&format!(" {name}=\"")).and_then(|(_, r)| r.split_once('"')).map(|(v, _)| v.to_string())
    };
    let faces: Vec<Vec<String>> =
        layout.split("<row>").skip(1).map(|r| r.split("<key").filter_map(|k| said(k, "label")).collect()).collect();
    let drawn: Vec<Vec<String>> = map.rows.iter().map(|r| r.iter().map(|k| k.key.clone()).collect()).collect();
    assert_eq!(drawn, faces);
    assert_eq!(map.rows[0][0], page::MapKey { key: "HP".into(), initials: String::new(), finals: "a ia ua".into() });
    // what each types is its letter's
    let sent: Vec<String> =
        layout.split("<key").filter(|k| said(k, "label").is_some()).filter_map(|k| said(k, "send")).collect();
    let hints = page::key_hints("LUAN17");
    for (key, sent) in map.rows.iter().flatten().zip(sent) {
        let hint = hints.iter().find(|(n, _)| *n == format!("sp-hint:{sent}")).map_or("", |(_, h)| h.as_str());
        assert!(
            key.finals.split(' ').all(|f| hint.replace("ve", "üe").contains(f)),
            "{}: {} in {hint}",
            key.key,
            key.finals
        );
    }
}
