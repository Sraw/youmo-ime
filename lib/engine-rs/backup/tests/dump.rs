//! A backup handed from platform to platform by `youmo-backup again`, each one's `dump` held to the first's.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use youmo_backup::{AppInfo, Entry, FORMAT, Item, Manifest, Source, write};
use youmo_engine::learn::backup::learn_backup::{BackupHead, ListedWord, bytes};
use youmo_engine::learn::record::{Code, First, LearnRecord, Mine, Word, Words};
use youmo_engine::learn::state::LearnState;

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_youmo-backup")).args(args).output().unwrap()
}

fn dump(backup: &Path) -> BTreeSet<String> {
    let o = run(&["dump", backup.to_str().unwrap()]);
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let text = String::from_utf8(o.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines.is_sorted());
    lines.into_iter().map(str::to_owned).collect()
}

fn learning() -> Vec<u8> {
    let t = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
    let mut state = LearnState::new();
    state.apply(&LearnRecord::PhraseRow { text: t("明天见"), count: 3, last_day: 1 });
    let (im, code, prev) = (t("wubi98"), t("aaaa"), t("你"));
    state.apply(&LearnRecord::TableBlockRow { im, code, text: t("恭恭敬敬") });
    state.apply(&LearnRecord::NoPredictRow { prev, text: t("妈") });
    state.apply(&LearnRecord::BuriedRow { text: t("哈哈哈") });
    let code = Code { kind: t("pinyin"), keys: t("shi") };
    let first = Words::new(vec![Word { text: t("事"), reading: t("shi") }]);
    let value = First { first: Some(first), set: vec![], last_day: 1, last_by: 1 };
    state.apply(&LearnRecord::FirstRow { code, prev: t(""), value });
    state.apply(&LearnRecord::MineRow {
        text: t("幽默猴"),
        value: Mine {
            reading: t("you'mo'hou"),
            how: 0,
            since: 1,
            since_seq: 1,
            last_used_day: 1,
            last_used_local_day: 1,
            last_by: 1,
        },
    });
    let head = BackupHead { time: 1, day: 1, install_id: 9, kind: BackupHead::SAVED, version: t("0.7.2") };
    bytes(&head, &state, &[ListedWord::new(t("幽默"), t("you'mo"))], &[], None, &[]).unwrap()
}

fn first(at: &Path) {
    let theme = youmo_scene::built_in::theme("pixel").unwrap().replacen("name=\"pixel\"", "name=\"薄荷\"", 1);
    let settings = r#"{"v":1,"values":{"auto_pairs":false,"normal_mode_theme":"user:mint#light"}}"#;
    let files: [(&str, &str, Vec<u8>); 7] = [
        ("settings", "settings.json", settings.into()),
        (
            "input-methods",
            "input-methods.json",
            r#"{"v":1,"enabled":["engine-stroke","keyboard-us","engine-t9","engine-pinyin"],
                "offered":["engine-pinyin","engine-t9","engine-stroke","keyboard-us"]}"#
                .into(),
        ),
        ("learning", "words/learning.fxlb", learning()),
        ("english-blocked", "words/words.en.blocked", "teh\n".into()),
        ("customphrase", "data/pinyin/customphrase", "短语".into()),
        ("theme", "themes/mint/theme.xml", theme.into()),
        ("favorites", "clipboard/favorites.json", "{\"v\":1,\"items\":[{\"text\":\"收藏\",\"time\":1}]}\n".into()),
    ];
    let items = files.iter().map(|(kind, path, _)| Item {
        kind: kind.to_string(),
        path: path.strip_suffix("theme.xml").unwrap_or(path).to_string(),
        v: 1,
        ..Item::default()
    });
    let app = AppInfo { platform: "android".into(), version: "0.7.2".into(), build: 1, package: None };
    let m = Manifest { format: FORMAT, app, created: 7, owns: vec![], items: items.collect() };
    let entries = files.into_iter().enumerate();
    let entries = entries.map(|(item, (_, name, b))| Entry { name: name.into(), item, source: Source::Bytes(b) });
    fs::write(at, write(Vec::new(), m, entries.collect()).unwrap().0).unwrap();
}

#[test]
fn a_backup_handed_round_the_platforms_holds_the_same() {
    let dir = tempfile::TempDir::new().unwrap();
    let p = |n: &str| dir.path().join(n);
    first(&p("0"));
    let again = |platform: &str, from: &str, to: &str| {
        let [from, out, phone] = [p(from), p(to), p(&format!("phone-{to}"))].map(|p| p.to_str().unwrap().to_owned());
        let o = run(&["again", platform, &from, &phone, &out]);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        dump(Path::new(&out))
    };
    let android = again("android", "0", "1");
    for line in [
        "setting\tauto_pairs=false",
        "setting\tnormal_mode_theme=\"user:theme-ae506736#light\"",
        "input-methods\t[\"engine-stroke\",\"keyboard-us\",\"engine-t9\",\"engine-pinyin\"]",
        "phrase\t明天见\t\t3",
        "table-blocked\t恭恭敬敬\twubi98:aaaa\t1",
        "no-predict\t你 妈\t\t1",
        "deleted\t哈哈哈\t\t1",
        "first\t事\tpinyin:shi \t0",
        "mine\t幽默猴\tyou'mo'hou\t0",
        "added\t幽默\tyou'mo\t1",
        "theme\ttheme-ae506736\t薄荷",
    ] {
        assert!(android.contains(line), "{line}: {android:#?}");
    }
    assert_eq!(again("android", "1", "2"), android);
    assert!(fs::read(p("1")).unwrap() == fs::read(p("2")).unwrap());

    for (platform, to) in [("ios", "3"), ("ohos", "4")] {
        let theirs = again(platform, "1", to);
        assert!(theirs.is_subset(&android), "{:#?}", theirs.difference(&android));
        let lost: Vec<&String> = android.difference(&theirs).filter(|l| !l.starts_with("setting\t")).collect();
        assert!(lost.len() == 1 && lost[0].starts_with("file\tclipboard/favorites.json\t"), "{lost:?}");
        assert_eq!(again(platform, to, &format!("{to}-again")), theirs);
    }
    // a computer has no keys on its screen, and gives back what was set of a phone's
    let windows = again("windows", "1", "5");
    let lost: Vec<&String> = android.difference(&windows).collect();
    // and a computer's own settings, which a phone skips
    let extra: Vec<&String> = windows.difference(&android).collect();
    assert!(extra.iter().all(|l| l.contains("desk_english_autocorrect") || l.contains("desk_shortcuts")), "{extra:#?}");
    // the phone's defaults of what a computer has its own default for are not taken
    let gone = |l: &String| {
        l.starts_with("file\tclipboard/favorites.json\t")
            || l.contains("candidates_window_font_size")
            || l == "setting\tPrediction=true"
            || l == "setting\tEnglishSuggest=true"
    };
    assert!(lost.iter().all(|l| gone(l)), "{lost:?}");
    let back = again("android", "5", "6");
    let lost: Vec<&String> = android.difference(&back).filter(|l| !l.starts_with("file\tclipboard/")).collect();
    assert!(lost.is_empty() && back.is_subset(&android), "{lost:?}");
}

#[test]
fn what_is_no_backup_is_told() {
    let f = tempfile::NamedTempFile::new().unwrap();
    for args in [&["dump", f.path().to_str().unwrap()][..], &["dump"], &[]] {
        let o = run(args);
        assert!(!o.status.success() && o.stdout.is_empty() && !o.stderr.is_empty());
    }
}
