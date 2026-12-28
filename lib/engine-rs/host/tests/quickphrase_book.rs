// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! QuickPhraseFilesTest and QuickPhraseBookTest (ime-core), case by case, the Kotlin expectations kept.

use std::collections::{HashMap, HashSet};

use youmo_host::ini::escape_for_value;
use youmo_host::quickphrase_book::files::{self, HEADER, USED_HEADER};
use youmo_host::quickphrase_book::{
    MAX_CONTENT, MAX_FOLDER, MAX_KEY, MAX_NOTE, QuickPhraseBook, QuickPhraseEntry as E, QuickPhraseMine, excerpt,
};
use youmo_host::quickphrase_table::{PkgDataDir, QuickPhraseTable};

fn baidu() -> E {
    E::noted("#wz", "www.baidu.com", "百度")
}
fn sina() -> E {
    E::noted("#wz", "www.sina.com.cn", "新浪").filed("网址")
}
fn gh_url() -> E {
    E::new("gh", "https://github.com").filed("网址")
}
fn home() -> E {
    E::noted("", "北京市海淀区\n3 号楼", "地址")
}
fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}
fn pair(a: &str, b: &str) -> (String, String) {
    (a.into(), b.into())
}

const V1: &str =
    "#wz百度 www.baidu.com\n#wz新浪 www.sina.com.cn\n地址 \"北京市海淀区\\n3 号楼\"\ngh https://github.com\n";

// @Uat("QU-27")
#[test]
fn a_file_of_before_has_its_keys_split_from_the_first_character_not_ascii_on_and_none_lost() {
    let mine = files::read_mine(V1.as_bytes());
    assert_eq!(
        mine.entries,
        vec![baidu(), E::noted("#wz", "www.sina.com.cn", "新浪"), home(), E::new("gh", "https://github.com")]
    );
    assert!(mine.folders.is_empty());
    assert_eq!(mine.entries.iter().filter(|e| e.keyless()).cloned().collect::<Vec<_>>(), vec![home()]);
    assert_eq!(files::split("a1-中b c"), pair("a1-", "中b c"));
    assert_eq!(files::split("abc"), pair("abc", ""));
    assert_eq!(files::split("a｜x"), pair("a", "x"));
    assert_eq!(files::split("a｜｜x"), pair("a", "｜x"));
    assert_eq!(files::split("a｜x\u{a0}y"), pair("a", "x y"));
    assert_eq!(files::parse_mine("#wz百度 x\n#wz新浪 x\n".as_bytes()).len(), 2);
}

#[test]
fn version2_round_trips_notes_folders_empty_folders_and_keyless_ones() {
    let spaced = E::noted("w", "x", "a b").filed("工作 邮箱");
    let entries = vec![baidu(), sina(), home(), gh_url(), spaced.clone()];
    let text = files::format_mine(&entries, &s(&["网址", "空的"]));
    assert_eq!(
        text,
        format!(
            "{HEADER}\n#wz｜百度 www.baidu.com\n｜地址 \"北京市海淀区\\n3 号楼\"\n【目录】网址\n#wz｜新浪 www.sina.com.cn\n\
             gh https://github.com\n【目录】空的\n【目录】工作\u{a0}邮箱\nw｜a\u{a0}b x\n"
        )
    );
    let back = files::read_mine(text.as_bytes());
    assert_eq!(back.entries, vec![baidu(), home(), sina(), gh_url(), spaced]);
    assert_eq!(back.folders, s(&["网址", "空的", "工作 邮箱"]));
    assert_eq!(files::format_mine(&back.entries, &back.folders), text);
}

#[test]
fn fcitx_on_a_computer_and_older_builds_read_version2_as_keys_with_their_notes() {
    let text = files::format_mine(&[baidu(), sina(), gh_url()], &s(&["网址"]));
    assert_eq!(
        QuickPhraseTable::parse(text.as_bytes()),
        vec![
            pair("#wz｜百度", "www.baidu.com"),
            pair("#wz｜新浪", "www.sina.com.cn"),
            pair("gh", "https://github.com")
        ]
    );
}

#[test]
fn used_of_before_finds_the_entries_its_keys_became_and_version2_keeps_notes_not_folders() {
    let old = "5\t#wz百度\twww.baidu.com\n7\t地址\t\"北京市海淀区\\n3 号楼\"\n";
    assert_eq!(files::parse_used(old), HashMap::from([(baidu(), 5), (home(), 7)]));
    let used = HashMap::from([(baidu(), 5), (sina().unfiled(), 6), (E::new("gone", "x"), 1)]);
    let text = files::format_used(&used, &[baidu(), sina()]);
    assert!(text.starts_with(&format!("{USED_HEADER}\n")));
    assert_eq!(files::parse_used(&text), HashMap::from([(baidu(), 5), (sina().unfiled(), 6)]));
    assert!(text.contains("5\t#wz｜百度\t"));
    let book = QuickPhraseBook::new(QuickPhraseTable::default(), vec![baidu(), sina()], files::parse_used(&text));
    assert_eq!(book.mine(), vec![sina(), baidu()]);
}

#[test]
fn an_import_takes_keyless_ones_counted_their_folders_and_skips_a_long_note() {
    let text = format!("{V1}【目录】新的\nab{} y\nz 1\n", "长".repeat(MAX_NOTE + 1));
    let file = files::parse(text.as_bytes());
    let merged = files::merge(&[baidu()], &file.entries, &s(&["网址"]), &file.folders);
    assert_eq!((merged.duplicates, merged.bad_key, merged.keyless), (1, 1, 1));
    assert_eq!(merged.folders, s(&["网址", "新的"]));
    assert_eq!(merged.entries.last(), Some(&E::new("z", "1").filed("新的")));
    assert_eq!(merged.entries.len(), 5);
}

#[test]
fn keys_are_visible_ascii_notes_and_folders_one_line() {
    assert!(files::valid_key("#wz"));
    assert!(files::valid_key(&"~".repeat(MAX_KEY)));
    assert!(!files::valid_key(&"~".repeat(MAX_KEY + 1)));
    for bad in ["wz百度", "a b", "😀"] {
        assert!(!files::valid_key(bad));
    }
    assert!(files::valid_note("百度 首页"));
    for bad in ["a\nb", "a\tb", " a"] {
        assert!(!files::valid_note(bad));
    }
    assert!(files::valid_note(&"长".repeat(MAX_NOTE)));
    assert!(!files::valid_note(&"长".repeat(MAX_NOTE + 1)));
    for shelf in [
        "全部",
        "未分类",
        "未分類",
        "All",
        "all",
        "ALL",
        "No folder",
        "no folder",
        "待补关键词",
        "待補關鍵詞",
        "Need a key",
        "need a key",
    ] {
        assert!(!files::valid_folder(shelf), "{shelf}");
    }
    assert!(files::valid_folder("Allure"));
    assert!(!files::valid_folder("a\u{a0}b"));
    assert!(files::valid_folder("网址"));
    assert!(!files::valid_folder(" 网址"));
    assert!(!files::valid_folder(""));
    assert!(!files::valid_folder(&"长".repeat(MAX_FOLDER + 1)));
    let mut other = baidu();
    other.key = "#WZ".into();
    assert!(baidu().same_as(&other.filed("x")));
    assert!(!baidu().same_as(&E::noted("#wz", "www.baidu.com", "新浪")));
}

// @Uat("QU-27")
#[test]
fn a_file_of_now_a_build_before_wrote_again_reads_as_it_was_meant_not_with_bars_piled_up() {
    let text = files::format_mine(&[baidu(), sina(), home()], &s(&["网址"]));
    let rewritten: String = QuickPhraseTable::parse(text.as_bytes())
        .iter()
        .map(|(k, v)| format!("{k} {}\n", escape_for_value(v)))
        .collect();
    let back = files::read_mine(rewritten.as_bytes());
    assert_eq!(back.entries, vec![baidu(), home(), sina().unfiled()]);
    assert_eq!(files::format_mine(&back.entries, &back.folders), text.replace("【目录】网址\n", ""));
}

// @Uat("QU-27")
#[test]
fn a_key_that_was_a_bar_alone_is_kept_as_its_note_and_one_with_neither_is_no_entry() {
    let bar = E::noted("", "内容 有空格", "｜");
    assert_eq!(files::split("｜"), pair("", "｜"));
    assert_eq!(files::split("｜｜"), pair("", "｜"));
    assert_eq!(files::split("｜x"), pair("", "x"));
    let old = "｜ 内容 有空格\nx｜ y\n".as_bytes();
    assert_eq!(files::read_mine(old).entries, vec![bar.clone(), E::noted("x", "y", "｜")]);
    let text = files::format_mine(std::slice::from_ref(&bar), &[]);
    assert!(text.starts_with(&format!("{HEADER}\n｜｜ ")));
    assert_eq!(files::read_mine(text.as_bytes()).entries, vec![bar.clone()]);
    let mut lines = files::parse(old).entries;
    lines.push(E::new("", "内容"));
    let merged = files::merge(&[], &lines, &[], &[]);
    assert_eq!((merged.bad_key, merged.keyless), (1, 1));
    assert_eq!(merged.entries, vec![bar, E::noted("x", "y", "｜")]);
    assert!(files::parse_used(&format!("{USED_HEADER}\n5\t\tx\n")).is_empty());
    let notes: Vec<String> =
        files::parse("\u{a0} blank\n｜ bar\n".as_bytes()).entries.into_iter().map(|e| e.note).collect();
    assert_eq!(notes, s(&["｜"]));
    assert!(files::parse_used(&format!("{USED_HEADER}\n5\t\u{a0}\tx\n")).is_empty());
}

#[test]
fn an_import_takes_a_note_of_other_spaces_as_it_is_kept() {
    let file = "地址\u{3000}家 北京\nab首页\u{a0} x\n".as_bytes();
    let merged = files::merge(&[], &files::parse(file).entries, &[], &[]);
    assert_eq!(merged.bad_key, 0);
    assert_eq!(merged.entries, vec![E::noted("", "北京", "地址 家"), E::noted("ab", "x", "首页")]);
}

#[test]
fn version2_reads_crlf_lines_a_bom_and_bars_or_folder_marks_inside_content() {
    let crlf = format!("{HEADER}\r\n【目录】网址\r\n#wz｜百度 www.baidu.com\r\n");
    let with_bom = [b"\xEF\xBB\xBF".as_slice(), crlf.as_bytes()].concat();
    for bytes in [crlf.as_bytes(), with_bom.as_slice()] {
        let read = files::parse(bytes);
        assert!(read.v2);
        assert_eq!(read.folders, s(&["网址"]));
        assert_eq!(read.entries, vec![baidu().filed("网址")]);
    }
    let inside = vec![E::noted("a", "x｜y【目录】z", "注"), E::new("b", "【目录】网址"), E::new("c", "｜")];
    let text = files::format_mine(&inside, &[]);
    assert_eq!(files::read_mine(text.as_bytes()), QuickPhraseMine { entries: inside, folders: vec![] });
    let shelf = files::read_mine(format!("{HEADER}\n【目录】全部\nk v\n").as_bytes());
    assert_eq!(shelf, QuickPhraseMine { entries: vec![E::new("k", "v")], folders: vec![] });
}

#[test]
fn a_notes_tabs_and_no_break_spaces_are_spaces_so_it_reads_back_as_it_is_written() {
    assert_eq!(files::note(" a\tb\u{a0}c\n首页 "), "a b c 首页");
    let entry = E::noted("w", "x", &files::note("工作\t邮箱\u{a0}旧")).filed(&files::note("目录\u{a0}一"));
    assert!(files::valid_note(&entry.note));
    assert!(files::valid_folder(&entry.folder));
    let text = files::format_mine(std::slice::from_ref(&entry), std::slice::from_ref(&entry.folder));
    assert_eq!(
        files::read_mine(text.as_bytes()),
        QuickPhraseMine { entries: vec![entry.clone()], folders: s(&["目录 一"]) }
    );
    let used = HashMap::from([(entry.unfiled(), 3)]);
    assert_eq!(files::parse_used(&files::format_used(&used, &[entry])), used);
}

// @Uat("QU-27")
#[test]
fn version2_keeps_the_content_limit_and_each_entry_once() {
    let limit = "x".repeat(MAX_CONTENT);
    let text = format!("{HEADER}\na {limit}\nb {limit}y\n#wz｜百度 x\n#WZ｜百度 x\n#wz｜新浪 x\n#wz x\n");
    assert_eq!(
        files::read_mine(text.as_bytes()).entries,
        vec![E::new("a", &limit), E::noted("#wz", "x", "百度"), E::noted("#wz", "x", "新浪"), E::new("#wz", "x")]
    );
    let merged = files::merge(&[E::noted("#WZ", "x", "百度")], &files::parse(text.as_bytes()).entries, &[], &[]);
    assert_eq!((merged.too_long, merged.duplicates, merged.entries.len()), (1, 2, 4));
}

// QuickPhraseBookTest

struct Mem(Vec<(&'static str, String)>);

impl PkgDataDir for Mem {
    fn read(&self, path: &str) -> Option<Vec<u8>> {
        self.0.iter().find(|(p, _)| *p == path).map(|(_, v)| v.as_bytes().to_vec())
    }
    fn list(&self, dir: &str) -> Vec<String> {
        let prefix = format!("{dir}/");
        self.0.iter().filter_map(|(p, _)| p.strip_prefix(&prefix).map(str::to_string)).collect()
    }
}

fn gh() -> E {
    E::new("gh", "https://github.com/Sraw/youmo-ime")
}
fn addr() -> E {
    E::new("addr", "北京市海淀区\n3 号楼 502")
}
fn hi() -> E {
    E::new("Hi", "你好")
}

pub fn keys(t: &str) -> Vec<HashSet<u32>> {
    t.chars().map(|c| HashSet::from([c as u32])).collect()
}

#[test]
fn mine_file_round_trips_quotes_backslashes_and_lines() {
    let odd = vec![addr(), E::new("q", "say \"hi\" \\ back\tslash"), E::new("sp", "  padded  "), E::new("one", "word")];
    let text = files::format_mine(&odd, &[]);
    assert_eq!(files::parse_mine(text.as_bytes()), odd);
    let kv: Vec<(String, String)> = odd.iter().map(|e| (e.key.clone(), e.content.clone())).collect();
    assert_eq!(QuickPhraseTable::parse(text.as_bytes()), kv);
    assert!(text.starts_with(&format!("{HEADER}\naddr \"北京市海淀区\\n3 号楼 502\"\n")));
}

#[test]
fn mine_file_drops_a_bom_too_long_content_and_case_only_duplicates() {
    let long = E::new("long", &"x".repeat(MAX_CONTENT + 1));
    let text = files::format_mine(&[gh(), hi(), E::new("HI", "你好"), long, addr()], &[]);
    let bom = [b"\xEF\xBB\xBF".as_slice(), text.as_bytes()].concat();
    assert_eq!(files::parse_mine(&bom), vec![gh(), hi(), addr()]);
    assert_eq!(files::parse(&bom).entries[0].key, "gh");
    assert_eq!(files::parse(text.as_bytes()).entries.len(), 5);
    assert!(hi().same_as(&E::new("hI", "你好")));
    assert!(!hi().same_as(&E::new("Hi", "您好")));
    let book = QuickPhraseBook::new(QuickPhraseTable::default(), vec![hi(), E::new("HI", "你好")], HashMap::new());
    assert_eq!(book.mine(), vec![hi()]);
}

#[test]
fn used_file_keeps_only_entries_still_there() {
    let used = HashMap::from([(gh(), 5), (addr(), 9), (E::new("gone", "x\ty"), 7)]);
    let text = files::format_used(&used, &[gh(), addr()]);
    assert_eq!(files::parse_used(&text), HashMap::from([(gh(), 5), (addr(), 9)]));
    let one = files::format_used(&HashMap::from([(gh(), 5)]), &[gh()]);
    assert_eq!(files::parse_used(&format!("x\tgh\tz\n{one}bad\n")), HashMap::from([(gh(), 5)]));
    let tabbed = E::new("t", "a\tb");
    let t = HashMap::from([(tabbed.clone(), 1)]);
    assert_eq!(files::parse_used(&files::format_used(&t, &[tabbed])), t);
}

#[test]
fn import_skips_duplicates_too_long_and_bad_keys() {
    let long = E::new("long", &"x".repeat(MAX_CONTENT + 1));
    let longest = E::new("longest", &"x".repeat(MAX_CONTENT));
    let lines = vec![
        gh(),
        E::new("GH", &gh().content),
        addr(),
        addr(),
        long,
        longest.clone(),
        E::new(&"x".repeat(31), "long"),
        E::new("e", ""),
        E::new(&"y".repeat(31), ""),
    ];
    let merged = files::merge(&[gh()], &lines, &[], &[]);
    assert_eq!(merged.entries, vec![gh(), addr(), longest]);
    assert_eq!((merged.duplicates, merged.too_long, merged.bad_key), (3, 1, 1));
    assert_eq!(files::merge(&[gh()], &[E::new("gh", "x")], &[], &[]).entries.len(), 2);
    assert!(files::valid_key(&"x".repeat(30)));
    assert!(!files::valid_key(""));
}

#[test]
fn mine_in_order_of_use_then_file_order() {
    let book = QuickPhraseBook::new(QuickPhraseTable::default(), vec![gh(), addr(), hi()], HashMap::from([(hi(), 3)]));
    assert_eq!(book.mine(), vec![hi(), gh(), addr()]);
    book.use_entry(&addr(), 10);
    assert_eq!(book.mine(), vec![addr(), hi(), gh()]);
    book.use_entry(&E::new("no", "such"), 20);
    assert_eq!(book.mine(), vec![addr(), hi(), gh()]);
}

#[test]
fn load_reads_mine_used_and_disables_only_from_the_users_directory() {
    let built_in = Mem(vec![
        ("data/quickphrase.d/emoji.mb", "happy :)\n".into()),
        ("data/quickphrase.d/latex.mb", "\\alpha α\n".into()),
    ]);
    let user = Mem(vec![
        ("data/quickphrase.d/mine.mb", files::format_mine(&[gh(), addr()], &[])),
        ("data/quickphrase.d/mine.used", files::format_used(&HashMap::from([(addr(), 1)]), &[addr()])),
        ("data/quickphrase.d/latex.mb.disable", String::new()),
        ("data/quickphrase.d/emoji.mb", "sad :(\n".into()),
    ]);
    let book = QuickPhraseBook::load(Some(&user), &built_in);
    assert_eq!(book.mine(), vec![addr(), gh()]);
    let entries = |b: &QuickPhraseBook| b.built_in.entries().map(|(k, v)| pair(k, v)).collect::<Vec<_>>();
    assert_eq!(entries(&book), vec![pair("happy", ":)")]);
    assert_eq!(entries(&QuickPhraseBook::load(None, &built_in)), vec![pair("\\alpha", "α"), pair("happy", ":)")]);
}

pub fn find_book() -> QuickPhraseBook {
    let t = Mem(vec![("data/quickphrase.d/t.mb", "ghost 👻\nHi hello\nhi lower\n".into())]);
    QuickPhraseBook::new(QuickPhraseTable::load(&[&t]), vec![gh(), addr(), hi()], HashMap::new())
}

#[test]
fn find_matches_keys_start_case_aside_mine_first() {
    let book = find_book();
    let found =
        |typed: &[HashSet<u32>], mine: bool| book.find(typed, mine).iter().map(|f| f.entry()).collect::<Vec<_>>();
    assert_eq!(found(&keys("gh"), true), vec![gh(), E::new("ghost", "👻")]);
    assert_eq!(book.find(&keys("gh"), true).iter().map(|f| f.mine).collect::<Vec<_>>(), vec![true, false]);
    assert_eq!(found(&keys("hi"), true), vec![hi(), E::new("hi", "lower")]);
    assert_eq!(found(&keys("gh"), false), vec![E::new("ghost", "👻")]);
    assert!(book.find(&[], true).is_empty());
    assert!(book.find(&keys("ghx"), true).iter().all(|f| !f.mine));
}

#[test]
fn excerpt_is_the_first_line_cut_by_width() {
    assert_eq!(excerpt::of("short", excerpt::WIDTH), "short");
    assert_eq!(excerpt::of("abcdefgh", 4), "abcd…");
    assert_eq!(excerpt::of("北京市海淀区", 5), "北京…");
    assert_eq!(excerpt::of("北京市\n海淀区", excerpt::WIDTH), "北京市⏎");
    assert_eq!(excerpt::of("abc\nd", 2), "ab…⏎");
    assert_eq!(excerpt::of("x\n", excerpt::WIDTH), "x");
    assert_eq!(excerpt::of("ｘ1ｙ", 3), "ｘ1…");
}

#[test]
fn a_clip_folder_is_one_line_of_twenty_and_none_of_the_rows_own() {
    use files::clip_folder;
    assert_eq!(clip_folder(" 工\n作\u{a0}"), Ok("工 作".into()));
    assert_eq!(clip_folder(&"👍".repeat(20)).unwrap().chars().count(), 20);
    assert_eq!(["", " \t", &"字".repeat(21)].map(clip_folder), [Err("invalid"), Err("invalid"), Err("invalid")]);
    assert_eq!(["号码", "連結", " all ", "no folder"].map(clip_folder), ["reserved"; 4].map(Err));
    // what does not show is no part of a name, but where an emoji is made of it
    for nothing in ["\u{200b}", "\u{3164}", "\0", "\u{202e}", "\u{200d}\u{fe0f}", " \u{feff} "] {
        assert_eq!(clip_folder(nothing), Err("invalid"), "{nothing:?}");
    }
    assert_eq!(clip_folder("\u{202e}工\u{200b}作\u{fe0f}\u{7}\u{200d}1\u{fe0f} "), Ok("工作1".into()));
    for emoji in ["👩\u{200d}💻", "❤\u{fe0f}\u{200d}🔥", "1\u{fe0f}\u{20e3}", "👍🏽", "🏴\u{e0067}\u{e0062}\u{e007f}"]
    {
        assert_eq!(clip_folder(emoji), Ok(emoji.into()));
    }
    assert_eq!(["链\u{200b}接", "Ａｌｌ", "ｎｏ　ｆｏｌｄｅｒ"].map(clip_folder), ["reserved"; 3].map(Err));
    assert_eq!(clip_folder("Ａ"), Ok("Ａ".into()));
    // one of 快速输入's own is no other's
    assert!(clip_folder("待补关键词").is_ok());
}
