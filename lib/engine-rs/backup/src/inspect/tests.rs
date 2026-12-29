use crate::*;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use tempfile::TempDir;
use youmo_engine::pinyin::own_schemes::{self, OwnSchemes};
use youmo_engine::pinyin::scheme_file::{self, SchemeKeys};
use youmo_scene::theme::pack_check;
use youmo_settings::schema::SETTINGS_V;

/// A phone: the App's files on volume 0, its external storage on volume 1, Android's way.
pub(crate) struct Phone {
    pub dir: TempDir,
    pub roots: Roots,
    pub caps: Caps,
}

fn files(p: &Path) -> PathBuf {
    p.join("files")
}

pub(crate) fn ext(p: &Path) -> PathBuf {
    p.join("ext")
}

fn root(path: PathBuf, volume: u8) -> Root {
    Root { path, volume }
}

pub(crate) fn roots_of(p: &Path, external: Option<PathBuf>) -> Roots {
    Roots::new(
        root(files(p).join("engine"), 0),
        root(ext(p).join("data"), 1),
        root(ext(p).join("config"), 1),
        root(ext(p).join("theme/v4"), 1),
        root(files(p).join("layouts"), 0),
        vec![
            ("shared_prefs".into(), root(p.join("shared_prefs"), 0)),
            ("databases".into(), root(p.join("databases"), 0)),
            ("external".into(), root(ext(p), 1)),
        ],
        vec![Some(files(p)), external],
    )
    .unwrap()
}

/// The same directories on one volume, as the other platforms'.
pub(crate) fn on_one_volume(ph: &mut Phone) {
    let p = ph.dir.path();
    let r = |d: &str| root(p.join(d), 0);
    let (engine, data, config) = (r("files/engine"), r("ext/data"), r("ext/config"));
    let extra = vec![("shared_prefs".into(), r("shared_prefs"))];
    let roots = Roots::new(engine, data, config, r("ext/theme/v4"), r("files/layouts"), extra, vec![Some(p.into())]);
    ph.caps.free = vec![room(p.into(), 0)];
    ph.roots = roots.unwrap();
}

fn room(volume: PathBuf, disk: u8) -> Room {
    Room { volume, free: 1 << 40, disk }
}

fn built_in(id: &str, here: &str, light: bool) -> BuiltIn {
    BuiltIn { id: id.into(), here: here.into(), light, dark: true }
}

pub(crate) fn phone() -> Phone {
    let dir = TempDir::new().unwrap();
    let p = dir.path();
    for (f, b) in [
        ("files/engine/learn.log", "old learning"),
        ("ext/data/pinyin/customphrase", "old phrases"),
        ("ext/data/data/quickphrase.d/old.mb", "old quick"),
        ("ext/theme/v4/mine/theme.xml", "<theme/>"),
        ("shared_prefs/p.xml", "<map/>"),
    ] {
        fs::create_dir_all(p.join(f).parent().unwrap()).unwrap();
        fs::write(p.join(f), b).unwrap();
    }
    let roots = roots_of(p, Some(ext(p)));
    let caps = Caps {
        platform: Platform::Android,
        app_version: "0.7.2".into(),
        restores: ALL.to_vec(),
        owns: replaced().into_iter().map(|(k, _)| k).collect(),
        themes: vec![
            built_in("pixel", "pixel", true),
            built_in("amoled-black", "amoled-black", false),
            built_in("suya", "素雅", true),
        ],
        input_methods: ["pinyin", "wubi98", "en"].map(str::to_owned).to_vec(),
        free: vec![room(files(p), 0), room(ext(p), 1)],
    };
    Phone { dir, roots, caps }
}

pub(crate) fn ios(mut caps: Caps) -> Caps {
    caps.platform = Platform::Ios;
    caps.restores.retain(|k| !matches!(k, ItemKind::Favorites | ItemKind::Android));
    caps.owns.clear();
    caps
}

/// Every file and directory under `dir` with its bytes, the restores' lock left out.
pub(crate) fn tree(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    let mut out = BTreeMap::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in fs::read_dir(&d).unwrap() {
            let p = e.unwrap().path();
            if p.ends_with(LOCK) {
                continue;
            }
            let m = fs::symlink_metadata(&p).unwrap();
            if m.is_dir() {
                todo.push(p.clone());
                // stays, emptied
                if !p.ends_with(TRASH) {
                    out.insert(p, None);
                }
            } else {
                out.insert(
                    p.clone(),
                    Some(
                        fs::read(&p)
                            .or_else(|_| fs::read_link(&p).map(|l| l.into_os_string().into_encoded_bytes()))
                            .unwrap(),
                    ),
                );
            }
        }
    }
    out
}

pub(crate) fn token() -> Token {
    Token::new("t1").unwrap()
}

pub(crate) fn launch() -> Token {
    Token::new("launch-1").unwrap()
}

pub(crate) fn saved(zip: &[u8]) -> tempfile::NamedTempFile {
    let f = tempfile::NamedTempFile::new().unwrap();
    fs::write(f.path(), zip).unwrap();
    f
}

/// `zip` refused by `inspect` on a phone left as it was, not a byte changed nor a staging left.
pub(crate) fn refused_untouched(zip: &[u8], ph: &Phone) -> Refusal {
    let f = saved(zip);
    let before = tree(ph.dir.path());
    let r = inspect(f.path(), &ph.caps, &ph.roots, &token(), &launch()).expect_err("refused");
    assert_eq!(tree(ph.dir.path()), before, "the phone changed on {r:?}");
    r
}

pub(crate) fn it(kind: &str, path: &str) -> Item {
    Item { kind: kind.into(), path: path.into(), v: 1, ..Item::default() }
}

pub(crate) fn written(platform: &str, owns: &[&str], items: Vec<Item>, entries: &[(&str, &[u8])]) -> Vec<u8> {
    let entries = entries
        .iter()
        .map(|(n, b)| Entry {
            name: n.to_string(),
            item: items.iter().position(|i| i.holds(n)).unwrap_or_else(|| panic!("{n} has no item")),
            source: if n.ends_with('/') { Source::Dir } else { Source::Bytes(b.to_vec()) },
        })
        .collect();
    let manifest = Manifest {
        format: FORMAT,
        app: AppInfo { platform: platform.into(), version: "0.7.2".into(), build: 7224, package: None },
        created: 1_796_000_000_000,
        owns: owns.iter().map(|o| o.to_string()).collect(),
        items,
    };
    write(Vec::new(), manifest, entries).unwrap().0
}

pub(crate) fn fxlb() -> Vec<u8> {
    let mut b = youmo_engine::learn::backup::learn_backup::FORMAT.header();
    b.extend_from_slice(b"records");
    b
}

pub(crate) fn theme_named(name: &str) -> String {
    let blue = youmo_scene::built_in::theme("deep-blue").unwrap();
    blue.replacen("name=\"deep-blue\"", &format!("name=\"{name}\""), 1)
}

pub(crate) fn theme_xml() -> &'static [u8] {
    static MINE: LazyLock<String> = LazyLock::new(|| theme_named("mine"));
    MINE.as_bytes()
}

/// A layout of the user's own, the number pad under another id: the quickest to check.
pub(crate) fn layout_xml(id: &str) -> String {
    let pad = youmo_scene::built_in::layout("number").unwrap();
    pad.replacen("id=\"number\"", &format!("id=\"{id}\" based-on=\"number\""), 1)
}

const SETTINGS_JSON: &[u8] = br#"{"v":1,"values":{"auto_pairs":false}}"#;

pub(crate) fn full() -> Vec<u8> {
    let learning = fxlb();
    let layout = layout_xml("tide-18");
    written(
        "android",
        &["customphrase", "commonwords", "quickphrase", "fcitx-config", "settings", "theme"],
        vec![
            Item { count: Some(2), ..it("settings", "settings.json") },
            it("learning", "words/learning.fxlb"),
            it("customphrase", "data/pinyin/customphrase"),
            it("quickphrase", "data/quickphrase.d/"),
            it("dictionary", "data/pinyin/dictionaries/a.txt"),
            it("fcitx-config", "config/conf/punctuation.conf"),
            Item { id: Some("mine".into()), name: Some("我的主题".into()), ..it("theme", "themes/mine/") },
            it("layout", "layouts/tide-18.xml"),
            it("favorites", "clipboard/favorites.json"),
            it("android", "android/"),
            it("sticker-pack", "stickers/"),
        ],
        &[
            ("settings.json", SETTINGS_JSON),
            ("words/learning.fxlb", &learning),
            ("data/pinyin/customphrase", b"new phrases"),
            ("data/quickphrase.d/x.mb", b"x"),
            ("data/quickphrase.d/y.mb", b"y"),
            ("data/pinyin/dictionaries/a.txt", b"a"),
            ("config/conf/punctuation.conf", b"[x]"),
            ("themes/mine/theme.xml", theme_xml()),
            ("themes/mine/layouts/qwerty.xml", b"<layout/>"),
            ("layouts/tide-18.xml", layout.as_bytes()),
            ("clipboard/favorites.json", br#"{"v":1,"items":[{"text":"x","time":1}]}"#),
            ("android/shared_prefs/p.xml", b"<map>new</map>"),
            ("android/external/config/profile", b"[Profile]"),
            ("android/empty/", b""),
            ("android/no_backup/x", b"x"),
            ("android/databases/clbdb", b"the phone's own stays"),
            ("android/engine/learn.restore/1/learning.fxlb", b"x"),
            ("stickers/s.png", b"png"),
        ],
    )
}

fn skip(kind: Option<ItemKind>, reason: SkipReason, count: u64, examples: &[&str]) -> Skip {
    Skip { kind, reason, count, examples: examples.iter().map(|e| e.to_string()).collect() }
}

/// `zip` read on a phone made for it, and let go of.
fn previewed(zip: &[u8], ph: &Phone) -> Preview {
    let p = inspect(saved(zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    discard(&ph.roots, &token());
    p
}

fn staged(ph: &Phone, volume: usize, name: &str) -> PathBuf {
    ph.roots.volumes()[volume].as_ref().unwrap().join(RESTORE_DIR).join("t1").join(STAGING).join(name)
}

/// The phone's own files, its restores' directories left out.
pub(crate) fn data(ph: &Phone) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    tree(ph.dir.path()).into_iter().filter(|(p, _)| !p.to_string_lossy().contains(RESTORE_DIR)).collect()
}

#[test]
fn stages_each_item_on_its_volume_and_tells_what_it_would_do() {
    let ph = phone();
    let before = data(&ph);
    let p = inspect(saved(&full()).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(data(&ph), before, "nothing of the phone's touched");
    assert_eq!(p.from, Origin { platform: "android".into(), version: "0.7.2".into(), created: 1_796_000_000_000 });
    assert_eq!(p.rules, Rules::AndroidSame);
    let r = |kind, count, how| Restore { kind, count, how };
    assert_eq!(
        p.restore,
        [
            r(ItemKind::Settings, 2, How::Merge),
            r(ItemKind::Learning, 1, How::Merge),
            r(ItemKind::CustomPhrase, 1, How::Replace),
            r(ItemKind::QuickPhrase, 2, How::Replace),
            r(ItemKind::Dictionary, 1, How::Merge),
            r(ItemKind::FcitxConfig, 1, How::Replace),
            r(ItemKind::Theme, 1, How::Merge),
            r(ItemKind::Layout, 1, How::Merge),
            r(ItemKind::Favorites, 1, How::Merge),
            r(ItemKind::Android, 2, How::Replace),
            // owned and left out: emptied on the writer. chttrans.conf of fcitx-config too, which is told of above
            r(ItemKind::CommonWords, 1, How::Clear),
        ]
    );
    assert_eq!(
        p.skip,
        [skip(Some(ItemKind::Android), SkipReason::NewerItem, 1, &[]), skip(None, SkipReason::NewerItem, 1, &[])],
        "a prefix this reader does not know, then a kind"
    );
    for (v, name) in [
        (0, "settings.json"),
        (0, "words/learning.fxlb"),
        (0, "clipboard/favorites.json"),
        (0, "layouts/tide-18.xml"),
        (1, "data/pinyin/customphrase"),
        (1, "data/quickphrase.d/x.mb"),
        (1, "config/conf/punctuation.conf"),
        (1, "themes/mine/theme.xml"),
        (1, "themes/mine/layouts/qwerty.xml"),
        (0, "android/shared_prefs/p.xml"),
        (1, "android/external/config/profile"),
    ] {
        assert!(staged(&ph, v, name).is_file(), "{name} on volume {v}");
    }
    for never in ["empty", "no_backup", "databases", "engine"] {
        assert!(!staged(&ph, 0, "android").join(never).exists(), "{never}");
    }
    assert!(!staged(&ph, 0, "stickers").exists() && !staged(&ph, 1, "stickers").exists(), "a skipped item unstaged");
    let inspected: serde_json::Value = serde_json::from_slice(
        &fs::read(ph.dir.path().join("files").join(RESTORE_DIR).join("t1").join(INSPECTED)).unwrap(),
    )
    .unwrap();
    assert_eq!(
        inspected["items"]["data/quickphrase.d/"],
        serde_json::json!({"data/quickphrase.d/x.mb": 1, "data/quickphrase.d/y.mb": 1})
    );
    assert_eq!(inspected["items"]["words/learning.fxlb"]["words/learning.fxlb"], fxlb().len());
    assert!(inspected["items"].get("stickers/").is_none());
}

#[test]
fn another_platform_skips_what_it_has_none_of_and_clears_by_the_writers_owns() {
    let ph = phone();
    let caps = ios(ph.caps.clone());
    let p = inspect(saved(&full()).path(), &caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(p.rules, Rules::Portable);
    let skipped: Vec<_> = p.skip.iter().map(|s| (s.kind, s.reason)).collect();
    assert_eq!(
        skipped,
        [
            (Some(ItemKind::Favorites), SkipReason::NotOnThisPlatform),
            (Some(ItemKind::Android), SkipReason::NotOnThisPlatform),
            (None, SkipReason::NewerItem)
        ]
    );
    let clear = Restore { kind: ItemKind::CommonWords, count: 1, how: How::Clear };
    assert!(p.restore.contains(&clear), "the writer's owns, whoever reads");
    assert!(!staged(&ph, 0, "android").exists() && !staged(&ph, 0, "clipboard").exists());

    // one of iOS up to 0.8.0 owns nothing: an Android reader keeps its phrases
    let ph = phone();
    let zip = written("ios", &[], vec![it("settings", "settings.json")], &[("settings.json", SETTINGS_JSON)]);
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(p.restore, [Restore { kind: ItemKind::Settings, count: 1, how: How::Merge }]);
    assert_eq!(p.rules, Rules::Portable);
    // one since does, but not 语音写法, which it has no page for
    let ph = phone();
    let owns = ["customphrase", "commonwords", "rarechars", "quickphrase", "fcitx-config"];
    let zip = written("ios", &owns, vec![it("settings", "settings.json")], &[("settings.json", SETTINGS_JSON)]);
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    let cleared: Vec<_> = p.restore.iter().filter(|r| r.how == How::Clear).map(|r| r.kind).collect();
    assert!(cleared.contains(&ItemKind::CustomPhrase) && !cleared.contains(&ItemKind::VoiceWriting), "{cleared:?}");
}

/// An Android backup has chttrans.conf and seldom punctuation.conf: 标点等配置 stood under both 会换成 and 会清空.
#[test]
fn a_kind_is_told_as_replaced_or_as_cleared_never_both() {
    let config = |items: Vec<Item>, files: &[(&str, &[u8])]| {
        let ph = phone();
        let zip = written("android", &["fcitx-config"], items, files);
        let p = inspect(saved(&zip).path(), &ios(ph.caps.clone()), &ph.roots, &token(), &launch()).unwrap();
        p.restore.iter().filter(|r| r.kind == ItemKind::FcitxConfig).map(|r| (r.count, r.how)).collect::<Vec<_>>()
    };
    let settings = || it("settings", "settings.json");
    let chttrans = it("fcitx-config", "config/conf/chttrans.conf");
    let some = config(
        vec![settings(), chttrans],
        &[("settings.json", SETTINGS_JSON), ("config/conf/chttrans.conf", b"[Behavior]\n")],
    );
    assert_eq!(some, [(1, How::Replace)]);
    assert_eq!(config(vec![settings()], &[("settings.json", SETTINGS_JSON)]), [(2, How::Clear)], "none of it");
}

#[test]
fn a_backup_of_080_leaves_no_table_on_a_keyboard_of_its_own() {
    let ph = phone();
    let settings = br#"{"v":1,"values":{"table_keyboard_layout":"abc"}}"#;
    let zip = written("ios", &[], vec![it("settings", "settings.json")], &[("settings.json", settings)]);
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(p.restore, [Restore { kind: ItemKind::Settings, count: 1, how: How::Merge }], "told as the file has it");
    let json: serde_json::Value = serde_json::from_slice(&fs::read(staged(&ph, 0, "settings.json")).unwrap()).unwrap();
    assert_eq!(json["values"]["wubi_keyboard"], "");
    assert_eq!(json["values"]["table_keyboard_layout"], "abc");
}

#[test]
fn settings_and_input_methods_are_this_phones_and_no_value_is_told() {
    let secret = "埋下的词";
    let settings = format!(
        r#"{{"v":1,"values":{{"normal_mode_theme":"user:mine#dark","light_mode_theme":"user:bad","dark_mode_theme":"later",
        "address_url_suffixes":"{secret}","auto_pairs":"{secret}","later":"{secret}","{secret}":1}}}}"#
    );
    let ims = format!(r#"{{"v":1,"enabled":["cangjie","en","{secret}"],"offered":["cangjie","en","pinyin"]}}"#);
    let favorites = format!(r#"{{"v":1,"items":[{{"text":"{secret}","time":1}}]}}"#);
    let theme = theme_named("我的");
    let zip = written(
        "ohos",
        &[],
        vec![
            it("settings", "settings.json"),
            it("input-methods", "input-methods.json"),
            it("customphrase", "data/pinyin/customphrase"),
            it("theme", "themes/bad/"),
            it("theme", "themes/mine/"),
            it("favorites", "clipboard/favorites.json"),
        ],
        &[
            ("settings.json", settings.as_bytes()),
            ("input-methods.json", ims.as_bytes()),
            ("data/pinyin/customphrase", secret.as_bytes()),
            ("themes/bad/theme.xml", secret.as_bytes()),
            ("themes/mine/theme.xml", theme.as_bytes()),
            ("clipboard/favorites.json", favorites.as_bytes()),
        ],
    );
    for (platform, theme) in [(Platform::Android, "我的"), (Platform::Ohos, "user:theme-7f1d9dd0")] {
        let mut ph = phone();
        ph.caps.platform = platform;
        let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
        assert!(!format!("{p:?}").contains(secret), "{p:?}");
        let s = Some(ItemKind::Settings);
        assert_eq!(
            p.skip,
            [
                skip(s, SkipReason::ThemeMissing, 2, &["light_mode_theme", "dark_mode_theme"]),
                skip(s, SkipReason::BadValue, 1, &["auto_pairs"]),
                skip(s, SkipReason::UnknownSetting, 2, &["later"]),
                skip(Some(ItemKind::InputMethods), SkipReason::NotOnThisPlatform, 2, &["cangjie"]),
                skip(Some(ItemKind::Theme), SkipReason::BadItem, 1, &[]),
            ]
        );
        assert_eq!(p.restore[0], Restore { kind: ItemKind::Settings, count: 2, how: How::Merge });
        let local = |ims: &str| LocalState { settings_json: "{}".into(), input_methods_json: ims.into() };
        assert_eq!(prepare(&ph.roots, &token(), &local("?"), vec![]), Err(Refusal::Io), "the phone's own not read");
        let own = r#"{"v":1,"enabled":["pinyin","wubi98"],"offered":["pinyin","wubi98","en"]}"#;
        prepare(&ph.roots, &token(), &local(own), vec![]).unwrap();
        let pending = commit(&ph.roots, &token()).unwrap();
        let json = |s: Option<String>| serde_json::from_str::<serde_json::Value>(&s.unwrap()).unwrap();
        assert_eq!(
            json(pending.settings_json),
            serde_json::json!({"v": 1, "values": {"address_url_suffixes": secret, "normal_mode_theme": theme,
                "normal_mode_theme_kept": false}})
        );
        assert_eq!(json(pending.input_methods_json)["enabled"], serde_json::json!(["en", "pinyin", "wubi98"]));
    }
}

#[test]
fn a_theme_setting_is_given_a_version_its_theme_has() {
    let one = theme_named("夜");
    let two = youmo_scene::built_in::theme("pixel").unwrap().replacen("name=\"pixel\"", "name=\"薄荷\"", 1);
    let restored = |platform: Platform, key: &str, value: &str| {
        let settings = format!(r#"{{"v":1,"values":{{"{key}":"{value}"}}}}"#);
        let items = vec![it("settings", "settings.json"), it("theme", "themes/one/"), it("theme", "themes/two/")];
        let entries: [(&str, &[u8]); 3] = [
            ("settings.json", settings.as_bytes()),
            ("themes/one/theme.xml", one.as_bytes()),
            ("themes/two/theme.xml", two.as_bytes()),
        ];
        let mut ph = phone();
        ph.caps.platform = platform;
        let p = inspect(saved(&written("ios", &[], items, &entries)).path(), &ph.caps, &ph.roots, &token(), &launch());
        let skip = p.unwrap().skip;
        let json: serde_json::Value =
            serde_json::from_slice(&fs::read(staged(&ph, 0, "settings.json")).unwrap()).unwrap();
        let got = json["values"][key].as_str().map(str::to_owned);
        assert_eq!(skip.iter().any(|s| s.reason == SkipReason::ThemeMissing), got.is_none(), "{value}: {skip:?}");
        got
    };
    let (light, dark, normal) = ("light_mode_theme", "dark_mode_theme", "normal_mode_theme");
    for (key, value, android) in [
        // two versions and none told: the setting's
        (light, "pixel", Some("pixel#light")),
        (dark, "pixel", Some("pixel#dark")),
        (normal, "pixel", Some("pixel#dark")),
        (dark, "pixel#light", Some("pixel#light")),
        (light, "amoled-black", Some("amoled-black")),
        (dark, "amoled-black#dark", Some("amoled-black")),
        // its one version, whichever was chosen when it had two
        (light, "amoled-black#light", Some("amoled-black")),
        // a built-in pack, its name the phone's
        (normal, "suya#dark", Some("素雅#dark")),
        (light, "suya", Some("素雅#light")),
        (normal, "monet#dark", None),
        (light, "user:two", Some("薄荷#light")),
        (normal, "user:two#light", Some("薄荷#light")),
        (normal, "user:one#dark", Some("夜")),
        (light, "user:one#light", Some("夜")),
        (normal, "user:three", None),
    ] {
        assert_eq!(restored(Platform::Android, key, value).as_deref(), android, "{key} {value}");
    }
    assert_eq!(restored(Platform::Ohos, light, "user:two").as_deref(), Some("user:theme-ae506736#light"));
    assert_eq!(
        restored(Platform::Ohos, normal, "user:one#dark").as_deref(),
        Some(&*format!("user:{}", theme_id("夜")))
    );
}

#[test]
fn json_that_does_not_read_is_skipped_and_the_rest_restored() {
    let mut ph = phone();
    ph.caps.restores.retain(|k| *k != ItemKind::Learning);
    let names = [
        ("settings", "settings.json"),
        ("input-methods", "input-methods.json"),
        ("favorites", "clipboard/favorites.json"),
        ("customphrase", "data/pinyin/customphrase"),
        ("learning", "words/learning.fxlb"),
    ];
    let items = names.iter().map(|(k, n)| it(k, n)).collect();
    let fxlb = fxlb();
    let entries: Vec<(&str, &[u8])> = vec![
        (names[0].1, b"{}"),
        (names[1].1, b"x"),
        (names[2].1, br#"{"v":2}"#),
        (names[3].1, b"x"),
        (names[4].1, &fxlb),
    ];
    let p = previewed(&written("ohos", &[], items, &entries), &ph);
    assert_eq!(
        p.skip,
        [
            skip(Some(ItemKind::Settings), SkipReason::BadItem, 1, &[]),
            skip(Some(ItemKind::InputMethods), SkipReason::BadItem, 1, &[]),
            skip(Some(ItemKind::Favorites), SkipReason::NewerItem, 1, &[]),
            skip(Some(ItemKind::Learning), SkipReason::NoLearningAccess, 1, &[]),
        ]
    );
    assert_eq!(p.restore, [Restore { kind: ItemKind::CustomPhrase, count: 1, how: How::Replace }]);
}

#[test]
fn a_newer_item_is_skipped_unstaged() {
    let ph = phone();
    let theme = |v, min_app: Option<&str>| Item {
        v,
        id: Some("mine".into()),
        name: Some("我的主题".into()),
        min_app: min_app.map(str::to_owned),
        ..it("theme", "themes/mine/")
    };
    for item in [theme(2, None), theme(1, Some("9.0.0"))] {
        let zip = written("android", &[], vec![item], &[("themes/mine/theme.xml", theme_xml())]);
        let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
        assert_eq!(p.skip, [skip(Some(ItemKind::Theme), SkipReason::NewerItem, 1, &["我的主题"])]);
        assert!(p.restore.is_empty());
        assert!(!staged(&ph, 1, "themes").exists());
        fs::remove_dir_all(ph.dir.path().join("files").join(RESTORE_DIR)).unwrap();
    }
    // a later build's said in the theme's own file
    let later = String::from_utf8(theme_xml().to_vec()).unwrap().replacen("version=\"4.0\"", "version=\"5.0\"", 1);
    let zip = written("android", &[], vec![theme(1, None)], &[("themes/mine/theme.xml", later.as_bytes())]);
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(p.skip.len(), 1);
    assert!(p.restore.is_empty() && !staged(&ph, 1, "themes/mine").exists());
}

#[test]
fn a_newer_item_moved_elsewhere_is_neither_damage_nor_an_emptied_one() {
    let ph = phone();
    let moved = || it("customphrase", "data/phrases.json");
    for item in [Item { v: 2, ..moved() }, Item { min_app: Some("9.0.0".into()), ..moved() }] {
        let zip = written("android", &["customphrase"], vec![item], &[("data/phrases.json", b"{}")]);
        let p = previewed(&zip, &ph);
        assert!(p.restore.is_empty(), "{:?}", p.restore);
        assert_eq!(p.skip.len(), 1);
    }
}

/// What the theme made of `files` and good phrases beside it come to: the phrases always restored.
fn with_phrases(ph: &Phone, kind: &str, path: &str, files: &[(&str, &[u8])]) -> Vec<Skip> {
    let mut entries = vec![("data/pinyin/customphrase", &b"new"[..])];
    entries.extend(files);
    let item = Item { name: Some("我的".into()), ..it(kind, path) };
    let zip = written("android", &[kind], vec![it("customphrase", "data/pinyin/customphrase"), item], &entries);
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert!(staged(ph, 1, "data/pinyin/customphrase").is_file());
    assert!(p.restore.contains(&Restore { kind: ItemKind::CustomPhrase, count: 1, how: How::Replace }));
    let first = path.split('/').next().unwrap();
    if !p.skip.is_empty() {
        assert_eq!(p.restore.len(), 1, "{:?}", p.restore);
        assert!(first == "data" || (0..2).all(|v| !staged(ph, v, first).exists()), "{first}/ left");
        let left = fs::read_to_string(staged(ph, 0, "").parent().unwrap().join(INSPECTED)).unwrap();
        assert!(!left.contains(path), "{left}");
    }
    discard(&ph.roots, &token());
    p.skip
}

fn named_in_theme(element: &str) -> String {
    let xml = String::from_utf8(theme_xml().to_vec()).unwrap();
    let at = xml.find("<style").unwrap();
    format!("{}{element}{}", &xml[..at], &xml[at..])
}

#[test]
fn a_bad_item_is_skipped_and_the_rest_restored() {
    let ph = phone();
    let bad = |k: ItemKind| {
        let named: &[&str] = if matches!(k, ItemKind::Theme | ItemKind::Layout) { &["我的"] } else { &[] };
        vec![skip(Some(k), SkipReason::BadItem, 1, named)]
    };
    let font = named_in_theme("<font name=\"f\" src=\"a.ttf\"/>");
    let font: (&str, &[u8]) = ("themes/mine/theme.xml", font.as_bytes());
    let good: (&str, &[u8]) = ("themes/mine/theme.xml", theme_xml());
    let big = vec![b' '; 1 + (1 << 20)];
    let many: Vec<String> = (0..300).map(|n| format!("themes/mine/{n}")).collect();
    let many: Vec<(&str, &[u8])> = many.iter().map(|n| (n.as_str(), &b""[..])).chain([good]).collect();
    let boards: Vec<String> = (0..17).map(|n| format!("themes/mine/layouts/{n}.xml")).collect();
    let boards: Vec<(&str, &[u8])> = boards.iter().map(|n| (n.as_str(), &b""[..])).chain([good]).collect();
    let themes = [
        ("lacks a file it names", vec![font]),
        ("no theme.xml", vec![("themes/mine/a.png", b"png")]),
        ("does not read", vec![("themes/mine/theme.xml", b"<nope/>")]),
        ("not text", vec![("themes/mine/theme.xml", b"\xff\xfe")]),
        ("theme.xml past 1 MB", vec![("themes/mine/theme.xml", &big)]),
        ("a layout that is none", vec![good, ("themes/mine/layouts/a.png", b"x")]),
        ("a layout past 128 KB", vec![good, ("themes/mine/layouts/qwerty.xml", &big[..129 << 10])]),
        ("past 300 files", many),
        ("past 16 layouts", boards),
    ];
    for (why, files) in themes {
        assert_eq!(with_phrases(&ph, "theme", "themes/mine/", &files), bad(ItemKind::Theme), "{why}");
    }
    assert_eq!(with_phrases(&ph, "theme", "themes/mine/", &[font, ("themes/mine/a.ttf", b"ttf")]), []);

    let (own, other) = (layout_xml("mine"), layout_xml("other"));
    let mine = |b: &[u8]| with_phrases(&ph, "layout", "layouts/mine.xml", &[("layouts/mine.xml", b)]);
    assert_eq!(mine(own.as_bytes()), []);
    for no in [&b"<layout/>"[..], other.as_bytes(), &big[..129 << 10], b"\xff"] {
        assert_eq!(mine(no), bad(ItemKind::Layout));
    }
    let later = own.replacen("label=\"", "label=\"{later:x}", 1);
    assert_eq!(mine(later.as_bytes()), bad(ItemKind::Layout));
    let later = later.replacen("<defaults", "<meta min-app=\"99.0.0\"/><defaults", 1);
    assert_eq!(mine(later.as_bytes()), [skip(Some(ItemKind::Layout), SkipReason::NewerItem, 1, &["我的"])]);
    let learning = |b: &[u8]| with_phrases(&ph, "learning", "words/learning.fxlb", &[("words/learning.fxlb", b)]);
    assert_eq!(learning(&fxlb()), []);
    assert_eq!((learning(b"not a learning file"), learning(b"")), (bad(ItemKind::Learning), bad(ItemKind::Learning)));
    let quick = [("data/quickphrase.d/x.txt", &b"x"[..])];
    assert_eq!(with_phrases(&ph, "quickphrase", "data/quickphrase.d/", &quick), bad(ItemKind::QuickPhrase));
    let blocked = [("words/words.en.blocked", &vec![b'\n'; 1 + (16 << 20)][..])];
    assert_eq!(with_phrases(&ph, "english-blocked", "words/words.en.blocked", &blocked), bad(ItemKind::EnglishBlocked));
}

#[test]
fn a_themes_images_are_held_to_an_imports_sides() {
    let ph = phone();
    let xml = String::from_utf8(theme_xml().to_vec()).unwrap();
    let xml = xml.replacen("<colors>", "<meta preview=\"p.png\"/><colors>", 1);
    let png = |side: u32| {
        let mut b = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        b.extend(side.to_be_bytes());
        b.extend(side.to_be_bytes());
        b
    };
    let theme = |p: &[u8]| {
        let files = [("themes/mine/theme.xml", xml.as_bytes()), ("themes/mine/p.png", p)];
        with_phrases(&ph, "theme", "themes/mine/", &files).len()
    };
    assert_eq!((theme(&png(2048)), theme(&png(30_000)), theme(b"no image")), (0, 1, 1));
}

#[test]
fn a_themes_sounds_are_held_to_an_imports_limits() {
    // [ms] of silence at 8 kHz, 16 bits, one channel
    let wav = |ms: u32| {
        let data = vec![0u8; (ms * 16) as usize];
        let mut b = [&b"RIFF"[..], &(36 + data.len() as u32).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes()].concat();
        b.extend([1u16, 1].iter().flat_map(|n| n.to_le_bytes()));
        b.extend([8000u32, 16_000].iter().flat_map(|n| n.to_le_bytes()));
        b.extend([2u16, 16].iter().flat_map(|n| n.to_le_bytes()));
        [&b[..], b"data", &(data.len() as u32).to_le_bytes(), &data].concat()
    };
    // a sound for all keys and one for each of 64 more, [file] of each
    let skipped = |file: &dyn Fn(usize) -> String, sound: &[u8]| {
        let keys: String = (1..65).map(|i| format!("<key select=\"qwerty/k{i}\" src=\"{}\"/>", file(i))).collect();
        let sounds = format!("<sounds><sound key=\"keys\" src=\"{}\">{keys}</sound></sounds></theme>", file(0));
        let xml = String::from_utf8(theme_xml().to_vec()).unwrap().replace("</theme>", &sounds);
        assert!(youmo_scene::theme::reader::theme_plain(&xml).value().is_some());
        let mut names: Vec<String> = (0..65).map(|i| format!("themes/mine/{}", file(i))).collect();
        names.dedup();
        let mut files = vec![("themes/mine/theme.xml", xml.as_bytes())];
        files.extend(names.iter().map(|n| (n.as_str(), sound)));
        with_phrases(&phone(), "theme", "themes/mine/", &files).len()
    };
    let (each, one) = (|i: usize| format!("s{i}.wav"), |_: usize| "s.wav".to_string());
    assert_eq!(skipped(&one, &wav(20)), 0, "one file, however many keys play it");
    assert_eq!(skipped(&each, &wav(20)), 1, "65 files");
    assert_eq!(skipped(&one, b"no sound"), 1);
}

#[test]
fn a_theme_that_hides_the_keys_one_types_with_is_skipped() {
    let xml = String::from_utf8(theme_xml().to_vec()).unwrap();
    let hides = xml.replace("</theme>", "<style select=\"*/enter\" hidden=\"true\"/></theme>");
    assert!(youmo_scene::theme::reader::theme_plain(&hides).value().is_some());
    let files = [("themes/mine/theme.xml", hides.as_bytes())];
    assert_eq!(with_phrases(&phone(), "theme", "themes/mine/", &files).len(), 1);
}

#[test]
fn a_themes_layouts_are_the_ones_the_app_draws() {
    let own = |id: &str| youmo_scene::built_in::layout(id).unwrap().replace("id=\"backspace\"", "id=\"gone\"");
    let skipped = |board: &str, file: &str, layout: &[u8]| {
        let xml = String::from_utf8(theme_xml().to_vec()).unwrap();
        let xml = xml.replace("</theme>", &format!("<style select=\"{board}\" hidden=\"true\"/></theme>"));
        let file = format!("themes/mine/layouts/{file}.xml");
        let files = [("themes/mine/theme.xml", xml.as_bytes()), (file.as_str(), layout)];
        with_phrases(&phone(), "theme", "themes/mine/", &files).len()
    };
    let (qwerty, zhuyin) = (own("qwerty"), own("zhuyin"));
    assert_ne!(zhuyin, youmo_scene::built_in::layout("zhuyin").unwrap());
    assert_eq!(skipped("zhuyin/backspace", "zhuyin", zhuyin.as_bytes()), 0, "the app draws the pack's");
    assert_eq!(skipped("zhuyin/backspace", "zhuyin", b"<layout/>"), 1, "or its own");
    assert_eq!(skipped("qwerty/backspace", "qwerty", qwerty.as_bytes()), 1, "one the user picks is never the pack's");
    assert_eq!(skipped("zhuyin/backspace", "zhuyin.xml", zhuyin.as_bytes()), 1);
    // a byte that is no UTF-8, read as the app reads it; as many as put the text past 128 KB
    for bad in [1, 43 << 10] {
        let text = [zhuyin.as_bytes(), b"<!--", &vec![0xFF; bad], b"-->"].concat();
        assert_eq!(skipped("zhuyin/gone", "zhuyin", &text), 1, "{bad}");
    }
    assert_eq!(skipped("zhuyin/gone", "Zhuyin", zhuyin.as_bytes()), 1, "found where case is folded");
}

#[test]
fn a_theme_of_as_many_styles_as_the_app_writes_is_restored() {
    let styles = |n: usize| {
        let more = "<style select=\"qwerty/q\" sticker=\"none\"/>".repeat(n);
        String::from_utf8(theme_xml().to_vec()).unwrap().replace("</theme>", &format!("{more}</theme>"))
    };
    for (n, skipped) in [(1001, 0), (4101, 1)] {
        let xml = styles(n);
        let files = [("themes/mine/theme.xml", xml.as_bytes())];
        assert_eq!(with_phrases(&phone(), "theme", "themes/mine/", &files).len(), skipped, "{n}");
    }
}

// @Uat("PR-98")
#[test]
fn a_themes_directory_is_its_names_whatever_the_files_id() {
    let restored = |platform: Platform, themes: &[(&str, &str)]| {
        let mut ph = phone();
        ph.caps.platform = platform;
        let paths: Vec<String> = themes.iter().map(|(id, _)| format!("themes/{id}/")).collect();
        let files: Vec<String> = paths.iter().map(|p| format!("{p}theme.xml")).collect();
        let texts: Vec<String> = themes.iter().map(|(_, name)| theme_named(name)).collect();
        let entries: Vec<_> = files.iter().zip(&texts).map(|(f, t)| (f.as_str(), t.as_bytes())).collect();
        let zip = written("ohos", &[], paths.iter().map(|p| it("theme", p)).collect(), &entries);
        let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
        prepare(&ph.roots, &token(), &LocalState::default(), vec![]).unwrap();
        assert!(!commit(&ph.roots, &token()).unwrap().still_pending);
        let dir = ext(ph.dir.path()).join("theme/v4");
        let old = fs::read(dir.join("mine/theme.xml")).unwrap() == b"<theme/>";
        (p.skip.iter().map(|s| s.count).sum::<u64>(), crate::disk::names(&dir).unwrap(), old)
    };
    let names = |n: &[&str]| n.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    assert_eq!(restored(Platform::Android, &[("theme", "薄荷")]), (0, names(&["mine", "薄荷"]), true));
    assert_eq!(restored(Platform::Android, &[("mine", "other")]), (0, names(&["mine", "other"]), true));
    for no in ["pixel", "nord", "DeepBlue", "素雅", "x#dark", ".x", "a/b", ".youmo-undo"] {
        assert_eq!(restored(Platform::Android, &[("mine", no)]), (1, names(&["mine"]), true), "{no}");
    }
    let two = [("a", "Mint"), ("b", "mint")];
    assert_eq!(restored(Platform::Android, &two), (1, names(&["Mint", "mine"]), true), "two of one name");
    for platform in [Platform::Ios, Platform::Ohos] {
        assert_eq!(restored(platform, &[("mint", "薄荷")]), (0, names(&["mine", "theme-ae506736"]), true));
        let two = [("a", "薄荷"), ("theme-ae506736", "薄荷")];
        assert_eq!(restored(platform, &two), (1, names(&["mine", "theme-ae506736"]), true), "two of one name");
        assert_eq!(restored(platform, &[("mint", "mine")]), (0, names(&["mine"]), false), "replaced by its name");
    }
}

#[test]
fn a_themes_file_goes_back_to_the_spelling_the_theme_has() {
    let ph = phone();
    let font = named_in_theme("<font name=\"f\" src=\"が.ttf\"/>").replace('が', "か\u{3099}");
    let files = [("themes/mine/theme.xml", font.as_bytes()), ("themes/mine/か\u{3099}.ttf", b"ttf")];
    let zip = written("android", &[], vec![it("theme", "themes/mine/")], &files);
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(p.skip, []);
    assert!(crate::disk::names(&staged(&ph, 1, "themes/mine")).unwrap().contains(&"か\u{3099}.ttf".to_owned()));
    prepare(&ph.roots, &token(), &LocalState::default(), vec![]).unwrap();
}

/// The phone's places the old restore's rules would take away, the backup's staging without them.
fn pruned(ph: &Phone, zip: &[u8]) -> Vec<String> {
    let phrases = "external/data/pinyin/customphrase";
    let all = [phrases, "external/data/data/quickphrase.d/old.mb", "config/conf/chttrans.conf", "config/conf/x.conf"];
    for f in ["config/conf/chttrans.conf", "config/conf/x.conf"] {
        fs::create_dir_all(ext(ph.dir.path()).join("config/conf")).unwrap();
        fs::write(ext(ph.dir.path()).join(f), "old").unwrap();
    }
    let p = inspect(saved(zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(p.rules, Rules::AndroidSame);
    let step = |p: &&str| {
        let (root, rel) = p.split_once('/').unwrap();
        Step { src: None, dst: Place { root: root.into(), rel: rel.into() } }
    };
    prepare(&ph.roots, &token(), &LocalState::default(), all.iter().map(step).collect()).unwrap();
    commit(&ph.roots, &token()).unwrap();
    let there = |p: &&&str| ext(ph.dir.path()).join(p.trim_start_matches("external/")).exists();
    all.iter().filter(|p| !there(p)).map(|p| p.rsplit('/').next().unwrap().to_owned()).collect()
}

#[test]
fn a_skipped_item_is_never_taken_for_an_emptied_one() {
    let big = vec![b'x'; 1 + (16 << 20)];
    let prefs = ("android/shared_prefs/p.xml", &b"new"[..]);
    let with = |items: Vec<Item>, entries: &[(&str, &[u8])]| {
        let items = items.into_iter().chain([it("android", "android/")]).collect();
        let owns = ["customphrase", "quickphrase", "fcitx-config"];
        pruned(&phone(), &written("android", &owns, items, &[entries, &[prefs]].concat()))
    };
    let (phrases, quick) = ("data/pinyin/customphrase", "data/quickphrase.d/");
    let all = ["customphrase", "old.mb", "chttrans.conf", "x.conf"];
    assert_eq!(with(vec![], &[]), all, "emptied");
    assert_eq!(with(vec![it("customphrase", phrases)], &[(phrases, &big)]), all[1..]);
    assert_eq!(with(vec![Item { v: 2, ..it("customphrase", "data/p.json") }], &[("data/p.json", b"")]), all[1..]);
    let no = [("data/quickphrase.d/a.txt", &b"x"[..])];
    assert_eq!(with(vec![it("quickphrase", quick)], &no), ["customphrase", "chttrans.conf", "x.conf"]);
    // another module's config, a later app's
    let x = "config/conf/x.conf";
    assert_eq!(with(vec![it("fcitx-config", x)], &[(x, b"")]), all[..3]);
    // read whole at each opening of the keyboard: a page of options, no more
    let conf = |bytes: usize| {
        let c = "config/conf/chttrans.conf";
        previewed(&written("ohos", &[], vec![it("fcitx-config", c)], &[(c, &big[..bytes])]), &phone()).skip
    };
    assert!(conf(64 << 10).is_empty());
    assert_eq!(conf(1 + (64 << 10)), [skip(Some(ItemKind::FcitxConfig), SkipReason::BadItem, 1, &[])]);
}

#[test]
fn no_step_goes_over_what_is_skipped() {
    let ph = phone();
    let punctuation = "config/conf/punctuation.conf";
    let chttrans = Item { v: 2, ..it("fcitx-config", "config/conf/chttrans.conf") };
    let entries = [(punctuation, &b"new"[..]), ("config/conf/chttrans.conf", b"later")];
    let zip = written("ohos", &[], vec![it("fcitx-config", punctuation), chttrans], &entries);
    for (rel, refused) in [("conf/other.conf", false), ("conf/chttrans.conf", true), ("conf", true)] {
        inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
        fs::write(ext(ph.dir.path()).join(RESTORE_DIR).join("t1/x"), "x").unwrap();
        let step = Step { src: Some("x".into()), dst: Place { root: "config".into(), rel: rel.into() } };
        let done = prepare(&ph.roots, &token(), &LocalState::default(), vec![step]);
        assert_eq!(done, if refused { Err(Refusal::BadPath) } else { Ok(()) }, "{rel}");
    }
}

#[test]
fn what_windows_cannot_name_is_skipped_alone() {
    let mut ph = phone();
    ph.caps.platform = Platform::Windows;
    ph.caps.restores.retain(|k| !matches!(k, ItemKind::Android | ItemKind::Favorites));
    let (odd, fine) = ("data/pinyin/dictionaries/地名?.txt.gz", "data/pinyin/dictionaries/人名.txt.gz");
    let items = vec![
        it("dictionary", odd),
        it("dictionary", fine),
        Item { id: Some("mine".into()), name: Some("我的".into()), ..it("theme", "themes/mine/") },
        it("android", "android/"),
        Item { v: 2, ..it("rarechars", "data/pinyin/CON") },
        it("quickphrase", "data/quickphrase.d/"),
    ];
    let entries: [(&str, &[u8]); 7] = [
        (odd, b"x"),
        (fine, b"y"),
        ("themes/mine/theme.xml", theme_xml()),
        ("themes/mine/a:b.png", b"x"),
        ("android/databases/a|b", b"x"),
        ("data/pinyin/CON", b"x"),
        ("data/quickphrase.d/mine.mb", b"a b"),
    ];
    let zip = written("android", &["quickphrase"], items, &entries);
    let p = previewed(&zip, &ph);
    let skipped = |k, reason, examples: &[&str]| skip(Some(k), reason, 1, examples);
    let bad = SkipReason::BadItem;
    assert_eq!(
        p.skip,
        [
            skipped(ItemKind::Dictionary, bad, &["地名?.txt.gz"]),
            skipped(ItemKind::Theme, bad, &["我的"]),
            skipped(ItemKind::Android, SkipReason::NotOnThisPlatform, &[]),
            skipped(ItemKind::RareChars, SkipReason::NewerItem, &[]),
        ]
    );
    // what fits no item refuses it all, as on a phone
    let astray = written("android", &[], vec![it("customphrase", "data/pinyin/C:x")], &[("data/pinyin/C:x", b"x")]);
    assert_eq!(refused_untouched(&astray, &ph), Refusal::Corrupt { item: Some("data/pinyin/C:x".into()) });
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    prepare(&ph.roots, &token(), &LocalState::default(), Vec::new()).unwrap();
    crate::journal::commit(&ph.roots, &token()).unwrap();
    let there = data(&ph).into_keys().map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>();
    assert!(there.iter().any(|p| p.ends_with("人名.txt.gz")) && there.iter().any(|p| p.ends_with("mine.mb")));
    assert!(!there.iter().any(|p| p.contains('?') || p.contains("a:b") || p.ends_with("CON")), "{there:?}");
}

#[test]
fn a_quick_input_table_windows_cannot_name_is_left_out_by_itself() {
    let on = |platform| {
        let mut ph = phone();
        ph.caps.platform = platform;
        ph.caps.restores.retain(|k| !matches!(k, ItemKind::Android | ItemKind::Favorites));
        ph
    };
    let ph = on(Platform::Windows);
    let dir = "data/quickphrase.d/";
    let of = |entries: &[(&str, &[u8])]| written("android", &["quickphrase"], vec![it("quickphrase", dir)], entries);
    let there = |ph: &Phone| {
        let files = data(ph).into_keys().map(|p| p.to_string_lossy().replace('\\', "/"));
        files.filter_map(|p| Some(p.split_once("/quickphrase.d/")?.1.to_owned())).collect::<Vec<_>>()
    };
    let restored = |ph: &Phone, zip: &[u8]| {
        let p = inspect(saved(zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
        prepare(&ph.roots, &token(), &LocalState::default(), Vec::new()).unwrap();
        crate::journal::commit(&ph.roots, &token()).unwrap();
        p
    };
    let named = |n, examples: &[&str]| [skip(Some(ItemKind::QuickPhrase), SkipReason::BadItem, n, examples)];
    // none of them can be here: what is stays
    let none = of(&[(dir, b""), ("data/quickphrase.d/a|b.mb", b"a b"), ("data/quickphrase.d/CON.mb", b"a b")]);
    let p = restored(&ph, &none);
    assert_eq!((p.skip, p.restore.len()), (named(2, &["CON.mb", "a|b.mb"]).to_vec(), 0));
    assert_eq!(there(&ph), ["old.mb"]);
    let some = of(&[
        ("data/quickphrase.d/人名.mb", b"a b"),
        ("data/quickphrase.d/地名?.mb", b"a b"),
        ("data/quickphrase.d/emoji.mb", b"a b"),
    ]);
    let ph = on(Platform::Windows);
    let p = restored(&ph, &some);
    assert_eq!(p.skip, named(1, &["地名?.mb"]));
    assert_eq!(p.restore, [Restore { kind: ItemKind::QuickPhrase, count: 2, how: ItemKind::QuickPhrase.how() }]);
    assert_eq!(there(&ph), ["emoji.mb", "人名.mb"]);
    // a phone takes them all
    if !cfg!(windows) {
        assert_eq!(previewed(&some, &on(Platform::Ohos)).skip, []);
    }
}

#[test]
fn androids_own_backup_without_a_layer_it_reads_is_restored_by_kind() {
    let layer = |v| Item { v, ..it("android", "android/") };
    for (v, rules) in [(1, Rules::AndroidSame), (2, Rules::Portable)] {
        let entries = [("settings.json", SETTINGS_JSON), ("android/shared_prefs/p.xml", b"x")];
        let zip = written("android", &[], vec![it("settings", "settings.json"), layer(v)], &entries);
        assert_eq!(previewed(&zip, &phone()).rules, rules);
    }
}

#[test]
fn files_a_theme_has_no_use_for_are_left_out() {
    let ph = phone();
    // the app's own stamp by a font's name; a sticker named as a directory
    let font = named_in_theme("<font name=\"f\" src=\".checked\"/>");
    let stamped = [("themes/mine/theme.xml", font.as_bytes()), ("themes/mine/.checked", b"the app's word")];
    assert_eq!(with_phrases(&ph, "theme", "themes/mine/", &stamped).len(), 1);
    let stickers = "<style select=\"qwerty/q\" sticker=\"fonts.png\"/><style select=\"qwerty/w\" sticker=\".a.png\"/>";
    let stickers = named_in_theme(stickers);
    let files: [(&str, &[u8]); 3] = [
        ("themes/mine/theme.xml", stickers.as_bytes()),
        ("themes/mine/fonts.png/big", b"x"),
        ("themes/mine/.a.png", b"x"),
    ];
    let named = pack_check::files(&youmo_scene::theme::reader::theme_plain(&stickers).value().unwrap().clone());
    assert_eq!(named.stickers.len(), 2);
    let zip = written("android", &[], vec![it("theme", "themes/mine/")], &files);
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(crate::disk::names(&staged(&ph, 1, "themes/mine")).unwrap(), ["theme.xml"]);
    discard(&ph.roots, &token());

    let files: [(&str, &[u8]); 5] = [
        ("themes/mine/theme.xml", theme_xml()),
        ("themes/mine/.checked", b"the app's word"),
        ("themes/mine/sub/a.png", b"x"),
        ("themes/mine/fonts/", b""),
        ("themes/mine/layouts/qwerty.xml", b"<layout/>"),
    ];
    let zip = written("android", &[], vec![it("theme", "themes/mine/")], &files);
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    let kept: Vec<_> = tree(&staged(&ph, 1, "themes/mine")).into_keys().collect();
    let at = |n: &str| staged(&ph, 1, "themes/mine").join(n);
    assert_eq!(kept, [at("layouts"), at("layouts/qwerty.xml"), at("theme.xml")]);
    prepare(&ph.roots, &token(), &LocalState::default(), vec![]).unwrap();
    // no way past what layouts/ may hold where case is folded
    let zip =
        written("android", &[], vec![it("theme", "themes/mine/")], &[files[0], ("themes/mine/Layouts/a.png", b"x")]);
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!(tree(&staged(&ph, 1, "themes/mine")).len(), 1);
}

#[test]
fn no_more_layouts_than_the_phone_holds() {
    let ph = phone();
    let dir = files(ph.dir.path()).join("layouts");
    fs::create_dir_all(&dir).unwrap();
    for n in 0..99 {
        fs::write(dir.join(format!("p{n}.xml")), "").unwrap();
    }
    // no layout: left by a save cut short
    fs::write(dir.join(".new-p0.xml"), "").unwrap();
    let ids = ["p1", "new-a", "new-b"];
    let texts = ids.map(layout_xml);
    let paths = ids.map(|i| format!("layouts/{i}.xml"));
    let items = ids.iter().zip(&paths).map(|(i, p)| Item { id: Some(i.to_string()), ..it("layout", p) }).collect();
    let entries: Vec<(&str, &[u8])> = paths.iter().zip(&texts).map(|(p, t)| (p.as_str(), t.as_bytes())).collect();
    let p = previewed(&written("android", &[], items, &entries), &ph);
    assert_eq!(p.skip, [skip(Some(ItemKind::Layout), SkipReason::TooMany, 1, &["new-b"])]);
    // of one backup, past the first 100 none is even staged
    let paths: Vec<String> = (0..103).map(|n| format!("layouts/q{n}.xml")).collect();
    let items = paths.iter().map(|p| it("layout", p)).collect();
    let entries: Vec<(&str, &[u8])> = paths.iter().map(|p| (p.as_str(), &b"x"[..])).collect();
    let p = previewed(&written("android", &[], items, &entries), &ph);
    assert_eq!(
        p.skip.iter().map(|s| (s.reason, s.count)).collect::<Vec<_>>(),
        [(SkipReason::BadItem, 100), (SkipReason::TooMany, 3)]
    );
}

#[test]
fn a_theme_the_phone_has_is_replaced_however_many_there_are() {
    let ph = phone();
    let dir = ext(ph.dir.path()).join("theme/v4");
    // with the one of its own
    for n in 1..100 {
        fs::create_dir_all(dir.join(format!("p{n}"))).unwrap();
    }
    let items = ["mine", "new"].map(|i| Item { id: Some(i.into()), ..it("theme", &format!("themes/{i}/")) }).to_vec();
    let texts = ["mine", "new"].map(theme_named);
    let entries = [("themes/mine/theme.xml", texts[0].as_bytes()), ("themes/new/theme.xml", texts[1].as_bytes())];
    let p = previewed(&written("android", &[], items, &entries), &ph);
    assert_eq!(p.skip, [skip(Some(ItemKind::Theme), SkipReason::TooMany, 1, &["new"])]);
}

#[test]
fn two_files_for_one_place_refuse_the_backup() {
    let ph = phone();
    let phrases = it("customphrase", "data/pinyin/customphrase");
    let both = |android: &str| {
        let entries = [("data/pinyin/customphrase", &b"a"[..]), (android, &b"b"[..])];
        written("android", &[], vec![phrases.clone(), it("android", "android/")], &entries)
    };
    for same in ["data/pinyin/customphrase", "data/pinyin/CustomPhrase", "data/pinyin/customphrase/x"] {
        assert_eq!(refused_untouched(&both(&format!("android/external/{same}")), &ph), Refusal::BadPath, "{same}");
    }
    // beside it: the rest of a directory the shared items are from
    previewed(&both("android/external/data/pinyin/other"), &ph);
}

#[test]
fn a_file_for_a_place_the_phone_has_a_directory_in_refuses_the_backup() {
    let ph = phone();
    fs::create_dir_all(files(ph.dir.path()).join("engine/backups")).unwrap();
    let android = |name: &str| written("android", &[], vec![it("android", "android/")], &[(name, b"x")]);
    assert_eq!(refused_untouched(&android("android/external/data"), &ph), Refusal::BadPath);
    let phrases = written(
        "ohos",
        &[],
        vec![it("customphrase", "data/pinyin/customphrase")],
        &[("data/pinyin/customphrase", b"x")],
    );
    let own = ext(ph.dir.path()).join("data/pinyin/customphrase");
    fs::remove_file(&own).unwrap();
    fs::create_dir(&own).unwrap();
    assert_eq!(refused_untouched(&phrases, &ph), Refusal::BadPath);
    // never put on the phone, whatever is there: the engine's backups, a theme pack no check has seen
    let never =
        ["engine/backups", "external/theme/v4/evil/theme.xml", "external/Theme/V4/evil/a.png", "external/theme/v4"];
    for name in never.map(|n| format!("android/{n}")) {
        let p = inspect(saved(&android(&name)).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
        assert!(p.restore.is_empty() && (0..2).all(|v| !staged(&ph, v, "android").exists()), "{name}");
        discard(&ph.roots, &token());
    }
    let p = previewed(&android("android/external/theme/mine.json"), &ph);
    assert_eq!(p.restore, [Restore { kind: ItemKind::Android, count: 1, how: How::Replace }]);
}

#[test]
fn an_android_layer_another_platform_claims_is_not_staged() {
    let ph = phone();
    let zip = written("ios", &[], vec![it("android", "android/")], &[("android/shared_prefs/p.xml", b"x")]);
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    assert_eq!((p.rules, p.restore), (Rules::Portable, vec![]));
    assert_eq!(p.skip, [skip(Some(ItemKind::Android), SkipReason::NotOnThisPlatform, 1, &[])]);
    assert!(!staged(&ph, 0, "android").exists());
}

#[test]
fn what_the_dialog_shows_of_a_backup_is_one_short_line() {
    let ph = phone();
    let name = format!("好\n\u{202e}\u{2028}{}", "看".repeat(10_000));
    let theme = Item { v: 2, name: Some(name), ..it("theme", "themes/mine/") };
    let unknown: Vec<String> = (0..500).map(|n| format!("later-{n}")).collect();
    let items = unknown.iter().map(|k| it(k, k)).chain([theme]).collect();
    let mut entries: Vec<(&str, &[u8])> = unknown.iter().map(|n| (n.as_str(), &b""[..])).collect();
    entries.push(("themes/mine/theme.xml", b""));
    let p = previewed(&written("android", &[], items, &entries), &ph);
    let name = format!("好{}", "看".repeat(63));
    let newer = SkipReason::NewerItem;
    assert_eq!(p.skip, [skip(None, newer, 500, &[]), skip(Some(ItemKind::Theme), newer, 1, &[&name])]);
}

#[test]
fn a_known_kind_at_anothers_path_refuses_the_backup() {
    let path = "data/pinyin/commonwords.txt";
    let zip = written("android", &[], vec![it("customphrase", path)], &[(path, b"x")]);
    assert_eq!(refused_untouched(&zip, &phone()), Refusal::Corrupt { item: Some(path.into()) });
}

#[test]
fn a_symlink_in_a_data_root_is_not_followed() {
    let ph = phone();
    let away = ph.dir.path().join("away");
    fs::create_dir_all(&away).unwrap();
    let pinyin = ph.dir.path().join("ext/data/pinyin");
    fs::remove_dir_all(&pinyin).unwrap();
    youmo_os_file::testing::link_dir(&away, &pinyin).unwrap();
    let zip = written(
        "android",
        &[],
        vec![it("customphrase", "data/pinyin/customphrase")],
        &[("data/pinyin/customphrase", b"x")],
    );
    assert_eq!(refused_untouched(&zip, &ph), Refusal::BadPath);
    youmo_os_file::testing::link_dir(&away, &files(ph.dir.path()).join(RESTORE_DIR)).unwrap();
    // what a cleaning through it would take for a staging no one owns
    fs::create_dir_all(away.join("photos/2026")).unwrap();
    assert_eq!(refused_untouched(&zip, &ph), Refusal::BadPath, "the restores' own directory");
    youmo_os_file::testing::unlink(&files(ph.dir.path()).join(RESTORE_DIR)).unwrap();
    let theme = ph.dir.path().join("ext/theme/v4/mine");
    fs::remove_dir_all(&theme).unwrap();
    youmo_os_file::testing::link_dir(&away, &theme).unwrap();
    let zip = written("android", &[], vec![it("theme", "themes/mine/")], &[("themes/mine/theme.xml", theme_xml())]);
    assert_eq!(refused_untouched(&zip, &ph), Refusal::BadPath);
    let prefs = ph.dir.path().join("shared_prefs/p.xml");
    fs::remove_file(&prefs).unwrap();
    if let Err(e) = youmo_os_file::testing::link_file(&away.join("p.xml"), &prefs) {
        assert!(youmo_os_file::testing::no_privilege(&e), "{e}");
        eprintln!("skipped the file link: Windows makes a symlink only with the privilege (Developer Mode)");
        return;
    }
    let zip = written("android", &[], vec![it("android", "android/")], &[("android/shared_prefs/p.xml", b"x")]);
    assert_eq!(refused_untouched(&zip, &ph), Refusal::BadPath);
}

#[test]
fn an_item_on_a_volume_not_there_refuses_the_backup() {
    let mut ph = phone();
    ph.roots = roots_of(ph.dir.path(), None);
    let zip = written(
        "android",
        &[],
        vec![it("customphrase", "data/pinyin/customphrase")],
        &[("data/pinyin/customphrase", b"x")],
    );
    assert_eq!(refused_untouched(&zip, &ph), Refusal::Unavailable { item: "data/pinyin/customphrase".into() });
    let zip = written(
        "android",
        &[],
        vec![it("android", "android/")],
        &[("android/shared_prefs/p.xml", b"x"), ("android/external/profile", b"x")],
    );
    assert_eq!(refused_untouched(&zip, &ph), Refusal::Unavailable { item: "android/".into() });
    // nothing on it: read all the same
    let zip = written("android", &[], vec![it("settings", "settings.json")], &[("settings.json", b"{}")]);
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    // skipped where this platform restores none of it
    let zip = written("android", &[], vec![it("android", "android/")], &[("android/external/profile", b"x")]);
    inspect(saved(&zip).path(), &ios(ph.caps.clone()), &ph.roots, &Token::new("t2").unwrap(), &launch()).unwrap();
}

#[test]
fn each_volume_holds_what_it_is_given_room_for() {
    let mut ph = phone();
    let zip = written(
        "android",
        &[],
        vec![it("customphrase", "data/pinyin/customphrase")],
        &[("data/pinyin/customphrase", b"x")],
    );
    // data/, data/pinyin/, staging/, the file and its byte
    let need = 4 * BLOCK + 1;
    ph.caps.free[1].free = ROOM_MARGIN + need - 1;
    assert_eq!(refused_untouched(&zip, &ph), Refusal::NoRoom);
    ph.caps.free[1].free = ROOM_MARGIN + need;
    ph.caps.free[0].free = 0;
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    // both on one partition: what one is given the other lacks
    let both = written(
        "android",
        &[],
        vec![it("settings", "settings.json"), it("customphrase", "data/pinyin/customphrase")],
        &[("settings.json", b"{}"), ("data/pinyin/customphrase", b"x")],
    );
    let all = need + 2 * BLOCK + 2;
    (ph.caps.free[0].free, ph.caps.free[1].free) = (ROOM_MARGIN + all - 1, ROOM_MARGIN + all - 1);
    inspect(saved(&both).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    discard(&ph.roots, &token());
    ph.caps.free[1].disk = 0;
    assert_eq!(refused_untouched(&both, &ph), Refusal::NoRoom);
    (ph.caps.free[0].free, ph.caps.free[1].free) = (ROOM_MARGIN + all, ROOM_MARGIN + all);
    inspect(saved(&both).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
}

#[test]
fn empty_files_and_directories_take_room_too() {
    let mut ph = phone();
    ph.caps.free[1].free = ROOM_MARGIN + 100 * BLOCK;
    let files: Vec<String> = (0..20_000).map(|n| format!("android/external/{n}")).collect();
    let deep: Vec<String> = (0..2000).map(|n| format!("android/external/{n}{}/", "/a".repeat(12))).collect();
    for names in [files, deep] {
        let entries: Vec<(&str, &[u8])> = names.iter().map(|n| (n.as_str(), &b""[..])).collect();
        let zip = written("android", &[], vec![it("android", "android/")], &entries);
        let made = std::rc::Rc::new(std::cell::Cell::new(0u64));
        let count = made.clone();
        crate::disk::hook::HOOK.set(Some(Box::new(move |op, p, _| {
            count.set(
                count.get() + u64::from(op == crate::disk::hook::Op::Make && p.to_string_lossy().contains(STAGING)),
            );
            Ok(())
        })));
        assert_eq!(refused_untouched(&zip, &ph), Refusal::NoRoom);
        crate::disk::hook::HOOK.set(None);
        assert!((3..=100).contains(&made.get()), "{} made", made.get());
    }
}

#[test]
fn roots_wired_wrong_are_refused() {
    let p = Path::new("/x");
    let r = |v| root(p.to_path_buf(), v);
    let roots = |volumes: Vec<Option<PathBuf>>, v| Roots::new(r(0), r(v), r(0), r(0), r(0), vec![], volumes);
    assert!(roots(vec![Some(p.into())], 1).is_err(), "a volume past the list");
    assert!(roots(vec![None, Some(p.into())], 1).is_err(), "no primary");
    assert!(roots(vec![Some(p.into()), None], 1).is_ok(), "a volume not there now");
    assert!(Token::new("../x").is_none() && Token::new("").is_none());
}

#[test]
fn the_phones_own_failures_are_not_the_backups() {
    let ph = phone();
    let zip = full();
    for (kind, want) in [
        (std::io::ErrorKind::StorageFull, Refusal::NoRoom),
        (std::io::ErrorKind::QuotaExceeded, Refusal::NoRoom),
        (std::io::ErrorKind::PermissionDenied, Refusal::Io),
        // the card taken out
        (std::io::ErrorKind::NotFound, Refusal::Io),
    ] {
        crate::disk::hook::HOOK.set(Some(Box::new(move |op, p, _| {
            let staging = op == crate::disk::hook::Op::Make && p.ancestors().any(|a| a.ends_with("data/quickphrase.d"));
            if staging { Err(kind.into()) } else { Ok(()) }
        })));
        // the staging gone too
        assert_eq!(refused_untouched(&zip, &ph), want);
        crate::disk::hook::HOOK.set(None);
    }
    let gone = ph.dir.path().join("picked");
    assert_eq!(inspect(&gone, &ph.caps, &ph.roots, &token(), &launch()), Err(Refusal::Io));
    fs::create_dir(&gone).unwrap();
    assert_eq!(inspect(&gone, &ph.caps, &ph.roots, &token(), &launch()), Err(Refusal::Io), "opens, and does not read");
}

#[test]
fn an_android_entry_goes_by_the_longest_prefix() {
    let ph = phone();
    let root = |p: &str, volume| Root { path: ph.dir.path().join(p), volume };
    let extra =
        vec![("external".to_owned(), root("ext", 1)), ("external/config".to_owned(), root("files/host-config", 0))];
    let [e, d, c, t, l] = [root("e", 0), root("d", 0), root("c", 0), root("t", 0), root("l", 0)];
    let roots = Roots::new(e, d, c, t, l, extra, ph.roots.volumes().to_vec()).unwrap();
    let at = |entry| roots.android(entry).map(|(r, rel)| (r.volume, rel.to_owned()));
    assert_eq!(at("android/external/config/profile"), Some((0, "profile".into())));
    assert_eq!(at("android/external/configs/x"), Some((1, "configs/x".into())));
    assert_eq!((at("android/engine/x"), at("android/other/x")), (Some((0, "x".into())), None));
}

#[test]
fn an_android_item_skipped_gives_back_and_unstages_each_volumes_share() {
    use super::{Fate, Staging};
    use crate::{disk::lock, paths::Names, slot, zip::Sink};
    let ph = phone();
    let held = lock(&ph.roots, None).unwrap();
    slot::open(&ph.roots, &token(), &launch(), &held).unwrap();
    drop(held);
    let mut s = Staging {
        stand_in: None,
        caps: &ph.caps,
        roots: &ph.roots,
        token: &token(),
        fates: vec![Fate::Staged(ItemKind::Android, Dst::Android)],
        paths: vec!["android/".into()],
        derived: vec![false],
        clears: Vec::new(),
        rules: Rules::AndroidSame,
        used: vec![0; 2],
        taken: BTreeMap::new(),
        places: Names::default(),
        android: (0, 0),
        open: None,
        odd: BTreeMap::new(),
        parts: BTreeMap::new(),
        versions: BTreeMap::new(),
        listed: BTreeMap::new(),
        made: BTreeMap::new(),
        switches: Vec::new(),
        no_scheme: None,
    };
    // the external one on volume 1 written more than the one on volume 0
    for (name, bytes) in [("android/shared_prefs/p.xml", &b"x"[..]), ("android/external/profile", &[0; 5000][..])] {
        s.open(name, 0, false).unwrap();
        s.write(bytes).unwrap();
        s.close().unwrap();
    }
    assert!(
        staged(&ph, 0, "android/shared_prefs/p.xml").is_file() && staged(&ph, 1, "android/external/profile").is_file()
    );
    s.skip(0, SkipReason::BadItem).unwrap();
    assert_eq!(s.used, [0, 0]);
    assert!(!staged(&ph, 0, "android").exists() && !staged(&ph, 1, "android").exists());
    discard(&ph.roots, &token());
}

#[test]
fn a_card_whose_undo_does_not_read_does_not_stop_a_restore() {
    let ph = phone();
    // a name under it does not stat: a link to itself
    let undo = ext(ph.dir.path()).join(crate::snapshot::UNDO_DIR);
    youmo_os_file::testing::link_dir(&undo, &undo).unwrap();
    let zip = written("android", &[], vec![it("settings", "settings.json")], &[("settings.json", b"{}")]);
    inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    discard(&ph.roots, &token());
}

#[test]
fn the_quick_phrases_tossed_beside_themselves_are_swept() {
    let ph = phone();
    let gone = ext(ph.dir.path()).join("data/data/.youmo-gone-0");
    fs::create_dir_all(gone.join("x")).unwrap();
    crate::disk::sweep(&ph.roots);
    assert!(!gone.exists());
    assert!(ext(ph.dir.path()).join("data/data/quickphrase.d/old.mb").exists());
}

#[test]
fn what_is_tossed_beside_itself_never_takes_a_name_swept_before() {
    use crate::disk::hook::{NOW, ONE_PARENT};
    let dir = TempDir::new().unwrap();
    let (a, b) = (dir.path().join("in/a"), dir.path().join("in/b"));
    fs::create_dir_all(&a).unwrap();
    fs::create_dir_all(&b).unwrap();
    // HarmonyOS's data group, at one instant
    ONE_PARENT.set(true);
    NOW.set(Some(1));
    let first = crate::disk::toss_to(dir.path(), &a);
    // a sweep that listed it deletes it
    let _ = first.as_ref().map(fs::remove_dir_all);
    let second = crate::disk::toss_to(dir.path(), &b);
    ONE_PARENT.set(false);
    NOW.set(None);
    let (first, second) = (first.unwrap(), second.unwrap());
    for p in [&first, &second] {
        assert_eq!(p.parent(), Some(dir.path().join("in").as_path()));
        assert!(p.file_name().unwrap().to_string_lossy().starts_with(".youmo-gone-"), "{p:?}");
    }
    assert_ne!(first, second);
}

#[test]
fn the_aux_code_table_is_replaced_where_the_backup_has_one_and_never_cleared() {
    let ph = phone();
    let owns = ["auxcode"];
    let with = written("ios", &owns, vec![it("auxcode", AUX_CODE)], &[(AUX_CODE, "啊=kk\n".as_bytes())]);
    let p = previewed(&with, &ph);
    assert_eq!(p.restore, [Restore { kind: ItemKind::AuxCode, count: 1, how: How::Replace }]);
    let without = written("ios", &owns, vec![it("settings", "settings.json")], &[("settings.json", SETTINGS_JSON)]);
    let p = previewed(&without, &ph);
    assert!(p.restore.iter().all(|r| r.kind != ItemKind::AuxCode), "{:?}", p.restore);
}

fn restored_on(zip: &[u8], ph: &Phone) {
    inspect(saved(zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    prepare(&ph.roots, &token(), &LocalState::default(), vec![]).unwrap();
    commit(&ph.roots, &token()).unwrap();
}

fn scheme(id: &str, name: &str, ing: char) -> String {
    let keys = SchemeKeys::built_in("XIAOHE").unwrap().write(name, id);
    keys.replace("ing=K", &format!("ing={ing}"))
}

/// The user's schemes on the phone.
fn schemes(ph: &Phone) -> OwnSchemes {
    OwnSchemes::at(&ph.roots.root(RootId::Engine).path)
}

fn names_of(ph: &Phone) -> Vec<(String, String)> {
    schemes(ph).list().into_iter().map(|s| (s.id, s.name)).collect()
}

// @Uat("SP-122")
#[test]
fn the_schemes_of_a_backup_join_the_phones_and_take_the_place_of_their_own() {
    let ph = phone();
    let of = |id: &str, name: &str, ing| scheme_file::read(scheme(id, name, ing).as_bytes()).unwrap();
    for (id, name, ing) in
        [("own-00000001", "手机的", 'K'), ("own-00000002", "两边都有", 'K'), ("own-00000003", "删掉的", 'L')]
    {
        schemes(&ph).keep(&of(id, name, ing), "", own_schemes::Place::New).unwrap();
    }
    schemes(&ph).delete("own-00000003").unwrap();
    let both = scheme("own-00000002", "改过的", ';');
    let (path, gone, bad) = (
        format!("{SCHEMES}own-00000002.youmosp"),
        format!("{SCHEMES}ABC.youmosp"),
        format!("{SCHEMES}own-00000009.youmosp"),
    );
    let known = format!("{SCHEMES}known.tsv");
    let ready = scheme("ABC", "智能ABC", 'Y');
    let items = [&path, &gone, &bad, &known].map(|p| it("shuangpin", p)).to_vec();
    let rows = "0000000000000001\town-0000000a\t别处删的\n";
    let zip = written(
        "ios",
        &["shuangpin"],
        items,
        &[(&path, both.as_bytes()), (&gone, ready.as_bytes()), (&bad, b"junk"), (&known, rows.as_bytes())],
    );
    let p = previewed(&zip, &ph);
    assert_eq!(p.restore, [Restore { kind: ItemKind::Shuangpin, count: 2, how: How::Merge }]);
    assert_eq!(
        p.skip.iter().map(|s| (s.kind, s.reason, s.count)).collect::<Vec<_>>(),
        [(Some(ItemKind::Shuangpin), SkipReason::BadItem, 1)]
    );
    restored_on(&zip, &ph);
    let mut here = names_of(&ph);
    here.sort();
    let want = [("ABC", "智能ABC"), ("own-00000001", "手机的"), ("own-00000002", "改过的")];
    assert_eq!(here, want.map(|(i, n)| (i.to_string(), n.to_string())));
    let deleted = |id| schemes(&ph).name_of(id).unwrap();
    assert_eq!([deleted("own-00000003"), deleted("own-0000000a")].map(|d| d.0), ["删掉的", "别处删的"]);
    // imported again, the one deleted here is the same scheme
    let again = scheme("", "x", 'L').replace("编号=\n", "");
    let again = scheme_file::read(again.as_bytes()).unwrap();
    assert_eq!(schemes(&ph).keep(&again, "", own_schemes::Place::New).unwrap(), "own-00000003");
}

#[test]
fn a_backup_from_before_the_schemes_leaves_the_phones_and_twenty_are_the_most() {
    let ph = phone();
    let finals = "QWERTYUIOPASDFGHJKLZ";
    for ing in finals.chars().take(19) {
        let read = scheme_file::read(scheme("", "x", ing).replace("编号=\n", "").as_bytes()).unwrap();
        schemes(&ph).keep(&read, "", own_schemes::Place::New).unwrap();
    }
    let without = written("ios", &[], vec![it("auxcode", AUX_CODE)], &[(AUX_CODE, "啊=kk\n".as_bytes())]);
    let other = phone();
    schemes(&other).add_ready("ABC").unwrap();
    restored_on(&without, &other);
    assert_eq!(names_of(&other).len(), 1);
    let paths = ["own-0000000a", "own-0000000b"].map(|id| format!("{SCHEMES}{id}.youmosp"));
    let texts = ["own-0000000a", "own-0000000b"].map(|id| scheme(id, id, 'Z'));
    let entries: Vec<_> = paths.iter().zip(&texts).map(|(p, t)| (p.as_str(), t.as_bytes())).collect();
    let zip = written("ios", &[], paths.iter().map(|p| it("shuangpin", p)).collect(), &entries);
    let p = previewed(&zip, &ph);
    assert_eq!(p.skip.iter().map(|s| s.reason).collect::<Vec<_>>(), [SkipReason::TooMany]);
    restored_on(&zip, &ph);
    assert_eq!(names_of(&ph).len(), 20);
}

/// Nineteen of the user's schemes on the phone, room for one.
fn nearly_full() -> Phone {
    let ph = phone();
    for ing in "QWERTYUIOPASDFGHJKL".chars() {
        let read = scheme_file::read(scheme("", "x", ing).replace("编号=\n", "").as_bytes()).unwrap();
        schemes(&ph).keep(&read, "", own_schemes::Place::New).unwrap();
    }
    ph
}

const OPTIONS: &str = "android/external/config/conf/androidengine.conf";

/// A backup of `texts`' schemes typing with `typed`, `from` a platform; Android's own with its engine's options.
fn typing_with(from: &str, typed: &str, texts: &[(&str, String)]) -> Vec<u8> {
    let paths: Vec<String> = texts.iter().map(|(id, _)| format!("{SCHEMES}{id}.youmosp")).collect();
    let settings = format!(r#"{{"v":{SETTINGS_V},"values":{{"ShuangpinProfile":"{typed}"}}}}"#);
    let options = format!("PageSize=7\nShuangpinProfile={typed}\n\n[Fuzzy]\nL_N=True\n");
    let mut items: Vec<Item> = paths.iter().map(|p| it("shuangpin", p)).collect();
    items.push(it("settings", "settings.json"));
    let mut entries: Vec<(&str, &[u8])> =
        paths.iter().zip(texts).map(|(p, (_, t))| (p.as_str(), t.as_bytes())).collect();
    entries.push(("settings.json", settings.as_bytes()));
    if from == "android" {
        items.push(it("android", "android/"));
        entries.push((OPTIONS, options.as_bytes()));
    }
    written(from, &[], items, &entries)
}

/// 双拼's scheme by the settings a restore of `zip` on `ph` leaves, and why schemes and settings were left out.
fn typed_after(zip: &[u8], ph: &Phone, android: bool) -> (Option<String>, Vec<(Option<ItemKind>, SkipReason)>) {
    let p = inspect(saved(zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    // Android's own restore places its files by its own steps
    let staging = ph.roots.volumes()[1].as_ref().unwrap().join(RESTORE_DIR).join("t1").join(STAGING);
    let mut steps = Vec::new();
    if android {
        let (src, rel) = (format!("{STAGING}/{OPTIONS}"), "config/conf/androidengine.conf".to_owned());
        assert!(staging.join(OPTIONS).exists());
        steps.push(Step { src: Some(src), dst: Place { root: "external".into(), rel } });
        for n in crate::disk::names(&staged(ph, 0, SCHEMES)).unwrap_or_default() {
            let dst = Place { root: "engine".into(), rel: format!("shuangpin/{n}") };
            steps.push(Step { src: Some(format!("{STAGING}/{SCHEMES}{n}")), dst });
        }
    }
    let input_methods_json = r#"{"v":1,"enabled":["pinyin"],"offered":["pinyin"]}"#.to_owned();
    prepare(&ph.roots, &token(), &LocalState { input_methods_json, ..LocalState::default() }, steps).unwrap();
    let mut pending = commit(&ph.roots, &token()).unwrap();
    let typed = if android {
        let text = fs::read_to_string(ext(ph.dir.path()).join("config/conf/androidengine.conf")).unwrap();
        assert!(text.starts_with("PageSize=7\n") && text.ends_with("\n\n[Fuzzy]\nL_N=True\n"), "{text}");
        text.lines().find_map(|l| l.strip_prefix("ShuangpinProfile=").map(str::to_owned))
    } else {
        let json: serde_json::Value = serde_json::from_str(pending.settings_json.as_deref().unwrap_or("{}")).unwrap();
        json["values"]["ShuangpinProfile"].as_str().map(str::to_owned)
    };
    while let Some(step) = pending.steps.first().cloned() {
        pending = platform_step_done(&ph.roots, &pending.turn, &step).unwrap();
    }
    (typed, p.skip.iter().map(|s| (s.kind, s.reason)).collect())
}

// @Uat("SP-122")
#[test]
fn the_scheme_a_backup_types_with_comes_first_or_its_setting_stays_behind() {
    let two = ["own-0000000a", "own-0000000b"].map(|id| (id, scheme(id, id, 'Z')));
    let bad = [two[0].clone(), ("own-0000000b", "junk".to_owned())];
    let left = (Some(ItemKind::Shuangpin), SkipReason::TooMany);
    for from in ["ios", "android"] {
        let android = from == "android";
        let ph = nearly_full();
        let after = typed_after(&typing_with(from, "own-0000000b", &two), &ph, android);
        assert_eq!(after, (Some("own-0000000b".into()), vec![left]), "{from}");
        assert!(schemes(&ph).load("own-0000000b").is_some() && schemes(&ph).load("own-0000000a").is_none());

        // no room at all, or a file that does not read
        for (n, texts, why) in [(1, &two[..], SkipReason::TooMany), (0, &bad[..], SkipReason::BadItem)] {
            let ph = nearly_full();
            if n == 1 {
                schemes(&ph).add_ready("ABC").unwrap();
            }
            fs::create_dir_all(ext(ph.dir.path()).join("config/conf")).unwrap();
            let own = ext(ph.dir.path()).join("config/conf/androidengine.conf");
            fs::write(own, "ShuangpinProfile=MS\n").unwrap();
            let (typed, skip) = typed_after(&typing_with(from, "own-0000000b", texts), &ph, android);
            assert_eq!(typed.as_deref(), android.then_some("MS"), "{from} {why:?}");
            assert_eq!(skip.contains(&(Some(ItemKind::Settings), why)), !android, "{skip:?}");
        }
        // one that needs no file
        let ph = nearly_full();
        assert_eq!(typed_after(&typing_with(from, "Sogou", &[]), &ph, android).0.as_deref(), Some("Sogou"));
    }
}

/// `from-0.8.0.zip`: what 0.8.0's own code wrote (tag v0.8.0, `youmo-backup again android`), typing with 微软, a place
/// pinned under it.
// @Uat("SP-122")
#[test]
fn a_backup_0_8_0_wrote_is_restored_whole() {
    let ph = phone();
    schemes(&ph).add_ready("ABC").unwrap();
    let zip = include_bytes!("../../tests/from-0.8.0.zip");
    assert_eq!(typed_after(zip, &ph, false), (Some("MS".into()), vec![]));
    assert_eq!(names_of(&ph), [("ABC".to_owned(), "智能ABC".to_owned())], "the phone's own stay");
    let engine = &ph.roots.root(RootId::Engine).path;
    let stash = crate::disk::names(&engine.join("learn.restore")).unwrap();
    let words = fs::read(engine.join("learn.restore").join(&stash[0]).join("learning.fxlb")).unwrap();
    let words = youmo_engine::learn::backup::learn_backup::read(&words).unwrap();
    let rows = format!("{:?}", words.state.snapshot(words.state.cut));
    let pinned = format!("{:?}", "sp:MS".encode_utf16().collect::<Vec<u16>>());
    assert!(rows.contains(&pinned), "{rows}");
}

#[test]
fn a_thousand_deleted_schemes_are_still_known_after_a_restore() {
    let ph = phone();
    let name = "\u{20000}".repeat(scheme_file::MOST_NAME);
    let rows: String = (0..1000).map(|i| format!("{i:016x}\town-{i:08x}\t{name}\n")).collect();
    assert!(rows.len() > 64 << 10);
    let known = format!("{SCHEMES}known.tsv");
    let zip = written("ios", &[], vec![it("shuangpin", &known)], &[(&known, rows.as_bytes())]);
    assert_eq!(previewed(&zip, &ph).skip, []);
    restored_on(&zip, &ph);
    assert_eq!(schemes(&ph).name_of("own-00000000"), Some((name, false)));
}

#[test]
fn a_restored_schemes_name_is_numbered_where_another_has_it() {
    let ph = phone();
    let of = |id: &str, name: &str| scheme_file::read(scheme(id, name, 'K').as_bytes()).unwrap();
    for (id, name) in [("own-00000001", "同名"), ("own-00000002", "换掉的")] {
        schemes(&ph).keep(&of(id, name), "", own_schemes::Place::New).unwrap();
    }
    let ids = ["own-00000002", "own-0000000a", "own-0000000b"];
    let texts = [scheme(ids[0], "同名", 'L'), scheme(ids[1], "同名", 'Z'), scheme(ids[2], "换掉的", 'X')];
    let paths = ids.map(|id| format!("{SCHEMES}{id}.youmosp"));
    let known = format!("{SCHEMES}known.tsv");
    let rows = "0000000000000001\town-0000000a\t同名\n";
    let mut entries: Vec<_> = paths.iter().zip(&texts).map(|(p, t)| (p.as_str(), t.as_bytes())).collect();
    entries.push((&known, rows.as_bytes()));
    let items = entries.iter().map(|(p, _)| it("shuangpin", p)).collect();
    restored_on(&written("ios", &[], items, &entries), &ph);
    let mut here = names_of(&ph);
    here.sort();
    let want = [("own-00000001", "同名"), (ids[0], "同名 2"), (ids[1], "同名 3"), (ids[2], "换掉的")];
    assert_eq!(here, want.map(|(i, n)| (i.to_string(), n.to_string())));
    schemes(&ph).delete(ids[1]).unwrap();
    assert_eq!(schemes(&ph).name_of(ids[1]).unwrap().0, "同名 3");
}

// the phone's own backup put back
#[test]
fn a_restored_scheme_the_phone_has_keeps_its_name() {
    let ph = phone();
    let mine = scheme("own-00000001", "我的双拼", 'L');
    schemes(&ph).keep(&scheme_file::read(mine.as_bytes()).unwrap(), "", own_schemes::Place::New).unwrap();
    let path = format!("{SCHEMES}own-00000001.youmosp");
    let zip = written("ios", &[], vec![it("shuangpin", &path)], &[(&path, mine.as_bytes())]);
    restored_on(&zip, &ph);
    assert_eq!(names_of(&ph), [("own-00000001".to_string(), "我的双拼".to_string())]);
}

fn quick(ph: &Phone) -> Vec<String> {
    crate::disk::names(&ext(ph.dir.path()).join("data/data/quickphrase.d")).unwrap()
}

/// The backup restored on a phone with one built-in table off.
fn on_one_off(owns: &[&str], items: Vec<Item>, entries: &[(&str, &[u8])]) -> (Vec<String>, Preview) {
    let mut ph = phone();
    ph.caps = ios(ph.caps);
    fs::write(ext(ph.dir.path()).join("data/data/quickphrase.d/latex.mb.disable"), "").unwrap();
    let zip = written("android", owns, items, entries);
    let p = inspect(saved(&zip).path(), &ph.caps, &ph.roots, &token(), &launch()).unwrap();
    prepare(&ph.roots, &token(), &LocalState::default(), vec![]).unwrap();
    commit(&ph.roots, &token()).unwrap();
    (quick(&ph), p)
}

// @Uat("ST-492")
#[test]
fn a_backup_that_does_not_know_the_switches_leaves_the_phones() {
    let (item, entry) = (it("quickphrase", "data/quickphrase.d/"), ("data/quickphrase.d/mine.mb", &b"a b"[..]));
    let state = "quickphrase/state.json";
    let with = |json: &str| {
        let items = vec![item.clone(), it("quickphrase-state", state)];
        on_one_off(&[], items, &[entry, (state, json.as_bytes())])
    };
    assert_eq!(on_one_off(&[], vec![item.clone()], &[entry]).0, ["latex.mb.disable", "mine.mb"]);
    let (left, p) = on_one_off(&["quickphrase"], vec![], &[]);
    assert_eq!(left, ["latex.mb.disable"], "emptied there, its switches not known");
    assert!(p.restore.iter().any(|r| r.how == How::Clear), "{:?}", p.restore);
    // one it knows wins, and only a table of the app's is turned off
    let known = r#"{"v":1,"off":["emoji.mb","../x","mine.mb"],"used":"u"}"#;
    assert_eq!(with(known).0, ["emoji.mb.disable", "mine.mb", "mine.used"]);
    assert_eq!(with(r#"{"v":1,"off":[]}"#).0, ["mine.mb"]);
    for (bad, reason) in [
        ("[", SkipReason::BadItem),
        (r#"{"v":1,"off":["emoji.mb"],"used":5}"#, SkipReason::BadItem),
        (r#"{"v":2,"off":[]}"#, SkipReason::NewerItem),
    ] {
        let (left, p) = with(bad);
        assert_eq!(left, ["latex.mb.disable", "mine.mb"]);
        assert_eq!(p.skip.iter().map(|s| s.reason).collect::<Vec<_>>(), [reason]);
    }
    // with phrases it cannot restore the phone's stay as they are, the switches too
    let items = vec![item, it("quickphrase-state", state)];
    let entries = [("data/quickphrase.d/a.txt", &b"x"[..]), (state, br#"{"v":1,"off":["emoji.mb"]}"#)];
    assert_eq!(on_one_off(&[], items, &entries).0, ["latex.mb.disable", "old.mb"]);
}
