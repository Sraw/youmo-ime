use super::{HELD_FILE, collect, settled, write_out};
use crate::inspect::tests::{
    Phone, ext, fxlb, ios, it, launch, layout_xml, phone, saved, theme_named, token, tree, written,
};
use crate::*;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use youmo_board::renamed_keys::KeyCopy;
use youmo_engine::pinyin::scheme_file::SchemeKeys;

const IMS: &str = r#"{"offered":["pinyin","wubi98","en"],"enabled":["en","pinyin"],"v":1}"#;

fn put(p: &Path, f: &str, bytes: impl AsRef<[u8]>) {
    fs::create_dir_all(p.join(f).parent().unwrap()).unwrap();
    fs::write(p.join(f), bytes).unwrap();
}

/// A phone with nothing of the user's on it.
fn empty() -> Phone {
    let ph = phone();
    for d in ["files/engine", "ext", "shared_prefs"] {
        fs::remove_dir_all(ph.dir.path().join(d)).unwrap();
    }
    fs::create_dir_all(ext(ph.dir.path())).unwrap();
    ph
}

fn pixel_named(name: &str) -> String {
    youmo_scene::built_in::theme("pixel").unwrap().replacen("name=\"pixel\"", &format!("name=\"{name}\""), 1)
}

/// One of every item on it.
fn full(dictionary: &[u8]) -> Phone {
    let ph = empty();
    let p = ph.dir.path();
    for (f, b) in [
        ("files/engine/words.en.blocked", "teh\n"),
        ("files/engine/learn.log", "the engine's, in no backup"),
        ("files/engine/auxcode.txt", "啊=kk\n"),
        ("files/engine/shuangpin/ABC.youmosp.new", "half written"),
        ("files/engine/shuangpin/known.tsv", "000000000000000a\tABC\t智能ABC\n"),
        ("ext/data/pinyin/customphrase", "yx=1\n我的邮箱"),
        ("ext/data/pinyin/commonwords.txt", "常用"),
        ("ext/data/pinyin/rarechars.txt", ""),
        ("ext/data/voice/writing.txt", "写法"),
        ("ext/data/data/quickphrase.d/快捷.mb", "a 甲"),
        ("ext/data/data/quickphrase.d/off.mb.disable", "a 甲"),
        ("ext/data/pinyin/dictionaries/计算机 词库.txt.gz", "gz"),
        ("ext/data/pinyin/dictionaries/x.dict", "compiled"),
        ("ext/config/conf/punctuation.conf", "[x]"),
        ("ext/config/conf/chttrans.conf", "[y]"),
        ("ext/config/conf/pinyin.conf", "not one of the shared"),
    ] {
        put(p, f, b);
    }
    put(p, "files/engine/shuangpin/ABC.youmosp", SchemeKeys::ready("ABC").unwrap().write("智能ABC", "ABC"));
    put(p, "ext/data/pinyin/dictionaries/大.txt", dictionary);
    put(p, "ext/theme/v4/薄荷/theme.xml", pixel_named("薄荷"));
    put(p, "ext/theme/v4/薄荷/layouts/qwerty.xml", "<layout/>");
    put(p, "ext/theme/v4/薄荷/.checked", "the app's stamp");
    put(p, "ext/theme/v4/薄荷/old.jpg", "a picture it had before");
    put(p, "ext/theme/v4/night/theme.xml", theme_named("night"));
    put(p, "files/layouts/tide-18.xml", layout_xml("tide-18"));
    ph
}

fn own(settings: Value) -> Own {
    Own {
        created: 7,
        settings_json: json!({"v": 1, "values": settings}).to_string(),
        input_methods_json: IMS.into(),
        learning: Some(fxlb()),
        ..Own::default()
    }
}

fn chosen() -> Value {
    json!({"light_mode_theme": "薄荷#light", "dark_mode_theme": "night", "normal_mode_theme": "素雅#dark",
        "auto_pairs": false, "floating_portrait_x": 0.30000001192092896, "pid": 7, "keyboard_layouts_offered": ""})
}

fn favorite(text: &str, time: i64, sensitive: bool) -> Favorite {
    Favorite { text: text.into(), time, sensitive, folder: String::new() }
}

fn exported(ph: &Phone, own: Own) -> (Vec<u8>, Summary) {
    let out = tempfile::NamedTempFile::new().unwrap();
    let s = export(&ph.roots, &ph.caps, own, out.path()).unwrap();
    (fs::read(out.path()).unwrap(), s)
}

#[derive(Default)]
struct Files(BTreeMap<String, Vec<u8>>, String);

impl Sink for Files {
    fn open(&mut self, name: &str, _: usize, _: bool) -> Result<(), Refusal> {
        self.1 = name.to_owned();
        self.0.insert(name.to_owned(), Vec::new());
        Ok(())
    }
    fn write(&mut self, bytes: &[u8]) -> Result<(), Refusal> {
        self.0.get_mut(&self.1).unwrap().extend_from_slice(bytes);
        Ok(())
    }
    fn close(&mut self) -> Result<(), Refusal> {
        Ok(())
    }
}

fn opened(zip: &[u8]) -> (Manifest, BTreeMap<String, Vec<u8>>) {
    let mut f = Files::default();
    (read(zip, &mut f).unwrap(), f.0)
}

fn values(zip: &[u8]) -> Value {
    serde_json::from_slice::<Value>(&opened(zip).1["settings.json"]).unwrap()["values"].take()
}

/// `zip` restored on `ph`, and what its platform then has to hand in; what was skipped.
fn restored(ph: &Phone, zip: &[u8]) -> (Own, Vec<Skip>) {
    let p = inspect(saved(zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    let favorites =
        fs::read(ph.roots.primary().join(RESTORE_DIR).join("t1").join(STAGING).join("clipboard/favorites.json"));
    let favorites: Value = favorites.map_or(json!({"items": []}), |b| serde_json::from_slice(&b).unwrap());
    let local = LocalState { settings_json: "{}".into(), input_methods_json: IMS.into() };
    prepare(&ph.roots, &token(), &local, vec![]).unwrap();
    let mut pending = commit(&ph.roots, &token()).unwrap();
    let mut own = Own { created: 7, ..Own::default() };
    while let Some(s) = pending.steps.first().cloned() {
        own.settings_json = pending.settings_json.clone().unwrap_or(own.settings_json);
        own.input_methods_json = pending.input_methods_json.clone().unwrap_or(own.input_methods_json);
        pending = platform_step_done(&ph.roots, &pending.turn, &s).unwrap();
    }
    assert!(!pending.still_pending);
    let items = favorites["items"].as_array().unwrap().iter();
    own.favorites = items.map(|f| favorite(f["text"].as_str().unwrap(), f["time"].as_i64().unwrap(), false)).collect();
    // the engine's merge
    let engine = &ph.roots.root(RootId::Engine).path;
    for stash in disk::names(&engine.join("learn.restore")).unwrap_or_default() {
        let stash = engine.join("learn.restore").join(stash);
        own.learning = fs::read(stash.join("learning.fxlb")).ok();
        if stash.join("words.en.blocked").exists() {
            fs::rename(stash.join("words.en.blocked"), engine.join("words.en.blocked")).unwrap();
        }
    }
    // none where the backup has no learning
    if engine.join("learn.restore").exists() {
        fs::remove_dir_all(engine.join("learn.restore")).unwrap();
    }
    (own, p.skip)
}

// @Uat("PR-10", "PR-77", "QU-16")
#[test]
fn a_backup_restored_on_an_empty_phone_is_written_again_the_same() {
    let a = full(b"d");
    let first = || Own { favorites: vec![favorite("收藏", 5, false), favorite("b", 9, false)], ..own(chosen()) };
    let (zip, summary) = exported(&a, first());
    assert!(exported(&a, first()).0 == zip, "the same content is the same bytes");
    assert_eq!(summary.lacks, []);
    for k in ALL.into_iter().filter(|k| *k != ItemKind::Android) {
        assert!(summary.items.get(&k).is_some_and(|n| *n > 0), "{k:?}");
    }

    let b = empty();
    let (again, skip) = restored(&b, &zip);
    assert_eq!(skip, []);
    assert!(exported(&b, again).0 == zip, "android to android");

    // an iPhone in between: what it has none of is gone, the rest as it was
    let mut phone = empty();
    phone.caps = ios(phone.caps);
    let (theirs, _) = restored(&phone, &zip);
    let (from_phone, summary) = exported(&phone, theirs);
    assert_eq!(summary.lacks, []);
    let c = empty();
    let (back, skip) = restored(&c, &from_phone);
    assert_eq!(skip, []);
    let (was, now) = (opened(&zip).1, opened(&exported(&c, back).0).1);
    for (name, bytes) in was.iter().filter(|(n, _)| *n != "settings.json" && *n != "clipboard/favorites.json") {
        assert!(now.get(name) == Some(bytes), "{name}");
    }
}

// @Uat("PR-10", "PR-77")
#[test]
fn a_restore_puts_the_backups_settings_and_phrases_over_the_phones() {
    let phrases = "ext/data/pinyin/customphrase";
    let a = full(b"d");
    put(a.dir.path(), phrases, "dz,1=北京市海淀区\n");
    let (zip, _) = exported(&a, own(chosen()));
    let b = full(b"another");
    put(b.dir.path(), phrases, "yx,1=test@example.com\n");
    let (now, skip) = restored(&b, &zip);
    assert_eq!(skip, []);
    assert_eq!(fs::read_to_string(b.dir.path().join(phrases)).unwrap(), "dz,1=北京市海淀区\n");
    assert_eq!(values(&exported(&b, now).0), values(&zip));
}

// what was copied lately is in no backup, so that a restore has none to put over the phone's
// @Uat("PR-10", "PR-77")
#[test]
fn of_the_clipboard_only_the_favorites_are_in_a_backup() {
    let kept = Own { favorites: vec![favorite("收藏", 5, false)], ..own(chosen()) };
    let files = opened(&exported(&full(b"d"), kept).0).1;
    let clipboard: Vec<&String> = files.keys().filter(|n| n.contains("clip")).collect();
    assert_eq!(clipboard, ["clipboard/favorites.json"]);
}

#[test]
fn a_large_dictionary_goes_there_and_back() {
    let mut dictionary = Vec::new();
    for i in 0..1_500_000u32 {
        dictionary.extend_from_slice(format!("词{} ci {i}\n", i.wrapping_mul(2_654_435_761)).as_bytes());
    }
    assert!(dictionary.len() > 30 << 20);
    let (zip, _) = exported(&full(&dictionary), own(json!({})));
    let b = empty();
    let (again, _) = restored(&b, &zip);
    assert!(exported(&b, again).0 == zip);
}

#[test]
fn a_backup_has_the_phones_files_and_every_setting() {
    let ph = full(b"d");
    let (zip, _) = exported(&ph, own(chosen()));
    let (m, files) = opened(&zip);
    let names: Vec<&str> = files.keys().map(String::as_str).collect();
    assert_eq!(
        names,
        [
            "config/conf/chttrans.conf",
            "config/conf/punctuation.conf",
            "data/pinyin/commonwords.txt",
            "data/pinyin/customphrase",
            "data/pinyin/dictionaries/大.txt",
            "data/pinyin/dictionaries/计算机 词库.txt.gz",
            "data/pinyin/rarechars.txt",
            "data/quickphrase.d/快捷.mb",
            "data/voice/writing.txt",
            "engine/auxcode.txt",
            "engine/shuangpin/ABC.youmosp",
            "engine/shuangpin/known.tsv",
            "input-methods.json",
            "layouts/tide-18.xml",
            "quickphrase/state.json",
            "settings.json",
            "themes/night/theme.xml",
            "themes/theme-ae506736/layouts/qwerty.xml",
            "themes/theme-ae506736/theme.xml",
            "words/learning.fxlb",
            "words/words.en.blocked",
        ]
    );
    assert_eq!(m.owns, ["customphrase", "commonwords", "rarechars", "voice-writing", "quickphrase", "fcitx-config"]);
    let mint = m.items.iter().find(|i| i.path == "themes/theme-ae506736/").unwrap();
    assert_eq!((mint.id.as_deref(), mint.name.as_deref()), (Some("theme-ae506736"), Some("薄荷")));

    let v = values(&zip);
    assert_eq!(v["light_mode_theme"], "user:theme-ae506736#light");
    assert_eq!(v["dark_mode_theme"], "user:night");
    assert_eq!(v["normal_mode_theme"], "suya#dark", "a built-in pack by its id");
    assert_eq!(v["auto_pairs"], false);
    assert_eq!(v["floating_portrait_x"], 0.3);
    assert_eq!(v["handwriting_open"], false, "one not stored is at its default");
    for never in ["pid", "keyboard_layouts_offered"] {
        assert!(v.get(never).is_none(), "{never}");
    }
    let defs = youmo_settings::schema::schema();
    let all = defs.iter().filter(|d| d.carried() && d.platforms.contains(&"android")).count();
    assert_eq!(v.as_object().unwrap().len(), all - 1);
}

#[test]
fn a_sensitive_favorite_is_in_no_backup() {
    let ph = empty();
    let favorites = vec![
        favorite("密码 hunter2", 3, true),
        favorite("地址", 1, false),
        favorite("地址", 4, false),
        // copied again from an app that does not mark it
        favorite("密码 hunter2", 8, false),
        favorite("电话", 6, false),
    ];
    let (zip, s) = exported(&ph, Own { favorites, ..own(json!({})) });
    let (m, files) = opened(&zip);
    let got: Value = serde_json::from_slice(&files["clipboard/favorites.json"]).unwrap();
    assert_eq!(got, json!({"v": 1, "items": [{"text": "电话", "time": 6}, {"text": "地址", "time": 4}]}));
    assert_eq!(s.items[&ItemKind::Favorites], 2);
    assert!(files.values().all(|b| !String::from_utf8_lossy(b).contains("hunter2")));
    assert!(!m.to_json().contains("hunter2") && !format!("{s:?}").contains("hunter2"));
    let (zip, s) = exported(&ph, Own { favorites: vec![favorite("x", 1, true)], ..own(json!({})) });
    assert!(!opened(&zip).1.contains_key("clipboard/favorites.json") && s.lacks.is_empty());

    // past what a reader takes, the latest
    let big = |t: i64| favorite(&format!("{t}{}", "字".repeat(500_000)), t, false);
    let (zip, s) = exported(&ph, Own { favorites: (1..=4).map(big).collect(), ..own(json!({})) });
    let got: Value = serde_json::from_slice(&opened(&zip).1["clipboard/favorites.json"]).unwrap();
    let times: Vec<_> = got["items"].as_array().unwrap().iter().map(|f| f["time"].as_i64().unwrap()).collect();
    assert_eq!(times, [4, 3]);
    assert_eq!(s.lacks, [Lacks { kind: ItemKind::Favorites, why: Why::TooBig, what: "2".into() }]);
}

#[test]
fn androids_own_files_without_its_clipboard_or_its_packs() {
    let ph = empty();
    let p = ph.dir.path();
    put(p, "f", "x");
    put(p, "custom/theme.xml", pixel_named("自制"));
    let names = [
        "shared_prefs/p.xml",
        "databases/clbdb",
        "databases/clbdb-wal",
        "external/theme/v4/mine/theme.xml",
        "engine/learn.restore/1/learning.fxlb",
        "external/data/data/quickphrase.d/off.mb.disable",
    ];
    let mut android: Vec<_> = names.iter().map(|n| (n.to_string(), p.join("f"))).collect();
    android.push(("external/空".into(), p.join("custom")));
    let custom_themes = vec![CustomTheme { name: "自制".into(), pack: p.join("custom") }];
    let own = Own {
        android,
        custom_themes,
        package: Some("io.github.sraw.youmo".into()),
        ..own(json!({"normal_mode_theme": "自制#light"}))
    };
    let (zip, _) = exported(&ph, own);
    let (m, files) = opened(&zip);
    let android: Vec<&str> = files.keys().filter_map(|n| n.strip_prefix("android/")).collect();
    assert_eq!(android, ["external/data/data/quickphrase.d/off.mb.disable", "external/空/", "shared_prefs/p.xml"]);
    let theme = m.items.iter().find(|i| i.kind == "theme").unwrap();
    assert_eq!((theme.path.as_str(), theme.from_custom.as_deref()), ("themes/theme-b7fdc82c/", Some("自制")));
    assert_eq!(values(&zip)["normal_mode_theme"], "user:theme-b7fdc82c#light");
    assert_eq!(m.app.package.as_deref(), Some("io.github.sraw.youmo"));
    // Android has the theme itself: its pack is not left for the old rules to restore beside it
    let (to, t) = (phone(), Token::new("t").unwrap());
    assert_eq!(inspect(saved(&zip).path(), &to.caps, &to.roots, &t, &launch()).unwrap().rules, Rules::AndroidSame);
    assert!(!tree(to.dir.path()).keys().any(|p| p.to_string_lossy().contains("theme-b7fdc82c")));
    prepare(&to.roots, &t, &LocalState::default(), vec![]).unwrap();
}

// handed every file of the phone's, as Android does
// @Uat("ST-371")
#[test]
fn a_file_is_in_the_backup_once() {
    let ph = full(b"d");
    let p = ph.dir.path();
    // .MB is no quick phrase's, and on the next phone x.mb's place
    put(p, "ext/data/data/quickphrase.d/x.mb", "x");
    put(p, "ext/data/data/quickphrase.d/x.MB.off", "x");
    let data = [
        "pinyin/customphrase",
        "data/quickphrase.d/x.mb",
        "data/quickphrase.d/off.mb.disable",
        "pinyin/dictionaries/大.txt",
    ];
    let mut android: Vec<_> =
        data.iter().map(|f| (format!("external/data/{f}"), ext(p).join("data").join(f))).collect();
    android.push(("external/data/data/quickphrase.d/X.MB".into(), ext(p).join("data/data/quickphrase.d/x.MB.off")));
    android.push(("external/config/conf/chttrans.conf".into(), ext(p).join("config/conf/chttrans.conf")));
    android.push(("engine/words.en.blocked".into(), p.join("files/engine/words.en.blocked")));
    android.push(("engine/auxcode.txt".into(), p.join("files/engine/auxcode.txt")));
    android.push(("layouts/tide-18.xml".into(), p.join("files/layouts/tide-18.xml")));
    android.push(("shared_prefs/gone".into(), p.join("none")));
    let (zip, s) = exported(&ph, Own { android: android.clone(), ..own(json!({})) });
    let (_, files) = opened(&zip);
    let own_files = |files: &BTreeMap<String, Vec<u8>>| -> Vec<String> {
        files.keys().filter_map(|n| n.strip_prefix("android/")).map(str::to_owned).collect()
    };
    assert_eq!(own_files(&files), ["external/data/data/quickphrase.d/off.mb.disable"]);
    assert_eq!(s.lacks.len(), 1, "{:?}", s.lacks);
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    // without the learning its words are Android's own
    let (zip, _) = exported(&ph, Own { android, learning: None, ..own(json!({})) });
    assert!(own_files(&opened(&zip).1).contains(&"engine/words.en.blocked".to_owned()));
}

#[test]
fn what_a_restore_will_lack_is_told() {
    let ph = empty();
    let p = ph.dir.path();
    put(p, "ext/data/pinyin/customphrase", vec![b'a'; 17 << 20]);
    put(p, "ext/theme/v4/Mint/theme.xml", theme_named("Mint"));
    put(p, "ext/theme/v4/later/theme.xml", "<later/>");
    put(p, "ext/theme/v4/later/pic.png", "png");
    put(p, "files/layouts/My Own.xml", layout_xml("x"));
    put(p, "f", "x");
    put(p, "pack/theme.xml", theme_named("mint"));
    if let Err(e) = youmo_os_file::testing::link_file(&p.join("f"), &p.join("ext/data/pinyin/commonwords.txt")) {
        assert!(youmo_os_file::testing::no_privilege(&e), "{e}");
        eprintln!("skipped: Windows makes a symlink only with the privilege (Developer Mode)");
        return;
    }
    let android = vec![("shared_prefs/A.xml".into(), p.join("f")), ("shared_prefs/a.xml".into(), p.join("f"))];
    let custom_themes = vec![CustomTheme { name: "mint".into(), pack: p.join("pack") }];
    let settings = json!({"auto_pairs": "埋下的词", "light_mode_theme": "没有的", "dark_mode_theme": "later#dark",
        "normal_mode_theme": "amoled-black#light"});
    let (zip, s) = exported(&ph, Own { android, custom_themes, ..own(settings) });
    let lacks: Vec<_> = s.lacks.iter().map(|l| (l.kind, l.why, l.what.as_str())).collect();
    assert_eq!(
        lacks,
        [
            (ItemKind::CustomPhrase, Why::TooBig, "data/pinyin/customphrase"),
            (ItemKind::Layout, Why::Name, "My Own"),
            (ItemKind::Settings, Why::BadValue, "auto_pairs"),
            (ItemKind::Settings, Why::ThemeMissing, "light_mode_theme"),
            (ItemKind::Android, Why::Name, "android/shared_prefs/a.xml"),
        ]
    );
    let owns = opened(&zip).0.owns;
    assert!(!owns.contains(&"customphrase".into()), "too big to back up is not emptied: {owns:?}");
    assert!(owns.contains(&"rarechars".into()), "none here is: {owns:?}");
    let (_, files) = opened(&zip);
    assert!(files.contains_key("data/pinyin/customphrase"), "lacked, a restore would take it for emptied");
    assert!(files.contains_key("themes/later/pic.png"), "a later app's theme whole");
    assert!(!files.contains_key("data/pinyin/commonwords.txt"), "no link followed");
    let v = values(&zip);
    assert_eq!(v["dark_mode_theme"], "user:later#dark");
    assert_eq!(v["normal_mode_theme"], "amoled-black", "its one version, as it is shown");
    for k in ["auto_pairs", "light_mode_theme"] {
        assert!(v.get(k).is_none(), "{k}: no default over the next phone's own");
    }
}

#[test]
fn no_backup_of_a_phone_half_there() {
    let ph = full(b"d");
    let out = ph.dir.path().join("out");
    let gone = inspect::tests::roots_of(ph.dir.path(), None);
    assert!(matches!(export(&gone, &ph.caps, own(json!({})), &out), Err(BackupError::Unavailable)));
    let bad = Own { learning: Some(b"x".to_vec()), ..own(json!({})) };
    assert!(matches!(export(&ph.roots, &ph.caps, bad, &out), Err(BackupError::Invalid(_))));
    assert!(!out.exists());
    let (zip, _) = exported(&ph, own(json!({})));
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    let local = LocalState { settings_json: "{}".into(), input_methods_json: IMS.into() };
    prepare(&ph.roots, &token(), &local, vec![]).unwrap();
    let begun = collect(&ph.roots, &ph.caps, own(json!({}))).unwrap();
    assert!(!commit(&ph.roots, &token()).unwrap().steps.is_empty());
    assert!(matches!(write_out(&ph.roots, begun, &out), Err(BackupError::Busy)), "committed while it was written");
    assert!(out.exists());
    assert!(matches!(export(&ph.roots, &ph.caps, own(json!({})), &out), Err(BackupError::Busy)));
    assert!(!out.exists(), "an earlier backup is not taken for this one");
    let part = ph.dir.path().join("out.part");
    assert!(!part.exists());
    // one cut short by a panic, as the door catches it
    let cut = std::panic::catch_unwind(|| {
        let _part = super::Part(part.clone());
        fs::write(&part, b"PK").unwrap();
        panic!("cut short");
    });
    assert!(cut.is_err() && !part.exists());

    // one that fails while it is written: a file read only then, which does not open
    let ph = full(b"d");
    let (out, part) = (ph.dir.path().join("out"), ph.dir.path().join("out.part"));
    let large = ph.dir.path().join("large");
    put(ph.dir.path(), "large", vec![b'a'; HELD_FILE as usize + 1]);
    let android = || Own { android: vec![("shared_prefs/large".into(), large.clone())], ..own(json!({})) };
    export(&ph.roots, &ph.caps, android(), &out).unwrap();
    assert!(out.exists() && !part.exists());
    youmo_os_file::testing::set_mode(&large, 0o000);
    // root opens it all the same
    if fs::File::open(&large).is_err() {
        assert!(export(&ph.roots, &ph.caps, android(), &out).is_err());
        assert!(!out.exists() && !part.exists(), "neither the earlier backup nor this one cut short");
    } else {
        eprintln!("skipped: a file that does not open, as root");
    }
    youmo_os_file::testing::set_mode(&large, 0o644);

    let ph = full(b"d");
    let mut begun = collect(&ph.roots, &ph.caps, own(json!({}))).unwrap();
    // of what is held in memory alone: the rest fails by itself
    begun.0.items.clear();
    begun.1.entries.clear();
    let external = ph.roots.volumes()[1].clone().unwrap();
    fs::remove_dir_all(external).unwrap();
    assert!(matches!(write_out(&ph.roots, begun, &out), Err(BackupError::Unavailable)), "taken out meanwhile");
}

/// The keyboard types on while the dictionaries are packed.
#[test]
fn a_small_file_written_meanwhile_is_as_it_was() {
    let ph = full(b"d");
    let p = ph.dir.path();
    put(p, "prefs.xml", "before");
    put(p, "large", vec![b'a'; HELD_FILE as usize + 1]);
    let android = |f: &str| Own { android: vec![(format!("shared_prefs/{f}"), p.join(f))], ..own(json!({})) };
    let begun = collect(&ph.roots, &ph.caps, android("prefs.xml")).unwrap();
    put(p, "prefs.xml", "after it");
    put(p, "ext/data/data/quickphrase.d/快捷.mb", "b 乙乙");
    fs::remove_file(p.join("ext/data/pinyin/customphrase")).unwrap();
    let out = p.join("out");
    write_out(&ph.roots, begun, &out).unwrap();
    let (_, files) = opened(&fs::read(&out).unwrap());
    assert_eq!(files["android/shared_prefs/prefs.xml"], b"before");
    assert_eq!(files["data/quickphrase.d/快捷.mb"], "a 甲".as_bytes());
    assert_eq!(files["data/pinyin/customphrase"], "yx=1\n我的邮箱".as_bytes());

    let (_, w) = collect(&ph.roots, &ph.caps, android("large")).unwrap();
    let large = w.entries.iter().find(|e| e.name == "android/shared_prefs/large").unwrap();
    assert!(matches!(large.source, Source::File(_)), "not all in memory");
}

/// A file renamed away and written anew, as Android's preferences are.
#[test]
fn a_file_being_replaced_is_waited_for() {
    let dir = tempfile::TempDir::new().unwrap();
    let f = dir.path().join("p.xml");
    let writer = std::thread::spawn({
        let f = f.clone();
        move || {
            std::thread::sleep(std::time::Duration::from_millis(10));
            fs::write(f.with_extension("new"), "x").unwrap();
            fs::rename(f.with_extension("new"), f).unwrap();
        }
    });
    assert_eq!(settled(&f).unwrap(), b"x");
    writer.join().unwrap();
    assert!(settled(&dir.path().join("none")).is_err());
}

#[test]
fn no_quick_phrase_is_no_item() {
    let a = empty();
    put(a.dir.path(), "ext/data/data/quickphrase.d/emoji.mb.disable", "");
    let mut phone = empty();
    phone.caps = ios(phone.caps);
    fs::create_dir_all(ext(phone.dir.path()).join("data/data/quickphrase.d")).unwrap();
    put(phone.dir.path(), "files/engine/words.en.blocked", "teh\n");
    let mine = || {
        let b = empty();
        put(b.dir.path(), "ext/data/data/quickphrase.d/mine.mb", "a 甲");
        b
    };
    let (zip, _) = exported(&a, own(json!({})));
    assert!(!opened(&zip).0.items.iter().any(|i| i.kind == ItemKind::QuickPhrase.name()));
    let b = mine();
    let p = inspect(saved(&zip).path(), &b.caps, &b.roots, &token(), &launch()).unwrap();
    assert!(p.restore.iter().any(|r| r.kind == ItemKind::QuickPhrase && r.how == How::Clear), "{:?}", p.restore);

    let (zip, _) = exported(&phone, own(json!({})));
    let b = mine();
    restored(&b, &zip);
    assert!(b.dir.path().join("ext/data/data/quickphrase.d/mine.mb").exists(), "an iPhone has none to empty it by");
}

/// An App theme's pack has its name tidied: its id is of that name, the settings still by the App's.
#[test]
fn an_app_themes_id_is_its_packs() {
    let ph = empty();
    let p = ph.dir.path();
    put(p, "pack/theme.xml", pixel_named("自制"));
    fs::create_dir_all(p.join("ext/theme/v4/自制")).unwrap();
    let custom = |name: &str| CustomTheme { name: name.into(), pack: p.join("pack") };
    let custom_themes = vec![custom(".自制"), custom("自制")];
    let (zip, s) = exported(&ph, Own { custom_themes, ..own(json!({"normal_mode_theme": ".自制#light"})) });
    let m = opened(&zip).0;
    let themes: Vec<_> = m.items.iter().filter(|i| i.kind == "theme").collect();
    assert_eq!(themes.len(), 1);
    assert_eq!((themes[0].id.clone(), themes[0].from_custom.as_deref()), (Some(theme_id("自制")), Some(".自制")));
    assert_eq!(s.lacks, [], "whole under android/");
    assert_eq!(values(&zip)["normal_mode_theme"], format!("user:{}#light", theme_id("自制")));
}

#[test]
fn a_themes_id_is_its_names_alone() {
    assert_eq!(theme_id("mine_2"), "mine_2");
    let ids = ["薄荷", "暗夜", "Mine", "MINE", "我的 mine"].map(theme_id);
    assert!(ids.iter().all(|i| valid_id(i)), "{ids:?}");
    assert_eq!(ids.iter().collect::<std::collections::BTreeSet<_>>().len(), ids.len());
    assert!(ids[2].starts_with("mine-"));
    assert!(valid_id(&theme_id(&"X".repeat(200))));
    assert_eq!(theme_id("e\u{301}"), theme_id("\u{e9}"), "a Mac's spelling");
}

#[test]
fn of_two_packs_of_one_name_the_one_android_lists_goes() {
    let ph = empty();
    let p = ph.dir.path();
    put(p, "ext/theme/v4/copy of 薄荷/theme.xml", pixel_named("薄荷"));
    put(p, "ext/theme/v4/薄荷/theme.xml", pixel_named("薄荷"));
    let (_, s) = exported(&ph, own(json!({})));
    assert_eq!(s.lacks, [Lacks { kind: ItemKind::Theme, why: Why::Name, what: "copy of 薄荷".into() }]);
}

/// Turned off on the phones: a dictionary, and two of the quick phrases' built-in tables; one phrase used last.
fn with_some_off() -> Phone {
    let ph = empty();
    for (f, b) in [
        ("data/pinyin/dictionaries/计算机 词库.txt.gz.disable", "gz"),
        ("data/pinyin/dictionaries/手写.txt.disable", "字"),
        ("data/data/quickphrase.d/mine.mb", MINE),
        ("data/data/quickphrase.d/mine.used", USED),
        ("data/data/quickphrase.d/emoji.mb.disable", ""),
        ("data/data/quickphrase.d/latex.mb.disable", ""),
    ] {
        put(&ext(ph.dir.path()), f, b);
    }
    put(ph.dir.path(), "files/engine/words.en.blocked", "teh\n");
    ph
}

const MINE: &str = "#youmo-quickphrase-v2\na 甲\nb 乙\n";
const USED: &str = "#youmo-quickphrase-used-v2\n99\tb\t乙\n";

fn phrases(ph: &Phone) -> BTreeMap<String, String> {
    let dir = ext(ph.dir.path()).join("data/data/quickphrase.d");
    disk::names(&dir).unwrap().into_iter().map(|n| (n.clone(), fs::read_to_string(dir.join(n)).unwrap())).collect()
}

fn on(mut ph: Phone, platform: Platform) -> Phone {
    if platform != Platform::Android {
        ph.caps = ios(ph.caps);
        ph.caps.platform = platform;
    }
    ph
}

const PLATFORMS: [Platform; 3] = [Platform::Android, Platform::Ios, Platform::Ohos];

// @Uat("ST-492")
#[test]
fn what_is_turned_off_is_off_on_the_next_phone_too() {
    for from in PLATFORMS {
        let a = on(with_some_off(), from);
        let (zip, summary) = exported(&a, own(json!({})));
        assert_eq!(summary.lacks, []);
        assert_eq!(summary.items[&ItemKind::Dictionary], 2);
        for to in PLATFORMS {
            let b = on(empty(), to);
            // the same dictionary, on there
            put(b.dir.path(), "ext/data/pinyin/dictionaries/手写.txt.gz", "old");
            let (_, skip) = restored(&b, &zip);
            // the settings each platform has alone, and nothing of these
            assert!(skip.iter().all(|s| s.kind == Some(ItemKind::Settings)), "{from:?} {to:?} {skip:?}");
            assert_eq!(phrases(&b), phrases(&a), "{from:?} {to:?}");
            let dictionaries = disk::names(&ext(b.dir.path()).join("data/pinyin/dictionaries")).unwrap();
            assert_eq!(dictionaries, ["手写.txt.disable", "计算机 词库.txt.gz.disable"], "{from:?} {to:?}");
        }
    }
}

/// The keys' settings a platform is handed as `zip` is restored there.
fn keys_restored(to: Platform, zip: &[u8]) -> [String; 2] {
    let (own, _) = restored(&on(empty(), to), zip);
    let v: Value = serde_json::from_str(&own.settings_json).unwrap();
    ["key_lists", "key_swipes"].map(|k| v["values"][k].as_str().unwrap_or_else(|| panic!("{to:?}: {v}")).to_string())
}

/// A backup of `from` with these texts as they are, no mark written: 0.8.0's.
fn with_keys(from: Platform, lists: &str, swipes: &str) -> Vec<u8> {
    let v = json!({"v": 1, "values": {"key_lists": lists, "key_swipes": swipes}}).to_string();
    written(from.name(), &["settings"], vec![it("settings", "settings.json")], &[("settings.json", v.as_bytes())])
}

const LISTS: &str = "@2\nfull/h\tset\t*\tx\nt9/2\tset\t*\ty\nfn/zero\tset\t*\tz";
const SWIPES: &str = "@1\tfirst-up\nfull/h.up\tcopy\nt9/2.up\tpaste\nfn/zero.up\tcut";

// @Uat("ST-610")
#[test]
fn keys_changed_on_a_phone_that_copies_none_are_not_copied_after_a_restore() {
    for from in [Platform::Ios, Platform::Ohos] {
        let made = json!({"key_lists": LISTS, "key_swipes": SWIPES});
        let (zip, _) = exported(&on(empty(), from), own(made));
        for (zip, by) in [(with_keys(from, LISTS, SWIPES), "0.8.0"), (zip, "now")] {
            for to in PLATFORMS {
                let [lists, swipes] = keys_restored(to, &zip);
                for t in [&lists, &swipes] {
                    assert!(!t.contains("luan17/") && !t.contains("stroke/"), "{from:?} {by} {to:?}: {t}");
                    assert!(t.contains("full/h") && t.contains("t9/2"), "{from:?} {by} {to:?}: {t}");
                }
                // what Android does at its next start
                for c in KeyCopy::ALL {
                    assert_eq!((c.lists(&lists), c.swipes(&swipes)), (None, None), "{from:?} {by} {to:?} {c:?}");
                }
            }
        }
    }
}

// @Uat("ST-610")
#[test]
fn keys_with_no_room_for_the_mark_in_a_backup_are_marked_on_android() {
    use youmo_settings::schema::LONG_TEXT_MAX;
    let line = |i: usize| format!("\nfull/key{i:05}\tset\t*\tx");
    let mut lists = "@2\nfull/h\tset\t*\tx".to_string();
    for i in 0.. {
        if lists.len() + line(i).len() > LONG_TEXT_MAX {
            break;
        }
        lists += &line(i);
    }
    assert!(KeyCopy::Luan17.lists(&lists).unwrap().len() > LONG_TEXT_MAX, "{}", lists.len());
    let [stored, _] = keys_restored(Platform::Android, &with_keys(Platform::Ios, &lists, SWIPES));
    assert!(stored.len() > lists.len() && !stored.contains("luan17/"));
    assert!(KeyCopy::ALL.into_iter().all(|c| c.lists(&stored).is_none()));
}

// @Uat("ST-610")
#[test]
fn an_old_androids_keys_are_copied_wherever_its_backup_is_restored() {
    let zip = with_keys(Platform::Android, LISTS, SWIPES);
    // Android's own restore takes its preferences, which its start copies
    for to in [Platform::Ios, Platform::Ohos] {
        let [lists, swipes] = keys_restored(to, &zip);
        for t in [&lists, &swipes] {
            for name in ["luan17/h", "stroke/2", "stroke/0"] {
                assert!(t.contains(name), "{to:?} {name}: {t}");
            }
        }
        // a key reset since is not copied again
        let reset = with_keys(Platform::Android, &lists.replace("luan17/h", "luan17/z"), &swipes);
        assert!(!keys_restored(to, &reset)[0].contains("luan17/h"), "{to:?}");
    }
}

// @Uat("ST-492")
#[test]
fn a_dictionary_turned_off_is_in_androids_backup_once() {
    let ph = with_some_off();
    let at = "data/pinyin/dictionaries/手写.txt.disable";
    let android = vec![(format!("external/{at}"), ext(ph.dir.path()).join(at))];
    let (zip, s) = exported(&ph, Own { android, ..own(json!({})) });
    assert_eq!(s.lacks, []);
    let files = opened(&zip).1;
    assert_eq!(files.keys().filter(|n| n.ends_with(at)).count(), 1, "{:?}", files.keys());
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
}

// @Uat("ST-492")
#[test]
fn the_switches_of_the_built_in_tables_go_without_a_phrase() {
    let a = on(empty(), Platform::Ios);
    put(a.dir.path(), "ext/data/data/quickphrase.d/emoji.mb.disable", "");
    put(a.dir.path(), "files/engine/words.en.blocked", "teh\n");
    let (zip, _) = exported(&a, own(json!({})));
    let b = on(empty(), Platform::Ohos);
    put(b.dir.path(), "ext/data/data/quickphrase.d/mine.mb", MINE);
    put(b.dir.path(), "ext/data/data/quickphrase.d/latex.mb.disable", "");
    restored(&b, &zip);
    assert_eq!(phrases(&b).into_keys().collect::<Vec<_>>(), ["emoji.mb.disable", "mine.mb"]);
    let p = undo(&b.roots, &Token::new("u").unwrap(), &launch(), &LocalState::default()).unwrap();
    for s in p.steps {
        platform_step_done(&b.roots, &p.turn, &s).unwrap();
    }
    assert_eq!(phrases(&b).into_keys().collect::<Vec<_>>(), ["latex.mb.disable", "mine.mb"]);
    // nothing of quick input's, nothing said of it
    assert!(!opened(&exported(&empty(), own(json!({}))).0).1.keys().any(|n| n.contains("quickphrase")));
}

#[test]
fn learning_past_what_a_reader_takes_is_left_out_and_the_rest_backed_up() {
    let mut learning = fxlb();
    learning.resize((64 << 20) + 1, 0);
    let (zip, s) = exported(&full(b"d"), Own { learning: Some(learning), ..own(chosen()) });
    let what = "words/learning.fxlb".to_string();
    assert_eq!(s.lacks, [Lacks { kind: ItemKind::Learning, why: Why::TooBig, what }]);
    let files = opened(&zip).1;
    assert!(!files.contains_key("words/learning.fxlb"));
    assert_eq!(files["words/words.en.blocked"], b"teh\n");
    assert_eq!(values(&zip)["dark_mode_theme"], "user:night");
}

// @Uat("PR-150")
#[test]
fn favorites_go_with_their_folders_which_080_passes_over() {
    let ph = empty();
    let of = |text: &str, time, folder: &str| Favorite { folder: folder.into(), ..favorite(text, time, text == "暗") };
    let own = |favorites, folders: &[&str]| Own {
        favorites,
        clip_folders: folders.iter().map(|f| f.to_string()).collect(),
        ..own(json!({}))
    };
    let kept = vec![of("a", 1, "工作"), of("b", 2, ""), of("暗", 3, "家")];
    let (zip, s) = exported(&ph, own(kept, &["工作", "家"]));
    let file = opened(&zip).1.remove("clipboard/favorites.json").unwrap();
    let got: Value = serde_json::from_slice(&file).unwrap();
    let items = json!([{"text": "b", "time": 2}, {"text": "a", "time": 1, "folder": "工作"}]);
    assert_eq!(got, json!({"v": 1, "folders": ["工作", "家"], "items": items}));
    assert_eq!(s.items[&ItemKind::Favorites], 2);
    // as 0.8.0 reads it
    #[derive(serde::Deserialize)]
    struct Item {
        text: String,
        time: i64,
    }
    #[derive(serde::Deserialize)]
    struct Restored {
        v: u32,
        items: Vec<Item>,
    }
    let Restored { v, items } = serde_json::from_slice(&file).unwrap();
    let items: Vec<_> = items.iter().map(|i| (i.text.as_str(), i.time)).collect();
    assert_eq!((v, items), (1, vec![("b", 2), ("a", 1)]));

    // of folders alone; this phone takes the file as any other of them
    let (zip, s) = exported(&ph, own(vec![], &["空"]));
    let got: Value = serde_json::from_slice(&opened(&zip).1["clipboard/favorites.json"]).unwrap();
    assert_eq!(got, json!({"v": 1, "folders": ["空"], "items": []}));
    assert!(s.items[&ItemKind::Favorites] == 0 && s.lacks.is_empty());
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    let told = Restore { kind: ItemKind::Favorites, count: 1, how: How::Merge };
    assert!(p.restore.contains(&told), "the folder is what it brings: {:?}", p.restore);
    let (_, skipped) = restored(&ph, &zip);
    assert!(skipped.is_empty(), "{skipped:?}");
}

#[test]
fn folders_push_no_favourite_out_of_a_backup() {
    use crate::data::favorites_json;
    use crate::limits::SMALL_BYTES;
    let of =
        |i: usize, text: String| Favorite { folder: format!("f{i}"), ..favorite(&text, 1_000_000 - i as i64, false) };
    let read = |json: &str| serde_json::from_str::<Value>(json).unwrap();
    // past what a phone takes in, the last names are none
    let names: Vec<String> = (0..1500).map(|i| format!("f{i}")).collect();
    let (json, n, _) = favorites_json(&names, vec![of(3, "a".into()), of(1400, "b".into())]);
    let got = read(&json);
    assert_eq!((n, got["folders"].as_array().unwrap().len()), (2, 1000));
    assert_eq!((&got["items"][0]["folder"], got["items"][1].get("folder")), (&json!("f3"), None));
    // as many favourites as with no folder, the file as large as a reader takes
    let long: Vec<Favorite> = (0..90_000).map(|i| of(i % 1000, format!("{i:060}"))).collect();
    let plain = long.iter().map(|f| Favorite { folder: String::new(), ..f.clone() }).collect();
    let ((json, n, _), (_, without, _)) = (favorites_json(&names, long), favorites_json(&[], plain));
    assert_eq!(n, without);
    assert!(n < 50_000 && json.len() as u64 <= SMALL_BYTES, "{n} {}", json.len());
    let huge = vec!["字".repeat(2_000_000), "短".into()];
    let (json, n, _) = favorites_json(&huge, vec![favorite("a", 1, false)]);
    assert_eq!((n, &read(&json)["folders"]), (1, &json!(["短"])));
}
