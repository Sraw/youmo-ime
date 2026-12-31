//! The program's way to an engine that runs, that does not, and that cannot be started.
#![cfg(target_os = "macos")]

use ed25519_dalek::SigningKey;
use serde_json::{Value as Json, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use youmo_desk::system::{Computer, Front, Setup, System};
use youmo_desk_socket::doors::Numbers;
use youmo_desk_socket::serve::{self, Sockets};
use youmo_desk_socket::system::{free, now_ms, offset_ms};
use youmo_desk_socket::watch::Own;
use youmo_pack::built::requirements;
use youmo_pack::shelf::Checker;
use youmo_pack::testing::test_seed;
use youmo_scene::APP_VERSION;
use youmo_settings::door::{Door, Start};
use youmo_settings::{kinds, passed};
use youmo_wire::message::Program;

const ENGINE: &str = "YOUMO_TEST_SETTINGS_ENGINE";

struct Machine;

impl System for Machine {
    fn now_ms(&self) -> u64 {
        now_ms()
    }
    fn front(&self) -> Front {
        Front::Whoever
    }
    fn program(&self, _: u32) -> Result<Program, String> {
        Ok(Program::Unknown)
    }
    fn dark(&self) -> bool {
        false
    }
    fn offset_ms(&self) -> i32 {
        offset_ms()
    }
    fn free(&self) -> fn(&Path) -> Option<u64> {
        free
    }
    fn open_settings(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
}

/// The engine, where [ENGINE] says so; else nothing.
#[test]
fn child() {
    let Some(data) = std::env::var_os(ENGINE).map(PathBuf::from) else {
        return;
    };
    let own = Own::new().unwrap();
    let (to, heard) = channel();
    let sockets = Sockets {
        run: data.join("run"),
        typing: false,
    };
    let key = SigningKey::from_bytes(&test_seed())
        .verifying_key()
        .to_bytes();
    let setup = Setup {
        computer: Computer::Mac,
        data,
        app: PathBuf::new(),
        checker: Checker::new(vec![key], requirements()).unwrap(),
        shared: None,
    };
    serve::serve(
        &Machine,
        setup,
        &sockets,
        own,
        &Numbers::default(),
        &to,
        &heard,
    )
}

// short: a socket's path has 104 bytes
struct Place(PathBuf, Arc<Mutex<Vec<Child>>>);

impl Place {
    fn new() -> Place {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = PathBuf::from(format!("/tmp/youmo-door-{}-{number}", std::process::id()));
        fs::create_dir(&root).unwrap();
        Place(root, Arc::default())
    }

    fn data(&self) -> PathBuf {
        self.0.join("data")
    }

    fn door(&self, start: Start) -> Door {
        Door::new(
            self.data(),
            self.data().join("run"),
            APP_VERSION,
            Own::new().unwrap(),
            start,
        )
    }

    fn engine(&self) -> Start {
        let (data, all) = (self.data(), self.1.clone());
        Box::new(move || {
            let mut c = Command::new(std::env::current_exe().unwrap());
            c.args(["--exact", "child", "--nocapture"])
                .env(ENGINE, &data);
            all.lock().unwrap().push(c.spawn().unwrap());
            Ok(true)
        })
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        for c in self.1.lock().unwrap().iter_mut() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Every file and folder, by its place, its bytes and its times.
fn all(dir: &Path) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    let mut out = Vec::new();
    for one in fs::read_dir(dir).unwrap() {
        let path = one.unwrap().path();
        let when = fs::symlink_metadata(&path).unwrap().modified().unwrap();
        out.push((path.clone(), fs::read(&path).unwrap_or_default(), when));
        if path.is_dir() {
            out.extend(all(&path));
        }
    }
    out.sort();
    out
}

#[test]
fn with_no_engine_it_says_why_and_the_folder_stays_as_it_is() {
    let place = Place::new();
    let picked = place.0.join("picked.zip");
    fs::write(&picked, "x").unwrap();
    // an engine's folder, its process gone; then none at all
    let door = place.door(place.engine());
    assert_eq!(
        door.ask(&json!({"do": "settings.set", "values": {"PageSize": 7}}))["error"],
        Json::Null
    );
    let mut engine = place.1.lock().unwrap().pop().unwrap();
    engine.kill().unwrap();
    engine.wait().unwrap();
    for there in [true, false] {
        if !there {
            fs::remove_dir_all(place.data()).unwrap();
        }
        let before = all(&place.0);
        let tried = Arc::new(AtomicU32::new(0));
        let count = tried.clone();
        let door = place.door(Box::new(move || {
            count.fetch_add(1, Ordering::Relaxed);
            Err(json!({"error": "not_started", "why": "no"}))
        }));
        let start = Instant::now();
        assert_eq!(
            door.ask(&json!({"do": "state"})),
            json!({"error": "not_started", "why": "no"})
        );
        for (what, at) in [
            ("backup.file", &picked),
            ("backup.export", &place.0.join("to.zip")),
        ] {
            let run = place.data().join("run");
            let said = passed::ask(&door, &run, kinds::of(what).unwrap(), at);
            assert_eq!(said["error"], "not_started", "{what}");
        }
        assert_eq!(tried.load(Ordering::Relaxed), 3);
        assert!(
            start.elapsed() < Duration::from_secs(5),
            "it is not waited for"
        );
        assert_eq!(all(&place.0), before);
    }
}

#[test]
fn a_process_that_runs_without_an_engine_is_not_waited_for() {
    let place = Place::new();
    let door = place.door(Box::new(|| Ok(false)));
    let start = Instant::now();
    assert_eq!(door.ask(&json!({"do": "state"})), json!({"error": "mute"}));
    assert!(start.elapsed() < Duration::from_secs(5));
    // one that was leaving is started once it is gone
    let (tried, engine) = (AtomicU32::new(0), place.engine());
    let door = place.door(Box::new(move || {
        if tried.fetch_add(1, Ordering::Relaxed) < 10 {
            Ok(false)
        } else {
            engine()
        }
    }));
    assert_eq!(door.ask(&json!({"do": "hello"}))["version"], APP_VERSION);
}

#[test]
fn an_engine_that_is_not_there_is_started_and_one_that_ended_is_started_again() {
    let place = Place::new();
    let door = place.door(place.engine());
    assert_eq!(door.ask(&json!({"do": "hello"}))["version"], APP_VERSION);
    assert_eq!(place.1.lock().unwrap().len(), 1);
    {
        let mut engines = place.1.lock().unwrap();
        engines[0].kill().unwrap();
        engines[0].wait().unwrap();
    }
    assert_eq!(door.ask(&json!({"do": "hello"}))["version"], APP_VERSION);
    assert_eq!(place.1.lock().unwrap().len(), 2);
}

#[test]
fn a_file_is_passed_on_and_nothing_of_it_stays_on_the_way() {
    let place = Place::new();
    let (door, run) = (place.door(place.engine()), place.data().join("run"));
    let ask = |what: &str, at: &Path| passed::ask(&door, &run, kinds::of(what).unwrap(), at);
    let to = place.0.join("one.youmobackup");
    fs::write(&to, "before").unwrap();
    assert_eq!(ask("backup.export", &to)["error"], Json::Null);
    assert!(fs::read(&to).unwrap().starts_with(b"PK"));
    // locked in the Finder
    let locked = |flag: &str| {
        let done = Command::new("/usr/bin/chflags").arg(flag).arg(&to).status();
        assert!(done.unwrap().success());
    };
    locked("uchg");
    let read = ask("backup.file", &to);
    locked("nouchg");
    assert_eq!(read["platform"], "macos", "{read}");
    // its file on the way is gone by now
    assert_eq!(
        door.ask(&json!({"do": "backup.restore", "token": read["token"]}))["error"],
        Json::Null
    );
    assert_eq!(ask("backup.file", &place.0.join("none"))["error"], "io");
    // read on after it is answered for
    let words = place.0.join("水果.txt");
    fs::write(
        &words,
        "ping'guo 苹果\nxiang'jiao 香蕉\nju'zi 橘子\n".repeat(20_000),
    )
    .unwrap();
    for _ in 0..5 {
        assert_eq!(ask("bases.file", &words), json!({}));
        let read = loop {
            let now = door.ask(&json!({"do": "bases.read"}));
            if now.get("working").is_none() {
                break now;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(read["name"], "水果", "{read}");
    }
    assert_eq!(ask("bases.file", &place.0.join("none.txt"))["error"], "io");
    // where nothing can be put, what was there stays
    assert_eq!(
        ask("backup.export", &place.0.join("none/two.zip"))["error"],
        "io"
    );
    for way in ["in", "out"] {
        assert_eq!(fs::read_dir(run.join(way)).unwrap().count(), 0, "{way}");
    }
}
