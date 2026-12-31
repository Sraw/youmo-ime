//! Engines as processes of their own: this test program again, as [child] ([ENGINE] tells it the folder).
#![cfg(unix)]

use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::os::unix::net::UnixListener;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use youmo_desk::system::{Computer, Ended, Front, Setup, System};
use youmo_desk_socket::admin;
use youmo_desk_socket::dial::{Dialler, to_engine};
use youmo_desk_socket::doors::Numbers;
use youmo_desk_socket::folder::{ADMIN, TYPING};
use youmo_desk_socket::lock::DATA_LOCK;
use youmo_desk_socket::serve::{self, FAILED, LEFT, Sockets, TAKEN};
use youmo_desk_socket::stream::Socket;
use youmo_desk_socket::system::{free, now_ms, offset_ms};
use youmo_desk_socket::watch::Own;
use youmo_desk_socket::{inside, lock};
use youmo_pack::built::{TEXT_FORMAT, TEXT_MIN_VERSION, requirements};
use youmo_pack::manifest::hex;
use youmo_pack::shelf::Checker;
use youmo_pack::testing::{stored_zip, test_seed};
use youmo_scene::APP_VERSION;
use youmo_wire::link::{CALL_MS, FIRST_MS, Link, Pipe};
use youmo_wire::long;
use youmo_wire::message::{Answer, Field, Key, Program, Request, Shown};

const ENGINE: &str = "YOUMO_TEST_ENGINE";
const UID: &str = "YOUMO_TEST_UID";
// where [child] has its sockets, if not in the folder; that it types over none, as on macOS
const RUN: &str = "YOUMO_TEST_RUN";
const SILENT: &str = "YOUMO_TEST_SILENT";
// how many of its first starts panic
const STARTING: &str = "YOUMO_TEST_STARTING";
// where else it does: `key`, once at a key; `told`, as it is told of its end
const PANICS: &str = "YOUMO_TEST_PANICS";

fn panics(at: &str) -> bool {
    std::env::var(PANICS).is_ok_and(|all| all.split(',').any(|one| one == at))
}

// one that fits a frame, as `long` sends it
fn long_frame(message: &[u8]) -> Vec<u8> {
    [&(message.len() as u32 + 1).to_le_bytes()[..], &[0], message].concat()
}

struct Machine;

static AT_A_KEY: AtomicBool = AtomicBool::new(false);

impl System for Machine {
    fn now_ms(&self) -> u64 {
        now_ms()
    }
    fn front(&self) -> Front {
        static ONCE: AtomicBool = AtomicBool::new(false);
        assert!(!AT_A_KEY.load(Ordering::Acquire) || ONCE.swap(true, Ordering::AcqRel), "a key");
        Front::Whoever
    }
    fn program(&self, _: u32) -> Result<Program, String> {
        Ok(Program::Unknown)
    }
    fn dark(&self) -> bool {
        static STARTS: AtomicU32 = AtomicU32::new(0);
        let most = std::env::var(STARTING).map_or(0, |n| n.parse().unwrap());
        assert!(STARTS.fetch_add(1, Ordering::AcqRel) >= most, "a start");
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
    fn ended(&self, code: i32, why: Ended) {
        eprintln!("ended {code} {why:?}");
        assert!(!panics("told"), "told");
    }
    fn note(&self, line: String) {
        eprintln!("{line}");
    }
}

fn setup(data: PathBuf) -> Setup {
    let checker =
        Checker::new(vec![SigningKey::from_bytes(&test_seed()).verifying_key().to_bytes()], requirements()).unwrap();
    Setup { computer: Computer::Linux, data, app: PathBuf::new(), shared: None, checker }
}

/// The engine, where [ENGINE] says so; else nothing.
#[test]
fn child() {
    let Some(root) = std::env::var_os(ENGINE).map(PathBuf::from) else { return };
    let own = Own::new().unwrap();
    let (to, heard) = channel();
    let run = std::env::var_os(RUN).map_or_else(|| root.join("run"), PathBuf::from);
    let sockets = Sockets { run, typing: std::env::var_os(SILENT).is_none() };
    let numbers = Numbers::default();
    if !sockets.typing {
        // the shell of this process, which must not be held by an engine that is not there
        let mut shell = Shell::new(inside::to_engine(to.clone(), numbers.clone()));
        std::thread::spawn(move || {
            let up = shell.up(lock::WAIT + Duration::from_secs(3));
            eprintln!("typed {}", up && shell.press('n').is_some());
            if panics("key") {
                AT_A_KEY.store(true, Ordering::Release);
                let lost = shell.press('i').is_none();
                let up = shell.up(Duration::from_secs(10));
                eprintln!("lost {lost}, again {}", up && shell.typed("ha").preedit.replace([' ', '\''], "") == "ha");
            }
        });
    }
    serve::serve(&Machine, setup(root.join("data")), &sockets, own, &numbers, &to, &heard)
}

/// Another user, where [UID] says so, tries the sockets of the folder it is given.
#[test]
fn other_user() {
    let Some(root) = std::env::var_os(UID).map(PathBuf::from).filter(|r| r.is_absolute()) else { return };
    for name in [TYPING, ADMIN] {
        // past the look at the folder, which would keep this user from trying
        let mut stream = std::os::unix::net::UnixStream::connect(root.join("run").join(name)).unwrap();
        stream.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        let hello = br#"{"do":"hello"}"#;
        let frame = long_frame(hello);
        let _ = io::Write::write_all(&mut stream, &frame);
        let read = io::Read::read(&mut stream, &mut [0; 64]);
        assert!(matches!(&read, Ok(0)) || read.is_err_and(|e| e.kind() == io::ErrorKind::ConnectionReset), "{name}");
    }
}

// a folder with the text pack put in, and the program there
struct Place(tempfile::TempDir);

impl Place {
    fn new() -> Place {
        // macOS's own temporary folder is too long a path for a socket
        let dir = tempfile::Builder::new().prefix("youmo-").tempdir_in("/tmp").unwrap();
        let packs = dir.path().join("data/packs");
        std::fs::create_dir_all(&packs).unwrap();
        std::fs::write(packs.join(youmo_desk::packs::DROPPED), pack()).unwrap();
        let place = Place(dir);
        place.install();
        place
    }

    fn root(&self) -> &Path {
        self.0.path()
    }

    fn run(&self) -> PathBuf {
        self.root().join("run")
    }

    fn data_dir(&self) -> PathBuf {
        self.root().join("data")
    }

    // the program file, as a package puts it: another file under the same name. Written by a process of its own: what
    // another test starts meanwhile would hold a file open for writing here, and such a one is not run (ETXTBSY)
    fn install(&self) {
        let new = self.root().join("engine.new");
        assert!(Command::new("cp").arg(std::env::current_exe().unwrap()).arg(&new).status().unwrap().success());
        std::fs::rename(new, self.root().join("engine")).unwrap();
    }

    fn command(&self) -> Command {
        let mut c = Command::new(self.root().join("engine"));
        c.args(["--exact", "child", "--nocapture"]).env(ENGINE, self.root());
        c.stdout(Stdio::null()).stderr(Stdio::null()).stdin(Stdio::null());
        c
    }

    fn start(&self) -> Engine {
        Engine(self.command().spawn().unwrap())
    }

    // everything below the data folder, byte for byte
    fn data(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        fn below(dir: &Path, all: &mut BTreeMap<PathBuf, Vec<u8>>) {
            for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap) {
                if e.path().is_dir() {
                    below(&e.path(), all)
                } else {
                    drop(all.insert(e.path(), std::fs::read(e.path()).unwrap()))
                }
            }
        }
        let mut all = BTreeMap::new();
        below(&self.root().join("data"), &mut all);
        all
    }

    fn shell(&self) -> Shell<Socket> {
        Shell::new(to_engine(self.run(), self.data_dir(), || {}))
    }
}

struct Engine(Child);

impl Engine {
    fn ended(&mut self, most: Duration) -> Option<ExitStatus> {
        let start = Instant::now();
        loop {
            match self.0.try_wait().unwrap() {
                Some(status) => return Some(status),
                None if start.elapsed() > most => return None,
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    fn signal(&self, signal: i32) {
        // SAFETY: a child of this process, not yet waited for.
        assert_eq!(unsafe { libc::kill(self.0.id() as i32, signal) }, 0);
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn pack() -> Vec<u8> {
    let data = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")).unwrap();
    let files = [("engine/pinyin.data", data.as_slice()), ("engine/english.data", b"")];
    let of = |(n, b): &(&str, &[u8])| {
        format!(r#"{{"path":"{n}","size":{},"sha256":"{}"}}"#, b.len(), hex(&Sha256::digest(b)))
    };
    let list = files.iter().map(of).collect::<Vec<_>>().join(",");
    let manifest = format!(
        r#"{{"pack":"text","version":{TEXT_MIN_VERSION},"format":{TEXT_FORMAT},"key":"test","files":[{list}]}}"#
    );
    let sig = SigningKey::from_bytes(&test_seed()).sign(manifest.as_bytes()).to_bytes();
    stored_zip(&[("manifest.json", manifest.as_bytes()), ("manifest.sig", &sig), files[0], files[1]])
}

struct Shell<P: Pipe + Send + 'static> {
    link: Link<Dialler<P>>,
    time: i64,
    // calls the engine did not answer in time
    late: u32,
}

impl<P: Pipe + Send + 'static> Shell<P> {
    fn new(connect: impl Fn() -> Option<P> + Send + Sync + 'static) -> Shell<P> {
        static CLIENTS: Mutex<u64> = Mutex::new(0);
        let mut last = CLIENTS.lock().unwrap();
        *last += 1;
        Shell {
            link: Link::new(Dialler::new(u64::from(std::process::id()) << 32 | *last, "shell", connect)),
            time: 0,
            late: 0,
        }
    }

    // up, within `most`, and in an ordinary field
    fn up(&mut self, most: Duration) -> bool {
        let start = Instant::now();
        while start.elapsed() < most {
            self.link.settle();
            if self.link.is_up() {
                let field = Field { program: Program::Ordinary, ..Field::default() };
                if self.link.call(Request::Focus { context: Some(1), field }).is_some() {
                    return true;
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    // None: the key is the program's
    fn press(&mut self, c: char) -> Option<Shown> {
        self.time += 20;
        let key = Key { sym: c as i32, time_ms: self.time, ..Key::default() };
        let reply = self.link.call(Request::Key { context: 1, key })?;
        self.link.call(Request::Key { context: 1, key: Key { up: true, ..key } })?;
        match reply.answer {
            Answer::Shown(shown) => Some(shown),
            other => panic!("{other:?}"),
        }
    }

    // with nothing typed before it
    fn typed(&mut self, text: &str) -> Shown {
        loop {
            let mut start = Instant::now();
            let shown = text.chars().try_fold(Shown::default(), |_, c| {
                start = Instant::now();
                self.press(c)
            });
            match shown {
                Some(shown) => return shown,
                None => self.stood_still(start),
            }
            self.cleared();
        }
    }

    // A busy machine may stand still for longer than a call waits, and what was asked is asked again; one let go of
    // sooner is a fault, and so is an engine that keeps being late.
    fn stood_still(&mut self, since: Instant) {
        let took = since.elapsed();
        assert!(took >= Duration::from_millis(CALL_MS / 2), "let go after {took:?}");
        self.late += 1;
        assert!(self.late <= 3, "late once more, after {took:?}");
        // past what the harness keeps of a test that passes
        let _ = writeln!(io::stderr(), "no answer in {took:?}: asked again");
        assert!(self.up(UP));
    }

    fn cleared(&mut self) {
        loop {
            let start = Instant::now();
            if self.link.call(Request::Reset { context: 1 }).is_some() {
                return;
            }
            self.stood_still(start);
        }
    }

    fn place_of(&mut self, word: &str) -> Option<usize> {
        let at = self.typed("ni").candidates.iter().position(|c| c.text == word);
        self.cleared();
        at
    }

    // the word that is third for `ni`, picked four times
    fn teach(&mut self) -> String {
        let word = self.typed("ni").candidates[2].text.clone();
        self.cleared();
        let mut picked = 0;
        while picked < 4 {
            let at = self.typed("ni").candidates.iter().position(|c| c.text == word).unwrap();
            let start = Instant::now();
            match self.press(char::from(b'1' + at as u8)) {
                Some(_) => picked += 1,
                None => {
                    self.stood_still(start);
                    self.cleared();
                }
            }
        }
        word
    }
}

const UP: Duration = Duration::from_secs(20);

#[test]
fn of_five_engines_started_at_once_one_stays_and_its_sockets_answer() {
    let place = Place::new();
    let mut all: Vec<Engine> = (0..5).map(|_| place.start()).collect();
    let start = Instant::now();
    let mut ended = Vec::new();
    while start.elapsed() < lock::WAIT + UP && ended.len() < 4 {
        all.retain_mut(|e| {
            e.0.try_wait().unwrap().is_none_or(|status| {
                ended.push(status.code());
                false
            })
        });
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!((ended, all.len()), (vec![Some(TAKEN); 4], 1));
    let mut shell = place.shell();
    assert!(shell.up(UP) && !shell.typed("ni").candidates.is_empty());
}

#[test]
fn an_engine_whose_folder_is_taken_leaves_in_time_with_every_file_as_it_was() {
    let place = Place::new();
    let mut first = place.start();
    assert!(place.shell().up(UP));
    first.0.kill().unwrap();
    first.0.wait().unwrap();
    let held = lock::take(&place.root().join("data").join(DATA_LOCK), Duration::ZERO).unwrap();
    assert!(matches!(held, lock::Lock::Held(_)));
    let before = place.data();
    let start = Instant::now();
    let mut second = place.start();
    assert_eq!(second.ended(Duration::from_secs(11) + UP).unwrap().code(), Some(TAKEN));
    assert!((10..12).contains(&start.elapsed().as_secs()), "{:?}", start.elapsed());
    assert!(place.data() == before);
    drop(held);
    let mut third = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP));
    let word = shell.teach();
    // a pick is answered before it is written, and nothing waits for that where the engine is killed
    let log = place.data_dir().join("engine/learn.log");
    let picks = || std::fs::read(&log).unwrap().windows(word.len()).filter(|w| *w == word.as_bytes()).count();
    let start = Instant::now();
    while picks() < 4 {
        assert!(start.elapsed() < UP, "{} written", picks());
        std::thread::sleep(Duration::from_millis(20));
    }
    third.signal(libc::SIGKILL);
    third.0.wait().unwrap();
    let _fourth = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP) && shell.place_of(&word).is_some_and(|at| at < 2), "{word}");
}

#[test]
fn a_program_replaced_is_left_within_ten_seconds_what_was_learned_written() {
    let place = Place::new();
    let mut engine = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP));
    // five looks at its file
    assert!(engine.ended(Duration::from_secs(15)).is_none());
    let word = shell.teach();
    place.install();
    let left = engine.ended(Duration::from_secs(10)).expect("left");
    assert_eq!(left.code(), Some(LEFT));
    let _next = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP) && shell.place_of(&word).is_some_and(|at| at < 2), "{word}");
}

// a shell of the next protocol, for as long as the engine is `old`
struct Newer(Socket, Arc<AtomicBool>);

impl Pipe for Newer {
    fn send(&mut self, frame: &[u8], wait_ms: u64) -> Option<()> {
        let mut frame = frame.to_vec();
        // Hello: length, seq, deadline, the message's number, then the protocol
        if self.1.load(Ordering::Acquire) && frame[20] == 0 {
            frame[21] += 1;
        }
        self.0.send(&frame, wait_ms)
    }
    fn receive(&mut self, wait_ms: u64) -> Option<Vec<u8>> {
        self.0.receive(wait_ms)
    }
}

#[test]
fn a_newer_shell_types_within_ten_seconds_of_the_engine_being_replaced() {
    let place = Place::new();
    let mut engine = place.start();
    assert!(place.shell().up(UP));
    let old = Arc::new(AtomicBool::new(true));
    let next: Arc<Mutex<Option<Engine>>> = Arc::default();
    let start = {
        let (old, next, command) = (old.clone(), next.clone(), Mutex::new(place.command()));
        move || {
            let mut there = next.lock().unwrap();
            if there.is_none() {
                old.store(false, Ordering::Release);
                *there = Some(Engine(command.lock().unwrap().spawn().unwrap()));
            }
        }
    };
    let connect = to_engine(place.run(), place.data_dir(), start);
    let mut shell = Shell::new(move || Some(Newer(connect()?, old.clone())));
    assert!(!shell.up(Duration::from_secs(4)), "refused");
    assert!(engine.ended(Duration::ZERO).is_none() && next.lock().unwrap().is_none(), "it is nobody's to end");
    place.install();
    assert!(shell.up(Duration::from_secs(10)) && !shell.typed("ni").candidates.is_empty());
}

#[test]
fn an_engine_whose_sockets_are_gone_leaves_what_was_learned_written_and_another_is_typed_with() {
    let place = Place::new();
    let mut engine = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP));
    let word = shell.teach();
    // as a login manager does once the user's last session is over
    std::fs::remove_dir_all(place.run()).unwrap();
    assert_eq!(engine.ended(Duration::from_secs(8)).expect("left").code(), Some(LEFT));
    let mut next = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP) && shell.place_of(&word).is_some_and(|at| at < 2), "{word}");
    // and where another's stand in their place
    std::fs::remove_file(place.run().join(ADMIN)).unwrap();
    let _other = UnixListener::bind(place.run().join(ADMIN)).unwrap();
    assert_eq!(next.ended(Duration::from_secs(8)).expect("left").code(), Some(LEFT));
}

#[test]
fn a_session_with_sockets_of_its_own_types_with_the_engine_the_user_has() {
    let place = Place::new();
    let mut c = place.command();
    c.env(RUN, place.root().join("other"));
    let mut engine = Engine(c.spawn().unwrap());
    let mut there = Shell::new(to_engine(place.root().join("other"), place.data_dir(), || {}));
    assert!(there.up(UP));
    let start = || panic!("there is one");
    let mut here = Shell::new(to_engine(place.run(), place.data_dir(), start));
    assert!(here.up(UP) && !here.typed("ni").candidates.is_empty());
    let own = Own::new().unwrap();
    let start = || panic!("there is one");
    assert!(admin::connect(&place.run(), &place.data_dir(), APP_VERSION, &own, start).is_ok());
    // what is told is where to look, and no reason to trust what is there
    let told = place.data_dir().join("run.path");
    for bad in ["other", "/", ""] {
        std::fs::write(&told, bad).unwrap();
        assert!(Socket::reach(&place.run(), &place.data_dir(), TYPING).is_err(), "{bad}");
    }
    assert!(engine.ended(Duration::ZERO).is_none());
}

#[test]
fn an_engine_asked_to_leave_has_its_time_to_whatever_the_wait_for_it_was() {
    let place = Place::new();
    let engine: Mutex<Option<Engine>> = Mutex::default();
    let (from, up) = (Instant::now(), Cell::new(None));
    // its process runs with no engine yet, then with one of another version, then with none again
    let start = || {
        let mut engine = engine.lock().unwrap();
        if engine.is_none() && from.elapsed() > Duration::from_millis(1_500) {
            *engine = Some(place.start());
            up.set(Some(Instant::now()));
        }
        admin::Start::Runs
    };
    let own = Own::new().unwrap();
    let fault = admin::connect(&place.run(), &place.data_dir(), "another", &own, start).err();
    assert_eq!(fault, Some(admin::Fault::Mute));
    assert!(up.get().unwrap().elapsed() > Duration::from_secs(3), "{:?}", up.get().unwrap().elapsed());
}

#[test]
fn the_folder_is_shut_to_others_before_anything_is_kept_there() {
    use std::os::unix::fs::PermissionsExt;
    let place = Place::new();
    let mode = |mode| std::fs::set_permissions(place.data_dir(), std::fs::Permissions::from_mode(mode)).unwrap();
    mode(0o755);
    let _engine = place.start();
    assert!(place.shell().up(UP));
    assert_eq!(std::fs::metadata(place.data_dir()).unwrap().permissions().mode() & 0o777, 0o700);
}

#[test]
fn a_lock_that_cannot_be_had_in_a_folder_that_can_be_written_ends_the_engine() {
    // a folder in the lock's place, which not even root opens to write
    for lock in ["data/data.lock", "run/run.lock"] {
        let place = Place::new();
        std::fs::create_dir_all(place.root().join(lock)).unwrap();
        let before = place.data();
        let mut engine = Engine(place.command().stderr(Stdio::piped()).spawn().unwrap());
        assert_eq!(engine.ended(UP).expect(lock).code(), Some(FAILED), "{lock}");
        let log = io::read_to_string(engine.0.stderr.take().unwrap()).unwrap();
        assert!(log.contains("ended 1"), "{log}");
        // the user's name is in the path
        assert!(!log.is_empty() && !log.contains(place.root().to_str().unwrap()), "{log}");
        let mut after = place.data();
        after.remove(&place.data_dir().join(DATA_LOCK));
        assert!(after == before, "{lock}");
    }
}

// the shell's process, and what it has said once `what` is among it
fn with_a_shell(place: &Place, env: &[(&str, &str)]) -> (Engine, impl Fn(&str) -> String) {
    let log = place.root().join("log");
    let mut c = place.command();
    c.env(SILENT, "1").envs(env.iter().copied()).stderr(std::fs::File::create(&log).unwrap());
    let said = move |what: &str| {
        let start = Instant::now();
        loop {
            let said = std::fs::read_to_string(&log).unwrap();
            if said.contains(what) {
                return said;
            }
            assert!(start.elapsed() < lock::WAIT + UP, "not {what}: {said}");
            std::thread::sleep(Duration::from_millis(50));
        }
    };
    (Engine(c.spawn().unwrap()), said)
}

#[test]
fn a_shells_process_whose_engine_cannot_start_is_told_why_and_lives_on_until_it_is_replaced() {
    let lives_on = |bad: &str, code: i32, why: Ended| {
        let place = Place::new();
        let mut held = None;
        match bad {
            "" => held = Some(lock::take(&place.data_dir().join(DATA_LOCK), Duration::ZERO).unwrap()),
            "data" => {
                std::fs::remove_dir_all(place.data_dir()).unwrap();
                std::os::unix::fs::symlink("/", place.data_dir()).unwrap();
            }
            "panics" => {}
            lock => std::fs::create_dir_all(place.root().join(lock)).unwrap(),
        }
        // told of it, it panics as well
        let env: &[_] = if bad == "panics" { &[(STARTING, "2"), (PANICS, "told")] } else { &[] };
        let (mut engine, said) = with_a_shell(&place, env);
        said(&format!("ended {code} {why:?}"));
        said("typed false");
        assert!(engine.ended(Duration::ZERO).is_none(), "{bad}");
        place.install();
        assert_eq!(engine.ended(Duration::from_secs(10)).expect("left").code(), Some(LEFT), "{bad}");
        drop(held);
    };
    // SAFETY: no arguments.
    let root = unsafe { libc::geteuid() } == 0;
    std::thread::scope(|all| {
        for (bad, code, why) in [
            ("data/data.lock", FAILED, Ended::NoLock),
            ("run/run.lock", FAILED, Ended::NoLock),
            ("", TAKEN, Ended::Taken),
            ("panics", FAILED, Ended::Failed),
            ("data", FAILED, Ended::NotOurs),
        ] {
            if bad == "data" && root {
                eprintln!("not run: root has every folder");
                continue;
            }
            all.spawn(move || lives_on(bad, code, why));
        }
    });
}

#[test]
fn an_engine_in_the_shells_process_that_panics_early_is_started_once_again() {
    let place = Place::new();
    let (_engine, said) = with_a_shell(&place, &[(STARTING, "1")]);
    assert!(!said("typed true").contains("ended"));
    // and one that did at a key: the shell connects to the next, which has the same sockets
    let place = Place::new();
    let (mut engine, said) = with_a_shell(&place, &[(PANICS, "key")]);
    assert!(!said("lost true, again true").contains("ended"));
    let own = Own::new().unwrap();
    assert!(admin::connect(&place.run(), &place.data_dir(), APP_VERSION, &own, || panic!("it is there")).is_ok());
    place.install();
    assert_eq!(engine.ended(Duration::from_secs(10)).expect("left").code(), Some(LEFT));
}

/// Where [UID] is `thread`: a process that has room for no thread more, as [Dialler] finds it.
#[cfg(target_os = "linux")]
#[test]
fn no_thread() {
    use youmo_wire::link::Ports;
    if std::env::var(UID).as_deref() != Ok("thread") {
        return;
    }
    let mut dialler = Dialler::new(1, "shell", || None::<Socket>);
    let pages: u64 = std::fs::read_to_string("/proc/self/statm").unwrap().split(' ').next().unwrap().parse().unwrap();
    // SAFETY: numbers, and a structure of this call's own.
    unsafe {
        let most = pages * libc::sysconf(libc::_SC_PAGESIZE) as u64 + (1 << 20);
        let limit = libc::rlimit { rlim_cur: most as libc::rlim_t, rlim_max: libc::RLIM_INFINITY };
        assert_eq!(libc::setrlimit(libc::RLIMIT_AS, &limit), 0);
    }
    assert!(std::thread::Builder::new().spawn(|| {}).is_err(), "there is room");
    dialler.dial(1);
    assert!(matches!(dialler.dialled(), Some(None)) && !dialler.refused());
}

#[cfg(target_os = "linux")]
#[test]
fn a_host_with_no_room_for_a_thread_goes_on_without_the_engine() {
    let mut c = Command::new(std::env::current_exe().unwrap());
    let done = c.args(["--exact", "no_thread", "--nocapture"]).env(UID, "thread").output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stderr));
}

#[test]
fn a_settings_program_of_another_version_has_the_engine_leave() {
    let place = Place::new();
    let mut engine = place.start();
    assert!(place.shell().up(UP));
    let own = Own::new().unwrap();
    let mut same =
        admin::connect(&place.run(), &place.data_dir(), APP_VERSION, &own, || panic!("it is there")).unwrap();
    long::send(&mut same, br#"{"do":"state"}"#, 5_000).unwrap();
    assert!(long::receive(&mut same, 5_000).is_some_and(|said| said.starts_with(b"{")));
    // the engine of the other version, once there is none: a door that says so
    let run = place.run();
    let next = AtomicBool::new(false);
    let start = || {
        if !next.swap(true, Ordering::AcqRel) {
            std::fs::remove_file(run.join(ADMIN)).unwrap();
            let door = UnixListener::bind(run.join(ADMIN)).unwrap();
            std::thread::spawn(move || {
                let mut stream = door.accept().unwrap().0;
                let mut head = [0; 4];
                io::Read::read_exact(&mut stream, &mut head).unwrap();
                let said = br#"{"version":"99.0.0"}"#;
                let frame = long_frame(said);
                io::Write::write_all(&mut stream, &frame).unwrap();
                std::thread::sleep(Duration::from_secs(1));
            });
        }
        admin::Start::Done
    };
    assert!(admin::connect(&place.run(), &place.data_dir(), "99.0.0", &own, start).is_ok());
    assert_eq!(engine.ended(Duration::ZERO).and_then(|s| s.code()), Some(LEFT));
    assert!(next.load(Ordering::Acquire));
}

#[test]
fn an_engine_that_stops_costs_a_key_its_wait_and_types_nothing_later() {
    let place = Place::new();
    let engine = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP));
    engine.signal(libc::SIGSTOP);
    let start = Instant::now();
    assert!(shell.press('n').is_none());
    let took = start.elapsed().as_millis();
    let wait = u128::from(FIRST_MS);
    assert!((wait - 10..wait + 250).contains(&took), "{took} ms");
    // all the program's own meanwhile, at once
    let start = Instant::now();
    assert!("hello".chars().all(|c| shell.press(c).is_none()) && start.elapsed().as_millis() < 100);
    std::thread::sleep(Duration::from_secs(5));
    engine.signal(libc::SIGCONT);
    assert!(shell.up(UP));
    assert_eq!(shell.typed("ha").preedit.replace([' ', '\''], ""), "ha");
}

#[test]
fn a_door_lets_in_so_many_and_another_once_one_has_left() {
    let place = Place::new();
    let _engine = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP));
    for (name, most) in [(TYPING, 31), (ADMIN, 4)] {
        let mut all: Vec<Socket> = (0..most).map(|_| Socket::connect(&place.run(), name).unwrap()).collect();
        // one let in is waited for, one that is not is cut off
        let cut = |socket: &mut Socket, within: u64| {
            let start = Instant::now();
            socket.receive(within).is_none() && start.elapsed().as_millis() < u128::from(within) * 9 / 10
        };
        // all of them well before one that never greets is cut off for it
        assert!(all.iter_mut().all(|s| !cut(s, 40)), "{name}");
        assert!(cut(&mut Socket::connect(&place.run(), name).unwrap(), 1_000), "{name}");
        all.pop();
        let start = Instant::now();
        while cut(&mut Socket::connect(&place.run(), name).unwrap(), 1_000) {
            assert!(start.elapsed() < UP, "{name}");
        }
    }
    assert!(!shell.typed("ni").candidates.is_empty());
}

#[test]
fn a_folder_that_cannot_be_written_is_typed_from_and_nothing_is_kept() {
    use std::os::unix::fs::PermissionsExt;
    // SAFETY: no arguments.
    if unsafe { libc::geteuid() } == 0 {
        return eprintln!("not run: root may write anywhere");
    }
    let place = Place::new();
    let mut engine = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP));
    assert_ne!(shell.place_of("none such"), Some(0));
    engine.0.kill().unwrap();
    engine.0.wait().unwrap();
    std::fs::remove_file(place.root().join("data").join(DATA_LOCK)).unwrap();
    fn mode(dir: &Path, bits: u32) {
        let set = || std::fs::set_permissions(dir, std::fs::Permissions::from_mode(bits)).unwrap();
        if bits & 0o200 != 0 {
            set();
        }
        for e in std::fs::read_dir(dir).unwrap().map(Result::unwrap).filter(|e| e.path().is_dir()) {
            mode(&e.path(), bits);
        }
        set();
    }
    let data = place.root().join("data");
    mode(&data, 0o500);
    let before = place.data();
    // what a settings program before left to pass on
    std::fs::create_dir_all(place.run().join("in")).unwrap();
    std::fs::write(place.run().join("in/a.txt"), "a").unwrap();
    let engine = place.start();
    let mut shell = place.shell();
    let up = shell.up(UP);
    let typed = up.then(|| shell.teach());
    drop(engine);
    let after = place.data();
    mode(&data, 0o700);
    assert!(typed.is_some_and(|word| !word.is_empty()) && after == before);
    assert!(!place.run().join("in").exists());
}

#[test]
fn the_shell_in_the_engines_process_speaks_through_the_same_link() {
    let place = Place::new();
    let (to, heard) = channel();
    let data = place.root().join("data");
    let numbers = Numbers::default();
    let mut shell = Shell::new(inside::to_engine(to.clone(), numbers));
    let serving = std::thread::spawn(move || youmo_desk::run::serve(&Machine, setup(data), &heard));
    assert!(shell.up(UP) && !shell.typed("ni").candidates.is_empty());
    to.send(youmo_desk::run::Heard::Replaced).unwrap();
    assert_eq!(serving.join().unwrap(), Ok(()));
    assert!(shell.press('n').is_none(), "and one that is gone answers nothing");
}

/// As root alone: another user is let into the folder and gets no word out of either socket, and this one does.
#[test]
#[ignore = "needs root, to be another user as well; run in a container"]
fn another_user_is_cut_off_at_the_socket_itself() {
    use std::os::unix::fs::PermissionsExt;
    // SAFETY: no arguments.
    assert_eq!(unsafe { libc::geteuid() }, 0);
    let place = Place::new();
    let _engine = place.start();
    let mut shell = place.shell();
    assert!(shell.up(UP));
    let open = |path: &Path, mode| std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    open(place.root(), 0o755);
    open(&place.run(), 0o755);
    for name in [TYPING, ADMIN] {
        open(&place.run().join(name), 0o777);
    }
    let mut c = Command::new(place.root().join("engine"));
    c.args(["--exact", "other_user", "--nocapture"]).env(UID, place.root()).uid(65_534).gid(65_534);
    let done = c.output().unwrap();
    assert!(done.status.success(), "{}", String::from_utf8_lossy(&done.stdout));
    assert!(!shell.typed("ni").candidates.is_empty());
}
