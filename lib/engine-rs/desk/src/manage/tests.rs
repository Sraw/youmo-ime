use super::*;
use crate::home::COMMON_WORDS;
use crate::home::tests::{checker, make_a_word, pack, pack_by, rare_pack, voice_pack};
use crate::system::Computer;
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::time::Instant;
use youmo_backup::{AppInfo, Entry, FORMAT, Item, Manifest, Source};
use youmo_pack::built::{
    FUN, TEXT_MIN_VERSION, VOICE_FORMAT, VOICE_FUN_FORMAT, VOICE_FUN_MIN_VERSION, VOICE_MIN_VERSION,
};
use youmo_pack::testing::scratch;
use youmo_typist::typist::{WordKind, lock_user_dir};

struct Engine {
    home: Home,
    desk: Option<Desk>,
    manager: Manager,
}

impl Engine {
    fn new(root: &Path) -> Engine {
        Engine::with(root, |_| Some(u64::MAX / 2))
    }

    fn with(root: &Path, free: fn(&Path) -> Option<u64>) -> Engine {
        Engine::beside(root, None, free)
    }

    fn beside(root: &Path, shared: Option<&Path>, free: fn(&Path) -> Option<u64>) -> Engine {
        let mut home = Home::new(Computer::Windows, root, &root.join("app"), checker()).unwrap();
        home.shared = shared.map(Path::to_owned);
        let about = About {
            version: "0.8.0".into(),
            notes: false,
            which: Shortcuts::Shift,
            voice: false,
            enhanced: false,
            free,
        };
        let mut e = Engine { home, desk: None, manager: Manager::new(about) };
        let Engine { home, desk, manager } = &mut e;
        let _ = manager.start(&mut Here { home, desk, offset_ms: 0 });
        e.told();
        e
    }

    // as the engine's loop does after each
    fn told(&mut self) {
        if let (Some(desk), Some(Ok(settings))) = (self.desk.as_mut(), self.home.settings()) {
            desk.set(settings).unwrap();
        }
    }

    // with a pack in use
    fn open(root: &Path) -> Engine {
        let mut e = Engine::new(root);
        if e.desk.is_none() {
            let file = root.join("new.youmopack");
            fs::write(&file, pack(TEXT_MIN_VERSION + 1, b"one")).unwrap();
            let read = e.ok(json!({"do": "pack.file", "path": file}));
            e.ok(json!({"do": "pack.use", "token": read["token"]}));
        }
        e
    }

    // a restore or an undo that cannot be finished
    fn till_it_can_be_given_up(mut self, root: &Path) -> Engine {
        for _ in 0..10 {
            if self.ok(json!({"do": "state"}))["restore"]["pending"]["can_abandon"] == json!(true) {
                return self;
            }
            self.close();
            self = Engine::open(root);
        }
        panic!("never to be given up");
    }

    fn hear(&mut self, ask: Json) -> Answered {
        let Engine { home, desk, manager } = self;
        let answered = manager.hear(&mut Here { home, desk, offset_ms: 0 }, &ask);
        self.told();
        answered
    }

    fn ask(&mut self, ask: Json) -> Json {
        match self.hear(ask) {
            Answered::Now(json) => json,
            Answered::Later(work) => work(),
        }
    }

    fn ok(&mut self, ask: Json) -> Json {
        let said = self.ask(ask.clone());
        assert!(said.get("error").is_none(), "{ask}: {said}");
        said
    }

    fn error(&mut self, ask: Json) -> String {
        let said = self.ask(ask.clone());
        said["error"].as_str().unwrap_or_else(|| panic!("{ask}: {said}")).to_owned()
    }

    fn texts(&mut self, list: &str) -> Vec<String> {
        let said = self.ok(json!({"do": "words", "list": list}));
        said["rows"].as_array().unwrap().iter().map(|r| r["text"].as_str().unwrap().to_owned()).collect()
    }

    fn is(&mut self, key: &str) -> Json {
        self.ok(json!({"do": "settings"}))["settings"][key]["is"].clone()
    }

    fn close(self) {
        self.desk.into_iter().for_each(Desk::close);
    }
}

fn file(root: &Path) -> Json {
    serde_json::from_slice(&fs::read(root.join("settings.json")).unwrap()).unwrap()
}

#[test]
fn the_shared_pack_is_used_until_the_user_takes_their_own_which_goes_only_when_asked() {
    let root = scratch("manage-shared");
    let shared = root.join("text-00aa.youmopack");
    fs::write(&shared, pack(TEXT_MIN_VERSION + 1, b"shared")).unwrap();
    let start = |shared: &Path| Engine::beside(&root, Some(shared), |_| Some(u64::MAX / 2));
    let of = |e: &mut Engine| {
        let pack = e.ok(json!({"do": "state"}))["pack"].clone();
        let version = |v: &Json| v.as_i64().map(|v| v as i32 - TEXT_MIN_VERSION);
        (version(&pack["version"]), pack["shared"] == true, version(&pack["other"]["version"]))
    };
    let packs = || fs::read_dir(root.join("packs")).unwrap().count();
    let file = root.join("a.youmopack");
    let read = |e: &mut Engine, version: i32, bytes: &[u8]| {
        fs::write(&file, pack(version, bytes)).unwrap();
        e.ask(json!({"do": "pack.file", "path": file}))
    };

    let mut e = start(&shared);
    assert_eq!(of(&mut e), (Some(1), true, None));
    assert_eq!(packs(), 0, "nothing of it is copied");
    assert_eq!(read(&mut e, TEXT_MIN_VERSION + 1, b"shared")["error"], json!("pack.same"));
    let older = read(&mut e, TEXT_MIN_VERSION, b"own");
    assert_eq!(older["now"], json!(TEXT_MIN_VERSION + 1));
    e.ok(json!({"do": "pack.use", "token": older["token"]}));
    assert_eq!(of(&mut e), (Some(0), false, Some(1)));
    e.close();
    let mut e = start(&shared);
    assert_eq!(of(&mut e), (Some(0), false, Some(1)), "chosen, it stays though it is older");
    e.close();

    let newer = root.join("text-00bb.youmopack");
    fs::write(&newer, pack(TEXT_MIN_VERSION + 2, b"newer")).unwrap();
    let mut e = start(&newer);
    assert_eq!(of(&mut e), (Some(2), true, Some(0)), "another shared one was not what it was chosen over");
    // read again while it lies there unused, and not taken
    let again = read(&mut e, TEXT_MIN_VERSION, b"own");
    assert!(again["token"].is_u64(), "{again}");
    e.ok(json!({"do": "cancel"}));
    assert_eq!(of(&mut e), (Some(2), true, Some(0)), "the user's own is there still");
    e.ok(json!({"do": "pack.shared"}));
    assert_eq!((of(&mut e), packs()), ((Some(2), true, None), 0));
    e.close();

    let mut e = start(&newer);
    let own = read(&mut e, TEXT_MIN_VERSION + 3, b"own");
    e.ok(json!({"do": "pack.use", "token": own["token"]}));
    e.close();
    fs::remove_file(&newer).unwrap();
    let mut e = start(&newer);
    assert_eq!(of(&mut e), (Some(3), false, None), "the drive of the shared one is not there");
    assert_eq!(e.error(json!({"do": "pack.shared"})), "gone");
    fs::write(&newer, pack(TEXT_MIN_VERSION + 2, b"newer")).unwrap();
    assert_eq!(of(&mut e), (Some(3), false, Some(2)));
    assert_eq!(read(&mut e, TEXT_MIN_VERSION + 2, b"newer")["error"], json!("pack.installed"));
    assert_eq!(packs(), 3, "no copy of it: the pack, its name and what it was chosen over");
    e.ok(json!({"do": "pack.shared"}));
    assert_eq!((of(&mut e), packs()), ((Some(2), true, None), 0));
    e.close();
}

#[test]
fn a_shared_pack_that_does_not_open_may_be_imported() {
    let root = scratch("manage-shared-bad");
    let shared = root.join("text-00aa.youmopack");
    let good = pack(TEXT_MIN_VERSION + 1, b"shared");
    let data = fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")).unwrap();
    let at = good.windows(64).position(|w| w == &data[..64]).unwrap();
    let mut bad = good.clone();
    bad[at..at + 64].fill(0xff);
    fs::write(&shared, bad).unwrap();
    let file = root.join("a.youmopack");
    let read = |e: &mut Engine, bytes: &[u8]| {
        fs::write(&file, bytes).unwrap();
        e.ok(json!({"do": "pack.file", "path": file}))["token"].clone()
    };
    let mut e = Engine::beside(&root, Some(&shared), |_| Some(u64::MAX / 2));
    assert!(e.desk.is_none());
    // one more of their own, so that an engine is open
    let own = read(&mut e, &pack(TEXT_MIN_VERSION, b"own"));
    e.ok(json!({"do": "pack.use", "token": own}));
    let same = read(&mut e, &good);
    e.ok(json!({"do": "pack.use", "token": same}));
    let state = e.ok(json!({"do": "state"}));
    assert_eq!((&state["pack"]["version"], &state["pack"]["shared"]), (&json!(TEXT_MIN_VERSION + 1), &json!(false)));
    e.close();
}

#[test]
fn an_import_that_does_not_open_leaves_the_pack_that_was_open() {
    let root = scratch("manage-back");
    let shared = root.join("text-00aa.youmopack");
    let mut e = Engine::beside(&root, Some(&shared), |_| Some(u64::MAX / 2));
    let file = root.join("a.youmopack");
    let read = |e: &mut Engine, version: i32, bytes: &[u8]| {
        fs::write(&file, pack(version, bytes)).unwrap();
        e.ok(json!({"do": "pack.file", "path": file}))["token"].clone()
    };
    let own = read(&mut e, TEXT_MIN_VERSION, b"own");
    e.ok(json!({"do": "pack.use", "token": own}));
    let before = fs::read_dir(root.join("packs")).unwrap().flatten().map(|f| f.path()).collect::<Vec<_>>();
    // its drive is back, and at the next start it would be the first
    fs::write(&shared, pack(TEXT_MIN_VERSION + 1, b"shared")).unwrap();
    let new = read(&mut e, TEXT_MIN_VERSION + 2, b"new");
    let packs = fs::read_dir(root.join("packs")).unwrap().flatten().map(|f| f.path());
    let taken = packs.filter(|p| !before.contains(p)).collect::<Vec<_>>();
    assert_eq!(taken.len(), 1, "{taken:?}");
    fs::remove_file(&taken[0]).unwrap();
    assert_eq!(e.error(json!({"do": "pack.use", "token": new})), "pack.not_opened");
    let state = e.ok(json!({"do": "state"}));
    assert_eq!((&state["pack"]["version"], &state["open"]), (&json!(TEXT_MIN_VERSION), &json!(true)));
    e.close();
}

#[test]
fn with_no_pack_the_settings_are_there_and_a_pack_read_is_opened_once_the_user_says_so() {
    let root = scratch("manage-pack");
    let mut e = Engine::new(&root);
    let state = e.ok(json!({"do": "state"}));
    assert_eq!((&state["pack"]["is"], &state["open"]), (&json!("missing"), &json!(false)));
    assert_eq!(e.is("PageSize"), json!(7));
    assert_eq!(e.error(json!({"do": "words", "list": "learned"})), "no_engine");
    let file = root.join("a.youmopack");
    let read = |e: &mut Engine, bytes: &[u8]| {
        fs::write(&file, bytes).unwrap();
        e.ask(json!({"do": "pack.file", "path": file}))
    };
    let first = read(&mut e, &pack(TEXT_MIN_VERSION + 1, b"one"));
    assert_eq!((&first["version"], &first["now"]), (&json!(TEXT_MIN_VERSION + 1), &Json::Null));
    assert!(e.desk.is_none());
    e.ok(json!({"do": "pack.use", "token": first["token"]}));
    let state = e.ok(json!({"do": "state"}));
    assert_eq!((&state["pack"]["is"], &state["open"], &state["keeps"]), (&json!("ready"), &json!(true), &json!(true)));
    assert_eq!(e.error(json!({"do": "pack.use", "token": first["token"]})), "gone", "done once");

    let mut damaged = pack(TEXT_MIN_VERSION + 2, &[7; 5_000]);
    let at = damaged.windows(100).position(|w| w == [7; 100]).unwrap();
    damaged[at] = 8;
    let reads: [(Vec<u8>, &str); 4] = [
        (damaged, "pack.damaged"),
        (pack_by([7; 32], TEXT_MIN_VERSION + 2, b""), "pack.signature"),
        (b"a photo".to_vec(), "pack.not_a_pack"),
        (pack(TEXT_MIN_VERSION + 1, b"one"), "pack.same"),
    ];
    for (bytes, why) in reads {
        assert_eq!(read(&mut e, &bytes)["error"], json!(why));
    }
    let older = read(&mut e, &pack(TEXT_MIN_VERSION, b"older"));
    assert_eq!((&older["version"], &older["now"]), (&json!(TEXT_MIN_VERSION), &json!(TEXT_MIN_VERSION + 1)));
    e.ok(json!({"do": "cancel"}));
    assert_eq!(e.error(json!({"do": "pack.use", "token": older["token"]})), "gone");
    assert_eq!(fs::read_dir(root.join("packs")).unwrap().count(), 2, "what was not wanted is not left");
    e.close();
    let mut full = Engine::with(&root, |_| Some(1 << 20));
    assert_eq!(read(&mut full, &pack(TEXT_MIN_VERSION + 2, b"two"))["error"], json!("pack.no_room"));
}

#[test]
fn one_file_is_read_at_a_time_and_one_nobody_waits_for_is_let_go() {
    let root = scratch("manage-stage");
    let mut e = Engine::open(&root);
    let words = root.join("words.txt");
    fs::write(&words, "你好 ni hao\n").unwrap();
    let ask = json!({"do": "words.file", "path": words});
    let Answered::Later(work) = e.hear(ask.clone()) else { panic!("read on the engine's thread") };
    assert!(e.manager.busy());
    assert_eq!(e.error(ask.clone()), "busy");
    e.manager.left();
    assert_eq!(work()["error"], json!("gone"));
    assert!(!e.manager.busy() && !root.join("import/words").exists());
    let read = e.ok(ask);
    assert_eq!(read["words"], json!(1));
    assert_eq!(e.ok(json!({"do": "words.import", "token": read["token"]}))["imported"], json!(1));
    e.close();
}

#[test]
fn the_shortcuts_the_settings_page_sets_are_the_desks_at_once() {
    let root = scratch("manage-shortcuts");
    let mut e = Engine::open(&root);
    assert_eq!(e.is("desk_shortcuts"), json!(""));
    e.ok(json!({"do": "settings.set", "values": {"desk_shortcuts": "next=Ctrl+Alt+78"}}));
    let set = &e.desk.as_ref().unwrap().settings().shortcuts;
    assert_eq!(set.of(crate::bindings::Act::Next).map(|c| c.vk), Some(78));
    e.close();
}

#[test]
fn a_setting_is_set_at_once_and_what_is_not_known_here_stays() {
    let root = scratch("manage-set");
    let stored = r#"{"PageSize": 5, "later": {"a": [1]}, "keyboard_height_percent": 30, "ModelLevel": "Highest"}"#;
    fs::write(root.join("settings.json"), stored).unwrap();
    let mut e = Engine::open(&root);
    let said = e.ok(json!({"do": "settings.set", "values": {"PageSize": 9, "Fuzzy/L_N": true, "Prediction": false}}));
    assert_eq!(said["settings"]["PageSize"]["is"], json!(9));
    let options = &e.desk.as_ref().unwrap().settings().options;
    assert!(options.contains(&("PageSize".into(), "9".into())), "{options:?}");
    let now = file(&root);
    assert_eq!((&now["later"], &now["keyboard_height_percent"]), (&json!({"a": [1]}), &json!(30)));
    assert_eq!(now["ModelLevel"], json!("Highest"), "a later version's");
    e.ok(json!({"do": "settings.set", "values": {"PageSize": null}}));
    assert_eq!((e.is("PageSize"), file(&root).get("PageSize")), (json!(7), None));
    for (key, value) in [("PageSize", json!(99)), ("keyboard_height_percent", json!(40)), ("none", json!(1))] {
        assert_eq!(e.error(json!({"do": "settings.set", "values": {key: value}})), "settings.value");
    }
    e.ok(json!({"do": "settings.set", "methods": ["keyboard-us", "engine-pinyin"]}));
    assert_eq!(e.desk.as_ref().unwrap().settings().methods, ["keyboard-us", "engine-pinyin"]);
    assert_eq!(e.error(json!({"do": "settings.set", "methods": []})), "settings.value");
    e.close();
}

#[test]
fn a_settings_file_that_does_not_read_is_never_written_over() {
    let root = scratch("manage-unread");
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "settings.set", "values": {"PageSize": 9}}));
    let cut = "{\"PageSize\": 9, \"Predic";
    fs::write(root.join("settings.json"), cut).unwrap();
    assert_eq!(e.ok(json!({"do": "state"}))["settings_read"], json!(false));
    assert_eq!(e.error(json!({"do": "settings.set", "values": {"PageSize": 5}})), "settings.unread");
    assert_eq!(e.error(json!({"do": "backup.undo"})), "settings.unread");
    assert_eq!(fs::read_to_string(root.join("settings.json")).unwrap(), cut);
    let put_by = e.ok(json!({"do": "settings.put_by"}));
    assert_eq!(fs::read_to_string(root.join(put_by["name"].as_str().unwrap())).unwrap(), cut);
    e.ok(json!({"do": "settings.set", "values": {"PageSize": 5}}));
    assert_eq!(file(&root)["PageSize"], json!(5));
    e.close();
}

#[test]
fn a_restore_or_an_undo_given_up_is_not_finished_first_though_it_now_could_be() {
    let root = scratch("manage-given-up");
    let theirs = phones(&root, learning("manage-given-up-words"));
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "words.put", "text": "默认", "pinyin": "mo ren"}));
    let mine = (vec!["默认".to_owned()], json!(7));
    let both = (vec!["幽默".to_owned(), "默认".into()], json!(9));
    let mut there = mine.clone();
    for (restores, other) in [(true, &both), (false, &mine)] {
        // settings.json cannot be written while its new one is a folder
        let block = root.join("settings.json.new");
        let stuck = |e: &mut Engine| {
            fs::create_dir(&block).unwrap();
            let ask = if restores {
                let read = e.ok(json!({"do": "backup.file", "path": theirs}));
                json!({"do": "backup.restore", "token": read["token"]})
            } else {
                json!({"do": "backup.undo"})
            };
            let said = e.ok(ask);
            assert!(!said["restore"]["pending"].is_null(), "{said}");
        };
        stuck(&mut e);
        assert_eq!(e.error(json!({"do": "backup.abandon"})), "backup.busy", "not after one failure");
        e = e.till_it_can_be_given_up(&root);
        fs::remove_dir(&block).unwrap();
        let said = e.ok(json!({"do": "backup.abandon"}));
        assert!(said["restore"]["pending"].is_null(), "{said}");
        let now = |e: &mut Engine| {
            let mut words = e.texts("added");
            words.sort();
            (words, e.is("PageSize"))
        };
        assert_eq!(now(&mut e), there, "as before it");
        // and done after all, for the undo to come
        if restores {
            let read = e.ok(json!({"do": "backup.file", "path": theirs}));
            e.ok(json!({"do": "backup.restore", "token": read["token"]}));
        } else {
            e.ok(json!({"do": "backup.undo"}));
        }
        assert_eq!(&now(&mut e), other);
        there = other.clone();
    }
    e.close();
}

#[test]
fn giving_up_a_restore_that_went_through_meanwhile_says_so_and_changes_nothing() {
    let root = scratch("manage-given-up-late");
    let theirs = phones(&root, learning("manage-given-up-late-words"));
    let mut e = Engine::open(&root);
    let block = root.join("settings.json.new");
    fs::create_dir(&block).unwrap();
    let read = e.ok(json!({"do": "backup.file", "path": theirs}));
    e.ok(json!({"do": "backup.restore", "token": read["token"]}));
    e = e.till_it_can_be_given_up(&root);
    // the page is still as it was made before this
    fs::remove_dir(&block).unwrap();
    e.close();
    e = Engine::open(&root);
    assert_eq!(e.error(json!({"do": "backup.abandon"})), "backup.nothing_left");
    assert_eq!((e.is("PageSize"), e.texts("added")), (json!(9), vec!["幽默".to_owned()]));
    let now = &e.ok(json!({"do": "state"}))["restore"];
    assert!(now["pending"].is_null() && !now["undo"].is_null(), "{now}");
    e.close();
}

#[cfg(unix)]
#[test]
fn a_disk_that_takes_nothing_leaves_the_settings_as_they_were() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("manage-full");
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "settings.set", "values": {"PageSize": 9}}));
    let before = fs::read(root.join("settings.json")).unwrap();
    let mode = |m| fs::set_permissions(&root, fs::Permissions::from_mode(m)).unwrap();
    mode(0o555);
    let said = e.ask(json!({"do": "settings.set", "values": {"PageSize": 5}}));
    mode(0o755);
    assert_eq!([&said["error"], &said["kind"]], ["io", "PermissionDenied"]);
    assert_eq!(fs::read(root.join("settings.json")).unwrap(), before);
    assert_eq!(e.is("PageSize"), json!(9));
    e.close();
}

#[test]
fn words_are_listed_found_removed_and_cleared() {
    let root = scratch("manage-words");
    let mut e = Engine::open(&root);
    for (text, pinyin) in [("幽默", "you mo"), ("默认", "mo ren"), ("你好", "ni hao")] {
        e.ok(json!({"do": "words.put", "text": text, "pinyin": pinyin}));
    }
    assert_eq!(e.error(json!({"do": "words.put", "text": "你好", "pinyin": "ni"})), "words.wrong_reading");
    let found = e.ok(json!({"do": "words", "list": "added", "find": "Mo'"}));
    assert_eq!((&found["total"], &found["found"]), (&json!(3), &json!(2)));
    assert_eq!(found["rows"][0]["text"], json!("默认"), "those that begin with it first");
    let page = e.ok(json!({"do": "words", "list": "added", "from": 2, "count": 5}));
    assert_eq!(page["rows"].as_array().unwrap().len(), 1);
    let gone = e.ok(json!({"do": "words.remove", "list": "added", "rows": [found["rows"][0]]}));
    assert_eq!(gone["removed"], json!(1));
    assert_eq!(e.texts("added").len(), 2);
    e.ok(json!({"do": "words.put", "text": "你好", "block": true, "pinyin": "ni hao"}));
    let counts = e.ok(json!({"do": "words.counts"}));
    assert_eq!(counts["blocked"], json!(1));
    e.ok(json!({"do": "words.clear", "all": false}));
    assert_eq!(e.texts("blocked"), ["你好"], "what the user set stays");
    e.ok(json!({"do": "words.clear", "all": true}));
    assert!(e.texts("added").is_empty() && e.texts("blocked").is_empty());
    e.close();
}

#[test]
fn the_library_goes_out_to_a_file_and_back() {
    let root = scratch("manage-export");
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "words.put", "text": "幽默", "pinyin": "you mo"}));
    let out = root.join("out.fxlb");
    e.ok(json!({"do": "words.export", "path": out}));
    e.ok(json!({"do": "words.clear", "all": true}));
    let read = e.ok(json!({"do": "words.file", "path": out}));
    assert!(read["made"].is_number() && read["words"].is_null());
    assert_eq!(e.ok(json!({"do": "words.import", "token": read["token"]}))["restored"], json!(true));
    assert_eq!(e.texts("added"), ["幽默"]);
    fs::write(&out, &fs::read(&out).unwrap()[..40]).unwrap();
    assert_eq!(e.error(json!({"do": "words.file", "path": out})), "words.not_a_backup");
    e.close();
}

#[test]
fn a_phrase_is_put_changed_and_taken_away_and_typed_at_once() {
    let root = scratch("manage-phrases");
    let mut e = Engine::open(&root);
    let one = json!({"key": "dz", "order": 1, "value": "长安街一号"});
    e.ok(json!({"do": "phrases.put", "new": one}));
    let typist = |e: &mut Engine| {
        let t = &mut e.desk.as_mut().unwrap().typist;
        "dz".chars().for_each(|c| drop(t.hardware_key(c as i32, 0, false, false).unwrap()));
        let all = t.candidates(0, 5).unwrap();
        t.reset().unwrap();
        all
    };
    assert_eq!(typist(&mut e).first().map(String::as_str), Some("长安街一号"));
    assert_eq!(e.error(json!({"do": "phrases.put", "new": one})), "phrases.there");
    assert_eq!(e.error(json!({"do": "phrases.put", "new": {"key": "d z", "order": 1, "value": "x"}})), "phrases.key");
    let two = json!({"key": "dz", "order": -1, "value": "长安街一号"});
    assert_eq!(e.ok(json!({"do": "phrases.put", "old": one, "new": two}))["rows"], json!([two]));
    assert!(!typist(&mut e).contains(&"长安街一号".to_owned()), "turned off");
    assert_eq!(e.ok(json!({"do": "phrases.put", "old": two}))["rows"], json!([]));
    assert_eq!(e.error(json!({"do": "phrases.put", "old": two})), "gone");
    let quick = json!({"key": "dh", "content": "12345", "note": "", "folder": "", "variables": false});
    assert_eq!(e.ok(json!({"do": "quick.put", "new": quick}))["rows"], json!([quick]));
    assert_eq!(e.ok(json!({"do": "quick.put", "old": quick}))["rows"], json!([]));
    e.close();
}

#[test]
fn a_file_of_phrases_is_counted_added_and_written_as_it_was_read() {
    let root = scratch("manage-phrases-file");
    let mut e = Engine::open(&root);
    let one = json!({"key": "dz", "order": -1, "value": "长安街一号"});
    e.ok(json!({"do": "phrases.put", "new": one}));
    let (file, out) = (root.join("mine.txt"), root.join("out.txt"));
    fs::write(&file, "dz,1=长安街一号\ndy,1=\"第一行\\n第二行\"\n").unwrap();
    let read = |e: &mut Engine| e.ok(json!({"do": "phrases.file", "path": file}));
    let told = read(&mut e);
    assert_eq!((&told["added"], &told["over"], &told["name"]), (&json!(1), &json!(0), &json!("mine.txt")));
    assert_eq!(e.ok(json!({"do": "phrases"}))["rows"], json!([one]), "not yet");
    assert_eq!(e.error(json!({"do": "quick.import", "token": told["token"]})), "gone", "read for another thing");
    let token = read(&mut e)["token"].clone();
    assert_eq!(e.ok(json!({"do": "phrases.import", "token": token})), json!({"added": 1, "over": 0, "most": 5_000}));
    assert_eq!(e.error(json!({"do": "phrases.import", "token": token})), "gone");
    assert_eq!(typed(&mut e, "dy")[0], "第一行\n第二行", "typed at once");
    assert_eq!(list(&e.ok(json!({"do": "phrases"})), "key"), ["dy", "dz"]);

    e.ok(json!({"do": "phrases.export", "path": out}));
    let there = e.ok(json!({"do": "phrases"}))["rows"].clone();
    for row in there.as_array().unwrap() {
        e.ok(json!({"do": "phrases.put", "old": row}));
    }
    let token = e.ok(json!({"do": "phrases.file", "path": out}))["token"].clone();
    e.ok(json!({"do": "phrases.import", "token": token}));
    let back = e.ok(json!({"do": "phrases"}))["rows"].clone();
    let sorted = |rows: &Json| {
        let mut all: Vec<String> = rows.as_array().unwrap().iter().map(Json::to_string).collect();
        all.sort();
        all
    };
    assert_eq!(sorted(&back), sorted(&there), "one turned off too");

    fs::write(&file, b"\xff\xd8\xff\xe0\0\x10JFIF").unwrap();
    assert_eq!(e.error(json!({"do": "phrases.file", "path": file})), "not_text");
    assert_eq!(e.ok(json!({"do": "phrases"}))["rows"], back);
    e.close();
}

#[test]
fn a_file_of_quick_input_is_counted_added_and_written_as_fcitx_reads_it() {
    let root = scratch("manage-quick-file");
    let mut e = Engine::open(&root);
    let mine = json!({"key": "dh", "content": "12345", "note": "", "folder": "", "variables": false});
    e.ok(json!({"do": "quick.put", "new": mine}));
    let (file, out) = (root.join("QuickPhrase.mb"), root.join("out.mb"));
    fs::write(&file, "dh 12345\ndz 长安街 一号\n电话 67890\n").unwrap();
    let counts = |j: &Json| ["added", "duplicates", "keyless", "bad_key", "over"].map(|n| j[n].as_i64().unwrap());
    // read the same in UTF-16 with its mark, and in GBK; one broken line in UTF-8 costs itself alone
    let wide: Vec<u8> =
        "\u{feff}dh 12345\ndz 长安街 一号\n电话 67890\n".encode_utf16().flat_map(u16::to_le_bytes).collect();
    let gbk = b"dh 12345\ndz \xB3\xA4\xB0\xB2\xBD\xD6 \xD2\xBB\xBA\xC5\n\xB5\xE7\xBB\xB0 67890\n";
    let broken = [&fs::read(&file).unwrap()[..], b"xx \xE4\xBD\n"].concat();
    for bytes in [&wide[..], gbk, &broken] {
        let other = root.join("other.mb");
        fs::write(&other, bytes).unwrap();
        assert_eq!(counts(&e.ok(json!({"do": "quick.file", "path": other}))), [2, 1, 1, 0, 0]);
    }
    let other = root.join("other.mb");
    fs::write(&other, b"yh \xE4\xBD\xA0\xE5\xA5\xBD\ncf caf\xE9au lait\nab cd\n").unwrap();
    assert_eq!(counts(&e.ok(json!({"do": "quick.file", "path": other}))), [2, 0, 0, 0, 0], "the broken line alone");
    for no_text in [&b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR a b\n"[..], b"ab cd\0\n", b"\xE4\xBD\xA0\xE5\xA5\xBD \xE9\0\n"] {
        fs::write(&other, no_text).unwrap();
        assert_eq!(e.error(json!({"do": "quick.file", "path": other})), "not_text");
    }
    let told = e.ok(json!({"do": "quick.file", "path": file}));
    assert_eq!(counts(&told), [2, 1, 1, 0, 0]);
    assert_eq!(e.ok(json!({"do": "quick"}))["rows"], json!([mine]), "not yet");
    let made = e.ok(json!({"do": "quick.import", "token": told["token"]}));
    assert_eq!(counts(&made), counts(&told));
    let mut contents = list(&e.ok(json!({"do": "quick"})), "content");
    contents.sort();
    assert_eq!(contents, ["12345", "67890", "长安街 一号"]);
    e.ok(json!({"do": "quick.export", "path": out}));
    let text = fs::read_to_string(&out).unwrap();
    assert!(text.lines().any(|l| l == "dz \"长安街 一号\""), "{text}");
    e.close();
}

#[test]
fn what_does_not_read_is_refused_and_takes_nothing_away() {
    let root = scratch("manage-phrases-wrong");
    let mut e = Engine::open(&root);
    let mine = json!({"key": "dz", "order": 1, "value": "长安街一号"});
    e.ok(json!({"do": "phrases.put", "new": mine}));
    for order in [json!(1.5), json!(99_999_999_999_i64), json!("1"), Json::Null] {
        let new = json!({"key": "dz", "order": order, "value": "长安街二号"});
        assert_eq!(e.error(json!({"do": "phrases.put", "old": mine, "new": new})), "phrases.value");
        assert_eq!(e.error(json!({"do": "phrases.put", "new": new})), "phrases.value");
        assert_eq!(e.error(json!({"do": "phrases.put", "old": new})), "asked");
    }
    assert_eq!(e.ok(json!({"do": "phrases"}))["rows"], json!([mine]));
    let quick = json!({"key": "dh", "content": "12345", "note": "", "folder": "", "variables": false});
    e.ok(json!({"do": "quick.put", "new": quick}));
    assert_eq!(e.error(json!({"do": "quick.put", "old": quick, "new": {"key": "dh", "content": 7}})), "asked");
    assert_eq!(e.ok(json!({"do": "quick"}))["rows"], json!([quick]));

    // longer than the page takes, from elsewhere
    let long = "长".repeat(3_000);
    fs::write(root.join("host-data/pinyin/customphrase"), format!("cc,1={long}\n")).unwrap();
    let (old, off) =
        (json!({"key": "cc", "order": 1, "value": long}), json!({"key": "cc", "order": -1, "value": long}));
    assert_eq!(e.ok(json!({"do": "phrases.put", "old": old, "new": off}))["rows"], json!([off]));
    assert_eq!(e.error(json!({"do": "phrases.put", "new": {"key": "cd", "order": 1, "value": long}})), "phrases.value");
    e.close();
}

#[test]
fn a_pack_the_user_is_asked_about_outlives_an_engine_opened_again() {
    let root = scratch("manage-pack-waits");
    let mut e = Engine::open(&root);
    let path = root.join("b.youmopack");
    fs::write(&path, pack(TEXT_MIN_VERSION + 2, b"two")).unwrap();
    let read = e.ok(json!({"do": "pack.file", "path": path}));
    let Engine { home, desk, manager } = &mut e;
    manager.again(&mut Here { home, desk, offset_ms: 0 }, None, |_, _| {}).unwrap();
    e.told();
    e.ok(json!({"do": "pack.use", "token": read["token"]}));
    assert_eq!(e.ok(json!({"do": "state"}))["pack"]["version"], json!(TEXT_MIN_VERSION + 2));
    let packs = fs::read_dir(root.join("packs")).unwrap().count();
    assert_eq!(packs, 2, "the one in use and its name");
    e.close();
}

// what the user turns while a restore or an undo waits, or after it, is theirs at every start
#[test]
fn a_restore_or_an_undo_puts_the_marks_back_once_however_often_the_engine_starts() {
    let marks = |root: &Path| root.join("host-config/conf/punctuation.conf");
    let other = scratch("manage-once-other");
    let mut e = Engine::open(&other);
    fs::create_dir_all(marks(&other).parent().unwrap()).unwrap();
    fs::write(marks(&other), "Enabled=False\n").unwrap();
    e.ok(json!({"do": "settings.set", "values": {"PageSize": 9}}));
    let theirs = other.join("theirs");
    e.ok(json!({"do": "backup.export", "path": theirs}));
    e.close();

    let is = |e: &Engine| {
        let all = e.desk.as_ref().unwrap().typist().toggles().unwrap();
        all.into_iter().find(|t| t.name == "punctuation").unwrap()
    };
    let turn = |e: &mut Engine| {
        let id = is(e).id;
        let typist = &mut e.desk.as_mut().unwrap().typist;
        typist.toggle(id).unwrap();
        e.home.keep(typist, std::time::Instant::now()).unwrap();
    };
    let root = scratch("manage-once");
    let mut e = Engine::open(&root);
    assert!(is(&e).on);
    for restores in [true, false] {
        // settings.json cannot be written while its new one is a folder
        let block = root.join("settings.json.new");
        fs::create_dir(&block).unwrap();
        let ask = if restores {
            let read = e.ok(json!({"do": "backup.file", "path": theirs}));
            json!({"do": "backup.restore", "token": read["token"]})
        } else {
            json!({"do": "backup.undo"})
        };
        assert!(!e.ok(ask)["restore"]["pending"].is_null());
        assert_eq!(is(&e).on, !restores, "put back, though the rest waits");
        turn(&mut e);
        for start in 0..4 {
            e.close();
            if start == 2 {
                fs::remove_dir(&block).unwrap();
            }
            e = Engine::open(&root);
            assert_eq!(e.ok(json!({"do": "state"}))["restore"]["pending"].is_null(), start >= 2);
            assert_eq!(is(&e).on, restores, "start {start}");
        }
        assert_eq!(e.is("PageSize") == json!(9), restores);
        // as before, for the undo, and done with
        turn(&mut e);
        e.close();
        e = Engine::open(&root);
        assert_eq!(is(&e).on, !restores);
    }
    e.close();
}

#[test]
fn a_toggle_no_file_had_yet_does_not_win_over_a_restore_after_it() {
    let marks = |root: &Path| root.join("host-config/conf/punctuation.conf");
    let other = scratch("manage-owed-other");
    let mut e = Engine::open(&other);
    fs::create_dir_all(marks(&other).parent().unwrap()).unwrap();
    fs::write(marks(&other), "Enabled=True\nEnabledInTerminal=True\n").unwrap();
    let theirs = other.join("theirs");
    e.ok(json!({"do": "backup.export", "path": theirs}));
    e.close();
    let root = scratch("manage-owed");
    let mut e = Engine::open(&root);
    // its new file's name is a folder's
    let block = marks(&root).with_extension("conf.new");
    fs::create_dir_all(&block).unwrap();
    let typist = &mut e.desk.as_mut().unwrap().typist;
    let id = typist.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap().id;
    typist.toggle(id).unwrap();
    assert!(e.home.keep(typist, std::time::Instant::now()).is_err());
    let read = e.ok(json!({"do": "backup.file", "path": theirs}));
    e.ok(json!({"do": "backup.restore", "token": read["token"]}));
    fs::remove_dir(&block).unwrap();
    e.home.keep_last(None).unwrap();
    for _ in 0..2 {
        let all = e.desk.as_ref().unwrap().typist().toggles().unwrap();
        assert!(all.into_iter().find(|t| t.name == "punctuation").unwrap().on);
        e.close();
        e = Engine::open(&root);
    }
    e.close();
}

#[test]
fn a_toggle_no_file_had_yet_does_not_win_over_a_restore_given_up() {
    let marks = |root: &Path| root.join("host-config/conf/punctuation.conf");
    let other = scratch("manage-given-up-other");
    let mut e = Engine::open(&other);
    fs::create_dir_all(marks(&other).parent().unwrap()).unwrap();
    fs::write(marks(&other), "Enabled=True\nEnabledInTerminal=True\n").unwrap();
    let theirs = other.join("theirs");
    e.ok(json!({"do": "backup.export", "path": theirs}));
    e.close();
    let root = scratch("manage-given-up-owed");
    let mut e = Engine::open(&root);
    // settings.json cannot be written while its new one is a folder
    fs::create_dir(root.join("settings.json.new")).unwrap();
    let read = e.ok(json!({"do": "backup.file", "path": theirs}));
    e.ok(json!({"do": "backup.restore", "token": read["token"]}));
    e = e.till_it_can_be_given_up(&root);
    let block = marks(&root).with_extension("conf.new");
    fs::create_dir(&block).unwrap();
    let typist = &mut e.desk.as_mut().unwrap().typist;
    let id = typist.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap().id;
    typist.toggle(id).unwrap();
    assert!(e.home.keep(typist, std::time::Instant::now()).is_err());
    fs::remove_dir(root.join("settings.json.new")).unwrap();
    e.ok(json!({"do": "backup.abandon"}));
    fs::remove_dir(&block).unwrap();
    e.home.keep_last(None).unwrap();
    let all = e.desk.as_ref().unwrap().typist().toggles().unwrap();
    assert!(all.into_iter().find(|t| t.name == "punctuation").unwrap().on);
    assert!(!marks(&root).exists(), "as before the restore");
    e.close();
}

#[test]
fn an_undo_that_waits_for_the_learning_is_done_as_the_engine_opens_again() {
    let root = scratch("manage-undo-waits");
    let theirs = phones(&root, learning("manage-undo-waits-words"));
    let mut e = Engine::open(&root);
    let token = e.ok(json!({"do": "backup.file", "path": theirs}))["token"].clone();
    e.ok(json!({"do": "backup.restore", "token": token}));
    assert_eq!(e.texts("added"), ["幽默"]);
    let Engine { home, desk, manager } = &mut e;
    let at = &mut Here { home, desk, offset_ms: 0 };
    // another engine gets the learning as this one opens
    let mut held = None;
    let undone = manager.turned(at, |m, home| {
        let launch = m.launch.clone();
        let p = m.committed(home, &[], |roots, local| youmo_backup::undo(roots, &random(), &launch, local));
        held = lock_user_dir(&home.learning(), LEARNING_WAIT).unwrap();
        p
    });
    let undone = undone.unwrap_or_else(|f| panic!("{}", f.json()));
    assert!(!undone["restore"]["pending"].is_null(), "{undone}");
    drop(held);
    manager.again(at, None, |_, _| {}).unwrap();
    e.told();
    assert!(e.ok(json!({"do": "state"}))["restore"]["pending"].is_null());
    assert_eq!(e.texts("added"), Vec::<String>::new());
    e.close();
}

#[test]
fn a_settings_file_held_by_another_program_is_not_broken() {
    let root = scratch("manage-held");
    let mut e = Engine::open(&root);
    let said = |e: &mut Engine| {
        let s = e.ok(json!({"do": "settings"}));
        (s["read"].clone(), s["broken"].clone())
    };
    let _ = fs::remove_file(root.join("settings.json"));
    fs::create_dir(root.join("settings.json")).unwrap();
    assert_eq!(said(&mut e), (json!(false), json!(false)));
    fs::remove_dir(root.join("settings.json")).unwrap();
    fs::write(root.join("settings.json"), "{").unwrap();
    assert_eq!(said(&mut e), (json!(false), json!(true)));
    e.close();
}

#[test]
fn a_backup_says_which_settings_it_lacks() {
    let root = scratch("manage-lacks");
    fs::write(root.join("settings.json"), r#"{"PageSize": 99, "Prediction": false}"#).unwrap();
    let mut e = Engine::open(&root);
    let ours = root.join("ours.zip");
    let made = e.ok(json!({"do": "backup.export", "path": ours}));
    assert_eq!(made["lacks"], json!([{"kind": "settings", "why": "value", "what": "PageSize"}]));
    let values = values(&ours);
    assert_eq!((&values["PageSize"], &values["Prediction"]), (&json!(7), &json!(false)));
    e.close();
}

#[test]
fn a_phones_luan17_shows_as_what_is_typed_with_and_stays_in_the_file() {
    let root = scratch("manage-luan17");
    fs::write(root.join("settings.json"), r#"{"ShuangpinProfile": "Luan17"}"#).unwrap();
    let mut e = Engine::open(&root);
    assert_eq!(e.is("ShuangpinProfile"), json!("Xiaohe"));
    assert_eq!(e.error(json!({"do": "settings.set", "values": {"ShuangpinProfile": "Luan17"}})), "settings.value");
    assert_eq!(e.is("Prediction"), json!(false), "a desk's own default");
    e.ok(json!({"do": "settings.set", "values": {"PageSize": 9}}));
    let file = fs::read_to_string(root.join("settings.json")).unwrap();
    assert!(file.contains("Luan17") && file.contains("PageSize"), "{file}");
    let ours = root.join("ours.zip");
    e.ok(json!({"do": "backup.export", "path": ours}));
    assert_eq!(values(&ours)["ShuangpinProfile"], json!("Luan17"), "back to a phone as it was");
    e.close();
}

#[test]
fn englishs_words_a_restore_turned_on_before_they_were_off_here_are_off_once() {
    let root = scratch("manage-hints");
    let path = root.join("settings.json");
    let away = r#""input_methods_away": {"all": ["engine-t9"], "took": ["engine-pinyin"]}"#;
    let hints = |stored: &str| {
        fs::write(&path, stored).unwrap();
        let mut e = Engine::open(&root);
        let is = e.is("EnglishSuggest");
        e.close();
        is
    };
    assert_eq!(hints(r#"{"EnglishSuggest": true}"#), json!(true), "the user's own");
    assert_eq!(hints(&format!("{{\"EnglishSuggest\": true, {away}}}")), json!(false), "the phone's default");
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "settings.set", "values": {"EnglishSuggest": true}}));
    e.close();
    let mut e = Engine::open(&root);
    assert_eq!(e.is("EnglishSuggest"), json!(true), "turned on since");
    e.ok(json!({"do": "settings.set", "values": {"EnglishSuggest": null}}));
    let theirs = phones(&root, learning("manage-hints-words"));
    let token = e.ok(json!({"do": "backup.file", "path": theirs}))["token"].clone();
    e.ok(json!({"do": "backup.restore", "token": token}));
    assert_eq!(e.is("EnglishSuggest"), json!(false), "a phone's default stays there");
    e.ok(json!({"do": "settings.set", "values": {"EnglishSuggest": true}}));
    e.close();
    let mut e = Engine::open(&root);
    assert_eq!(e.is("EnglishSuggest"), json!(true), "turned on after a restore here");
    e.close();
}

// what 0.8.0-test.3 left where a phone's backup was restored on it
const TEST_3S: &str = r#"{"EnglishSuggest": true, "PageSize": 9, "later": [1],
    "input_methods_away": {"all": ["engine-t9"], "took": ["engine-pinyin"], "later": 7}}"#;

fn restore(e: &mut Engine, from: &Path) -> Json {
    let token = e.ok(json!({"do": "backup.file", "path": from}))["token"].clone();
    e.ok(json!({"do": "backup.restore", "token": token}))
}

// turned on by the user in `e`, they are on in the next engine too
fn hints_stay_on(mut e: Engine, root: &Path) {
    assert_eq!(e.is("EnglishSuggest"), json!(false));
    e.ok(json!({"do": "settings.set", "values": {"EnglishSuggest": true}}));
    e.close();
    let mut e = Engine::open(root);
    assert_eq!(e.is("EnglishSuggest"), json!(true));
    e.close();
}

#[test]
fn taking_back_englishs_words_leaves_all_else_and_the_users_off() {
    let root = scratch("manage-hints-else");
    let path = root.join("settings.json");
    fs::write(&path, TEST_3S).unwrap();
    Engine::new(&root).close();
    let now = json!({"PageSize": 9, "later": [1], "input_methods_away":
        {"all": ["engine-t9"], "took": ["engine-pinyin"], "later": 7, "hints_off": true}});
    assert_eq!(file(&root), now);
    fs::write(&path, TEST_3S.replace("true", "false")).unwrap();
    Engine::new(&root).close();
    let mut off = now.clone();
    off["EnglishSuggest"] = json!(false);
    assert_eq!(file(&root), off, "turned off here, or on the phone");
    // on, once it was looked at
    let mut on = now;
    on["EnglishSuggest"] = json!(true);
    fs::write(&path, on.to_string()).unwrap();
    Engine::new(&root).close();
    assert_eq!(file(&root), on);
}

#[test]
fn englishs_words_not_taken_back_at_the_start_are_with_the_next_setting() {
    let root = scratch("manage-hints-late");
    let (path, new) = (root.join("settings.json"), root.join("settings.json.new"));
    // a first write that fails, and a file that does not read at the start
    for broken in [false, true] {
        fs::write(&path, if broken { "{" } else { TEST_3S }).unwrap();
        fs::create_dir(&new).unwrap();
        let mut e = Engine::open(&root);
        fs::remove_dir(&new).unwrap();
        fs::write(&path, TEST_3S).unwrap();
        e.ok(json!({"do": "settings.set", "values": {"PageSize": 5}}));
        assert_eq!((e.is("EnglishSuggest"), e.is("PageSize")), (json!(false), json!(5)), "{broken}");
        fs::write(&path, TEST_3S).unwrap();
        e.ok(json!({"do": "settings.set", "values": {"EnglishSuggest": true}}));
        e.close();
        let mut e = Engine::open(&root);
        assert_eq!(e.is("EnglishSuggest"), json!(true), "{broken}: the user's own");
        e.close();
    }
}

#[test]
fn a_restore_over_what_test_3_left_and_its_undo_leave_englishs_words_off() {
    let root = scratch("manage-hints-undo");
    let words = learning("manage-hints-undo-words");
    let theirs = phones(&root, words.clone());
    let mut e = Engine::open(&root);
    fs::write(root.join("settings.json"), TEST_3S).unwrap();
    restore(&mut e, &theirs);
    assert_eq!(e.is("EnglishSuggest"), json!(false), "restored");
    e.ok(json!({"do": "backup.undo"}));
    assert_eq!(file(&root)["input_methods_away"]["later"], json!(7), "as before it");
    hints_stay_on(e, &root);

    // the user's own, on: one restore leaves them, an undo gives them back
    let mut e = Engine::open(&root);
    restore(&mut e, &theirs);
    assert_eq!(e.is("EnglishSuggest"), json!(true));
    let off = r#"{"v":1,"values":{"EnglishSuggest":false}}"#;
    let off = backup_by(&root, ("android", 1), off, words, &PHONES);
    restore(&mut e, &off);
    assert_eq!(e.is("EnglishSuggest"), json!(false));
    e.ok(json!({"do": "backup.undo"}));
    assert_eq!(e.is("EnglishSuggest"), json!(true));
    e.close();
}

#[test]
fn englishs_words_not_taken_back_at_the_start_go_into_no_backup_and_no_undo() {
    let root = scratch("manage-hints-unwritten");
    let (path, new) = (root.join("settings.json"), root.join("settings.json.new"));
    let words = learning("manage-hints-unwritten-words");
    let unwritten = || {
        fs::write(&path, TEST_3S).unwrap();
        fs::create_dir(&new).unwrap();
        let e = Engine::open(&root);
        fs::remove_dir(&new).unwrap();
        assert_eq!(file(&root)["EnglishSuggest"], json!(true));
        e
    };
    let mut e = unwritten();
    let ours = root.join("ours.zip");
    e.ok(json!({"do": "backup.export", "path": ours}));
    assert_eq!(values(&ours).get("EnglishSuggest"), None, "a phone's stays as it is");
    e.close();
    let mut e = Engine::open(&root);
    assert_eq!(e.is("EnglishSuggest"), json!(false));
    for from in [ours, phones(&root, words.clone())] {
        restore(&mut e, &from);
        assert_eq!(e.is("EnglishSuggest"), json!(false), "{from:?}");
    }
    e.close();

    // a restore that leaves the input methods alone, and its undo
    let mut e = unwritten();
    let theirs = backup_with(&root, ("android", 1), r#"{"v":1,"values":{"PageSize":5}}"#, words, "{");
    restore(&mut e, &theirs);
    assert_eq!((e.is("PageSize"), e.is("EnglishSuggest")), (json!(5), json!(false)));
    e.ok(json!({"do": "backup.undo"}));
    assert_eq!(e.is("PageSize"), json!(9));
    hints_stay_on(e, &root);
}

#[test]
fn a_restore_another_build_began_turns_englishs_words_on_only_where_this_one_would() {
    let root = scratch("manage-hints-begun");
    let on = r#"{"v":1,"values":{"EnglishSuggest":true,"PageSize":9}}"#;
    let none = r#"{"v":1,"values":{"PageSize":9}}"#;
    let words = learning("manage-hints-begun-words");
    let new = root.join("settings.json.new");
    // the last: on by the user, and the restore says nothing of them
    for (older, settings, before, after) in
        [(false, on, json!(null), true), (true, on, json!(null), false), (true, none, json!(true), true)]
    {
        let theirs = backup_by(&root, ("windows", 2), settings, words.clone(), &["engine-pinyin"]);
        let mut e = Engine::open(&root);
        e.ok(json!({"do": "settings.set", "values": {"EnglishSuggest": before, "PageSize": null}}));
        fs::create_dir(&new).unwrap();
        let said = restore(&mut e, &theirs);
        assert!(!said["restore"]["pending"].is_null(), "{said}");
        e.close();
        fs::remove_dir(&new).unwrap();
        if older {
            // it told nothing of itself
            let begun = fs::read_dir(root.join(youmo_backup::RESTORE_DIR)).unwrap();
            let texts = begun.map(|d| d.unwrap().path().join("platform.json")).find(|p| p.exists()).unwrap();
            let mut json: Json = serde_json::from_slice(&fs::read(&texts).unwrap()).unwrap();
            let mut methods: Json = serde_json::from_str(json["input-methods"].as_str().unwrap()).unwrap();
            assert_eq!(methods.as_object_mut().unwrap().remove("hints_off"), Some(json!(true)));
            json["input-methods"] = json!(methods.to_string());
            fs::write(&texts, json.to_string()).unwrap();
        }
        let mut e = Engine::open(&root);
        assert_eq!((e.is("PageSize"), e.is("EnglishSuggest")), (json!(9), json!(after)));
        if after {
            e.close();
        } else {
            hints_stay_on(e, &root);
        }
    }
}

#[test]
fn a_backup_of_a_computer_says_its_englishs_words_are_the_users() {
    let root = scratch("manage-hints-own");
    let words = learning("manage-hints-own-words");
    let on = r#"{"v":1,"values":{"EnglishSuggest":true,"Prediction":true,"PageSize":9}}"#;
    let mut e = Engine::open(&root);
    let ours = root.join("ours.zip");
    e.ok(json!({"do": "backup.export", "path": ours}));
    assert!(part(&ours, "input-methods.json").get("hints_off").is_none(), "nothing restored here yet");
    // test.3 wrote every default
    let theirs = backup_by(&root, ("windows", 1), on, words, &["engine-pinyin"]);
    restore(&mut e, &theirs);
    assert_eq!((e.is("Prediction"), e.is("PageSize")), (json!(true), json!(9)));
    hints_stay_on(e, &root);
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "backup.export", "path": ours}));
    assert!(part(&ours, "input-methods.json").get("hints_off").is_none());
    e.ok(json!({"do": "settings.set", "values": {"EnglishSuggest": null}}));
    restore(&mut e, &ours);
    assert_eq!(e.is("EnglishSuggest"), json!(true), "chosen here");
    e.close();
}

#[test]
fn a_theme_is_asked_about_put_in_shown_and_removed() {
    let root = scratch("manage-theme");
    let mut e = Engine::open(&root);
    let xml = youmo_scene::built_in::theme("amoled-black").unwrap();
    let xml = xml.replacen("name=\"amoled-black\"", "name=\"夜\"", 1).replace("#000000", "#102030");
    let path = root.join("夜.theme");
    fs::write(&path, youmo_pack::testing::stored_zip(&[("theme.xml", xml.as_bytes())])).unwrap();
    let read = e.ok(json!({"do": "theme.file", "path": path}));
    assert_eq!((&read["name"], &read["replaces"]), (&json!("夜"), &json!(false)));
    let value = e.ok(json!({"do": "theme.import", "token": read["token"]}))["value"].clone();
    let all = e.ok(json!({"do": "themes"}));
    let all = all["themes"].as_array().unwrap();
    let ours = all.iter().find(|t| t["value"] == value).unwrap();
    assert_eq!(ours["look"]["paper"], json!("#102030ff"));
    assert!(all.iter().any(|t| t["value"] == "pixel#light") && all.iter().any(|t| t["value"] == "cream"));
    e.ok(json!({"do": "settings.set", "values": {"dark_mode_theme": value}}));
    e.ok(json!({"do": "theme.remove", "value": value}));
    assert_eq!(file(&root).get("dark_mode_theme"), None);
    fs::write(&path, b"a photo").unwrap();
    assert_eq!(e.error(json!({"do": "theme.file", "path": path})), "theme.refused");
    e.close();
}

// a phone's in use, and all it has: two of them no computer's
const PHONES: [&str; 4] = ["engine-stroke", "engine-shuangpin", "engine-t9", "keyboard-us"];
const PHONE_HAS: [&str; 6] =
    ["engine-pinyin", "engine-t9", "engine-shuangpin", "engine-stroke", "engine-wubi", "keyboard-us"];

// as a phone's app writes one: settings a computer has and has not, words, phrases
fn phones(root: &Path, learning: Vec<u8>) -> PathBuf {
    phones_with(root, learning, &PHONES)
}

fn phones_with(root: &Path, learning: Vec<u8>, methods: &[&str]) -> PathBuf {
    let settings = r#"{"v":1,"values":{"PageSize":9,"Prediction":false,"EnglishSuggest":true,"keyboard_height_percent":40,
        "ShuangpinKeysShown":false,"dark_mode_theme":"suya#dark","auto_pairs":false}}"#;
    backup_by(root, ("android", 1), settings, learning, methods)
}

fn backup_by(root: &Path, by: (&str, u64), settings: &str, learning: Vec<u8>, methods: &[&str]) -> PathBuf {
    let methods = json!({"v": 1, "enabled": methods, "offered": PHONE_HAS}).to_string();
    backup_with(root, by, settings, learning, &methods)
}

fn backup_with(root: &Path, by: (&str, u64), settings: &str, learning: Vec<u8>, methods: &str) -> PathBuf {
    let files: [(&str, &str, Vec<u8>); 5] = [
        ("settings", "settings.json", settings.into()),
        ("input-methods", "input-methods.json", methods.into()),
        ("learning", "words/learning.fxlb", learning),
        ("customphrase", "data/pinyin/customphrase", "dz,1=长安街一号\n".into()),
        ("quick-phrase", "data/data/quickphrase.d/mine.mb", "dh 12345\n".into()),
    ];
    let items = files.iter().map(|(kind, path, _)| Item {
        kind: kind.to_string(),
        path: path.to_string(),
        v: 1,
        ..Item::default()
    });
    let app = AppInfo { platform: by.0.into(), version: "0.7.3".into(), build: by.1, package: None };
    let m = Manifest { format: FORMAT, app, created: 7, owns: vec![], items: items.collect() };
    let entries = files.into_iter().enumerate();
    let entries = entries.map(|(item, (_, name, b))| Entry { name: name.into(), item, source: Source::Bytes(b) });
    let path = root.join("phone.zip");
    fs::write(&path, youmo_backup::write(Vec::new(), m, entries.collect()).unwrap().0).unwrap();
    path
}

fn learning(name: &str) -> Vec<u8> {
    let root = scratch(name);
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "words.put", "text": "幽默", "pinyin": "you mo"}));
    e.ok(json!({"do": "words.put", "text": "你好", "pinyin": "ni hao", "block": true}));
    let out = root.join("words");
    e.ok(json!({"do": "words.export", "path": out}));
    e.close();
    fs::read(out).unwrap()
}

fn values(backup: &Path) -> Json {
    part(backup, "settings.json")["values"].clone()
}

fn part(backup: &Path, name: &str) -> Json {
    let mut read = Json::Null;
    let mut zip = youmo_zip::ZipStream::new(fs::File::open(backup).unwrap());
    while let Some(entry) = zip.next_entry().unwrap() {
        if entry.name == name {
            let mut text = Vec::new();
            let mut part = [0; 4096];
            loop {
                match zip.read(&mut part).unwrap() {
                    0 => break,
                    n => text.extend(&part[..n]),
                }
            }
            read = serde_json::from_slice(&text).unwrap();
        }
    }
    read
}

#[test]
fn a_phones_input_methods_go_back_in_their_places_and_a_change_made_here_with_them() {
    let root = scratch("manage-methods");
    let mut theirs = phones(&root, learning("manage-methods-words"));
    let mut e = Engine::open(&root);
    let here = e.ok(json!({"do": "settings"}))["methods"]["all"].clone();
    let here: Vec<&str> = here.as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap()).collect();
    assert!(here.contains(&"engine-pinyin") && PHONES.iter().filter(|m| !here.contains(m)).count() == 2, "{here:?}");
    let restored = |e: &mut Engine, from: &Path| {
        let token = e.ok(json!({"do": "backup.file", "path": from}))["token"].clone();
        e.ok(json!({"do": "backup.restore", "token": token}));
    };
    let ours = root.join("ours.zip");
    let sent = |e: &mut Engine| {
        e.ok(json!({"do": "backup.export", "path": ours}));
        part(&ours, "input-methods.json")
    };
    restored(&mut e, &theirs);
    assert_eq!(e.desk.as_ref().unwrap().settings().methods, ["engine-shuangpin", "keyboard-us"]);
    let back = sent(&mut e);
    assert_eq!(back["enabled"], json!(PHONES));
    // another computer between
    theirs = root.join("again.zip");
    fs::copy(root.join("ours.zip"), &theirs).unwrap();
    restored(&mut e, &theirs);
    assert_eq!(sent(&mut e)["enabled"], json!(PHONES));
    for (phone, here, after, says, goes) in [
        (
            vec!["engine-t9", "keyboard-us"],
            vec!["engine-pinyin", "keyboard-us"],
            vec!["engine-pinyin", "keyboard-us"],
            "pinyin",
            vec!["engine-t9", "keyboard-us"],
        ),
        (
            vec!["engine-stroke"],
            vec!["engine-wubi", "keyboard-us"],
            vec!["engine-wubi", "keyboard-us"],
            "own",
            vec!["engine-stroke", "engine-wubi", "keyboard-us"],
        ),
    ] {
        e.ok(json!({"do": "settings.set", "values": {}, "methods": here}));
        let theirs = phones_with(&root, learning("manage-nine-words"), &phone);
        let read = e.ok(json!({"do": "backup.file", "path": theirs}));
        assert_eq!(read["stand_in"], json!(says));
        e.ok(json!({"do": "backup.restore", "token": read["token"]}));
        assert_eq!(e.desk.as_ref().unwrap().settings().methods, after);
        e.ok(json!({"do": "backup.export", "path": ours}));
        assert_eq!(part(&ours, "input-methods.json")["enabled"], json!(goes));
    }
    e.close();
}

#[test]
fn a_phones_backup_comes_in_whole_is_undone_whole_and_goes_back_the_same() {
    let root = scratch("manage-restore");
    let theirs = phones(&root, learning("manage-restore-words"));
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "settings.set", "values": {"PageSize": 5, "Fuzzy/L_N": true}}));
    e.ok(json!({"do": "words.put", "text": "默认", "pinyin": "mo ren"}));
    e.ok(json!({"do": "phrases.put", "new": {"key": "mine", "order": 1, "value": "我的"}}));
    let before = (file(&root), fs::read(root.join("host-data/pinyin/customphrase")).unwrap());

    let preview = e.ok(json!({"do": "backup.file", "path": theirs}));
    assert_eq!((&preview["platform"], &preview["version"]), (&json!("android"), &json!("0.7.3")));
    assert_eq!((file(&root), e.texts("added")), (before.0.clone(), vec!["默认".to_owned()]), "nothing done yet");
    let said = e.ok(json!({"do": "backup.restore", "token": preview["token"]}));
    assert!(said["restore"]["pending"].is_null() && said["restore"]["undo"]["learning"] == json!(true), "{said}");
    let now = file(&root);
    assert_eq!((&now["PageSize"], &now["Fuzzy/L_N"]), (&json!(9), &json!(true)));
    assert_eq!(
        (&now["keyboard_height_percent"], &now["auto_pairs"]),
        (&json!(40), &json!(false)),
        "kept for the phone"
    );
    let desk = e.desk.as_ref().unwrap();
    assert!(desk.settings().options.contains(&("Prediction".into(), "False".into())), "typed by at once");
    assert_eq!(desk.settings().methods, ["engine-shuangpin", "keyboard-us"]);
    let mut words = e.texts("added");
    words.sort();
    assert_eq!((words, e.texts("blocked")), (vec!["幽默".to_owned(), "默认".into()], vec!["你好".to_owned()]));
    assert_eq!(e.ok(json!({"do": "phrases"}))["rows"][0]["value"], json!("长安街一号"));

    // back to a phone: nothing of its own is missing
    let ours = root.join("ours.zip");
    let made = e.ok(json!({"do": "backup.export", "path": ours}));
    assert_eq!((&made["words"], &made["lacks"]), (&json!(true), &json!([])));
    let (theirs, ours) = (values(&theirs), values(&ours));
    for (key, value) in theirs.as_object().unwrap() {
        // its default there, off here untouched: left to the phone
        let value = if key == "EnglishSuggest" { &Json::Null } else { value };
        assert_eq!(&ours[key], value, "{key}");
    }

    let undone = e.ok(json!({"do": "backup.undo"}));
    assert!(undone["restore"]["undo"].is_null(), "{undone}");
    assert_eq!((file(&root), fs::read(root.join("host-data/pinyin/customphrase")).unwrap()), before);
    assert_eq!((e.texts("added"), e.texts("blocked")), (vec!["默认".to_owned()], Vec::<String>::new()));
    assert_eq!(e.desk.as_ref().unwrap().settings().methods, Settings::default().methods);
    assert_eq!(e.error(json!({"do": "backup.undo"})), "backup.nothing");
    e.close();
}

#[test]
fn a_backup_that_is_not_whole_or_not_one_changes_nothing() {
    let root = scratch("manage-bad");
    let theirs = phones(&root, learning("manage-bad-words"));
    let mut e = Engine::open(&root);
    let whole = fs::read(&theirs).unwrap();
    let before = file(&root);
    let mut changed = whole.clone();
    let at = changed.len() / 2;
    changed[at] ^= 1;
    for (bytes, why) in [
        (changed, "backup.damaged"),
        (whole[..whole.len() / 2].to_vec(), "backup.damaged"),
        (b"a photo".to_vec(), "backup.not_a_backup"),
    ] {
        fs::write(&theirs, bytes).unwrap();
        assert_eq!(e.error(json!({"do": "backup.file", "path": theirs})), why);
        assert_eq!(file(&root), before);
    }
    let ours = root.join("ours.zip");
    fs::write(&ours, b"an older one").unwrap();
    let beside = root.join("ours.zip.new");
    fs::write(&beside, b"the user's").unwrap();
    e.ok(json!({"do": "backup.export", "path": ours}));
    assert_ne!(fs::read(&ours).unwrap(), b"an older one");
    assert_eq!(fs::read(&beside).unwrap(), b"the user's");
    assert!(!root.join("ours.zip.new1").exists());
    // one that cannot be put there leaves nothing beside it
    let taken = root.join("taken.zip");
    fs::create_dir_all(taken.join("x")).unwrap();
    e.ask(json!({"do": "backup.export", "path": taken}));
    assert!(taken.join("x").exists() && !root.join("taken.zip.new").exists());
    e.close();
}

#[test]
fn a_second_engine_changes_no_words_and_restores_nothing() {
    let root = scratch("manage-second");
    let theirs = phones(&root, learning("manage-second-words"));
    let mut first = Engine::open(&root);
    first.ok(json!({"do": "words.put", "text": "默认", "pinyin": "mo ren"}));
    let mut second = Engine::new(&root);
    assert_eq!(second.ok(json!({"do": "state"}))["keeps"], json!(false));
    for ask in [
        json!({"do": "words", "list": "added"}),
        json!({"do": "words.put", "text": "幽默", "pinyin": "you mo"}),
        json!({"do": "words.clear", "all": true}),
    ] {
        assert_eq!(second.error(ask), "words.elsewhere");
    }
    let preview = second.ok(json!({"do": "backup.file", "path": theirs}));
    assert_eq!(second.error(json!({"do": "backup.restore", "token": preview["token"]})), "words.elsewhere");
    let lacks = second.ok(json!({"do": "backup.export", "path": root.join("second.zip")}));
    assert_eq!(lacks["words"], json!(false), "and says so");
    second.close();
    assert_eq!(first.texts("added"), ["默认"]);
    first.close();
    let mut again = Engine::new(&root);
    assert_eq!(again.texts("added"), ["默认"]);
    again.close();
}

#[test]
fn learning_that_does_not_read_in_full_is_said_for_as_long_as_the_engine_runs() {
    let root = scratch("manage-aside");
    let mut e = Engine::open(&root);
    make_a_word_in(&mut e, &mut Vec::new());
    e.close();
    let mut e = Engine::open(&root);
    assert_eq!(e.ok(json!({"do": "state"}))["kept_aside"], json!(false));
    e.close();
    let log = root.join("engine").join("learn.log");
    let mut bytes = fs::read(&log).unwrap();
    // past the header, garbled: no torn append, damage
    let at = bytes.len() - 3;
    bytes[at] ^= 0xFF;
    bytes.push(0x5A);
    fs::write(&log, bytes).unwrap();
    let mut e = Engine::open(&root);
    for _ in 0..2 {
        assert_eq!(e.ok(json!({"do": "state"}))["kept_aside"], json!(true));
    }
    e.close();
}

const CHILD: &str = "YOUMO_RESTORE_KILLED_AT";

// Run by the test below in a process of its own; on its own there is nothing to do.
#[test]
fn restores_and_undoes_until_it_is_killed() {
    let Some(root) = std::env::var_os(CHILD) else { return };
    let root = Path::new(&root);
    let mut e = Engine::new(root);
    for round in 0..1_000 {
        let preview = e.ok(json!({"do": "backup.file", "path": root.join("phone.zip")}));
        println!("round {round}");
        e.ok(json!({"do": "backup.restore", "token": preview["token"]}));
        println!("restored {round}");
        e.ok(json!({"do": "backup.undo"}));
    }
}

#[test]
fn killed_at_any_moment_of_a_restore_it_is_all_there_or_all_as_before() {
    let root = scratch("manage-killed");
    let theirs = phones(&root, learning("manage-killed-words"));
    let mut e = Engine::open(&root);
    // the phone's backup turns next words off, which a desk has off by default
    e.ok(json!({"do": "settings.set", "values": {"PageSize": 5, "Prediction": true}}));
    e.ok(json!({"do": "words.put", "text": "默认", "pinyin": "mo ren"}));
    let mut typist = Vec::new();
    make_a_word_in(&mut e, &mut typist);
    e.close();
    let (mut seen, mut undone) = ([0; 2], false);
    // what a restore and its undo take on this machine, as busy as it is
    let mut round = Duration::ZERO;
    for kill in 0..24 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "manage::tests::restores_and_undoes_until_it_is_killed", "--nocapture"])
            .env(CHILD, &root)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut says = |what| lines.by_ref().map_while(Result::ok).any(|l| l.contains(what));
        let mut told = says("round 0");
        let begun = Instant::now();
        match kill {
            0 => {
                told &= says("round 1");
                round = begun.elapsed();
            }
            23 => told &= says("restored 0"),
            _ => std::thread::sleep(round * kill / 24),
        }
        child.kill().unwrap();
        assert!(told, "{kill}: {:?}", child.wait());
        child.wait().unwrap();
        let mut e = Engine::new(&root);
        let state = e.ok(json!({"do": "state"}));
        assert!(state["restore"]["pending"].is_null() && state["settings_read"] == json!(true), "{kill}: {state}");
        let restored = e.is("PageSize") == json!(9);
        seen[usize::from(restored)] += 1;
        assert_eq!(e.is("PageSize"), if restored { json!(9) } else { json!(5) }, "{kill}");
        assert_eq!(e.is("Prediction"), json!(!restored), "{kill}");
        let added = e.texts("added");
        assert!(added.contains(&"默认".to_owned()), "{kill}: {added:?}");
        assert_eq!(added.contains(&"幽默".to_owned()), restored, "{kill}: {added:?}");
        assert_eq!(root.join("host-data/pinyin/customphrase").exists(), restored, "{kill}");
        let learned = e.texts("learned");
        assert!(typist.iter().all(|w| learned.contains(w)), "{kill}: {typist:?} then {learned:?}");
        if restored {
            // killed between the copy of the learning and the note of what it is for, the undo leaves the words, and says so
            let told = state["restore"]["undo"]["learning"] == json!(true);
            e.ok(json!({"do": "backup.undo"}));
            let rows = e.ok(json!({"do": "words", "list": "added", "find": "youmo"}))["rows"].clone();
            let left = rows.as_array().is_some_and(|r| !r.is_empty());
            assert!(!(told && left), "{kill}: {rows}");
            undone |= told;
            for list in if left { &["added", "blocked"][..] } else { &[] } {
                let rows = e.ok(json!({"do": "words", "list": list}))["rows"].clone();
                let theirs = |r: &&Json| ["幽默", "你好"].contains(&r["text"].as_str().unwrap());
                let rows: Vec<&Json> = rows.as_array().unwrap().iter().filter(theirs).collect();
                e.ok(json!({"do": "words.remove", "list": list, "rows": rows}));
            }
        }
        e.close();
    }
    assert!(seen[0] > 0 && seen[1] > 0 && undone && theirs.exists(), "{seen:?}, {undone}");
}

fn make_a_word_in(e: &mut Engine, words: &mut Vec<String>) {
    let mut typist = {
        e.desk.take().unwrap().close();
        let (pack, home) = (e.home.pack().unwrap(), &mut e.home);
        home.open(&pack, 0, LEARNING_WAIT).unwrap()
    };
    make_a_word(&mut typist, 0);
    words.extend(typist.user_words(WordKind::Learned).unwrap().into_iter().map(|w| w.text));
    typist.close(5_000).unwrap();
    e.desk = None;
}

fn typed(e: &mut Engine, keys: &str) -> Vec<String> {
    let t = &mut e.desk.as_mut().unwrap().typist;
    keys.chars().for_each(|c| drop(t.hardware_key(c as i32, 0, false, false).unwrap()));
    let all = t.candidates(0, 60).unwrap();
    t.reset().unwrap();
    all
}

fn list(said: &Json, field: &str) -> Vec<String> {
    said["rows"].as_array().unwrap().iter().map(|r| r[field].as_str().unwrap().to_owned()).collect()
}

#[test]
fn a_common_word_gives_what_is_set_for_it_first_as_soon_as_it_is_put() {
    let root = scratch("manage-common");
    let mut e = Engine::open(&root);
    assert_eq!(e.ok(json!({"do": "common"}))["rows"], json!([]));
    assert_eq!(e.ok(json!({"do": "common.pinyin", "text": "亭乩"}))["pinyin"], json!("wo men"));
    assert_eq!(e.ok(json!({"do": "common.pinyin", "text": "abc"}))["pinyin"], Json::Null);
    let word = |text: &str, pinyin: &str, all: &str| json!({"text": text, "pinyin": pinyin, "replacements": all});
    let put = |old: Json, new: Json| json!({"do": "common.put", "old": old, "new": new});
    let said = e.ok(put(Json::Null, word(" 你泥 ", "ni ni", "米\n\n糸\n")));
    assert_eq!(said["rows"][0]["replacements"], json!(["米", "糸"]));
    assert_eq!((&said["rows"][0]["keys"][0], &said["rows"][0]["full_only"]), (&json!("nini"), &json!(true)));
    assert_eq!(typed(&mut e, "nini")[..2], ["米", "糸"]);

    let long = "长".repeat(33);
    for (new, what) in [
        (word(" ", "", "米"), "no_text"),
        (word("我们", "wo", "米"), "no_pinyin"),
        (word("我们", "wo men", " \n"), "no_replacement"),
        (word("我们", "wo men", "a b"), "blank_in_replacement"),
        (word("我们", "wo men", &long), "too_long"),
    ] {
        let said = e.ask(put(Json::Null, new));
        assert_eq!((&said["error"], &said["what"]), (&json!("common.wrong"), &json!(what)));
    }
    assert_eq!(e.error(put(Json::Null, word("你泥", "ni ni", "尼"))), "common.listed");
    assert_eq!(e.error(put(json!("没有"), Json::Null)), "gone");

    // of two read alike the first in the list gives first
    e.ok(put(Json::Null, word("呢泥", "ni ni", "尼")));
    assert_eq!(typed(&mut e, "nini")[..3], ["米", "糸", "尼"]);
    let up = |up: bool| json!({"do": "common.move", "text": "呢泥", "up": up});
    assert_eq!(list(&e.ok(up(true)), "text"), ["呢泥", "你泥"]);
    assert_eq!(e.error(up(true)), "gone");
    assert_eq!(typed(&mut e, "nini")[0], "尼");
    let said = e.ok(put(json!("呢泥"), word("呢泥", "ni ni", "拟")));
    assert_eq!(list(&said, "text"), ["呢泥", "你泥"], "in its place");
    assert_eq!(list(&e.ok(put(json!("呢泥"), Json::Null)), "text"), ["你泥"]);

    // a line written elsewhere stays through a change, and goes out with the rest
    let file = root.join("host-data/pinyin/commonwords.txt");
    let text = fs::read_to_string(&file).unwrap() + "x 尼\n";
    fs::write(&file, text).unwrap();
    e.ok(put(Json::Null, word("亭乩", "wo men", "窝")));
    let out = root.join("out.txt");
    e.ok(json!({"do": "common.export", "path": out}));
    assert!(fs::read_to_string(&out).unwrap().contains("x 尼"));

    e.ok(json!({"do": "common.clear"}));
    assert!(!typed(&mut e, "nini").contains(&"糸".to_owned()));
    // a later version's file is not shown nor written over
    fs::write(&file, "# youmo-common-words 2\n你泥[ni'ni]\t米\n").unwrap();
    assert_eq!(e.error(json!({"do": "common"})), "common.newer");
    assert_eq!(e.error(json!({"do": "common.clear"})), "common.newer");
    assert_eq!(e.error(put(Json::Null, word("亭乩", "wo men", "窝"))), "common.newer");
    e.close();
}

#[test]
fn a_file_of_common_words_is_counted_before_it_is_laid_over_the_list() {
    let root = scratch("manage-common-file");
    let mut e = Engine::open(&root);
    e.ok(json!({"do": "common.put", "new": {"text": "你泥", "pinyin": "ni ni", "replacements": "米"}}));
    let file = root.join("mine.txt");
    fs::write(&file, "你泥[ni'ni] 泥\n亭乩 尼\nx 尼\n").unwrap();
    let read = e.ok(json!({"do": "common.file", "path": file}));
    assert_eq!(read["name"], json!("mine.txt"));
    let told = e.ok(json!({"do": "common.import", "token": read["token"]}));
    assert_eq!((&told["added"], &told["updated"], &told["passed"]), (&json!(1), &json!(1), &json!(1)));
    assert_eq!(told["skipped"], json!([{"line": 3, "text": "x 尼", "what": "no_pinyin"}]));
    assert_eq!(list(&e.ok(json!({"do": "common"})), "text"), ["你泥"], "not yet");
    assert_eq!(e.error(json!({"do": "aux.import", "token": read["token"]})), "gone", "read for another thing");
    let read = e.ok(json!({"do": "common.file", "path": file}));
    e.ok(json!({"do": "common.import", "token": read["token"]}));
    e.ok(json!({"do": "common.import", "token": read["token"], "sure": true}));
    let rows = e.ok(json!({"do": "common"}));
    assert_eq!(
        (list(&rows, "text"), &rows["rows"][0]["replacements"]),
        (vec!["你泥".into(), "亭乩".into()], &json!(["泥"]))
    );
    assert_eq!(e.error(json!({"do": "common.import", "token": read["token"], "sure": true})), "gone");
    fs::write(&file, "x 尼\n".repeat(20_001)).unwrap();
    let read = e.ok(json!({"do": "common.file", "path": file}));
    let said = e.ask(json!({"do": "common.import", "token": read["token"]}));
    assert_eq!(said, json!({"error": "common.too_long", "most": 20_000}));
    e.close();
}

#[test]
fn rare_characters_are_held_at_once_by_group_and_by_one_and_the_last_step_taken_back() {
    let root = scratch("manage-rare");
    fs::create_dir_all(root.join("app")).unwrap();
    let levels = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/rare-levels.data");
    fs::copy(levels, root.join("app/charlevels.data")).unwrap();
    let mut e = Engine::new(&root);
    assert_eq!(e.error(json!({"do": "rare"})), "no_engine");
    let file = root.join("rare.youmopack");
    fs::write(&file, rare_pack(TEXT_MIN_VERSION + 1)).unwrap();
    let read = e.ok(json!({"do": "pack.file", "path": file}));
    e.ok(json!({"do": "pack.use", "token": read["token"]}));
    let offered = |e: &mut Engine| typed(e, "zhong").contains(&"𠃷".to_owned());

    let page = e.ok(json!({"do": "rare"}));
    assert_eq!((&page["on"], &page["held"], &page["undo"]), (&json!(false), &json!(0), &json!(false)));
    let ext = &page["groups"][0];
    assert_eq!((&ext["level"], &ext["total"], &ext["held"]), (&json!("ext"), &json!(9), &json!(9)));
    assert!(offered(&mut e));
    let on = e.ok(json!({"do": "rare.set", "on": true}));
    assert_eq!((&on["held"], &on["undo"]), (&json!(9), &json!(false)), "the switch is no step");
    assert!(!offered(&mut e));

    let group = e.ok(json!({"do": "rare.group", "level": "ext", "letter": "z"}));
    assert_eq!((&group["letters"][0], &group["letter"]), (&json!("h"), &json!("z")));
    assert_eq!(e.ok(json!({"do": "rare.group", "level": "ext"}))["letter"], json!("h"));
    let cell = group["cells"].as_array().unwrap().iter().find(|c| c["char"] == "𠃷").unwrap().clone();
    assert_eq!(cell["held"], json!(true));
    let let_through = e.ok(json!({"do": "rare.set", "cells": [cell], "held": false}));
    assert_eq!((&let_through["held"], &let_through["undo"]), (&json!(8), &json!(true)));
    assert!(offered(&mut e));
    let mut other = cell.clone();
    other["char"] = json!("我");
    assert_eq!(e.error(json!({"do": "rare.set", "cells": [other], "held": true})), "gone", "another pack's place");
    let back = e.ok(json!({"do": "rare.set", "undo": true}));
    assert_eq!((&back["held"], &back["undo"]), (&json!(9), &json!(false)));
    assert!(!offered(&mut e));
    assert_eq!(e.error(json!({"do": "rare.set", "undo": true})), "gone");

    assert_eq!(e.ok(json!({"do": "rare.set", "level": "l3"}))["held"], json!(27));
    assert_eq!(e.ok(json!({"do": "rare.set", "level": "l3"}))["held"], json!(9), "all held: none");
    e.ok(json!({"do": "rare.set", "level": "l3"}));
    assert_eq!(e.ok(json!({"do": "rare.set", "reset": true}))["held"], json!(9));

    let find = |e: &mut Engine, find: &str| e.ok(json!({"do": "rare.search", "find": find}));
    let xing = find(&mut e, "xing");
    assert_eq!((&xing["groups"][0]["level"], &xing["groups"][0]["total"]), (&json!("ext"), &json!(2)));
    assert_eq!(xing["groups"][0]["cells"].as_array().unwrap().len(), 2);
    assert_eq!(find(&mut e, "，")["is"], json!("not_ours"));
    assert_eq!(find(&mut e, "q")["groups"], json!([]));

    // a restore put another file there: the step before is not to be taken back over it
    let kept = root.join("host-data/pinyin/rarechars.txt");
    fs::write(&kept, "# youmo-rare-chars 2\non\t1\n").unwrap();
    let later = e.ok(json!({"do": "rare"}));
    assert_eq!((&later["newer"], &later["undo"]), (&json!(true), &json!(false)));
    assert_eq!(e.error(json!({"do": "rare.set", "on": false})), "rare.newer");
    e.close();
}

#[test]
fn without_the_levels_there_are_no_rare_characters_to_hold() {
    let root = scratch("manage-rare-none");
    let mut e = Engine::open(&root);
    assert_eq!(e.ok(json!({"do": "rare"})), json!({"unavailable": true}));
    assert_eq!(e.error(json!({"do": "rare.set", "on": true})), "rare.unavailable");
    e.close();
}

#[test]
fn an_auxiliary_code_table_read_takes_the_last_ones_place_and_is_typed_with() {
    let root = scratch("manage-aux");
    let mut e = Engine::open(&root);
    assert_eq!(e.ok(json!({"do": "aux"}))["chars"], json!(0));
    e.ok(json!({"do": "settings.set", "values": {"AuxCode": "Imported"}}));
    let file = root.join("codes.txt");
    let import = |e: &mut Engine, bytes: &[u8]| {
        fs::write(&file, bytes).unwrap();
        let read = e.ask(json!({"do": "aux.file", "path": file}));
        if read.get("error").is_some() { read } else { e.ask(json!({"do": "aux.import", "token": read["token"]})) }
    };
    let filtered = |e: &mut Engine, code: &str| {
        let t = &mut e.desk.as_mut().unwrap().typist;
        "ni`".chars().chain(code.chars()).for_each(|c| drop(t.hardware_key(c as i32, 0, false, false).unwrap()));
        let all = t.candidates(0, 60).unwrap();
        t.reset().unwrap();
        all
    };
    let mut single = typed(&mut e, "ni").into_iter().filter(|c| c.chars().count() == 1);
    let (first, second) = (single.next().unwrap(), single.next().unwrap());
    let table = |a: &str, b: &str| format!("{first}={a}\n{second}={b}\nnot a line\n");
    assert_eq!(import(&mut e, table("ab", "cd").as_bytes()), json!({"chars": 2, "codes": 2, "skipped": 1}));
    assert_eq!(e.ok(json!({"do": "aux"}))["chars"], json!(2));
    let only = |e: &mut Engine, code: &str| {
        let all = filtered(e, code);
        (all.contains(&first), all.contains(&second))
    };
    assert_eq!((only(&mut e, "a"), only(&mut e, "c")), ((true, false), (false, true)));
    // as Notepad's Unicode saves it
    let wide: Vec<u8> = format!("\u{feff}{}", table("cd", "ab")).encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_eq!(import(&mut e, &wide), json!({"chars": 2, "codes": 2, "skipped": 1}));
    assert_eq!((only(&mut e, "a"), only(&mut e, "c")), ((false, true), (true, false)), "at the next key");
    for (bytes, what) in [(&b"nothing\n"[..], "empty"), (&b"PK\x03\x04\x14\0\x06\0"[..], "not_text")] {
        let said = import(&mut e, bytes);
        assert_eq!((&said["error"], &said["what"]), (&json!("aux.refused"), &json!(what)));
    }
    assert_eq!(e.ok(json!({"do": "aux"}))["chars"], json!(2), "the last one stays");
    assert!(matches!(e.hear(json!({"do": "aux"})), Answered::Now(_)), "counted once");
    let asked = json!({"do": "aux.file", "path": file});
    let Answered::Later(read) = e.hear(asked) else { panic!("read on the engine's thread") };
    read();
    fs::write(&file, vec![b'a'; youmo_engine::stroke::aux_code::MOST_BYTES + 1]).unwrap();
    assert_eq!(e.error(json!({"do": "aux.file", "path": file})), "too_large");
    e.close();
}

#[test]
fn a_list_that_cannot_be_written_stays_as_it_was() {
    let root = scratch("manage-unwritten");
    let mut e = Engine::open(&root);
    let new = |text: &str| json!({"text": text, "pinyin": "mi zi pang", "replacements": "米"});
    e.ok(json!({"do": "common.put", "new": new("米字旁")}));
    let before = e.ok(json!({"do": "common"}));
    let path = e.home.host_data().join(COMMON_WORDS);
    let in_the_way = PathBuf::from(format!("{}.new", path.display()));
    fs::create_dir(&in_the_way).unwrap();
    e.error(json!({"do": "common.put", "new": new("木字旁")}));
    assert_eq!(e.ok(json!({"do": "common"})), before);
    fs::remove_dir(&in_the_way).unwrap();
    e.ok(json!({"do": "common.put", "new": new("木字旁")}));
    e.close();
}

#[test]
fn an_export_touches_no_other_file_of_the_users() {
    let root = scratch("manage-export-beside");
    let mut e = Engine::open(&root);
    let word = json!({"text": "米字旁", "pinyin": "mi zi pang", "replacements": "米"});
    e.ok(json!({"do": "common.put", "new": word}));
    let out = root.join("out.txt");
    let theirs = [root.join("out.txt.new"), root.join("out.txt.tmp")];
    for file in &theirs {
        fs::write(file, "the user's").unwrap();
    }
    for ask in ["common.export", "words.export", "phrases.export", "quick.export"] {
        fs::write(&out, "earlier").unwrap();
        e.ok(json!({"do": ask, "path": out, "kind": "added"}));
        assert_ne!(fs::read(&out).unwrap(), b"earlier");
        assert!(theirs.iter().all(|f| fs::read_to_string(f).unwrap() == "the user's"), "{ask}");
        assert!(!root.join("out.txt.new1").exists(), "{ask}");
    }
    fs::remove_file(&out).unwrap();
    fs::create_dir_all(out.join("x")).unwrap();
    e.error(json!({"do": "common.export", "path": out}));
    assert!(out.join("x").exists() && !root.join("out.txt.new1").exists());
    e.close();
}

#[test]
fn rare_characters_that_cannot_be_written_or_taken_stay_as_they_were() {
    let root = scratch("manage-rare-unwritten");
    fs::create_dir_all(root.join("app")).unwrap();
    let levels = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/user/rare-levels.data");
    fs::copy(levels, root.join("app/charlevels.data")).unwrap();
    let file = root.join("new.youmopack");
    fs::write(&file, rare_pack(TEXT_MIN_VERSION + 1)).unwrap();
    let mut e = Engine::new(&root);
    let read = e.ok(json!({"do": "pack.file", "path": file}));
    e.ok(json!({"do": "pack.use", "token": read["token"]}));
    e.ok(json!({"do": "rare.set", "on": true}));
    let (before, path) = (e.ok(json!({"do": "rare"})), e.home.host_data().join(crate::home::RARE_CHARS));
    let text = fs::read_to_string(&path).unwrap();
    let in_the_way = PathBuf::from(format!("{}.new", path.display()));
    fs::create_dir(&in_the_way).unwrap();
    e.error(json!({"do": "rare.set", "on": false}));
    assert_eq!((e.ok(json!({"do": "rare"})), fs::read_to_string(&path).unwrap()), (before, text));
    fs::remove_dir(&in_the_way).unwrap();
    e.close();
}

#[test]
fn a_text_the_engine_does_not_take_is_put_back() {
    let root = scratch("manage-not-taken");
    let mut e = Engine::open(&root);
    let new = |text: &str| json!({"text": text, "pinyin": "mi zi pang", "replacements": "米"});
    e.ok(json!({"do": "common.put", "new": new("米字旁")}));
    let before = e.home.text(COMMON_WORDS).unwrap();
    e.desk.as_mut().unwrap().typist.close(1_000).unwrap();
    e.error(json!({"do": "common.put", "new": new("木字旁")}));
    assert_eq!(e.home.text(COMMON_WORDS).unwrap(), before);
    e.close();
}

impl Engine {
    // what is owed begun, as the loop does between keys, and every change ended and told
    fn compiled(&mut self) {
        let methods = self.home.stored().map(|s| Settings::read(&serde_json::to_vec(&s).unwrap()).unwrap().methods);
        let methods = methods.unwrap();
        let Engine { home, desk, manager } = self;
        let at = Here { home, desk, offset_ms: 0 };
        let begun = Instant::now();
        while manager.bases_wait(&methods) {
            assert!(begun.elapsed() < Duration::from_secs(120));
            manager.compile_owed(&at, &methods);
            manager.tell_bases(&at).unwrap();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // the file at `path` read for the base dictionaries, as the page asks for it
    fn base_file(&mut self, path: &Path) -> Json {
        assert_eq!(self.ok(json!({"do": "bases.file", "path": path})), json!({}));
        loop {
            let now = self.ask(json!({"do": "bases.read"}));
            if now["working"].is_null() {
                return now;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    // the file at `path` imported as the page does; what came of it
    fn import_base(&mut self, path: &Path) -> Json {
        let read = self.base_file(path);
        self.ok(json!({"do": "bases.import", "token": read["token"]}));
        self.compiled();
        self.ok(json!({"do": "bases"}))
    }

    fn bases(&mut self) -> Json {
        self.ok(json!({"do": "bases"}))["rows"].clone()
    }
}

fn dictionary(root: &Path, name: &str, text: &str) -> PathBuf {
    let file = root.join(name);
    fs::write(&file, text).unwrap();
    file
}

#[test]
fn a_dictionary_imported_is_typed_turned_off_and_deleted() {
    let root = scratch("manage-bases");
    let mut e = Engine::open(&root);
    assert_eq!(e.bases(), json!([]));
    let mine = dictionary(&root, "mine.txt", "好你 ni hao 1\n乲义 ni hao 1\n");
    let read = e.base_file(&mine);
    assert_eq!(
        (&read["name"], &read["words"], &read["reading"], &read["weight"]),
        (&json!("mine"), &json!(2), &json!("spaces"), &json!("no_weight"))
    );
    assert!(!typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.ok(json!({"do": "bases.import", "token": read["token"]}));
    e.compiled();
    let now = e.ok(json!({"do": "bases"}));
    assert_eq!(now["rows"], json!([{"name": "mine", "on": true, "words": 2, "missing": null}]));
    assert_eq!(now["came"], json!({"imported": "mine", "words": 2}));
    assert_eq!(e.ok(json!({"do": "bases"}))["came"], json!(null), "said once");
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()));
    // told with the user's other words too
    e.ok(json!({"do": "common.put", "new": {"text": "我们", "pinyin": "wo men", "replacements": "咱们"}}));
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.close();
    let mut e = Engine::open(&root);
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()), "at the next start");
    e.ok(json!({"do": "bases.turn", "name": "mine", "on": false}));
    e.compiled();
    assert_eq!(e.bases()[0]["on"], json!(false));
    assert!(!typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.ok(json!({"do": "bases.turn", "name": "mine", "on": true}));
    e.compiled();
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()));
    for name in ["../mine", "", ".mine"] {
        assert_eq!(e.error(json!({"do": "bases.delete", "name": name})), "gone");
    }
    e.ok(json!({"do": "bases.delete", "name": "mine"}));
    e.compiled();
    assert_eq!(e.bases(), json!([]));
    assert!(!typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.close();
}

#[test]
fn a_theme_is_told_of_in_both_languages_and_a_picture_among_phrases_by_name() {
    let han = |s: &Json| s.as_str().unwrap().chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c));
    let root = scratch("manage-said");
    let mut e = Engine::open(&root);
    let photo = root.join("photo.txt");
    fs::write(&photo, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
    assert_eq!(e.error(json!({"do": "phrases.file", "path": photo})), "not_text");
    let said = e.ask(json!({"do": "theme.file", "path": photo}));
    assert_eq!(said["error"], "theme.refused");
    assert!(han(&said["said"]) && !han(&said["said_english"]), "{said}");
    e.close();
}

#[test]
fn a_file_that_is_no_dictionary_is_refused_and_those_there_stay() {
    let root = scratch("manage-bases-broken");
    let mut e = Engine::open(&root);
    let mine = dictionary(&root, "mine.txt", "好你 ni hao 1\n");
    e.import_base(&mine);
    let before = fs::read(root.join("host-data/pinyin/dictionaries/merged.ymd")).unwrap();
    fs::write(root.join("cut.scel"), b"\x40\x15\x00\x00DCS\x01half").unwrap();
    fs::write(root.join("photo.txt"), b"\x00\x01binary").unwrap();
    let cases = [
        ("photo.txt", "bases.format"),
        ("cut.scel", "bases.format"),
        ("mine.txt", "bases.taken"),
        (".txt", "bases.name"),
        ("none.txt", "io"),
    ];
    for (name, why) in cases {
        assert_eq!(e.base_file(&root.join(name))["error"], why, "{name}");
        assert_eq!(e.error(json!({"do": "bases.import", "token": 0})), "gone");
    }
    assert!(!root.join("import/base").exists());
    assert_eq!(e.bases(), json!([{"name": "mine", "on": true, "words": 1, "missing": null}]));
    assert_eq!(fs::read(root.join("host-data/pinyin/dictionaries/merged.ymd")).unwrap(), before);
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.close();
}

#[test]
fn while_dictionaries_are_compiled_nothing_moves_their_files_and_an_import_may_be_cancelled() {
    let root = scratch("manage-bases-busy");
    let mut e = Engine::open(&root);
    e.import_base(&dictionary(&root, "mine.txt", "好你 ni hao 1\n"));
    let read = e.base_file(&dictionary(&root, "large.txt", &many(60_000)));
    e.ok(json!({"do": "bases.import", "token": read["token"]}));
    for what in BASES {
        assert_eq!(e.error(json!({"do": what})), "bases.busy", "{what}");
    }
    let now = e.ok(json!({"do": "bases"}));
    assert!(now["working"].is_object() && now["rows"].is_array(), "{now}");
    // what was typed before it began is typed on
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.ok(json!({"do": "bases.cancel"}));
    e.compiled();
    let now = e.ok(json!({"do": "bases"}));
    assert_eq!((now["rows"].as_array().unwrap().len(), &now["came"]), (1, &Json::Null), "{now}");
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()));
    assert_eq!(e.error(json!({"do": "bases.cancel"})), "gone");
    e.close();
}

// words of two characters, each read "wo men", none of them the pack's
fn many(words: u32) -> String {
    let each = |n: u32| char::from_u32(0x4e00 + n).unwrap();
    (0..words).map(|n| format!("{}{} wo men 1\n", each(n / 200 + 1_000), each(n % 200 + 5_000))).collect()
}

#[test]
fn a_restored_backups_dictionaries_are_compiled_and_typed() {
    let theirs = scratch("manage-bases-theirs");
    let mut a = Engine::open(&theirs);
    a.import_base(&dictionary(&theirs, "mine.txt", "好你 ni hao 1\n"));
    let file = theirs.join("a.youmobackup");
    a.ok(json!({"do": "backup.export", "path": file}));
    a.close();
    let root = scratch("manage-bases-restored");
    let mut e = Engine::open(&root);
    e.compiled();
    let preview = e.ok(json!({"do": "backup.file", "path": file}));
    e.ok(json!({"do": "backup.restore", "token": preview["token"]}));
    e.compiled();
    assert_eq!(e.bases(), json!([{"name": "mine", "on": true, "words": 1, "missing": null}]));
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.ok(json!({"do": "backup.undo"}));
    e.compiled();
    assert_eq!(e.bases(), json!([]));
    assert!(!typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.close();
}

const IMPORTS: &str = "YOUMO_IMPORT_KILLED_AT";

// Run by the test below in a process of its own; on its own there is nothing to do.
#[test]
fn imports_until_it_is_killed() {
    let Some(root) = std::env::var_os(IMPORTS) else { return };
    let root = Path::new(&root);
    let mut e = Engine::open(root);
    e.compiled();
    let read = e.base_file(&root.join("large.txt"));
    println!("begins");
    e.ok(json!({"do": "bases.import", "token": read["token"]}));
    e.compiled();
    println!("done");
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn killed_at_any_moment_of_an_import_the_dictionaries_there_were_are_typed() {
    let root = scratch("manage-bases-killed");
    let mut e = Engine::open(&root);
    e.import_base(&dictionary(&root, "mine.txt", "好你 ni hao 1\n"));
    e.close();
    dictionary(&root, "large.txt", &many(20_000));
    let mut round = Duration::ZERO;
    let mut seen = [0; 2];
    for kill in 0..12 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "manage::tests::imports_until_it_is_killed", "--nocapture"])
            .env(IMPORTS, &root)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut says = |what| lines.by_ref().map_while(Result::ok).any(|l| l.contains(what));
        let mut told = says("begins");
        let begun = Instant::now();
        if kill == 0 {
            told &= says("done");
            round = begun.elapsed();
        } else {
            std::thread::sleep(round * (kill - 1) / 11);
        }
        child.kill().unwrap();
        assert!(told, "{kill}: {:?}", child.wait());
        child.wait().unwrap();
        let mut e = Engine::open(&root);
        assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()), "{kill}: before anything is compiled again");
        e.compiled();
        let rows = e.bases();
        let imported = rows.as_array().unwrap().iter().any(|r| r["name"] == "large" && r["words"] == 20_000);
        assert_eq!(rows.as_array().unwrap().len(), if imported { 2 } else { 1 }, "{kill}: {rows}");
        seen[usize::from(imported)] += 1;
        assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()), "{kill}");
        if imported {
            e.ok(json!({"do": "bases.delete", "name": "large"}));
            e.compiled();
        }
        e.close();
    }
    assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}");
}

#[test]
fn a_file_being_read_for_the_dictionaries_is_stopped_by_cancel_and_by_the_page_gone() {
    let root = scratch("manage-bases-stopped");
    let mut e = Engine::open(&root);
    let large = dictionary(&root, "large.txt", &many(300_000));
    for gone in [false, true] {
        let begun = Instant::now();
        e.base_file(&large);
        let whole = begun.elapsed();
        e.ok(json!({"do": "cancel"}));
        e.ok(json!({"do": "bases.file", "path": large}));
        let mut steps = Vec::new();
        while steps.len() < 2 {
            let now = e.ok(json!({"do": "bases.read"}));
            let step = now["working"]["step"].as_str().expect("read before it was stopped").to_owned();
            if steps.last() != Some(&step) {
                steps.push(step);
            }
            if steps == ["analysing"] {
                break;
            }
        }
        let stopped = Instant::now();
        if gone {
            e.manager.left()
        } else {
            assert_eq!(e.ok(json!({"do": "cancel"})), json!({}))
        }
        while e.manager.busy() {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(stopped.elapsed() < whole / 2, "{:?} of {whole:?}", stopped.elapsed());
        assert_eq!(e.error(json!({"do": "bases.read"})), "gone");
        assert!(!root.join("import/base").exists());
    }
    e.close();
}

// macOS' settings program has a copy made for the engine, gone with the answer
#[test]
fn a_file_taken_away_once_it_is_answered_for_is_read_to_its_end() {
    let root = scratch("manage-bases-taken-away");
    let mut e = Engine::open(&root);
    let file = dictionary(&root, "mine.txt", &many(20_000));
    e.ok(json!({"do": "bases.file", "path": file}));
    fs::remove_file(&file).unwrap();
    let read = loop {
        let now = e.ok(json!({"do": "bases.read"}));
        if now["working"].is_null() {
            break now;
        }
        std::thread::sleep(Duration::from_millis(2));
    };
    assert_eq!((&read["name"], &read["words"]), (&json!("mine"), &json!(20_000)), "{read}");
    e.close();
}

#[test]
fn a_change_done_is_told_to_the_engine_though_the_next_one_fails() {
    let root = scratch("manage-bases-untold");
    let mut e = Engine::open(&root);
    e.compiled();
    let read = e.base_file(&dictionary(&root, "mine.txt", "好你 ni hao 1\n"));
    e.ok(json!({"do": "bases.import", "token": read["token"]}));
    // done, and not told: that waits for a pause in the typing
    let done = |e: &Engine| {
        while e.manager.compiling() {
            std::thread::sleep(Duration::from_millis(1))
        }
    };
    done(&e);
    // no folder to change them in, and there again
    let (there, away) = (root.join("host-data/pinyin/dictionaries"), root.join("away"));
    fs::rename(&there, &away).unwrap();
    fs::write(&there, b"").unwrap();
    e.ok(json!({"do": "bases.turn", "name": "mine", "on": false}));
    done(&e);
    fs::remove_file(&there).unwrap();
    fs::rename(&away, &there).unwrap();
    e.compiled();
    assert!(typed(&mut e, "nihao").contains(&"好你".to_owned()));
    e.close();
}

#[test]
fn clearing_what_was_learned_forgets_the_characters_just_typed() {
    let root = scratch("manage-clear-typed");
    let mut e = Engine::open(&root);
    e.desk.as_mut().unwrap().just_typed("汪小明");
    e.ok(json!({"do": "words.clear"}));
    assert_eq!(e.desk.as_mut().unwrap().typed_left(Instant::now()), None);
    e.close();
}

#[cfg(unix)]
#[test]
fn a_pipe_picked_as_a_file_is_refused_and_holds_nobody() {
    let root = scratch("manage-pipe");
    let mut e = Engine::open(&root);
    let pipe = root.join("pipe.txt");
    assert!(Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    for file in ["pack", "words", "theme", "backup", "common", "phrases", "quick", "aux", "bases"] {
        let ask = json!({"do": format!("{file}.file"), "path": pipe});
        let Answered::Later(read) = e.hear(ask) else { panic!("{file}: on the engine's thread") };
        let (to, said) = std::sync::mpsc::channel();
        std::thread::spawn(move || to.send(read()));
        let said = said.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| panic!("{file} waits"));
        // of a dictionary it is only told that the reading has begun
        let said = if file == "bases" { e.base_file(&pipe) } else { said };
        assert_eq!(said["error"], "not_a_file", "{file}");
    }
    e.close();
}

#[test]
fn a_voice_pack_is_put_in_beside_the_text_pack_and_asks_before_it_takes_the_place_of_another() {
    let root = scratch("manage-voice-pack");
    let mut e = Engine::open(&root);
    let file = root.join("voice.youmopack");
    let base = |version, more: &[u8]| voice_pack(PackKind::Voice.engine(), version, VOICE_FORMAT, more);
    let read = |e: &mut Engine, bytes: &[u8]| {
        fs::write(&file, bytes).unwrap();
        e.ask(json!({"do": "pack.file", "path": file}))
    };
    assert_eq!(e.ok(json!({"do": "state"}))["voice_pack"], Json::Null);
    assert_eq!(read(&mut e, &base(VOICE_MIN_VERSION, b"one"))["error"], json!("pack.voice"), "it cannot listen");

    e.manager.about.voice = true;
    let is = |e: &mut Engine| e.ok(json!({"do": "state"}))["voice_pack"].clone();
    assert_eq!(is(&mut e), json!({"is": "missing"}));
    let first = read(&mut e, &base(VOICE_MIN_VERSION + 1, b"one"));
    assert_eq!((&first["voice"], &first["now"]), (&json!(true), &Json::Null), "{first}");
    assert_eq!(is(&mut e), json!({"is": "missing"}), "read and not in use");
    assert_eq!(e.error(json!({"do": "pack.use", "token": first["token"]})), "gone", "it is no text pack");

    let put = |e: &mut Engine, bytes: &[u8]| {
        let read = read(e, bytes);
        assert!(read.get("error").is_none(), "{read}");
        // as macOS's settings program does with its copy
        fs::remove_file(root.join("voice.youmopack")).unwrap();
        (read["now"].clone(), e.ask(json!({"do": "pack.voice", "token": read["token"]})))
    };
    let (_, done) = put(&mut e, &base(VOICE_MIN_VERSION + 1, b"one"));
    assert_eq!((&done["version"], &done["same"]), (&json!(VOICE_MIN_VERSION + 1), &json!(false)), "{done}");
    let ready =
        |version, bytes, enhanced| json!({"is": "ready", "version": version, "bytes": bytes, "enhanced": enhanced});
    assert_eq!(is(&mut e), ready(VOICE_MIN_VERSION + 1, 3, false));
    let (now, done) = put(&mut e, &base(VOICE_MIN_VERSION + 1, b"one"));
    assert_eq!((now, &done["same"]), (Json::Null, &json!(true)));

    // a newer one of the same kind takes its place unasked
    assert_eq!(put(&mut e, &base(VOICE_MIN_VERSION + 2, b"two")).0, Json::Null);
    assert_eq!(read(&mut e, &base(VOICE_MIN_VERSION, b"old"))["now"]["version"], json!(VOICE_MIN_VERSION + 2));
    let fun = voice_pack(FUN, VOICE_FUN_MIN_VERSION, VOICE_FUN_FORMAT, b"three");
    assert_eq!(read(&mut e, &fun)["error"], json!("pack.enhanced"), "where it is not offered");
    e.manager.about.enhanced = true;
    let (now, _) = put(&mut e, &fun);
    assert_eq!((&now["version"], &now["enhanced"]), (&json!(VOICE_MIN_VERSION + 2), &json!(false)));
    assert_eq!(is(&mut e), ready(VOICE_FUN_MIN_VERSION, 5, true));

    let mut damaged = base(VOICE_MIN_VERSION + 3, &[7; 5_000]);
    let at = damaged.windows(100).position(|w| w == [7; 100]).unwrap();
    damaged[at] = 8;
    assert_eq!(put(&mut e, &damaged).1["error"], json!("pack.damaged"));
    let old = read(&mut e, &base(VOICE_MIN_VERSION - 1, b"old"));
    assert_eq!((&old["error"], &old["voice"]), (&json!("pack.older"), &json!(true)));
    assert_eq!(is(&mut e), ready(VOICE_FUN_MIN_VERSION, 5, true), "as it was");
    let state = e.ok(json!({"do": "state"}));
    assert_eq!((&state["pack"]["is"], &state["open"]), (&json!("ready"), &json!(true)), "the text pack too");
    e.close();
}
