use super::*;
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use youmo_pack::built::{TEXT_FORMAT, TEXT_MIN_VERSION, requirements};
use youmo_pack::manifest::hex;
use youmo_pack::testing::{scratch, stored_zip, test_seed};

const WAIT: Duration = Duration::from_secs(5);

fn checker() -> Checker {
    Checker::new(vec![SigningKey::from_bytes(&test_seed()).verifying_key().to_bytes()], requirements()).unwrap()
}

// a signed text pack; `more`: a file that only tells one from another
fn pack(version: i32, more: &[u8]) -> Vec<u8> {
    let data = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")).unwrap();
    let files = [("engine/pinyin.data", data.as_slice()), ("engine/english.data", more)];
    let list: Vec<String> = files
        .iter()
        .map(|(n, b)| format!(r#"{{"path":"{n}","size":{},"sha256":"{}"}}"#, b.len(), hex(&Sha256::digest(b))))
        .collect();
    let manifest = format!(
        r#"{{"pack":"text","version":{version},"format":{TEXT_FORMAT},"key":"test","files":[{}]}}"#,
        list.join(",")
    );
    let sig = SigningKey::from_bytes(&test_seed()).sign(manifest.as_bytes()).to_bytes();
    stored_zip(&[("manifest.json", manifest.as_bytes()), ("manifest.sig", &sig), files[0], files[1]])
}

fn home(root: &Path) -> Home {
    Home::new(root, &root.join("app"), checker()).unwrap()
}

fn put_in(root: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(root.join("packs")).unwrap();
    std::fs::write(root.join("packs").join(packs::DROPPED), bytes).unwrap();
}

fn names(root: &Path) -> Vec<String> {
    let mut all: Vec<_> =
        std::fs::read_dir(root.join("packs")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

#[test]
fn a_pack_put_in_is_checked_and_named_once_an_engine_opened_on_it() {
    let root = scratch("home-pack");
    put_in(&root, &pack(TEXT_MIN_VERSION + 1, b"one"));
    let mut h = home(&root);
    let first = h.pack().unwrap();
    assert!(names(&root).contains(&packs::DROPPED.to_owned()), "a kill here starts over");
    assert!(h.dropped().is_none(), "already taken");
    let mut t = h.open(&first, 0, WAIT).unwrap();
    assert!(t.keeps());
    let name = |p: &Path| p.file_name().unwrap().to_str().unwrap().to_owned();
    assert_eq!(names(&root), ["current", &name(&first)]);
    assert_eq!(h.pack().unwrap(), first);
    // another while that one is open
    put_in(&root, &pack(TEXT_MIN_VERSION + 2, b"two"));
    let second = h.dropped().unwrap()().unwrap();
    assert_ne!(second, first);
    assert_eq!(h.pack().unwrap(), first, "not in use before an engine opened on it");
    t.close(1_000).unwrap();
    let mut t = h.open(&second, 0, WAIT).unwrap();
    assert_eq!(h.pack().unwrap(), second);
    assert!(names(&root).contains(&name(&second)) && !names(&root).contains(&packs::DROPPED.to_owned()));
    t.close(1_000).unwrap();
}

#[test]
fn a_pack_that_is_damaged_older_or_anothers_leaves_the_one_in_use() {
    let root = scratch("home-bad");
    put_in(&root, &pack(TEXT_MIN_VERSION + 1, b"one"));
    let mut h = home(&root);
    let first = h.pack().unwrap();
    h.open(&first, 0, WAIT).unwrap().close(1_000).unwrap();
    let mut damaged = pack(TEXT_MIN_VERSION + 2, &[7; 5_000]);
    let at = damaged.windows(100).position(|w| w == [7; 100]).unwrap();
    damaged[at] = 8;
    for (bytes, why) in
        [(damaged, "BadFile"), (pack(TEXT_MIN_VERSION, b"old"), "older"), (b"a photo".to_vec(), "NotAPack")]
    {
        put_in(&root, &bytes);
        let said = h.dropped().unwrap()().unwrap_err();
        assert!(said.contains(why), "{said}");
        assert!(h.dropped().is_none(), "told once");
        assert_eq!(h.pack().unwrap(), first);
    }
    std::fs::write(root.join("packs/current"), "../../text-aa.youmopack").unwrap();
    assert!(home(&root).pack().unwrap_err().contains("not a pack's name"));
}

#[test]
fn settings_are_read_as_they_change_and_a_first_file_is_made() {
    let root = scratch("home-settings");
    let mut h = home(&root);
    assert_eq!(h.settings(), Some(Ok(Settings::default())));
    assert_eq!(h.settings(), None);
    let path = root.join(SETTINGS);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), settings::first());
    std::fs::write(&path, r#"{"PageSize": 5}"#).unwrap();
    assert_eq!(h.settings().unwrap().unwrap().options, [("PageSize".to_owned(), "5".to_owned())]);
    std::fs::write(&path, r#"{"PageSize": 5"#).unwrap();
    assert!(h.settings().unwrap().is_err());
    assert_eq!(h.settings(), None, "said once");
    h.guide(&["engine-pinyin".into()]).unwrap();
    assert!(root.join(GUIDE).exists());
}

#[test]
fn what_a_toggle_set_is_there_for_the_next_engine() {
    let root = scratch("home-toggle");
    put_in(&root, &pack(TEXT_MIN_VERSION, b""));
    let mut h = home(&root);
    let pack = h.pack().unwrap();
    let on = |t: &Typist| t.toggles().unwrap().iter().map(|t| t.on).collect::<Vec<_>>();
    let mut t = h.open(&pack, 0, WAIT).unwrap();
    let marks = t.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap();
    t.toggle(marks.id).unwrap();
    h.keep(&t).unwrap();
    let now = on(&t);
    t.close(1_000).unwrap();
    let t = h.open(&pack, 0, WAIT).unwrap();
    assert_eq!(on(&t), now);
}

#[test]
fn a_second_engine_learns_in_memory_until_the_first_lets_go() {
    let root = scratch("home-two");
    put_in(&root, &pack(TEXT_MIN_VERSION, b""));
    let mut h = home(&root);
    let pack = h.pack().unwrap();
    let mut first = h.open(&pack, 0, WAIT).unwrap();
    let second = h.open(&pack, 0, Duration::ZERO).unwrap();
    assert!(!second.keeps() && !h.learning_free());
    first.close(1_000).unwrap();
    assert!(h.learning_free());
    assert!(h.open(&pack, 0, WAIT).unwrap().keeps());
}

const CHILD: &str = "YOUMO_KILLED_AT";

// two characters picked apart, twice: a word of the user's own, another each `round`
fn make_a_word(t: &mut Typist, round: usize) {
    for _ in 0..2 {
        "women".chars().for_each(|c| drop(t.hardware_key(c as i32, 0, false, true).unwrap()));
        for nth in [round, round / 3] {
            let all = t.candidates(0, 200).unwrap();
            let lone: Vec<_> = (0..).zip(&all).filter(|(_, c)| c.chars().count() == 1).collect();
            if let Some((at, text)) = lone.get(nth % lone.len().max(1)) {
                t.pick_at(*at, text, true).unwrap();
            }
        }
        t.reset().unwrap();
    }
}

// Run by the test below in a process of its own; on its own there is nothing to do.
#[test]
fn types_until_it_is_killed() {
    let Some(root) = std::env::var_os(CHILD) else { return };
    let mut h = home(Path::new(&root));
    let pack = h.pack().unwrap();
    let mut typist = h.open(&pack, 0, WAIT).unwrap();
    for round in 0..10_000 {
        make_a_word(&mut typist, round);
        typist.hardware_key('.' as i32, youmo_host::key::KeyStates::CTRL, false, true).unwrap();
        h.keep(&typist).unwrap();
        println!("round {round}");
    }
}

#[test]
fn killed_at_any_moment_the_learning_opens_and_never_shrinks() {
    let root = scratch("home-killed");
    put_in(&root, &pack(TEXT_MIN_VERSION, b""));
    let mut known = Vec::new();
    for kill in 0..12 {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "home::tests::types_until_it_is_killed", "--nocapture"])
            .env(CHILD, &root)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let typing = |l: &str| l.contains("round ");
        assert!(lines.by_ref().map_while(Result::ok).any(|l| typing(&l)), "{:?}", child.wait());
        std::thread::sleep(Duration::from_micros(kill * 2_700));
        child.kill().unwrap();
        child.wait().unwrap();
        let mut h = home(&root);
        let pack = h.pack().unwrap();
        let mut t = h.open(&pack, 0, WAIT).unwrap();
        assert!(t.keeps() && !t.take_kept_aside(), "kill {kill}");
        let words: Vec<_> = t.learned_words().unwrap().into_iter().map(|w| w.text).collect();
        assert!(known.iter().all(|w| words.contains(w)), "kill {kill}: {known:?} then {words:?}");
        known = words;
        assert!(t.close(5_000).unwrap());
    }
    assert!(known.len() > 2, "{known:?}");
}
