use super::*;
use crate::bindings::Combo;
use crate::home::tests::{checker, pack};
use crate::system::{Front, Setup};
use youmo_host::key::KeyStates;
use youmo_pack::built::TEXT_MIN_VERSION;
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
}

fn setup(data: &Path) -> Setup {
    Setup { computer: Computer::Windows, data: data.to_owned(), app: PathBuf::new(), checker: checker() }
}

fn said(answered: Answered) -> Json {
    let said = match answered {
        Answered::Now(said) => said,
        Answered::Later(does) => does(),
    };
    assert!(said.get("error").is_none(), "{said}");
    said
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
        to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, envelope, reply }).unwrap();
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
            to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, envelope, reply }).unwrap();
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
        to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, envelope, reply: reply.clone() }).unwrap();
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
    let ask = |ask: Json| {
        let (reply, answer) = channel();
        to.send(Heard::Asked { ask, reply }).unwrap();
        said(answer.recv().unwrap())
    };
    let mut seq = 0;
    let mut say = |request| {
        let (reply, answer) = channel();
        seq += 1;
        let envelope = Envelope { seq, expires_ms: u64::MAX, request };
        to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, envelope, reply }).unwrap();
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
    while ask(json!({"do": "bases"}))["working"]["step"].is_string() {
        let typed = types();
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
        to.send(Heard::Said { connection: 1, process: 1, sandboxed: false, envelope, reply }).unwrap();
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
