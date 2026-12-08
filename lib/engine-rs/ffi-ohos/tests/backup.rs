//! The backup through this binding's conversions, on the host: engine-binding's RustBackupsTest and ios/tools'
//! backup-test.swift run the same turn through theirs. N-API's own glue (`backups`) is one call each, run on a phone.

use std::fs;
use std::path::Path;
use std::process::Command;
use youmo_ohos::backup::*;

const IMS: &str = r#"{"v":1,"enabled":[],"offered":["pinyin","en"]}"#;
const EMPTY: &str = r#"{"v":1,"values":{}}"#;

fn text(p: &Path) -> String {
    p.to_str().unwrap().to_owned()
}

/// The same turn by the backup crate's own calls: what this binding is held to.
fn again(platform: &str, backup: &Path, phone: &Path, out: &Path) {
    let manifest = concat!(env!("CARGO_MANIFEST_DIR"), "/../Cargo.toml");
    let mut cargo = Command::new(env!("CARGO"));
    cargo.args(["run", "-q", "--locked", "--manifest-path", manifest, "-p", "youmo-backup", "--", "again", platform]);
    let o = cargo.args([backup, phone, out]).output().unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

fn roots(phone: &Path) -> BackupRoots {
    let root = |name: &str| {
        fs::create_dir_all(phone.join(name)).unwrap();
        BackupRoot { path: text(&phone.join(name)), volume: 0 }
    };
    BackupRoots {
        engine: root("engine"),
        host_data: root("host-data"),
        host_config: root("host-config"),
        themes: root("themes"),
        layouts: root("layouts"),
        extra: vec![],
        volumes: vec![Some(text(phone))],
    }
}

fn caps(platform: BackupPlatform, phone: &Path) -> BackupCaps {
    use BackupKind::*;
    let android = platform == BackupPlatform::Android;
    let owns = vec![CustomPhrase, CommonWords, RareChars, VoiceWriting, QuickPhrase, FcitxConfig];
    let mut restores = owns.clone();
    restores.extend([Settings, InputMethods, Learning, EnglishBlocked, Dictionary, Theme, Layout]);
    if android {
        restores.extend([Favorites, Android]);
    }
    restores.retain(|k| *k != VoiceWriting || platform != BackupPlatform::Ohos);
    let built_in = |id: &str, light| BackupBuiltIn { id: id.into(), here: id.into(), light, dark: true };
    let mut themes = vec![built_in("pixel", true), built_in("material", true), built_in("amoled-black", false)];
    if android {
        themes.push(built_in("monet", true));
    }
    BackupCaps {
        platform,
        app_version: "0.7.2".into(),
        restores,
        owns: if android { owns } else { vec![] },
        themes,
        input_methods: vec!["pinyin".into(), "en".into()],
        free: vec![BackupRoom { volume: text(phone), free: 1 << 40, disk: 0 }],
    }
}

/// The platform's steps done; its settings and input methods after them.
fn finish(door: &Door, mut pending: BackupPending, mut now: BackupLocal) -> BackupLocal {
    while let Some(step) = pending.steps.first().cloned() {
        assert!(door.platform_step_begins(&pending.turn, &step).unwrap());
        match step.as_str() {
            "settings" => now.settings_json = pending.settings_json.clone().unwrap(),
            "input-methods" => now.input_methods_json = pending.input_methods_json.clone().unwrap(),
            _ => {}
        }
        pending = door.platform_step_done(&pending.turn, &step).unwrap();
    }
    assert!(!pending.still_pending, "{pending:?}");
    now
}

#[test]
fn killed_before_the_platforms_steps_a_restore_is_done_at_the_next_start_and_written_again() {
    let backup = Path::new(env!("CARGO_MANIFEST_DIR")).join("../backup/tests/handed-round.zip");
    for (name, platform) in
        [("android", BackupPlatform::Android), ("ios", BackupPlatform::Ios), ("ohos", BackupPlatform::Ohos)]
    {
        let dir = tempfile::TempDir::new().unwrap();
        let [phone, theirs, ours] = ["phone", "theirs.zip", "ours.zip"].map(|n| dir.path().join(n));
        again(name, &backup, &dir.path().join("their-phone"), &theirs);
        let before = BackupLocal { settings_json: EMPTY.into(), input_methods_json: IMS.into() };

        let first = Door::new(roots(&phone), Some("first".into())).unwrap();
        let preview = first.inspect(&text(&backup), caps(platform, &phone), "owner").unwrap();
        assert_eq!((preview.platform.as_str(), preview.created, preview.android_same), ("android", 7, false));
        let staged = first.token_dirs("owner").unwrap()[0].clone().unwrap();
        let favorites = Path::new(&staged).join("staging/clipboard/favorites.json").exists();
        assert_eq!(favorites, platform == BackupPlatform::Android);
        first.heartbeat("owner").unwrap();
        first.prepare("owner", before.clone(), vec![]).unwrap();
        // killed here: what it answers is lost
        first.commit("owner").unwrap();
        drop(first);

        let door = Door::new(roots(&phone), Some("second".into())).unwrap();
        let pending = door.recover();
        assert!(pending.still_pending && pending.steps == ["settings", "input-methods"], "{pending:?}");
        let now = finish(&door, pending, before);

        // what the engine would merge into none of its own
        let engine = phone.join("engine");
        let stash = fs::read_dir(engine.join("learn.restore")).unwrap().next().unwrap().unwrap().path();
        let learning = fs::read(stash.join("learning.fxlb")).unwrap();
        fs::rename(stash.join("words.en.blocked"), engine.join("words.en.blocked")).unwrap();
        fs::remove_dir_all(engine.join("learn.restore")).unwrap();
        let favorite = BackupFavorite { text: "收藏".into(), time: 1, sensitive: false };
        let own = BackupOwn {
            build: 1,
            package: None,
            created: 7,
            settings_json: now.settings_json.clone(),
            input_methods_json: now.input_methods_json.clone(),
            favorites: if favorites { vec![favorite] } else { vec![] },
            custom_themes: vec![],
            android: vec![],
        };
        let summary = door.export(caps(platform, &phone), own, Some(learning), &text(&ours)).unwrap();
        assert!(summary.lacks.is_empty(), "{summary:?}");
        assert!(fs::read(&ours).unwrap() == fs::read(&theirs).unwrap(), "{name}");

        assert!(door.undo_info().is_some_and(|u| !u.unavailable));
        let pending = door.undo("undo", now.clone()).unwrap();
        assert_eq!(finish(&door, pending, now).settings_json, EMPTY);
        assert!(door.undo_info().is_none() && !phone.join("host-data/pinyin/customphrase").exists());
    }
}

#[test]
fn a_refusal_is_told_by_its_name() {
    let dir = tempfile::TempDir::new().unwrap();
    let (phone, bad) = (dir.path().join("phone"), dir.path().join("bad.zip"));
    fs::write(&bad, "no backup").unwrap();
    let app = Door::new(roots(&phone), Some("launch".into())).unwrap();
    let keyboard = Door::new(roots(&phone), None).unwrap();
    let asked = |d: &Door| d.inspect(&text(&bad), caps(BackupPlatform::Ohos, &phone), "owner").unwrap_err();
    assert_eq!(asked(&app), BackupFailure::NotABackup);
    assert_eq!(asked(&keyboard).to_string(), "Invalid:the App's alone");
    assert!(!keyboard.recover().still_pending && keyboard.undo_info().is_none() && keyboard.kept_aside().is_empty());
}
