//! The backup through this binding's conversions, on the host: engine-binding's RustBackupsTest and ios/tools'
//! backup-test.swift run the same turn through theirs. N-API's own glue (`backups`) is one call each, run on a phone.

use std::fs;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use youmo_ohos::backup::*;
use youmo_pack::testing::stored_zip;
use youmo_typist::typist::{Key, Typist};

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

fn typist(pack: &Path, phone: &Path) -> Typist {
    Typist::open(pack, Some(&phone.join("engine")), 0, Duration::ZERO).unwrap()
}

fn typed(t: &mut Typist, keys: &str) -> Vec<String> {
    for c in keys.chars() {
        t.key(Key::Char(c), true).unwrap();
    }
    t.candidates(0, 100).unwrap()
}

/// What each of `keys` gives once the keyboard is opened anew.
fn lists(pack: &Path, phone: &Path, keys: &[&str]) -> Vec<Vec<String>> {
    let mut t = typist(pack, phone);
    let out = keys.iter().map(|k| {
        let list = typed(&mut t, k);
        t.reset().unwrap();
        list
    });
    let out = out.collect();
    assert!(t.close(5000).unwrap());
    out
}

fn restore(file: &Path, platform: BackupPlatform, phone: &Path, owner: &str) -> BackupLocal {
    let before = BackupLocal { settings_json: EMPTY.into(), input_methods_json: IMS.into() };
    let door = Door::new(roots(phone), Some("launch".into())).unwrap();
    door.inspect(&text(file), caps(platform, phone), owner).unwrap();
    door.prepare(owner, before.clone(), vec![]).unwrap();
    let pending = door.commit(owner).unwrap();
    finish(&door, pending, before)
}

#[test]
fn a_choice_learned_and_a_theme_come_back_once_on_every_platform() {
    // a phrase put together and a word of its own
    const KEYS: [&str; 2] = ["women", "a"];
    let sample = Path::new(env!("CARGO_MANIFEST_DIR")).join("../backup/tests/handed-round.zip");
    let platforms = [BackupPlatform::Android, BackupPlatform::Ios, BackupPlatform::Ohos];
    let dir = tempfile::TempDir::new().unwrap();
    let pack = dir.path().join("text.youmopack");
    let data = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")).unwrap();
    fs::write(&pack, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
    for from in platforms {
        let phone = dir.path().join(format!("{from:?}"));
        let now = restore(&sample, from, &phone, "sample");
        let mut t = typist(&pack, &phone);
        // the engine puts a choice first wherever it is typed at the second time (HabitRanker's CORRECTIONS)
        let chosen = KEYS.map(|k| {
            let second = typed(&mut t, k)[1].clone();
            for _ in 0..2 {
                t.reset().unwrap();
                let at = typed(&mut t, k).iter().position(|w| *w == second).unwrap();
                t.pick_at(at as i32, &second, true).unwrap();
            }
            t.reset().unwrap();
            second
        });
        assert!(t.close(5000).unwrap());
        drop(t);
        let learned = lists(&pack, &phone, &KEYS);
        assert_eq!([&learned[0][0], &learned[1][0]], [&chosen[0], &chosen[1]]);

        let (words, file) = (phone.join("words"), phone.join("own"));
        let mut t = typist(&pack, &phone);
        t.export_words(&words).unwrap();
        assert!(t.close(5000).unwrap());
        drop(t);
        let own = BackupOwn {
            build: 1,
            package: None,
            created: 8,
            settings_json: now.settings_json,
            input_methods_json: now.input_methods_json,
            favorites: vec![],
            custom_themes: vec![],
            android: vec![],
        };
        let door = Door::new(roots(&phone), Some("launch".into())).unwrap();
        door.export(caps(from, &phone), own, Some(fs::read(&words).unwrap()), &text(&file)).unwrap();

        for to in platforms {
            let next = dir.path().join(format!("{from:?}-{to:?}"));
            let now = restore(&file, to, &next, "own");
            assert_eq!(lists(&pack, &next, &KEYS), learned, "{from:?} to {to:?}");
            // again, then the sample they are from: the learning as it was, the theme once and the setting its own
            let theme = if to == BackupPlatform::Android { "薄荷" } else { "theme-ae506736" };
            let set = if to == BackupPlatform::Android { "\"薄荷#light\"" } else { "\"user:theme-ae506736#light\"" };
            assert!(now.settings_json.contains(set), "{from:?} to {to:?}: {}", now.settings_json);
            for (file, owner) in [(&file, "again"), (&sample, "sample")] {
                let now = restore(file, to, &next, owner);
                assert!(now.settings_json.contains(set));
                assert_eq!(lists(&pack, &next, &KEYS), learned, "{from:?} to {to:?}, {owner}");
                let themes = fs::read_dir(next.join("themes")).unwrap().map(|d| d.unwrap().file_name());
                assert_eq!(themes.collect::<Vec<_>>(), [theme], "{from:?} to {to:?}, {owner}");
            }
        }

        // cleared on the phone itself, its own backup brings them back
        let mut t = typist(&pack, &phone);
        assert!(t.clear_learned(true).unwrap() && t.close(5000).unwrap());
        drop(t);
        let cleared = lists(&pack, &phone, &KEYS);
        assert!(cleared[0][0] != chosen[0] && cleared[1][0] != chosen[1]);
        restore(&file, from, &phone, "cleared");
        assert_eq!(lists(&pack, &phone, &KEYS), learned, "{from:?} cleared");
    }
}

// the keyboard may read the clipboard, and so take them in, before the restore is over
#[test]
fn the_restored_favourites_go_to_the_clipboard_whatever_becomes_of_the_restore() {
    use youmo_ohos::clips::{Clips, TO_MERGE};
    let backup = Path::new(env!("CARGO_MANIFEST_DIR")).join("../backup/tests/handed-round.zip");
    let dir = tempfile::TempDir::new().unwrap();
    let phone = dir.path().join("phone");
    let clipboard = phone.join("clipboard");
    let opened = |launch: &str| {
        let root = BackupRoot { path: text(&clipboard), volume: 0 };
        let extra = vec![BackupExtraRoot { prefix: "clipboard".into(), root }];
        Door::new(BackupRoots { extra, ..roots(&phone) }, Some(launch.into())).unwrap()
    };
    let door = opened("one");
    let clips = Clips::new(&text(&clipboard));
    // as HarmonyOS reads them: its reads take the lock and a restore's favourites in (the host's reads do not)
    let favorites = || {
        clips.take_in().unwrap();
        clips.list(true).unwrap().into_iter().map(|c| c.text).collect::<Vec<_>>()
    };
    let before = BackupLocal { settings_json: EMPTY.into(), input_methods_json: IMS.into() };
    let mut can = caps(BackupPlatform::Ohos, &phone);
    can.restores.push(BackupKind::Favorites);
    let commit = |owner: &str| {
        door.inspect(&text(&backup), can.clone(), owner).unwrap();
        let step = BackupStep {
            src: Some("staging/clipboard/favorites.json".into()),
            root: "clipboard".into(),
            rel: TO_MERGE.into(),
        };
        door.prepare(owner, before.clone(), vec![step]).unwrap();
        door.commit(owner).unwrap()
    };
    let pending = commit("a");
    assert_eq!(favorites(), ["收藏"]);
    let now = finish(&door, pending, before.clone());
    let undone = door.undo("undo", now.clone()).unwrap();
    finish(&door, undone, now);
    assert_eq!(favorites(), ["收藏"]);

    clips.clear(1).unwrap();
    let pending = commit("b");
    assert_eq!(favorites(), ["收藏"]);
    // its settings could not be written, time and again: given up at another start
    door.platform_step_failed(&pending.turn, false);
    let mut pending = opened("two").recover();
    for launch in ["three", "four", "five", "six"] {
        if pending.can_abandon {
            break;
        }
        let door = opened(launch);
        door.platform_step_failed(&pending.turn, false);
        pending = door.recover();
    }
    assert!(pending.can_abandon, "{pending:?}");
    let door = opened("last");
    let back = door.abandon().unwrap();
    assert!(back.not_back.is_empty(), "{back:?}");
    finish(&door, back, before);
    assert_eq!(favorites(), ["收藏"]);
}

/// The backups each platform's app made (Android's the handed-round file; iOS's and HarmonyOS's written by their
/// apps on a simulator and an emulator, app/src/test/resources/backups/xplat) restored on all three: read, staged,
/// committed, the platform's steps done, the learning waiting for the engine.
#[test]
fn each_platforms_own_backup_restores_on_every_platform() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let samples = [
        ("android", here.join("../backup/tests/handed-round.zip")),
        ("ios", here.join("../../../app/src/test/resources/backups/xplat/ios-0.7.2.youmobackup")),
        ("ohos", here.join("../../../app/src/test/resources/backups/xplat/harmony-0.7.2.youmobackup")),
    ];
    for (from, backup) in samples {
        for platform in [BackupPlatform::Android, BackupPlatform::Ios, BackupPlatform::Ohos] {
            let dir = tempfile::TempDir::new().unwrap();
            let phone = dir.path().join("phone");
            let before = BackupLocal { settings_json: EMPTY.into(), input_methods_json: IMS.into() };
            let door = Door::new(roots(&phone), Some("launch".into())).unwrap();
            let preview = door.inspect(&text(&backup), caps(platform, &phone), "owner").unwrap();
            assert_eq!(preview.platform, from, "{from} on {platform:?}");
            let learns = preview.restore.iter().any(|r| r.kind == BackupKind::Learning);
            assert!(learns, "{from} on {platform:?}: {preview:?}");
            door.heartbeat("owner").unwrap();
            door.prepare("owner", before.clone(), vec![]).unwrap();
            let pending = door.commit("owner").unwrap();
            finish(&door, pending, before);
            let stash = phone.join("engine/learn.restore");
            let learning = fs::read_dir(&stash).unwrap().next().unwrap().unwrap().path().join("learning.fxlb");
            assert!(fs::metadata(&learning).unwrap().len() > 0, "{from} on {platform:?}");
        }
    }
}

// @Uat("VO-84")
#[test]
fn the_voice_writing_goes_into_a_harmony_backup_and_comes_back() {
    let dir = tempfile::TempDir::new().unwrap();
    let [phone, other, out] = ["phone", "other", "out.zip"].map(|n| dir.path().join(n));
    let door = Door::new(roots(&phone), Some("launch".into())).unwrap();
    let writing = "# youmo-voice-writing 1\n微信\tWeChat\n";
    fs::create_dir_all(phone.join("host-data/voice")).unwrap();
    fs::write(phone.join("host-data/voice/writing.txt"), writing).unwrap();
    let own = BackupOwn {
        build: 1,
        package: None,
        created: 7,
        settings_json: EMPTY.into(),
        input_methods_json: IMS.into(),
        favorites: vec![],
        custom_themes: vec![],
        android: vec![],
    };
    let summary = door.export(caps(BackupPlatform::Ohos, &phone), own, None, &text(&out)).unwrap();
    assert!(summary.lacks.is_empty(), "{summary:?}");
    restore(&out, BackupPlatform::Ohos, &other, "owner");
    assert_eq!(writing, fs::read_to_string(other.join("host-data/voice/writing.txt")).unwrap());
}
