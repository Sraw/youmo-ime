use super::*;
use crate::system::Computer;
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use youmo_kept::phrases::QuickPhrase;
use youmo_os_file::testing::set_mode;
use youmo_pack::built::{TEXT_FORMAT, TEXT_MIN_VERSION, requirements};
use youmo_pack::manifest::hex;
use youmo_pack::testing::{scratch, stored_zip, test_seed};

const WAIT: Duration = Duration::from_secs(5);

pub(crate) fn checker() -> Checker {
    Checker::new(vec![SigningKey::from_bytes(&test_seed()).verifying_key().to_bytes()], requirements()).unwrap()
}

/// A signed voice pack, of what its engine cannot read.
pub(crate) fn voice_pack(engine: &str, version: i32, format: i32, more: &[u8]) -> Vec<u8> {
    let file = ("voice/model.onnx", more);
    let manifest = format!(
        r#"{{"pack":"voice","engine":"{engine}","version":{version},"format":{format},"key":"test","files":[{{"path":"{}","size":{},"sha256":"{}"}}]}}"#,
        file.0,
        more.len(),
        hex(&Sha256::digest(more))
    );
    let sig = SigningKey::from_bytes(&test_seed()).sign(manifest.as_bytes()).to_bytes();
    stored_zip(&[("manifest.json", manifest.as_bytes()), ("manifest.sig", &sig), file])
}

// a signed text pack; `more`: a file that only tells one from another
pub(crate) fn pack(version: i32, more: &[u8]) -> Vec<u8> {
    pack_by(test_seed(), version, more)
}

pub(crate) fn pack_by(seed: [u8; 32], version: i32, more: &[u8]) -> Vec<u8> {
    pack_of(seed, version, TEXT_FORMAT, more)
}

fn pack_of(seed: [u8; 32], version: i32, format: i32, more: &[u8]) -> Vec<u8> {
    pack_over("fixture.data", seed, version, format, more)
}

/// With the made-up characters of every group that `user/rare-levels.data` has the levels of.
pub(crate) fn rare_pack(version: i32) -> Vec<u8> {
    pack_over("user/rare-pinyin.data", test_seed(), version, TEXT_FORMAT, b"")
}

fn pack_over(data: &str, seed: [u8; 32], version: i32, format: i32, more: &[u8]) -> Vec<u8> {
    let data = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity").join(data)).unwrap();
    let files = [("engine/pinyin.data", data.as_slice()), ("engine/english.data", more)];
    let list: Vec<String> = files
        .iter()
        .map(|(n, b)| format!(r#"{{"path":"{n}","size":{},"sha256":"{}"}}"#, b.len(), hex(&Sha256::digest(b))))
        .collect();
    let manifest =
        format!(r#"{{"pack":"text","version":{version},"format":{format},"key":"test","files":[{}]}}"#, list.join(","));
    let sig = SigningKey::from_bytes(&seed).sign(manifest.as_bytes()).to_bytes();
    stored_zip(&[("manifest.json", manifest.as_bytes()), ("manifest.sig", &sig), files[0], files[1]])
}

fn home(root: &Path) -> Home {
    Home::new(Computer::Windows, root, &root.join("app"), checker()).unwrap()
}

fn put_in(root: &Path, bytes: &[u8]) {
    std::fs::create_dir_all(root.join("packs")).unwrap();
    std::fs::write(root.join("packs").join(packs::DROPPED), bytes).unwrap();
}

#[test]
fn a_pack_a_newer_version_left_says_so_where_none_opens() {
    let root = scratch("home-newer");
    let packs = root.join("packs");
    std::fs::create_dir_all(&packs).unwrap();
    assert!(home(&root).why_none().starts_with("还没有文字包"));
    std::fs::write(packs.join("text-0a.youmopack"), pack_of(test_seed(), TEXT_MIN_VERSION, TEXT_FORMAT + 1, b""))
        .unwrap();
    std::fs::write(packs.join("current"), "text-0a.youmopack").unwrap();
    assert!(home(&root).why_none().contains("更新版本"), "{}", home(&root).why_none());
}

// In the place of a pack an engine has open, as one put in goes there: Windows lets nobody write into it.
fn over(pack: &Path, bytes: &[u8]) {
    let new = pack.with_extension("new");
    std::fs::write(&new, bytes).unwrap();
    rename(new, pack).unwrap();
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
    let name = first.file_name().unwrap().to_str().unwrap();
    std::fs::write(root.join("packs/current"), name).unwrap();
    over(&first, b"a photo");
    for said in [home(&root).pack().unwrap_err(), home(&root).open(&first, 0, WAIT).err().unwrap()] {
        assert!(said.contains(name) && !said.contains(root.to_str().unwrap()), "{said}");
    }
}

#[test]
fn where_the_shared_pack_does_not_open_the_users_own_does_and_is_left_alone() {
    let root = scratch("home-shared");
    put_in(&root, &pack(TEXT_MIN_VERSION + 1, b"own"));
    let mut h = home(&root);
    let own = h.pack().unwrap();
    h.open(&own, 0, WAIT).unwrap().close(1_000).unwrap();
    let kept = names(&root);
    let shared = root.join("text-00aa.youmopack");
    std::fs::write(&shared, pack(TEXT_MIN_VERSION + 1, b"shared")).unwrap();
    h.shared = Some(shared.clone());
    assert_eq!(h.pack().unwrap(), shared, "one as new");
    h.start(0, WAIT).unwrap().close(1_000).unwrap();
    assert_eq!(names(&root), kept);
    over(&shared, b"a photo");
    assert_eq!(h.pack().unwrap(), own);
    // named by nothing that reads, nothing here is known to be of no use
    over(&shared, &pack(TEXT_MIN_VERSION + 2, b"shared"));
    std::fs::write(root.join("packs/current"), "a photo").unwrap();
    h.start(0, WAIT).unwrap().close(1_000).unwrap();
    assert_eq!(names(&root), kept);
    // nor by a name that does not read now
    std::fs::write(root.join("packs/current"), b"\xff\xfe").unwrap();
    h.start(0, WAIT).unwrap().close(1_000).unwrap();
    assert_eq!(names(&root), kept);
    // one put in then is used, and the one there before stays till it is known to be none
    put_in(&root, &pack(TEXT_MIN_VERSION + 3, b"third"));
    let third = h.dropped().unwrap()().unwrap();
    h.open(&third, 0, WAIT).unwrap().close(1_000).unwrap();
    assert!(own.is_file() && third.is_file(), "{:?}", names(&root));
    h.open(&third, 0, WAIT).unwrap().close(1_000).unwrap();
    assert!(!own.is_file() && third.is_file(), "{:?}", names(&root));
}

#[test]
fn a_pack_put_in_that_is_as_new_as_the_shared_one_is_used_after_a_restart_too() {
    let root = scratch("home-as-new");
    let mut h = home(&root);
    let shared = root.join("text-00aa.youmopack");
    std::fs::write(&shared, pack(TEXT_MIN_VERSION + 1, b"shared")).unwrap();
    h.shared = Some(shared.clone());
    h.start(0, WAIT).unwrap().close(1_000).unwrap();
    // of another length: two written within one tick of the clock are told apart by that alone
    put_in(&root, &pack(TEXT_MIN_VERSION, b"an old one"));
    assert!(h.dropped().unwrap()().unwrap_err().contains("older"));
    put_in(&root, &pack(TEXT_MIN_VERSION + 1, b"own"));
    let own = h.dropped().unwrap()().unwrap();
    h.open(&own, 0, WAIT).unwrap().close(1_000).unwrap();
    let mut again = home(&root);
    again.shared = Some(shared);
    assert_eq!(again.pack().unwrap(), own);
}

#[test]
fn a_pack_in_use_that_is_damaged_gives_way_to_one_put_in() {
    let root = scratch("home-damaged");
    let version = TEXT_MIN_VERSION + 2;
    for put in [pack(version + 1, b"newer"), pack(version, b"one"), pack(version - 1, b"older")] {
        let _ = std::fs::remove_dir_all(root.join("packs"));
        put_in(&root, &pack(version, b"one"));
        let mut h = home(&root);
        h.start(0, WAIT).unwrap().close(1_000).unwrap();
        let current = h.pack().unwrap();
        let mut bytes = std::fs::read(&current).unwrap();
        let head = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")).unwrap();
        let at = bytes.windows(64).position(|w| w == &head[..64]).unwrap();
        bytes[at..at + 4_096].fill(0);
        over(&current, &bytes);
        assert!(home(&root).start(0, WAIT).is_err(), "nothing else to open");
        assert_eq!(h.pack().unwrap(), current, "it may open the next time");
        put_in(&root, &put);
        let mut h = home(&root);
        h.start(0, WAIT).unwrap().close(1_000).unwrap();
        assert!(h.dropped().is_none() && names(&root).len() == 2, "{:?}", names(&root));
        home(&root).start(0, WAIT).unwrap().close(1_000).unwrap();
    }
}

#[test]
fn the_pack_an_engine_types_on_may_be_put_in_again() {
    let root = scratch("home-again");
    let one = pack(TEXT_MIN_VERSION, b"one");
    put_in(&root, &one);
    let mut h = home(&root);
    let mut t = h.start(0, WAIT).unwrap();
    let current = h.pack().unwrap();
    put_in(&root, &one);
    assert_eq!(h.dropped().unwrap()().unwrap(), current);
    t.hardware_key('n' as i32, 0, false, true).unwrap();
    assert_eq!(t.shown_now().preedit, "n");
    t.close(1_000).unwrap();
    home(&root).start(0, WAIT).unwrap().close(1_000).unwrap();
}

#[test]
fn a_pack_put_in_while_another_is_opened_is_looked_at_too() {
    let root = scratch("home-third");
    put_in(&root, &pack(TEXT_MIN_VERSION + 1, b"one"));
    let mut h = home(&root);
    h.start(0, WAIT).unwrap().close(1_000).unwrap();
    put_in(&root, &pack(TEXT_MIN_VERSION + 2, b"two"));
    let second = h.dropped().unwrap()().unwrap();
    put_in(&root, &pack(TEXT_MIN_VERSION + 3, b"the third"));
    h.open(&second, 0, WAIT).unwrap().close(1_000).unwrap();
    let third = h.dropped().unwrap()().unwrap();
    // and one put in while no engine ran
    let mut h = home(&root);
    h.start(0, WAIT).unwrap().close(1_000).unwrap();
    assert_eq!(h.dropped().unwrap()().unwrap(), third);
}

#[test]
fn a_learning_that_cannot_be_written_is_not_opened_again_and_again() {
    let root = scratch("home-unwritable");
    put_in(&root, &pack(TEXT_MIN_VERSION, b""));
    let mut h = home(&root);
    std::fs::remove_dir(root.join("engine")).unwrap();
    std::fs::write(root.join("engine"), "").unwrap();
    let mut opened = 0;
    let mut t = h.start(0, WAIT).unwrap();
    let start = Instant::now();
    for second in 0..=600 {
        if h.learning_back(start + Duration::from_secs(second)) {
            t.close(1_000).unwrap();
            t = h.start(0, WAIT).unwrap();
            assert!(!t.keeps());
            opened += 1;
        }
    }
    assert_eq!(opened, 2, "at once, and 10 minutes after");
    t.hardware_key('n' as i32, 0, false, true).unwrap();
    assert_eq!(t.shown_now().preedit, "n");
    // once it can be written it is back
    std::fs::remove_file(root.join("engine")).unwrap();
    std::fs::create_dir(root.join("engine")).unwrap();
    assert!(h.learning_back(start + Duration::from_secs(1_200)));
    t.close(1_000).unwrap();
    let mut t = h.start(0, WAIT).unwrap();
    assert!(t.keeps());
    // and where another has it as the engine is next opened, and lets go before anyone looks
    t.close(1_000).unwrap();
    let mut other = home(&root).start(0, WAIT).unwrap();
    assert!(!h.start(0, Duration::ZERO).unwrap().keeps());
    other.close(1_000).unwrap();
    assert!(h.learning_back(start + Duration::from_secs(1_201)));
}

#[test]
fn a_file_not_written_whole_leaves_no_half_of_it() {
    let root = scratch("home-half");
    std::fs::create_dir_all(&root).unwrap();
    let new = root.join("a.new");
    let half = |mut file: fs::File| {
        file.write_all(b"half")?;
        Err(ErrorKind::StorageFull.into())
    };
    assert!(write_by(&new, half).is_err() && !new.exists());
    write_new(&new, "whole").unwrap();
    assert_eq!(std::fs::read_to_string(&new).unwrap(), "whole");
}

#[cfg(unix)]
#[test]
fn nothing_the_home_writes_goes_through_a_link() {
    let root = scratch("home-links");
    put_in(&root, &pack(TEXT_MIN_VERSION, b"one"));
    let elsewhere = root.join("elsewhere");
    std::fs::write(&elsewhere, "kept").unwrap();
    for name in ["settings.json.new", "packs/current.new", "packs/text.part", "host-config/conf/punctuation.conf.new"] {
        let link = root.join(name);
        std::fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(&elsewhere, &link).unwrap();
    }
    let mut h = home(&root);
    let mut t = h.start(0, WAIT).unwrap();
    h.store(&Map::new()).unwrap();
    t.flip(youmo_board::toolbar::Button::Punctuation).unwrap();
    h.keep(&t, Instant::now()).unwrap();
    t.close(1_000).unwrap();
    assert!(root.join("host-config/conf/punctuation.conf").exists());
    assert_eq!(std::fs::read_to_string(&elsewhere).unwrap(), "kept");
}

#[test]
fn a_pack_in_use_opens_where_its_name_cannot_be_written_again() {
    let root = scratch("home-packs-unwritable");
    put_in(&root, &pack(TEXT_MIN_VERSION, b"one"));
    home(&root).start(0, WAIT).unwrap().close(1_000).unwrap();
    std::fs::create_dir(root.join("packs/current.new")).unwrap();
    let mut h = home(&root);
    let mut t = h.start(0, WAIT).unwrap();
    assert!(t.keeps());
    // another one's name has to be written: it is refused, and the one in use opens again
    put_in(&root, &pack(TEXT_MIN_VERSION + 1, b"two"));
    let other = h.dropped().unwrap()().unwrap();
    t.close(1_000).unwrap();
    assert!(h.open(&other, 0, WAIT).is_err());
    h.start(0, WAIT).unwrap().close(1_000).unwrap();
}

#[test]
fn a_toggle_that_could_not_be_written_is_written_later() {
    let root = scratch("home-unkept");
    put_in(&root, &pack(TEXT_MIN_VERSION, b""));
    let mut h = home(&root);
    let mut t = h.start(0, WAIT).unwrap();
    // a file where its folder would be
    let conf = root.join("host-config/conf");
    let _ = std::fs::remove_dir_all(&conf);
    std::fs::write(&conf, "").unwrap();
    let marks = t.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap();
    t.toggle(marks.id).unwrap();
    let start = Instant::now();
    assert!(h.keep(&t, start).is_err());
    std::fs::remove_file(&conf).unwrap();
    h.keep(&t, start + Duration::from_secs(1)).unwrap();
    assert!(!conf.exists(), "not with every key");
    h.keep(&t, start + Duration::from_secs(10)).unwrap();
    assert!(conf.exists());
    t.close(1_000).unwrap();
    let t = h.start(0, WAIT).unwrap();
    assert_ne!(t.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap().on, marks.on);
}

#[test]
fn quick_phrases_and_toggles_that_did_not_read_at_the_open_are_told_once_they_do_less_and_less_often() {
    let root = scratch("home-late");
    put_in(&root, &pack(TEXT_MIN_VERSION, b""));
    let mut h = home(&root);
    let phrase = QuickPhrase { key: "dz".into(), content: "长安街一号".into(), ..QuickPhrase::default() };
    assert!(h.phrases().put(None, phrase, 1).unwrap());
    let files = [root.join("host-data/data/quickphrase.d/mine.mb"), root.join("host-config/conf/punctuation.conf")];
    std::fs::create_dir_all(files[1].parent().unwrap()).unwrap();
    std::fs::write(&files[1], "Enabled=False\n").unwrap();
    files.iter().for_each(|f| set_mode(f, 0o000));
    let mut t = h.start(0, WAIT).unwrap();
    let marks = |t: &Typist| t.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap().on;
    let phrases = |t: &mut Typist| {
        let all = t.quick_phrase(true).unwrap().candidates;
        t.reset().unwrap();
        all.iter().any(|c| c == "长安街一号")
    };
    assert!(marks(&t) && !phrases(&mut t));
    let mut now = Instant::now();
    let mut waits = Vec::new();
    for _ in 0..8 {
        let left = h.follows_in(now, true).unwrap();
        waits.push(left.as_secs_f32().ceil() as u32);
        now += left;
        let _ = h.follow(&t, now);
    }
    assert_eq!(waits, [2, 4, 8, 15, 30, 60, 60, 60]);
    assert!(!h.cannot_keep(now), "nothing the user did is lost");
    assert_eq!(h.follows_in(now, false), None, "amid a word there is nothing to wake for");
    // one of them alone
    set_mode(&files[0], 0o600);
    h.follow(&t, now + Duration::from_secs(59)).unwrap();
    assert!(!phrases(&mut t), "not yet");
    now += Duration::from_secs(60);
    h.follow(&t, now).unwrap();
    assert!(marks(&t) && phrases(&mut t));
    set_mode(&files[1], 0o600);
    now += h.follows_in(now, true).unwrap();
    h.follow(&t, now).unwrap();
    assert!(!marks(&t) && phrases(&mut t));
    assert_eq!(h.follows_in(now, true), None);
}

#[test]
fn the_user_is_to_know_of_a_toggle_no_file_takes_for_a_while_till_it_does() {
    let root = scratch("home-cannot");
    put_in(&root, &pack(TEXT_MIN_VERSION, b""));
    let mut h = home(&root);
    let mut t = h.start(0, WAIT).unwrap();
    // a folder in its place
    let conf = root.join("host-config/conf/punctuation.conf");
    std::fs::create_dir_all(&conf).unwrap();
    let marks = t.toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap();
    t.toggle(marks.id).unwrap();
    let start = Instant::now();
    assert!(h.keep(&t, start).is_err());
    for _ in 0..6 {
        t.toggle(marks.id).unwrap();
        assert!(h.keep(&t, start).is_err());
    }
    assert_eq!(h.follows_in(start, false), Some(Duration::from_secs(2)), "however often it was turned");
    assert!(!h.cannot_keep(start + Duration::from_secs(9)));
    let later = start + Duration::from_secs(10);
    assert!(h.follow(&t, later).is_err());
    assert!(h.cannot_keep(later));
    std::fs::remove_dir(&conf).unwrap();
    h.keep_last(Some(&t)).unwrap();
    h.follow(&t, later + Duration::from_secs(60)).unwrap();
    assert!(conf.is_file() && !h.cannot_keep(later + Duration::from_secs(60)));
}

// two terminals and two other programs, the user going from one to the next
#[test]
fn a_terminals_marks_and_the_others_are_as_last_turned_in_every_program_and_after_the_engine_starts_again() {
    use crate::{Desk, Shortcuts};
    use youmo_wire::PROTO;
    use youmo_wire::message::{Envelope, Field, Program, Request};
    const TERMINALS: [u32; 2] = [1, 2];
    const OTHERS: [u32; 2] = [3, 4];
    struct Computer {
        home: Home,
        desk: Desk,
        seq: u64,
    }
    impl Computer {
        fn starts(mut home: Home) -> Computer {
            let desk = Desk::new(home.start(0, WAIT).unwrap(), "0.8.1", false, Shortcuts::Shift).unwrap();
            let mut all = Computer { home, desk, seq: 0 };
            for c in TERMINALS.into_iter().chain(OTHERS) {
                all.say(c, Request::Hello { proto: PROTO, client: u64::from(c) + 10, version: String::new() });
                let program = if TERMINALS.contains(&c) { Program::Terminal } else { Program::Ordinary };
                all.desk.told_program(c, program);
            }
            all
        }
        fn say(&mut self, connection: u32, request: Request) {
            self.seq += 1;
            let e = Envelope { seq: self.seq, expires_ms: 1_000, request };
            self.desk.hear(connection, false, &e, 0, |c| c == connection);
            self.home.keep(self.desk.typist(), Instant::now()).unwrap();
        }
        fn enter(&mut self, connection: u32) -> bool {
            self.say(connection, Request::Focus { context: Some(1), field: Field::default() });
            self.desk.typist().toggles().unwrap().into_iter().find(|t| t.name == "punctuation").unwrap().on
        }
        fn turn(&mut self, connection: u32) {
            self.enter(connection);
            self.say(connection, Request::MenuPick { context: Some(1), id: "punctuation".into() });
        }
        fn all(&mut self) -> ([bool; 2], [bool; 2]) {
            (TERMINALS.map(|c| self.enter(c)), OTHERS.map(|c| self.enter(c)))
        }
        fn starts_again(self) -> Computer {
            self.desk.close();
            Computer::starts(self.home)
        }
    }
    let root = scratch("home-terminal-marks");
    put_in(&root, &pack(TEXT_MIN_VERSION, b""));
    let mut c = Computer::starts(home(&root));
    assert_eq!(c.all(), ([false; 2], [true; 2]), "half width in a terminal until turned");
    c.turn(1);
    assert_eq!(c.all(), ([true; 2], [true; 2]));
    c = c.starts_again();
    assert_eq!(c.all(), ([true; 2], [true; 2]));
    c.turn(4);
    assert_eq!(c.all(), ([true; 2], [false; 2]));
    c = c.starts_again();
    assert_eq!(c.all(), ([true; 2], [false; 2]));
    c.turn(2);
    c = c.starts_again();
    assert_eq!(c.all(), ([false; 2], [false; 2]), "and back");
}

#[test]
fn settings_are_read_as_they_change_and_a_first_file_is_made() {
    let root = scratch("home-settings");
    let mut h = home(&root);
    assert_eq!(h.settings(), Some(Ok(Settings { stand_in: false, ..Settings::default() })));
    assert_eq!(h.settings(), None);
    let path = root.join(SETTINGS);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), settings::first());
    std::fs::write(&path, r#"{"PageSize": 5}"#).unwrap();
    let options = [("Prediction", "False"), ("EnglishSuggest", "False"), ("PageSize", "5")];
    let options = options.map(|(key, value)| (key.to_owned(), value.to_owned()));
    assert_eq!(h.settings().unwrap().unwrap().options, options);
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
    h.keep(&t, Instant::now()).unwrap();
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
    assert!(!second.keeps() && !h.learning_back(Instant::now()));
    first.close(1_000).unwrap();
    // the child another test starts has a copy of the lock for the moment before it is its own program
    let until = Instant::now() + WAIT;
    while !h.learning_back(Instant::now()) {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(!h.learning_back(Instant::now()), "once");
    assert!(h.open(&pack, 0, WAIT).unwrap().keeps());
}

const CHILD: &str = "YOUMO_KILLED_AT";

// two characters picked apart, twice: a word of the user's own, another each `round`
pub(crate) fn make_a_word(t: &mut Typist, round: usize) {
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
        h.keep(&typist, Instant::now()).unwrap();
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
        // some rounds in, however slow the machine is
        let round = format!("round {}", kill / 2);
        let typing = |l: &str| l.contains(&round);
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
