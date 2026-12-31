use super::*;
use crate::bindings::Combo;
use crate::home::tests::{checker, pack, voice_pack as voice_file};
use crate::system::{Front, Setup};
use crate::voice::Listener;
use std::io::Write;
use youmo_host::key::KeyStates;
use youmo_os_file::testing::set_mode;
use youmo_pack::built::{TEXT_MIN_VERSION, VOICE_FORMAT, VOICE_MIN_VERSION};
use youmo_pack::manifest::PackKind;
use youmo_pack::testing::{scratch, stored_zip};
use youmo_wire::message::{Field, Key, Shown};

thread_local! {
    static KEYS: std::cell::RefCell<Vec<Vec<Combo>>> = const { std::cell::RefCell::new(Vec::new()) };
    static NOTES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
    static PAPERS: std::cell::RefCell<Vec<[u32; 2]>> = const { std::cell::RefCell::new(Vec::new()) };
}

struct Machine;

impl System for Machine {
    fn now_ms(&self) -> u64 {
        0
    }
    fn front(&self) -> Front {
        Front::Whoever
    }
    fn program(&self, _: u32) -> Result<Program, String> {
        Ok(Program::Ordinary)
    }
    fn dark(&self) -> bool {
        false
    }
    fn looks(&self, at: &dyn Fn(bool) -> Look) {
        PAPERS.with_borrow_mut(|all| all.push([false, true].map(|dark| at(dark).paper)));
    }
    fn asked(&self, ask: &Json) -> Option<Answered> {
        (ask["do"] == "machine").then(|| Answered::Now(json!({"heard": true})))
    }
    fn offset_ms(&self) -> i32 {
        0
    }
    fn free(&self) -> fn(&Path) -> Option<u64> {
        |_| None
    }
    fn open_settings(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn keys_with_alt(&self, keys: &[Combo]) {
        KEYS.with_borrow_mut(|all| all.push(keys.to_vec()));
    }
    fn note(&self, line: String) {
        NOTES.with_borrow_mut(|all| all.push(line));
    }
    fn failed(&self, line: String) {
        self.note(format!("failed: {line}"));
    }
}

fn setup(data: &Path) -> Setup {
    Setup { computer: Computer::Windows, data: data.to_owned(), app: PathBuf::new(), shared: None, checker: checker() }
}

fn said(answered: Answered) -> Json {
    let said = match answered {
        Answered::Now(said) => said,
        Answered::Later(does) => does(),
    };
    assert!(said.get("error").is_none(), "{said}");
    said
}

// Asked again while the dictionaries are busy, as the page tells the user to: each opening is followed by a look for what
// it left to compile, whenever the machine gets to it.
fn asks_again(to: &Sender<Heard>, what: &Json) -> Json {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        let (reply, answer) = channel();
        to.send(Heard::Asked { ask: what.clone(), reply }).unwrap();
        let it = match answer.recv().unwrap() {
            Answered::Now(it) => it,
            Answered::Later(does) => does(),
        };
        if it["error"] != "bases.busy" || Instant::now() > until {
            return said(Answered::Now(it));
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn the_shortcuts_with_alt_are_told_at_the_start_and_as_the_user_changes_them() {
    let data = scratch("keys-with-alt");
    let set = data.join("settings.json");
    std::fs::write(&set, r#"{"desk_shortcuts": "unicode_name=;add_word=Ctrl+Alt+78"}"#).unwrap();
    KEYS.take();
    let mut work = Work::new(&Machine, setup(&data).into(), &mut |_| {}).unwrap();
    let combo = |held, vk| Combo { held, vk };
    let n = combo(KeyStates::CTRL | KeyStates::ALT, 78);
    assert_eq!(KEYS.take(), [[n]]);
    std::fs::write(&set, r#"{"desk_shortcuts": "unicode_name=;add_word="}"#).unwrap();
    work.settings(&mut |_| {});
    assert_eq!(KEYS.take(), [[]]);
    work.settings(&mut |_| {});
    assert!(KEYS.take().is_empty(), "nothing changed");
}

#[test]
fn the_first_engine_after_an_import_is_timed_as_one_at_the_start_is() {
    let data = scratch("engine-timed");
    let file = data.join("a.youmopack");
    std::fs::write(&file, pack(TEXT_MIN_VERSION, b"")).unwrap();
    let mut work = Work::new(&Machine, setup(&data).into(), &mut |_| {}).unwrap();
    // as the loop does, with no engine to time
    work.time(&mut |_| {}).unwrap();
    assert!(work.desk.is_none() && work.timing.is_none());
    let ask = |work: &mut Work<'_>, ask: Json| {
        let (reply, answer) = channel();
        assert_eq!(work.asked(&ask, &reply, &mut |_| {}), Ok(true));
        said(answer.recv().unwrap())
    };
    let read = ask(&mut work, json!({"do": "pack.file", "path": file}));
    ask(&mut work, json!({"do": "pack.use", "token": read["token"]}));
    assert!(work.desk.is_some() && work.timing.is_some());
}

#[test]
fn a_theme_in_use_put_in_anew_is_the_candidate_windows_at_once() {
    let data = scratch("engine-theme");
    let file = data.join("夜.theme");
    let mut work = Work::new(&Machine, setup(&data).into(), &mut |_| {}).unwrap();
    let ask = |work: &mut Work<'_>, ask: Json| {
        let (reply, answer) = channel();
        assert_eq!(work.asked(&ask, &reply, &mut |_| {}), Ok(true));
        said(answer.recv().unwrap())
    };
    let put_in = |work: &mut Work<'_>, paper: &str| {
        let xml = youmo_scene::built_in::theme("amoled-black").unwrap();
        let xml = xml.replacen("name=\"amoled-black\"", "name=\"夜\"", 1).replace("#000000", paper);
        std::fs::write(&file, stored_zip(&[("theme.xml", xml.as_bytes())])).unwrap();
        let read = ask(work, json!({"do": "theme.file", "path": file}));
        ask(work, json!({"do": "theme.import", "token": read["token"]}))["value"].clone()
    };
    let value = put_in(&mut work, "#102030");
    let values = json!({"follow_system_dark_mode": false, "normal_mode_theme": value});
    let (reply, _answer) = channel();
    work.asked(&json!({"do": "settings.set", "values": values}), &reply, &mut |_| {}).unwrap();
    assert_eq!(work.look.paper, 0xff10_2030);
    assert_eq!(put_in(&mut work, "#302010"), value);
    assert_eq!(work.look.paper, 0xff30_2010);
    // told to the system each time, light and dark
    let papers = PAPERS.take();
    assert_eq!(papers.first(), Some(&[0xffee_eeee, 0xff2d_2d2d]));
    assert_eq!(papers[papers.len() - 2..], [[0xff10_2030; 2], [0xff30_2010; 2]]);
    assert_eq!(ask(&mut work, json!({"do": "machine"})), json!({"heard": true}));
    // one that failed changed nothing to show
    work.look.paper = 0;
    let (reply, _answer) = channel();
    work.asked(&json!({"do": "theme.import", "token": "gone"}), &reply, &mut |_| {}).unwrap();
    assert_eq!(work.look.paper, 0);
}

#[test]
fn an_engine_replaced_amid_a_word_hears_it_out() {
    let data = scratch("engine-mid-word");
    let file = data.join("a.youmopack");
    std::fs::write(&file, pack(TEXT_MIN_VERSION, b"")).unwrap();
    let (to, heard) = channel();
    let folder = data.clone();
    let serving = std::thread::spawn(move || serve(&Machine, setup(&folder), &heard));
    let ask = |ask: Json| {
        let (reply, answer) = channel();
        to.send(Heard::Asked { ask, reply }).unwrap();
        said(answer.recv().unwrap())
    };
    let read = ask(json!({"do": "pack.file", "path": file}));
    ask(json!({"do": "pack.use", "token": read["token"]}));
    let say = |seq, request| {
        let (reply, answer) = channel();
        let envelope = Envelope { seq, expires_ms: u64::MAX, request };
        to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, vouched: false, envelope, reply }).unwrap();
        answer.recv().unwrap().answer
    };
    let key = |seq: u64, c: char| {
        let key = Key { sym: c as i32, time_ms: seq as i64 * 20, ..Key::default() };
        match say(seq, Request::Key { context: 1, key }) {
            Answer::Shown(shown) => shown,
            other => panic!("{other:?}"),
        }
    };
    say(1, Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() });
    say(2, Request::Focus { context: Some(1), field: Field::default() });
    assert!(key(3, 'n').taken);
    to.send(Heard::Replaced).unwrap();
    assert!(key(4, 'i').taken);
    let last = key(5, ' ');
    assert!(!last.commit.is_empty() && last.preedit.is_empty(), "{last:?}");
    assert_eq!(serving.join().unwrap(), Ok(()));
}

#[test]
fn a_program_says_what_its_field_is_in_but_on_windows_where_its_file_does() {
    for (computer, mark) in [(Computer::Windows, "，"), (Computer::Linux, "")] {
        let data = scratch(&format!("engine-says-{computer:?}"));
        std::fs::create_dir_all(data.join("packs")).unwrap();
        std::fs::write(data.join("packs").join(crate::packs::DROPPED), pack(TEXT_MIN_VERSION, b"")).unwrap();
        let (to, heard) = channel();
        let serving = std::thread::spawn(move || serve(&Machine, Setup { computer, ..setup(&data) }, &heard));
        let say = |seq, request| {
            let (reply, answer) = channel();
            let envelope = Envelope { seq, expires_ms: u64::MAX, request };
            to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, vouched: false, envelope, reply })
                .unwrap();
            answer.recv().unwrap().answer
        };
        say(1, Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() });
        let field = Field { program: Program::Terminal, ..Field::default() };
        say(2, Request::Focus { context: Some(1), field });
        let key = Key { sym: ',' as i32, time_ms: 20, ..Key::default() };
        match say(3, Request::Key { context: 1, key }) {
            Answer::Shown(shown) => assert_eq!(shown.commit, mark, "{computer:?}"),
            other => panic!("{other:?}"),
        }
        drop(to);
        assert_eq!(serving.join().unwrap(), Ok(()));
    }
}

#[test]
fn a_settings_program_hears_the_version_and_sends_an_engine_away_what_was_learned_written() {
    let data = scratch("engine-leaves");
    let file = data.join("a.youmopack");
    std::fs::write(&file, pack(TEXT_MIN_VERSION, b"")).unwrap();
    let (to, heard) = channel();
    let folder = data.clone();
    let serving = std::thread::spawn(move || serve(&Machine, setup(&folder), &heard));
    let ask = |ask: Json| {
        let (reply, answer) = channel();
        to.send(Heard::Asked { ask, reply }).unwrap();
        said(answer.recv().unwrap())
    };
    // before there is any pack, and with one
    assert_eq!(ask(json!({"do": "hello"})), json!({"version": APP_VERSION}));
    let read = ask(json!({"do": "pack.file", "path": file}));
    ask(json!({"do": "pack.use", "token": read["token"]}));
    assert_eq!(ask(json!({"do": "hello"})), json!({"version": APP_VERSION}));
    assert!(!serving.is_finished());
    ask(json!({"do": "leave"}));
    // `to` still stands: it ends for having been asked
    assert_eq!(serving.join().unwrap(), Ok(()));
}

// an engine started again over a settings program that is still open hears only of it closing
#[test]
fn a_settings_program_open_since_before_the_engine_may_close() {
    let data = scratch("engine-left");
    let (to, heard) = channel();
    for here in [false, true, false] {
        to.send(Heard::Manager(here)).unwrap();
    }
    drop(to);
    assert_eq!(serve(&Machine, setup(&data), &heard), Ok(()));
}

// the files under `dir` that have `text`
fn having(dir: &Path, text: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for path in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
        if path.is_dir() {
            found.extend(having(&path, text));
        } else if std::fs::read(&path).unwrap().windows(text.len()).any(|w| w == text.as_bytes()) {
            found.push(path);
        }
    }
    found
}

#[test]
fn no_note_and_no_file_has_the_text_before_the_cursor() {
    let data = scratch("engine-before");
    let english = Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/engine/files/engine/english.data");
    std::fs::create_dir_all(data.join("packs")).unwrap();
    let pack = pack(TEXT_MIN_VERSION, &std::fs::read(english).unwrap());
    std::fs::write(data.join("packs").join(crate::packs::DROPPED), pack).unwrap();
    std::fs::write(data.join("settings.json"), r#"{"EnglishSuggest": true}"#).unwrap();
    let (to, heard) = channel();
    let (reply, answers) = channel();
    let key = |c: char, time_ms| Request::Key { context: 1, key: Key { sym: c as i32, time_ms, ..Key::default() } };
    let mut requests = vec![
        Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() },
        Request::Focus { context: Some(1), field: Field::default() },
        Request::Before { context: 1, text: "Wilhelmina 专".into() },
        key('a', 20),
        key(' ', 40),
        Request::Mode { context: Some(1), chinese: false },
        Request::Before { context: 1, text: "专, Wilhelmina ".into() },
    ];
    requests.extend("vex ".chars().zip((60..).step_by(20)).map(|(c, at)| key(c, at)));
    for (seq, request) in (1..).zip(requests) {
        let envelope = Envelope { seq, expires_ms: u64::MAX, request };
        to.send(Heard::Said {
            connection: 1,
            process: 1,
            sandboxed: false,
            vouched: false,
            envelope,
            reply: reply.clone(),
        })
        .unwrap();
    }
    drop(to);
    serve(&Machine, setup(&data), &heard).unwrap();
    drop(reply);
    let answers: Vec<_> = answers.iter().collect();
    assert_eq!(answers.iter().map(|a| a.seq).collect::<Vec<_>>(), [1, 2, 4, 5, 6, 8, 9, 10, 11]);
    assert!(matches!(&answers[2].answer, Answer::Shown(s) if s.candidates[0].text == "丄"), "{answers:?}");
    let notes = NOTES.take();
    assert!(!notes.is_empty() && !notes.iter().any(|n| n.contains('专') || n.contains("Wilhelmina")), "{notes:?}");
    // the pack itself has 专
    assert_eq!(having(&data, "Wilhelmina"), Vec::<PathBuf>::new());
    let packs = |f: &PathBuf| f.starts_with(data.join("packs"));
    assert_eq!(having(&data, "专").into_iter().filter(|f| !packs(f)).collect::<Vec<_>>(), Vec::<PathBuf>::new());
    assert!(
        !having(&data, "丄").iter().all(packs) && !having(&data, "vex").iter().all(packs),
        "what was typed is kept"
    );
}

// on Windows a folder in the lock's place is no failure
#[cfg(unix)]
#[test]
fn no_note_has_the_folders_path_which_names_the_user() {
    let data = scratch("engine-notes");
    let packs = data.join("packs");
    std::fs::create_dir_all(&packs).unwrap();
    std::fs::write(packs.join(crate::packs::DROPPED), pack(TEXT_MIN_VERSION, b"")).unwrap();
    // the learning's lock cannot be had, which the engine itself tells of
    std::fs::create_dir(data.join("engine.lock")).unwrap();
    let notes = || {
        let (to, heard) = channel();
        to.send(Heard::Replaced).unwrap();
        serve(&Machine, setup(&data), &heard).unwrap();
        NOTES.take()
    };
    let unkept = notes();
    let name = std::fs::read_to_string(packs.join("current")).unwrap();
    std::fs::write(packs.join(&name), "a photo").unwrap();
    let damaged = notes();
    for (notes, of) in [(unkept, "engine.lock"), (damaged, name.as_str())] {
        assert!(notes.iter().any(|n| n.contains(of)), "{of}: {notes:?}");
        assert!(!notes.iter().any(|n| n.contains(data.to_str().unwrap())), "{notes:?}");
    }
}

#[test]
fn keys_are_answered_while_a_dictionary_is_compiled_and_its_words_come_once_nothing_is_typed() {
    let data = scratch("engine-bases");
    std::fs::create_dir_all(data.join("packs")).unwrap();
    std::fs::write(data.join("packs").join(crate::packs::DROPPED), pack(TEXT_MIN_VERSION, b"")).unwrap();
    let each = |n: u32| char::from_u32(0x4e00 + n).unwrap();
    let many = (0..100_000).map(|n| format!("{}{} wo men 1\n", each(n / 200 + 1_000), each(n % 200 + 5_000)));
    let file = data.join("mine.txt");
    std::fs::write(&file, many.chain(["好你 ni hao 1\n".to_owned()]).collect::<String>()).unwrap();
    let (to, heard) = channel();
    let folder = data.clone();
    let serving = std::thread::spawn(move || serve(&Machine, setup(&folder), &heard));
    let ask = |what: Json| asks_again(&to, &what);
    let mut seq = 0;
    let mut say = |request| {
        let (reply, answer) = channel();
        seq += 1;
        let envelope = Envelope { seq, expires_ms: u64::MAX, request };
        to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, vouched: false, envelope, reply }).unwrap();
        answer.recv().unwrap().answer
    };
    say(Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() });
    say(Request::Focus { context: Some(1), field: Field::default() });
    // the candidates' texts once "nihao" is typed, then let go of
    let mut types = || {
        let mut last = Vec::new();
        for c in "nihao\u{1b}".chars() {
            let sym = if c == '\u{1b}' { 0xff1b } else { c as i32 };
            match say(Request::Key { context: 1, key: Key { sym, ..Key::default() } }) {
                Answer::Shown(shown) if c == 'o' => last = shown.candidates.into_iter().map(|c| c.text).collect(),
                Answer::Shown(shown) => assert!(shown.taken),
                other => panic!("{other:?}"),
            }
        }
        last
    };
    types();
    ask(json!({"do": "bases.file", "path": file}));
    let read = std::iter::repeat_with(|| ask(json!({"do": "bases.read"}))).find(|r| r["working"].is_null()).unwrap();
    ask(json!({"do": "bases.import", "token": read["token"]}));
    let mut while_compiled = 0;
    loop {
        let typed = types();
        // done meanwhile, it may be the engine's already
        if !ask(json!({"do": "bases"}))["working"]["step"].is_string() {
            break;
        }
        assert!(!typed.is_empty() && !typed.contains(&"好你".to_owned()), "{typed:?}");
        while_compiled += 1;
    }
    assert!(while_compiled > 1, "it was compiled between two keys");
    // done, and a page that asks on and on keeps nothing from the engine
    let until = Instant::now() + Duration::from_secs(60);
    while ask(json!({"do": "bases"}))["working"].is_object() {
        assert!(Instant::now() < until);
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(types().contains(&"好你".to_owned()));
    drop(to);
    assert_eq!(serving.join().unwrap(), Ok(()));
}

#[test]
fn the_menus_line_puts_the_users_habits_aside_and_takes_them_up_again() {
    let data = scratch("engine-habits");
    let file = data.join("a.youmopack");
    std::fs::write(&file, pack(TEXT_MIN_VERSION, b"")).unwrap();
    let (to, heard) = channel();
    let folder = data.clone();
    let serving = std::thread::spawn(move || serve(&Machine, setup(&folder), &heard));
    let ask = |ask: Json| {
        let (reply, answer) = channel();
        to.send(Heard::Asked { ask, reply }).unwrap();
        said(answer.recv().unwrap())
    };
    let read = ask(json!({"do": "pack.file", "path": file}));
    ask(json!({"do": "pack.use", "token": read["token"]}));
    let seq = std::cell::Cell::new(0);
    let say = |request| {
        seq.set(seq.get() + 1);
        let (reply, answer) = channel();
        let envelope = Envelope { seq: seq.get(), expires_ms: u64::MAX, request };
        to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, vouched: false, envelope, reply }).unwrap();
        answer.recv().unwrap().answer
    };
    say(Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() });
    say(Request::Focus { context: Some(1), field: Field::default() });
    let checked = || {
        let Answer::Menu(lines) = say(Request::Menu) else { panic!() };
        lines.into_iter().find(|l| l.label == "不用我的输入习惯").unwrap().checked
    };
    // the engine's own answer, which the setting is told to
    let used = || ask(json!({"do": "settings"}))["settings"]["learning.use_habits"]["is"].clone();
    ask(json!({"do": "phrases.put", "new": {"key": "dz", "order": 1, "value": "长安街一号"}}));
    let typed = || {
        let mut last = Shown::default();
        for c in ['d', 'z'] {
            let key = Key { sym: c as i32, time_ms: 0, ..Key::default() };
            let Answer::Shown(shown) = say(Request::Key { context: 1, key }) else { panic!() };
            last = shown;
        }
        say(Request::Reset { context: 1 });
        last.candidates.iter().any(|c| c.text == "长安街一号")
    };
    assert!(!checked() && typed());
    for off in [true, false] {
        say(Request::MenuPick { context: Some(1), id: "learning.use_habits".into() });
        assert_eq!((checked(), typed(), used()), (off, !off, json!(!off)));
    }
    drop(to);
    assert_eq!(serving.join().unwrap(), Ok(()));
}

#[test]
fn the_settings_programs_window_is_told_of_until_it_says_otherwise_or_nothing() {
    let data = scratch("engine-in-settings");
    std::fs::create_dir_all(data.join("packs")).unwrap();
    std::fs::write(data.join("packs").join(crate::packs::DROPPED), pack(TEXT_MIN_VERSION, b"")).unwrap();
    let mut work = Work::new(&Machine, setup(&data).into(), &mut |_| {}).unwrap();
    let say = |work: &mut Work<'_>, is: bool| {
        let (reply, answer) = channel();
        assert_eq!(work.asked(&json!({"do": "in_settings", "is": is}), &reply, &mut |_| {}), Ok(true));
        said(answer.recv().unwrap());
        work.desk.as_ref().unwrap().in_settings
    };
    assert!(say(&mut work, true) && !say(&mut work, false) && say(&mut work, true));
    work.tell_in_settings();
    assert!(work.desk.as_ref().unwrap().in_settings, "it has just said so");
    // another engine meanwhile, as another pack is put in
    work.desk.as_mut().unwrap().set_in_settings(false);
    work.opened = 0;
    work.came(&mut |_| {}).unwrap();
    assert!(work.desk.as_ref().unwrap().in_settings);
    work.settings_left();
    assert!(!work.desk.as_ref().unwrap().in_settings, "at once");
    assert!(say(&mut work, true));
    // as of one that hangs with the user in its window
    work.in_settings = Instant::now().checked_sub(IN_SETTINGS);
    work.tell_in_settings();
    assert!(!work.desk.as_ref().unwrap().in_settings);
}

// an engine in a program's field, spoken to as the programs speak to it
struct Spoken {
    to: Sender<Heard>,
    seq: std::cell::Cell<u64>,
    serving: std::thread::JoinHandle<Result<(), String>>,
}

impl Spoken {
    fn over(data: &Path) -> Spoken {
        let (to, heard) = channel();
        let folder = data.to_owned();
        let serving = std::thread::spawn(move || serve(&Machine, setup(&folder), &heard));
        let all = Spoken { to, seq: std::cell::Cell::new(0), serving };
        all.say(Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() });
        all.say(Request::Focus { context: Some(1), field: Field::default() });
        all
    }

    fn say(&self, request: Request) -> Answer {
        self.seq.set(self.seq.get() + 1);
        let (reply, answer) = channel();
        let envelope = Envelope { seq: self.seq.get(), expires_ms: u64::MAX, request };
        self.to
            .send(Heard::Said { connection: 1, process: 1, sandboxed: false, vouched: false, envelope, reply })
            .unwrap();
        answer.recv().unwrap().answer
    }

    fn turn_marks(&self) {
        self.say(Request::MenuPick { context: Some(1), id: "punctuation".into() });
    }

    // whether a comma is typed as Chinese has it
    fn wide(&self) -> bool {
        let key = Key { sym: ',' as i32, time_ms: 0, ..Key::default() };
        let Answer::Shown(shown) = self.say(Request::Key { context: 1, key }) else { panic!() };
        shown.commit == "，"
    }

    fn ends(self) {
        drop(self.to);
        assert_eq!(self.serving.join().unwrap(), Ok(()));
    }
}

fn with_pack(name: &str) -> (PathBuf, PathBuf) {
    let data = scratch(name);
    std::fs::create_dir_all(data.join("packs")).unwrap();
    std::fs::write(data.join("packs").join(crate::packs::DROPPED), pack(TEXT_MIN_VERSION, b"")).unwrap();
    std::fs::create_dir_all(data.join("host-config/conf")).unwrap();
    let marks = data.join("host-config/conf/punctuation.conf");
    (data, marks)
}

fn comes(what: impl Fn() -> bool) -> bool {
    let until = Instant::now() + Duration::from_secs(20);
    while !what() {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}

// Asked once of each engine, as any question has it look itself; of another where the machine stalled.
fn soon_after(asked: impl Fn(u32) -> bool) -> bool {
    (0..3).any(|n| asked(n) || once_more("not read after 3.5 s"))
}

// Said past what the harness keeps of a test that passes: how often a machine stalls.
fn once_more(why: &str) -> bool {
    let _ = writeln!(std::io::stderr(), "{why}: tried again");
    false
}

// as another program holds it, or the folder's rights are not there yet, while the computer starts
#[test]
fn marks_that_did_not_read_as_the_engine_started_are_read_soon_after_with_no_key() {
    assert!(soon_after(|n| {
        let (data, marks) = with_pack(&format!("engine-marks-late-{n}"));
        std::fs::write(&marks, "Enabled=False\n").unwrap();
        set_mode(&marks, 0o000);
        let e = Spoken::over(&data);
        assert!(e.wide(), "the defaults meanwhile");
        set_mode(&marks, 0o600);
        std::thread::sleep(Duration::from_millis(3_500));
        let read = !e.wide();
        // it may be written again after a key, with the defaults as remarks
        let text = std::fs::read_to_string(&marks).unwrap();
        let set: Vec<_> = text.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
        assert_eq!(set, ["Enabled=False"]);
        e.ends();
        read
    }));
}

#[test]
fn settings_that_did_not_read_as_the_engine_started_are_read_soon_after_with_no_key_and_said_once() {
    let (data, _) = with_pack("engine-settings-late");
    let file = data.join("settings.json");
    std::fs::write(&file, json!({HABITS: false}).to_string()).unwrap();
    set_mode(&file, 0o000);
    let mut home = Home::new(Computer::Windows, &data, Path::new(""), checker()).unwrap();
    assert!(home.settings().unwrap().is_err());
    let wait = |home: &Home| home.settings_in(Instant::now()).unwrap().as_secs_f32().ceil() as u32;
    assert_eq!((home.settings(), wait(&home)), (None, 2), "said once");
    std::thread::sleep(Duration::from_millis(2_100));
    assert_eq!((home.settings(), wait(&home)), (None, 4), "and slower");
    assert!(soon_after(|_| {
        set_mode(&file, 0o000);
        let e = Spoken::over(&data);
        set_mode(&file, 0o600);
        std::thread::sleep(Duration::from_millis(3_500));
        let Answer::Menu(lines) = e.say(Request::Menu) else { panic!() };
        e.ends();
        lines.into_iter().find(|l| l.label == "不用我的输入习惯").unwrap().checked
    }));
}

#[test]
fn a_toggle_turned_while_the_file_did_not_read_wins_for_itself_alone_and_is_written_with_no_key() {
    let (data, marks) = with_pack("engine-marks-turned");
    let was = "Enabled=True\nEnabledInTerminal=True\n\n[Hotkey]\n0=Control+period\n";
    std::fs::write(&marks, was).unwrap();
    set_mode(&marks, 0o000);
    let e = Spoken::over(&data);
    e.turn_marks();
    assert!(!e.wide());
    set_mode(&marks, 0o600);
    let text = || std::fs::read_to_string(&marks).unwrap();
    assert!(comes(|| text() != was), "never written");
    assert!(text().starts_with("Enabled=False\n"), "{}", text());
    assert!(text().contains("\nEnabledInTerminal=True\n") && text().contains("0=Control+period"), "{}", text());
    assert!(!e.wide(), "and stays so here");
    e.ends();
}

#[test]
fn a_toggle_not_written_yet_is_as_the_engine_ends() {
    let (data, marks) = with_pack("engine-marks-end");
    // its new file's name is a folder's
    let block = marks.with_file_name("punctuation.conf.new");
    std::fs::create_dir(&block).unwrap();
    let e = Spoken::over(&data);
    e.turn_marks();
    assert!(!marks.exists());
    std::fs::remove_dir(&block).unwrap();
    e.ends();
    assert!(std::fs::read_to_string(&marks).unwrap().starts_with("Enabled=False\n"));
}

#[test]
fn an_error_of_the_engines_is_written_down_and_not_what_it_quotes() {
    let data = scratch("engine-errors");
    let noted = (0..100).any(|_| {
        let (to, heard) = channel();
        drop(to);
        crate::errors::listen();
        youmo_typist::typist::to_sink(youmo_typist::typist::Level::Error, "a test's", "nihao");
        // another test's engine in this process may have it first
        assert_eq!(serve(&Machine, setup(&data), &heard), Ok(()));
        let notes = NOTES.take();
        assert!(!notes.iter().any(|l| l.contains("nihao")), "{notes:?}");
        notes.iter().any(|l| l == "failed: Error: a test's")
    });
    assert!(noted);
}

#[test]
fn an_error_told_before_an_engine_that_does_not_open_is_written_down() {
    // no folder
    let data = scratch("engine-shut").join("file");
    std::fs::write(&data, "").unwrap();
    let noted = (0..100).any(|_| {
        let (to, heard) = channel();
        drop(to);
        crate::errors::listen();
        youmo_typist::typist::to_sink(youmo_typist::typist::Level::Error, "a shut one's", "nihao");
        assert!(serve(&Machine, setup(&data), &heard).is_err());
        let notes = NOTES.take();
        assert!(notes.iter().any(|l| l.starts_with("not opened: ")), "{notes:?}");
        notes.iter().any(|l| l == "failed: Error: a shut one's")
    });
    assert!(noted);
}

// a clock that stands, or goes from its start; and what listens
struct Listens(std::cell::Cell<u64>, Option<Instant>, Listener);

fn listens() -> Listens {
    Listens(0.into(), None, Listener::new(PathBuf::from("/nowhere"), Vec::new(), channel().0))
}

impl System for Listens {
    fn now_ms(&self) -> u64 {
        self.0.get() + self.1.map_or(0, |start| start.elapsed().as_millis() as u64)
    }
    fn front(&self) -> Front {
        Front::Whoever
    }
    fn program(&self, _: u32) -> Result<Program, String> {
        Ok(Program::Ordinary)
    }
    fn dark(&self) -> bool {
        false
    }
    fn offset_ms(&self) -> i32 {
        0
    }
    fn free(&self) -> fn(&Path) -> Option<u64> {
        |_| None
    }
    fn open_settings(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn listener(&self) -> Option<Listener> {
        Some(self.2.clone())
    }
}

#[test]
fn an_engine_has_a_voice_where_the_system_can_listen_and_from_its_first_moment() {
    for (system, has) in [(&listens() as &dyn System, true), (&Machine, false)] {
        let data = scratch(if has { "engine-voice" } else { "engine-no-voice" });
        let file = data.join("a.youmopack");
        std::fs::write(&file, pack(TEXT_MIN_VERSION, b"")).unwrap();
        let mut work = Work::new(system, setup(&data).into(), &mut |_| {}).unwrap();
        let mut ask = |ask: Json| {
            let (reply, answer) = channel();
            work.asked(&ask, &reply, &mut |_| {}).unwrap();
            said(answer.recv().unwrap())
        };
        let read = ask(json!({"do": "pack.file", "path": file}));
        ask(json!({"do": "pack.use", "token": read["token"]}));
        assert_eq!(work.desk.as_ref().map(Desk::has_voice), Some(has));
    }
}

// Windows looks through a program that never ran, for seconds, in which a talk hears nothing
#[test]
fn what_listens_has_run_before_the_first_talk_where_there_is_a_pack_and_a_key() {
    use std::sync::atomic::AtomicUsize;
    static RAN: AtomicUsize = AtomicUsize::new(0);
    let ran = |times: usize, when: &str| {
        assert!(comes(|| RAN.load(Ordering::Relaxed) >= times), "{when}");
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(RAN.load(Ordering::Relaxed), times, "{when}");
    };
    let mut system = listens();
    system.2.runs_once = |_, _| {
        RAN.fetch_add(1, Ordering::Relaxed);
    };
    let (data, _) = with_pack("engine-voice-ahead");
    let starts = || Work::new(&system, setup(&data).into(), &mut |_| {}).unwrap();
    let ask = |work: &mut Work<'_>, ask: Json| {
        let (reply, answer) = channel();
        assert_eq!(work.asked(&ask, &reply, &mut |_| {}), Ok(true));
        said(answer.recv().unwrap())
    };
    let file = data.join("voice.youmopack");
    let put_in = |work: &mut Work<'_>, newer: i32| {
        let bytes = voice_file(PackKind::Voice.engine(), VOICE_MIN_VERSION + newer, VOICE_FORMAT, b"one");
        std::fs::write(&file, bytes).unwrap();
        let read = ask(work, json!({"do": "pack.file", "path": file}));
        ask(work, json!({"do": "pack.voice", "token": read["token"]}));
    };
    let set = |work: &mut Work<'_>, key: &str| {
        ask(work, json!({"do": "settings.set", "values": {"desk_voice_key": key}}));
    };

    let mut work = starts();
    ran(0, "there is no pack");
    put_in(&mut work, 0);
    ran(1, "put in");
    put_in(&mut work, 1);
    set(&mut work, "None");
    set(&mut work, "RightCtrl");
    ran(1, "once is enough");
    set(&mut work, "None");
    drop(work);
    let mut work = starts();
    put_in(&mut work, 2);
    ran(1, "no key, no talk");
    set(&mut work, "RightCtrl");
    ran(2, "there is a key");
    drop(work);
    let _work = starts();
    ran(3, "another engine may have another program");
}

#[test]
fn what_listens_may_hang_as_it_is_run_ahead_and_no_key_nor_an_import_waits() {
    static HANGS: AtomicBool = AtomicBool::new(false);
    static GO_ON: AtomicBool = AtomicBool::new(false);
    let mut system = listens();
    system.2.runs_once = |_, _| {
        HANGS.store(true, Ordering::Relaxed);
        assert!(comes(|| GO_ON.load(Ordering::Relaxed)));
        HANGS.store(false, Ordering::Relaxed);
    };
    let (data, _) = with_pack("engine-voice-hangs");
    let mut work = Work::new(&system, setup(&data).into(), &mut |_| {}).unwrap();
    let ask = |work: &mut Work<'_>, ask: Json| {
        let (reply, answer) = channel();
        assert_eq!(work.asked(&ask, &reply, &mut |_| {}), Ok(true));
        said(answer.recv().unwrap())
    };
    let file = data.join("voice.youmopack");
    std::fs::write(&file, voice_file(PackKind::Voice.engine(), VOICE_MIN_VERSION, VOICE_FORMAT, b"one")).unwrap();
    let read = ask(&mut work, json!({"do": "pack.file", "path": file}));
    ask(&mut work, json!({"do": "pack.voice", "token": read["token"]}));
    assert!(comes(|| HANGS.load(Ordering::Relaxed)));
    // another engine finds the pack there as it starts
    let mut work = Work::new(&system, setup(&data).into(), &mut |_| {}).unwrap();
    ask(&mut work, json!({"do": "state"}));
    let desk = work.desk.as_mut().unwrap();
    let mut seq = 0;
    let mut say = |request| {
        seq += 1;
        desk.hear(1, false, &Envelope { seq, expires_ms: u64::MAX, request }, seq, |_| true)
    };
    say(Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() });
    say(Request::Focus { context: Some(1), field: Field::default() });
    let key = Key { sym: 'n' as i32, ..Key::default() };
    let Some(Answer::Shown(shown)) = say(Request::Key { context: 1, key }) else { panic!("no answer") };
    assert_eq!(shown.preedit, "n");
    // a talk begins and says so, though its own process may have as long to wait
    let tap = Key { sym: 0xffe4, ..Key::default() };
    say(Request::Key { context: 1, key: tap });
    let up = Key { up: true, ..tap };
    let Some(Answer::Shown(shown)) = say(Request::Key { context: 1, key: up }) else { panic!("no answer") };
    assert_eq!((shown.voice.map(|v| v.lasts), shown.aux.as_str()), (Some(true), "准备中…"));
    assert!(HANGS.load(Ordering::Relaxed), "all that while it hung");
    GO_ON.store(true, Ordering::Relaxed);
}

// the questions come by a thread of the process's, and the engine answers no thread but its own
#[test]
#[cfg(unix)]
fn a_talk_is_answered_by_the_engine_there_is_then_whose_words_are_the_users() {
    let (data, _) = with_pack("engine-voice-asks");
    let told = data.join("told.txt");
    let script = r#"while read -r what of rest; do case $what in
        begin) talk=$of; echo '{"ask":1,"of":{"words":"","habits":true}}';;
        answer) words=${rest#*\"hotwords\":\"}; echo "${words%%\"*}" >>"$0"; echo "{\"talk\":$talk,\"over\":\"\"}";;
        esac; done"#;
    let args = vec!["-c".into(), script.into(), told.display().to_string()];
    let (to, heard) = channel();
    let (folder, wakes) = (data.clone(), to.clone());
    let serving = std::thread::spawn(move || {
        let listener = Listener::new(PathBuf::from("/bin/sh"), args, wakes);
        serve(&Listens(0.into(), Some(Instant::now()), listener), setup(&folder), &heard)
    });
    let ask = |what: Json| asks_again(&to, &what);
    let mut seq = 0;
    let mut say = |request| {
        let (reply, answer) = channel();
        seq += 1;
        let envelope = Envelope { seq, expires_ms: u64::MAX, request };
        to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, vouched: false, envelope, reply }).unwrap();
        answer.recv().unwrap();
    };
    say(Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() });
    say(Request::Focus { context: Some(1), field: Field::default() });
    ask(json!({"do": "words.put", "text": "亭乩", "pinyin": "wo men"}));
    let lines = || std::fs::read_to_string(&told).unwrap_or_default().lines().map(str::to_owned).collect::<Vec<_>>();
    let mut talk = || {
        let so_far = lines().len() + 1;
        let key = Key { sym: 0xffe4, ..Key::default() };
        say(Request::Key { context: 1, key });
        // held, it begins with the first asking after a while
        std::thread::sleep(Duration::from_millis(300));
        let field = Field::default();
        let at = Instant::now();
        say(Request::Voice(VoiceAsk { context: 1, field, ..VoiceAsk::default() }));
        assert!(comes(|| lines().len() == so_far), "{:?}", lines());
        let after = at.elapsed();
        say(Request::Key { context: 1, key: Key { up: true, ..key } });
        after
    };
    // nothing else comes, so its question alone woke the engine, which looks by itself after longer; a machine may stall
    let mut talks = || {
        assert!((0..4).any(|_| {
            let took = talk();
            took < Duration::from_millis(900) || once_more(&format!("a talk was answered in {took:?}"))
        }))
    };
    talks();
    let file = data.join("b.youmopack");
    std::fs::write(&file, pack(TEXT_MIN_VERSION + 1, b"another")).unwrap();
    let read = ask(json!({"do": "pack.file", "path": file}));
    ask(json!({"do": "pack.use", "token": read["token"]}));
    talks();
    assert!(lines().iter().all(|l| l == "亭 乩 :5.0"), "{:?}", lines());
    // what listens has a way to it as well
    to.send(Heard::Replaced).unwrap();
    assert_eq!(serving.join().unwrap(), Ok(()));
}

#[test]
fn no_program_of_windows_says_itself_what_it_is() {
    let field = Field { program: Program::Ordinary, private: true, ..Field::default() };
    let ask = VoiceAsk { context: 1, field, ..VoiceAsk::default() };
    for mut request in [Request::Focus { context: Some(1), field }, Request::Voice(ask)] {
        by_its_process(&mut request);
        let (Request::Focus { field: told, .. } | Request::Voice(VoiceAsk { field: told, .. })) = request else {
            panic!()
        };
        assert_eq!(told, Field { program: Program::Untold, ..field });
    }
}

#[test]
fn a_talk_nobody_asks_after_keeps_the_engine_from_its_rest_for_ten_seconds() {
    let data = scratch("engine-voice-rests");
    std::fs::write(data.join("a.youmopack"), pack(TEXT_MIN_VERSION, b"")).unwrap();
    let system = listens();
    let mut work = Work::new(&system, setup(&data).into(), &mut |_| {}).unwrap();
    let mut ask = |ask: Json| {
        let (reply, answer) = channel();
        work.asked(&ask, &reply, &mut |_| {}).unwrap();
        said(answer.recv().unwrap())
    };
    let read = ask(json!({"do": "pack.file", "path": data.join("a.youmopack")}));
    ask(json!({"do": "pack.use", "token": read["token"]}));
    assert!(work.rests());
    let desk = work.desk.as_mut().unwrap();
    let key = Key { sym: 0xffe4, ..Key::default() };
    for (seq, request) in [
        Request::Hello { proto: youmo_wire::PROTO, client: 1, version: String::new() },
        Request::Focus { context: Some(1), field: Field::default() },
        Request::Key { context: 1, key },
    ]
    .into_iter()
    .enumerate()
    {
        desk.hear(1, false, &Envelope { seq: seq as u64 + 1, expires_ms: 1_000, request }, 0, |_| true);
    }
    assert!(!work.rests());
    system.0.set(10_000);
    work.look(Duration::ZERO, &mut |_| {}).unwrap();
    assert!(work.rests());
}
